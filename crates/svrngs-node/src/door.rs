// SPDX-License-Identifier: AGPL-3.0-or-later
//! The member door (DESIGN §3): carries a lend's request to its loopback service and back. Only the door sets who is
//! asking; the secret never goes back.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::{Method, StatusCode, Version};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Extension, Json};
use http_body_util::BodyExt;
use hyper::body::Body as _;
use tokio::sync::{mpsc, oneshot};

use crate::declared::read_declared_in;
use crate::events::{Event, Opens};
use crate::iroh::{Dialer, Via};
use crate::lend::{self, Hold, Lend, LendName, Offered, Raw, Source};
use crate::network::Whereabouts;
use crate::register::Member;
use crate::ring_routes::err;
use crate::share::{dropped_of, ShareRefusal};
use crate::surface::AppRoute;
use crate::uid::Unread;
use crate::{register::Visiting, Person, RingRail};
use bound::Unsent;
use eudoxia_community::app;
use eudoxia_community::lend::{self as rules, Admit, Asked};
use limit::{Counts, Reads, Verdict, READS_A_MINUTE};
use svrngs_core::pass::{Label, Pass, Whose};
use svrngs_core::token::Group;

pub mod bound;
pub mod choices;
pub(crate) mod feed;
pub mod limit;
pub(crate) mod mine;
pub(crate) mod named;
pub mod tcp;
pub mod udp;
pub(crate) mod usage;

/// svrngs's own header prefix: every header under it on a request through
/// the door is the door's. A client's is stripped whole.
pub const IDENTITY_PREFIX: &str = "x-svrngs-";

/// The asker's display name from the register. A name is a claim (bash-person): two may share one, so nothing keys on
/// it; accounts use [`USER_HEADER`].
pub const PERSON_HEADER: &str = "x-svrngs-person";

/// The person asking, by first key in the group as lowercase hex; the same on every device (bash-devices), so apps key
/// a person on it. Not a seal key.
pub const KEY_HEADER: &str = "x-svrngs-key";

/// The device asking, by its key in the group (bash-two-at-once). Key per-device state, like a Jellyfin session, on
/// this; a person's on [`KEY_HEADER`].
pub const DEVICE_HEADER: &str = "x-svrngs-device";

/// The name of the account an app makes for the person asking:
/// [`user_name`]'s, unique by their key.
pub const USER_HEADER: &str = "x-svrngs-user";

/// What the door tells a lend of who asks.
pub type Identity = Vec<(HeaderName, HeaderValue)>;

/// The account name: the name in ASCII letters, digits, `-`, `.` (or `person`), `-`, the key's first 16 hex: unique,
/// restart-stable, no `LIKE` chars.
pub fn user_name(person: &Person, key: &str) -> String {
    let kept: String = (person.as_str().chars())
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.')
        .collect();
    let kept = if kept.is_empty() { "person" } else { &kept };
    format!("{kept}-{}", &key[..key.len().min(16)])
}

/// The name and account the door tells a lend for `person`: a guest as their host's guest, with an account of their own
/// ending `.guest` (GUESTS §3.5).
fn told_as(person: &Person, host: Option<&Person>, actor: &str) -> (String, String) {
    let told = host.map_or(person.to_string(), |h| format!("{person} ({h}'s guest)"));
    let user = user_name(person, actor) + if host.is_some() { ".guest" } else { "" };
    (told, user)
}

/// The app asking: the label of the pass's `app` under the person's signature (sup-1). Absent with no pass and no app
/// named; a service reads it as none.
pub const APP_HEADER: &str = "x-svrngs-app";

/// The lend's own label (events-links): its origin's first name, and the `<label>` of `<page>#open=<label>&at=<path>`,
/// so an app can link to itself.
pub const LABEL_HEADER: &str = "x-svrngs-label";

/// `<group>=<page>` for each held group the device stands in, `none` or `unread` when absent; every group, as no
/// request says which it is for.
pub const PAGES_HEADER: &str = "x-svrngs-pages";

/// A person's share of a lend's declared upload in bits a second, on each request and answer: a declared figure (DESIGN
/// §3), never a measured one.
pub const SHARE_HEADER: &str = "x-svrngs-declared-share-bps";

/// The pass a holder presents on the pass holders' protocol (u5-2), in [`Pass::encode`]'s form. Under
/// [`IDENTITY_PREFIX`], so no service receives it.
pub const PASS_HEADER: &str = "x-svrngs-pass";
/// The link a phone's worker presents with its pass (capability-signed), carrying the pass to the worker's dialling
/// key. Without it the dialer holds it.
pub const LINK_HEADER: &str = "x-svrngs-link";

/// Marks svrngs's answers in a lend's place, never the lend's own (dropped), with the [`LendRefusal`] kind, so an app
/// tells the two apart (mnp-1).
pub const REFUSED_HEADER: &str = "x-svrngs-refused";

/// Said to a computer in none of this one's groups, by the door and the
/// node alike, in the asker's words: this computer is the one they reached.
pub const LENDS_NOTHING: &str = "the computer you reached lends nothing to you";

/// One home per [`LendRefusal`] kind: the table below makes the enum, its spelling and its reader, so no kind lacks a
/// word or is spelt twice.
macro_rules! lend_refusals {
    ($($(#[$means:meta])* $kind:ident = $said:literal,)+) => {
        /// Why svrngs answered, not the lend: a closed set (AGENTS 9), each spelt once in [`REFUSED_HEADER`] and the
        /// body's `kind`, as `web/lend.js` spells it.
        #[derive(Debug, Clone, Copy)]
        pub enum LendRefusal {
            $($(#[$means])* $kind,)+
        }

        impl LendRefusal {
            /// Every kind, to read one back from its spelling ([`Self::read`]).
            pub(crate) const ALL: &'static [Self] = &[$(Self::$kind,)+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$kind => $said,)+
                }
            }
        }
    };
}

lend_refusals! {
    /// The lender's computer, or the lend's service on it, did not answer.
    Away = "away",
    /// The pass does not open the lend now: ask the page for another. Its signer is no listed key, so for a borrow link
    /// its library stopped it.
    Pass = "pass",
    /// A listed key signed the pass, refused for the pass itself (its time against this clock, its app, a removal); the
    /// key is still listed.
    Unvouched = "unvouched",
    /// Not open to this asker, or not from where it asks.
    Closed = "closed",
    /// Nothing is lent here by that name.
    Unlent = "unlent",
    /// A path the lend refuses, or that no lend can be asked.
    Path = "path",
    /// As many people as the lend's limit are using it.
    Full = "full",
    /// The computer that lends it cannot read its own state.
    Fault = "fault",
    /// The lend asks, and its person said no yes to the app asking (sup-2).
    Unasked = "unasked",
    /// The lend asks, and its person stopped the app asking.
    Stopped = "stopped",
    /// The asker was removed from the group (U7; DESIGN §6).
    Removed = "removed",
    /// The asker's visit has ended: at its time, by its host's Stop, or as
    /// its host left (guests-door).
    Ended = "ended",
    /// An app hit its write budget (`WRITES_AN_HOUR`) or its read rate on a lend ([`limit::READS_A_MINUTE`]).
    Limit = "limit",
    /// The lender's computer has spent its share of our relay, so a
    /// large answer over it waits (share-refusal; RELAY_COMMONS design 3).
    Share = "share",
    /// Its lender is using it whole for now ([`mine`]).
    Using = "using",
}

impl LendRefusal {
    /// The kind another door marked its answer with: the one spelt so, and none for any other word, never a guess.
    pub(crate) fn read(marked: &[u8]) -> Option<Self> {
        let spelt = |kind: &&Self| kind.as_str().as_bytes() == marked;
        Self::ALL.iter().find(spelt).copied()
    }

    /// svrngs's answer, `status` and `words`, marked as its own.
    pub(crate) fn say(self, status: StatusCode, words: impl Into<String>) -> Response {
        self.said(status, serde_json::json!({ "error": words.into() }))
    }

    /// The door's common answers, each kind's status said once: closed, 403;
    /// a fault of this computer, 500; a path it cannot read, 400.
    pub(crate) fn closed(words: impl Into<String>) -> Response {
        Self::Closed.say(StatusCode::FORBIDDEN, words)
    }

    pub(crate) fn fault(words: impl Into<String>) -> Response {
        Self::Fault.say(StatusCode::INTERNAL_SERVER_ERROR, words)
    }

    pub(crate) fn bad_path(words: impl Into<String>) -> Response {
        Self::Path.say(StatusCode::BAD_REQUEST, words)
    }

    /// svrngs's answer, `status` and `body`, its kind in the body and the
    /// header, its words kept for [`paged`], and its kind for the feed
    /// ([`asked_by`]).
    pub(crate) fn said(self, status: StatusCode, mut body: serde_json::Value) -> Response {
        body["kind"] = self.as_str().into();
        let words = Words(body["error"].as_str().unwrap_or_default().to_string());
        let kind = [(REFUSED_HEADER, HeaderValue::from_static(self.as_str()))];
        (status, kind, Extension(words), Extension(self), Json(body)).into_response()
    }
}

/// A kind as the feed says it, spelt as everywhere ([`LendRefusal::as_str`]).
impl serde::Serialize for LendRefusal {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}

/// How long the door waits on the ring for a pass's unknown signer: a knowing member answers well under a second; with
/// none awake the pass is refused.
const ASK_WITHIN: Duration = Duration::from_secs(10);

/// The words of svrngs's own answer, kept on it for [`paged`].
#[derive(Clone)]
struct Words(String);

/// Whose computer did not answer, kept on an answer `away` for [`paged`],
/// which draws their window on the door, dark: home/away.html.
#[derive(Clone)]
pub(crate) struct Dark(pub(crate) Person);
const AWAY: &str = include_str!("home/away.html");

/// Draws svrngs's answer as a page when a browser tab asks by `Accept`; a program gets JSON (v1ui-polish (a)).
pub(crate) async fn paged(req: Request, next: axum::middleware::Next) -> Response {
    let accept = req.headers().get(header::ACCEPT).map(HeaderValue::as_bytes);
    let tab = accept.is_some_and(|a| String::from_utf8_lossy(a).contains("text/html"));
    let mut answer = next.run(req).await;
    let dark = answer.extensions_mut().remove::<Dark>();
    let Some(Words(words)) = answer.extensions_mut().remove::<Words>().filter(|_| tab) else {
        return answer;
    };
    tracing::debug!(target: "door", words, dark = ?dark.as_ref().map(|Dark(p)| p.as_str()), "door: svrngs's own answer to a browser's tab, drawn as a page: whose window is dark, when a computer did not answer");
    // The words, a sentence begun lower-case, are drawn as one, with nothing in them markup.
    let words = words.trim_end_matches('.').replace('<', "&lt;");
    let page = match dark {
        Some(Dark(p)) => AWAY.replace("{who}", &p.as_str().replace('<', "&lt;")).replace("{what}", "this"),
        None => format!("<!doctype html><meta charset=utf-8><meta name=viewport content=width=device-width><style>p::first-letter{{text-transform:uppercase}}</style><p>{words}."),
    };
    let (mut parts, _) = answer.into_parts();
    parts.headers.remove(header::CONTENT_TYPE);
    (parts, axum::response::Html(page)).into_response()
}

/// svrngs's answer to someone removed from the group (U7), in their words.
pub(crate) fn gone() -> Response {
    LendRefusal::Removed.say(
        StatusCode::FORBIDDEN,
        "You are no longer in this group, so nothing of it is open to you.",
    )
}

/// Where a request for a lend starts.
pub const LEND_ROUTE: &str = "/lend/";

/// Where a member asks what this computer lends.
pub const LENDS_ROUTE: &str = "/lends";

/// Whether discovery carries [`crate::version::SCOPE_HEADER`] at this version: a fence letting a new lender refuse an
/// old consumer. Not a credential.
pub(crate) fn scope_aware(headers: &HeaderMap) -> bool {
    let marker = headers.get(crate::version::SCOPE_HEADER);
    let marker = marker.and_then(|v| v.to_str().ok()?.parse().ok());
    crate::version::scoped(marker)
}

/// Where a lend's choices are said and asked ([`choices`]).
const CHOICES: &str = "/choices/{lend}";

/// Hop-by-hop headers (RFC 9110 §7.6.1), never carried across; not `host`, `authorization` or `content-length` (kept
/// for HEAD, 206). Upgrades ask again.
pub(crate) const HOP_BY_HOP: [&str; 8] = [
    "connection",
    "keep-alive",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// What the door reads: the register, where the lends are declared, and
/// who is using each now.
#[derive(Clone)]
pub struct Door {
    pub rail: Arc<RingRail>,
    /// A round of the group's ring, asked for a pass's unknown signer.
    pub ring: crate::ring_sync::AskRound,
    /// This computer's key, which its lends' labels name.
    pub key: [u8; 32],
    pub data_dir: PathBuf,
    pub using: Using,
    /// Each person's yes and stop to an app, written through one task.
    pub choices: choices::Choices,
    /// The groups' folders, which carry apps ([`Source::Carried`]).
    pub folders: crate::folder::Folders,
    /// The lender's sign-in key and this run's codes, shared with the record API's provider: one key, one code store,
    /// whichever channel asks.
    pub(crate) oidc: crate::oidc::Provider,
}

/// Whether this computer's own key stands in `group` now: the one answer the door, the home page and code redemption
/// ask (ARCH 8).
pub(crate) fn stands_here(rail: &RingRail, group: &str) -> bool {
    let me = crate::actor_of(rail.signer());
    rail.standing(group).is_ok_and(|s| s.names(&me))
}

/// Whether `group` reaches `lend` now: chosen for it and still stood in by this computer's key, asked at each use
/// (LENDING_SCOPE, "One policy").
pub(crate) fn reached(rail: &RingRail, lend: &Lend, group: &str) -> bool {
    let reached = lend.reaches(group) && stands_here(rail, group);
    if !reached && lend.reaches(group) {
        tracing::debug!(target: "door", lend = %lend.name, group, "door: a chosen group this computer no longer stands in reaches nothing");
    }
    reached
}

/// The door's routes, for the members' protocol's router: a lend, every method, the list of what this computer lends,
/// and a lend's code shown.
pub fn router(door: Door) -> axum::Router {
    axum::Router::new()
        .route("/lend/{*rest}", any(through::<false>))
        .route(LENDS_ROUTE, get(lends))
        .route(CHOICES, get(choices::choices_of).post(choices::choose))
        .route(
            crate::source::served::ROUTE,
            get(crate::source::served::lender),
        )
        .layer(axum::middleware::from_fn(paged))
        .with_state(door)
}

/// The door's route on the pass holders' protocol ([`crate::alpn::Alpn::Lend`]):
/// a lend, every method, and nothing else.
pub fn holders_router(door: Door) -> axum::Router {
    axum::Router::new()
        .route("/lend/{*rest}", any(through::<true>))
        .route(CHOICES, axum::routing::post(choices::stop_with_pass))
        .layer(axum::middleware::from_fn(paged))
        .with_state(door)
}

/// Who uses each lend now and each UDP lend's open flows: the door's state, owned by one task and told by messages
/// (RUST_ARCH 3, 4). Never in the record.
#[derive(Clone)]
pub struct Using(mpsc::UnboundedSender<Use>, pub(crate) feed::Feed);

enum Use {
    /// A person asks for a lend; the verdict comes with the hold of a use let in, which ends it when dropped, so an
    /// asker gone before hearing ends its own.
    Ask(
        Box<(Lend, Option<lend::Key>)>,
        String,
        Whereabouts,
        Option<Label>,
        oneshot::Sender<(Verdict, Option<InFlight>)>,
    ),
    Ended(limit::Of, String),
    /// Who one count counts ([`Counts::used`]).
    Used(limit::Of, oneshot::Sender<limit::Used>),
    /// A flow's own socket, by its address, opened on a UDP lend, or closed.
    Flow(LendName, std::net::SocketAddr, bool),
    /// The flows a check of a lend names, given the peers its read found connected: those named, and those opened
    /// within [`udp::AWAITED`].
    Flows(LendName, Option<Open>, oneshot::Sender<(Open, Open)>),
    /// An app's ask read into the lend store, counted as one more ask of its rate: whether the rate allows it.
    Read((LendName, String, Label), oneshot::Sender<bool>),
    /// A person reads a file of a lend's code: none when they may, else how long before they may.
    Code(LendName, String, oneshot::Sender<Option<Duration>>),
    /// What a lend's page answered a person's `GET /`: the approval it said 503 under, none for any other answer.
    Page(LendName, Option<lend::Approved>),
    /// What is kept of a lend's page ([`Using::unready`]).
    Unready(LendName, oneshot::Sender<Option<Said>>),
}

/// The approval a lend's page said 503 under, and since when.
type Said = (lend::Approved, Option<i64>);

/// The flows on a lend a check names, each by its own socket's address.
pub(crate) type Open = std::collections::BTreeSet<std::net::SocketAddr>;

/// The door's clock: the runtime's, the system monotonic clock in the product, so a test's paused clock holds the
/// counts too.
fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

impl Using {
    /// The live count, its task ending as the last handle drops, and the end of what keeps its HTTP activity in `dir`
    /// (none: a test's), held by the node.
    pub(crate) fn spawn(dir: Option<PathBuf>) -> (Self, usage::Ended) {
        let (tx, mut rx) = mpsc::unbounded_channel::<Use>();
        let hold = tx.downgrade();
        tokio::spawn(async move {
            let (mut counts, mut reads) = (Counts::default(), Reads::default());
            let mut code = Reads::a_minute(crate::source::READS_A_MINUTE);
            // Each lend's flows, open since when, or closed and still named.
            let mut flows = BTreeMap::<LendName, BTreeMap<_, Option<Instant>>>::new();
            // Each lend whose page last said 503: under which approval, and since when. Gone when svrngs stops.
            let mut pages = BTreeMap::<LendName, Said>::new();
            while let Some(u) = rx.recv().await {
                let now = now();
                match u {
                    Use::Ask(asked, actor, whereabouts, app, answer) => {
                        let (lend, by) = (&asked.0, asked.1.as_ref());
                        // An app's read is held to its rate before its person is counted.
                        let at = |app| (lend.name.clone(), actor.clone(), app);
                        let wait = app.and_then(|app| reads.read(at(app), now));
                        let verdict = (wait.map(Verdict::TooFast))
                            .unwrap_or_else(|| counts.ask((lend, by), &actor, whereabouts, now));
                        let of = (lend.name.clone(), by.map(lend::Key::since));
                        let held = match (verdict, hold.upgrade()) {
                            (Verdict::In { .. }, Some(using)) => Some(InFlight(using, of, actor)),
                            (Verdict::In { .. }, None) => {
                                counts.end(&of, &actor, now);
                                continue;
                            }
                            _ => None,
                        };
                        // Unheard, the hold drops with the answer and ends the use.
                        let _ = answer.send((verdict, held));
                    }
                    Use::Ended(lend, actor) => counts.end(&lend, &actor, now),
                    Use::Read(at, answer) => drop(answer.send(reads.read(at, now).is_none())),
                    Use::Used(of, answer) => drop(answer.send(counts.used(&of, now))),
                    // Said again under the same approval, it is since the first; any other answer drops it.
                    Use::Page(lend, under) => {
                        let same = |had: &Said| under.as_ref() == Some(&had.0);
                        let had = pages.remove(&lend).filter(same);
                        let new = under.map(|under| (under, unix_now()));
                        pages.extend(had.or(new).map(|said| (lend, said)));
                    }
                    Use::Unready(lend, answer) => drop(answer.send(pages.get(&lend).cloned())),
                    Use::Flow(lend, at, open) => {
                        let since = open.then_some(now);
                        flows.entry(lend).or_default().insert(at, since);
                    }
                    // A closed flow stays named while a socket is connected to it (pasta outlives it by a minute,
                    // 2026-11-20); a connected UDP socket takes only its peer's.
                    Use::Flows(lend, peers, answer) => {
                        let named = flows.entry(lend).or_default();
                        named.retain(|at, open| {
                            open.is_some() || peers.as_ref().is_none_or(|p| p.contains(at))
                        });
                        let fresh =
                            |s: &Option<Instant>| s.is_some_and(|s| now - s <= udp::AWAITED);
                        let new = named.iter().filter(|(_, s)| fresh(s)).map(|(at, _)| *at);
                        drop(answer.send((named.keys().copied().collect(), new.collect())))
                    }
                    Use::Code(lend, actor, answer) => {
                        let _ = answer.send(code.read((lend, actor), now));
                    }
                }
            }
        });
        let (usage, ended) = usage::Usage::spawn(dir);
        (Self(tx, feed::Feed::new(usage)), ended)
    }

    /// Since when `lend`'s page has answered a person's `GET /` with 503, if under `approved`, its approval now.
    async fn unready(&self, lend: LendName, approved: Option<lend::Approved>) -> Option<i64> {
        let (answer, told) = oneshot::channel();
        self.0.send(Use::Unready(lend, answer)).ok()?;
        let said = told.await.ok()?;
        tracing::debug!(target: "door", ?said, ?approved, "door: a lend's page as it last answered a person's GET /, said not ready only under the approval it has now");
        said.filter(|said| approved == Some(said.0.clone()))?.1
    }

    pub(crate) async fn activity(&self) -> Result<usage::Snapshot, String> {
        self.1.usage.read().await
    }

    /// `actor` asks for `lend`: the verdict and the hold of a use let in; `None` when the count's task is gone, which
    /// is no verdict at all.
    async fn ask(
        &self,
        (lend, by): (&Lend, Option<&lend::Key>),
        actor: &str,
        whereabouts: Whereabouts,
        app: Option<&Label>,
    ) -> Option<(Verdict, Option<InFlight>)> {
        let (answer, told) = oneshot::channel();
        let mut lend = lend.clone();
        // A set counts a person once, under its main's name; a key's computers stay its own lend's.
        if by.is_none() {
            lend.name = lend.counted_as().clone();
        }
        let (lend, actor) = (Box::new((lend, by.cloned())), actor.to_string());
        let asked = Use::Ask(lend, actor, whereabouts, app.cloned(), answer);
        self.0.send(asked).ok()?;
        told.await.ok()
    }

    /// Whether `app`'s rate on `lend` for `actor` allows a read into the lend store, counted as one more of its asks.
    pub(crate) async fn reads(&self, lend: &LendName, actor: &str, app: &Label) -> bool {
        let (answer, told) = oneshot::channel();
        let at = (lend.clone(), actor.to_string(), app.clone());
        self.0.send(Use::Read(at, answer)).ok().is_some() && told.await.unwrap_or(false)
    }

    /// Who the count `of` counts now, their open answers, and seconds since the last began or ended; `None` when the
    /// count's task is gone, not zero.
    pub async fn used(&self, of: limit::Of) -> Option<limit::Used> {
        let (answer, counted) = oneshot::channel();
        self.0.send(Use::Used(of, answer)).ok()?;
        counted.await.ok()
    }

    /// None if `actor` may read `lend`'s code now, else how long until; a wait too if the count's task is gone.
    pub(crate) async fn code_read(&self, lend: &LendName, actor: &str) -> Option<Duration> {
        let (answer, told) = oneshot::channel();
        let _ = self
            .0
            .send(Use::Code(lend.clone(), actor.to_string(), answer));
        told.await.unwrap_or(Some(Duration::from_secs(1)))
    }

    /// `at`, a flow's own socket on `lend`, open until what this answers drops.
    pub(crate) fn flow(&self, lend: &LendName, at: std::net::SocketAddr) -> Flowing {
        let _ = self.0.send(Use::Flow(lend.clone(), at, true));
        Flowing(self.clone(), lend.clone(), at)
    }

    /// The flows a check of `lend` names now: open, closed but still socket-connected, and opened within
    /// [`udp::AWAITED`]. None if the count's task is gone.
    pub(crate) async fn flows(&self, lend: &LendName, peers: Option<Open>) -> (Open, Open) {
        let (answer, told) = oneshot::channel();
        let _ = self.0.send(Use::Flows(lend.clone(), peers, answer));
        told.await.unwrap_or_default()
    }
}

/// A flow's own socket open on a lend, closed when dropped ([`Using::flow`]).
pub(crate) struct Flowing(Using, LendName, std::net::SocketAddr);

impl Flowing {
    /// What keeps its lend's flows, and that lend.
    pub(crate) fn of(&self) -> (&Using, &LendName) {
        (&self.0, &self.1)
    }
}

impl Drop for Flowing {
    fn drop(&mut self) {
        let _ = (self.0).0.send(Use::Flow(self.1.clone(), self.2, false));
    }
}

/// One request's use of a lend, ended when dropped: the count's task told,
/// what it is counted in, and the person or computer using it.
struct InFlight(mpsc::UnboundedSender<Use>, limit::Of, String);

impl Drop for InFlight {
    fn drop(&mut self) {
        let _ = self
            .0
            .send(Use::Ended(self.1.clone(), std::mem::take(&mut self.2)));
    }
}

/// `GET /lends`: what this computer lends, to a dialer in a held group. Unreadable declarations and uncountable lends
/// are left out, never shown unused.
async fn lends(
    State(door): State<Door>,
    dialer: Option<Extension<Dialer>>,
    headers: HeaderMap,
) -> Result<Response, Response> {
    if !scope_aware(&headers) {
        tracing::debug!(target: "door", "door: lends refused — the ask carries no scope marker");
        return Err(err(
            StatusCode::FORBIDDEN,
            "the computer you reached reads a scope marker on this ask: update svrngs and try again",
        ));
    }
    let Some(Extension(dialer)) = dialer else {
        tracing::warn!(target: "door", "door: lends refused — no verified dialer, so the request did not come on an iroh stream");
        return Err(err(
            StatusCode::FORBIDDEN,
            "you can ask what the computer you reached lends only from a computer in its group",
        ));
    };
    let actor = dialer.actor();
    if door.rail.standing_anywhere(&actor).is_none() {
        tracing::debug!(target: "door", actor, "door: lends refused — the dialer stands in no group held here");
        return Err(err(StatusCode::FORBIDDEN, LENDS_NOTHING));
    }
    let mut offered = offered(&door, false).await?;
    // A group both stand in, as a lend's use asks ([`reached`]): one this
    // computer has left lists nothing it would refuse to open.
    let stands = |g: &str| door.rail.standing(g).is_ok_and(|s| s.names(&actor));
    offered.retain_mut(|o| o.listed(|g| stands(g) && stands_here(&door.rail, g)));
    tracing::debug!(target: "door", actor, lends = offered.len(), "door: lends — answered what this computer lends, each carried app only to its own group and each declared lend only through a group it is lent to");
    let version = crate::version::VERSION;
    Ok(Json(serde_json::json!({ "lends": offered, "version": version })).into_response())
}

/// Every lend declared and app carried here with its users, or a 500 in words. Probed at once, so a silent port holds
/// the list one [`ANSWER_WAIT`].
pub(crate) async fn offered(door: &Door, lender: bool) -> Result<Vec<Offered>, Response> {
    let declared = lend::all(&door.data_dir).map_err(|e| {
        tracing::warn!(target: "door", error = %e, "door: lends — the declarations cannot be read");
        err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the computer you reached cannot read what it lends",
        )
    })?;
    let carried = door.folders.carried().into_iter().map(Ok);
    // A main is listed with its program's port too, so a friend's Connect spaces its set (GIVE §6.1 #4).
    let mains: BTreeSet<LendName> = (declared.iter().flatten())
        .filter_map(|l| l.terms.part_of.clone())
        .collect();
    let mains = &mains;
    let each = declared.into_iter().chain(carried).map(|lend| async move {
        let Ok(lend) = lend.inspect_err(|e| tracing::warn!(target: "door", error = %e, "door: lends — a declaration cannot be read, so it is left out")) else {
            return None;
        };
        let Some((using, ..)) = door.using.used((lend.counted_as().clone(), None)).await else {
            tracing::warn!(target: "door", lend = %lend.name, "door: lends — no count of who uses it, so it is left out");
            return None;
        };
        let reads = (door.folders.reads(&lend).await).inspect_err(|(.., why)| tracing::warn!(target: "door", lend = %lend.name, why, "door: lends — what it reads cannot be read, so it is left out"));
        let Ok(reads) = reads else { return None };
        let (answering, held) = answering(door, &lend).await;
        let unready = door.using.unready(lend.name.clone(), lend.terms.approved.clone()).await;
        let (answers, token, unread) = match (lender, held, lend.port()) {
            // What answers, or why it couldn't be read, never said as nothing answering; a token only where approving
            // it would be taken, with what it covers.
            (true, Some(_), Some(port)) => {
                let raw = lend.raw();
                let read = door.folders.host.transport.answering(raw, port.get(), None).await;
                let all = read.as_ref().ok().map(|a| a.shown.iter().map(|(_, s)| s.clone()).collect());
                let approving = crate::share::approve((port, raw), read, None, None);
                let unread = match &approving {
                    Err(ShareRefusal::NoReader(_)) => Some(Unread::NoReader),
                    Err(ShareRefusal::Unread(_, why)) => Some(Unread::Failed(why)),
                    // A Mac shows svrngs only this account's programs.
                    Err(ShareRefusal::NotYours(_)) => Some(Unread::Failed("a program of another account answers there")),
                    _ => None,
                };
                tracing::debug!(target: "door", lend = %lend.name, ?unread, ?approving, "door: lends — what answers on a held lend's port, or why it couldn't be read, and a token only where approving it would be taken");
                match approving {
                    Ok((a, covered)) => (Some(covered), Some(crate::share::token(&a)), None),
                    Err(_) => (all.filter(|_| unread.is_none()), None, unread),
                }
            }
            _ => (None, None, None),
        };
        let first_judged = match held {
            Some(_) => door.using.1.usage.first_judged_held(lend.name.clone()).await,
            None => None,
        };
        let closed = held.map(|held| lend::Closed { held, first_judged });
        let held_by_lender = mine::listed(door, &lend);
        let holds = lend.port().filter(|_| lender).map(|_| lend::Held::of(lend.terms.limit));
        let in_set = lend.terms.part_of.is_some() || mains.contains(&lend.name);
        let usual = lend.usual().filter(|_| in_set);
        tracing::debug!(target: "door", lend = %lend.name, part_of = ?lend.terms.part_of, in_set, "door: lends — a lend in a set listed with its main and its program's port");
        let (group, groups, raw) = match lend.source {
            Source::Carried(_, group) => (Some(group.clone()), Some(vec![group]), None),
            Source::Port(_) => (None, lend.terms.audience.ids().map(<[String]>::to_vec), None),
            Source::Raw(raw, _) => (None, lend.terms.audience.ids().map(<[String]>::to_vec), Some(raw)),
        };
        Some(Offered {
            name: lend.name,
            kind: lend.kind,
            limit: lend.terms.limit,
            using,
            upload: lend.terms.upload,
            reads,
            asks: lend.terms.asks,
            group,
            groups,
            raw,
            sends: lend.terms.sends,
            since: lend.terms.since,
            for_programs: lend.terms.for_programs,
            answering,
            unready: unready.filter(|_| answering == Some(true) && held.is_none()),
            held: held.filter(|_| lender),
            closed,
            release: Some(crate::api::build()),
            answers,
            unread,
            token,
            trusts: lend.terms.keys.iter().filter(|_| lender).map(|k| k.name.clone()).collect(),
            mine: held_by_lender,
            holds,
            links: lend.terms.links,
            source: lend.terms.source,
            usual,
            part_of: lend.terms.part_of,
        })
    });
    let offered = n0_future::join_all(each).await;
    Ok(offered.into_iter().flatten().collect())
}

/// Judges once at start each lend svrngs may approve or complete ([`bound::adopted`]), before Keep may move its program.
pub(crate) async fn judge_at_start(door: Door) {
    let all = lend::all(&door.data_dir).inspect_err(|e| tracing::debug!(target: "door", error = %e, "door: start — the lends can't be read, so none is judged"));
    let unsettled = |l: &Lend| {
        let follows = l.terms.follows.is_none();
        l.port().is_some() && (l.terms.approved.is_none() || follows)
    };
    for lend in all
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .filter(unsettled)
    {
        let (took, held) = answering(&door, &lend).await;
        tracing::debug!(target: "door", lend = %lend.name, ?took, ?held, "door: start — a lend judged once, so svrngs's approval of it, or what its approval follows, is recorded now");
    }
}

/// How long a lend's port has to take a connection to be said running.
/// A refused one says so at once; this bounds a port that drops it.
const ANSWER_WAIT: Duration = Duration::from_millis(300);

/// Whether a lend's TCP port takes a connection (dropped unwritten), and why it is held: nothing approved, or the port
/// changed. UDP: only the second.
#[expect(clippy::disallowed_methods, reason = "dial: unwritten probe")]
async fn answering(door: &Door, lend: &Lend) -> (Option<bool>, Option<Hold>) {
    let Some(port) = lend.port() else {
        return (None, None);
    };
    let approved = lend.terms.approved.as_ref();
    let net = door.folders.host.transport.as_ref();
    let (took, read) = match lend.raw() {
        Raw::Tcp => {
            let at = approved.map_or(std::net::Ipv4Addr::LOCALHOST.into(), |a| a.at);
            let dialed = tokio::net::TcpStream::connect((at, port.get()));
            let took = tokio::time::timeout(ANSWER_WAIT, dialed).await;
            let read = net.read_port(Raw::Tcp, port.get(), None).await;
            (Some(took.is_ok_and(|d| d.is_ok())), read)
        }
        Raw::Udp => {
            let read = bound::udp_port(net, port.get(), (&door.using, &lend.name)).await;
            (None, read)
        }
    };
    let judgment = bound::judged((net, &door.data_dir, lend), read).await;
    let held = match judgment {
        Err(Unsent::Held(held)) => Some(held),
        _ => None,
    };
    tracing::debug!(target: "door", lend = %lend.name, ?took, ?judgment, ?held, "door: lends — whether a lend's port takes a connection, and whether what is there is what its lender approved");
    // Its verdict is the one its requests are judged by: nothing on a UDP
    // port, which no connection tries, is away too.
    let checked = match (held, judgment, took) {
        (Some(held), ..) => Err(Unsent::Held(held)),
        (None, Err(Unsent::Away), _) | (None, _, Some(false)) => Err(Unsent::Away),
        (None, ..) => Ok(()),
    };
    judged(door, lend, checked);
    (took, held)
}

/// What the door decided for `lend`, its own, kept where it changed
/// ([`crate::events`]): carried, held and why, or nothing there.
pub(crate) fn judged(door: &Door, lend: &Lend, checked: Result<(), Unsent>) {
    let state = match checked {
        Ok(()) => Opens::Open,
        Err(Unsent::Away) => Opens::Away,
        Err(Unsent::Held(held)) => Opens::Held(held),
    };
    let lend = lend.name.clone();
    door.using.1.usage.changed(Event::Verdict { lend, state });
}

/// A name as upstream's `rewrite_head` compared it (`compare_name`,
/// `iroh_identity_forward.rs:274`): visible ASCII only, trimmed, lowercased.
fn compare_name(name: &str) -> String {
    name.chars()
        .filter(|c| (' '..='~').contains(c))
        .collect::<String>()
        .trim()
        .to_ascii_lowercase()
}

/// Whether `path` can step out of the lend it names: a `..` segment, or an
/// encoded `.` or `/` anywhere (`route_by_prefix`, upstream's guard).
fn can_step_out(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    path.split('/').any(|seg| seg == "..") || lower.contains("%2e") || lower.contains("%2f")
}

/// The lend a request's path names, and the path its service is asked for.
fn split_lend(path: &str) -> Option<(&str, String)> {
    let rest = path.strip_prefix(LEND_ROUTE)?;
    let (name, tail) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let tail = if tail.is_empty() { "/" } else { tail };
    Some((name, tail.to_string()))
}

/// Remove the hop-by-hop headers from `headers`, and any its `Connection`
/// names; answer how many went.
pub(crate) fn strip_hop_by_hop(headers: &mut HeaderMap) -> usize {
    let named: Vec<String> = connection(headers).collect();
    let gone =
        |name: &str, _: &HeaderValue| HOP_BY_HOP.contains(&name) || named.iter().any(|n| n == name);
    strip(headers, gone).len()
}

/// Removes every header whose name or a value `goes`, returning the name once per value removed. The one remover of the
/// door's headers, in and out.
fn strip(headers: &mut HeaderMap, goes: impl Fn(&str, &HeaderValue) -> bool) -> Vec<HeaderName> {
    let went =
        |(n, v): (&HeaderName, &HeaderValue)| goes(&compare_name(n.as_str()), v).then(|| n.clone());
    let gone: Vec<HeaderName> = headers.iter().filter_map(went).collect();
    for name in &gone {
        headers.remove(name);
    }
    gone
}

/// The protocol a message asks to switch to: its `Upgrade` when `Connection` names `upgrade` (RFC 9110 §7.8). Read
/// before hop-by-hop headers go (u5-2).
pub(crate) fn upgrade_of(headers: &HeaderMap) -> Option<HeaderValue> {
    let named = connection(headers).any(|t| t == "upgrade");
    named.then(|| headers.get(header::UPGRADE).cloned())?
}

/// Each name a message's `Connection` lists, as [`compare_name`] reads it.
fn connection(headers: &HeaderMap) -> impl Iterator<Item = String> + '_ {
    let values = headers.get_all(header::CONNECTION).iter();
    let tokens = values.filter_map(|v| v.to_str().ok());
    tokens.flat_map(|v| v.split(',')).map(compare_name)
}

/// Ask for `protocol` again on a head whose hop-by-hop headers went.
pub(crate) fn keep_upgrade(headers: &mut HeaderMap, protocol: HeaderValue) {
    headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
    headers.insert(header::UPGRADE, protocol);
}

/// Once both sides switch, copies bytes each way until either ends (a WebSocket). `held` and the feed's ask last as
/// long, so the person counts meanwhile.
pub(crate) fn splice<H: Send + 'static>(
    asker: hyper::upgrade::OnUpgrade,
    service: hyper::upgrade::OnUpgrade,
    held: (H, Option<feed::Ask>),
    lend: String,
    cut: impl std::future::Future + Send + 'static,
) {
    use {hyper_util::rt::TokioIo, tokio_util::io::InspectReader};
    let name = lend.clone();
    let (up, down) = match &held.1 {
        Some(ask) => (ask.asked.clone(), ask.answered.clone()),
        None => Default::default(),
    };
    let spliced = async move {
        let _held = held;
        let both = tokio::try_join!(asker, service).inspect_err(|e| tracing::debug!(target: "door", lend, error = %e, "door: an upgrade did not complete on both sides"));
        let Ok((asker, service)) = both else { return };
        let mut a = InspectReader::new(TokioIo::new(asker), |read| {
            up.fetch_add(read.len() as u64, Ordering::Relaxed);
        });
        let mut s = InspectReader::new(TokioIo::new(service), |read| {
            down.fetch_add(read.len() as u64, Ordering::Relaxed);
        });
        match tokio::io::copy_bidirectional(&mut a, &mut s).await {
            Ok((up, down)) => {
                tracing::debug!(target: "door", lend, up, down, "door: an upgraded connection ended")
            }
            Err(e) => {
                tracing::debug!(target: "door", lend, error = %e, "door: an upgraded connection ended in error")
            }
        }
    };
    tokio::spawn(async move {
        tokio::select! {
            () = spliced => {}
            _ = cut => tracing::info!(target: "door", lend = name, "door: an upgraded connection cut — its asker is no longer let in"),
        }
    });
}

/// Whose use an answer is cut by (AGENTS 9): a member's or pass holder's device, or a guest's visit key. An owner never
/// loses their own lend.
#[derive(Debug)]
enum Watched {
    Member(String),
    Guest(String),
    /// The vouching key's whole entry (re-added is another entry) and the holder's key, which a held group may remove
    /// as it may the signer's.
    Vouched(lend::Key, String),
}

/// Why a use is cut (AGENTS 9): no longer let in; or the lender's lock past its grace, a link's holder (`true`) told it
/// still works ([`mine::refused`]).
enum Cut {
    Withdrawn,
    Held(mine::Waited, bool),
}

/// What a use cut is told, by the one decider of each: `closed`, or the
/// hold's refusal, its words alone where an answer is already streaming.
impl Cut {
    fn said(self, door: &Door, lend: &Lend) -> Response {
        match self {
            Cut::Withdrawn => LendRefusal::closed(NO_LONGER),
            Cut::Held(held, linked) => mine::refused(door, lend, held, linked),
        }
    }

    fn words(self, door: &Door, lend: &Lend) -> String {
        match self {
            Cut::Withdrawn => NO_LONGER.into(),
            Cut::Held(held, linked) => mine::words(door, lend, &held, linked).0,
        }
    }
}

const NO_LONGER: &str = "this is no longer lent to you";

/// When `watched` would no longer be let in, by the decision that let it in, asked every [`udp::SWEEP`]; cuts streams
/// and upgrades (LENDING_SCOPE).
fn withdrawn(
    door: &Door,
    lend: &Lend,
    watched: Option<(Watched, Option<i64>)>,
) -> impl std::future::Future<Output = Cut> + Send + 'static {
    let (door, lend) = (door.clone(), lend.clone());
    async move {
        let Some((watched, until)) = watched else {
            return std::future::pending().await;
        };
        // Every watch asks on one instant per SWEEP, so a removed key's answers are cut in one pass; else its own
        // waiting ask takes the freed slot (C3).
        let clock = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let into = Duration::from_nanos((clock.as_nanos() % udp::SWEEP.as_nanos()) as u64);
        let first = tokio::time::Instant::now() + (udp::SWEEP - into);
        let mut every = tokio::time::interval_at(first, udp::SWEEP);
        loop {
            // A listed key's use, each fact by name: (its signer removed by a
            // group held here, its holder removed, its entry still listed).
            let mut facts = None;
            let let_in = match &watched {
                Watched::Member(device) => udp::stands(&door, device, &lend),
                Watched::Guest(key) => {
                    udp::live(&door, &lend).is_ok_and(|l| guest_admitted(&door.rail, key, &l))
                }
                Watched::Vouched(by, holder) => {
                    let removed = |k: &str| door.rail.removed_anywhere(k).is_some();
                    // By its key and stamp, so its limit changed keeps it.
                    let same = |k: &lend::Key| k.key == by.key && k.since() == by.since();
                    let listed =
                        udp::live(&door, &lend).is_ok_and(|l| l.terms.keys.iter().any(same));
                    *facts.insert((removed(by.key.as_str()), removed(holder), listed))
                        == (false, false, true)
                }
            };
            // A lock held past its grace cuts all but the lender's own.
            let device = match &watched {
                Watched::Member(device) => Some(device.as_str()),
                _ => None,
            };
            let linked = matches!(watched, Watched::Vouched(..));
            let cut = match mine::past_grace(&door, &lend, device) {
                Some(held) if let_in => Cut::Held(held, linked),
                _ => Cut::Withdrawn,
            };
            let let_in = let_in && matches!(cut, Cut::Withdrawn);
            // No clock, no pass judged: as at the door ([`unix_now`]).
            let live = rules::recheck(&door.key, lend.name.as_str(), let_in, until, unix_now());
            if !live {
                tracing::debug!(target: "door", lend = %lend.name, ?watched, until, let_in, ?facts, "door: a use no longer let in — its standing or visit gone, or its lender's lock past its grace; for a listed key's use, its facts (signer removed, holder removed, still listed, unlisted too when its declaration cannot be read); or the pass carrying it lapsed, by the community profile's rules — so it is cut");
                return cut;
            }
            every.tick().await;
        }
    }
}

/// Whether the guest with visit key `key` would be let into `lend` now: [`guest_of`]'s decision asked again, never a
/// second rule (ARCH 8).
pub(crate) fn guest_admitted(rail: &RingRail, key: &str, lend: &Lend) -> bool {
    let (Some(visit), Some(now)) = (rail.visit_anywhere(key), unix_now()) else {
        tracing::debug!(target: "door", guest = key, "door: no visit of the key's held here, or no clock, so the guest is not let in");
        return false;
    };
    let label = lend.label(&rail.signer().verifying_key().to_bytes());
    guest_of(visit, key, (&label, Some(lend)), now).is_ok()
}

/// Carries `body` in its own task until done or `cut` fires, then drops the answer and its use and errors the body, so
/// a non-reading asker is cut too.
fn cut_by<B>(
    mut body: B,
    cut: impl std::future::Future<Output = String> + Send + 'static,
    lend: String,
) -> Body
where
    B: hyper::body::Body<Data = axum::body::Bytes> + Send + Unpin + 'static,
    B::Error: Into<axum::BoxError> + Send,
{
    let (tx, rx) = mpsc::channel::<Result<hyper::body::Frame<_>, axum::BoxError>>(1);
    tokio::spawn(async move {
        let pump = async {
            while let Some(frame) = body.frame().await {
                if tx.send(frame.map_err(Into::into)).await.is_err() {
                    return;
                }
            }
        };
        let words = tokio::select! {
            () = pump => return,
            words = cut => words,
        };
        drop(body);
        tracing::info!(target: "door", lend, words, "door: an answer cut — its asker is no longer let in");
        let _ = tx.send(Err(words.into())).await;
    });
    let frames =
        n0_future::stream::unfold(rx, |mut rx| async move { Some((rx.recv().await?, rx)) });
    Body::new(http_body_util::StreamBody::new(frames))
}

/// The head the service sees: client headers less hop-by-hop, [`IDENTITY_PREFIX`] and secret ones; then who asks; then
/// the secret. Returns the displaced.
fn rewrite_headers(
    headers: &mut HeaderMap,
    identity: Identity,
    secret: &[(HeaderName, HeaderValue)],
) -> usize {
    strip_hop_by_hop(headers);
    let declared = |name: &str| secret.iter().any(|(d, _)| compare_name(d.as_str()) == name);
    let door = |name: &str, _: &HeaderValue| name.starts_with(IDENTITY_PREFIX) || declared(name);
    let displaced = strip(headers, door).len();
    for (name, value) in identity.into_iter().chain(secret.iter().cloned()) {
        headers.append(name, value);
    }
    displaced
}

/// The lend's secret as headers. A declared name or value that cannot be a
/// header is skipped, named at warn by its header, never its value.
fn secret_headers(dir: &std::path::Path, lend: &LendName) -> Vec<(HeaderName, HeaderValue)> {
    read_declared_in(dir)
        .into_iter()
        .filter_map(|(name, value)| {
            // A file put there by hand is held to what the home page lets in.
            let fits = crate::share::key_header_fits(&name).then_some(());
            let pair = (fits.and(HeaderName::try_from(name.as_str()).ok())).zip(HeaderValue::try_from(value).ok());
            if pair.is_none() {
                tracing::warn!(target: "door", lend = %lend, header = %name,
                    "door: a declared secret cannot be a header, or names one the door keeps for itself, so it is not sent");
            }
            pair
        })
        .collect()
}

/// The service's own `Host`, `localhost:<port>` (u5-2), so DNS-rebinding guards answer as to their lender; [`LendPath`]
/// maps redirects back.
pub(crate) fn own_address(port: NonZeroU16) -> HeaderValue {
    let own = format!("localhost:{port}");
    HeaderValue::from_str(own.strip_suffix(":80").unwrap_or(&own))
        .expect("a host and a port are a header")
}

/// The browser's scheme from its `Host`: `http` for `*.localhost` or an address, `https` for any other name. Told as
/// `X-Forwarded-Proto` (oidc-jellyfin).
pub(crate) fn scheme_of(host: &str) -> &'static str {
    // The host without its `:<port>`, which an IPv6 address's last colon,
    // inside its `[]`, never is.
    let unported = host.trim_end_matches(|c: char| c.is_ascii_digit());
    let name = unported.strip_suffix(':').unwrap_or(host);
    let address = name.trim_matches(['[', ']']).parse::<std::net::IpAddr>();
    if address.is_ok() || name.to_ascii_lowercase().ends_with(".localhost") {
        "http"
    } else {
        "https"
    }
}

/// Tells a service that signs in, or lent `--tells-origin`, the browser's origin in `X-Forwarded-*`, clients' displaced;
/// others none (Rails).
fn tell_origin(headers: &mut HeaderMap, tells: bool) {
    let (forwarded_host, forwarded_proto) = ("x-forwarded-host", "x-forwarded-proto");
    headers.remove(forwarded_host);
    headers.remove(forwarded_proto);
    let Some((value, host)) = (headers.get(header::HOST).filter(|_| tells))
        .and_then(|h| Some((h.clone(), h.to_str().ok()?.to_owned())))
    else {
        tracing::debug!(target: "door", tells, "door: the service is told no forwarded origin: it signs nobody in and was not lent to be told, or the browser's Host cannot be read");
        return;
    };
    let scheme = scheme_of(&host);
    tracing::debug!(target: "door", forwarded_host = %host, forwarded_proto = scheme,
        "door: the browser's origin, told to the service as a proxy's forwarded headers");
    headers.insert(forwarded_host, value);
    headers.insert(forwarded_proto, HeaderValue::from_static(scheme));
}

/// A lend's own `Origin` is told as the service's own address, so Django-style origin checks take its posts
/// (u5-catalogue-dry); others are left as is.
fn own_origin(headers: &mut HeaderMap, label: &Label, (lend, port): (&Lend, NonZeroU16)) {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|o| o.to_str().ok()) else {
        return;
    };
    let host = origin.split_once("://").map_or("", |(_, rest)| rest);
    let first = host.split(['.', ':']).next().unwrap_or_default();
    if !first.eq_ignore_ascii_case(&label.to_string()) {
        tracing::debug!(target: "door", lend = %lend.name, origin, "door: the request's origin is not the lend's own; left as it is");
        return;
    }
    let own = HeaderValue::from_bytes(&[b"http://", own_address(port).as_bytes()].concat())
        .expect("a host and a port are a header");
    tracing::debug!(target: "door", lend = %lend.name, "door: the request's origin is the lend's own; told to the service as its own address");
    headers.insert(header::ORIGIN, own);
}

/// The hosts a service answers at on its own computer: the one set by which a URL on its own address is read as a lend
/// path ([`LendPath`]).
const OWN_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// A path on a lend's own origin, parsed once: starts `/`, `?` or `#`, not `//`, no `\` or control byte, so it is never
/// another host's and is a header.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LendPath(String);

impl LendPath {
    /// `path`, written from `/`, as [`LendPath::parse`] reads it on the lend's own address: what a link names
    /// ([`crate::described`]).
    pub fn own(path: &str) -> Result<Self, &'static str> {
        let port = NonZeroU16::new(80).expect("80 is a port");
        Self::parse(&format!("http://localhost{path}"), port, None)
    }

    /// The path, as written on the lend's own address.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `url` as a path on the lend at `port`, browser at `browser`; else why not, worded to follow the URL's name: "the
    /// redirect_uri {why}".
    pub(crate) fn parse(
        url: &str,
        port: NonZeroU16,
        browser: Option<&str>,
    ) -> Result<Self, &'static str> {
        let own = OWN_HOSTS.map(|host| format!("http://{host}:{port}"));
        let plain = OWN_HOSTS.map(|host| format!("http://{host}"));
        let plain = plain.iter().filter(|_| port.get() == 80);
        let rest = (own.iter().chain(plain).map(String::as_str).chain(browser))
            .find_map(|origin| {
                let rest = url
                    .get(..origin.len())?
                    .eq_ignore_ascii_case(origin)
                    .then(|| &url[origin.len()..])?;
                (rest.is_empty() || rest.starts_with(['/', '?', '#'])).then_some(rest)
            })
            .ok_or("is not on this lend's own address")?;
        if rest.starts_with("//") || rest.contains('\\') {
            return Err("would send you to another address");
        }
        if rest.contains(|c: char| c.is_ascii_control()) {
            return Err("holds a character no address holds");
        }
        Ok(Self(if rest.is_empty() { "/" } else { rest }.into()))
    }

    /// The `Location` sending the browser here, `query` form-encoded. A header by construction: the path holds no
    /// control byte and form-encoding writes none.
    pub(crate) fn location<'a>(
        mut self,
        query: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> HeaderValue {
        let pairs = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(query)
            .finish();
        if !pairs.is_empty() {
            self.0.push(if self.0.contains('?') { '&' } else { '?' });
            self.0.push_str(&pairs);
        }
        HeaderValue::from_str(&self.0)
            .expect("a path with no control byte, and form-encoded pairs, are a header")
    }
}

/// Drop every response header holding one of `secret`'s values; answer the
/// names dropped.
fn drop_echoed_secret(
    headers: &mut HeaderMap,
    secret: &[(HeaderName, HeaderValue)],
) -> Vec<HeaderName> {
    let holds = |v: &HeaderValue| {
        secret.iter().any(|(_, s)| {
            let s = s.as_bytes();
            !s.is_empty() && v.as_bytes().windows(s.len()).any(|w| w == s)
        })
    };
    strip(headers, |_, v| holds(v))
}

/// Who asks for a lend through the door: a closed set (AGENTS 9), each a person in a held group, or for a listed key's
/// pass, nobody ([`Opened`]).
#[derive(Debug, Clone)]
pub(crate) enum Who {
    /// A dialer on the members' protocol, whose key is the person's; the
    /// app its own pass names, when it presents one ([`own_app`]).
    Member(Dialer),
    /// A dialer on the pass holders' protocol, whose key holds the pass it
    /// presents, signed by the person (u5-2).
    Holder(Dialer),
    /// This computer opening its own lend at the lend's loopback origin (u5-2): its key's person, counted as any other,
    /// for the app its origin names (sup-1).
    Own(Label),
}

/// The person a request resolves to: their first key in the group, the same on every device (bash-devices). Made only
/// here; nothing keys on a raw key.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct PersonKey(String);

impl PersonKey {
    /// The group `key`, actor hex, stands in here, and who they are there:
    /// their name and person; `None` when they stand in no group held here.
    pub(crate) fn resolved(door: &Door, key: &str) -> Option<feed::Known> {
        let (group, member) = door.rail.standing_anywhere(key)?;
        tracing::debug!(target: "door", key, person_key = member.person_key, "door: the person the key is");
        Some((group, member.person, Self(member.person_key)))
    }
}
svrngs_core::text_newtype!(PersonKey);

/// The device a lend request comes from: the key standing in a held group, told to the lend so an app may tie a sign-in
/// to it (two-at-once, finding 1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceKey(String);
svrngs_core::text_newtype!(DeviceKey);

/// The person a request for a lend is carried as.
struct Asker {
    actor: PersonKey,
    device: DeviceKey,
    group: String,
    person: Person,
    /// The pass's app; none for a key of the group's with no pass.
    app: Option<Label>,
    /// Whose guest they are, for a visit's key ([`guest_of`]); none for a
    /// person of the group.
    host: Option<Person>,
    /// When the pass, or the link carrying it, stops opening the lend to
    /// its holder ([`holder_of`]); none for a key let in without one.
    until: Option<i64>,
}

impl Asker {
    /// A person let in as themselves, no one's guest and held to no pass's
    /// end; [`holder_of`] sets both for a pass's holder.
    fn new(actor: PersonKey, device: String, joined: (String, Person), app: Option<Label>) -> Self {
        let (group, person) = joined;
        Self {
            actor,
            device: DeviceKey(device),
            group,
            person,
            app,
            host: None,
            until: None,
        }
    }
}

/// A dialer's lend request as its protocol's `who`; a refusal before carrying is said to the feed, one after has ended
/// its ask ([`Carriage::refused`]).
async fn asked_by(
    door: &Door,
    (who, dialer): (fn(Dialer) -> Who, Dialer),
    via: Option<Extension<Via>>,
    req: Request,
) -> Result<Response, Response> {
    let (via, actor) = (via.map(|Extension(v)| v), dialer.actor());
    let (path, came) = (req.uri().path().to_string(), via.clone());
    let answer = lend_for(door, who(dialer), via, req).await;
    let kind = |refused: &Response| refused.extensions().get::<LendRefusal>().copied();
    let refused = answer.as_ref().err().and_then(kind);
    if let (Some(refusal), Some((lend, _))) = (refused, split_lend(&path)) {
        let lent = find(door, lend).ok().flatten();
        let name = lent.map_or(lend.into(), |l| l.name.to_string());
        let who = PersonKey::resolved(door, &actor);
        let mut ask = (door.using.1).ask(feed::Direction::AskedOfYou, who, name, came.as_ref());
        ask.outcome = feed::Outcome::Refused { refusal };
    }
    answer
}

/// The key a request was dialled with, which only an iroh stream carries;
/// without one it is refused in `words`, the protocol's own.
pub(crate) fn dialed(dialer: Option<Extension<Dialer>>, words: &str) -> Result<Dialer, Response> {
    dialer.map(|Extension(d)| d).ok_or_else(|| {
        tracing::warn!(target: "door", "door: refused — no verified dialer, so the request did not come on an iroh stream");
        LendRefusal::closed(words)
    })
}

/// The lend `raw` names here: by its name, or by its label when that names
/// this computer's key (u5-2). `None` when this computer lends none so.
pub(crate) fn find(door: &Door, raw: &str) -> Result<Option<Lend>, lend::LendError> {
    let carried = || door.folders.carried().into_iter();
    if let Some(label) = Label::parse(raw) {
        let found = (lend::all(&door.data_dir)?
            .into_iter()
            .filter_map(Result::ok))
        .chain(carried())
        .find(|l| l.label(&door.key) == label);
        tracing::debug!(target: "door", label = raw, found = ?found.as_ref().map(|l| l.name.to_string()), "door: a lend named by its label");
        return Ok(found);
    }
    let Ok(name) = LendName::parse(raw) else {
        return Ok(None);
    };
    Ok(lend::read(&door.data_dir, &name)?.or_else(|| carried().find(|l| l.name == name)))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the door's and the relay's clock: whether a pass has lapsed, and until when a computer's own lasts"
)]
pub fn unix_now() -> Option<i64> {
    unix_secs(std::time::SystemTime::now())
}

/// `t` in Unix seconds; `None`, at warn, before 1970: an unreadable clock, never 0, which opened every lapsed pass
/// (#203).
fn unix_secs(t: std::time::SystemTime) -> Option<i64> {
    let secs = t.duration_since(std::time::UNIX_EPOCH).ok();
    if secs.is_none() {
        tracing::warn!(target: "door", "door: this computer's clock reads before 1970, so nothing asking the time is judged");
    }
    secs.map(|d| d.as_secs() as i64)
}

/// The person whose pass opens `lend` to `holder` now, its signer in a held group or found by the ring within
/// [`ASK_WITHIN`]. Refused as `kind: "pass"`.
async fn holder_of(
    door: &Door,
    holder: &Dialer,
    headers: &HeaderMap,
    lend: &Lend,
) -> Result<Asker, Response> {
    let key = holder.actor();
    let refused = |why: &str| {
        tracing::debug!(target: "door", holder = key, lend = %lend.name, why, "door: refused — a pass that does not open this lend");
        let words = format!("{} is not open to you here; open it again from your group's page, or ask whoever lent it to you", lend.name);
        LendRefusal::Pass.say(StatusCode::FORBIDDEN, words)
    };
    let pass = (headers.get(PASS_HEADER)).and_then(|v| Pass::decode(v.to_str().ok()?));
    let pass = pass.ok_or_else(|| refused("no pass, or none that reads"))?;
    let label = lend.label(&door.key);
    let now = unix_now().ok_or_else(|| refused("this computer's clock cannot be read"))?;
    // A link carried lapses no later than its pass ([`svrngs_core::authority::resolve`]).
    let link = (headers.get(LINK_HEADER)).map(|v| v.to_str().ok().and_then(Pass::decode));
    let link = link.map(|l| l.ok_or_else(|| refused("a link that does not read")));
    let link = link.transpose()?;
    let until = link.as_ref().map_or(pass.until, |p| p.until);
    let (issuer, app) =
        svrngs_core::authority::resolve(&pass, link.as_ref(), &key, &label, now, || {
            (pass.person.clone(), pass.app.clone())
        })
        .map_err(|fault| refused(&format!("{fault:?}")))?;
    // A group the lend does not reach grants nothing, so the signer's
    // identity is resolved only through a group this lend is lent to.
    let stands = || {
        member_for(&door.rail, lend, &issuer)
            .map(|(group, member)| (group, member.person, PersonKey(member.person_key), None))
    };
    let mut standing = stands();
    if standing.is_none() {
        if let Some(guest) = as_guest(&door.rail, &issuer, (&label, Some(lend)), now) {
            let (group, host, person) = guest?;
            standing = Some((group, person, PersonKey(issuer.clone()), Some(host)));
        } else {
            tracing::debug!(target: "door", holder = key, signer = issuer, lend = %lend.name,
                "door: the pass's signer stands in no eligible group held here, so the group's ring is asked once first");
            let in_time = door.ring.until(ASK_WITHIN, || stands().is_some()).await;
            standing = stands();
            tracing::debug!(target: "door", signer = issuer, in_time, known = standing.is_some(),
                "door: the ring asked — whether a member that knows the signer answered, or a round ended, in time, and whether the signer stands now");
        }
    }
    // A guest asks as themselves, their host's guest ([`guest_of`]).
    let (group, person, actor, host) =
        standing.ok_or_else(|| refused("its signer stands in no group this lends to"))?;
    tracing::debug!(target: "door", holder = key, person = person.as_str(), lend = %lend.name, until,
        "door: a pass opens this lend until the earlier of its and its link's time, so its holder asks as the person who signed it");
    Ok(Asker {
        host,
        until: Some(until),
        ..Asker::new(actor, issuer, (group, person), Some(app))
    })
}

/// How a request was let in (AGENTS 9), chosen once; all the service is told follows: by a group as a resolved person,
/// or by a listed key as nobody.
enum Opened {
    ByGroup(Asker),
    ByKey(Vouched),
}

/// A request a listed key vouched for: its entry and the holder's key; no person to tell a service. The pass's time is
/// judged at entry, bounding nothing.
struct Vouched {
    by: lend::Key,
    holder: String,
}

/// What a request a key vouched for tells its service: the key, and a mark
/// of the ask ([`ASK_HEADER`]).
const VOUCHED_HEADER: &str = "x-svrngs-vouched";
/// The holder, the lend and the client's `Idempotency-Key`, hashed: a retry
/// is told as the same ask whichever listed key's pass it comes with.
const ASK_HEADER: &str = "x-svrngs-ask";

/// The listed entry (exact text) that signed the presented pass, with the pass: it alone judges the request, so a
/// listed signer never falls to a group.
fn listed(lend: &Lend, headers: &HeaderMap) -> Option<(lend::Key, Pass)> {
    let pass = Pass::decode(headers.get(PASS_HEADER)?.to_str().ok()?)?;
    let keys = &lend.terms.keys;
    let Some(by) = keys.iter().find(|k| k.key.as_str() == pass.person) else {
        tracing::debug!(target: "door", signer = pass.person, lend = %lend.name, "door: the pass's signer is no key this lend lists, so the pass is judged as a group member's");
        return None;
    };
    Some((by.clone(), pass))
}

/// Whether a listed key's pass opens `lend` to `holder`: the pass's rules, then Eudoxia's `lend::vouch`. Nothing of
/// `req` is stated: it opens it all.
fn vouched_by(
    door: &Door,
    dialer: &Dialer,
    (by, pass): (lend::Key, Pass),
    req: &Request,
    lend: &Lend,
) -> Result<Vouched, Response> {
    let (holder, label) = (dialer.actor(), lend.label(&door.key));
    let refused = |why: &dyn std::fmt::Debug, kind: Option<rules::Refusal>| {
        tracing::debug!(target: "door", holder, by = by.name, lend = %lend.name, ?why, "door: refused — a listed key's pass that does not open this lend");
        let (name, whose) = (&lend.name, &by.name);
        // A key is named by its lender's words only once the pass's own
        // rules hold (`kind` is Eudoxia's), never to a pass that merely
        // names it.
        let words = match kind {
            Some(rules::Refusal::Outlasts) => format!("{name} takes a pass from {whose} only if it ends within the longest its lender accepts, and this one ends later; ask them for one that ends sooner"),
            Some(rules::Refusal::Removed) => format!("{name} is not open to you: a group on this computer removed you, or {whose}'s key, so no new pass opens it"),
            _ => format!("{name} is open only with a current pass; ask whoever gave you yours for a new one"),
        };
        LendRefusal::Unvouched.say(StatusCode::FORBIDDEN, words)
    };
    let now = unix_now().ok_or_else(|| refused(&"this computer's clock cannot be read", None))?;
    svrngs_core::authority::resolve(&pass, None, &holder, &label, now, || ())
        .map_err(|fault| refused(&fault, None))?;
    let removed = |k: &str| door.rail.removed_anywhere(k).is_some();
    let stated = rules::Vouch {
        listed: true,
        app: pass.app.as_str(),
        linked: req.headers().contains_key(LINK_HEADER),
        until: pass.until,
        longest: by.longest.get(),
        removed: (removed(&pass.person), removed(&holder)),
    };
    let until = rules::vouch(&door.key, label.as_str(), now, stated)
        .map_err(|why| refused(&why, Some(why)))?;
    tracing::debug!(target: "door", holder, by = by.name, lend = %lend.name, until, "door: a pass a key this lend lists signed, in time until then, lets this request start, as nobody, by the community profile's rules; its answer is held to no time");
    Ok(Vouched { by, holder })
}

/// Carries one key-vouched request to a port's page, any path but kept-back ones and svrngs's sign-in; no lender
/// credential, counted as no person.
async fn carry_vouched(
    door: &Door,
    lend: &Lend,
    vouched: Vouched,
    (path, via): (String, Option<Via>),
    req: Request,
) -> Result<Response, Response> {
    let holder = vouched.holder.as_str();
    let name = &lend.name;
    let refused = |why: &str, refusal: LendRefusal, words: String| {
        tracing::debug!(target: "door", holder, lend = %name, path, why, "door: refused — a request a listed key vouched for asks what no link opens");
        Err(refusal.say(StatusCode::FORBIDDEN, words))
    };
    let Source::Port(port) = lend.source else {
        return refused(
            "not a port's page",
            LendRefusal::Closed,
            format!("{name} is not lent by a link"),
        );
    };
    if let Some(kept) = lend.refusing(&path) {
        let words = format!("{name} is lent without {}", kept.as_str());
        return refused("a path its lender keeps back", LendRefusal::Path, words);
    }
    if path == crate::oidc::AUTHORIZE_PATH {
        let words = format!("{name} signs in with svrngs only the people of its lender's groups; sign in to it with an account its lender made you");
        return refused("svrngs's sign-in, for a person", LendRefusal::Closed, words);
    }
    let said = |v: &str| HeaderValue::from_str(v).expect("hex is a header");
    let by = said(vouched.by.key.as_str());
    let mut told = vec![(HeaderName::from_static(VOUCHED_HEADER), by)];
    if let Some(retry) = req.headers().get("idempotency-key") {
        let (label, retry) = (lend.label(&door.key), retry.as_bytes());
        let parts = [holder.as_bytes(), label.as_str().as_bytes(), retry];
        let mark = svrngs_core::ContentHash::of(&parts.join(&0u8)).to_hex();
        told.push((HeaderName::from_static(ASK_HEADER), said(&mark)));
    }
    // Counted by computer under the key's own entry, wherever it is: the
    // key's limit, if its lender set one, is of computers, not upload (B4).
    let by = (lend, Some(&vouched.by));
    let held = match door.using.ask(by, holder, Whereabouts::Away, None).await {
        Some((Verdict::Full { using, limit }, _)) => {
            tracing::info!(target: "door", holder, by = vouched.by.name, lend = %lend.name, using, limit, "door: refused — as many computers as its lender lets this key have at once have an answer open under it");
            // The library's door names no person; the member's computer
            // says it in the names its link carries.
            let words = crate::borrow::said_busy("the library", &vouched.by.name, &lend.name);
            return Err(LendRefusal::Full.say(StatusCode::SERVICE_UNAVAILABLE, words));
        }
        Some((_, held)) => held,
        None => return Err(LendRefusal::fault(UNCOUNTED)),
    };
    tracing::debug!(target: "door", holder, by = vouched.by.name, lend = %lend.name, limit = ?vouched.by.at_once, method = %req.method(), path, marked = told.len() > 1, "door: carrying a request a listed key vouched for, its computer counted under the key's limit if its lender set one, told the key and the ask's mark, no person and no credential");
    // The pass's time bounded only the start: a key-vouched answer ends when its entry is unlisted or signer or holder
    // removed ([`withdrawn`]).
    let watched = Watched::Vouched(vouched.by.clone(), vouched.holder.clone());
    let carried = (None, held, Some((watched, None)), Vec::new());
    forward(
        door,
        (lend, port),
        (holder, None, told, via),
        path,
        req,
        carried,
        (true, None),
    )
    .await
}

/// The pass a WebRTC offer presents (RELAY_COMMONS design 4) must open a lend here, its signer in a reached group
/// ([`holder_of`]); `Err` is the refusal.
pub(crate) async fn holder_of_offer(
    door: &Door,
    dialer: &Dialer,
    headers: &HeaderMap,
) -> Result<(), Response> {
    let refused = |why: &str| {
        tracing::debug!(target: "door", dialer = dialer.actor(), why, "door: an offer refused — no pass opens a lend here");
        let words = "open this again from your group’s page, then ask for the direct path";
        LendRefusal::Pass.say(StatusCode::FORBIDDEN, words)
    };
    let pass = (headers.get(PASS_HEADER)).and_then(|v| Pass::decode(v.to_str().ok()?));
    let pass = pass.ok_or_else(|| refused("no pass, or none that reads"))?;
    let lend = find(door, &pass.app.to_string()).ok().flatten();
    let lend = lend.ok_or_else(|| refused("the pass names no lend this computer lends"))?;
    holder_of(door, dialer, headers, &lend).await.map(|_| ())
}

/// The guest a groupless pass signer is, as [`guest_of`] judges; none with no visit here; refused at once when a held
/// group removed the key (U7).
pub fn as_guest(
    rail: &RingRail,
    key: &str,
    lend: (&Label, Option<&Lend>),
    now: i64,
) -> Option<Result<(String, Person, Person), Response>> {
    if rail.removed_anywhere(key).is_some() {
        tracing::debug!(target: "door", signer = key, lend = %lend.0, "door: refused — the pass's signer was removed from a group held here");
        return Some(Err(gone()));
    }
    Some(guest_of(rail.visit_anywhere(key)?, key, lend, now))
}

/// Lets a visit key's guest in as their host's guest only while the visit is live and names this host's lend, never a
/// carried app (GUESTS §3.4-§5).
fn guest_of(
    v: Visiting,
    key: &str,
    (label, lend): (&Label, Option<&Lend>),
    now: i64,
) -> Result<(String, Person, Person), Response> {
    let ((group, register, guest), name) = (v, lend.map_or(label.as_str(), |l| l.name.as_str()));
    let member = register.members.get(&guest.host).map(|m| &m.person);
    let Some(host) = member.or(register.removed.get(&guest.host)).cloned() else {
        tracing::debug!(target: "door", guest = key, host = guest.host, "door: refused — a visit whose host is bound to nobody here");
        return Err(LendRefusal::closed("nobody here hosts your visit"));
    };
    let live = guest.live(&register.cut, now);
    let gone = register.cut.get(&guest.host).is_some_and(|c| c.at <= now);
    let stopped = guest.stopped.is_some_and(|s| s <= now);
    // A carried app is its group's, never its host's own.
    let hosts = matches!(label.whose(), Whose::Computer(k) if hex::encode(k) == guest.host);
    let own = hosts && lend.is_none_or(|l| matches!(l.source, Source::Port(_)));
    // The visit names each lend it opens at its host by name, so by the
    // label that name has there, which a door and a relay both read.
    let mut opened = guest.visit.opens.get(&guest.host).into_iter().flatten();
    let named = opened.any(|n| Label::of_hex(&guest.host, n).as_ref() == Some(label));
    let ended = |w| Some((LendRefusal::Ended, w));
    let closed = |w| Some((LendRefusal::Closed, w));
    // The visit's group must still be one the lend is lent to, its host a member: a visit in an excluded group reaches
    // nothing here (LENDING_SCOPE).
    let in_scope = lend.is_none_or(|l| l.reaches(&group)) && member.is_some();
    let refused = match () {
        _ if gone => ended(format!("{host} is no longer a member, so your visit ended")),
        _ if stopped => ended(format!("{host} ended your visit")),
        _ if !live => ended(format!("your visit with {host} is over: its time is up")),
        _ if !own => closed(format!("{name} is not {host}'s to open to you")),
        _ if !in_scope => closed(format!("{name} is no longer lent to your visit's group")),
        _ if !named => closed(format!("{host} did not open {name} to you")),
        _ => None,
    };
    tracing::debug!(target: "door", guest = key, %host, lend = name, live, own, in_scope, named, ?refused, "door: a visit's key — let in as its host's guest only while the visit is live, in a group the lend reaches, and names this lend, its host's own, never a carried app");
    if let Some((kind, words)) = refused {
        return Err(kind.say(StatusCode::FORBIDDEN, words));
    }
    Ok((group, host, guest.visit.guest))
}

/// The app a member's own pass names (sup-1), as a phone's request carries it. `None` with no pass; a pass not opening
/// this lend to the dialer: refused.
fn own_app(
    door: &Door,
    dialer: &Dialer,
    headers: &HeaderMap,
    lend: &Lend,
) -> Result<Option<Label>, Response> {
    let Some(raw) = headers.get(PASS_HEADER) else {
        return Ok(None);
    };
    let key = dialer.actor();
    let label = lend.label(&door.key);
    let pass = raw.to_str().ok().and_then(Pass::decode);
    let fault = match &pass {
        None => Some("none that reads".to_string()),
        Some(p) if p.person != key => Some("signed by another key than the one dialling".into()),
        Some(p) => unix_now().map_or(Some("this computer's clock cannot be read".into()), |now| {
            let fault = svrngs_core::authority::resolve(p, None, &key, &label, now, || ()).err();
            fault.map(|f| format!("{f:?}"))
        }),
    };
    if let Some(why) = fault {
        tracing::debug!(target: "door", actor = key, lend = %lend.name, why, "door: refused — a member's own pass that does not open this lend");
        return Err(LendRefusal::Pass.say(
            StatusCode::FORBIDDEN,
            format!("{} is not open to that app here", lend.name),
        ));
    }
    let app = pass.map(|p| p.app);
    tracing::debug!(target: "door", actor = key, lend = %lend.name, app = ?app.as_ref().map(Label::as_str),
        "door: a member's own pass names the app its page is");
    Ok(app)
}

/// One request through the door, on the pass holders' protocol where `HOLDER`, else the members'.
async fn through<const HOLDER: bool>(
    State(door): State<Door>,
    dialer: Option<Extension<Dialer>>,
    via: Option<Extension<Via>>,
    req: Request,
) -> Result<Response, Response> {
    let (who, words): (fn(Dialer) -> Who, _) = match HOLDER {
        true => (Who::Holder, "you can open this only through your group"),
        false => (
            Who::Member,
            "you can open this only from a computer in its group",
        ),
    };
    asked_by(&door, (who, dialed(dialer, words)?), via, req).await
}

/// The person this computer's key stands as, by whom a refusal names the
/// lend's lender; none when it stands in no group held here.
pub(crate) fn lender_of(door: &Door) -> Option<Person> {
    let me = hex::encode(door.key);
    door.rail.standing_anywhere(&me).map(|(_, m)| m.person)
}

// HTTP, pass issuers and raw admission and sweeps resolve one eligible-group identity. The caller gives the current
// lend; owner-origin access is apart.
pub(crate) fn member_for(rail: &RingRail, lend: &Lend, actor: &str) -> Option<(String, Member)> {
    rail.standing_in(actor, |group| reached(rail, lend, group))
}

/// One request for a lend, from `who`: refused by name, or carried to the
/// lend's service and its answer streamed back.
pub(crate) async fn lend_for(
    door: &Door,
    who: Who,
    via: Option<Via>,
    mut req: Request,
) -> Result<Response, Response> {
    let actor = match &who {
        Who::Member(dialer) | Who::Holder(dialer) => dialer.actor(),
        Who::Own(_) => hex::encode(door.key),
    };
    let path = req.uri().path().to_string();
    if can_step_out(&path) {
        tracing::debug!(target: "door", actor, path, "door: refused — a path that can step out of its lend");
        return Err(LendRefusal::bad_path(
            "the computer you reached refuses an address that could step outside what it lends",
        ));
    }
    let Some((raw_name, service_path)) = split_lend(&path) else {
        tracing::debug!(target: "door", actor, path, "door: refused — no lend named in the path");
        return Err(
            LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here by that name")
        );
    };
    let lend = choices::found(door, raw_name)?;
    // What the program's terms drop, off every request, the lender's too: the shipped table read now ([`dropped_of`])
    // and its groups' as the lend copied.
    let drops = dropped_of(&lend.kind, "")
        .into_iter()
        .chain(lend.terms.drops.clone());
    let dropped: Vec<_> = drops
        .filter(|h| req.headers_mut().remove(h.as_str()).is_some())
        .collect();
    tracing::debug!(target: "door", actor, lend = %lend.name, ?dropped, "door: the headers its program's terms drop, taken off the request");
    // A carried app reaches its own group; a declared lend its explicit audience, read fresh so a narrowing acts at the
    // next request (LENDING_SCOPE).
    let opened = match &who {
        // The lender's own page at its own origin is no group grant: its administration stays its own (LENDING_SCOPE).
        // Let in as this computer's person.
        Who::Own(label) => {
            let Some((group, person, whose)) = PersonKey::resolved(door, &actor) else {
                tracing::debug!(target: "door", actor, "door: refused — the lender stands in no group held here");
                return Err(LendRefusal::closed(LENDS_NOTHING));
            };
            let app = Some(label.clone());
            Opened::ByGroup(Asker::new(whose, actor, (group, person), app))
        }
        Who::Member(_) => {
            let Some((group, member)) = member_for(&door.rail, &lend, &actor) else {
                tracing::debug!(target: "door", actor, lend = %lend.name,
                    "door: refused — the dialer stands in no group this lend is lent to");
                return Err(LendRefusal::closed(LENDS_NOTHING));
            };
            let whose = PersonKey(member.person_key);
            Opened::ByGroup(Asker::new(whose, actor, (group, member.person), None))
        }
        Who::Holder(dialer) => match listed(&lend, req.headers()) {
            Some(by) => Opened::ByKey(vouched_by(door, dialer, by, &req, &lend)?),
            None => Opened::ByGroup(holder_of(door, dialer, req.headers(), &lend).await?),
        },
    };
    // The lender's own person never waits on their own hold nor is refused by their own limit ([`mine::ask`]); a key or
    // guest always is (LENDER_HOLD §3.2).
    let lender = |a: &Asker| {
        let own = matches!(who, Who::Own(_));
        own || a.host.is_none() && mine::lenders_own(door, &a.group, a.actor.as_str())
    };
    let own = || matches!(&opened, Opened::ByGroup(a) if lender(a));
    let facing = match mine::facing(door, &lend, own) {
        mine::Facing::Waits(held) => {
            let linked = matches!(opened, Opened::ByKey(_));
            return Err(mine::refused(door, &lend, held, linked));
        }
        facing => facing,
    };
    let mut asker = match opened {
        Opened::ByKey(by) => return carry_vouched(door, &lend, by, (service_path, via), req).await,
        Opened::ByGroup(asker) => asker,
    };
    let actor = asker.actor.as_str();
    let port = match &lend.source {
        Source::Port(port) => *port,
        Source::Carried(carried, group) => {
            let route = AppRoute::of(&service_path);
            // An app that ever read others' lends is a reader for good: its storage may hold it. Only its route tells a
            // POST's read from write, so it judges there.
            let mut wrote = Ok(());
            if matches!(route, AppRoute::Acts | AppRoute::Sql) && req.method() != Method::GET {
                let reached = choices::reaching(door, &Label::carried(carried.as_str(), group))?;
                let class = reached.map_or(app::Class::Record, |_| app::Class::Connector);
                wrote = app::writes(&door.key, (group, actor), carried.as_str(), class);
                tracing::debug!(target: "door", actor, lend = %lend.name, group, path = service_path, ?class, ?wrote, "door: a carried app's write, refused for an app that reads others' lends by the kernel's check of its class: here to the record, at its database's route by its form");
                if route == AppRoute::Acts {
                    // `app::writes` refuses only a reader's write (`Unwritten::Reads`).
                    let reads =
                        "An app that reads your friends’ apps can’t write in the group’s record.";
                    wrote.map_err(|_| LendRefusal::closed(reads))?;
                }
            }
            let at = (asker.device.as_str(), service_path.as_str(), route, wrote);
            let opened = (door.folders).open(&lend, at, req);
            return Ok(opened.await);
        }
        Source::Raw(..) => {
            tracing::debug!(target: "door", actor, lend = %lend.name, "door: refused — a raw port, which a page never opens");
            let words = format!("{} is lent as a port, not a page", lend.name);
            return Err(LendRefusal::Unlent.say(StatusCode::NOT_FOUND, words));
        }
    };
    // Before sign-in: an app asks and a path refused hold there too.
    if let Who::Member(dialer) = &who {
        asker.app = own_app(door, dialer, req.headers(), &lend)?;
    }
    choices::check(door, &lend, &asker.actor, asker.app.as_ref())?;
    if let Some(refused) = lend.refusing(&service_path) {
        tracing::debug!(target: "door", actor, lend = %lend.name, path = service_path, refused = refused.as_str(),
            "door: refused — the lend refuses this path");
        let words = format!("{} is lent without {}", lend.name, refused.as_str());
        return Err(LendRefusal::Path.say(StatusCode::FORBIDDEN, words));
    }
    if service_path == crate::oidc::AUTHORIZE_PATH {
        let Some(client) = lend.terms.sign_in_with_svrngs.as_ref() else {
            tracing::debug!(target: "door", actor, lend = %lend.name, "door: refused — the authorize path on a lend that does not sign people in with svrngs");
            let words = format!("{} does not sign people in with svrngs", lend.name);
            return Err(LendRefusal::Unlent.say(StatusCode::NOT_FOUND, words));
        };
        let (name, username) = told_as(&asker.person, asker.host.as_ref(), actor);
        let kind = asker.host.as_ref().map_or(Group::Member, |_| Group::Guest);
        let who = svrngs_core::token::Subject {
            sub: actor.to_string(),
            name,
            username,
            group: kind,
        };
        tracing::debug!(target: "door", actor, lend = %lend.name, ?kind, through = asker.group,
            "door: the authorize path on the lend's own origin, answered by the door and never carried");
        let host = req.headers().get(header::HOST);
        let host = host.and_then(|h| h.to_str().ok());
        let browser = host.map(|h| format!("{}://{h}", scheme_of(h)));
        return Ok(crate::oidc::authorize(
            &door.oidc,
            &lend,
            client,
            port,
            browser.as_deref(),
            (who, asker.group, asker.device.to_string()),
            req.uri().query(),
        ));
    }
    let asked = asked(&lend, &req, &service_path);
    let readers = secret_headers(&lend::readers_dir(&door.data_dir, &lend.name), &lend.name);
    let (own, named) = (lend.label(&door.key), asker.app.as_ref().map(Label::as_str));
    // Attenuation (CAPABILITY_CONNECTIONS_PLAN §2, CONTRACTS §7) at the lender's door, so a reading page's one POST
    // cannot end the group's sign-in.
    let carried = matches!(asker.app.as_ref().map(Label::whose), Some(Whose::Carried));
    let stated = (!readers.is_empty(), matches!(who, Who::Holder(_)), carried);
    let admitted = rules::admit(&door.key, own.as_str(), named, asked, stated);
    tracing::debug!(target: "door", actor, lend = %lend.name, app = ?named, method = %req.method(), ?asked, ?stated, ?admitted,
        "door: what an app may do with this lend, and the lender's credential that goes with it, by the community profile's rules");
    let secret = match admitted {
        Err(_) => {
            let by = lender_of(door).map_or("the person who lends it".into(), |p| p.to_string());
            let name = &lend.name;
            let mut words = format!("Apps can only read {by}’s {name}.");
            // Where it sends, said exactly, for an app off by a slash.
            for row in &lend.terms.sends {
                words += &format!(" An app on a computer sends to it only as {row}, exactly.");
            }
            return Err(LendRefusal::closed(words));
        }
        Ok(Admit::Readers) => readers,
        Ok(Admit::Bare) => Vec::new(),
        Ok(Admit::Own) => secret_headers(&lend::secret_dir(&door.data_dir, &lend.name), &lend.name),
    };
    let observed = via.as_ref().and_then(Via::observe);
    if observed.is_none() {
        tracing::debug!(target: "door", actor, lend = %lend.name, "door: no path observed, so the person is taken to be away");
    }
    let whereabouts = crate::network::guess(observed.as_ref().and_then(|o| o.addr));
    // Another app's read is held to its rate: a person's own open, and a
    // program with the token, which is theirs, are not an app's reads.
    let reads = matches!(admitted, Ok(Admit::Readers | Admit::Bare));
    let reading = asker.app.as_ref().filter(|_| reads);
    // Their own use while they hold it is the lender's place: uncounted, as
    // the count lets in one at home.
    let (counted, whereabouts) = match &facing {
        mine::Facing::Counted(counted) | mine::Facing::Kept(counted) => (counted, whereabouts),
        _ => (&lend, Whereabouts::Home),
    };
    let (faced, theirs) = ((&facing, counted), || lender(&asker));
    let asked = mine::ask(door, faced, (actor, whereabouts), reading, theirs);
    let Some((verdict, held)) = asked.await else {
        tracing::warn!(target: "door", lend = %lend.name, "door: refused — no count of who uses the lend, so none can be let in");
        return Err(LendRefusal::fault(UNCOUNTED));
    };
    let share = match verdict {
        Verdict::Full { using, limit } => {
            tracing::info!(target: "door", person = asker.person.as_str(), lend = %lend.name, using, limit,
                "door: refused — as many people as the lend's limit are using it");
            return Err(busy(&lend, using, limit, mine::keeps(door, &facing)));
        }
        Verdict::TooFast(wait) => {
            tracing::info!(target: "door", person = asker.person.as_str(), lend = %lend.name, app = ?reading.map(Label::as_str), ?wait,
                "door: refused — an app reading this lend as this person faster than its rate");
            return Err(read_too_fast(lender_of(door), &lend, wait));
        }
        Verdict::Home => {
            tracing::info!(target: "door", person = asker.person.as_str(), lend = %lend.name, addr = ?observed.as_ref().and_then(|o| o.addr),
                "door: guessed in this computer's home — the path ends at a private address — so not counted and told no share");
            None
        }
        Verdict::In { people, share } => {
            let path = observed.as_ref();
            tracing::info!(target: "door", person = asker.person.as_str(), lend = %lend.name, people, share_bps = ?share,
                declared_bps = ?lend.terms.upload.map(lend::Upload::bps), relayed = ?path.map(|o| o.relay.is_some()), rtt_ms = ?path.map(|o| o.rtt.as_millis()),
                sent = ?path.map(|o| o.sent), received = ?path.map(|o| o.received), relay = ?path.and_then(|o| o.relay.clone()), "door: let in, and told their share of the declared upload");
            if share.is_none() {
                tracing::debug!(target: "door", lend = %lend.name, "door: the lend declares no upload, so no share is told");
            }
            share
        }
    };
    tracing::debug!(target: "door", actor, person = asker.person.as_str(), host = ?asker.host.as_ref().map(Person::as_str), group = asker.group, lend = %lend.name, app = ?asker.app.as_ref().map(Label::as_str),
        method = %req.method(), path = service_path, "door: carrying a request to the lend's service, the app the pass's or none, a guest's host's or none");
    let watched = match (&who, &asker.host) {
        (Who::Own(_), _) => None,
        (_, Some(_)) => Some((Watched::Guest(asker.device.to_string()), asker.until)),
        (_, None) => Some((Watched::Member(asker.device.to_string()), asker.until)),
    };
    let told = person_headers(door, &lend, &asker)?;
    // Only a member's computer takes a hash, never a guest's visit nor the lender's own page (§13.4 a).
    let takes =
        matches!(who, Who::Member(_)) && asker.host.is_none() && req.method() == Method::GET;
    let takes = takes && req.headers().contains_key(named::BLOB_HEADER);
    let named = takes.then(|| (reading.cloned(), asker.group.clone()));
    let Asker { group, person, .. } = &asker;
    let known = (group.clone(), person.clone(), asker.actor.clone());
    forward(
        door,
        (&lend, port),
        (actor, Some(known), told, via),
        service_path,
        req,
        (share, held, watched, secret),
        (!matches!(who, Who::Own(_)), named),
    )
    .await
}

/// What `req` asks of `lend`'s service at `path`: a read, one of the sends
/// its lender named, exactly, or anything else.
fn asked(lend: &Lend, req: &Request, path: &str) -> Asked {
    let row = |m: &str| lend.terms.sends.iter().any(|s| s.is(m, path));
    match (upgrade_of(req.headers()), req.method().as_str()) {
        (None, "GET" | "HEAD") => Asked::Read,
        (None, m) if row(m) && req.uri().query().is_none() => Asked::Send,
        _ => Asked::Write,
    }
}

/// What a service is told of a person asking: who they are, the app asking
/// for them, and the pages of the groups they stand in that the lend reaches.
fn person_headers(door: &Door, lend: &Lend, asker: &Asker) -> Result<Identity, Response> {
    let actor = asker.actor.as_str();
    // A guest is told as their host's guest, with an account of their own: a
    // member's ends in 16 hex ([`user_name`]), and `.guest` in none (GUESTS §3.5).
    let (told, user) = told_as(&asker.person, asker.host.as_ref(), actor);
    // A name may be any UTF-8, so it goes as bytes; the keys and the
    // account ([`user_name`]) are ASCII, so as text.
    let identity = [
        (PERSON_HEADER, HeaderValue::from_bytes(told.as_bytes())),
        (KEY_HEADER, HeaderValue::from_str(actor)),
        (USER_HEADER, HeaderValue::from_str(&user)),
        (DEVICE_HEADER, HeaderValue::from_str(asker.device.as_str())),
    ];
    let identity = identity.map(|(name, value)| value.map(|v| (HeaderName::from_static(name), v)));
    let Ok(identity) = identity.into_iter().collect::<Result<Identity, _>>() else {
        tracing::warn!(target: "door", actor, "door: refused — the person's name cannot be a header");
        return Err(LendRefusal::fault(
            "the computer that lends this cannot tell it who you are",
        ));
    };
    tracing::debug!(target: "door", actor, user = ?identity[2].1, "door: the account the lend is told");
    let app = asker.app.as_ref().map(|a| {
        let said = HeaderValue::from_str(a.as_str()).expect("a label is base32, so a header");
        (HeaderName::from_static(APP_HEADER), said)
    });
    let pages =
        pages(&door.rail, &asker.device, lend).map(|p| (HeaderName::from_static(PAGES_HEADER), p));
    Ok(identity.into_iter().chain(app).chain(pages).collect())
}

/// The words a person is told when the count of who uses a lend is gone.
const UNCOUNTED: &str =
    "the computer that lends this cannot count who is using it now, so it lets nobody in";

/// What the door decided for a request let in: share told, use held (none if guessed home), what cuts it and when its
/// pass lapses, and the credential.
type Told = (
    Option<u64>,
    Option<InFlight>,
    Option<(Watched, Option<i64>)>,
    Vec<(HeaderName, HeaderValue)>,
);

/// Largest answer carried over the relay while this computer's share is spent (RELAY_COMMONS 3); also relay.rs
/// `SHARE_BURST`. 8 MiB: an app's first open.
pub const OVER_SHARE: u32 = 8 * 1024 * 1024;

/// The share refusal's words in the lender's name (RELAY_COMMONS 3); never "relay" (DESIGN §1 rule 1) nor an app's own
/// nouns (scripts/vocab_check.py).
fn spent_words(lender: Option<Person>) -> String {
    let (by, wifi) = match lender {
        Some(p) => (format!("{p}’s computer"), format!("{p}’s WiFi")),
        None => ("This computer".into(), "this computer’s WiFi".into()),
    };
    format!("{by} hit its sharing limit for now. It plays at full speed on {wifi}, or in the svrngs app, soon.")
}

/// Whether an answer is refused while the share is spent: a range, or a body over [`OVER_SHARE`]; unknown length
/// passes. Ranges are judged before asking.
fn over_share(spent: bool, range: bool, length: Option<u64>) -> bool {
    spent && (range || length.is_some_and(|l| l > u64::from(OVER_SHARE)))
}

/// A large request over the relay refused while its share is spent: `429`, `x-svrngs-refused: share`, and the words the
/// lender's home page says that day.
fn share_spent(door: &Door, lend: &Lend) -> Response {
    door.folders
        .host
        .share
        .send_modify(|s| s.refused = unix_now().or(s.refused));
    tracing::info!(target: "share", lend = %lend.name, "share: refused — a large answer over the build's relay while its share is spent");
    LendRefusal::Share.say(StatusCode::TOO_MANY_REQUESTS, spent_words(lender_of(door)))
}

/// An app past [`READS_A_MINUTE`] of `lend` told so, `wait` before it may
/// read again, in `Retry-After` too, since agents and fetch wrappers read it.
fn read_too_fast(lender: Option<Person>, lend: &Lend, wait: Duration) -> Response {
    let secs = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    let by = lender.map_or("the lender’s computer".into(), |p| {
        format!("{p}’s computer")
    });
    let words = format!("This app is reading {} faster than an app may, about {READS_A_MINUTE} times a minute, because {by} serves it. It can read again in {secs} {}. Read once and keep the answer, rather than on a timer.", lend.name, if secs == 1 { "second" } else { "seconds" });
    let refused = LendRefusal::Limit.say(StatusCode::TOO_MANY_REQUESTS, words);
    ([(header::RETRY_AFTER, secs.to_string())], refused).into_response()
}

/// Refuses a newcomer past `lend`'s `limit`: the reason in a person's words, the number the lender's choice
/// (bash-limit), and figures for an app.
fn busy(lend: &Lend, using: u32, limit: std::num::NonZeroU16, keeps: Option<String>) -> Response {
    let words = busy_words(lend, using, limit, keeps.as_deref());
    let body = serde_json::json!({ "error": words, "using": using, "limit": limit });
    LendRefusal::Full.said(StatusCode::SERVICE_UNAVAILABLE, body)
}

/// [`busy`]'s reason, also told to a refused UDP flow; with the name of a lender who `keeps` a place for themselves,
/// `limit` the others' ([`mine`]).
fn busy_words(lend: &Lend, using: u32, limit: std::num::NonZeroU16, keeps: Option<&str>) -> String {
    let people = |n: u32| if n == 1 { "person" } else { "people" };
    let limit = limit.get();
    if let Some(by) = keeps {
        let all = limit + 1;
        let others = if using == 1 { "other person" } else { "others" };
        return format!("{} is lent to {all} people at once. {by} is using one place and {using} {others} the rest: try again when one stops.", lend.name);
    }
    format!(
        "{} is lent to {limit} {} at once, and {using} {} using it now: try again when one stops. \
        That number is the choice of the person who lends it, and they can change it.",
        lend.name,
        people(u32::from(limit)),
        if using == 1 { "is" } else { "are" },
    )
}

/// What someone opening `name`, lent by `lender` (none known: "its
/// lender"), is told while it is held (SHARE_BINDING §5.2, §5.5).
pub(crate) fn held_words(lender: Option<&str>, name: &LendName, held: Hold) -> String {
    let who = lender.unwrap_or("its lender");
    let whose = |at: &str| lender.map_or(format!("{at} lender’s"), |p| format!("{p}’s"));
    let (opens, lends) = (whose("Its"), whose("its"));
    let fix = format!("Try again once {who} chooses what it shares.");
    match held {
        Hold::Another => format!("{opens} {name} is closed for now: a program {who} didn’t choose was on its port on {lends} computer. {fix}"),
        Hold::Unjudged => format!("{opens} {name} is closed for now: {lends} computer can’t tell which program is answering for it. Try again later."),
        // No approval kept, which an svrngs from before approvals left, or one taken away.
        Hold::Unapproved => format!("{opens} {name} is closed for now: svrngs on {lends} computer has no record of which program it shares. {} can open it again from their home page.", lender.unwrap_or("Its lender")),
        Hold::Changed => format!("{opens} {name} is closed for now: what runs it changed since {who} chose it. {fix}"),
    }
}

/// Sends `request` on a new checked HTTP/1 connection to the service, with upgrades; else why, at warn: nothing takes
/// it, not as approved, no answer.
async fn send_to(
    (door, lend): (&Door, &Lend),
    request: axum::http::Request<Body>,
) -> Result<axum::http::Response<hyper::body::Incoming>, Unsent> {
    let judged = (door.folders.host.transport.as_ref(), &*door.data_dir, lend);
    let bound = bound::bound(judged).await;
    self::judged(door, lend, bound.as_ref().map(drop).map_err(|u| *u));
    let tcp = bound?.stream();
    let lend = lend.name.as_str();
    let handshake = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(tcp));
    let shaken = handshake.await.inspect_err(|e| {
        tracing::warn!(target: "door", lend, error = %e, "door: no HTTP/1 connection to the lend's service");
    });
    let (mut sender, conn) = shaken.map_err(|_| Unsent::Away)?;
    // Drives the connection until the response body is read to its end.
    let name = lend.to_string();
    tokio::spawn(async move {
        if let Err(e) = conn.with_upgrades().await {
            tracing::debug!(target: "door", lend = %name, error = %e, "door: the connection to the lend's service ended in error");
        }
    });
    let answer = sender.send_request(request).await.inspect_err(|e| {
        tracing::warn!(target: "door", lend, error = %e, "door: the lend's service did not answer");
    });
    answer.map_err(|_| Unsent::Away)
}

/// One request's carriage, traced at debug under `carriage` (u5-11): `Range`, status, and whether the answer went
/// whole, was cut off, or the asker left.
struct Carriage {
    lend: String,
    /// What the feed says of it ([`feed`]); none for the lender's own, and
    /// once a switched connection has taken it ([`splice`]).
    ask: Option<feed::Ask>,
    range: Option<String>,
    began: Instant,
    answered: Option<(u16, Option<u64>)>,
    sent: u64,
}

impl Drop for Carriage {
    fn drop(&mut self) {
        if let Some(ask) = &self.ask {
            ask.answered.store(self.sent, Ordering::Relaxed);
        }
        let (lend, range, sent) = (&self.lend, &self.range, self.sent);
        let ms = self.began.elapsed().as_millis();
        match self.answered {
            None => tracing::debug!(target: "carriage", lend, ?range, ms,
                "door: no answer carried — the asker left before the service answered, or a line above says why"),
            Some((status, Some(length))) if sent < length => {
                tracing::debug!(target: "carriage", lend, ?range, status, sent, length, ms,
                "door: the answer cut off — the asker stopped reading it")
            }
            Some((status, length)) => {
                tracing::debug!(target: "carriage", lend, ?range, status, sent, ?length, ms, "door: the answer sent to its end")
            }
        }
    }
}

impl Carriage {
    /// The door's own answer to an ask it had begun to carry: ends the ask so its mark goes, and [`asked_by`] does not
    /// say it again.
    fn refused(&mut self, mut refused: Response) -> Response {
        let kind = refused.extensions_mut().remove::<LendRefusal>();
        if let (Some(ask), Some(refusal)) = (&mut self.ask, kind) {
            ask.outcome = feed::Outcome::Refused { refusal };
        }
        refused
    }
}

/// `body` counted frame by frame into `count`, `held` until dropped, its length kept in `headers`: MapFrame loses the
/// size hint; Hyper would go chunked.
pub(crate) fn counted<H: Send + 'static>(
    headers: &mut HeaderMap,
    body: Body,
    count: Arc<AtomicU64>,
    held: H,
) -> Body {
    let needs_length = !headers.contains_key(header::CONTENT_LENGTH)
        && !headers.contains_key(header::TRANSFER_ENCODING);
    if let Some(len) = body.size_hint().exact().filter(|n| *n > 0 && needs_length) {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    }
    Body::new(body.map_frame(move |frame| {
        let _ = &held;
        let read = frame.data_ref().map_or(0, |data| data.len() as u64);
        count.fetch_add(read, Ordering::Relaxed);
        frame
    }))
}

/// [`PAGES_HEADER`] for `device`: only groups it stands in that the lend reaches (LENDING_SCOPE, disclosure 5); `None`
/// at warn if groups can't be listed.
fn pages(rail: &RingRail, device: &DeviceKey, lend: &Lend) -> Option<HeaderValue> {
    let stands = |group: &String| {
        if !reached(rail, lend, group) {
            tracing::debug!(target: "door", group, lend = %lend.name, "door: a group the lend is not lent to, so its page is not told");
            return false;
        }
        let standing = rail.standing(group);
        tracing::debug!(target: "door", group, read = standing.is_ok(), "door: whether the device stands in a group, for its page; an unreadable register tells none");
        standing.is_ok_and(|s| s.names(device.as_str()))
    };
    let held = rail.namespaces().inspect_err(|e| tracing::warn!(target: "door", error = %e, "door: the groups held cannot be listed, so no page is told"));
    let told: Vec<String> = (held.ok()?.into_iter().filter(stands)).map(|group| {
        let dir = rail.group_dir(&group).map_err(|e| e.to_string());
        let page: String = dir.and_then(|d| crate::invite::kept_page(&d)).map_or_else(|why| {
            tracing::warn!(target: "door", group, why, "door: a group's page cannot be read, so it is told unread");
            "unread".into()
        }, |page| page.map_or("none".into(), |p| p.as_str().into()));
        format!("{group}={page}")
    }).collect();
    let value = HeaderValue::from_str(&told.join(" ")).ok();
    tracing::debug!(target: "door", device = device.as_str(), ?told, header = value.is_some(), "door: the pages of the groups the device stands in, none told when one cannot be a header");
    value
}

/// The share, when the door tells one, on the head of a request carried to
/// the service and of its answer ([`SHARE_HEADER`]).
fn tell_share(headers: &mut HeaderMap, share: Option<u64>) {
    if let Some(share) = share {
        headers.insert(SHARE_HEADER, HeaderValue::from(share));
    }
}

/// Carries `req` to the service at `path`, head rewritten, streaming the answer back. A large answer over the relay is
/// refused while the share is spent.
async fn forward(
    door: &Door,
    (lend, port): (&Lend, NonZeroU16),
    (actor, who, told, via): (&str, Option<feed::Known>, Identity, Option<Via>),
    path: String,
    mut req: Request,
    (share, held, watched, secret): Told,
    (shared, takes): (bool, Option<(Option<Label>, String)>),
) -> Result<Response, Response> {
    let relay = via.as_ref().and_then(Via::observe).and_then(|o| o.relay);
    let over_build = relay.is_some_and(|r| door.folders.host.build.contains(&r.into()));
    let spent = over_build && door.folders.host.share.borrow().limited;
    if over_share(spent, req.headers().contains_key(header::RANGE), None) {
        return Err(share_spent(door, lend));
    }
    let range = req.headers().get(header::RANGE);
    let (said, name) = (&door.using.1, lend.name.to_string());
    let ask = shared.then(|| said.ask(feed::Direction::AskedOfYou, who, name, via.as_ref()));
    let mut carriage = Carriage {
        lend: lend.name.to_string(),
        ask: ask.map(feed::Ask::begun),
        range: range.and_then(|r| r.to_str().ok()).map(str::to_string),
        began: now(),
        answered: None,
        sent: 0,
    };
    tracing::debug!(target: "carriage", actor, lend = %lend.name, range = ?carriage.range, "door: asked");
    let upgrade = upgrade_of(req.headers());
    let asker_side = upgrade.as_ref().map(|_| hyper::upgrade::on(&mut req));
    let (mut parts, body) = req.into_parts();
    let root = parts.method == Method::GET && path == "/";
    // The lender's own is counted too, into a count nothing reads.
    let asked = carriage.ask.as_ref().map(|ask| ask.asked.clone());
    let body = counted(&mut parts.headers, body, asked.unwrap_or_default(), ());
    let (lender, name) = (lender_of(door), &lend.name);
    tracing::debug!(target: "door", actor, lender = ?lender.as_ref().map(|p| p.as_str()), "door: the lend's lender, by whom a refusal names it; none here names this computer, so \"Its lender\"");
    let named = lender.as_ref().map(|p| p.as_str());
    let lender = named.unwrap_or("Its lender");
    let away = format!("{lender}’s {name} is not answering now: try again later");
    let label = lend.label(&door.key);
    let query = parts.uri.query();
    let target = query.map_or(path.clone(), |q| format!("{path}?{q}"));
    let displaced = rewrite_headers(&mut parts.headers, told, &secret);
    let said = HeaderValue::from_str(label.as_str()).expect("a label is base32, so a header");
    parts.headers.insert(LABEL_HEADER, said);
    if displaced > 0 {
        tracing::info!(target: "door", actor, lend = %lend.name, displaced,
            "door: dropped headers the client typed in the door's or the secret's name before setting them");
    }
    let terms = &lend.terms;
    tell_origin(
        &mut parts.headers,
        terms.sign_in_with_svrngs.is_some() || terms.tells_origin,
    );
    parts.headers.insert(header::HOST, own_address(port));
    own_origin(&mut parts.headers, &label, (lend, port));
    if let Some(protocol) = upgrade.clone() {
        tracing::debug!(target: "door", actor, lend = %lend.name, ?protocol, "door: the request asks to switch protocols, carried");
        keep_upgrade(&mut parts.headers, protocol);
    }
    let mut request = axum::http::Request::builder()
        .method(parts.method)
        .uri(&target)
        .version(Version::HTTP_11)
        .body(body)
        .map_err(|e| {
            tracing::debug!(target: "door", actor, error = %e, "door: refused — the request target is not a path");
            carriage.refused(LendRefusal::bad_path("the computer that lends this cannot read that address"))
        })?;
    tell_share(&mut parts.headers, share);
    *request.headers_mut() = parts.headers;
    let takes = takes.map(|reading| named::Asked::of(door, lend, &mut request, reading));
    // The answer's body holds the use until the member has it whole or leaves. A use withdrawn before the service's
    // head ends the ask and its connection.
    let watching = watched.is_some();
    let mut cut = Box::pin(withdrawn(door, lend, watched));
    let sent = tokio::select! {
        sent = send_to((door, lend), request) => sent,
        cut = &mut cut => return Err(carriage.refused(cut.said(door, lend))),
    };
    let mut answer = match (sent.map(|a| a.map(Body::new)), takes) {
        (Ok(answer), Some(takes)) => takes.answered((door, lend, actor), answer).await,
        (Ok(answer), None) => answer,
        (Err(unsent), _) => {
            let words = match unsent {
                Unsent::Away => away,
                Unsent::Held(held) => held_words(named, name, held),
            };
            let unanswered = LendRefusal::Away.say(StatusCode::BAD_GATEWAY, words);
            carriage.answered = Some((unanswered.status().as_u16(), None));
            return Err(carriage.refused(unanswered));
        }
    };
    let switched =
        upgrade_of(answer.headers()).filter(|_| answer.status() == StatusCode::SWITCHING_PROTOCOLS);
    let service_side = switched.as_ref().map(|_| hyper::upgrade::on(&mut answer));
    let (mut parts, body) = answer.into_parts();
    strip_hop_by_hop(&mut parts.headers);
    let status = parts.status.as_u16();
    // Under which approval its page said 503: a restart is approved anew, so what the old program said is dropped.
    let said = lend.terms.approved.clone().filter(|_| status == 503);
    tracing::debug!(target: "door", actor, lend = %lend.name, status, root, "door: the lend answered; a person's GET / is kept, 503 as not ready, any other as ready");
    let _ = root.then(|| door.using.0.send(Use::Page(lend.name.clone(), said)));
    if let Some(ask) = &mut carriage.ask {
        ask.outcome = feed::Outcome::Answered { status };
    }
    let (held, cut) = match (asker_side, service_side, switched) {
        (Some(asker), Some(service), Some(protocol)) => {
            tracing::debug!(target: "door", actor, lend = %lend.name, ?protocol, "door: the service switched protocols; splicing the two");
            keep_upgrade(&mut parts.headers, protocol);
            let held = (held, carriage.ask.take());
            splice(asker, service, held, lend.name.to_string(), cut);
            (None, None)
        }
        _ => (held, watching.then_some(cut)),
    };
    let sent = (parts.headers.get(header::LOCATION)).and_then(|l| l.to_str().ok());
    match sent.map(|l| LendPath::parse(l, port, None)) {
        Some(Ok(path)) => {
            let path = path.location([]);
            tracing::debug!(target: "door", lend = %lend.name, ?path, "door: a redirect to the service's own address, answered as a path");
            parts.headers.insert(header::LOCATION, path);
        }
        Some(Err(why)) => {
            tracing::debug!(target: "door", lend = %lend.name, location = sent, why, "door: the service's redirect, left as it sent it: the address")
        }
        None => {}
    }
    // The share on the answer is the door's, and so is a refusal's mark: a
    // service's own of either is displaced.
    parts.headers.remove(SHARE_HEADER);
    parts.headers.remove(REFUSED_HEADER);
    tell_share(&mut parts.headers, share);
    tracing::debug!(target: "door", actor, lend = %lend.name, status = parts.status.as_u16(),
        "door: the lend's service answered; streaming it back");
    let length = parts.headers.get(header::CONTENT_LENGTH);
    let length = length.and_then(|l| l.to_str().ok()?.parse().ok());
    if over_share(spent, false, length) {
        return Err(carriage.refused(share_spent(door, lend)));
    }
    let echoed = drop_echoed_secret(&mut parts.headers, &secret);
    if !echoed.is_empty() {
        tracing::warn!(target: "door", lend = %lend.name, headers = ?echoed,
            "door: the lend's service answered with its secret in a header — dropped, never sent on");
    }
    carriage.answered = Some((parts.status.as_u16(), length));
    tracing::debug!(target: "carriage", lend = %lend.name, range = ?carriage.range, status = parts.status.as_u16(),
        content_range = ?parts.headers.get(header::CONTENT_RANGE), ms = carriage.began.elapsed().as_millis(), "door: answered");
    let body = body.map_frame(move |frame| {
        let _ = &held;
        let carried = &mut carriage;
        carried.sent += frame.data_ref().map_or(0, |d| d.len() as u64);
        frame
    });
    let (door, lent) = (door.clone(), lend.clone());
    let body = match cut {
        Some(cut) => cut_by(
            body,
            async move { cut.await.words(&door, &lent) },
            lend.name.to_string(),
        ),
        None => Body::new(body),
    };
    Ok((parts.status, parts.headers, body).into_response())
}

#[cfg(test)]
mod tests;
