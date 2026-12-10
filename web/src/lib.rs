// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/apps/ring-runtime/src/lib.rs@e1a43bcd2
//! The page's dial: an iroh endpoint in wasm, relay-only, speaking HTTP/1.1 to a group's computer (DESIGN §3; PLAN §4);
//! every layer traced as it happens.

#![deny(unsafe_code)]

mod http;
mod join;
// The node's relay adapter, compiled here too: relay URLs lack the DNS root's dot, which WebKit refuses (u4-9). Its own
// rustfmt; its n0 relays unused.
#[path = "../../crates/svrngs-node/src/relay.rs"]
#[rustfmt::skip]
#[allow(dead_code)]
mod relay;
// The node's dial timeout, so a phone and a computer are told an asleep one alike (events-asleep), and its reader of
// the dial's key exchange group.
#[path = "../../crates/svrngs-node/src/dial.rs"]
mod dial;
// This build's version, and the one check of it, the node's (arch-version);
// the page carries no answer, so reads no `VERSION`.
#[path = "../../crates/svrngs-node/src/version.rs"]
#[allow(dead_code)]
mod version;
// A phone's set, checked and signed for the group's signer (web/sign.js).
mod set;

use iroh::RelayUrl;
use svrngs_core::alpn::Alpn;
use svrngs_core::link::Token;
use svrngs_core::pass::{presenting, Label, Pass};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Push one layer line to the page's `__trace` collector, if the page defined
/// one. Best-effort: a missing collector must not break the dial.
fn emit(line: &str) {
    let collector = get(&js_sys::global(), "__trace").and_then(|f| f.dyn_into::<js_sys::Function>().ok());
    if let Some(f) = collector {
        let _ = f.call1(&JsValue::UNDEFINED, &JsValue::from_str(line));
    }
}

/// The property `what` of `of`, when it can be read: how the page reads
/// what the browser holds.
fn get(of: &JsValue, what: &str) -> Option<JsValue> {
    js_sys::Reflect::get(of, &JsValue::from_str(what)).ok()
}

/// iroh's own events for `targets` (as `iroh::socket=trace`) sent to the page's trace, opt-in by the `svrngs-iroh`
/// storage key, so a stall is seen.
#[wasm_bindgen]
pub fn trace_iroh(targets: String) -> Result<(), JsError> {
    use tracing_subscriber::layer::SubscriberExt as _;
    use tracing_subscriber::util::SubscriberInitExt as _;
    let targets: tracing_subscriber::filter::Targets = targets.parse().map_err(|e| JsError::new(&format!("{e}")))?;
    let fmt = tracing_subscriber::fmt::layer().without_time().with_ansi(false);
    let fmt = fmt.with_writer(|| Emitted(Vec::new()));
    let set = tracing_subscriber::registry().with(fmt).with(targets).try_init();
    set.map_err(|e| JsError::new(&e.to_string()))
}

/// One event's line, emitted whole when written.
struct Emitted(Vec<u8>);

impl std::io::Write for Emitted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Emitted {
    fn drop(&mut self) {
        emit(String::from_utf8_lossy(&self.0).trim_end());
    }
}

/// A refusal's line is emitted, and is the error.
macro_rules! refuse {
    ($($a:tt)*) => {{
        let line = format!($($a)*);
        emit(&line);
        return Err(JsError::new(&line));
    }};
}

macro_rules! t {
    ($($a:tt)*) => {
        emit(&format!($($a)*))
    };
}

/// A browser endpoint bound with the person's key, online at every relay the page may take, and the token's issuer,
/// dialled when no computer is named.
struct Bound {
    ep: iroh::Endpoint,
    issuer: Option<iroh::PublicKey>,
    relays: Vec<RelayUrl>,
}

/// The computer whose key is `bytes`, refused where they name no key.
fn computer(bytes: &[u8; 32]) -> Result<iroh::PublicKey, JsError> {
    iroh::PublicKey::from_bytes(bytes)
        .or_else(|e| refuse!("LAYER parse: REFUSED — node id is not a valid public key: {e}"))
}

/// Whether this page's policy upgrades insecure requests: the tests' page does; the published page (web/index.html)
/// does not; a worker has no document.
fn upgrades_insecure() -> bool {
    let document = get(&js_sys::global(), "document");
    let query = document.as_ref().and_then(|d| get(d, "querySelector"));
    let meta = query.and_then(|q| q.dyn_into::<js_sys::Function>().ok()).and_then(|q| {
        let at = JsValue::from_str("meta[http-equiv=\"Content-Security-Policy\"]");
        document.as_ref().and_then(|d| q.call1(d, &at).ok())
    });
    meta.and_then(|m| get(&m, "content"))
        .and_then(|c| c.as_string())
        .is_some_and(|c| c.contains("upgrade-insecure-requests"))
}

/// Whether this page may take `relay`: plain HTTP only from a non-https page or one upgrading insecure requests, so no
/// blocked request is ever issued.
fn this_page_takes(relay: &svrngs_core::relay::Url) -> bool {
    let https_page = get(&js_sys::global(), "location")
        .and_then(|l| get(&l, "protocol"))
        .and_then(|p| p.as_string())
        .is_some_and(|p| p == "https:");
    relay.scheme() == "https" || !https_page || upgrades_insecure()
}

/// The ways to a group: the relays its link carries, then those its keeper names in `meets`, each once and each one
/// this page's policy takes.
fn ways_in(link: Vec<svrngs_core::relay::Url>, meets: &[String]) -> Vec<RelayUrl> {
    let named = meets.iter().filter_map(|one| relay::parse(one).ok());
    let mut ways: Vec<RelayUrl> = Vec::new();
    for way in link.into_iter().map(RelayUrl::from).chain(named) {
        if this_page_takes(&way) && !ways.contains(&way) {
            ways.push(way);
        }
    }
    ways
}

/// The relay `via` names, parsed, or none when it names none: refused
/// when it is not one.
fn named(via: &Option<String>) -> Result<Option<RelayUrl>, JsError> {
    (via.as_deref().map(relay::parse).transpose())
        .or_else(|e| refuse!("LAYER parse: REFUSED — {via:?} is not a relay: {e}"))
}

/// Every relay `relays` names, parsed, refused at the first that is not
/// one, else `or`: what a pass's holder is handed; refused with none.
fn handed(relays: &[String], or: Option<&RelayUrl>) -> Result<Vec<RelayUrl>, JsError> {
    let parsed = relays.iter().map(|relay| relay::parse(relay)).collect::<Result<_, _>>();
    let mut parsed: Vec<RelayUrl> = parsed.map_err(|e| JsError::new(&format!("{relays:?} is not a relay: {e}")))?;
    // A pass kept before relay fallbacks names one relay and no `relays`, so the lend's named relay is the data
    // endpoint's way in (web/lend.js `direct`).
    if parsed.is_empty() {
        parsed.extend(or.cloned());
    }
    if parsed.is_empty() {
        refuse!("LAYER parse: REFUSED — no relay handed, and the page asks n0's lookup for none")
    }
    Ok(parsed)
}

/// [`bind`] for the group of `token`: its issuer and every relay it carries that this page takes; refused when none is
/// left (relay-park (c)).
async fn bind_for(key: Vec<u8>, token: &str, meets: &[String]) -> Result<Bound, JsError> {
    let Some(link) = Token::decode(token) else {
        refuse!("LAYER parse: REFUSED — the fragment is not a link's token: {token}")
    };
    let issuer = computer(link.issuer.as_bytes())?;
    t!("LAYER parse: ok — issuer {issuer}");
    let relays = ways_in(link.relays, meets);
    if relays.is_empty() {
        refuse!("LAYER parse: REFUSED — the link names no relay this page's policy takes")
    }
    bind(key, Some(issuer), relays, None).await
}

/// Binds an endpoint as `key` (32 raw bytes: iroh signs synchronously) through `relays` alone; refused if none answers
/// within [`dial::LINK_WITHIN`].
async fn bind(
    key: Vec<u8>,
    issuer: Option<iroh::PublicKey>,
    relays: Vec<RelayUrl>,
    token: Option<String>,
) -> Result<Bound, JsError> {
    t!("LAYER page: wasm module loaded and dial entered (iroh =1.4.2)");

    // ── LAYER 1: the person's key, then the link's token ───────────────────
    let secret = match <[u8; 32]>::try_from(key.as_slice()) {
        Ok(bytes) => iroh::SecretKey::from_bytes(&bytes),
        Err(_) => refuse!(
            "LAYER key: REFUSED — the page holds {} bytes, not a key's 32",
            key.len()
        ),
    };
    t!("LAYER key: ok — the key {}", secret.public());
    // The link's or handed relays, no address lookup: n0's relays and lookup are no part of a phone's path
    // (relay-default). Dotless, as WebKit reaches them.
    relays.iter().for_each(|relay| t!("LAYER parse: ok — relay {relay}"));
    // The preset's provider is ring's (iroh's `tls-ring`); the page's is
    // ring's with the hybrid key exchange offered first (svrngs-kx).
    let builder = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .crypto_provider(std::sync::Arc::new(svrngs_kx::provider()))
        .secret_key(secret)
        .relay_mode(presented_at(&relays, token));

    // ── LAYER 2: wasm bindgen / iroh endpoint construction ─────────────────
    t!("LAYER wasm-bindgen/iroh-endpoint: binding a browser endpoint (relay-only)…");
    // It offers no protocol: a browser is never dialled (DESIGN §3, call 2).
    let ep = match builder.bind().await {
        Ok(e) => e,
        Err(e) => {
            refuse!("LAYER wasm-bindgen/iroh-endpoint: REFUSED — endpoint bind failed: {e}")
        }
    };
    t!(
        "LAYER wasm-bindgen/iroh-endpoint: ok — local endpoint {} bound",
        ep.id()
    );

    // ── LAYER 3: relay connect ─────────────────────────────────────────────
    t!("LAYER relay-connect: waiting for the relay handshake (endpoint.online())…");
    let within = dial::LINK_WITHIN;
    if n0_future::time::timeout(within, ep.online()).await.is_err() {
        ep.close().await;
        refuse!("LAYER relay-connect: REFUSED — no relay answered within {within:?}, and the endpoint is closed")
    }
    t!("LAYER relay-connect: ok — endpoint reports online (relay handshake done)");
    Ok(Bound { ep, issuer, relays })
}

/// `relays`, each presented `token` if any, by which a group's own relay admits a lend worker's key (self-host); the
/// build's fallback and n0's ignore it.
fn presented_at(relays: &[RelayUrl], token: Option<String>) -> iroh::RelayMode {
    let map: iroh::RelayMap = relays.iter().cloned().collect();
    iroh::RelayMode::Custom(match token {
        Some(token) => map.with_auth_token(token),
        None => map,
    })
}

/// Dials `to` (64 hex) or the token's issuer on `alpn`: via the group's named relay if this page takes it, else every
/// link relay at once, so none stalls.
async fn reach(
    bound: &Bound,
    to: Option<String>,
    via: Option<String>,
    alpn: Alpn,
    within: Option<std::time::Duration>,
) -> Result<Dialled, JsError> {
    // The issuer's dial is held as iroh holds one, a lender's as `dial::held` says: a lender's 4 s of silence would end
    // the issuer's early (v1ui-race (a)).
    let held = to
        .as_ref()
        .map_or_else(Default::default, |_| dial::held(Some(dial::QUEUED)));
    let node_id = match to {
        None => match bound.issuer {
            Some(issuer) => issuer,
            None => refuse!("LAYER parse: REFUSED — no computer named to dial"),
        },
        Some(to) => match <[u8; 32]>::try_from(hex::decode(&to).unwrap_or_default().as_slice()) {
            Ok(bytes) => computer(&bytes)?,
            Err(_) => refuse!("LAYER parse: REFUSED — {to:?} is not a computer's key"),
        },
    };
    let named = named(&via)?;
    // A pass's holder has no document to judge the page's policy by; its relays were taken by the page that handed them
    // ([`relays_of`]), so take as handed.
    let mut routes = bound.relays.clone();
    match named {
        Some(relay) if bound.issuer.is_none() || this_page_takes(&relay) => {
            t!("LAYER parse: ok — {node_id}'s group names its relay {relay}, tried beside every way this endpoint knows");
            if !routes.contains(&relay) {
                routes.push(relay);
            }
        }
        Some(relay) => t!("LAYER parse: {node_id}'s group names {relay}, which this page's policy does not take, so the link's routes are tried"),
        None => t!("LAYER parse: no relay named for {node_id} — its group names none, or the page refused it — so every relay the link carries is tried"),
    }

    // The relay this endpoint is at, named beside the one that answers.
    let at = bound.ep.addr().relay_urls().next().cloned();
    let opts = iroh::endpoint::ConnectOptions::new().with_transport_config(held);
    use n0_future::StreamExt as _;
    let mut tries = n0_future::FuturesUnordered::new();
    for relay in &routes {
        let (ep, opts, alpn) = (bound.ep.clone(), opts.clone(), alpn.bytes());
        let addr = iroh::EndpointAddr::from_parts(node_id, [iroh::TransportAddr::Relay(relay.clone())]);
        tries.push(async move {
            t!("LAYER tls/alpn+relay: dialing {node_id} on the {alpn:?} protocol through {relay}…");
            let connect =
                async { Ok::<_, iroh::endpoint::ConnectError>(ep.connect_with_opts(addr, alpn, opts).await?.await?) };
            match within {
                Some(within) => (relay, n0_future::time::timeout(within, connect).await),
                None => (relay, Ok(connect.await)),
            }
        });
    }
    let (mut timed_out, mut failed) = (false, None);
    while let Some((relay, dialled)) = tries.next().await {
        match dialled {
            Ok(Ok(conn)) => {
                let own = Some(relay) == at.as_ref();
                t!("LAYER relay chosen: {relay}, this page's own: {own}");
                t!("LAYER tls/alpn+relay: ok — QUIC connection established to {node_id} on the {alpn:?} protocol");
                t!(
                    "LAYER tls/alpn: negotiated ALPN = {:?}",
                    String::from_utf8_lossy(conn.alpn())
                );
                t!("LAYER tls/kx: negotiated key exchange = {:?}", dial::kx_group(&conn));
                // HTTP rides a bi-stream per request (`Dialled::fetch`); the tries still in flight drop with the set,
                // so no losing route is left dialling.
                return Ok(Dialled { ep: None, conn });
            }
            Ok(Err(e)) => {
                t!("LAYER tls/alpn+relay: a route failed: {e}");
                failed = Some(e);
            }
            Err(_) => timed_out = true,
        }
    }
    match failed {
        Some(e) if !timed_out => {
            refuse!("LAYER tls/alpn+relay: REFUSED — connect() failed on every route: {e}")
        }
        _ => refuse!("LAYER tls/alpn+relay: REFUSED — not answered in {within:?}: asleep"),
    }
}

/// An endpoint a dial owns, closed once the last user lets go: dropped without `close`, it aborts its connections
/// mid-fetch (watched 2026-11-19).
struct Owned(iroh::Endpoint);

impl Drop for Owned {
    fn drop(&mut self) {
        let ep = self.0.clone();
        t!(
            "RUNTIME: the endpoint {} rides nothing now, closed",
            ep.id().fmt_short()
        );
        wasm_bindgen_futures::spawn_local(async move { ep.close().await });
    }
}

/// A computer the page has dialled: each request to it is one bi-stream of
/// the connection, spoken by hyper's HTTP/1 client ([`http`]).
#[wasm_bindgen]
pub struct Dialled {
    /// The dial's share of its endpoint: one it bound itself, or a direct path's data endpoint; none when dialled from
    /// an [`Endpoint`], which outlives it.
    ep: Option<std::rc::Rc<Owned>>,
    conn: iroh::endpoint::Connection,
}

#[wasm_bindgen]
impl Dialled {
    /// Asks the computer `method path` with `headers` (`[name, value]` pairs, as named) and `body` (a byte
    /// `ReadableStream` or null): a streamed `Response`.
    pub fn fetch(
        &self,
        method: String,
        path: String,
        headers: js_sys::Array,
        body: Option<web_sys::ReadableStream>,
    ) -> js_sys::Promise {
        let (conn, ep) = (self.conn.clone(), self.ep.clone());
        let open = conn.close_reason().is_none();
        wasm_bindgen_futures::future_to_promise(async move {
            match http::fetch((conn.clone(), ep), method.clone(), path.clone(), headers, body).await {
                Ok(response) => Ok(response.into()),
                Err(e) => {
                    // Given up while asked, its computer silent for the whole idle timeout (`dial::held`): asleep, said
                    // with no redial. Given up before asking: redialled.
                    let silent = open && matches!(conn.close_reason(), Some(iroh::endpoint::ConnectionError::TimedOut));
                    let e = if silent { format!("asleep: {e}") } else { e.to_string() };
                    emit(&format!(
                        "HTTP: {method} {path} — REFUSED — {e}; closed {:?}",
                        conn.close_reason()
                    ));
                    Err(js_sys::Error::new(&e).into())
                }
            }
        })
    }

    /// Asks to switch `path` to another protocol (a WebSocket `Upgrade`, u5-2): `{status, headers, readable,
    /// writable}`, raw bytes once `status` is 101.
    pub fn socket(&self, path: String, headers: js_sys::Array) -> js_sys::Promise {
        let (conn, ep) = (self.conn.clone(), self.ep.clone());
        wasm_bindgen_futures::future_to_promise(async move {
            http::socket((conn, ep), &path, &headers).await.map_err(|e| {
                emit(&format!("HTTP: a socket at {path} — REFUSED — {e}"));
                js_sys::Error::new(&e.to_string()).into()
            })
        })
    }

    /// Close the dial, and every stream with it: its endpoint when it
    /// bound one for itself, else its connection.
    pub fn close(&self) -> js_sys::Promise {
        let (ep, conn) = (self.ep.clone(), self.conn.clone());
        wasm_bindgen_futures::future_to_promise(async move {
            match ep {
                Some(ep) => ep.0.close().await,
                None => conn.close(0u32.into(), b"done"),
            }
            Ok(JsValue::UNDEFINED)
        })
    }
}

/// Dials `token`'s issuer on the redeem protocol, which a key in no group may speak, to ask and redeem ([`join`]), from
/// its own endpoint, closed with it.
#[wasm_bindgen]
pub async fn connect_to_join(key: Vec<u8>, token: String) -> Result<Dialled, JsError> {
    let bound = bind_for(key, &token, &[]).await?;
    let conn = reach(&bound, None, None, Alpn::Redeem, None).await?.conn;
    let ep = Some(std::rc::Rc::new(Owned(bound.ep)));
    Ok(Dialled { ep, conn })
}

/// Binds one endpoint for the service worker to dial every lender from (DESIGN §3, call 3): a relay keeps one endpoint
/// per key, setting the older aside.
#[wasm_bindgen]
pub async fn endpoint(key: Vec<u8>, token: String, meets: Option<Vec<String>>) -> Result<Endpoint, JsError> {
    let bound = bind_for(key, &token, &meets.unwrap_or_default()).await?;
    Ok(Endpoint { bound })
}

/// Binds one endpoint for a pass's holder through `relays`, refused with none (DESIGN §3, call 6); given no group
/// token, it presents `pass` and `link`.
#[wasm_bindgen]
pub async fn holder_endpoint(
    key: Vec<u8>,
    relays: Vec<String>,
    pass: String,
    link: Option<String>,
) -> Result<Endpoint, JsError> {
    let parsed = handed(&relays, None)?;
    let bound = bind(key, None, parsed, Some(presenting(&pass, link.as_deref()))).await?;
    Ok(Endpoint { bound })
}

/// The first relay a link's `token` carries, dotless, or none: whether a
/// link is one this build can read at all (u5-2).
#[wasm_bindgen]
pub fn relay_of(token: String) -> Result<Option<String>, JsError> {
    let link = Token::decode(&token).ok_or_else(|| JsError::new("not a link's token"))?;
    Ok(link.relays.first().map(|r| RelayUrl::from(r.clone()).to_string()))
}

/// Every relay a link's `token` carries that this page takes, dotless, in order: handed to a pass's holder in place of
/// the token (u5-2; relay fallbacks).
#[wasm_bindgen]
pub fn relays_of(token: String, meets: Option<Vec<String>>) -> Result<Vec<String>, JsError> {
    let link = Token::decode(&token).ok_or_else(|| JsError::new("not a link's token"))?;
    let ways = ways_in(link.relays, &meets.unwrap_or_default());
    Ok(ways.iter().map(ToString::to_string).collect())
}

/// Whether this page's policy takes `relay`, asked before handing a lend's worker its lender's relay, so the worker
/// never gets one the page refuses.
#[wasm_bindgen]
pub fn relay_taken(relay: String) -> bool {
    relay::parse(&relay).is_ok_and(|url| this_page_takes(&url))
}

/// The key of the computer that made the link `token`, 64 hex: the one
/// [`Endpoint::dial_link`] dials (v1ui-reach (c)).
#[wasm_bindgen]
pub fn issuer_of(token: String) -> Result<String, JsError> {
    let link = Token::decode(&token).ok_or_else(|| JsError::new("not a link's token"))?;
    Ok(hex::encode(link.issuer.as_bytes()))
}

/// The borrow link `raw` as JSON (svrngs-core `borrow::Link`): token, library's key, lend's label and name, and the
/// two names.
#[wasm_bindgen]
pub fn borrow_of(raw: String) -> Option<String> {
    let link = svrngs_core::borrow::Link::parse(&raw)?;
    let (issuer, label) = (hex::encode(link.token.issuer.as_bytes()), link.label().to_string());
    let said = serde_json::json!({ "token": link.token.encode(), "issuer": issuer, "label": label,
        "lend": link.lend, "from": link.from, "to": link.to });
    Some(said.to_string())
}

/// The key the borrow link `raw` signs passes with, 32 bytes; held in memory as a group's person's key is.
#[wasm_bindgen]
pub fn borrow_key(raw: String) -> Result<Vec<u8>, JsError> {
    let link = svrngs_core::borrow::Link::parse(&raw).ok_or_else(|| JsError::new("not a borrow link"))?;
    Ok(link.token.key().to_bytes().to_vec())
}

/// Whether a computer whose answer carries `version` (or none) runs an older svrngs than this page, by the node's one
/// rule ([`version::older`]).
#[wasm_bindgen]
pub fn older(version: Option<u32>) -> bool {
    version::older(version)
}

/// Whether a computer whose answer carries `version` takes a pass carried
/// by its holder's link: the node's rule ([`version::links`]).
#[wasm_bindgen]
pub fn links(version: Option<u32>) -> bool {
    version::links(version)
}

/// This build's version, which the page sends as `x-svrngs-version` at the phone's discovery edge (SCOPE_PARALLEL.md),
/// so a page and a computer agree.
#[wasm_bindgen]
pub fn current_version() -> u32 {
    version::VERSION
}

/// The DNS label of lend `name` of kind `kind` by `lender` (64 hex), in `group` when its group carries it, as `version`
/// lists it (`Label::lent`).
#[wasm_bindgen]
pub fn label(
    lender: String,
    name: String,
    kind: String,
    group: Option<String>,
    version: Option<u32>,
) -> Result<String, JsError> {
    let key: [u8; 32] = (hex::decode(&lender).ok().and_then(|k| k.try_into().ok()))
        .ok_or_else(|| JsError::new("not a computer's key"))?;
    let carried = group.as_deref().filter(|_| version::carried_once(version));
    Ok(Label::lent(&key, &name, carried.map(|g| (kind.as_str(), g))).to_string())
}

/// Whether `raw` is a lend's label (`Label::parse`): a host starting with one is a lend's origin, so the group's page
/// there is not served by the worker.
#[wasm_bindgen]
pub fn is_label(raw: String) -> bool {
    Label::parse(&raw).is_some()
}

/// The label under which a port's app lent by `lender` writes `kind`'s part of `group`: what its write pass names
/// (grant.rs `carries`).
#[wasm_bindgen]
pub fn carried_label(lender: String, kind: String, group: String) -> Result<String, JsError> {
    let name = svrngs_core::pass::carried_name(&kind, &group);
    Label::of_hex(&lender, &name)
        .map(|l| l.to_string())
        .ok_or_else(|| JsError::new("not a computer's key"))
}

/// The pass: `person` lets `holder` (64 hex) act as them for `app` and the lends `reads` until `until`, Unix seconds
/// (u5-2, sup-1; svrngs-core `Pass`).
#[wasm_bindgen]
pub fn pass(
    person: Vec<u8>,
    holder: String,
    app: String,
    reads: Vec<String>,
    until: f64,
    approver: Option<String>,
) -> Result<String, JsError> {
    let parse = |l: &String| Label::parse(l).ok_or_else(|| JsError::new(&format!("{l} is not a lend's label")));
    let app = parse(&app)?;
    let reads = reads.iter().map(parse).collect::<Result<Vec<_>, _>>()?;
    Ok(Pass::approvable(&signing(person)?, &holder, (app, reads), until as i64, approver).encode())
}

/// The key of 32 bytes `key`, as the record spells an actor: a holder's,
/// which a pass names.
#[wasm_bindgen]
pub fn actor(key: Vec<u8>) -> Result<String, JsError> {
    Ok(svrngs_core::actor_of(&signing(key)?))
}

fn signing(key: Vec<u8>) -> Result<svrngs_core::SigningKey, JsError> {
    let bytes = <[u8; 32]>::try_from(key.as_slice()).map_err(|_| JsError::new("a key is 32 bytes"))?;
    Ok(svrngs_core::SigningKey::from_bytes(&bytes))
}

/// The bytes a pass's holder signs for its link to `to` (64 hex); given `sig`, the link the door reads as
/// `x-svrngs-link` (`authority::resolve`).
#[wasm_bindgen]
pub fn link(pass: String, to: String, sig: Option<Vec<u8>>) -> Result<Vec<u8>, JsError> {
    let mut link = Pass::decode(&pass).ok_or_else(|| JsError::new("not a pass"))?.link(&to);
    match sig {
        None => Ok(link.message()),
        Some(sig) => {
            link.sig = hex::encode(sig);
            Ok(link.encode().into_bytes())
        }
    }
}

/// The line `key` signs in `group` at `seq` after `prev`, at `ts` Unix seconds: a phone's own yes to the app `app` at
/// `files`, built here (svrngs-core `Runs::yes`), so a computer's answer is never signed as another act.
#[wasm_bindgen]
pub fn sign_yes(
    key: Vec<u8>,
    group: String,
    ts: f64,
    seq: f64,
    prev: Option<String>,
    app: String,
    files: String,
) -> Result<String, JsError> {
    let key = signing(key)?;
    let files = serde_json::from_str(&files).ok();
    let yes = files.and_then(|files| svrngs_core::Runs::yes(&app, files));
    let unsaid = format!("{app}’s new version wasn’t opened: the computer named none of its files. Try again.");
    let act = serde_json::to_string(&yes.ok_or_else(|| JsError::new(&unsaid))?)?;
    let mut line = unsigned(svrngs_core::actor_of(&key), group, (ts, seq, prev), act, None)?;
    line.kind.sig = svrngs_core::sign_ring_op(&key, &line.id);
    Ok(serde_json::to_string(&line)?)
}

/// The line for `act` by `actor` (64 hex) before its signature, under the pass `grant`, and the bytes its holder
/// signs (svrngs-core `unsigned_act`).
#[wasm_bindgen]
pub fn unsigned_line(
    actor: String,
    group: String,
    ts: f64,
    seq: f64,
    prev: Option<String>,
    act: String,
    grant: String,
) -> Result<js_sys::Array, JsError> {
    let grant = Pass::decode(&grant).ok_or_else(|| JsError::new("not a pass"))?;
    let line = unsigned(actor, group, (ts, seq, prev), act, Some(grant))?;
    let message = js_sys::Uint8Array::from(svrngs_core::ring_op_message(&line.id).as_slice());
    Ok(js_sys::Array::of2(&serde_json::to_string(&line)?.into(), &message))
}

/// The signer's approval of `line` and the bytes `approver` signs in WebCrypto (HOLDER_APPROVAL §3.D); only on a live
/// `reach` pass, line within 5 min.
#[wasm_bindgen]
pub fn approve_line(
    approver: String,
    group: String,
    reach: String,
    grant: String,
    line: String,
    now: f64,
) -> Result<js_sys::Array, JsError> {
    let reach = Pass::decode(&reach).ok_or_else(|| JsError::new("not a reach pass"))?;
    let issued = Pass::decode(&grant).ok_or_else(|| JsError::new("not an issued grant"))?;
    let line: svrngs_core::Op<svrngs_core::SignedOp> = serde_json::from_str(&line)?;
    let pass = svrngs_core::approve_in_open(&approver, &group, &reach, &issued, &line, now as i64)
        .map_err(|error| JsError::new(&format!("{error:?}")))?;
    let message = js_sys::Uint8Array::from(pass.approval_message().as_slice());
    Ok(js_sys::Array::of2(&serde_json::to_string(&pass)?.into(), &message))
}

type Stamp = (f64, f64, Option<String>);

fn unsigned(
    actor: String,
    group: String,
    (ts, seq, prev): Stamp,
    act: String,
    grant: Option<Pass>,
) -> Result<svrngs_core::Op<svrngs_core::SignedOp>, JsError> {
    let kind = svrngs_core::SignedOp {
        act: svrngs_core::RailAct::from_json(serde_json::from_str(&act)?).map_err(|e| JsError::new(&e.to_string()))?,
        prev: prev.map(|p| serde_json::from_value(p.into())).transpose()?,
        seq: seq as u64,
        sig: String::new(),
        on_behalf_of: None,
        view: None,
        grant,
    };
    Ok(svrngs_core::unsigned_act(actor, &group, ts as i64, kind))
}

/// A phone's write to the app at `label`, checked (set.rs `Asked`): `[message, set, place]` to sign, `[]` where it
/// changes nothing, or `[null, words]`.
#[wasm_bindgen]
pub fn set_checked(label: String, asked: String) -> Result<js_sys::Array, JsError> {
    let asked: set::Asked = serde_json::from_str(&asked)?;
    Ok(match set::signed(&label, &asked) {
        Ok(Some((message, set, place))) => {
            let message = js_sys::Uint8Array::from(message.as_slice());
            js_sys::Array::of3(&message.into(), &set.into(), &place.into())
        }
        Ok(None) => js_sys::Array::new(),
        Err(words) => js_sys::Array::of2(&JsValue::NULL, &words.into()),
    })
}

/// `set`, as `set_checked` made it, with its approver's signature `sig`,
/// hex: the set a phone carries, postcard's bytes in base64.
#[wasm_bindgen]
pub fn set_sealed(set: String, sig: String) -> Result<String, JsError> {
    set::sealed(&set, &sig).ok_or_else(|| JsError::new("not a set and its signature"))
}

/// The act, JSON, an app `kind`'s page asks for with `body`, as the door
/// shapes it (svrngs-core's `app_act`); none for a body that is not one.
#[wasm_bindgen]
pub fn app_act(kind: String, body: Vec<u8>) -> Option<String> {
    svrngs_core::grant::app_act(&kind, &body).map(|act| act.to_string())
}

/// A browser endpoint bound with the person's key, online at a relay.
#[wasm_bindgen]
pub struct Endpoint {
    bound: Bound,
}

#[wasm_bindgen]
impl Endpoint {
    /// Dials `lender` (64 hex) through its group's named `relay` on the members' protocol (DESIGN §3, call 4);
    /// [`Dialled::close`] closes only its connection.
    pub async fn dial(&self, lender: String, relay: Option<String>) -> Result<Dialled, JsError> {
        reach(&self.bound, Some(lender), relay, Alpn::Member, Some(dial::DIAL_WITHIN)).await
    }

    /// Dials the link's maker on the members' protocol, given up at [`dial::LINK_WITHIN`], from this endpoint, the one
    /// a relay keeps per key (v1ui-race (a)).
    pub async fn dial_link(&self) -> Result<Dialled, JsError> {
        reach(&self.bound, None, None, Alpn::Member, Some(dial::LINK_WITHIN)).await
    }

    /// Dials `lender` through `relay`, as [`Self::dial`], on the pass holders' protocol: every request presents the
    /// pass (u5-2).
    pub async fn dial_lend(&self, lender: String, relay: Option<String>) -> Result<Dialled, JsError> {
        reach(&self.bound, Some(lender), relay, Alpn::Lend, Some(dial::DIAL_WITHIN)).await
    }

    /// Dials `lender` through `relay` on the WebRTC protocol (webrtc.rs `OFFER_ROUTE`): the offer and answer cross on
    /// this connection, the pass presented.
    pub async fn dial_webrtc(&self, lender: String, relay: Option<String>) -> Result<Dialled, JsError> {
        reach(&self.bound, Some(lender), relay, Alpn::WebRtc, Some(dial::DIAL_WITHIN)).await
    }

    /// Close the endpoint, and every dial from it.
    pub async fn close(&self) {
        self.bound.ep.close().await;
    }
}

// The direct path (webrtc-page; RELAY_COMMONS 4): a fresh data endpoint whose datagrams the window's channel carries;
// workers lack RTCPeerConnection.

// The wire, the node's file compiled here too (the port map). Formatted
// by its own crate's rustfmt.toml, not by this one's, as `relay` above is.
#[path = "../../crates/svrngs-node/src/webrtc/wire.rs"]
#[rustfmt::skip]
mod wire;
// The path timing both ends carry, the node's file too (webrtc-page; the
// spike's README, "The pre-requisites" 1), formatted as the node's.
#[path = "../../crates/svrngs-node/src/webrtc/paths.rs"]
#[rustfmt::skip]
mod paths;

/// The wire's receive side, one sender per attempt: thread-locals were one per worker, so a second attempt sent the
/// first's datagrams to its window.
type Arrived = tokio::sync::mpsc::UnboundedSender<(wire::PeerKey, Vec<u8>)>;

/// A free function, not a method: the data endpoint's dial holds its object borrowed, so wasm-bindgen would refuse the
/// call and drop handshake replies.
fn data_push(arrived: &Arrived, peer: wire::PeerKey, datagram: js_sys::Uint8Array) {
    let _ = arrived.send((peer, datagram.to_vec()));
}

/// The fresh data endpoint of a lend's direct path, and the connection it
/// dials: the spike's `Data` (page/src/lib.rs:231-337).
#[wasm_bindgen]
pub struct Direct {
    data: std::rc::Rc<Owned>,
    conn: Option<iroh::endpoint::Connection>,
    peer: iroh::EndpointId,
    relay: Option<RelayUrl>,
    arrived: Arrived,
}

/// Binds a fresh data endpoint for `lender` through `relays`; datagrams go out to `out`, in by [`data_push`]; it
/// presents `pass` and `link` (self-host).
#[wasm_bindgen]
pub async fn direct_start(
    lender: String,
    relay: Option<String>,
    relays: Option<Vec<String>>,
    out: js_sys::Function,
    key: Vec<u8>,
    pass: String,
    link: String,
) -> Result<Direct, JsError> {
    let lender: iroh::EndpointId = lender.parse().map_err(|e| {
        JsError::new(&format!(
            "LAYER parse: REFUSED — {lender:?} is not a computer's key: {e}"
        ))
    })?;
    let named = named(&relay)?;
    let parsed = handed(&relays.unwrap_or_default(), named.as_ref())?;
    let secret = iroh::SecretKey::from_bytes(&signing(key)?.to_bytes());
    t!("LAYER key: ok — the data endpoint's key {}", secret.public());
    let me = *secret.public().as_bytes();
    let (arrived, arrivals) = tokio::sync::mpsc::unbounded_channel();
    // The wire's send must be `Send` and `out` is not, so datagrams queue to a local task owning `out`; it ends when
    // the wire, and so the endpoint, drops.
    let (sent, mut sending) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    wasm_bindgen_futures::spawn_local(async move {
        while let Some(datagram) = sending.recv().await {
            let _ = out.call1(&JsValue::NULL, &js_sys::Uint8Array::from(&datagram[..]));
        }
    });
    let send: wire::Send = std::sync::Arc::new(move |_to: &wire::PeerKey, datagram: &[u8]| {
        let _ = sent.send(datagram.to_vec());
    });
    let data = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .crypto_provider(std::sync::Arc::new(svrngs_kx::provider()))
        .secret_key(secret)
        .relay_mode(presented_at(&parsed, Some(presenting(&pass, Some(&link)))))
        .add_custom_transport(wire::Wire::new(&me, arrivals, send))
        .transport_config(paths::quick_paths(Some(dial::QUEUED)))
        .bind()
        .await
        .map_err(|e| {
            JsError::new(&format!(
                "LAYER wasm-bindgen/iroh-endpoint: REFUSED — data endpoint bind failed: {e}"
            ))
        })?;
    Ok(Direct {
        data: std::rc::Rc::new(Owned(data)),
        conn: None,
        peer: lender,
        relay: named.or_else(|| parsed.first().cloned()),
        arrived,
    })
}

#[wasm_bindgen]
impl Direct {
    /// Drives the WebRTC offer and answer over `port` and `dial`, then dials the data endpoint once the channel opens
    /// (webrtc-page); none if it never does.
    pub async fn go(
        &mut self,
        dial: &Dialled,
        headers: js_sys::Array,
        port: web_sys::MessagePort,
    ) -> Result<Option<Dialled>, JsError> {
        let ask = js_sys::Object::new();
        js_sys::Reflect::set(&ask, &"webrtc".into(), &"ask".into()).map_err(page)?;
        port.post_message(ask.as_ref()).map_err(page)?;
        // The offer (the window's SDP, JSON) POSTed to the lender through
        // `dial`, on the WebRTC protocol, with `headers`: its answer, JSON.
        let offer = told(&port, "offer").await?.as_string().unwrap_or_default();
        let body = format!("{{\"key\":\"{}\",\"offer\":{}}}", self.data.0.id(), offer);
        let pair = |name: &str, value: &str| js_sys::Array::of2(&name.into(), &value.into());
        headers.push(&pair("content-type", "application/json"));
        headers.push(&pair("content-length", &body.len().to_string()));
        let blob = web_sys::Blob::new_with_str_sequence(&js_sys::Array::of1(&body.into()))
            .map_err(|e| JsError::new(&format!("the offer is not a body: {e:?}")))?;
        let answer = http::fetch(
            (dial.conn.clone(), None),
            "POST".into(),
            paths::OFFER_ROUTE.into(),
            headers,
            Some(blob.stream()),
        )
        .await
        .map_err(|e| JsError::new(&format!("the offer was not answered: {e}")))?;
        let text = wasm_bindgen_futures::JsFuture::from(answer.text().map_err(page)?).await;
        if !answer.ok() {
            let words = text.ok().and_then(|t| t.as_string()).unwrap_or_default();
            refuse!("the offer was refused: {} {words}", answer.status())
        }
        let answer = text.map_err(page)?.as_string().unwrap_or_default();
        let said = js_sys::Object::new();
        js_sys::Reflect::set(&said, &"answer".into(), &answer.into()).map_err(page)?;
        port.post_message(&said).map_err(page)?;
        told(&port, "open").await?;
        // The channel is open: what it brings goes to the free `data_push`,
        // and the data endpoint dials (WebRTC alone, then with the relay).
        let (arrived, peer) = (self.arrived.clone(), *self.peer.as_bytes());
        each_told(&port, "datagram", move |bytes| {
            data_push(&arrived, peer, js_sys::Uint8Array::new(&bytes))
        });
        // The spike's Q1 dials: WebRTC alone, then with the relay; iroh may put the second on the relay alone, so both
        // are kept, and the channel's one carries.
        let (data, peer) = (&self.data.0, self.peer);
        let dial = |at: Vec<iroh::TransportAddr>, what: &'static str| async move {
            let to = iroh::EndpointAddr::from_parts(peer, at);
            let dialled = data.connect(to, Alpn::Lend.bytes()).await;
            // Each of the two handshakes says its group: `dial webrtc` has
            // the window's channel alone to cross, so its hello rode it.
            if let Ok(kx) = dialled.as_ref().map(dial::kx_group) {
                t!("LAYER tls/kx: {what}: negotiated key exchange = {kx:?}");
            }
            dialled.map_err(|e| JsError::new(&format!("{what}: {e}")))
        };
        let custom = iroh::TransportAddr::Custom(wire::addr_of(self.peer.as_bytes()));
        let first = dial(vec![custom.clone()], "dial webrtc").await?;
        let mut at = vec![custom];
        if let Some(relay) = &self.relay {
            at.push(iroh::TransportAddr::Relay(relay.clone()));
        }
        let second = dial(at, "dial both").await?;
        self.conn = Some(if on_the_channel(&second, false) { second } else { first });
        // iroh may settle on the relay while the channel opens, so wait up to `paths::PATH_IDLE` for `webrtc` to be
        // selected; else the relay carries, traced.
        let by = n0_future::time::Instant::now() + paths::PATH_IDLE;
        while !self.webrtc_selected() && n0_future::time::Instant::now() < by {
            n0_future::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        if !self.webrtc_selected() {
            t!("RUNTIME: the direct path settled without webrtc: {}", self.paths());
        }
        // The data connection, as a dial the worker's fetches go through
        // (`web/lend.js` `dials`), owning its share of the data endpoint.
        Ok(self.conn.clone().map(|conn| Dialled {
            ep: Some(self.data.clone()),
            conn,
        }))
    }

    /// Whether the data connection's selected path is the custom one (the
    /// window's channel), as [`Self::paths`] spells it.
    fn webrtc_selected(&self) -> bool {
        self.conn.as_ref().is_some_and(|conn| on_the_channel(conn, true))
    }

    /// Whether the direct path stands: the data connection open with the window's channel among its paths; iroh drops a
    /// path silent for `paths::PATH_IDLE`.
    pub fn on(&self) -> bool {
        let on = (self.conn.as_ref()).is_some_and(|conn| conn.close_reason().is_none() && on_the_channel(conn, false));
        t!("RUNTIME: the direct path to {} stands: {on}", self.peer.fmt_short());
        on
    }

    /// The data connection's paths now: each one's kind, whether it is the
    /// one selected, and its round trip, as JSON (the spike's `paths`).
    pub fn paths(&self) -> String {
        let Some(conn) = self.conn.as_ref() else {
            return "[]".into();
        };
        let list: Vec<serde_json::Value> = conn
            .paths()
            .iter()
            .map(|p| {
                let kind = match p.remote_addr() {
                    iroh::TransportAddr::Relay(_) => "relay",
                    iroh::TransportAddr::Custom(_) => "webrtc",
                    _ => "other",
                };
                serde_json::json!({ "kind": kind, "selected": p.is_selected(), "rtt_ms": p.rtt().as_millis() as u64 })
            })
            .collect();
        serde_json::Value::Array(list).to_string()
    }
}

/// Whether `conn`'s paths hold the window's channel ([`Direct::paths`]), the selected path alone when `only_selected`.
fn on_the_channel(conn: &iroh::endpoint::Connection, only_selected: bool) -> bool {
    let custom = |addr: &iroh::TransportAddr| matches!(addr, iroh::TransportAddr::Custom(_));
    (conn.paths().iter()).any(|p| (p.is_selected() || !only_selected) && custom(p.remote_addr()))
}

/// `what`'s value in a message `port` brings, as a promise (webrtc-page); later messages are let be, and a value never
/// sent leaves it waiting.
async fn told(port: &web_sys::MessagePort, what: &str) -> Result<JsValue, JsError> {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        each_told(port, what, move |value| drop(resolve.call1(&JsValue::NULL, &value)));
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.map_err(page)
}

/// Hands `each` every value at `what` in messages `port` brings, replacing its earlier handler: how the worker hears
/// the window (webrtc-page).
fn each_told(port: &web_sys::MessagePort, what: &str, mut each: impl FnMut(JsValue) + 'static) {
    let what = what.to_owned();
    let closure = Closure::wrap(Box::new(move |event: web_sys::MessageEvent| {
        if let Some(value) = get(&event.data(), &what).filter(|v| !v.is_undefined()) {
            each(value);
        }
    }) as Box<dyn FnMut(web_sys::MessageEvent)>);
    port.set_onmessage(Some(closure.as_ref().unchecked_ref()));
    closure.forget();
}

/// The page's own words for a value that could not be read (the wasm's
/// `JsValue` errors): as [`refuse!`] and [`Dialled::fetch`] say them.
fn page(e: JsValue) -> JsError {
    JsError::new(&format!("{e:?}"))
}
