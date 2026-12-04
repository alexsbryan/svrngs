// SPDX-License-Identifier: AGPL-3.0-or-later
//! The home page (sup-2; DESIGN §3, "The home page"; operator, 2026-10-09):
//! `http://svrngs.localhost:<port>/`, the person's own page on their
//! computer, on the record API's listener beside the record and the lends'
//! origins, routed by its `Host` ([`crate::api`]'s `to_a_lend`) and served
//! only at its exact host and port. No lend lives there: a label is 62
//! letters of base32, which `svrngs` never is.
//!
//! **It answers only itself** ([`only_itself`]): a read only from its own
//! origin or a typed address (`Sec-Fetch-Site: same-origin` or `none`), or
//! a navigation, which no other page can read; a write only from its own
//! origin, with its exact `Origin`, so a lend's page — same-site, never
//! same-origin — can neither read its list nor say a yes. Every answer
//! sends `frame-ancestors 'none'`, so no page frames it to borrow a click,
//! and `default-src 'self'`; its one page, its module and its look are
//! served from the node, and it runs no app's code. Every answer sends
//! `Cross-Origin-Opener-Policy: same-origin` too, so no app that opens it,
//! or that it opens, holds a handle on it or shares its process.
//!
//! **What it shows** is what `/v1/groups`, `/v1/lends` and
//! `/v1/rail/people` answer, from the same functions ([`crate::surface`],
//! [`crate::rail`]; one decider): the person's groups, the people in each,
//! what each lends opened at its origin, and whose computer did not answer;
//! and, at `GET /lent`, what this computer lends, as a member is told it.
//! **Its only writes are the person's yes and stop** (`POST /choices`), and
//! **their change to what this computer lends** (`POST /lent`, bash-limit):
//! how many it lets in at once, a number or everyone, or no longer lent —
//! written to its declaration, which the door reads at its next request;
//! **a link to a group** (`POST /link`, start-home), made as `svrngs
//! link` makes it, in the group's record; **a guest's visit stopped** by
//! its host (`POST /visits`, guests-pages); **a group's folder opened**
//! in this computer's file browser (`POST /folder`, start-home); and **a
//! group made** by the svrngs running here, as `svrngs new` makes one
//! (`POST /group`, start-group; the node's group.rs `Asking::found`);
//! **a group joined** from a link someone sent, as `svrngs join` joins
//! (`POST /join`, once `GET /join?link=` has said what the link is for;
//! arch-command (c), the node's join.rs), **or a library's link kept**,
//! pasted in the same box, as `svrngs borrow` keeps it ([`crate::borrow`];
//! `GET /join` with no link lists them); **the shelf's apps brought**
//! (`POST /shelf`) and **the person's yes to a carried app's new version**
//! (`POST /runs`; canon-pin (c)), each in the group's folder or record; and
//! **a new svrngs fetched** from the page this computer came from, and this
//! one restarted into it (`GET` and `POST /update`; [`crate::update`]); and
//! **what runs on this computer lent** (`POST /running`, v1ui-lend (b)),
//! decided as `svrngs share` decides a lend ([`crate::share`]) from what
//! `GET /running` offers, every port that answers here and is not lent;
//! and **a lend opened to this WiFi, or closed** (`POST /v1/room`, the room's
//! one route, [`crate::room`], which `svrngs room` asks too); **a port
//! lent opened on this computer while Play is on, or closed** (`POST
//! /v1/play`, [`crate::play`]); and **an app
//! opened by its button, which is the person's yes to it reaching their
//! friends' lends as them** (`POST /reaching`, a form; capability-open),
//! **or that yes stopped**, each listed under "What acts as you" (`GET
//! /reaching`; capability-what-acts).
//! The person's yes and stop are
//! kept by this computer's door for its own lend, else dialled to the
//! lender's door on the members' protocol as this computer's key
//! ([`at_door`]). `GET /choices?lend=` asks that door, when the person
//! opens the list, what apps use. It asks at `/ask?lend=&app=&back=`.

use axum::extract::{rejection::JsonRejection, Query, Request, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Form, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsStr;
use std::num::NonZeroU16;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use svrngs_core::link::{client_link, https_link, Link, Origin};
use svrngs_core::pass::Label;

use crate::borrow::Borrow;
use crate::door::choices::{own_choices, own_choose, Said, Saying};
use crate::door::{LendRefusal, PASS_HEADER, REFUSED_HEADER};
use crate::folder::carried::Handled;
use crate::iroh::Contact;
use crate::join::{Entered, NotJoined};
use crate::lend::Raw;
use crate::lend::{self, Audience, LendName, Program, Source::Port};
use crate::node::Asking;
use crate::origin::Serving;
use crate::plan::{self, run, Action, Availability, Done};
use crate::share::{self, Share, ShareRefusal};

/// The home page's host, before its port.
const HOST: &str = "svrngs.localhost";

/// What a lend's change that could not be written says.
const UNCHANGED: &str = "that cannot be changed on this computer";

const POLICY: &str = "default-src 'self'; frame-ancestors 'none'";

/// The opener policy's header, which `http` names no constant for.
const COOP: &str = "cross-origin-opener-policy";

/// What every answer of the home page's carries ([`only_itself`]): its
/// policy, pinned in scripts/trust_floor.txt, and an opener policy that puts
/// it in a browsing context group of its own, so a page of another origin
/// that opens it, or that it opens, holds no handle on it and, in WebKit,
/// never runs in its process (WebKit 26.4, measured: svrn-docs
/// rings/current/wasm-guard-spike/data/step6-proc-webkit.json).
const HEADS: [(&str, &str); 2] = [("content-security-policy", POLICY), (COOP, "same-origin")];

/// When a person joined, as the page says it (home.js `people`) and
/// `svrngs remove --joined` takes it: this computer's time to the second
/// with its offset, so the hour a fall-back night repeats reads back to one
/// instant (ralph/REVIEW_FINDINGS.md #126). chrono's form; the page writes
/// it by hand.
pub const WHEN: &str = "%Y-%m-%d %H:%M:%S %z";

/// The home page's files, as built in: one table of each one's path, type
/// and body, its root module; svrngs's words, in the one wording the
/// group's page loads too (`scripts/build-web.sh` gives it the same file);
/// its look, svrngs's one look, a file of its own since its policy runs no
/// inline style, which the group's page is given too; and the tab's icon,
/// the svrngs mark's small cut, from its one home (docs/brand/). Then each
/// module the root imports, by name under its directory: a flow's at
/// `/page/`, the parts both pages draw with at `/ui/`, and the vendored
/// Preact and htm at `/vendor/` (web/vendor/README.md). A path no name
/// makes is 404, so nothing beside these files is reached
/// (tests/home.rs, `the_home_page_s_modules_are_served_each_as_its_file`).
macro_rules! served {
    ($($path:literal $kind:literal $body:literal)* $(; $at:literal $dir:literal [$($name:literal)*])*) => {
        Router::new()$(.route($path, get(|| async { ([(header::CONTENT_TYPE, $kind)], include_str!($body)) })))*
            $($(.route(concat!($at, $name, ".js"), get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], include_str!(concat!($dir, $name, ".js"))) })))*)*
    };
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

/// The home page's routes, and the lends' origins beside them
/// ([`crate::origin::router`]): which a request names, the API's one
/// dispatch by host picks ([`crate::api::router`]).
pub(crate) fn router(at: Asking, rail: crate::rail::RailApi, direct: PathBuf) -> (Router, Router) {
    let page = || async { axum::response::Html(include_str!("home/index.html")) };
    let home = served! {
        "/home.js" "text/javascript" "home/home.js"
        "/question.js" "text/javascript" "home/question.js"
        "/look.css" "text/css" "home/look.css"
        "/favicon.svg" "image/svg+xml" "../../../docs/brand/favicon.svg";
        "/page/" "home/page/" ["acting" "acts" "acts-read" "asked" "asking" "direct" "door" "folder" "folders" "group" "group-choice" "group-folder" "group-link" "group-links" "group-reading" "group-screen" "groups-left" "home-page" "home-reading" "index" "join" "join-form" "keep-running" "leave" "leave-group" "leaving" "lend-change" "lend-found" "lend-key" "lend-name" "lending" "lent-borrow" "lent-read" "lent-row" "link-box" "make" "make-form" "on-screen" "open-link" "people" "play" "reach" "routes" "running-here" "running-look" "shelf" "update" "update-line" "visit" "visits" "what-you-lend" "wifi"];
        "/page/" "home/page/" ["grouped"];
        "/ui/" "home/ui/" ["acts" "changes" "copy" "door" "machine" "parts" "shelf" "tile-line" "trace" "uses" "view" "visitors"];
        "/vendor/" "../../../web/vendor/" ["hooks" "htm" "preact"]
    }
    .route("/", get(page))
    .route("/ask", get(page))
    .route("/to", get(to))
    .route("/choices", get(choices).post(choose))
    .route("/reaching", get(reached).post(reaching))
    .route("/lent", get(lent).post(change))
    .route("/running", get(running).post(lend_one))
    .route("/running/confirm", axum::routing::post(lend_one))
    .route("/run", get(run_rows).post(run_one))
    .route("/run/action", axum::routing::post(run_action))
    .route("/run/rules", axum::routing::post(run_rules))
    .route("/link", axum::routing::post(link))
    .route("/connection", axum::routing::post(connection))
    .route("/publication", get(crate::publication::status).post(crate::publication::publish))
    .route("/publication/close", axum::routing::post(crate::publication::close))
    .route("/visits", axum::routing::post(stop))
    .route("/slots", axum::routing::post(slots))
    .route("/folder", axum::routing::post(open))
    .route("/update", get(update_check).post(update_apply))
    .route("/shelf", axum::routing::post(crate::folder::bring))
    .route("/runs", axum::routing::post(crate::folder::yes))
    .route("/group", get(namesakes).post(found))
    .route("/join", get(asked).post(join))
    .with_state(at.clone())
    .merge(
        Router::new()
            .route("/v1/rail/people", get(crate::rail::people))
            .with_state(rail),
    )
    .merge(crate::surface::router(at.clone()))
    .merge(crate::removal::router(at.clone()))
    .merge(crate::room::route::router(at.clone()))
    .merge(crate::webrtc::direct::router(direct))
    .merge(crate::play::router(at.clone()))
    .layer(axum::middleware::from_fn_with_state(at.clone(), only_itself));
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
    let closed = || LendRefusal::closed("this page answers only itself");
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

/// `POST /connection`, the form of "Check the connection now": this
/// computer's fallback asked now ([`crate::node::Host::check_now`]), a round
/// fired, and This computer, where the button is, its address saying what
/// happened.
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
/// "What acts as you", `said` stop.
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

/// `POST /reaching`, a form the open button posts in a tab of its own:
/// the person's yes to the app reaching others' lends as them, kept
/// ([`crate::door::choices::own_reaching`]), then the app's own page; or
/// its Stop, then this page again, the stop held from the app's next
/// request ([`crate::surface::reaches`]).
async fn reaching(State(at): State<Asking>, Form(o): Form<Opening>) -> Response {
    let said = o.said.unwrap_or(Said::Yes);
    // A word no label parses (a tab from before a yes named lends, posting
    // kinds) names no lend: the yes covers less, never more.
    let labels = |field: Option<String>| -> Vec<Label> {
        field
            .iter()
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
        Said::Stop => "/".into(),
    };
    Redirect::to(&to).into_response()
}

/// A lend the page opens, at a path there.
#[derive(Deserialize)]
struct To {
    lend: Label,
    at: Option<String>,
}

/// `GET /to?lend=&at=`: the lend opened from this page at its origin, with
/// a code for that origin alone, which becomes its session there
/// ([`crate::session`]; give-session).
async fn to(State(at): State<Asking>, Query(t): Query<To>) -> Redirect {
    Redirect::to(&at.sessions.open(t.lend.as_str(), t.at.as_deref()))
}

/// `GET /reaching`: what the person said of each app reaching others'
/// lends as them, and when, for "What acts as you"; nothing on a computer
/// in no group, which has no person to say it.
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

/// `GET /update`: whether the page this computer came from offers a svrngs
/// it does not run; `unknown` when that cannot be judged, never `current`;
/// `held` when the page's release is refused (its signature missing, not a
/// release key's, or older than the svrngs running), said where the offer
/// would be; `packaged` when a package updates this one, or it keeps no
/// page.
async fn update_check(State(at): State<Asking>) -> Response {
    match crate::update::check(&at.door.data_dir).await {
        Ok(crate::update::Check::Current) => update_state("current"),
        Ok(crate::update::Check::Available) => update_state("available"),
        // A package updates this svrngs, or no page is kept to update it
        // from (one built from source; update.rs `page` traces it): the
        // page offers nothing and has nothing to try again.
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

/// `POST /update`: the page's release put in place, then this node stopped
/// so the one that starts in its place is the new binary. A refusal keeps
/// the running one and says why.
async fn update_apply(State(at): State<Asking>) -> Response {
    match crate::update::apply(&at.door.data_dir, crate::update::Scope::Release).await {
        Ok(crate::update::Outcome::Current) => update_state("current"),
        Ok(crate::update::Outcome::Packaged(_)) => update_state("packaged"),
        Ok(crate::update::Outcome::Updated) => {
            let answer = update_state("updated");
            tokio::spawn(async {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                tracing::info!(target: "home", "home: the new svrngs is in place, so this one stops for it to start");
                std::process::exit(crate::update::REPLACED);
            });
            answer
        }
        Err(e) => {
            tracing::debug!(target: "home", error = %e, judged = e.judged(), "home: an update was refused");
            let status = if e.judged() {
                StatusCode::CONFLICT
            } else {
                StatusCode::SERVICE_UNAVAILABLE
            };
            LendRefusal::Closed.say(status, e.to_string())
        }
    }
}

/// What the person changes of a lend this computer lends.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Changing {
    lend: LendName,
    to: LendChange,
    /// Its lender's yes to a limit that pauses sharing while they use it
    /// ([`lend::pauses`]), after being asked.
    #[serde(default)]
    pauses: bool,
}

/// A closed set (AGENTS 9): let in this many at once, none for everyone in
/// its groups; the groups it is lent to (LENDING_SCOPE); the account apps
/// read it through; or lend it no longer. No `Debug`, so a password typed
/// here can't be traced.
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
    /// Lend to a group, Stop lending and New link (svrn-docs
    /// rings/current/LENDING_CLUB_BORROW.md, "What the librarian does"):
    /// the group's name; the library's, for a link to be made; and whether
    /// the key listed in the group's name is taken away first ([`borrowing`]).
    Borrow(Borrowing),
    /// How many computers holding a group's link may have an answer open
    /// at once, none for no limit ([`lend::Key::at_once`]; B4).
    #[serde(rename = "at-once")]
    AtOnce(String, Option<NonZeroU16>),
    /// Its lender using it themselves until then, or done ([`lend::Mine`]).
    Mine(Option<lend::Back>),
    /// What its cell in its groups' lists says in place of its name, an
    /// empty one taking that away ([`crate::door::tile::retitle`]): in its
    /// tile's file, never its terms.
    Title(String),
}

/// `GET /lent`: what this computer lends, each with how many it lets in at
/// once and how many use it now, as a member asking is told it, and the
/// lends that sign people in with svrngs: their secret is never in this
/// answer (SIGN_IN_WITH_SVRNGS §5, "Turning it on").
async fn lent(State(at): State<Asking>) -> Response {
    let (mut lent, all) = match (
        crate::door::offered(&at.door, true).await,
        lend::all(&at.door.data_dir),
    ) {
        (Ok(lent), Ok(all)) => (lent, all),
        (Err(refused), _) => return refused,
        (_, Err(e)) => return unread("it cannot read what you lend already", &e),
    };
    // Each with the tile its lender's file says, what its row renames; no
    // program is asked, as a row draws no tile (door/tile.rs `filed`).
    for o in &mut lent {
        o.tile = crate::door::tile::filed(&at.door.data_dir, &o.name);
    }
    let all: Vec<_> = all.into_iter().flatten().collect();
    let signing: Vec<_> = (all.iter().filter(|l| l.terms.sign_in_with_svrngs.is_some()))
        .map(|l| l.name.to_string())
        .collect();
    // How apps read each, by its groups' own terms as well as svrngs's; a
    // lend whose groups' terms can't be read says why in their place.
    let (mut readers, mut headers) = (serde_json::Map::new(), serde_json::Map::new());
    for l in &all {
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
    // Each group a lend's keys let in, by its lender's words, with its
    // limit and its use: how many computers, answers open, seconds since
    // the last; `null` when the door's count can't be read. Never a key or
    // a computer (B7). With them, where apps can't send yet, the paths its
    // lender has not allowed ([`share::unsent`]), each a `sends:` row.
    let mut borrowing = std::collections::BTreeMap::<_, Vec<_>>::new();
    for l in &all {
        let unsent = share::unsent(l);
        for k in &l.terms.keys {
            let used = at.door.using.used((l.name.clone(), Some(k.since())));
            let line = serde_json::json!({ "name": k.name, "at_once": k.at_once, "used": used.await, "unsent": unsent });
            borrowing.entry(&l.name).or_default().push(line);
        }
    }
    let sharing: std::collections::BTreeMap<_, _> = all
        .iter()
        .filter_map(|l| plan::shared_while(l).map(|said| (&l.name, said)))
        .collect();
    let usage = at
        .door
        .using
        .activity()
        .await
        .inspect_err(|why| {
            tracing::warn!(target: "home", why, "home: shared HTTP activity cannot be read");
        })
        .ok();
    Json(serde_json::json!({ "lent": lent, "signing": signing, "readers": readers, "headers": headers, "sharing": sharing, "borrowing": borrowing, "usage": usage }))
        .into_response()
}

/// `POST /lent`: the person's change, written to the lend's declaration.
async fn change(State(at): State<Asking>, Json(c): Json<Changing>) -> Result<Response, Response> {
    let dir = &at.door.data_dir;
    let to = kind_of(&c.to);
    let done = match c.to {
        // Its limit, under its lock like every change, so it never restores
        // an audience another narrowed (LENDING_SCOPE), and asked first,
        // nothing written, where it would pause sharing (LENDER_HOLD §3.10).
        LendChange::Limit(limit) => match lend::limit(dir, &c.lend, limit, c.pauses) {
            Ok(lend::Limited::Asks(words)) => {
                return Ok(Json(serde_json::json!({ "confirm": words })).into_response())
            }
            done => done.map(|l| l == lend::Limited::Set),
        },
        // Its name in its groups' lists, refused in words where the title
        // isn't one a cell draws or its file can't be kept whole.
        LendChange::Title(title) => match crate::door::tile::retitle(dir, &c.lend, &title) {
            Ok(declared) => Ok(declared),
            Err(crate::door::tile::Unrenamed::Lend(e)) => Err(e),
            Err(refused) => {
                return Err(LendRefusal::Closed.say(StatusCode::BAD_REQUEST, refused.to_string()))
            }
        },
        LendChange::Mine(back) => {
            let now = crate::door::unix_now().ok_or_else(|| LendRefusal::fault(UNCHANGED))?;
            lend::keep_mine(dir, &c.lend, back, now)
        }
        LendChange::ForPrograms(on) => lend::mutate(dir, &c.lend, |lend| {
            tracing::debug!(target: "lend", lend = %c.lend, was = lend.terms.for_programs, now = on, "lend: whether it is for programs changed");
            lend.terms.for_programs = on;
        }),
        LendChange::Sends => lend::mutate(dir, &c.lend, |lend| {
            tracing::debug!(target: "lend", lend = %c.lend, had = lend.terms.sends.len(), "lend: its lender's yes to the sends its shipped terms say, added in place");
            lend.terms.sends.extend(share::unsent(lend));
        }),
        LendChange::Groups(groups) => {
            chosen(&at, &groups)?;
            lend::set_audience(dir, &c.lend, groups)
        }
        LendChange::Stop => {
            let off = async |key, name| crate::room::owner::off(&at.room, key, name).await;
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
            return Err(LendRefusal::closed("Paste the key first."));
        }
        LendChange::Key(key) => {
            let (lent, terms) = lent_with_terms(&at, &c.lend).await?;
            let how = share::key_of(&lent.kind, &terms);
            // Tried once on the lender's own service, checked; refused, not kept.
            if let (Port(port), Some((.., path))) = (lent.source.clone(), how) {
                let to = checked(&at, &lent).await?;
                let tried = share::tried(to, port, how, key.trim()).await;
                tracing::debug!(target: "home", lend = %c.lend, path, ?tried, "home: a pasted key tried on the lend's service");
                share::key_said(&lent.kind, tried).map_err(LendRefusal::closed)?;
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
                return Err(LendRefusal::closed(format!("svrngs can’t add {name} with that: a header of its own, the browser’s, or a value with a line break.")));
            }
            let (lent, terms) = lent_with_terms(&at, &c.lend).await?;
            if !share::adds_headers(&lent, &terms) {
                return Err(LendRefusal::closed(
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
    crate::door::bound::bound(judged).await.map_err(|unsent| {
        tracing::debug!(target: "home", lend = %lent.name, ?unsent, "home: refused — the lender's credential not sent, the lend's port not what they approved");
        LendRefusal::closed(share::unsent_words(&lent.name, unsent))
    })
}

/// The lend `name` and its groups' terms read now ([`terms_of`]), or the
/// refusal of a change to it: nothing lent by that name, or why its terms
/// can't be read.
async fn lent_with_terms(at: &Asking, name: &LendName) -> Result<(lend::Lend, String), Response> {
    let found = lend::read(&at.door.data_dir, name);
    let Ok(Some(lent)) = found else {
        return Err(unchanged_said(name, found.map(|_| false)));
    };
    let (terms, _) = terms_of(at, &lent).await.map_err(LendRefusal::closed)?;
    Ok((lent, terms))
}

/// A change not made, said: nothing lent by that name, another change
/// holding it (409, try again), or a declaration that cannot be changed.
fn unchanged_said(name: &LendName, done: Result<bool, lend::LendError>) -> Response {
    match done {
        Ok(_) => LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "you lend nothing by that name"),
        Err(e @ lend::LendError::Passed) => {
            tracing::debug!(target: "home", lend = %name, "home: refused — the end picked has passed");
            LendRefusal::Closed.say(StatusCode::BAD_REQUEST, e.to_string())
        }
        Err(e @ lend::LendError::Busy { .. }) => {
            tracing::debug!(target: "home", lend = %name, error = %e, "home: refused — another change to it is being saved");
            let words = "another change to it is being saved: try again";
            LendRefusal::Closed.say(StatusCode::CONFLICT, words)
        }
        Err(e) => {
            tracing::warn!(target: "home", lend = %name, error = %e, "home: refused — the lend's declaration cannot be changed");
            LendRefusal::fault(UNCHANGED)
        }
    }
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
        LendChange::Title(_) => "title",
    }
}

/// `POST /lent`'s Lend to a group, Stop lending and New link for the lend
/// `name` (svrn-docs rings/current/LENDING_CLUB_BORROW.md, "What the
/// librarian does"): with `stop`, the key listed in `to`'s name taken
/// away, counting the answers open under it, which the door's sweep ends
/// (door.rs `withdrawn`); then, with `from`, a link drawn for `to` at the
/// relays this computer is reached at now ([`crate::node::Host::made_at`])
/// and its key listed ([`crate::borrow::lend_to`]). Answered with `to`,
/// `stop`, the answers stopped, when it stopped one and the door's count was read,
/// and the link, if made.
type Borrowing = (String, Option<String>, bool);

async fn borrowing(at: &Asking, name: &LendName, (to, from, stop): Borrowing) -> Handled {
    let said = crate::borrow::said;
    if !said(&to) || from.as_deref().is_some_and(|f| !said(f)) {
        tracing::debug!(target: "home", lend = %name, "home: refused — a group's or library's name left empty, or with a character no line can show");
        let why = "Type the group’s name and your library’s.";
        return Err(LendRefusal::closed(why));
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
        let refused = |why: String| Err(LendRefusal::closed(why));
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

/// A selected audience names only groups this computer holds, by stable ID
/// (LENDING_SCOPE): an unknown ID is refused, never stored, so a misspelt
/// or foreign group can never become a grant. Empty is allowed (paused).
fn chosen(at: &Asking, groups: &[String]) -> Result<(), Response> {
    let held = at.door.rail.namespaces().map_err(|e| {
        tracing::warn!(target: "home", error = %e, "home: refused — the groups held cannot be listed");
        LendRefusal::fault("this computer cannot read which groups it holds")
    })?;
    let stands = |id: &String| crate::door::stands_here(&at.door.rail, id);
    let Some(unknown) = groups.iter().find(|id| !held.contains(id) || !stands(id)) else {
        return Ok(());
    };
    tracing::debug!(target: "home", group = unknown, "home: refused — an audience names a group not held here, or one this computer does not stand in");
    let words = format!(
        "{unknown} is not a group you are in on this computer: choose one of the groups shown."
    );
    Err(LendRefusal::Closed.say(StatusCode::BAD_REQUEST, words))
}

/// `POST /lent` with `to: "sign-in"`: a client id and secret for `name`,
/// kept in its declaration at 0600, answered with the issuer and the
/// deviations once (SIGN_IN_WITH_SVRNGS §5 "Turning it on", §8 9). The
/// page shows them the once; `GET /lent` says only that it signs people in.
async fn sign_in(at: &Asking, name: &LendName) -> Handled {
    let dir = &at.door.data_dir;
    let client = crate::oidc::client().map_err(|e| {
        tracing::warn!(target: "home", lend = %name, error = %e, "home: refused — no sign-in client can be made");
        LendRefusal::fault("this computer cannot make a sign-in for it")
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
            return Err(LendRefusal::Closed.say(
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

/// `POST /lent` with `to: {"readers": ...}`: the account apps reading `name`
/// are let in as, signed in to once as `svrngs share --readers` does, and
/// what it gives kept ([`lend::keep_readers`]); the password nowhere.
async fn readers(at: &Asking, name: &LendName, account: &str, password: &str) -> Handled {
    let (lent, terms) = lent_with_terms(at, name).await?;
    let (Port(port), Some(how)) = (lent.source.clone(), share::readers_of(&lent.kind, &terms))
    else {
        tracing::debug!(target: "home", lend = %name, "home: refused — no account can be given for this program");
        let why = format!("svrngs doesn’t know how to sign in to {name}.");
        return Err(LendRefusal::closed(why));
    };
    let to = checked(at, &lent).await?;
    let line = share::sign_in_readers(to, port, how, account, password).await;
    let line = line.map_err(|why| {
        tracing::debug!(target: "home", lend = %name, why, "home: refused — the account was not let in");
        LendRefusal::closed(format!("{name} didn’t let that account in: {why}."))
    })?;
    tracing::debug!(target: "home", lend = %name, "home: the apps' account signed in once, what it gave kept");
    let kept = lend::keep_readers(&at.door.data_dir, name, (lend::SECRET_HEADER, &line));
    kept.map_err(|e| unchanged_said(name, Err(e)))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// A port as the page shows it ([`share::listening`]): the kind the table
/// knows, how that kind signs each person in, the paths svrngs keeps back
/// of it, by svrngs's terms and `terms`, its groups' own (empty for none),
/// and its name once lent.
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
    LendRefusal::fault(why)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToRun {
    name: LendName,
    port: NonZeroU16,
    folder: String,
    command: String,
    /// The person's yes to starting it before anyone logs in (Linux).
    #[serde(default)]
    boot: bool,
}

async fn run_one(
    State(at): State<Asking>,
    Json(ask): Json<ToRun>,
) -> Result<Json<String>, Response> {
    let port = ask.port.to_string();
    let (folder, command) = (ask.folder.as_str(), ask.command.as_str());
    let args = ["--port", &port, "--folder", folder, "--command", command];
    let args = args.into_iter().chain(ask.boot.then_some("--at-boot"));
    let name = ask.name.as_str();
    run_reply(run::native(&at.door.data_dir, name, plan::RunView::Page, args).await)
}

async fn run_action(Json((name, action)): Json<(LendName, Action)>) -> Result<Json<()>, Response> {
    // The keeper's verb is the action's name, as its button says it.
    let verb = format!("{action:?}").to_lowercase();
    let answer = run::keeper(&plan::RunView::Page, [verb.as_str(), name.as_str()]).await;
    run_reply(answer.map(drop))
}

/// `POST /run/rules`, `[name, rules]`: the rules to set for a program
/// svrngs runs, each in its person's own word, handed to the keeper's
/// `rules` as arguments, a rule's flag then its word. What a word may be
/// is the keeper's to say: its refusal reaches the page in its words, as
/// what a change did does.
async fn run_rules(
    Json((name, rules)): Json<(LendName, plan::Rules)>,
) -> Result<Json<String>, Response> {
    let flag = |(rule, word): (plan::Rule, String)| [format!("--{rule:?}").to_lowercase(), word];
    let flags: Vec<String> = rules.into_iter().flat_map(flag).collect();
    run_reply(run::rules(plan::RunView::Page, name.as_str(), &flags).await)
}

async fn run_rows() -> Result<Json<serde_json::Value>, Response> {
    run_reply(run::rows().await)
}

fn run_reply<T>(got: Result<T, String>) -> Result<Json<T>, Response> {
    got.map(Json).map_err(LendRefusal::closed)
}

/// `GET /running`: what answers on this computer, less svrngs's own
/// listener and what it lends already, each [`shown`]; and the kinds the
/// table knows by their name alone, for the person to say.
async fn running(State(at): State<Asking>) -> Response {
    let found = tokio::task::spawn_blocking(share::listening).await;
    let (all, found) = match (lend::all(&at.door.data_dir), found) {
        (Ok(all), Ok(found)) => (all, found),
        (Err(e), _) => return unread("it cannot read what you lend already", &e),
        (_, Err(e)) => return unread("the look stopped before it finished", &e),
    };
    let lent: Vec<_> = all.into_iter().flatten().collect();
    let taken =
        |p: &NonZeroU16| p.get() == at.host.api_port || lent.iter().any(|l| l.source == Port(*p));
    let ports: Vec<NonZeroU16> = found.into_iter().filter(|p| !taken(p)).collect();
    let read = |p: NonZeroU16| at.host.transport.answering(Raw::Tcp, p.get(), None);
    let answers = n0_future::join_all(ports.iter().map(|p| read(*p))).await;
    let rows: Vec<_> = (ports.iter().zip(answers))
        .map(|(p, read)| {
            let mut row = shown(*p, share::well_known_kind(*p).as_ref(), None, "");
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
    tracing::debug!(target: "home", offered = rows.len(), lent = lent.len(), "home: what runs here, offered to lend");
    Json(serde_json::json!({ "running": rows, "named": named })).into_response()
}

/// What the person lends from the page: a port, and for one the table
/// does not know, its name and what it is in their words, each parsed
/// apart so each is refused in its own (#161).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToLend {
    port: NonZeroU16,
    name: Option<String>,
    kind: Option<String>,
    /// The groups to lend it to, required (SCOPE_PARALLEL.md): an absent
    /// field is `None` and is refused, never defaulted to all groups; an
    /// explicit empty list is paused. `Option` distinguishes absent from
    /// paused, which a plain `Vec` could not.
    groups: Option<Vec<String>>,
    /// The text of its groups' own `programs/<word>.txt` the page's review
    /// drew ([`lend_one`]), posted back so the lend keeps what its lender
    /// saw, not the file as it is when they press (CONTRACTS §6.8); none
    /// before.
    terms: Option<String>,
    /// The process the page showed on the port, and its start, as `svrngs
    /// share --pid <pid>@<start>` takes them (SHARE_BINDING §5.1).
    pid: Option<u32>,
    start: Option<u64>,
    token: Option<String>,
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
        LendRefusal::Closed.say(StatusCode::BAD_REQUEST, why)
    };
    // What the page sent: a port that is none, 0 or past 65535, else a
    // body the page never sends.
    let Json(ToLend { port, name, kind, groups, terms, pid, start, token }) = asked.map_err(|e| match e {
        JsonRejection::JsonDataError(_) => refused("That is not something running on this computer: look again, then lend it from the list.", &e),
        _ => refused("This computer could not read what the page sent: reload the page, then try again.", &e),
    })?;
    let one = "one word: letters and digits, with - or _ between.";
    let name = name.as_deref().map(LendName::parse).transpose();
    let name = name.map_err(|e| refused(&format!("Give it a name of {one}"), &e))?;
    let kind = kind.as_deref().map(Program::parse).transpose();
    let kind = kind.map_err(|e| refused(&format!("Say which program it is in {one}"), &e))?;
    let (known, dir) = (share::well_known_kind(port), &at.door.data_dir);
    tracing::debug!(target: "home", port, ?known, ?name, ?kind, "home: asked to lend what runs here");
    let unknown =
        "Give it a name and say which program it is first: svrngs does not know what runs there.";
    let word = kind.clone().or(known.clone());
    let Some(word) = word.filter(|_| known.is_some() || name.is_some()) else {
        return Err(refused(unknown, &port));
    };
    // The audience is required and explicit (SCOPE_PARALLEL.md): an absent
    // selection is refused, never defaulted to all groups; every ID is
    // checked against the groups this computer holds. Pause an existing
    // share in its audience controls; a new share names its audience.
    let groups = groups
        .filter(|g| !g.is_empty())
        .ok_or_else(|| refused("Choose which groups can open this first.", &"no selection"))?;
    chosen(&at, &groups)?;
    let asked = Share {
        port,
        name,
        kind,
        limit: None,
        refused: Vec::new(),
        upload: None,
        reads: Vec::new(),
        asks: None,
        sign_in: false,
        readers: false,
        raw: None,
        audience: Audience::Selected(groups.clone()),
        pid: None,
        replace: false,
    };
    // The terms it keeps: those the page drew, posted back, so a file
    // changed since changes nothing (CONTRACTS §6.8); else its groups' own,
    // read now, which the review below draws, with where apps may send by
    // them, so the press after it is the yes to both.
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
    let silent = format!("Nothing answers at http://localhost:{port} now: start it, then lend it.");
    let said = |e: ShareRefusal| match e {
        ShareRefusal::NothingListens(_) => refused(&silent, &e),
        ShareRefusal::NoKind(_) => refused(unknown, &e),
        _ => refused(&e.to_string(), &e),
    };
    let lend = share::lend_of(&asked, known, &terms).map_err(said)?;
    let pid = crate::surface::process(pid, start)?;
    let read = (at.host.transport).answering(Raw::Tcp, port.get(), pid.map(|p| p.pid));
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
        terms: plan::Terms {
            groups: groups.collect(),
            limit: None,
            availability: Availability::Keep,
        },
        door: run::door_return(Some(std::process::id())),
        pauses: false,
    };
    let (observed, witness) = intent.observe(|_| wire).map_err(said)?;
    let unshown = format!("svrngs can’t tell which program answers on port {port}, so it can’t be lent from here: `svrngs share {port} --group <group>` lends it.");
    let reviewed = plan::plan(&observed).expect("nonempty audience");
    if pid.is_none() && !matches!(reviewed.method, plan::Method::Reuse(_)) {
        return Err(refused(&unshown, &port));
    }
    let name = &lend.name;
    let held = lend::read(dir, name).map_err(|e| LendRefusal::fault(e.to_string()))?;
    if held.is_some() {
        let why = format!("You already lend something called {name}: give it another name.");
        return Err(refused(&why, name));
    }
    let confirming = path.as_str() == "/running/confirm";
    if confirming {
        let token = token.ok_or_else(|| LendRefusal::closed(plan::REVIEW_AGAIN))?;
        if let Some(report) = run::confirm(&token, &observed, |p| {
            intent.execute(p, &witness, lend::Credentials::Replace(None))
        }) {
            if matches!(report, Done::Published { .. }) {
                return Ok(Json(shown(port, Some(&lend.kind), Some(name), &terms)).into_response());
            }
            return Err(LendRefusal::closed(reviewed.report_words(&report)));
        }
    }
    // The review, nothing lent: when and who, and, for the page's Details,
    // the paths apps may send to and those svrngs keeps back, and its terms'
    // other rows, by whom (none posted back). Its terms and token posted
    // back confirm it, the yes to all shown (CONTRACTS §2, §6.8).
    let sends: Vec<&str> = lend.terms.sends.iter().map(lend::SendRow::path).collect();
    let listed = |how: &&str| !how.starts_with("keeps:") && !how.starts_with("sends:");
    let rows = share::rows_in(&terms).flatten().map(|r| r.2);
    let rows: Vec<&str> = rows.filter(listed).collect();
    tracing::debug!(target: "home", %name, sends = sends.len(), keeps = lend.terms.refused.len(), rows = rows.len(), "home: reviewed; nothing lent until its lender confirms");
    let said = confirming.then_some(plan::REVIEW_AGAIN);
    Ok(Json(serde_json::json!({"token": reviewed.token, "said": said, "terms": terms, "review": reviewed.words(), "details": {"sends": sends, "keeps": lend.terms.refused, "rows": rows, "by": by}})).into_response())
}

/// The terms the groups `lend` is lent to agree on for its program, and
/// who wrote them where ([`crate::folder::Folders::agreed`]), read now, for
/// how apps read it; none for a lend to no group.
async fn terms_of(at: &Asking, lend: &lend::Lend) -> crate::folder::carried::Said {
    let Audience::Selected(groups) = &lend.terms.audience else {
        return Ok(Default::default());
    };
    at.door.folders.agreed(groups, &lend.kind).await
}

/// What the person asks a link for: to invite someone to `group`, or,
/// with `device`, to add a computer or phone of their own, or, with
/// `visit`, to have a guest for that many seconds (guests-link); and what
/// `svrngs link` asks with it.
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

/// A link made ([`Asking::linked`]): the client's, the https one when the
/// group has a page, whose device it adds, if it is a device link, and
/// whether this computer had reached a relay as it made it
/// ([`crate::node::Host::online`]), so the command says so when it had
/// not: `None` from a build from before it said. Its fields in the order
/// the answer has always spelt its keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkMade {
    pub client: String,
    pub device: Option<crate::Person>,
    pub https: Option<String>,
    #[serde(default)]
    pub online: Option<bool>,
}

/// Why no link was made: where the group meets refused, or the origin
/// asked is none, in their words; or the node's own refusal, whose kind,
/// `not_in` or `unkept`, the command says in its own words.
#[derive(Debug)]
pub enum Unlinked {
    Closed(String),
    Unminted(crate::invite::Unminted),
}

impl IntoResponse for Unlinked {
    fn into_response(self) -> Response {
        match self {
            Unlinked::Closed(why) => LendRefusal::closed(why),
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
    /// A link to the group, as `svrngs link` makes it
    /// ([`crate::node::Host::link`]), on the origin asked, kept from now on,
    /// once where it meets is changed as asked and its home relay waited for
    /// ([`crate::node::Host::online`]); a guest's, `<page>#visit=<token>`,
    /// so the page tells it from a join link before it asks anything.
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

/// `POST /visits`, `[group, visit]`: the host's Stop (guests-pages; GUESTS
/// §5), a `Correct` of a visit this computer hosts, written as an app's act
/// is ([`crate::rail::append_act`]), so the fold ends it on every copy;
/// any other id refused, so a Stop voids nothing else.
async fn stop(State(at): State<Asking>, Json([group, visit]): Json<[String; 2]>) -> Response {
    let hosts = (at.host.rail.register(&group)).map(|r| {
        (r.visits.iter()).any(|(id, g)| id.to_string() == visit && g.host == at.host.actor)
    });
    tracing::debug!(target: "home", group, visit, hosts = ?hosts.as_ref().ok(), "home: a visit stopped only by the computer that hosts it");
    match hosts {
        Ok(true) => {
            let act =
                serde_json::json!({ "op": "correct", "corrects": visit, "replacement": null });
            crate::rail::append_act(&at.host.rail, &group, act, None).await
        }
        Ok(false) => LendRefusal::closed("you host no such visit here"),
        Err(e) => LendRefusal::fault(e.to_string()),
    }
}

/// `POST /slots`, `[group, number]`: the keeper's number each computer can
/// have visiting at once ([`crate::node::Host::slots`]).
async fn slots(State(at): State<Asking>, Json((group, n)): Json<(String, u8)>) -> Response {
    match at.host.slots(&group, n) {
        Ok(()) => Json(n).into_response(),
        Err(why) => {
            tracing::debug!(target: "home", group, why, "home: refused — how many each computer can have visiting stays as it was");
            LendRefusal::closed(why)
        }
    }
}

/// `POST /group`, `[name, person]`: a group made, as `svrngs new` makes
/// one ([`Asking::found`]): its name, why its folder was not placed, and
/// the groups called so already.
async fn found(State(at): State<Asking>, Json([name, person]): Json<[String; 2]>) -> Response {
    let made = at.found(&name, &person);
    tracing::debug!(target: "home", ?made, "home: a group made, or why not");
    match made {
        Ok(((_, placed), seed, beside)) => {
            Json((seed.name().as_str(), placed.err(), beside)).into_response()
        }
        Err(why) => LendRefusal::Closed.say(StatusCode::CONFLICT, why),
    }
}

/// A link someone sent, and the name the person goes by in its group;
/// no link, on `GET /join`, asks for the borrow links kept here. On `POST
/// /join`, `remove` names the lend whose kept borrow link Remove takes off.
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
        LendRefusal::Closed.say(StatusCode::BAD_REQUEST, why)
    })
}

/// Why a link let nobody in, in the page's words ([`NotJoined`]).
fn not_joined(why: NotJoined) -> Response {
    LendRefusal::Closed.say(StatusCode::CONFLICT, why.to_string())
}

/// `GET /join?link=`: what a link someone sent is for, asked of the
/// computer that sent it ([`Host::asked`]), for the page to say on its
/// button before it joins: the group's name, and the person a link to add
/// a computer of theirs joins as, else none. A short address adds the
/// resolved invitation for confirmation. With no link, see [`borrowed`].
async fn asked(State(at): State<Asking>, Query(j): Query<Joining>) -> Result<Response, Response> {
    let Some(link) = j.link else {
        return Ok(borrowed(&at));
    };
    let resolved = crate::publication::resolve(at.host.rail.root(), &link)
        .await
        .map_err(|why| LendRefusal::Closed.say(StatusCode::BAD_REQUEST, why))?;
    let checked = link_of(resolved.as_deref().unwrap_or(&link))?;
    let (asked, seed) = at.host.asked(&checked).await.map_err(not_joined)?;
    tracing::debug!(target: "home", group = %seed.id(), person = ?asked.person, "home: what a link is for, asked");
    let name = seed.name().as_str();
    Ok(match resolved {
        Some(link) => Json((name, asked.person, link)).into_response(),
        None => Json((name, asked.person)).into_response(),
    })
}

/// `POST /join`: the group a link is for joined by the svrngs running
/// here, as `svrngs join` joins ([`Host::join`], arch-command (c)), and
/// its folder placed as a joiner's: its name, whom this computer joined
/// as, none when it was in already, and why its folder was not placed. A
/// library's link is kept, as `svrngs borrow` keeps it, nothing asked:
/// answered with its row ([`row`]). Remove takes a kept one off this
/// computer, nothing told to its library: answered with those left.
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
        LendRefusal::Closed.say(StatusCode::BAD_REQUEST, why.to_string())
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

/// A borrow link kept here, as the page's row says it: the lend's label,
/// its name, the library's and the group's, as the link names them, and
/// what is said in place of opening it once its library stopped it.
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
    LendRefusal::fault(format!(
        "This computer {could} a link a library sent ({error}). {fix}."
    ))
}

#[derive(Deserialize)]
struct Naming {
    name: String,
}

/// `GET /group?name=`: the groups called so already, for the page to say
/// before a group is made ([`crate::group::namesakes`]); a name that is
/// not one refused in its words.
async fn namesakes(State(at): State<Asking>, Query(n): Query<Naming>) -> Response {
    let root = at.host.rail.root();
    match crate::group::Name::parse(&n.name) {
        Ok(name) => Json(crate::group::namesakes(root, &name, &at.host.actor)).into_response(),
        Err(why) => LendRefusal::Closed.say(StatusCode::BAD_REQUEST, why.to_string()),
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

/// Whether an opener took `what`. `xdg-open` stays until the browser or file
/// manager it started closes, so one still running has taken it: it is never
/// waited for, though a thread reaps it. Its output goes nowhere, so nothing it starts holds a pipe its
/// caller reads to the end, as install.sh's `$(svrngs open)` does.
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

/// `POST /folder`: the folder `dir` opened, asked as `/v1/folders` is asked
/// to keep it, and only one `/v1/groups` lists for the group
/// ([`crate::folder::dirs_of`]), so the page opens nothing else.
async fn open(State(at): State<Asking>, Json(o): Json<crate::folder::FolderAsk>) -> Response {
    let listed =
        crate::folder::dirs_of(&at.door.data_dir, &o.group).is_ok_and(|d| d.contains(&o.dir));
    let by = listed.then(|| opened(o.dir.as_os_str())).flatten();
    tracing::debug!(target: "home", group = o.group, dir = %o.dir.display(), listed, ?by, "home: a folder asked opened");
    match (listed, by) {
        (true, Some(_)) => StatusCode::NO_CONTENT.into_response(),
        (false, _) => LendRefusal::closed("that is not this group's folder"),
        _ => LendRefusal::fault("no program opens it"),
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
        Ok(Serving::Borrowed(..)) => LendRefusal::closed(BORROWED),
        Err(refused) => refused,
    }
}

/// `said` of `app` on `lend`, kept by this computer's door for its own
/// lend, else carried to the lender's: as the person, or with `pass`, the
/// one this computer signs for an app's page stopping itself at its origin
/// (`/svrngs-reads/<label>/svrngs-stop`, [`crate::origin`]).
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
        Ok(Serving::Borrowed(..)) => return LendRefusal::closed(BORROWED),
        Err(refused) => return refused,
    };
    let body = match pass {
        Some(_) => serde_json::json!({ "said": said }),
        None => serde_json::json!(Saying { app, said }),
    };
    at_door(at, &contact, lend, Some(body), pass).await
}

/// `/choices/<lend>` at the lender's door, `contact`, dialled as this
/// computer's key (who serves it is [`crate::origin::serving`]'s, asked once
/// by the caller; its own lend is not dialled): posting `body`, else asking;
/// with `pass` for an app's stop. Its answer, svrngs's mark kept.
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
