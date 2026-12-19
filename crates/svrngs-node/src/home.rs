// SPDX-License-Identifier: AGPL-3.0-or-later
//! The home page at `http://svrngs.localhost:<port>/`: answers only itself, shows the person's groups and lends, writes
//! only their acts (DESIGN §3).

#[cfg(unix)]
pub(crate) mod keeping;

use axum::extract::{rejection::JsonRejection, Query, Request, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Form, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::num::NonZeroU16;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use svrngs_core::link::{client_link, https_link, Link, Origin};
use svrngs_core::pass::Label;

use crate::borrow::Borrow;
use crate::door::choices::{own_choices, own_choose, Said, Saying};
use crate::door::{refuse, Kind, PASS_HEADER, REFUSED_HEADER};
use crate::folder::carried::Handled;
use crate::folder::FolderAsk;
use crate::iroh::Contact;
use crate::join::{Entered, NotJoined};
use crate::lend::Raw;
use crate::lend::{self, Audience, LendName, Program, Source::Port};
use crate::node::Asking;
use crate::origin::Serving;
use crate::plan::{self, run, Availability, Done};
use crate::publication::Request as InGroup;
use crate::redeem::AskTerms;
use crate::ring_routes::err;
use crate::share::{self, Share, ShareRefusal};
use crate::source::disk;

/// The home page's host, before its port.
const HOST: &str = "svrngs.localhost";

/// What a lend's change that could not be written says.
const UNCHANGED: &str = "that cannot be changed on this computer";

const POLICY: &str = "default-src 'self'; frame-ancestors 'none'";

/// The opener policy's header, which `http` names no constant for.
const COOP: &str = "cross-origin-opener-policy";

/// What every home page answer carries: its policy, pinned in scripts/trust_floor.txt, and COOP same-origin, so no
/// other origin holds a handle on it.
const HEADS: [(&str, &str); 2] = [("content-security-policy", POLICY), (COOP, "same-origin")];

/// When a person joined, as the page shows and `svrngs remove --joined` takes it: local time with offset, so a repeated
/// hour is one instant (#126).
pub const WHEN: &str = "%Y-%m-%d %H:%M:%S %z";

/// A page file's text: embedded in a release; a debug build reads it as asked, so `cargo dev` serves an edit unbuilt.
#[cfg(not(debug_assertions))]
macro_rules! text {
    ($file:literal) => {
        include_str!($file)
    };
}
#[cfg(debug_assertions)]
macro_rules! text {
    ($file:literal) => {
        read(concat!(env!("CARGO_MANIFEST_DIR"), "/src/", $file))
    };
}

/// The home page's built-in files: one table of path, type and body; its modules are [`module`]'s, any other path 404
/// (tests/home.rs).
macro_rules! served {
    ($($path:literal $kind:literal $body:literal)*) => {
        Router::new()$(.route($path, get(|| async { ([(header::CONTENT_TYPE, $kind)], text!($body)) })))*
    };
}

/// The page's look.css, which the shelf brings beside each app (carried.rs `bring`): read as [`text`] reads it.
pub(crate) fn look() -> std::borrow::Cow<'static, str> {
    text!("home/look.css").into()
}

/// A debug build's page file, read from this checkout; one gone is said where it would show, never served as blank.
#[cfg(debug_assertions)]
fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| {
        tracing::warn!(target: "home", path, error = %e, "home: a debug build's page file is read from its checkout, and could not be");
        format!("a debug build reads {path} from its checkout: {e}")
    })
}

/// The module folders by route, each its place under this crate; and a release's modules, by route and name (build.rs).
type Modules = (
    &'static [(&'static str, &'static str)],
    &'static [((&'static str, &'static str), &'static str)],
);
const MODULES: Modules = include!(concat!(env!("OUT_DIR"), "/modules.rs"));

/// `/<at>/<name>`, a module of the page: a release's embedded, a debug build's read from its folder; a name not plain
/// lowercase `.js` is 404.
async fn module(
    axum::extract::Path((at, name)): axum::extract::Path<(String, String)>,
) -> Response {
    let plain = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let folder = MODULES.0.iter().find(|(a, _)| *a == at);
    let folder = folder.filter(|_| name.strip_suffix(".js").is_some_and(plain));
    #[cfg(not(debug_assertions))]
    let text = folder.and_then(|_| {
        MODULES
            .1
            .iter()
            .find(|(k, _)| *k == (at.as_str(), name.as_str()))
            .map(|m| m.1)
    });
    #[cfg(debug_assertions)]
    let text = folder.and_then(|(_, place)| {
        std::fs::read_to_string(format!("{}/{place}/{name}", env!("CARGO_MANIFEST_DIR"))).ok()
    });
    tracing::debug!(target: "home", at, name, found = text.is_some(), "home: a module of the page, by its folder and plain name, or 404");
    let Some(text) = text else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ([(header::CONTENT_TYPE, "text/javascript")], text).into_response()
}

/// Whether `host` names the home page, at any port: [`only_itself`] holds
/// it to this listener's.
pub(crate) fn named(host: Option<&HeaderValue>) -> bool {
    let host = host.and_then(|h| h.to_str().ok()).unwrap_or_default();
    host.split(':')
        .next()
        .is_some_and(|h| h.eq_ignore_ascii_case(HOST))
}

/// The home page's address, with the record API listening on `port`: the
/// one form the command and the node say it in.
pub fn address(port: u16) -> String {
    format!("http://{HOST}:{port}/")
}

/// What the home page and the command say when svrngs is at `bound`, not its `chosen` port: the line, and its command.
// An older install's own port is said nowhere: no nag for a person lending to no team.
pub fn elsewhere(chosen: u16, bound: u16, holder: Option<&str>) -> Option<(String, String)> {
    if chosen != bound {
        let holder = holder.unwrap_or("another program");
        return Some((format!("Port {chosen}, where you keep svrngs, is held by {holder}, so svrngs is at {} for now, and so is what you lend: sign-in callbacks set for port {chosen} won't match. Choose another port with `svrngs port <n>`, or once {holder} lets go of it, go back with:", address(bound)), "svrngs restart".into()));
    }
    None
}

/// `GET /port`: [`elsewhere`]'s line, naming what holds the chosen port, or none; a choice that can't be read is said.
async fn port(State(at): State<Asking>) -> Response {
    let (bound, chosen) = (at.host.api_port, crate::api::CHOSEN_FILE);
    let chosen = match crate::api::read_address(&at.door.data_dir.join(chosen)) {
        Ok(chosen) => chosen.map_or(bound, |c| c.port()),
        Err(e) => {
            tracing::warn!(target: "home", error = %e, "home: refused — where its person chose svrngs listens cannot be read");
            return refuse(Kind::Fault, "it cannot read where you chose svrngs listens");
        }
    };
    let holder = match chosen != bound {
        true => Some(at.host.transport.answering(Raw::Tcp, chosen, None).await),
        false => None,
    };
    let holder = holder.and_then(|read| read.ok()?.holder());
    let said = elsewhere(chosen, bound, holder.as_deref());
    tracing::debug!(target: "home", chosen, bound, ?holder, said = said.is_some(), "home: where svrngs listens, said only when not at its chosen port");
    Json(said.map(|(said, run)| serde_json::json!({ "said": said, "run": run }))).into_response()
}

/// `GET /going`: who here uses what the app contract marks going, and how to move off it (going.rs `shown`).
async fn going(State(at): State<Asking>) -> Result<Json<Vec<serde_json::Value>>, Response> {
    let shown = crate::going::shown(&at.door.data_dir);
    let why = |e| format!("it cannot read who uses what is going: {e}");
    shown.map(Json).map_err(|e| refuse(Kind::Fault, why(e)))
}

/// The home page's routes and the lends' origins beside them; the API's one dispatch by host picks between them
/// ([`crate::api::router`]).
pub(crate) fn router(at: Asking, rail: crate::rail::RailApi, direct: PathBuf) -> (Router, Router) {
    let page = || async { axum::response::Html(text!("home/index.html")) };
    let home = served! {
        "/home.js" "text/javascript" "home/home.js"
        "/question.js" "text/javascript" "home/question.js"
        "/contract.js" "text/javascript" "home/contract.js"
        "/look.css" "text/css" "home/look.css"
        "/favicon.svg" "image/svg+xml" "../../../docs/brand/favicon.svg"
    }
    .route("/{at}/{name}", get(module))
    .route("/", get(page))
    .route("/ask", get(page))
    .route("/to", get(to))
    .route("/choices", get(choices).post(choose))
    .route("/reaching", get(reached).post(reaching))
    .route("/lent", get(lent).post(change))
    .route(
        crate::source::page::ROUTE,
        get(crate::source::page::stands).post(crate::source::page::press),
    )
    .route("/running", get(running).post(lend_one))
    .route("/running/confirm", axum::routing::post(lend_one))
    .route("/link", axum::routing::post(link))
    .route("/connection", axum::routing::post(connection))
    .route(
        "/publication",
        get(crate::publication::status).post(crate::publication::publish),
    )
    .route(
        "/publication/close",
        axum::routing::post(crate::publication::close),
    )
    .route("/visits", axum::routing::post(stop))
    .route("/slots", axum::routing::post(slots))
    .route("/asks", get(waiting).post(let_in))
    .route("/asks/terms", get(terms).post(set_terms))
    .route("/folder", axum::routing::post(open))
    .route("/folder/stop", axum::routing::post(unshare_folder))
    .route("/folder/keep", axum::routing::post(keep_version))
    .route("/update", get(update_check).post(update_apply))
    .route("/port", get(port))
    .route("/going", get(going))
    .route("/shelf", axum::routing::post(crate::folder::bring))
    .route("/runs", axum::routing::post(crate::folder::yes))
    .route("/group", get(namesakes).post(found))
    .route("/join", get(asked).post(join))
    .with_state(at.clone())
    .merge(crate::node::keeping(true, &at))
    .merge(crate::api::people(rail))
    .merge(crate::surface::router(at.clone()))
    .merge(crate::removal::router(at.clone()))
    .merge(crate::room::route::router(at.clone()))
    .merge(crate::webrtc::direct::router(direct))
    .merge(crate::play::router(at.clone()))
    .layer(axum::middleware::from_fn_with_state(
        at.clone(),
        only_itself,
    ));
    (home, crate::origin::router(at))
}

/// The home page's one rule (the module doc), and its [`HEADS`] on every
/// answer.
async fn only_itself(State(at): State<Asking>, mut req: Request, next: Next) -> Response {
    let own = format!("{HOST}:{}", at.host.api_port);
    let ([site, mode, origin, host], own_page) = crate::origin::fetch(req.headers());
    let at_own = host.is_some_and(|h| h.eq_ignore_ascii_case(&own));
    let reads = matches!(*req.method(), Method::GET | Method::HEAD);
    let own_write =
        site == Some("same-origin") && origin.is_some_and(|o| o == format!("http://{own}"));
    let answers = at_own && if reads { own_page } else { own_write };
    let public = || at.sessions.public(crate::session::HOME, &req);
    if let Some(answer) = at_own.then(public).flatten() {
        return (HEADS, answer).into_response();
    }
    let shown = at.sessions.shown(&req, crate::session::HOME);
    let opening = at_own && req.uri().path() == crate::session::OPEN_PATH;
    tracing::debug!(target: "home", path = %req.uri().path(), method = %req.method(), at_own, ?site, ?mode, ?origin, answers, ?shown, opening,
        "home: answered only to an open, then only with its session or the token, from itself, a typed address or, to read, a navigation");
    let intent = crate::session::text(req.headers(), crate::session::INTENT) == "yes";
    let closed = || refuse(Kind::Closed, "this page answers only itself");
    let answer = if opening {
        let from = crate::session::peer(&req);
        let ours = at.sessions.ours(from, &*at.host.transport).await;
        at.sessions.redeem(crate::session::HOME, &req, ours)
    } else if shown == crate::session::Shown::Neither {
        tracing::debug!(target: "home", path = %req.uri().path(), "home: refused — neither its session's proof nor the token");
        at.sessions.refused("")
    } else if !answers {
        tracing::debug!(target: "home", path = %req.uri().path(), ?site, ?origin, "home: refused — not from itself, a typed address or, to read, a navigation");
        closed()
    } else if shown == crate::session::Shown::Token || reads {
        next.run(req).await
    } else if !intent {
        tracing::debug!(target: "home", path = %req.uri().path(), "home: refused — a write its session proved, without its own page's intent");
        closed()
    } else if !at.sessions.body_matches(&mut req).await {
        tracing::debug!(target: "home", path = %req.uri().path(), "home: refused — a write whose body is not the one its proof signed");
        closed()
    } else {
        next.run(req).await
    };
    (HEADS, answer).into_response()
}

/// `POST /connection`, "Check the connection": this computer's fallback asked now, a round fired, and This computer's
/// address saying what happened.
async fn connection(State(at): State<Asking>) -> Redirect {
    let said = at.host.check_now().await;
    at.door.folders.nudge.notify_one();
    Redirect::to(&format!("/?view=computer&{said}"))
}

/// What the person says of an app on a lend.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choosing {
    lend: Label,
    app: Label,
    said: Said,
}

/// `POST /choices`: the person's yes or stop, kept by the lend's door.
async fn choose(State(at): State<Asking>, Json(c): Json<Choosing>) -> Response {
    say(&at, &c.lend, c.app, c.said, None).await
}

/// The app the person opens from its button on this page, or stops from
/// "Security", `said` stop.
#[derive(Deserialize)]
struct Opening {
    app: Label,
    said: Option<Said>,
    /// The lends its open showed and left ticked, labels apart by spaces.
    reads: Option<String>,
    /// The lends its open showed and the person unticked, the same way.
    left: Option<String>,
    /// Of those ticked, the lends ticked apart for it to send to, the same
    /// way (svrn-docs `rings/current/CONTRACTS.md` §6.6).
    sends: Option<String>,
}

/// `POST /reaching`: the person's yes to the app reaching others' lends as them, then the app's page; or its Stop, held
/// from the app's next request.
async fn reaching(State(at): State<Asking>, Form(o): Form<Opening>) -> Response {
    let said = o.said.unwrap_or(Said::Yes);
    // A word no label parses (a tab from before a yes named lends, posting
    // kinds) names no lend: the yes covers less, never more.
    let labels = |field: Option<String>| -> Vec<Label> {
        (field.iter())
            .flat_map(|f| f.split_whitespace())
            .filter_map(Label::parse)
            .collect()
    };
    let told = (said, labels(o.reads), labels(o.left), labels(o.sends));
    let named = (told.1.len(), told.2.len(), told.3.len());
    let kept = crate::door::choices::own_reaching(&at.door, o.app.clone(), told).await;
    tracing::debug!(target: "home", app = %o.app, ?said, ?named, status = kept.status().as_u16(), "home: an app opened from its button or stopped, what was said kept");
    if !kept.status().is_success() {
        return kept;
    }
    let to = match said {
        Said::Yes => at.sessions.open(o.app.as_str(), None),
        Said::Stop => "/?view=computer&stopped".into(),
    };
    Redirect::to(&to).into_response()
}

/// A lend the page opens, at a path there.
#[derive(Deserialize)]
struct To {
    lend: Label,
    at: Option<String>,
}

/// `GET /to?lend=&at=`: the lend opened from this page at its origin, with a code for that origin alone that becomes
/// its session there (give-session).
async fn to(State(at): State<Asking>, Query(t): Query<To>) -> Redirect {
    Redirect::to(&at.sessions.open(t.lend.as_str(), t.at.as_deref()))
}

/// `GET /reaching`: what the person said of each app reaching others' lends, and when, for "Security"; nothing on a
/// computer in no group.
async fn reached(State(at): State<Asking>) -> Response {
    let answered = match crate::door::choices::reachings(&at.door) {
        Ok(kept) => Json(kept).into_response(),
        Err(r) if r.status() == StatusCode::FORBIDDEN => {
            Json(serde_json::json!({})).into_response()
        }
        Err(refused) => refused,
    };
    tracing::debug!(target: "home", status = answered.status().as_u16(), "home: what was said of apps reaching others' lends, asked");
    answered
}

/// What `/update` answers, its one field said once.
fn update_state(state: &str) -> Response {
    Json(serde_json::json!({ "state": state })).into_response()
}

/// `GET /update`: whether a newer svrngs is offered; `unknown` when unjudgeable, never `current`; `held` when its
/// release is refused; or `packaged`.
async fn update_check(State(at): State<Asking>) -> Response {
    match crate::update::check(&at.door.data_dir).await {
        Ok(crate::update::Check::Current) => update_state("current"),
        Ok(crate::update::Check::Available) => update_state("available"),
        // A package updates this svrngs, or it keeps no page to update from (built from source): the page offers
        // nothing and has nothing to retry.
        Ok(crate::update::Check::Packaged(_)) | Err(crate::update::UpdateError::NoPage) => {
            update_state("packaged")
        }
        Err(e) => {
            let state = if e.judged() { "held" } else { "unknown" };
            tracing::debug!(target: "home", error = %e, state, "home: an update cannot be judged, or the page's release was refused");
            Json(serde_json::json!({ "state": state, "why": e.to_string() })).into_response()
        }
    }
}

/// `POST /update`: the page's release put in place, then this node stopped so its replacement starts as the new binary;
/// a refusal keeps it and says why.
async fn update_apply(State(at): State<Asking>) -> Response {
    match crate::update::apply(&at.door.data_dir).await {
        Ok(crate::update::Outcome::Current) => update_state("current"),
        Ok(crate::update::Outcome::Packaged(_)) => update_state("packaged"),
        Ok(crate::update::Outcome::Updated) => {
            tokio::spawn(async {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                crate::update::replaced();
            });
            update_state("updated")
        }
        Err(e) => {
            tracing::debug!(target: "home", error = %e, judged = e.judged(), "home: an update was refused");
            let status = if e.judged() {
                StatusCode::CONFLICT
            } else {
                StatusCode::SERVICE_UNAVAILABLE
            };
            err(status, e.to_string())
        }
    }
}

/// What the person changes of a lend this computer lends.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Changing {
    lend: LendName,
    to: LendChange,
    /// Its lender's yes to what the change asked first (`{"confirm": words}`): a limit that pauses sharing while
    /// they use it ([`lend::pauses`]).
    #[serde(default)]
    yes: bool,
}

/// A closed set (AGENTS 9) of lend changes: limit, groups (LENDING_SCOPE), readers' account, or unlent. No `Debug`, so
/// a typed password is never traced.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum LendChange {
    Limit(Option<NonZeroU16>),
    /// The groups it is lent to, by stable ID: an audience-only edit that
    /// keeps its secret, sign-in client and choices (SCOPE_PARALLEL.md).
    Groups(Vec<String>),
    /// The lender turns on signing people in with svrngs for it.
    #[serde(rename = "sign-in")]
    SignIn,
    /// The account apps reading it are let in as, for one sign-in now.
    Readers {
        name: String,
        password: String,
    },
    /// The key apps reading it are let in with, kept as pasted.
    Key(String),
    /// A header its door adds to each request, kept as typed, where
    /// `svrngs share` would ask one (`share::adds_headers`); an empty value
    /// stops adding it.
    Header {
        name: String,
        value: String,
    },
    /// Whether it is for programs ([`lend::Terms::for_programs`]).
    #[serde(rename = "for-programs")]
    ForPrograms(bool),
    /// Its lender's yes to the sends its shipped terms say and it lacks
    /// ([`share::unsent`]), said on its row: added in place, its keys and
    /// so its links kept.
    Sends,
    Stop,
    /// Lend to a group, Stop lending and New link (LENDING_CLUB_BORROW.md): the group's name, the library's for a link,
    /// whether the listed key goes first.
    Borrow(Borrowing),
    /// How many computers holding a group's link may have an answer open
    /// at once, none for no limit ([`lend::Key::at_once`]; B4).
    #[serde(rename = "at-once")]
    AtOnce(String, Option<NonZeroU16>),
    /// Its lender using it themselves until then, or done ([`lend::Mine`]).
    Mine(Option<lend::Back>),
    /// The lend whose set it goes with, or none to stand alone (GIVE §6.1 #7): asked first, then its yes.
    With(Option<LendName>),
    /// When it ends, none for until its lender stops it, and whether each person's amounts start again with it.
    Ends(Option<i64>, bool),
    /// Each person's allowance of a measure, none to stop counting it ([`lend::Allowance`]).
    Allowance(lend::Measure, Option<std::num::NonZeroU64>),
    /// A new balance for each person's allowance of a measure: what they used before counts no longer.
    Reset(lend::Measure),
    /// A condition on a reading its service declared, none to drop it ([`lend::Condition`]).
    Condition(lend::Reading, Option<lend::Bound>),
}

/// `GET /lent`: what this computer lends, each limit and use as a member is told it, and which sign in with svrngs;
/// never their secret (SIGN_IN §5).
async fn lent(State(at): State<Asking>) -> Response {
    let lent = crate::door::offered(&at.door, true, None).await;
    let (lent, all) = match (lent, lend::all(&at.door.data_dir)) {
        (Ok(lent), Ok(all)) => (lent, all),
        (Err(refused), _) => return refused,
        (_, Err(e)) => return unread("it cannot read what you lend already", &e),
    };
    let all: Vec<_> = all.into_iter().flatten().collect();
    let signing: Vec<_> = (all.iter().filter(|l| l.terms.sign_in_with_svrngs.is_some()))
        .map(|l| l.name.to_string())
        .collect();
    let (mut readers, mut headers) = (serde_json::Map::new(), serde_json::Map::new());
    let (mut borrowing, mut sharing, mut proposed) =
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut devices = BTreeMap::new();
    let (home, dir) = (crate::folder::home(), &at.door.data_dir);
    for l in &all {
        // Each group a lend's keys let in, with its limit and use, `null` when unreadable; never a key or a computer
        // (B7); plus each unallowed `sends:` path.
        let unsent = share::unsent(l);
        for k in &l.terms.keys {
            let used = at.door.using.used((l.name.clone(), Some(k.since())));
            let line = serde_json::json!({ "name": k.name, "at_once": k.at_once, "used": used.await, "unsent": unsent });
            borrowing.entry(&l.name).or_insert_with(Vec::new).push(line);
        }
        sharing.extend(plan::shared_while(l).map(|said| (&l.name, said)));
        // What an agent's share proposed for a lend's code not shown, by its folder: in its lender's own list alone.
        let offer = (l.terms.source.is_none()).then(|| disk::proposed(dir, &l.name));
        let shown = |p: crate::source::Proposed| disk::shown(&p.folder, home.as_deref());
        proposed.extend(offer.flatten().map(|p| (&l.name, shown(p))));
        devices.extend(l.device().map(|(_, d)| (&l.name, d.short())));
        // How apps read each, by its groups' own terms as well as svrngs's; a
        // lend whose groups' terms can't be read says why in their place.
        let (terms, by) = match terms_of(&at, l).await {
            Ok(read) => read,
            Err(why) => {
                readers.insert(l.name.to_string(), serde_json::json!({ "why": why }));
                continue;
            }
        };
        if share::adds_headers(l, &terms) {
            let kept =
                crate::declared::read_declared_in(&lend::secret_dir(&at.door.data_dir, &l.name));
            headers.insert(
                l.name.to_string(),
                kept.into_iter().map(|(header, _)| header).collect(),
            );
        }
        let kept = lend::readers_dir(&at.door.data_dir, &l.name).exists();
        let key = share::key_of(&l.kind, &terms).is_some();
        let signs = share::accounts_of(&l.kind, &terms);
        let shipped = share::accounts_of(&l.kind, "");
        // Said as who wrote them only where they are not what svrngs ships.
        let by = Some(by).filter(|_| signs != shipped).unwrap_or_default();
        let said = serde_json::json!({ "kept": kept, "signs": signs, "key": key, "by": by });
        let read = key || share::readers_of(&l.kind, &terms).is_some();
        tracing::debug!(target: "home", lend = %l.name, read, by, "home: how apps read a lend, by its groups' terms and svrngs's, or why those can't be read");
        readers.extend(read.then(|| (l.name.to_string(), said)));
    }
    let usage = at
        .door
        .using
        .activity()
        .await
        .inspect_err(|why| {
            tracing::warn!(target: "home", why, "home: shared HTTP activity cannot be read");
        })
        .ok();
    Json(serde_json::json!({ "lent": lent, "signing": signing, "readers": readers, "headers": headers, "sharing": sharing, "borrowing": borrowing, "usage": usage, "proposed": proposed, "devices": devices }))
        .into_response()
}

/// `POST /lent`: the person's change, written to the lend's declaration.
async fn change(State(at): State<Asking>, Json(c): Json<Changing>) -> Result<Response, Response> {
    let dir = &at.door.data_dir;
    let to = kind_of(&c.to);
    let done = match c.to {
        // Its limit, under its lock like every change, so it never restores an audience another narrowed
        // (LENDING_SCOPE); asked first if it would pause sharing.
        LendChange::Limit(limit) => match lend::limit(dir, &c.lend, limit, c.yes) {
            Ok(lend::Limited::Asks(words)) => {
                return Ok(Json(serde_json::json!({ "confirm": words })).into_response())
            }
            done => done.map(|l| l == lend::Limited::Set),
        },
        LendChange::Mine(back) => {
            let now = crate::door::unix_now().ok_or_else(|| refuse(Kind::Fault, UNCHANGED))?;
            lend::keep_mine(dir, &c.lend, back, now)
        }
        // A set's is its main's, as its groups and limit are (lend.rs `deciding`).
        LendChange::ForPrograms(on) => lend::deciding(dir, &c.lend).and_then(|name| {
            lend::mutate(dir, &name, |lend| {
                tracing::debug!(target: "lend", lend = %name, was = lend.terms.for_programs, now = on, "lend: whether it is for programs changed");
                lend.terms.for_programs = on;
            })
        }),
        LendChange::Sends => lend::mutate(dir, &c.lend, |lend| {
            tracing::debug!(target: "lend", lend = %c.lend, had = lend.terms.sends.len(), "lend: its lender's yes to the sends its shipped terms say, added in place");
            lend.terms.sends.extend(share::unsent(lend));
        }),
        LendChange::Groups(groups) => {
            chosen(&at, &groups)?;
            lend::set_audience(dir, &c.lend, groups)
        }
        // Goes with: joined to `main`'s set or alone, by `share --with`'s rules ([`share::set_of`]); said first.
        LendChange::With(main) => {
            let found = lend::read(dir, &c.lend);
            let Ok(Some(had)) = found else {
                return Err(unchanged_said(&c.lend, found.map(|_| false)));
            };
            let with = main.map_or(share::With::Alone, share::With::Main);
            let set = share::set_of(dir, (&c.lend, Some(&had)), Some(&with));
            let set = set.map_err(|e| set_said(&c.lend, e))?;
            let now = set.as_ref().map_or(&had.terms.audience, |m| &m.terms.audience);
            tracing::debug!(target: "home", lend = %c.lend, main = ?set.as_ref().map(|m| &m.name), yes = c.yes, "home: the set a lend goes with, said first, changed on its yes");
            if !c.yes {
                let words = share::set_changed(dir, (&c.lend, now), Some(&had), set.as_ref());
                return Ok(Json(serde_json::json!({ "confirm": words })).into_response());
            }
            lend::regroup(dir, &c.lend, set.map(|m| m.name))
        }
        // Only what something here counts: an allowance nobody holds would be a promise nobody keeps.
        LendChange::Allowance(measure, per_person) => match lend::read(dir, &c.lend) {
            Ok(Some(lent)) if !lent.counts().contains(&measure) => {
                tracing::debug!(target: "home", lend = %c.lend, ?measure, "home: refused — an allowance of what nothing here counts");
                return Err(refuse(Kind::Closed, "Nothing here counts that, so no allowance of it can be kept."));
            }
            _ => lend::mutate(dir, &c.lend, |lend| {
                let set = &mut lend.terms.allowances;
                let period = set.iter().find(|a| a.measure == measure).map_or(0, |a| a.period);
                set.retain(|a| a.measure != measure);
                let (reset, kept) = (lend::Reset::Explicit, measure.clone());
                set.extend(per_person.map(|per_person| lend::Allowance { measure: kept, per_person, reset, period }));
                tracing::debug!(target: "lend", lend = %c.lend, ?measure, ?per_person, period, "lend: each person's allowance changed, its balance kept");
            }),
        },
        // A condition on a reading its service declared, or none to drop it.
        LendChange::Condition(reading, bound) => match lend::read(dir, &c.lend) {
            Ok(Some(lent)) if !lent.terms.declares.readings.contains(&reading) => {
                tracing::debug!(target: "home", lend = %c.lend, ?reading, "home: refused — a condition on a reading its service does not take");
                return Err(refuse(Kind::Closed, "Its service doesn't read that, so no condition on it can be kept."));
            }
            _ => lend::mutate(dir, &c.lend, |lend| {
                lend.terms.conditions.retain(|c| c.reading != reading);
                let kept = bound.map(|bound| lend::Condition { reading: reading.clone(), bound });
                lend.terms.conditions.extend(kept);
                tracing::debug!(target: "lend", lend = %c.lend, ?reading, ?bound, "lend: a condition on its service's reading changed");
            }),
        },
        LendChange::Reset(measure) => lend::mutate(dir, &c.lend, |lend| {
            let set = lend.terms.allowances.iter_mut().filter(|a| a.measure == measure);
            set.for_each(|a| a.period += 1);
            tracing::debug!(target: "lend", lend = %c.lend, ?measure, "lend: each person's allowance reset by its lender");
        }),
        // A set's is its main's, as its limit is; one not after now is refused, never kept as ended at once.
        LendChange::Ends(ends, again) => match crate::door::unix_now() {
            Some(now) if ends.is_none_or(|at| at > now) => lend::deciding(dir, &c.lend).and_then(|main| {
                lend::mutate(dir, &main, |lend| {
                    tracing::debug!(target: "lend", lend = %main, was = ?lend.terms.ends, now = ?ends, again, "lend: its end changed, each person's amounts started again where its lender said so");
                    lend.terms.ends = ends;
                    lend.terms.allowances.iter_mut().filter(|_| again).for_each(|a| a.period += 1);
                })
            }),
            _ => Err(lend::LendError::Passed),
        },
        LendChange::Stop => {
            let off = |key, name| crate::room::owner::off(&at.room, key, name);
            crate::room::withdraw(dir, &at.host.actor, &c.lend, off).await
        }
        LendChange::SignIn => return sign_in(&at, &c.lend).await,
        LendChange::Borrow(asked) => return borrowing(&at, &c.lend, asked).await,
        LendChange::AtOnce(to, at_once) => lend::mutate(dir, &c.lend, |lend| {
            tracing::debug!(target: "lend", lend = %c.lend, key = to, ?at_once, "lend: how many computers a key lets in at once changed");
            let named = lend.terms.keys.iter_mut().filter(|k| k.name == to);
            named.for_each(|k| k.at_once = at_once);
        }),
        LendChange::Readers { name, password } => {
            return readers(&at, &c.lend, &name, &password).await
        }
        LendChange::Key(key) if key.trim().is_empty() => {
            return Err(refuse(Kind::Closed, "Paste the key first."));
        }
        LendChange::Key(key) => {
            let (lent, terms) = lent_with_terms(&at, &c.lend).await?;
            let how = share::key_of(&lent.kind, &terms);
            // Tried once on the lender's own service, checked; refused, not kept.
            if let (Port(port), Some((.., path))) = (lent.source.clone(), how) {
                let to = checked(&at, &lent).await?;
                let tried = share::tried(to, port, how, key.trim()).await;
                tracing::debug!(target: "home", lend = %c.lend, path, ?tried, "home: a pasted key tried on the lend's service");
                share::key_said(&lent.kind, tried).map_err(|why| refuse(Kind::Closed, why))?;
            }
            share::keep_key(dir, &c.lend, how, key.trim())
        }
        LendChange::Header { name, value } => {
            // Never the door's own, a hop-by-hop one or the browser's, and
            // nothing a header can't carry, such as a line break.
            if !share::key_header_fits(&name)
                || axum::http::HeaderValue::from_str(value.trim()).is_err()
            {
                tracing::debug!(target: "home", lend = %c.lend, "home: refused — a header svrngs keeps for itself, or a value no header carries");
                return Err(refuse(Kind::Closed, format!("svrngs can’t add {name} with that: a header of its own, the browser’s, or a value with a line break.")));
            }
            let (lent, terms) = lent_with_terms(&at, &c.lend).await?;
            if !share::adds_headers(&lent, &terms) {
                return Err(refuse(
                    Kind::Closed,
                    "It signs each person in, so svrngs adds no header to it.",
                ));
            }
            let headers = lend::secret_dir(dir, &c.lend);
            lend::keep(dir, &c.lend, headers, (&name, value.trim())).map(|()| true)
        }
    };
    tracing::debug!(target: "home", lend = %c.lend, to, done = ?done.as_ref().ok(), "home: the person changed a lend");
    Ok(match done {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        unchanged => unchanged_said(&c.lend, unchanged),
    })
}

/// `lent`'s port, connected and checked ([`crate::door::bound`]), for
/// what its lender sends it; or the refusal that says why nothing was.
async fn checked(at: &Asking, lent: &lend::Lend) -> Result<crate::door::bound::Bound, Response> {
    let judged = (at.host.transport.as_ref(), &*at.door.data_dir, lent);
    crate::door::bound::Target(judged).open().await.map_err(|unsent| {
        tracing::debug!(target: "home", lend = %lent.name, ?unsent, "home: refused — the lender's credential not sent, the lend's port not what they approved");
        refuse(Kind::Closed, share::unsent_words(&lent.name, unsent))
    })
}

/// The lend `name` and its groups' terms read now ([`terms_of`]), or the refusal of a change: nothing lent by that
/// name, or its terms unreadable.
async fn lent_with_terms(at: &Asking, name: &LendName) -> Result<(lend::Lend, String), Response> {
    let found = lend::read(&at.door.data_dir, name);
    let Ok(Some(lent)) = found else {
        return Err(unchanged_said(name, found.map(|_| false)));
    };
    let (terms, _) = terms_of(at, &lent)
        .await
        .map_err(|why| refuse(Kind::Closed, why))?;
    Ok((lent, terms))
}

/// A change not made, said: nothing lent by that name, another change
/// holding it (409, try again), or a declaration that cannot be changed.
fn unchanged_said(name: &LendName, done: Result<bool, lend::LendError>) -> Response {
    match done {
        Ok(_) => refuse(Kind::Unlent, "you lend nothing by that name"),
        Err(e @ lend::LendError::Passed) => {
            tracing::debug!(target: "home", lend = %name, "home: refused — the end picked has passed");
            err(StatusCode::BAD_REQUEST, e.to_string())
        }
        Err(e @ lend::LendError::Busy { .. }) => {
            tracing::debug!(target: "home", lend = %name, error = %e, "home: refused — another change to it is being saved");
            let words = "another change to it is being saved: try again";
            err(StatusCode::CONFLICT, words)
        }
        Err(e) => {
            tracing::warn!(target: "home", lend = %name, error = %e, "home: refused — the lend's declaration cannot be changed");
            refuse(Kind::Fault, UNCHANGED)
        }
    }
}

/// [`share::set_of`]'s refusal in the page's words, its buttons where the CLI says its flags: what stopped, and the fix.
fn set_said(name: &LendName, refused: share::SetRefusal) -> Response {
    use share::SetRefusal as S;
    tracing::debug!(target: "home", lend = %name, ?refused, "home: refused — it can't go with that set, said in the page's words");
    let words = match refused {
        S::NoMain(main) => format!("{main} isn't lent here now: lend it first."),
        S::Itself(_) => "A lend can't bundle with itself: choose another.".to_string(),
        S::MainGoesWith(main, its) => format!("{main} is in {its}'s bundle: bundle with {its}."),
        S::HasCompanions(_, going) => format!("Others are bundled with it: unbundle {going}."),
        S::Alone(_) => "It isn't bundled with another lend.".to_string(),
        S::Unkept(..) => return refuse(Kind::Fault, UNCHANGED),
    };
    err(StatusCode::CONFLICT, words)
}

/// A short name for a change, for the trace: only the kind is kept, never a
/// group list a person chose.
fn kind_of(change: &LendChange) -> &'static str {
    match change {
        LendChange::Limit(_) => "limit",
        LendChange::Groups(_) => "groups",
        LendChange::SignIn => "sign-in",
        LendChange::Readers { .. } => "readers",
        LendChange::Key(_) => "key",
        LendChange::Header { .. } => "header",
        LendChange::ForPrograms(_) => "for-programs",
        LendChange::Sends => "sends",
        LendChange::Stop => "stop",
        LendChange::Borrow(..) => "borrow",
        LendChange::AtOnce(..) => "at-once",
        LendChange::Mine(_) => "mine",
        LendChange::With(_) => "with",
        LendChange::Allowance(..) => "allowance",
        LendChange::Reset(_) => "reset",
        LendChange::Ends(..) => "ends",
        LendChange::Condition(..) => "condition",
    }
}

/// `POST /lent`'s Lend to a group, Stop lending and New link for `name`: `stop` takes `to`'s key away; `from` draws a
/// link and lists its key.
type Borrowing = (String, Option<String>, bool);

async fn borrowing(at: &Asking, name: &LendName, (to, from, stop): Borrowing) -> Handled {
    let said = crate::borrow::said;
    if !said(&to) || from.as_deref().is_some_and(|f| !said(f)) {
        tracing::debug!(target: "home", lend = %name, "home: refused — a group's or library's name left empty, or with a character no line can show");
        let why = "Type the group’s name and your library’s.";
        return Err(refuse(Kind::Closed, why));
    }
    let (dir, mut since, mut stopped) = (&at.door.data_dir, None, None);
    if stop {
        let taken = lend::mutate(dir, name, |l| {
            let keys = &mut l.terms.keys;
            since = keys.iter().find(|k| k.name == to).map(lend::Key::since);
            keys.retain(|k| k.name != to);
        });
        if !matches!(taken, Ok(true)) {
            return Err(unchanged_said(name, taken));
        }
    }
    // Counted as the key goes: the door's sweep ends its answers after.
    if let Some(since) = since {
        let used = at.door.using.used((name.clone(), Some(since)));
        stopped = used.await.map(|u| u.1);
    }
    let mut link = None;
    if let Some(from) = from {
        at.host.online().await;
        let reached = (at.host.transport.id(), at.host.made_at());
        let made = crate::borrow::lend_to(dir, reached, name, to.clone(), from);
        let refused = |why: String| Err(refuse(Kind::Closed, why));
        link = Some(match made.map_err(|e| unchanged_said(name, Err(e)))? {
            Ok(made) => made.encode(),
            Err(lend::Trusting::Listed) => return refused(format!("{name} has a link for {to} already. To make a fresh one, press New link on their line.")),
            Err(lend::Trusting::NotAPage) => return refused(format!("{name} is not a page lent from a port here, and only such a page is lent to a group by a link.")),
            Err(_) => return Err(unchanged_said(name, Ok(false))),
        });
    }
    tracing::debug!(target: "home", lend = %name, stop, ?stopped, linked = link.is_some(), "home: a group's borrow link stopped, made, or both");
    Ok(
        Json(serde_json::json!({ "to": to, "stop": stop, "stopped": stopped, "link": link }))
            .into_response(),
    )
}

/// A selected audience names only groups held here, by stable ID (LENDING_SCOPE): an unknown ID is refused, never
/// stored or granted. Empty is paused.
fn chosen(at: &Asking, groups: &[String]) -> Result<(), Response> {
    let held = at.door.rail.namespaces().map_err(|e| {
        tracing::warn!(target: "home", error = %e, "home: refused — the groups held cannot be listed");
        refuse(Kind::Fault, "this computer cannot read which groups it holds")
    })?;
    let stands = |id: &String| crate::door::stands_here(&at.door.rail, id);
    let Some(unknown) = groups.iter().find(|id| !held.contains(id) || !stands(id)) else {
        return Ok(());
    };
    tracing::debug!(target: "home", group = unknown, "home: refused — an audience names a group not held here, or one this computer does not stand in");
    let words = format!(
        "{unknown} is not a group you are in on this computer: choose one of the groups shown."
    );
    Err(err(StatusCode::BAD_REQUEST, words))
}

/// `POST /lent` with `to: "sign-in"`: a client id and secret for `name`, kept at 0600 and shown once
/// (SIGN_IN_WITH_SVRNGS §5, §8 9).
async fn sign_in(at: &Asking, name: &LendName) -> Handled {
    let dir = &at.door.data_dir;
    let client = crate::oidc::client().map_err(|e| {
        tracing::warn!(target: "home", lend = %name, error = %e, "home: refused — no sign-in client can be made");
        refuse(Kind::Fault, "this computer cannot make a sign-in for it")
    })?;
    // Read, changed and written under the lend's lock, as every change is
    // (`lend::mutate`), so it never writes back an audience read stale.
    let mut had = false;
    let done = lend::mutate(dir, name, |lend| {
        had = lend.terms.sign_in_with_svrngs.is_some();
        lend.terms
            .sign_in_with_svrngs
            .get_or_insert_with(|| client.clone());
    });
    match done {
        Ok(true) if had => {
            tracing::debug!(target: "home", lend = %name, "home: refused — it signs people in with svrngs already");
            return Err(err(
                StatusCode::CONFLICT,
                format!("{name} already signs people in with svrngs: make a new secret with `svrngs share <port> --sign-in-with-svrngs`."),
            ));
        }
        Ok(true) => {}
        unchanged => return Err(unchanged_said(name, unchanged)),
    }
    let issuer = crate::oidc::issuer(at.host.api_port, name.as_str());
    tracing::debug!(target: "home", lend = %name, %issuer, "home: it signs people in with svrngs now");
    Ok(Json(serde_json::json!({
        "issuer": issuer,
        "client_id": client.client_id,
        "client_secret": client.client_secret,
        "deviations": crate::oidc::DEVIATIONS,
    }))
    .into_response())
}

/// `POST /lent` with `to: {"readers": ...}`: the account apps reading `name` act as, signed in once as `share
/// --readers` does; the password kept nowhere.
async fn readers(at: &Asking, name: &LendName, account: &str, password: &str) -> Handled {
    let (lent, terms) = lent_with_terms(at, name).await?;
    let (Port(port), Some(how)) = (lent.source.clone(), share::readers_of(&lent.kind, &terms))
    else {
        tracing::debug!(target: "home", lend = %name, "home: refused — no account can be given for this program");
        let why = format!("svrngs doesn’t know how to sign in to {name}.");
        return Err(refuse(Kind::Closed, why));
    };
    let to = checked(at, &lent).await?;
    let line = share::sign_in_readers(to, port, how, account, password).await;
    let line = line.map_err(|why| {
        tracing::debug!(target: "home", lend = %name, why, "home: refused — the account was not let in");
        refuse(Kind::Closed, format!("{name} didn’t let that account in: {why}."))
    })?;
    tracing::debug!(target: "home", lend = %name, "home: the apps' account signed in once, what it gave kept");
    let kept = lend::keep_readers(&at.door.data_dir, name, (lend::SECRET_HEADER, &line));
    kept.map_err(|e| unchanged_said(name, Err(e)))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// A port as the page shows it: its known kind, how it signs people in, the paths svrngs keeps back by svrngs's and its
/// groups' terms, and its lent name.
fn shown(port: NonZeroU16, kind: Option<&Program>, name: Option<&LendName>, terms: &str) -> Value {
    let signs = kind.and_then(|k| share::accounts_of(k, terms));
    let keeps = kind.map(|k| share::kept_of(k, terms));
    let unknown = kind
        .and_then(share::unrecognized)
        .filter(|_| terms.is_empty());
    serde_json::json!({ "port": port, "kind": kind, "name": name, "signs": signs, "keeps": keeps, "unknown": unknown })
}

/// Which read failed, said, and traced with its error (#160).
fn unread(why: &str, error: &dyn std::fmt::Display) -> Response {
    tracing::warn!(target: "home", why, %error, "home: refused — what runs here not offered, nor lent");
    refuse(Kind::Fault, why)
}

/// The one TCP port `GET /running` is asked about, a kept program's Lend's (#45); none, every port.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Only {
    port: Option<NonZeroU16>,
}

/// `GET /running`: what answers here, TCP and UDP, less svrngs's own and what it lends, each [`shown`], and the kinds
/// the table knows by name.
async fn running(State(at): State<Asking>, Query(only): Query<Only>) -> Response {
    let look = move || (share::listening(only.port), crate::uid::datagram_ports());
    let found = tokio::task::spawn_blocking(look);
    let (all, (found, datagrams)) = match (lend::all(&at.door.data_dir), found.await) {
        (Ok(all), Ok(found)) => (all, found),
        (Err(e), _) => return unread("it cannot read what you lend already", &e),
        (_, Err(e)) => return unread("the look stopped before it finished", &e),
    };
    let lent: Vec<_> = all.into_iter().flatten().collect();
    // svrngs's own UDP sockets, where Linux's ephemeral ports fall among those offered.
    let addr = at.host.transport.addr();
    let own: Vec<u16> = addr.ip_addrs().map(|a| a.port()).collect();
    let taken = |&(raw, p): &(Raw, NonZeroU16)| {
        let lends = |l: &lend::Lend| l.port() == Some(p) && l.raw() == raw;
        p.get() == at.host.api_port || lent.iter().any(lends)
    };
    let unlisted = datagrams.as_ref().err().map(ToString::to_string);
    let udp = (datagrams.unwrap_or_default().into_iter())
        .filter(|p| only.port.is_none() && share::OFFERED.contains(p) && !own.contains(p));
    let ports: Vec<(Raw, NonZeroU16)> = (found.into_iter().map(|p| (Raw::Tcp, p)))
        .chain(udp.filter_map(NonZeroU16::new).map(|p| (Raw::Udp, p)))
        .filter(|row| !taken(row))
        .collect();
    let read = |(raw, p): (Raw, NonZeroU16)| at.host.transport.answering(raw, p.get(), None);
    let answers = n0_future::join_all(ports.iter().map(|row| read(*row))).await;
    let rows: Vec<_> = (ports.iter().zip(answers))
        .map(|((raw, p), read)| {
            // A table's port is a page's, never a game's UDP one.
            let known = share::well_known_kind(*p).filter(|_| *raw == Raw::Tcp);
            let mut row = shown(*p, known.as_ref(), None, "");
            row["raw"] = serde_json::json!((*raw == Raw::Udp).then_some(raw));
            // Of the programs holding it, the first by its id, which a
            // prefork's master's is; else whose it is; none for none read.
            let first = read.ok().and_then(|a| Some(a.shown.into_iter().next()?.1));
            row["answer"] = serde_json::to_value(first).unwrap_or_default();
            row
        })
        .collect();
    let named: Vec<Program> = (share::rows().filter(|(at, ..)| *at == share::At::Named))
        .map(|(_, kind, _)| kind)
        .collect();
    tracing::debug!(target: "home", offered = rows.len(), lent = lent.len(), ?unlisted, "home: what runs here, TCP and UDP, offered to lend; why UDP's are not listed");
    Json(serde_json::json!({ "running": rows, "named": named, "unlisted": unlisted }))
        .into_response()
}

/// What the person lends from the page: a port and, if unknown to the table, its name and description, each parsed
/// apart so each is refused alone (#161).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToLend {
    port: NonZeroU16,
    /// Lent as a port, for a game, not as a page: `udp`, or a TCP port its lender says is one.
    raw: Option<Raw>,
    name: Option<String>,
    kind: Option<String>,
    /// The groups to lend it to, required (SCOPE_PARALLEL.md): absent is `None` and refused, never all groups; an
    /// explicit empty list is paused.
    groups: Option<Vec<String>>,
    /// The terms text the page's review drew, posted back so the lend keeps what its lender saw, not the file as it is
    /// when they press (CONTRACTS §6.8).
    terms: Option<String>,
    /// The process the page showed on the port, and its start, as `svrngs
    /// share --pid <pid>@<start>` takes them (SHARE_BINDING §5.1).
    pid: Option<u32>,
    start: Option<u64>,
    token: Option<String>,
    /// Its lender's answer to which paths friends can't reach, as typed (`share::kept_answer`); none before it's asked.
    #[serde(default)]
    keeps: Option<String>,
    /// What its service said of itself at the review, posted back with the yes (`described::says_itself`).
    #[serde(default)]
    says: Option<Value>,
    /// How many at a time and its end, read back by the review and held from its first use (GIVE_BUT_BOUNDED D).
    #[serde(default)]
    limit: Option<NonZeroU16>,
    #[serde(default)]
    ends: Option<i64>,
    /// Its lender's allowances and the groups whose agreement its commands need, chosen with the yes.
    #[serde(default)]
    allowances: Vec<(lend::Measure, std::num::NonZeroU64)>,
    #[serde(default)]
    requires: Vec<Program>,
    /// And its conditions on what its service reads, so an owner active at its first request already holds it back.
    #[serde(default)]
    conditions: Vec<lend::Condition>,
    /// Its lender's yes to saving that answer as its groups' `programs/<word>.txt` (can-73253e18435e).
    #[serde(default)]
    save: bool,
}

/// `POST /running` reviews a new share; `/running/confirm` replays that
/// review before publishing. Neither replaces a share of the same name.
async fn lend_one(
    State(at): State<Asking>,
    path: axum::extract::MatchedPath,
    asked: Result<Json<ToLend>, JsonRejection>,
) -> Result<Response, Response> {
    // Each refusal in the person's words, traced with what refused it, the
    // two closed sets met here each said apart (#161).
    let refused = |why: &str, error: &dyn std::fmt::Display| {
        tracing::debug!(target: "home", why, %error, "home: refused — not lent from the page");
        err(StatusCode::BAD_REQUEST, why)
    };
    // What the page sent: a port that is none, 0 or past 65535, else a
    // body the page never sends.
    let Json(ToLend { port, raw, name, kind, groups, terms, pid, start, token, keeps, save, says, allowances, requires, conditions, limit, ends }) = asked.map_err(|e| match e {
        JsonRejection::JsonDataError(_) => refused("That is not something running on this computer: look again, then lend it from the list.", &e),
        _ => refused("This computer could not read what the page sent: reload the page, then try again.", &e),
    })?;
    let one = "one word: letters and digits, with - or _ between.";
    let name = name.as_deref().map(LendName::parse).transpose();
    let name = name.map_err(|e| refused(&format!("Give it a name of {one}"), &e))?;
    let kind = kind.as_deref().map(Program::parse).transpose();
    let kind = kind.map_err(|e| refused(&format!("Say which program it is in {one}"), &e))?;
    // The table's ports are pages' (share.rs `kind_of`).
    let known = share::well_known_kind(port).filter(|_| raw.is_none());
    let dir = &at.door.data_dir;
    tracing::debug!(target: "home", port, ?raw, ?known, ?name, ?kind, "home: asked to lend what runs here");
    let unknown =
        "Give it a name and say which program it is first: svrngs does not know what runs there.";
    let word = kind.clone().or(known.clone());
    let Some(word) = word.filter(|_| known.is_some() || name.is_some()) else {
        return Err(refused(unknown, &port));
    };
    // The audience is required and explicit (SCOPE_PARALLEL.md): absent is refused, never all groups; every ID is
    // checked against groups held here.
    let groups = groups
        .filter(|g| !g.is_empty())
        .ok_or_else(|| refused("Choose which groups can open this first.", &"no selection"))?;
    chosen(&at, &groups)?;
    let asked = Share {
        port,
        name,
        kind,
        limit,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        declares: Default::default(),
        asks: None,
        sign_in: false,
        readers: false,
        raw,
        audience: Audience::Selected(groups.clone()),
        pid: None,
        replace: false,
        tells_origin: false,
    };
    // The terms kept: those the page drew, posted back, so a file changed since changes nothing (CONTRACTS §6.8); else
    // its groups', read now, for review.
    tracing::debug!(target: "home", %word, drawn = terms.is_some(), "home: the lend keeps the terms the page drew, else its groups' read now");
    let showed =
        |why| format!("The terms this page showed can't be kept: {why}. Look again, then lend it.");
    let terms = match terms {
        Some(drawn) => (share::fits(&word, &drawn).map_err(showed)).map(|()| (drawn, "".into())),
        None => at.door.folders.agreed(&groups, &word).await,
    };
    let (terms, by) = terms.map_err(|why| refused(&why, &"its groups' own terms"))?;
    // Each of the lend's refusals in a person's words: a kind is known or
    // given above, so `NoKind` is not met here.
    let flag = raw.map_or(String::new(), |r| format!(" --{}", r.said().to_lowercase()));
    let at_port = raw.map_or(format!("http://localhost:{port}"), |r| {
        format!("{} port {port}", r.said())
    });
    let silent = format!("Nothing answers at {at_port} now: start it, then lend it.");
    let said = |e: ShareRefusal| match e {
        ShareRefusal::NothingListens(_) => refused(&silent, &e),
        ShareRefusal::NoKind(_) => refused(unknown, &e),
        _ => refused(&e.to_string(), &e),
    };
    let mut lend = share::lend_of(&asked, known, &terms).map_err(said)?;
    // What its service says of itself, its lender's to review: read again at the yes, and refused if it changed.
    let itself = match raw {
        None => crate::described::says_itself(port).await,
        Some(_) => Ok(None),
    };
    let itself = itself.map_err(|why| refused(&why, &"what it says of itself"))?;
    if path.as_str() == "/running/confirm"
        && says.unwrap_or_default() != serde_json::to_value(&itself).unwrap_or_default()
    {
        let changed = "What it says of itself changed since you looked: look again, then lend it.";
        return Err(refused(changed, &"what it says of itself"));
    }
    if let Some(itself) = itself.clone() {
        itself.onto(&mut lend.terms);
    }
    // Its lender's terms in force from its first use, never after: what nothing here counts or commands is refused.
    let (counted, ids) = (lend.counts(), requires.iter().map(|g| g.to_string()));
    chosen(&at, &ids.collect::<Vec<_>>())?;
    let unread = |c: &lend::Condition| !lend.terms.declares.readings.contains(&c.reading);
    let uncounted =
        allowances.iter().any(|(m, _)| !counted.contains(m)) || conditions.iter().any(unread);
    if uncounted || (!requires.is_empty() && lend.terms.governed.is_none()) {
        return Err(refused(
            "It doesn't count or take commands like that: look again.",
            &"its terms",
        ));
    }
    let (reset, period) = (lend::Reset::Explicit, 0);
    let each = allowances
        .into_iter()
        .map(|(measure, per_person)| lend::Allowance {
            measure,
            per_person,
            reset,
            period,
        });
    lend.terms.allowances = each.collect();
    lend.terms.conditions = conditions;
    // An end not after now would lend to nobody: refused in the hold's words, as a change to it is.
    if ends.is_some_and(|at| crate::door::unix_now().is_none_or(|now| at <= now)) {
        return Err(refused(&lend::LendError::Passed.to_string(), &"its end"));
    }
    lend.terms.ends = ends;
    if let Some(governed) = lend.terms.governed.as_mut() {
        governed.requires = requires;
    }
    // A program with no shipped terms asks which paths to keep back; the answer is the lend's own (can-73253e18435e).
    let ask = share::asks_paths(&lend.kind, raw)
        .then(|| asked_paths(dir, &mut lend, keeps.as_deref(), &by));
    let ask = ask
        .transpose()
        .map_err(|why| refused(&why, &"its paths kept back"))?;
    let pid = crate::surface::process(pid, start)?;
    let read =
        (at.host.transport).answering(raw.unwrap_or(Raw::Tcp), port.get(), pid.map(|p| p.pid));
    let wire = read.await;
    let called = |id: &str| crate::surface::seed_of(&at, id).map(|s| s.name().to_string());
    let groups = groups
        .into_iter()
        .map(|id| (id.clone(), called(&id).unwrap_or(id)));
    let intent = run::Share {
        dir,
        lend: &lend,
        pid,
        replace: false,
        contract: &terms,
        terms: plan::Terms::of(groups.collect(), &lend, Availability::Keep),
        door: run::door_return(Some(std::process::id())),
        app: None,
        pauses: false,
    };
    let (observed, witness) = intent.observe(|_| wire).map_err(said)?;
    let unshown = format!("svrngs can’t tell which program answers on port {port}, so it can’t be lent from here: `svrngs share {port}{flag} --group <group>` lends it.");
    let reviewed = plan::plan(&observed).expect("nonempty audience");
    if pid.is_none() && !matches!(reviewed.method, plan::Method::Reuse(_)) {
        return Err(refused(&unshown, &port));
    }
    let name = &lend.name;
    let held = lend::read(dir, name).map_err(|e| refuse(Kind::Fault, e.to_string()))?;
    if held.is_some() {
        let why = format!("You already lend something called {name}: give it another name.");
        return Err(refused(&why, name));
    }
    let confirming = path.as_str() == "/running/confirm";
    if confirming {
        let token = token.ok_or_else(|| refuse(Kind::Closed, plan::REVIEW_AGAIN))?;
        if let Some(report) = run::confirm(&token, &observed, |p| {
            intent.execute(p, &witness, lend::Credentials::Replace(None))
        }) {
            if matches!(report, Done::Published { .. }) {
                let published = lend::read(dir, name).ok().flatten();
                if let Some(published) = published {
                    crate::described::keep(dir, &published).await;
                }
                let offers =
                    ask.is_some() && save && share::offers(&lend.kind, &lend.terms.refused, &terms);
                tracing::debug!(target: "home", %name, offers, "home: its paths saved as its groups' terms, on a yes where they differ");
                let mut lent = shown(port, Some(&lend.kind), Some(name), &terms);
                lent["saved"] =
                    Value::from(offers.then(|| crate::folder::save_terms(dir, &lend, &terms)));
                return Ok(Json(lent).into_response());
            }
            return Err(refuse(Kind::Closed, reviewed.report_words(&report)));
        }
    }
    // The review, nothing lent: when, who, send paths, kept-back paths and other terms rows; terms and token posted
    // back confirm it (CONTRACTS §2, §6.8).
    let sends: Vec<&str> = lend.terms.sends.iter().map(lend::SendRow::path).collect();
    let listed = |how: &&str| !how.starts_with("keeps:") && !how.starts_with("sends:");
    let rows = share::rows_in(&terms).flatten().map(|r| r.2);
    let rows: Vec<&str> = rows.filter(listed).collect();
    tracing::debug!(target: "home", %name, sends = sends.len(), keeps = lend.terms.refused.len(), rows = rows.len(), "home: reviewed; nothing lent until its lender confirms");
    let said = confirming.then_some(plan::REVIEW_AGAIN);
    Ok(Json(serde_json::json!({"token": reviewed.token, "said": said, "terms": terms, "review": reviewed.words(), "ask": ask, "says": itself, "measured": lend.measured(), "details": {"sends": sends, "keeps": lend.terms.refused, "rows": rows, "by": by}})).into_response())
}

/// The one question of a lend of a program with no shipped terms: `lend` keeps `keeps`, its lender's answer, else the
/// stronger set the question offers.
fn asked_paths(
    dir: &std::path::Path,
    lend: &mut lend::Lend,
    keeps: Option<&str>,
    by: &str,
) -> Result<Value, String> {
    let last = lend::last_kept(dir, &lend.kind).map_err(|e| e.to_string())?;
    let (kept, reopened) = share::stronger(&lend.terms.refused, &last);
    let question = share::keep_back_question(&lend.kind, &kept);
    let reopened = share::reopened_words(&lend.kind, &reopened, by);
    let offered = share::spaced(&kept);
    tracing::debug!(target: "home", lend = %lend.name, answered = keeps.is_some(), offered, "home: which paths friends can't reach, its lender's answer or what is offered");
    lend.terms.refused = match keeps {
        Some(typed) => share::kept_answer(typed, Vec::new()).map_err(|e| e.to_string())?,
        None => kept,
    };
    Ok(serde_json::json!({ "question": question, "reopened": reopened, "kept": offered }))
}

/// The terms `lend`'s groups agree on for its program, and who wrote them where, read now
/// ([`crate::folder::Folders::agreed`]); none for no group.
async fn terms_of(at: &Asking, lend: &lend::Lend) -> crate::folder::carried::Said {
    let Audience::Selected(groups) = &lend.terms.audience else {
        return Ok(Default::default());
    };
    at.door.folders.agreed(groups, &lend.kind).await
}

/// What a link is asked for: inviting someone to `group`, adding one's own `device`, or a guest `visit` of that many
/// seconds (guests-link).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linking {
    pub group: String,
    pub device: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visit: Option<i64>,
    /// What `link --relay` asks ([`crate::node::Host::meet`]): none on the
    /// page, which keeps where a group meets as it is.
    #[serde(default)]
    pub relays: Vec<crate::iroh::RelayUrl>,
    /// What `link --origin` asks, checked by the command: the page the
    /// group's https links print on from now on. None on the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

/// A link made: the client's, the https one if the group has a page, the device it adds, and whether a relay was
/// reached (`None` from older builds).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkMade {
    pub client: String,
    pub device: Option<crate::Person>,
    pub https: Option<String>,
    #[serde(default)]
    pub online: Option<bool>,
}

/// Why no link was made: where the group meets refused, or no origin, in their words; or the node's refusal kind,
/// `not_in` or `unkept`.
#[derive(Debug)]
pub enum Unlinked {
    Closed(String),
    Unminted(crate::invite::Unminted),
}

impl IntoResponse for Unlinked {
    fn into_response(self) -> Response {
        match self {
            Unlinked::Closed(why) => refuse(Kind::Closed, why),
            Unlinked::Unminted(crate::invite::Unminted::NotIn) => {
                let why = "you are not in that group on this computer";
                crate::api::refuse(StatusCode::FORBIDDEN, "not_in", why)
            }
            Unlinked::Unminted(e) => {
                let why = format!("this computer cannot make a link: {e}");
                crate::api::refuse(StatusCode::INTERNAL_SERVER_ERROR, "unkept", why)
            }
        }
    }
}

/// Where the command asks a link of the svrngs running here, as it asks a
/// join ([`crate::join::JOINS_ROUTE`]): [`link`], behind the record's checks.
pub const LINKS_ROUTE: &str = "/v1/links";

impl Asking {
    /// A link to the group, as `svrngs link` makes it, on the asked origin; a guest's is `<page>#visit=<token>`, so the
    /// page tells it from a join link.
    pub(crate) async fn linked(&self, l: Linking) -> Result<LinkMade, Unlinked> {
        let page = l.origin.as_deref().map(|o| Origin::parse(o).ok_or(o));
        let page = page.transpose().map_err(|o| {
            tracing::debug!(target: "home", group = l.group, origin = o, "home: refused — the origin asked is no http(s) address");
            Unlinked::Closed("not an http(s) address without a '#'".into())
        })?;
        if let Err(why) = self.host.meet(&l.group, &l.relays) {
            tracing::debug!(target: "home", group = l.group, why, "home: refused — where the group meets stays");
            return Err(Unlinked::Closed(why));
        }
        // Its home first: with none yet, a link names a relay this
        // computer may never register at.
        let online = self.host.online().await;
        tracing::debug!(target: "home", group = l.group, online, "home: a link, once this computer's home relay is reached or waited for");
        let made = self.host.link(&l.group, l.device, page.as_ref(), l.visit);
        let made = made.map_err(|e| {
            match &e {
                crate::invite::Unminted::NotIn => tracing::debug!(target: "home", group = l.group, "home: refused — no link, this computer is not in that group"),
                e => tracing::warn!(target: "home", group = l.group, error = %e, "home: refused — no link made"),
            }
            Unlinked::Unminted(e)
        })?;
        // A visit's link carries `visit=` past its `#`; any other, the `#` it has.
        let mark = if l.visit.is_some() { "#visit=" } else { "#" };
        let https = made.page.map(|p| https_link(&p, &made.token));
        let https = https.map(|h| h.replacen('#', mark, 1));
        let (client, device) = (client_link(&made.token), made.device);
        Ok(LinkMade {
            client,
            device,
            https,
            online: Some(online),
        })
    }
}

/// `POST /link`: [`Asking::linked`], answered.
pub(crate) async fn link(State(at): State<Asking>, Json(l): Json<Linking>) -> Response {
    at.linked(l).await.map(Json).into_response()
}

/// `POST /visits`: the host's Stop (GUESTS §5), a `Correct` of a visit hosted here, written as an act so the fold ends
/// it everywhere; other ids refused.
async fn stop(State(at): State<Asking>, Json([group, visit]): Json<[String; 2]>) -> Response {
    crate::rail::local(&at.host.rail, &group, crate::rail::Purpose::Stop(&visit))
}

/// `POST /slots`, `[group, number]`: the keeper's number each computer can
/// have visiting at once ([`crate::node::Host::slots`]).
async fn slots(State(at): State<Asking>, Json((group, n)): Json<(String, u8)>) -> Response {
    match at.host.slots(&group, n) {
        Ok(()) => Json(n).into_response(),
        Err(why) => {
            tracing::debug!(target: "home", group, why, "home: refused — how many each computer can have visiting stays as it was");
            refuse(Kind::Closed, why)
        }
    }
}

/// `GET /asks/terms`: this computer's [`AskTerms`].
async fn terms(State(at): State<Asking>) -> Response {
    Json(AskTerms::read(at.host.rail.root())).into_response()
}

/// `POST /asks/terms`: chosen on the home page, for every invitation of this computer's from now.
async fn set_terms(State(at): State<Asking>, Json(terms): Json<AskTerms>) -> Response {
    let kept = terms.keep(at.host.rail.root());
    tracing::debug!(target: "home", ?terms, ?kept, "home: the asks' terms chosen, or why not kept");
    match kept {
        Ok(()) => Json(terms).into_response(),
        Err(e) => refuse(
            Kind::Fault,
            format!("This computer could not keep it ({e}). Choose again."),
        ),
    }
}

/// `GET /asks?group=`: who asks to join, each key, name and code; the home page's alone (`only_itself`), never an app's.
async fn waiting(
    State(at): State<Asking>,
    Query(InGroup { group, .. }): Query<InGroup>,
) -> Response {
    let mut asks = (at.host.asks.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::redeem::lapse(&mut asks, at.host.rail.root());
    let waits = asks.iter().filter(|(_, a)| a.req.group == group && !a.yes);
    let each: Vec<_> = waits
        .map(|(key, a)| (key.clone(), a.req.person.clone(), crate::redeem::code(key)))
        .collect();
    tracing::debug!(target: "home", group, waiting = each.len(), "home: who asks to join, read by the home page");
    Json(each).into_response()
}

/// `POST /asks`, `[group, key]`: Let in, an `Invite` of the asker's link's key again for a day (redeem.rs `hold`).
async fn let_in(State(at): State<Asking>, Json([group, key]): Json<[String; 2]>) -> Response {
    let _minting = (at.host.minting.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut asks = (at.host.asks.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
    let ask = asks
        .get_mut(&key)
        .filter(|a| a.req.group == group && !a.yes);
    let (Some(ask), Some(now)) = (ask, crate::door::unix_now()) else {
        tracing::debug!(target: "home", group, key, "home: refused Let in — nobody waits by that key, or no clock");
        return refuse(
            Kind::Closed,
            "Nobody waits by that code now: open the group’s page again.",
        );
    };
    let until = now + crate::invite::LINK_LIFE_SECS;
    let again = crate::MintInvite {
        key: ask.req.link.clone(),
        until,
        device_of: None,
    };
    let written = at.host.rail.commit(&group, &again);
    ask.yes = matches!(written, Ok(Ok(_)));
    tracing::debug!(target: "home", group, key, ?written, "home: Let in — their link's key invited again, or why not");
    match ask.yes {
        true => Json(until).into_response(),
        false => refuse(
            Kind::Fault,
            "This computer could not let them in. Press Let in again.",
        ),
    }
}

/// `POST /group`, `[name, person]`: a group made as `svrngs new` makes one: its name, why its folder wasn't placed, and
/// its namesakes.
async fn found(State(at): State<Asking>, Json([name, person]): Json<[String; 2]>) -> Response {
    let made = at.found(&name, &person);
    tracing::debug!(target: "home", ?made, "home: a group made, or why not");
    match made {
        Ok(((_, placed), seed, beside)) => {
            Json((seed.name().as_str(), placed.err(), beside)).into_response()
        }
        Err(why) => err(StatusCode::CONFLICT, why),
    }
}

/// A link someone sent and the name the person goes by in its group; none on `GET /join` lists borrow links; `remove`
/// names the borrow link to take off.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Joining {
    link: Option<String>,
    #[serde(default)]
    person: String,
    remove: Option<Label>,
}

/// `link`, or the page's refusal of what is not a whole one, or is
/// another kind ([`crate::borrow::joining`]).
fn link_of(link: &str) -> Result<Link, Response> {
    let arrival = link
        .trim()
        .strip_suffix("&native")
        .filter(|url| url.contains('#'));
    crate::borrow::joining(arrival.unwrap_or(link)).map_err(|why| {
        tracing::debug!(target: "home", "home: refused — not a whole group's link");
        let why = why.unwrap_or("That is not a whole link: paste all of it, to its end.".into());
        err(StatusCode::BAD_REQUEST, why)
    })
}

/// Why a link let nobody in, in the page's words ([`NotJoined`]).
/// Words with the groups they name, each for the page to link (home/page/join.js `check`).
fn opening(status: StatusCode, words: &str, groups: &[(String, crate::group::Name)]) -> Response {
    (
        status,
        Json(serde_json::json!({ "error": words, "groups": groups })),
    )
        .into_response()
}

/// An ended short address: the groups held here, for one of its own to open, and a newcomer told to ask again.
fn ended(host: &crate::node::Host) -> Response {
    let held = crate::group::groups(host.rail.root()).into_iter();
    let groups: Vec<_> = held.map(|s| (s.id(), s.name().clone())).collect();
    tracing::debug!(target: "home", held = groups.len(), "home: an ended short address, answered with the groups held here");
    let words = "This invitation ended. Already in its group? Open it below. New to it? Ask whoever invited you for a new link.";
    opening(StatusCode::GONE, words, &groups)
}

fn not_joined(why: NotJoined) -> Response {
    let (status, groups) = match &why {
        NotJoined::Asked { .. } => (StatusCode::LOCKED, &[][..]),
        NotJoined::InWith { groups, .. } => (StatusCode::CONFLICT, &groups[..]),
        _ => (StatusCode::CONFLICT, &[][..]),
    };
    opening(status, &why.to_string(), groups)
}

/// `GET /join?link=`: what a link is for, asked of its issuer ([`Host::asked`]): the group's name and, for a device
/// link, whom it joins as.
async fn asked(
    State(at): State<Asking>,
    headers: axum::http::HeaderMap,
    Query(j): Query<Joining>,
) -> Result<Response, Response> {
    let Some(link) = j.link else {
        return Ok(borrowed(&at));
    };
    // Asking dials the link's issuer, so only this page's own join box asks it, by fetch (home/page/join.js `check`); a
    // tab another page sent dials no one.
    let ([site, ..], _) = crate::origin::fetch(&headers);
    if site != Some("same-origin") {
        tracing::debug!(target: "home", ?site, "home: refused — what a link is for asked by no page of this one's, so its issuer is not dialled");
        return Err(refuse(
            Kind::Closed,
            "Your home page asks what a link is for itself: paste the link under “Join a group from a link” there.",
        ));
    }
    let resolved = crate::publication::resolve(at.host.rail.root(), &link).await;
    let resolved = resolved.map_err(|why| match why {
        Some(why) => err(StatusCode::BAD_REQUEST, why),
        None => ended(&at.host),
    })?;
    let checked = link_of(resolved.as_deref().unwrap_or(&link))?;
    let (asked, seed) = at.host.asked(&checked).await.map_err(not_joined)?;
    if crate::group::groups(at.host.rail.root())
        .iter()
        .any(|s| s.id() == seed.id())
    {
        tracing::debug!(target: "home", group = %seed.id(), "home: a link to a group held here, answered with it to open");
        let (words, this) = (
            format!("You’re already in {}.", seed.name()),
            [(seed.id(), seed.name().clone())],
        );
        return Err(opening(StatusCode::CONFLICT, &words, &this));
    }
    tracing::debug!(target: "home", group = %seed.id(), person = ?asked.person, "home: what a link is for, asked");
    let name = seed.name().as_str();
    Ok(match resolved {
        Some(link) => Json((name, asked.person, link)).into_response(),
        None => Json((name, asked.person)).into_response(),
    })
}

/// `POST /join`: a group joined as `svrngs join` does and its folder placed; or a library's link kept as `svrngs
/// borrow` does; or a kept one removed.
async fn join(State(at): State<Asking>, Json(j): Json<Joining>) -> Result<Response, Response> {
    if let Some(label) = j.remove {
        let removed = crate::borrow::remove(at.host.rail.root(), &label);
        tracing::debug!(target: "home", %label, ?removed, "home: Remove pressed on a kept borrow link");
        return Ok(removed.map_or_else(
            |e| unkept("could not remove", "Press Remove again", &e),
            |_| borrowed(&at),
        ));
    }
    let link = j.link.unwrap_or_default();
    if let Some(borrow) = Borrow::parse(&link) {
        let root = at.host.rail.root();
        let kept = crate::borrow::keep(root, &borrow).map(|_| Json(row(root, &borrow)));
        tracing::debug!(target: "home", lend = %borrow.lend, kept = kept.is_ok(), "home: a borrow link pasted, kept here or why not");
        return Ok(kept.map_or_else(
            |e| unkept("could not keep", PASTE, &e),
            IntoResponse::into_response,
        ));
    }
    let joined = link_of(&link)?;
    let name = crate::group::Name::parse(&j.person).map_err(|why| {
        tracing::debug!(target: "home", %why, "home: refused — no name to join as");
        err(StatusCode::BAD_REQUEST, why.to_string())
    })?;
    let entered = at.host.join(&joined, &name).await;
    tracing::debug!(target: "home", ?entered, "home: a group joined by its link, or why not");
    let (seed, person) = match entered.map_err(not_joined)? {
        Entered::In { seed, person } => (seed, Some(person.to_string())),
        Entered::AlreadyIn(seed) => (seed, None),
    };
    let (_, placed) = at.door.folders.place(&seed);
    Ok(Json((seed.name().as_str(), person, placed.err())).into_response())
}

/// The borrow links kept here, a row each for the page ([`row`]).
fn borrowed(at: &Asking) -> Response {
    let root = at.host.rail.root();
    match crate::borrow::all(root) {
        Ok(all) => Json(all.iter().map(|b| row(root, b)).collect::<Vec<_>>()).into_response(),
        Err(e) => unkept("cannot read", PASTE, &e),
    }
}

/// A borrow link kept here, as the page's row says it: the lend's label and name, the library's and group's, and what
/// is said once its library stops it.
fn row(root: &std::path::Path, b: &Borrow) -> Value {
    let stopped = b.stopped(root).then(|| b.said_stopped());
    serde_json::json!([b.label(), b.lend, b.from, b.to, stopped])
}

/// The fix for a borrow link not kept here, or not read back.
const PASTE: &str = "Paste the link again";

/// A link a library sent that this computer `could` not keep, read back
/// or remove, and the `fix`.
fn unkept(could: &str, fix: &str, error: &std::io::Error) -> Response {
    tracing::error!(target: "home", could, %error, "home: refused — a borrow link not kept here, not read back, or not removed");
    refuse(
        Kind::Fault,
        format!("This computer {could} a link a library sent ({error}). {fix}."),
    )
}

#[derive(Deserialize)]
struct Naming {
    name: String,
}

/// `GET /group?name=`: the groups called so already, said before a group is made ([`crate::group::namesakes`]); an
/// invalid name refused in its words.
async fn namesakes(State(at): State<Asking>, Query(n): Query<Naming>) -> Response {
    let root = at.host.rail.root();
    match crate::group::Name::parse(&n.name) {
        Ok(name) => Json(crate::group::namesakes(root, &name, &at.host.actor)).into_response(),
        Err(why) => err(StatusCode::BAD_REQUEST, why.to_string()),
    }
}

/// Use the registered Windows handler without parsing the address or folder
/// as a command line.
#[cfg(windows)]
pub fn opened(what: &OsStr) -> Option<&'static str> {
    let answer = open::that_detached(what);
    tracing::debug!(target: "home", error = ?answer.as_ref().err(), "home: asked the Windows shell to open");
    answer.ok().map(|()| "Windows shell")
}

/// Whether an opener took `what`; `xdg-open` stays while what it started runs, so it is never waited on; its output
/// goes nowhere so no pipe is held open.
#[cfg(not(windows))]
pub fn opened(what: &OsStr) -> Option<&'static str> {
    let opener = ["open", "xdg-open"][usize::from(!cfg!(target_os = "macos"))];
    let mut opening = Command::new(opener);
    opening
        .arg(what)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let answer = opening.spawn().and_then(|mut opening| {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let answer = opening.try_wait();
        std::thread::spawn(move || opening.wait());
        answer
    });
    let took = answer.is_ok_and(|done| done.is_none_or(|said| said.success()));
    took.then_some(opener)
}

/// `POST /folder`: opens `dir` only if `/v1/groups` lists it for the group ([`crate::folder::dirs_of`]), so the page
/// opens nothing else.
async fn open(State(at): State<Asking>, Json(o): Json<FolderAsk>) -> Response {
    let listed =
        crate::folder::dirs_of(&at.door.data_dir, &o.group).is_ok_and(|d| d.contains(&o.dir));
    let by = listed.then(|| opened(o.dir.as_os_str())).flatten();
    tracing::debug!(target: "home", group = o.group, dir = %o.dir.display(), listed, ?by, "home: a folder asked opened");
    match (listed, by) {
        (true, Some(_)) => StatusCode::NO_CONTENT.into_response(),
        (false, _) => refuse(Kind::Closed, "that is not this group's folder"),
        _ => refuse(Kind::Fault, "no program opens it"),
    }
}

/// `POST /folder/stop`: this computer stops sharing a folder (canon can-9694ce11928b): no act, no file deleted anywhere.
async fn unshare_folder(State(at): State<Asking>, Json(o): Json<FolderAsk>) -> Response {
    match at.door.folders.stop(&o.dir).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(why) => refuse(Kind::Closed, why.to_string()),
    }
}

/// `POST /folder/keep`: a path's versions settled as this computer's person in a folder `/v1/groups` lists; never on
/// the members' protocol.
async fn keep_version(State(at): State<Asking>, Json(k): Json<crate::folder::Keeping>) -> Response {
    let listed =
        crate::folder::dirs_of(&at.door.data_dir, &k.group).is_ok_and(|d| d.contains(&k.dir));
    if !listed {
        return refuse(Kind::Closed, "that is not this group's folder");
    }
    match at.door.folders.keep_versions(&k).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(why) => refuse(Kind::Closed, why.to_string()),
    }
}

#[derive(Deserialize)]
struct Of {
    lend: Label,
}

/// Why a borrowed lend keeps no choices: its library knows no person here.
const BORROWED: &str =
    "a borrowed lend opens the same for everyone in the group: it has no choices";

/// `GET /choices?lend=`: the person's choices on a lend, asked of its door now.
async fn choices(State(at): State<Asking>, Query(Of { lend }): Query<Of>) -> Response {
    match crate::origin::serving(&at, &lend).await {
        Ok(Serving::Own) => own_choices(&at.door, &lend),
        Ok(Serving::At(contact, _)) => at_door(&at, &contact, &lend, None, None).await,
        Ok(Serving::Borrowed(..)) => refuse(Kind::Closed, BORROWED),
        Err(refused) => refused,
    }
}

/// `said` of `app` on `lend`, kept by this door for its own lend, else carried to the lender's; with `pass`, an app's
/// page stopping itself at its origin.
pub(crate) async fn say(
    at: &Asking,
    lend: &Label,
    app: Label,
    said: Said,
    pass: Option<HeaderValue>,
) -> Response {
    tracing::debug!(target: "home", %lend, %app, ?said, by_app = pass.is_some(), "home: a choice said");
    let contact = match crate::origin::serving(at, lend).await {
        Ok(Serving::Own) => return own_choose(&at.door, lend, app, said).await,
        Ok(Serving::At(contact, _)) => contact,
        Ok(Serving::Borrowed(..)) => return refuse(Kind::Closed, BORROWED),
        Err(refused) => return refused,
    };
    let body = match pass {
        Some(_) => serde_json::json!({ "said": said }),
        None => serde_json::json!(Saying { app, said }),
    };
    at_door(at, &contact, lend, Some(body), pass).await
}

/// `/choices/<lend>` at the lender's door `contact`, dialled as this computer's key: posts `body`, else asks; `pass`
/// for an app's stop.
async fn at_door(
    at: &Asking,
    contact: &Contact,
    lend: &Label,
    body: Option<Value>,
    pass: Option<HeaderValue>,
) -> Response {
    let method = body.as_ref().map_or(Method::GET, |_| Method::POST);
    let ask = axum::http::Request::builder();
    let ask = (pass.into_iter()).fold(ask, |a, p| a.header(PASS_HEADER, p));
    let ask = ask.method(method).uri(format!("/choices/{lend}"));
    let ask = ask.header(header::CONTENT_TYPE, "application/json");
    let answer = match ask.body(body.map_or_else(Default::default, |b| b.to_string().into())) {
        Ok(ask) => (at.host.transport.fetch(contact, ask).await).map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let Ok(answer) = answer.inspect_err(|error| {
        tracing::debug!(target: "home", %lend, error, "home: the lender's door did not answer");
    }) else {
        return crate::origin::away();
    };
    let (head, bytes) = answer.into_parts();
    tracing::debug!(target: "home", %lend, status = head.status.as_u16(), refused = ?head.headers.get(REFUSED_HEADER), "home: the lender's door answered");
    let mut said = (head.status, bytes).into_response();
    for (name, value) in head
        .headers
        .iter()
        .filter(|(n, _)| [header::CONTENT_TYPE.as_str(), REFUSED_HEADER].contains(&n.as_str()))
    {
        said.headers_mut().insert(name, value.clone());
    }
    said
}
