// SPDX-License-Identifier: AGPL-3.0-or-later
//! What an app on this computer asks beside the record (DESIGN §3; u5-1): the groups held and what each group's people
//! lend, asked fresh, nothing kept.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use eudoxia_community::lend;
use serde::{Deserialize, Serialize};
use svrngs_core::app::App;
use svrngs_core::pass::{Label, Whose};

use crate::door::choices;
use crate::door::LendRefusal;
use crate::folder::carried::{Handled, ACTS, SENDS, SQL};
use crate::group::Namesake;
use crate::lend::{Program, SendRow, Source};
use crate::node::{Asking, Groups, Lending, Unlisted};
use crate::rail::{namespace_of, refused_as, standing_of, RailQuery};
use crate::ring_routes::err;
use crate::seed::Seed;
use crate::share::Pid;
use crate::{origin::origin, session::AS_PATH};
use crate::{register::RemovalSaid, Office, Person};

/// The app-building guide, docs/guide/build.md, in the binary, so `svrngs guide` prints it to an agent with only the
/// command (EXTENSION_POINT.md §7, G4).
pub const GUIDE: &str = include_str!("../../../docs/guide/build.md");

/// Where an app asks which groups this computer holds.
pub const GROUPS_ROUTE: &str = "/v1/groups";

/// Where svrngs's command asks svrngs, as you, to stop, as Ctrl-C stops
/// it ([`stop`]): how `svrngs restart` stops one nothing keeps at login.
pub const STOP_ROUTE: &str = "/v1/stop";

/// Where an app asks what a group's people lend.
pub const LENDS_ROUTE: &str = "/v1/lends";

/// Where an app asks what the people of each of many groups lend, at once.
pub const LENDS_EACH_ROUTE: &str = "/v1/lends/each";

/// Where an app has this computer's key sign bytes for it.
pub const SIGN_ROUTE: &str = "/v1/sign";

/// Where its lender approves what answers on a lend's port (SHARE_BINDING §5.4): `{"token"}`, `pid` and `start` both or
/// neither (422), and `keep`.
pub const APPROVE_ROUTE: &str = "/v1/lends/{name}/approve";

/// Where a lent page asks, at its own origin, the lends it reads: the one path svrngs answers there in the lend's place
/// (DESIGN §3, "Lent apps", call 6).
pub const READS_PATH: &str = "/svrngs-reads";

/// What ends `<READS_PATH>/<label>`, where a page posts its own stop at its origin (`web/lend.js` spells it for a
/// phone).
pub const STOP_SUFFIX: &str = "/svrngs-stop";

/// Where a carried app's page opens one lend of its group by lender key and name (docs/APP_ACCESS_AND_STOP.md A4);
/// svrngs knows nothing of why.
pub const TO_PATH: &str = "/svrngs-to";

/// Where a carried app's page reaches a lend it reads at its own origin: its CSP lets it ask nowhere else
/// (COMMUNITY_APPS §6.2), so svrngs carries it.
pub const LEND_PATH: &str = "/svrngs-lend";

/// What a page asks of svrngs at its app's own origin, a closed set parsed once from path and query (ARCH 9;
/// EXTENSION_POINT.md §3, §8); never reparsed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AppRoute {
    /// [`ACTS`]: a carried app's own part of the record.
    Acts,
    /// [`SQL`]: its own database in its group.
    Sql,
    /// [`READS_PATH`]: the lends it reads ([`reads`]).
    Reads,
    /// `<READS_PATH>/<label><STOP_SUFFIX>`: its own stop of that lend.
    Stop(Label),
    /// [`TO_PATH`]: one lend of its group, opened ([`to`]).
    To,
    /// `<LEND_PATH>/<label>/<path>`: a read of that lend at that path, its
    /// query kept; no label when the path names none.
    Lend(Option<Label>, String),
    /// Anything else: the app's own, a file or its lend's own path.
    Own,
}

impl AppRoute {
    /// The route `asked`, a path and its query, names.
    pub(crate) fn of(asked: &str) -> Self {
        let path = asked.split('?').next().unwrap_or_default();
        let stop = (path.strip_prefix(READS_PATH)).and_then(|p| p.strip_prefix('/'));
        let stop = stop.and_then(|p| Label::parse(p.strip_suffix(STOP_SUFFIX)?));
        match path {
            ACTS => Self::Acts,
            SQL => Self::Sql,
            READS_PATH => Self::Reads,
            TO_PATH => Self::To,
            _ if path.starts_with(LEND_PATH) => {
                let named = (asked.strip_prefix(LEND_PATH)).and_then(|r| r.strip_prefix('/'));
                let (read, tail) = named.and_then(|r| r.split_once('/')).unwrap_or_default();
                Self::Lend(Label::parse(read), format!("/{tail}"))
            }
            _ => stop.map_or(Self::Own, Self::Stop),
        }
    }
}

/// The routes, for [`crate::api::router`] to serve behind its check, on
/// the node's one state ([`Asking`]).
pub(crate) fn router(asking: Asking) -> Router {
    Router::new()
        .route(GROUPS_ROUTE, get(groups))
        .route(LENDS_ROUTE, get(lends))
        .route(LENDS_EACH_ROUTE, get(lends_each))
        .route(SIGN_ROUTE, post(sign))
        .route(APPROVE_ROUTE, post(approve))
        .route(STOP_ROUTE, post(stop))
        .route(
            crate::source::served::API_ROUTE,
            get(crate::source::served::borrower),
        )
        .with_state(asking)
}

/// [`STOP_ROUTE`]: stops this svrngs as Ctrl-C does ([`crate::node::Node::stopped`]); answered first, though the answer
/// may be cut short.
async fn stop(State(at): State<Asking>) -> Json<serde_json::Value> {
    tracing::info!(target: "surface", "surface: asked, as you, to stop, so this svrngs stops");
    at.host.stop_asked.cancel();
    Json(serde_json::json!({ "stopping": true }))
}

/// What a page sends to approve a lend's port: the token its list showed, any process shown, and `keep` (asked by
/// keep-running.js, unseen by the person).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approving {
    token: String,
    pid: Option<u32>,
    start: Option<u64>,
    #[serde(default)]
    keep: bool,
}

/// What a process named by half is answered, its pid without its start or
/// its start without its pid ([`process`]).
const HALF: &str = "send a process's pid with its start, or neither";

/// The process a page names by pid and start together, or none for neither; half of one is refused 422 ([`HALF`]),
/// never taken as none. The one decider.
pub(crate) fn process(pid: Option<u32>, start: Option<u64>) -> Result<Option<Pid>, Response> {
    match (pid, start) {
        (Some(pid), Some(start)) => Ok(Some(Pid { pid, start })),
        (None, None) => Ok(None),
        _ => Err(err(StatusCode::UNPROCESSABLE_ENTITY, HALF)),
    }
}

/// [`APPROVE_ROUTE`]: approves what answers on lend `name`'s port only as shown, with the process shown, and `keep`
/// only with its job's grant; else why.
async fn approve(
    State(at): State<Asking>,
    axum::extract::Path(named): axum::extract::Path<Vec<(String, String)>>,
    Json(asked): Json<Approving>,
) -> Result<Response, Response> {
    // The home page's host matches the API's routes then the home page's, each naming `name`: a `Path<String>` refused
    // every approval asked there.
    let (_, name) = named.into_iter().next_back().unwrap_or_default();
    let dir = &at.door.data_dir;
    let refused = |e: crate::share::ShareRefusal| {
        tracing::debug!(target: "share", lend = name, error = %e, "share: refused — nothing approved");
        LendRefusal::closed(e.to_string())
    };
    let name = crate::lend::LendName::parse(&name)
        .map_err(|_| LendRefusal::closed(format!("Nothing is shared here by the name {name}.")))?;
    let (lend, port) = crate::share::shared(dir, &name).map_err(refused)?;
    // Half a process is refused, never approved as the token alone.
    let pid = process(asked.pid, asked.start)?;
    let read = (at.host.transport).answering(lend.raw(), port.get(), pid.map(|p| p.pid));
    let read = read.await;
    let follows = read.as_ref().ok().and_then(|r| r.follows.clone());
    let approving = crate::share::approve((port, lend.raw()), read, pid, Some(&asked.token));
    let (approved, answers) = approving.map_err(refused)?;
    let keeping = match asked.keep {
        true => crate::share::Keeping::Kept(None),
        false => crate::share::Keeping::Shown,
    };
    let keep = crate::share::granted(&lend, (&approved, &answers), keeping).map_err(refused)?;
    crate::share::reapproved(dir, &name, (approved, keep), follows).map_err(refused)?;
    Ok(Json(serde_json::json!({ "name": name, "answers": answers })).into_response())
}

/// A group as `GET /v1/groups` answers it; the default, for an unreadable register, has every register field `null` and
/// `vacates` false.
#[derive(Debug, Default, Serialize)]
struct Held {
    id: String,
    /// `null` when its seed cannot be read on this computer, or does not
    /// hash to its id: said so at warn, never a name guessed.
    name: Option<String>,
    /// `null` when this computer does not stand in it — not let in yet, or
    /// taken out — so it is nobody there.
    person: Option<Person>,
    /// Whether the group's keeper removed this computer (U7); `null` if its register can't be read, said at warn: never
    /// "not removed" (REVIEW_FINDINGS #123).
    removed: Option<bool>,
    /// Every removal and ask to remove, from the register, by time: the
    /// home page shows them to everyone in the group. `null` beside
    /// `removed`'s.
    removals: Option<Vec<svrngs_runtime::register::Removing>>,
    /// Whether this computer's person left it (groups-leave), or keeps the order of removals and must hand it on first;
    /// `null` beside `removed`'s.
    left: Option<bool>,
    keeps: Option<bool>,
    /// Who made it and since when this computer has held it, as two
    /// groups of one name are told apart (#138; [`Namesake`]); `null` with
    /// `name`.
    made: Option<Namesake>,
    /// Where this computer keeps the group's folders (v1-onboarding (d)); `null` when the list cannot be read, said at
    /// warn, never read as none.
    folders: Option<Vec<std::path::PathBuf>>,
    /// Files no member gave, by writer and count (synced.rs `waiting_in`); `null` when the register can't be read, said
    /// at warn, never read as none waiting.
    waiting: Option<Vec<(Option<Person>, usize)>>,
    /// Its directories whose last step was refused, the directory itself gone or unreadable (synced.rs `step`).
    vanished: Vec<std::path::PathBuf>,
    /// Its directories whose changes wait, and why (pacing.rs `Waits`).
    waits: Vec<(std::path::PathBuf, crate::folder::Waits)>,
    /// When this computer may write data in it again (Unix seconds), having written its data lines for the hour
    /// (`RingRail::paced`); absent when it may now.
    #[serde(skip_serializing_if = "Option::is_none")]
    paced: Option<i64>,
    /// Keys whose lines this computer takes late, their last offer past its bound (`RingRail::late`); `null` unread.
    late: Option<std::collections::BTreeSet<String>>,
    /// Every path with several versions in its folders here (synced.rs `conflicts_in`); `null` when its record can't
    /// be read, never read as none.
    conflicts: Option<Vec<crate::folder::Conflict>>,
    /// Who is visiting now (guests-pages; [`crate::rail::visiting`]): `null`
    /// beside `removed`'s, or when this computer's clock cannot be read.
    visiting: Option<Vec<serde_json::Value>>,
    /// How many each computer can have visiting at once, the keeper's say or
    /// the default; `null` beside `removed`'s.
    slots: Option<u8>,
    /// Why this computer meets the group the backup way (its relay down or unusable, or n0's emergency relay in use);
    /// `null` when at its own.
    fallback: Option<crate::tiers::Away>,
    /// A hand-on of the order of removals awaiting Accept, to or from this computer, with the other end's person;
    /// absent if none, or if `removed` is `null`.
    #[serde(skip_serializing_if = "Option::is_none")]
    offered: Option<Offer>,
    /// Whether this computer's person keeps the order of removals in a group others stand in, so leaving unhanded
    /// leaves nobody keeping it. Absent when not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    vacates: bool,
    /// What the home page says of a group an older svrngs made, in
    /// `svrngs_core::made_older`'s words; absent for every other group.
    #[serde(skip_serializing_if = "Option::is_none")]
    older: Option<String>,
}

/// A waiting hand-on as the home page says it (`Office::Pending`).
#[derive(Debug, Serialize)]
struct Offer {
    to_you: bool,
    person: Option<Person>,
}

/// `GET /v1/groups`.
async fn groups(State(at): State<Asking>) -> Result<Response, Response> {
    let rail = &at.host.rail;
    let namespaces = rail.namespaces().map_err(|e| {
        tracing::warn!(target: "surface", error = %e, "surface: groups — the groups held cannot be listed");
        let why = "the groups this computer is in cannot be read on it";
        err(StatusCode::INTERNAL_SERVER_ERROR, why)
    })?;
    let mut held = Vec::with_capacity(namespaces.len());
    let me = at.host.actor.as_str();
    for id in namespaces {
        let seed = seed_of(&at, &id);
        let older = (seed.as_ref())
            .filter(|s| s.older())
            .map(|s| crate::made_older(s.name().as_str()));
        let name = seed.as_ref().map(|s| s.name().as_str().to_string());
        let made = seed.map(|s| Namesake::of(rail.root(), &s, me));
        // One read for both: a group not held or with no seed is the empty
        // register, said by the rail (`RingRail::register`).
        let mut group = Held::default();
        match rail.register(&id) {
            Ok(r) => {
                let other = match &r.office {
                    Office::Pending { to, by, .. } if to == me => Some((true, by)),
                    Office::Pending { to, by, .. } if by == me => Some((false, to)),
                    _ => None,
                };
                let named = |k: &str| {
                    (r.members.get(k).map(|m| m.person.clone()))
                        .or_else(|| r.removed.get(k).cloned())
                };
                group.offered = other.map(|(to_you, k)| Offer {
                    to_you,
                    person: named(k),
                });
                group.visiting = crate::rail::visiting(&r, me);
                let person_of = |k: &str| r.members.get(k).map(|m| &m.person_key);
                let keeper = r.keeper.as_ref().and_then(|k| r.members.get(k));
                let keeps = keeper.is_some_and(|k| Some(&k.person_key) == person_of(me));
                let left = (r.removals.iter()).any(|x| x.key == me && x.said == RemovalSaid::Left);
                let others = (r.members.values()).any(|m| Some(&m.person_key) != person_of(me));
                group.person = r.members.get(me).map(|m| m.person.clone());
                group.removed = Some(r.removed.contains_key(me));
                group.removals = Some(r.removals);
                group.left = Some(left);
                group.keeps = Some(keeps);
                group.slots = Some(r.slots.unwrap_or(svrngs_core::GUESTS_DEFAULT));
                group.vacates = keeps && others;
            }
            Err(e) => {
                tracing::warn!(target: "surface", namespace = id, error = %e, "surface: groups — its register is unreadable, so neither this computer's person nor whether it was removed is known");
            }
        }
        let folders = crate::folder::dirs_of(&at.door.data_dir, &id)
            .inspect_err(|e| tracing::warn!(target: "surface", namespace = id, error = %e, "surface: groups — where its folders are kept cannot be read"))
            .ok();
        let waiting = at.door.folders.waiting_in(&id);
        let dirs = folders.as_deref().unwrap_or_default();
        let vanished = at.door.folders.vanished_of(dirs);
        let waits = at.door.folders.waits_of(dirs);
        let paced = rail.paced(&id).inspect_err(|e| tracing::warn!(target: "surface", namespace = id, error = %e, "surface: groups — whether this computer is paced cannot be read"));
        let paced = paced
            .ok()
            .flatten()
            .and_then(|wait| crate::door::unix_now()?.checked_add_unsigned(wait));
        let late = rail.late(&id).inspect_err(|e| tracing::warn!(target: "surface", namespace = id, error = %e, "surface: groups — whose lines arrive late cannot be read")).ok();
        let conflicts = at.door.folders.conflicts_in(&id, dirs);
        tracing::debug!(target: "surface", namespace = id, name = ?name, person = ?group.person, removed = ?group.removed, left = ?group.left, keeps = ?group.keeps, offered = ?group.offered, older = older.is_some(),
            removals = ?group.removals.as_ref().map(Vec::len), folders = ?folders, "surface: groups — a group held");
        held.push(Held {
            fallback: at.host.at_fallback(&id),
            id,
            name,
            made,
            folders,
            waiting,
            vanished,
            waits,
            paced,
            late,
            conflicts,
            older,
            ..group
        });
    }
    // This computer's key, so its home page tells its devices from others'; and when the door last refused a large
    // relayed answer (unix s; RELAY_COMMONS 3).
    let share = at.host.share.borrow();
    let share = share.limited.then_some(share.refused).flatten();
    // Whether svrngs has heard from its groups since it came up: `null`
    // until its first round over them has ended (ring_sync.rs `Progress`).
    let round = *at.door.ring.rounds.borrow();
    let heard = (round.ended > 0).then_some(round.answered);
    let said = serde_json::json!({ "groups": held, "key": me, "share": share, "answered": heard });
    Ok(Json(said).into_response())
}

/// `POST /v1/sign?app=<app>`'s query: an app's name, refused unless it is
/// one ([`App::parse`]); none is the empty name, refused as that.
#[derive(Debug, Deserialize)]
struct SignQuery {
    #[serde(default)]
    app: String,
}

/// `POST /v1/sign?app=<app>`: the bytes signed by this computer's key, `{key, sig}` in hex. For this computer's apps
/// alone; a browser is refused first.
async fn sign(
    State(at): State<Asking>,
    Query(q): Query<SignQuery>,
    bytes: axum::body::Bytes,
) -> Result<Response, Response> {
    let app = App::parse(&q.app).map_err(|why| {
        tracing::debug!(target: "sign", app = q.app, %why, "sign: refused — not an app's name");
        err(StatusCode::BAD_REQUEST, why.to_string())
    })?;
    let (key, sig) = (&at.host.actor, app.sign(at.host.rail.signer(), &bytes));
    tracing::debug!(target: "sign", %app, bytes = bytes.len(), key, "sign: signed for the app with this computer's key");
    Ok(Json(serde_json::json!({ "key": key, "sig": sig })).into_response())
}

/// The seed this computer keeps for `id`, or `None`, at warn, when it
/// keeps none, it cannot be read, or it is another group's.
pub(crate) fn seed_of(at: &Asking, id: &str) -> Option<Seed> {
    let dir = at.host.rail.group_dir(id).map_err(|e| e.to_string());
    let text = dir.and_then(|dir| (at.seeds)(&dir));
    let seed = match text.map(|t| t.map(|t| Seed::from_text(&t))) {
        Ok(Some(Ok(seed))) => seed,
        Ok(None) => {
            tracing::warn!(target: "surface", namespace = id, "surface: groups — no seed kept, so its name is not known");
            return None;
        }
        Ok(Some(Err(why))) | Err(why) => {
            tracing::warn!(target: "surface", namespace = id, why, "surface: groups — its seed cannot be read, so its name is not known");
            return None;
        }
    };
    if seed.id() != id {
        tracing::warn!(target: "surface", namespace = id, seed = seed.id(), "surface: groups — its seed is another group's, so its name is not known");
        return None;
    }
    Some(seed)
}

/// `GET /v1/lends?namespace=<id>`: the group's lends, the shelf, and carried apps changed since the pinned version; a
/// group not stood in is refused.
async fn lends(State(at): State<Asking>, Query(q): Query<RailQuery>) -> Result<Response, Response> {
    let (groups, own) = held_in(&at, &namespace_of(&q)?)?;
    let (lent, unlisted) = at.lent(&groups, &own, None, true).await?;
    Ok(Json(told(&at, &groups, lent, unlisted).await).into_response())
}

/// What [`LENDS_EACH_ROUTE`] names: the groups' ids, each but the last
/// followed by a comma.
#[derive(Deserialize)]
struct Each {
    namespaces: String,
}

/// `GET /v1/lends/each?namespaces=<id>,<id>`: [`lends`] for each group, each other computer asked once however many
/// groups it stands in.
async fn lends_each(State(at): State<Asking>, Query(q): Query<Each>) -> Result<Response, Response> {
    let mut each = serde_json::Map::new();
    let mut held = Vec::new();
    for namespace in q.namespaces.split(',').filter(|n| !n.is_empty()) {
        match held_in(&at, namespace) {
            Ok(group) => held.push(group),
            Err(refused) => {
                let body = axum::body::to_bytes(refused.into_body(), usize::MAX).await;
                let said = body.ok().and_then(|b| serde_json::from_slice(&b).ok());
                each.insert(namespace.into(), said.unwrap_or_default());
            }
        }
    }
    let all: Groups = held.iter().flat_map(|(groups, _)| groups.clone()).collect();
    let answers = async { Ok(at.host.asked_lends(&all, None).await) };
    let (offered, answers) =
        tokio::try_join!(biased; crate::door::offered(&at.door, true), answers)?;
    tracing::debug!(target: "surface", groups = held.len(), refused = each.len(), asked = answers.len(),
        "surface: lends of each group — each computer asked once, each group answered from its own");
    for (groups, own) in held {
        let others = at.host.lends_from(&groups, None, &answers);
        let (lent, unlisted) = at.lent_from(&groups, &own, offered.clone(), others);
        let body = told(&at, &groups, lent, unlisted).await;
        each.insert(groups[0].0.clone(), body);
    }
    Ok(Json(each).into_response())
}

/// The group `namespace` as [`lends`] reads it, and this computer's person in it; refused as the rail refuses it
/// ([`standing_of`]), or if not stood in.
pub(crate) fn held_in(at: &Asking, namespace: &str) -> Result<(Groups, Person), Response> {
    let standing = standing_of(&at.host.rail, namespace)?;
    let Some(own) = standing.get(&at.host.actor).map(|m| m.person.clone()) else {
        tracing::debug!(target: "surface", namespace, "surface: lends refused — this computer does not stand in the group");
        let why = format!("this computer is not in {namespace}, so nobody in it lends to it");
        let refused = refused_as(StatusCode::CONFLICT, namespace, "not_in_roster", why);
        return Err(refused);
    };
    Ok((vec![(namespace.to_string(), standing)], own))
}

/// What [`lends`] answers of the one group `groups` holds: each lend at its origin here with its reads and check, who
/// did not say, shelf, apps changed.
async fn told(
    at: &Asking,
    groups: &Groups,
    lent: Vec<Lending>,
    unlisted: Unlisted,
) -> serde_json::Value {
    let namespace = groups[0].0.as_str();
    let host = &at.host;
    // What each open says it reads needs the person's yeses: unreadable,
    // it says only the kinds, and its open then names no lend.
    let yeses = choices::reachings(&at.door).ok();
    tracing::debug!(target: "surface", namespace, yeses = ?yeses.as_ref().map(BTreeMap::len), "surface: lends — the yeses each open is told, none when they cannot be read");
    // What each carried app sends to, by its files as this computer's person runs them, never as another computer lists
    // it (CONTRACTS §7); unreadable, none.
    let mut sending = BTreeMap::new();
    for lend in at.door.folders.carried() {
        let kinds = (at.door.folders).words(&lend, SENDS).await;
        sending.insert(lend.label(&at.door.key), kinds.unwrap_or_default());
    }
    let mut lent: Vec<serde_json::Value> = (lent.iter())
        .filter_map(|l| {
            let origin = host.origin(&l.key, &l.offered, l.version)?;
            let mut shown = serde_json::to_value(l).ok()?;
            shown["origin"] = origin.into();
            // What `svrngs check` finds in a carried app's folder, for its card.
            let (group, kind) = (l.offered.group.as_deref(), l.offered.kind.as_str());
            shown["check"] = group.and_then(|g| at.door.folders.checked(g, kind)).into();
            // Its code, where shown: the route its list is read at, so a program follows links and builds no path.
            if l.offered.source.is_some() {
                let files = crate::source::served::route(namespace, &l.key, &l.offered.name, None);
                shown["source"]["files"] = files.into();
            }
            let yes = yeses.as_ref();
            if let Some(reading) = opening(l, &lent, groups, yes, &host.actor, &sending) {
                shown["reading"] = reading;
            }
            Some(shown)
        })
        .collect();
    (at.door.folders)
        .said(&mut lent, groups, &at.host.actor)
        .await;
    tracing::debug!(target: "surface", namespace, lent = lent.len(), ?unlisted,
        "surface: lends — answered what the group's people lend, this computer's own among them, each at its origin");
    let mut body = serde_json::json!(unlisted);
    body["namespace"] = namespace.into();
    body["lent"] = lent.into();
    body["shelf"] = crate::folder::shelf();
    body["changed"] = at.door.folders.changed(groups, &at.host.actor);
    body
}

/// The one decider of what lend `app`'s page reads. A lender whose computer did not say is could-not-judge (`away`),
/// never "not lent" (onair-economize).
async fn read_by(
    at: &Asking,
    app: &Label,
) -> Result<(Vec<Lending>, Unlisted, Vec<String>, bool), Response> {
    let serving = crate::origin::serving(at, app).await?;
    let reader = serving.dialled(&at.host.actor).1.to_owned();
    let mine =
        matches!(app.whose(), Whose::Computer(_)) && matches!(serving, crate::origin::Serving::Own);
    let host = &at.host;
    let (mut groups, own) = host.shared_with(&reader)?;
    groups.retain(|(_, s)| s.contains_key(&host.actor));
    let Some(own) = own else {
        tracing::debug!(target: "surface", %app, "surface: reads refused — its lender and this computer share no group");
        return Err(LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here"));
    };
    let (lent, unlisted) = at.lent(&groups, &own, None, false).await?;
    let silent: Vec<String> = (groups.iter().flat_map(|(_, s)| s.iter()))
        .filter(|(_, m)| unlisted.names(&m.person_key))
        .map(|(actor, _)| actor.clone())
        .collect();
    let Some(reading) = lent.iter().find(|l| named(l).as_ref() == Some(app)) else {
        if silent.contains(&reader) {
            tracing::debug!(target: "surface", %app, ?unlisted, "surface: reads refused — the page's lender did not say what it lends, so what it reads cannot be judged");
            return Err(crate::origin::away());
        }
        tracing::debug!(target: "surface", %app, "surface: reads refused — the lend is not lent now");
        return Err(LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here"));
    };
    let read: Vec<_> = reads_among(app, reading, &lent, &groups).cloned().collect();
    tracing::debug!(target: "surface", %app, group = ?reading.offered.group, read = read.len(), "surface: what the page reads, its kinds, a carried app's only in its own group");
    Ok((read, unlisted, silent, mine))
}

/// What lend `reading` (label `app`) reads among `lent`: lends of kinds it declares, never itself; a carried app's in
/// its own group only. One decider.
fn reads_among<'a>(
    app: &'a Label,
    reading: &'a Lending,
    lent: &'a [Lending],
    groups: &'a Groups,
) -> impl Iterator<Item = &'a Lending> {
    lent.iter().filter(move |l| {
        let in_group = (reading.offered.group.as_ref()).is_none_or(|g| {
            let lent = (l.offered.groups.as_ref()).is_some_and(|ids| ids.contains(g));
            lent && (groups.iter()).any(|(ns, s)| ns == g && s.contains_key(&l.key))
        });
        in_group
            && named(l).as_ref() != Some(app)
            && reading.offered.reads.contains(&l.offered.kind)
    })
}

/// What opening `l` reads, for its home-page line and ticks (CONTRACTS §6.6). `None` if it reads nothing, is this
/// computer's app, or yeses are unread.
fn opening(
    l: &Lending,
    lent: &[Lending],
    groups: &Groups,
    yeses: Option<&BTreeMap<Label, choices::Choice>>,
    me: &str,
    sending: &BTreeMap<Label, Vec<Program>>,
) -> Option<serde_json::Value> {
    let own = l.key == me && l.offered.group.is_none();
    if own || l.offered.reads.is_empty() {
        return None;
    }
    let app = named(l)?;
    // A yes from before this names no lend, so it says nothing is new.
    let named_any = |c: &&choices::Choice| !(c.reads.is_empty() && c.left.is_empty());
    let yes = yeses?
        .get(&app)
        .filter(named_any)
        .filter(|c| c.said == choices::Said::Yes);
    let to = sending.get(&app).map_or(&[][..], Vec::as_slice);
    let reading: Vec<serde_json::Value> = reads_among(&app, l, lent, groups)
        .filter_map(|read| {
            let label = named(read)?;
            let left = yes.is_some_and(|c| c.left.contains(&label));
            let new = !left && yes.is_some_and(|c| !c.reads.contains(&label));
            let rows = read.offered.sends.iter().filter(|_| to.contains(&read.offered.kind));
            let sends: Vec<&str> = rows.map(SendRow::as_str).collect();
            let sent = !sends.is_empty() && yes.is_some_and(|c| c.sends.contains(&label));
            Some(serde_json::json!({ "label": label, "person": read.person, "name": read.offered.name,
                "kind": read.offered.kind, "ticked": !left, "new": new, "sends": sends, "sending": sent }))
        })
        .collect();
    tracing::debug!(target: "surface", %app, reading = reading.len(), yes = yes.is_some(), sends_to = ?to, "surface: lends — what its open names, ticked or new since the person's last yes, and what it may send to, ticked apart");
    Some(reading.into())
}

/// A lend's label, as its lender lists it ([`crate::lend::Offered::label`]).
fn named(l: &Lending) -> Option<Label> {
    l.offered.label(&l.key, l.version)
}

/// What the person said of `app` reaching others' lends: `None` for this computer's own app; a carried app is its
/// group's code, so reaches on their yes.
fn said_of(
    at: &Asking,
    app: &Label,
    mine: bool,
) -> Result<Option<Option<choices::Choice>>, Response> {
    let reaching = (!mine).then(|| choices::reaching(&at.door, app));
    reaching.transpose()
}

/// Whether lend `app`'s page may reach `label` (`lend::reach`): among what it reads and, unless this computer's own
/// app, named by the person's yes.
pub(crate) async fn reaches(
    at: &Asking,
    app: &Label,
    label: &Label,
    send: bool,
) -> Result<(), Response> {
    let (read, unlisted, silent, mine) = read_by(at, app).await?;
    let reads = read.iter().any(|l| named(l).as_ref() == Some(label));
    // The person's yes is read only for a lend the page reads.
    let said = if reads { said_of(at, app, mine)? } else { None };
    let yes = said.map(|c| c.map_or((false, false), |c| (c.names(label), c.sends_to(label))));
    // A carried app's computers are each listed or not: none stands for it.
    let lender = match label.whose() {
        Whose::Computer(key) => silent.contains(&hex::encode(key)),
        Whose::Carried => false,
    };
    let sending = (send, matches!(app.whose(), Whose::Carried));
    let reached = lend::reach(&at.door.key, label.as_str(), (reads, lender), yes, sending);
    tracing::debug!(target: "surface", %app, %label, reads, lender, ?yes, ?sending, ?unlisted, ?reached, "surface: whether the page reaches the lend, by the community profile's rules");
    // The profile gives the reason, svrngs the words. `lend::reach` refuses
    // only as below, or else as unasked (community `lend.rs` `judged`).
    reached.map_err(|refused| {
        let words = match refused {
            lend::Refusal::Silent => return crate::origin::away(),
            lend::Refusal::NotRead => {
                let words = "this page does not read that; only what its lender declared it reads";
                return LendRefusal::closed(words);
            }
            lend::Refusal::Unopened => "Open it from your home page first.",
            lend::Refusal::Unsent => {
                "This app sends here only once you say so: open it from your home page, and tick where it sends."
            }
            _ => "only an app its person said yes to uses it",
        };
        LendRefusal::Unasked.say(StatusCode::FORBIDDEN, words)
    })
}

/// `GET /svrngs-reads` at lend `label`'s origin (mnp-2): what it reads, where to ask a yes and post a stop, who did not
/// answer. No key: none is needed.
pub(crate) async fn reads(at: &Asking, label: &Label) -> Result<Response, Response> {
    let host = &at.host;
    let (lent, Unlisted { unanswered, .. }, _, mine) = read_by(at, label).await?;
    let said = said_of(at, label, mine)?;
    let yes = said.as_ref().and_then(Option::as_ref);
    // This computer's own app reads what its person declared, so every
    // lend is named; another's, those its person's yes names ([`reaches`]).
    let names = |l: &&Lending| {
        named(l).is_some_and(|lend| said.is_none() || yes.is_some_and(|c| c.names(&lend)))
    };
    let read: Vec<serde_json::Value> = (lent.iter())
        .filter(&names)
        .filter_map(|l| {
            let lend = named(l)?;
            // A carried page reaches it at its own origin, holding no capability.
            let address = match label.whose() {
                Whose::Carried => format!("{}{}/{lend}", origin(label, host.api_port), &LEND_PATH[1..]),
                Whose::Computer(_) => origin(&lend, host.api_port) + &AS_PATH[1..] + &at.sessions.cap(label, &lend),
            } + "/";
            let mut read = serde_json::json!({ "kind": l.offered.kind, "name": l.offered.name, "lender": l.person, "address": address });
            // A carried page opens a lender's own page by svrngs's `to`, no capability in it.
            if matches!(label.whose(), Whose::Carried) {
                read["to"] = format!("{}{}?lender={}&lend={}", origin(label, host.api_port), &TO_PATH[1..], l.key, l.offered.name).into();
            }
            if let Some(words) = &l.offered.asks {
                read["asks"] = words.as_str().into();
                read["ask"] = format!("{}ask?lend={lend}&app={label}", crate::home::address(host.api_port)).into();
                let page = origin(label, host.api_port);
                read["stop"] = format!("{page}{}/{lend}{STOP_SUFFIX}", &READS_PATH[1..]).into();
            }
            Some(read)
        })
        .collect();
    // What the person's yes does not name: no address, enough for the app to
    // say to open it from the home page. A lend they unticked is not said.
    let left = |l: &Lending| named(l).is_some_and(|x| yes.is_some_and(|c| c.left.contains(&x)));
    let new: Vec<serde_json::Value> = (lent.iter())
        .filter(|l| !names(l) && !left(l))
        .map(|l| serde_json::json!({ "kind": l.offered.kind, "name": l.offered.name, "lender": l.person }))
        .collect();
    tracing::debug!(target: "surface", %label, own = said.is_none(), read = read.len(), new = new.len(), unanswered = unanswered.len(),
        "surface: reads — answered a lent page the lends its person's yes names, each at its origin here, and how many more it does not name");
    // A lent page is told each lender by name, as it always was.
    let unanswered: Vec<_> = unanswered.iter().map(|n| &n.person).collect();
    let mut body = serde_json::json!({ "lends": read, "unanswered": unanswered });
    if !new.is_empty() {
        body["new"] = new.into();
    }
    Ok(Json(body).into_response())
}

/// The lend a carried app's page names at [`TO_PATH`]: its lender's key in hex, its name, and `whether`, true when the
/// page asks only whether it opens.
#[derive(Deserialize)]
struct To {
    lender: String,
    lend: String,
    #[serde(default)]
    whether: bool,
}

/// `GET /svrngs-to`: redirects to the lend's plain origin, whose session decides; the URL holds no code. `whether`: 204
/// only. Unlent 404; unsaid `away`.
pub(crate) async fn to(at: &Asking, app: &Label, uri: Uri) -> Handled {
    let unlent = || LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here");
    let Ok(Query(to)) = Query::<To>::try_from_uri(&uri) else {
        return Err(LendRefusal::bad_path("name a lender and a lend"));
    };
    let carried = (at.door.folders.carried().into_iter()).find_map(|l| match l.source {
        Source::Carried(a, g) if Label::carried(a.as_str(), &g) == *app => Some(g),
        _ => None,
    });
    let Some(group) = carried else {
        tracing::debug!(target: "surface", %app, "surface: to refused — not an app a group carries here");
        return Err(LendRefusal::closed("only a carried app opens this"));
    };
    let mut standing = standing_of(&at.host.rail, &group)?;
    let own = standing.get(&at.host.actor).map(|m| m.person.clone());
    let own = own.ok_or_else(unlent)?;
    standing.retain(|key, _| *key == to.lender);
    let groups = [(group.clone(), standing)];
    let (lent, unlisted) = at.lent(&groups, &own, None, false).await?;
    let found = (lent.iter())
        .filter(|l| l.offered.group.is_none() && l.offered.raw.is_none())
        .find(|l| l.key == to.lender && l.offered.name.as_str() == to.lend);
    let origin = found.and_then(|l| at.host.origin(&l.key, &l.offered, l.version));
    let silent = groups[0].1.values().any(|m| unlisted.names(&m.person_key));
    tracing::debug!(target: "surface", %app, group, lender = to.lender, lend = to.lend, found = origin.is_some(), whether = to.whether, silent,
        "surface: to — one lend of the carried app's group, sent on to its plain origin, or told only whether it opens");
    match origin {
        Some(_) if to.whether => Ok(StatusCode::NO_CONTENT.into_response()),
        Some(origin) => Ok(Redirect::to(&origin).into_response()),
        None if silent => Err(crate::origin::away()),
        None => Err(unlent()),
    }
}
