// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/api.rs@e1a43bcd2
//! The loopback routes a shim author touches: the rail's doors and `/v1/{groups,lends}`. Loopback is not the auth; the
//! token is (give-token, V1.13.3).

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::IncomingStream;
use axum::{Json, Router};
use n0_future::task::AbortOnDropHandle;
use svrngs_contract::route::{CONTRACT as CONTRACT_ROUTE, RAIL_PEOPLE};
use svrngs_contract::GateWord::{self, *};
use svrngs_contract::{CONTRACT, DOCUMENT, PATHS};
use tokio::net::TcpListener;

use crate::door::{refusal, refuse_with, told};
use crate::rail::RailApi;
use crate::share::{self, ANSWERED_WITHIN};

/// Why the API did not start.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0} is not a loopback address; the record is this computer's alone")]
    NotLoopback(SocketAddr),
    #[error("cannot listen on {0}: {1}")]
    Listen(SocketAddr, std::io::Error),
    #[error("another program on this computer holds {0}")]
    Taken(SocketAddr),
    #[error("cannot read or write where the API listens, {0}: {1}")]
    AddressFile(std::path::PathBuf, std::io::Error),
    #[error("{0} names no address svrngs listens at: delete it, and svrngs takes a new one as it starts")]
    NoAddress(std::path::PathBuf),
    /// What reads or writes the token failed, other than its absence,
    /// which is a svrngs that never ran over the data dir (cli.rs `Here`).
    #[error("svrngs can't read or write its token, {at} ({1}). svrngs makes a new one where there is none: delete that file, then run `svrngs restart`", at = .0.display())]
    TokenFile(std::path::PathBuf, std::io::Error),
    #[error("{0} holds no token svrngs made: delete it, and svrngs makes a new one as it starts")]
    NoToken(std::path::PathBuf),
}

/// The owner-only (0600) file in the data dir holding the token a program keys its asks with ([`ask`]), never sending
/// it; made at first start and kept.
pub const TOKEN_FILE: &str = "token";

/// This computer's token: named for how a program showed it before
/// V1.13.3, `Authorization: Bearer`, which svrngs now refuses ([`as_whom`]).
#[derive(Clone)]
pub struct Bearer(std::sync::Arc<str>);

impl Bearer {
    /// What `request` asks with, compared in constant time: the token itself in a key header (refused,
    /// [`Unasked::Bearer`]), its connection's code, or none.
    fn asked(&self, request: &Request) -> Option<Result<(), Unasked>> {
        let (same, secret) = (crate::oidc::provider::same, self.secret().as_bytes());
        let headers = request.headers();
        let shown = headers.get_all(axum::http::header::AUTHORIZATION);
        let shown: Vec<_> = shown.iter().map(|h| h.as_bytes()).collect();
        // Split at each byte the token, URL-safe base64 (`kept_token`), never holds.
        let apart = |b: &u8| !b.is_ascii_alphanumeric() && !b"-_".contains(b);
        let keys = crate::play::KEYS.iter().flat_map(|k| headers.get_all(*k));
        let mut words = keys.flat_map(|key| key.as_bytes().split(apart));
        match shown[..] {
            _ if words.any(|word| same(word, secret)) => return Some(Err(Unasked::Bearer)),
            [_, _, ..] => return Some(Err(Unasked::Twice)),
            _ => {}
        }
        let code = shown.first()?.strip_prefix(b"Svrngs ")?;
        let line = request.extensions().get::<Line>();
        let nonce = line.and_then(|l| l.nonce.borrow().clone());
        let ends = crate::session::peer(request).zip(line.and_then(|l| l.server));
        let Some((nonce, (client, server))) = nonce.zip(ends) else {
            return Some(Err(Unasked::Unproved));
        };
        let made = same(code, ask(self.secret(), &nonce, client, server).as_bytes());
        Some(made.then_some(()).ok_or(Unasked::Elsewhere))
    }

    pub(crate) fn secret(&self) -> &str {
        &self.0
    }
}

/// The token kept in `data_dir`, or a fresh one written owner-only before first start. An unreadable or foreign file is
/// refused, never replaced.
#[expect(clippy::disallowed_methods, reason = "draws the record's token")]
pub fn kept_token(data_dir: &std::path::Path) -> Result<Bearer, ApiError> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let path = data_dir.join(TOKEN_FILE);
    let text = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut secret = [0u8; 32];
            // As identity.rs: getrandom failing is a host with no entropy.
            getrandom::fill(&mut secret).expect("failed to draw the record's token");
            let text = URL_SAFE_NO_PAD.encode(secret);
            crate::declared::write_secret(&path, text.as_bytes())
                .map_err(|(at, e)| ApiError::TokenFile(at, e))?;
            tracing::debug!(target: "rails", path = %path.display(), "api: made this computer's token, once, owner-only");
            text
        }
        read => read.map_err(|e| ApiError::TokenFile(path.clone(), e))?,
    };
    let made = URL_SAFE_NO_PAD
        .decode(text.trim())
        .is_ok_and(|b| b.len() == 32);
    tracing::debug!(target: "rails", path = %path.display(), made, "api: read this computer's token");
    made.then(|| Bearer(text.trim().into()))
        .ok_or(ApiError::NoToken(path))
}

/// The data-dir file naming where the API listens (`http://127.0.0.1:<port>`), for apps the node did not start (u5-1).
/// A stopped node leaves a dead port.
pub const API_FILE: &str = "api";

/// The data-dir file keeping where its person chose svrngs listens, apart from [`API_FILE`], where it listens this run, so
/// a fallback is never kept.
pub const CHOSEN_FILE: &str = "port";

/// Where a fresh install listens: 7876, SVRN on a phone keypad, unassigned in IANA's list and clear of dev servers'
/// defaults (svrn-docs FIXED_PORT).
pub const DEFAULT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 7876);

/// Where the API listens this run, as it last wrote it; `None` before first start. A file naming no address is refused,
/// not read as none.
pub fn kept_address(data_dir: &Path) -> Result<Option<SocketAddr>, ApiError> {
    read_address(&data_dir.join(API_FILE))
}

/// Where its person chose svrngs listens ([`CHOSEN_FILE`]); none kept, where it last listened, else [`DEFAULT`], kept
/// as the choice from then on.
pub fn chosen(data_dir: &Path) -> Result<SocketAddr, ApiError> {
    if let Some(chosen) = read_address(&data_dir.join(CHOSEN_FILE))? {
        return Ok(chosen);
    }
    let chosen = kept_address(data_dir)?.unwrap_or(DEFAULT);
    tracing::debug!(target: "rails", %chosen, "api: no choice kept, so where it last listened, else the default, kept as the choice");
    write_address(data_dir, CHOSEN_FILE, chosen)?;
    Ok(chosen)
}

/// The address `path` names, as [`write_address`] writes it; none where there is no file.
pub fn read_address(path: &Path) -> Result<Option<SocketAddr>, ApiError> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        read => read.map_err(|e| ApiError::AddressFile(path.into(), e))?,
    };
    let kept = text
        .trim()
        .strip_prefix("http://")
        .and_then(|a| a.parse().ok());
    tracing::debug!(target: "rails", path = %path.display(), ?kept, "api: read an address svrngs keeps");
    kept.map(Some).ok_or(ApiError::NoAddress(path.into()))
}

/// Write `addr` to `file` in `data_dir`, [`API_FILE`] or [`CHOSEN_FILE`], through a file renamed into place, so an app
/// never reads half an address.
pub fn write_address(data_dir: &Path, file: &str, addr: SocketAddr) -> Result<(), ApiError> {
    let path = data_dir.join(file);
    crate::declared::write_whole(&path, format!("http://{addr}\n").as_bytes())
        .map_err(|(_, e)| ApiError::AddressFile(path.clone(), e))?;
    tracing::debug!(target: "rails", path = %path.display(), %addr, "api: wrote where it listens, or where its person chose");
    Ok(())
}

/// Asks svrngs at `api` as the token's holder, only once it proved on this connection that it holds it ([`proven`]), so
/// the token is sent nowhere.
#[expect(
    clippy::disallowed_methods,
    reason = "dial: svrngs's own API, proved before it is asked"
)]
pub async fn asked(api: &str, route: &str, token: &str, body: Option<String>) -> Asked {
    let away = |_: std::io::Error| Withheld::Away;
    let at = api.trim().trim_start_matches("http://");
    let at: SocketAddr = at.parse().map_err(|_| Withheld::Away)?;
    let connected = tokio::time::timeout(PROVE_WITHIN, tokio::net::TcpStream::connect(at));
    let stream = connected
        .await
        .map_err(|_| Withheld::Unanswered)?
        .map_err(away)?;
    let ends = crate::iroh::ends(&stream).map_err(away)?;
    let challenge = Challenge::drawn();
    let mut on = share::http_on(stream).await.ok_or(Withheld::Away)?;
    let post = |route| axum::http::Request::post(route).header("content-type", "application/json");
    let asked = format!(r#"{{"challenge":"{}"}}"#, challenge.0);
    let answer = share::sent::<ANSWERED_WITHIN>(&mut on, at.port(), post("/v1/proof"), asked);
    let answer = tokio::time::timeout(PROVE_WITHIN, answer).await.ok();
    let stop = route == crate::surface::STOP_ROUTE;
    let proved = proven(
        answer,
        &proof(token, &challenge, ends.local, ends.peer),
        stop,
    );
    tracing::debug!(target: "rails", %at, client = %ends.local, proved = ?proved.as_ref().map(|_| ()), "api: whether svrngs proved it holds the token on this connection and gave it a nonce, asked on it only if so");
    let code = ask(token, &proved?, ends.local, ends.peer);
    // hyper takes a second request only once the first has let it go.
    on.ready().await.map_err(|_| Withheld::Away)?;
    let method = if body.is_some() { "POST" } else { "GET" };
    let asked = post(route).method(method);
    let asked = asked.header("authorization", format!("Svrngs {code}"));
    // svrngs proved, so its answer is read whole, never cut short.
    let answer = share::sent::<{ usize::MAX }>(&mut on, at.port(), asked, body.unwrap_or_default());
    answer.await.ok_or(Withheld::Away)
}

/// What svrngs answered an ask ([`asked`]), its status and body, or why
/// it was sent none of the token.
pub type Asked = Result<(u16, Vec<u8>), Withheld>;

/// Why svrngs's command sent none of its token to what answers at the
/// address svrngs wrote ([`asked`]): a closed set (AGENTS 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Withheld {
    /// Nothing takes a connection there, or answers on it: svrngs isn't
    /// running.
    Away,
    /// A svrngs of another [`build`]: the one its proof names, or none if too old to name it; at 404 maybe not svrngs,
    /// which only the data dir's lock tells.
    Another(Option<String>),
    /// Nothing answered the challenge within [`PROVE_WITHIN`].
    Unanswered,
    /// What answers is not svrngs proving, on this connection, that it
    /// holds the token.
    Unproven,
}

/// Why svrngs answers a program not as its person: a closed set (AGENTS 9), each in words that say what to do instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unasked {
    /// svrngs's token itself, sent as a key ([`Bearer::asked`]).
    #[error("svrngs doesn't take its token from a program any more: ask through `svrngs ask <route>`, or apps/client/svrngs.mjs, as `svrngs guide` shows")]
    Bearer,
    /// svrngs's token itself at a lend's address, where a program that can't ask with a code uses the lend by Play
    /// (`crate::play`).
    #[error("svrngs doesn't take its token from a program any more. To use what's lent here from a program, press {} on it on your home page, and give the program any text as its key; or, from JavaScript, ask through apps/client/svrngs.mjs, which asks as you at a lend's address too", crate::play::word())]
    BearerAtALend,
    /// More than one `Authorization`, so none of them is taken.
    #[error("this request sends more than one Authorization header, so svrngs takes none of them: send one, the code for this connection, as `svrngs ask` and apps/client/svrngs.mjs do")]
    Twice,
    /// No code, or a credential of another kind, at the record.
    #[error("svrngs answers a program here only as you: ask through `svrngs ask <route>`, or apps/client/svrngs.mjs, each of which asks with a code made for its own connection")]
    Nothing,
    /// A code on a connection that nothing was proved on.
    #[error("nothing was proved on this connection, so svrngs takes no code on it: POST /v1/proof on it first, then ask on it, as `svrngs ask` and apps/client/svrngs.mjs do")]
    Unproved,
    /// A code made for another connection, or for this one before its
    /// last proof.
    #[error("this code was made for another connection, or before svrngs's last proof on this one: ask with the code for this connection's last proof, as `svrngs ask` and apps/client/svrngs.mjs do")]
    Elsewhere,
}

impl Unasked {
    /// Its refusal, `unproven` ([`gated`]): `no_bearer` for a Bearer, `no_code` for the rest.
    fn refused(self) -> Response {
        let bearer = matches!(self, Self::Bearer | Self::BearerAtALend);
        gated(if bearer { NoBearer } else { NoCode }, self)
    }
}

/// How long the command waits for svrngs to take its connection and prove itself: well past a start (~300 ms on a Mac,
/// 2026-11-21) or a loaded pause.
pub const PROVE_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// 32 fresh random bytes as 64 lowercase hex: a client's challenge per connection and the nonce svrngs gives with its
/// proof. Anything else is refused.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Challenge(String);

impl Challenge {
    /// Drawn fresh.
    #[expect(clippy::disallowed_methods, reason = "a challenge or a nonce drawn")]
    fn drawn() -> Self {
        let mut drawn = [0u8; 32];
        // As kept_token: getrandom failing is a host with no entropy.
        getrandom::fill(&mut drawn).expect("failed to draw a challenge or a nonce");
        Self(hex::encode(drawn))
    }
}

impl TryFrom<String> for Challenge {
    type Error = &'static str;
    fn try_from(hex: String) -> Result<Self, Self::Error> {
        let fits = hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        fits.then_some(Self(hex)).ok_or("not 64 lowercase hex")
    }
}

/// svrngs's proof it holds `token`: HMAC-SHA256 over the challenge and the connection's two ends, so a proof for a
/// relay's connection proves nothing.
pub fn proof(token: &str, challenge: &Challenge, client: SocketAddr, server: SocketAddr) -> String {
    mac(token, "proof", challenge, (client, server))
}

/// The code a program asks with: HMAC-SHA256 over this connection's nonce and ends, sent as `Authorization: Svrngs
/// <code>`; void elsewhere or reproved.
pub fn ask(token: &str, nonce: &Challenge, client: SocketAddr, server: SocketAddr) -> String {
    mac(token, "ask", nonce, (client, server))
}

/// HMAC-SHA256 under `token`, trimmed, over `svrngs <what> v1\n<fresh>\n<client>\n<server>` in hex; `what` keeps a
/// proof and a code apart.
fn mac(token: &str, what: &str, fresh: &Challenge, ends: (SocketAddr, SocketAddr)) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token.trim().as_bytes());
    let message = format!("svrngs {what} v1\n{}\n{}\n{}", fresh.0, ends.0, ends.1);
    hex::encode(ring::hmac::sign(&key, message.as_bytes()))
}

/// What svrngs's answer to a challenge says, compared in constant time to this connection's proof. A proof naming
/// another build is taken only with `any`.
fn proven(
    answer: Option<Option<(u16, Vec<u8>)>>,
    wanted: &str,
    any: bool,
) -> Result<Challenge, Withheld> {
    let (status, said) = answer.ok_or(Withheld::Unanswered)?.ok_or(Withheld::Away)?;
    let said: serde_json::Value = serde_json::from_slice(&said).unwrap_or_default();
    let shown = said["proof"].as_str().unwrap_or_default().as_bytes();
    (status != 404)
        .then_some(())
        .ok_or(Withheld::Another(None))?;
    let proved = status == 200 && crate::oidc::provider::same(shown, wanted.as_bytes());
    proved.then_some(()).ok_or(Withheld::Unproven)?;
    let theirs = said["build"].as_str().map(String::from);
    let nonce = serde_json::from_value(said["nonce"].clone()).ok();
    let ours = any || theirs.as_deref() == Some(build().as_str());
    nonce.filter(|_| ours).ok_or(Withheld::Another(theirs))
}

/// This build: release and the commit build-release.sh built it from (none by hand). The command asks only its own
/// build, never an older one running.
pub fn build() -> String {
    let release = env!("CARGO_PKG_VERSION");
    option_env!("SVRNGS_COMMIT").map_or(release.into(), |c| format!("{release} ({c})"))
}

/// `POST /v1/proof`: a keyed proof over the client's challenge and this connection's ends, a fresh nonce for its codes,
/// and the build. Refused to pages.
async fn proved(State(token): State<Bearer>, request: Request) -> Response {
    let line = request.extensions().get::<Line>().cloned();
    let server = line.as_ref().and_then(|l| l.server);
    let ends = crate::session::peer(&request).zip(server);
    let body = axum::body::to_bytes(request.into_body(), 1024).await;
    let asked = serde_json::from_slice::<Challenged>(&body.unwrap_or_default());
    let asked = asked.ok().zip(ends).zip(line);
    tracing::debug!(target: "rails", ?ends, proved = asked.is_some(), "api: a proof that svrngs holds the token asked, made for this connection's two ends with a nonce for it alone in place of any before, or refused");
    let Some(((Challenged { challenge }, (client, server)), line)) = asked else {
        let why = "send {\"challenge\": \"<hex>\"}, 32 bytes you made for this connection as 64 lowercase hex characters";
        return gated(NoChallenge, why);
    };
    let nonce = Challenge::drawn();
    line.nonce.send_replace(Some(nonce.clone()));
    let proof = proof(token.secret(), &challenge, client, server);
    Json(serde_json::json!({ "proof": proof, "nonce": nonce.0, "build": build(), "contract": CONTRACT })).into_response()
}

/// What `POST /v1/proof` is asked.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Challenged {
    challenge: Challenge,
}

/// One API connection: svrngs's end (none if unreadable, and then nothing is proved) and its last proof's nonce, kept
/// for it alone. Dropped with it.
#[derive(Clone)]
pub struct Line {
    server: Option<SocketAddr>,
    nonce: tokio::sync::watch::Sender<Option<Challenge>>,
}

impl Line {
    /// A connection that reached svrngs at `server`, nothing proved on it yet.
    pub fn new(server: Option<SocketAddr>) -> Self {
        let nonce = tokio::sync::watch::Sender::new(None);
        Self { server, nonce }
    }
}

/// Marks a request asked with its own connection's code: asked as the person, as the record and a lend's origin take
/// it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AsYou;

/// The API's routes: the rail's, `apps`, `signin`, the proof, and by `Host` the home page and lends; all behind the one
/// loopback check, none to pages.
pub fn router(api: RailApi, apps: Router, signin: Router, pages: Pages, token: Bearer) -> Router {
    let (held, data) = (axum::middleware::from_fn(holds_the_token), api.clone());
    Router::new()
        // The ring rail's doors (FIVE_PROGRAMS fp-44): durable append, the log, and the live lane's local buffer half;
        // bodies mirror the daemon's `routes_rail`.
        .route("/v1/rail/append", post(crate::rail::append))
        .route("/v1/rail/log", get(crate::rail::log))
        .route(
            "/v1/rail/live",
            post(crate::rail::live_push).get(crate::rail::live_drain),
        )
        // svrngs: the group's people with their keys, from the register
        // (DESIGN §3), so an app needs no second source.
        .route(RAIL_PEOPLE, get(crate::rail::people))
        .route(CONTRACT_ROUTE, get(contract))
        .with_state(api)
        .merge(apps)
        .layer(held)
        .merge(signin)
        // svrngs: asked before a program sends the token, so asked without.
        .route("/v1/proof", post(proved).with_state(token.clone()))
        .layer(axum::middleware::from_fn(not_from_a_page))
        .layer(axum::middleware::from_fn_with_state(pages, to_a_lend))
        .layer(axum::middleware::from_fn_with_state(token, as_whom))
        // svrngs: every request's caller is asked too, so a listener that
        // ever served beyond loopback would still answer no one else.
        .layer(axum::middleware::from_fn(from_this_computer))
        .layer(axum::middleware::from_fn_with_state(data, contracted))
}

/// `GET /v1/contract`: the app contract, contract/svrngs.yaml, as this build holds it.
async fn contract() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/yaml")], DOCUMENT)
}

/// The contract's version on every answer of a route it names, the gate's too, none on svrngs's own, a page's or a
/// lend's; one going told so and counted.
async fn contracted(State(data): State<RailApi>, request: Request, next: Next) -> Response {
    let host = request.headers().get(header::HOST);
    let elsewhere = crate::home::named(host) || crate::origin::label_of(host).is_some();
    let path = request.extensions().get().map(MatchedPath::as_str);
    let asked = path.map(|p| format!("{} {p}", request.method()));
    let going = asked.as_deref().and_then(crate::going::of);
    let promised = !elsewhere && (path.is_some_and(|p| PATHS.contains(&p)) || going.is_some());
    tracing::debug!(target: "rails", ?path, promised, going = going.is_some(), "api: a route the app contract names, its answer told the contract's version, and one going told so and counted; svrngs's own, a page's or a lend's, none");
    let mut answer = told(next.run(request).await, promised);
    if let Some((name, since, _)) = going.filter(|_| !elsewhere) {
        crate::going::told(answer.headers_mut(), since);
        let now = crate::door::unix_now();
        crate::going::count(data.rail.root(), name, "a program", now);
    }
    answer
}

/// The home page's routes and the lends' origins ([`crate::home::router`]).
pub type Pages = (Router, Router);

/// The one dispatch by host: `svrngs.localhost` to the home page (sup-2), `<label>.localhost` to the lend's origin
/// (u5-2), anything else to the record.
async fn to_a_lend(State((home, lends)): State<Pages>, request: Request, next: Next) -> Response {
    use tower::ServiceExt;
    let host = request.headers().get(axum::http::header::HOST);
    let to = match () {
        _ if crate::home::named(host) => home,
        _ if crate::origin::label_of(host).is_some() => lends,
        _ => return next.run(request).await,
    };
    let Ok(answered) = to.oneshot(request).await;
    answered
}

/// The record is never served to a browser page (u5-2): `Origin` or `Sec-Fetch-Site` gets 403, since a browser on this
/// computer is a caller on loopback.
async fn not_from_a_page(request: Request, next: Next) -> Response {
    let Some(page) = page_of(request.headers()) else {
        return next.run(request).await;
    };
    tracing::warn!(target: "rails", page = ?page, path = %request.uri().path(), "api: refused — a page in a browser asked the record");
    let why = "the record is served to this computer's apps, not to a page in a browser";
    gated(FromAPage, why)
}

/// The one decider that a request is a browser page's: its `Origin` or `Sec-Fetch-Site` (Fetch Metadata). Node's
/// `fetch` sends only `Sec-Fetch-Mode`.
pub(crate) fn page_of(headers: &axum::http::HeaderMap) -> Option<&axum::http::HeaderValue> {
    let origin = headers.get(axum::http::header::ORIGIN);
    origin.or_else(|| headers.get("sec-fetch-site"))
}

/// The gate's refusal, the app contract's one shape: `word`, its finer word, under its `Kind` (door.rs `refuse_with`).
fn gated(word: GateWord, why: impl ToString) -> Response {
    let mut said = refusal(word.kind(), why.to_string());
    said.refused = Some(word.as_str());
    refuse_with(said)
}

/// A refusal of svrngs's own routes (home.rs, join.rs), in their own words and status: `{error, kind}`, no app's.
pub(crate) fn refuse(status: StatusCode, kind: &str, error: impl ToString) -> Response {
    let said = serde_json::json!({ "error": error.to_string(), "kind": kind });
    (status, Json(said)).into_response()
}

/// Decided once before any route (V1.13.3): the token itself or a stale code gets 401, so the token reaches no route or
/// log; its own code is [`AsYou`].
async fn as_whom(State(token): State<Bearer>, mut request: Request, next: Next) -> Response {
    let host = request.headers().get(axum::http::header::HOST);
    let lend = !crate::home::named(host) && crate::origin::label_of(host).is_some();
    let asked = token.asked(&request);
    tracing::debug!(target: "rails", ?asked, lend, path = %request.uri().path(), "api: what a program asked with: svrngs's token itself, refused; a code, taken as you only on the connection it was made for; or neither");
    match asked {
        Some(Ok(())) => drop(request.extensions_mut().insert(AsYou)),
        Some(Err(Unasked::Bearer)) if lend => return Unasked::BearerAtALend.refused(),
        Some(Err(why)) => return why.refused(),
        None => {}
    }
    next.run(request).await
}

/// Serves the record only to a program asking with its own connection's code (give-token); any other, a Bearer too,
/// gets 401 saying how to ask.
async fn holds_the_token(request: Request, next: Next) -> Response {
    let asked = request.extensions().get::<AsYou>().is_some();
    tracing::debug!(target: "rails", asked, path = %request.uri().path(), "api: whether the caller asked as you, with its own connection's code");
    if !asked {
        return Unasked::Nothing.refused();
    }
    next.run(request).await
}

/// Serves only a caller on this computer ([`check_loopback`]); elsewhere or unknown gets 403 naming why (DESIGN §3,
/// "Localhost is the trust boundary").
async fn from_this_computer(request: Request, next: Next) -> Response {
    let refused = |why: &str| gated(NotLoopback, why);
    let Some(addr) = crate::session::peer(&request) else {
        tracing::warn!(target: "rails", path = %request.uri().path(), "api: refused — the caller's address is unknown, so it cannot be shown to be on this computer");
        return refused(
            "the caller's address is unknown; the record is served to this computer's apps alone",
        );
    };
    if let Err(refusal) = check_loopback(addr) {
        tracing::warn!(target: "rails", caller = %addr, path = %request.uri().path(), "api: refused — the caller is not on this computer");
        return refused(&refusal.to_string());
    }
    tracing::debug!(target: "rails", caller = %addr, path = %request.uri().path(), "api: a caller on this computer");
    next.run(request).await
}

/// The bind guard, a function so its failing input is nameable without an iroh endpoint. The record is this computer's;
/// served elsewhere it is published.
pub fn check_loopback(listen: SocketAddr) -> Result<(), ApiError> {
    // svrngs: canonical first, so `::ffff:127.0.0.1` reads as the loopback
    // it is, where `Ipv6Addr::is_loopback` alone says no.
    let loopback = listen.ip().to_canonical().is_loopback();
    loopback.then_some(()).ok_or(ApiError::NotLoopback(listen))
}

/// The API being served, on the address it is bound to (port `0` included). Dropping it stops each listener.
pub struct Serving {
    /// Where an app on this computer reaches the API.
    pub addr: SocketAddr,
    pub(crate) _tasks: Vec<AbortOnDropHandle<()>>,
}

/// A loopback listener not yet served: bound before the endpoint so a refused address leaves none open; served once the
/// live lane's transport exists.
pub struct Bound {
    /// The address asked's, then, for 127.0.0.1's, ::1's at its port.
    listeners: Vec<tokio::net::TcpListener>,
    /// Where it listens.
    pub addr: SocketAddr,
}

/// Binds loopback; on 127.0.0.1 also ::1 at the same port, as Mac and Linux resolve `<label>.localhost` to ::1 first,
/// so no other account answers there.
pub async fn bind(listen: SocketAddr) -> Result<Bound, ApiError> {
    check_loopback(listen)?;
    let mut listeners = vec![listening(listen)?];
    let addr = (listeners[0].local_addr()).map_err(|e| ApiError::Listen(listen, e))?;
    let six = SocketAddr::from((Ipv6Addr::LOCALHOST, addr.port()));
    if listen.is_ipv4() {
        match listening(six) {
            Ok(listener) => listeners.push(listener),
            Err(ApiError::Listen(_, e)) if alone(&e) => {
                tracing::warn!(target: "rails", %six, error = %e, "api: this computer has no IPv6, so svrngs listens on 127.0.0.1 alone, and no program here can listen at ::1")
            }
            Err(refused) => return Err(refused),
        }
    }
    Ok(Bound { listeners, addr })
}

/// [`bind`] at `listen`, or, where another program holds it, a free port this run: never refused, never kept (FIXED_PORT).
pub async fn bind_or_free(listen: SocketAddr) -> Result<Bound, ApiError> {
    match bind(listen).await {
        Err(ApiError::Taken(at)) => {
            tracing::warn!(target: "rails", %listen, %at, "api: another program holds where its person chose svrngs listens, so it listens at a free port this run, the choice kept");
            bind(SocketAddr::new(listen.ip(), 0)).await
        }
        bound => bound,
    }
}

/// Whether to start on 127.0.0.1 alone: only without IPv6 (`EAFNOSUPPORT`, 97 Linux, 47 Mac). Any other ::1 refusal
/// stops start: another could take it.
pub(crate) fn alone(e: &std::io::Error) -> bool {
    e.raw_os_error() == Some(if cfg!(target_os = "macos") { 47 } else { 97 })
}

/// Binds `listen` alone, as tokio does, or refuses by name. On Linux binds IPv6 while off (`IPV6_FREEBIND`, 4.15), so
/// svrngs holds ::1 from the start.
fn listening(listen: SocketAddr) -> Result<tokio::net::TcpListener, ApiError> {
    let refused = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::AddrInUse => ApiError::Taken(listen),
        _ => ApiError::Listen(listen, e),
    };
    let socket = match listen {
        SocketAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        SocketAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    };
    let socket = socket.map_err(refused)?;
    // As tokio's own bind: never on Windows, where it lets another account bind this address too.
    #[cfg(not(windows))]
    socket.set_reuseaddr(true).map_err(refused)?;
    #[cfg(target_os = "linux")]
    if listen.is_ipv6() {
        (socket2::SockRef::from(&socket).set_freebind_v6(true)).map_err(refused)?;
    }
    socket.bind(listen).map_err(refused)?;
    socket.listen(1024).map_err(refused)
}

/// Serve `router` ([`router`]'s) on what [`bind`] bound, each listener,
/// each connection's requests told their connection ([`Line`]) and its
/// caller.
pub fn serve(router: Router, bound: Bound) -> Serving {
    use tower::Layer as _;
    let Bound { listeners, addr } = bound;
    tracing::info!(target: "rails", %addr, listeners = listeners.len(), "api: serving the record to this computer's apps, on 127.0.0.1 and on ::1 where it has one");
    let serving = |listener: tokio::net::TcpListener| {
        let routes = router.clone();
        let made = tower::service_fn(move |conn: IncomingStream<'_, TcpListener>| {
            let line = axum::Extension(Line::new(conn.io().local_addr().ok()));
            let caller = axum::Extension(axum::extract::ConnectInfo(*conn.remote_addr()));
            let routes = caller.layer(line.layer(routes.clone()));
            std::future::ready(Ok::<_, std::convert::Infallible>(routes))
        });
        let served = axum::serve(listener, made);
        AbortOnDropHandle::new(tokio::spawn(async move {
            if let Err(e) = served.await {
                tracing::error!(target: "rails", error = %e, "api: listener stopped");
            }
        }))
    };
    let _tasks = listeners.into_iter().map(serving).collect();
    Serving { addr, _tasks }
}

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;
