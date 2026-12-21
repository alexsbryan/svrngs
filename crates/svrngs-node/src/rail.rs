// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/rail.rs@e1a43bcd2
//! The ring rail's doors for ring apps (append, log, live, people), mirroring the daemon's `routes_rail` (ARCH §10.6).
//! Loopback is the auth; no grants.

use std::collections::{BTreeMap, HashMap, VecDeque};
#[expect(
    clippy::disallowed_types,
    reason = "the live lane's buffer, this computer's only"
)]
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

// Every refusal of the record's is the app contract's one shape (door.rs `refuse`), its finer word in `refused`.
use crate::door::{refusal, refuse, refuse_with, Kind};
use crate::folder::carried::{line_spent, Handled};
use crate::live::{push_ephemeral, LivePeer};
use crate::node::dialled;
use crate::register::{Member, Standing};
use crate::{actor_of, Person, RailAct, RailError, RingRail};
use eudoxia_community::lend::live;
use svrngs_contract::RecordWord::{self, *};
use svrngs_core::{Admission, Append, Command, VISIT_AHEAD};

/// What the doors read: the journals and the live lane's buffer, filled by [`crate::ring_routes::ring_live`].
/// Journal-change notices are startup's.
#[derive(Clone)]
pub struct RailApi {
    pub rail: Arc<RingRail>,
    pub live: Arc<LiveBuffer>,
    /// The node's dial-by-key transport, the live lane's fan-out rides it
    /// ([`crate::iroh::Fetch`]).
    pub transport: Arc<dyn crate::iroh::Fetch>,
    /// The build's relays, where every group meets beside its own
    /// (`RelayConfig::build`): the fan-out dials a group's whole meeting.
    pub build: Vec<svrngs_core::relay::Url>,
    /// n0's public relays, the emergency tier behind the build's ([`crate::tiers::behind`]): the fan-out dials the
    /// group as the node's own tiers hold it.
    pub emergency: Vec<svrngs_core::relay::Url>,
    /// What the node's endpoint holds now, its tier the one the fan-out dials from ([`crate::tiers::Held`]).
    pub held: tokio::sync::watch::Receiver<crate::tiers::Held>,
}

// ── The doors ────────────────────────────────────────────────

/// Query parameters common to every rail route here. There are no grants on
/// a rails daemon, so the namespace is always the operator's explicit one.
#[derive(Debug, Deserialize)]
pub struct RailQuery {
    #[serde(default)]
    pub namespace: Option<String>,
}

pub(crate) fn namespace_of(q: &RailQuery) -> Result<String, Response> {
    q.namespace.clone().ok_or_else(|| {
        refuse(
            Kind::Path,
            "the namespace must be named explicitly — pass ?namespace=<id>",
        )
    })
}

/// The people in `namespace`, or a typed refusal: `bad_namespace`, `not_held` or `no_seed`, decided before a journal
/// opens so no trace is left (ARCH 9).
pub(crate) fn standing_of(
    rail: &RingRail,
    namespace: &str,
) -> Result<BTreeMap<String, Member>, Response> {
    if !crate::valid_namespace(namespace) {
        tracing::debug!(target: "rails", namespace, "rail: refused a namespace that is not one");
        let why = RailError::BadNamespace(namespace.to_string()).to_string();
        return Err(refused(namespace, BadNamespace, why));
    }
    let (word, why) = match rail.standing(namespace) {
        Ok(Standing::Members(people) | Standing::Left(people)) => {
            tracing::debug!(target: "rails", namespace, people = people.len(), "rail: the group is held here, left or not, and its register read");
            return Ok(people);
        }
        Ok(Standing::NotHeld) => {
            tracing::debug!(target: "rails", namespace, "rail: refused — this computer holds no such group");
            let why = format!("this computer is in no group {namespace}");
            (NotHeld, why)
        }
        Ok(Standing::Older) => {
            tracing::debug!(target: "rails", namespace, "rail: refused — an older svrngs made the group, so nobody stands in it");
            (Older, RailError::Older.to_string())
        }
        Ok(Standing::NoSeed) => {
            tracing::warn!(target: "rails", namespace, "rail: refused — the group is held with no seed, so nobody can be shown to be in it");
            let why = format!("nobody can be shown to be in {namespace} on this computer");
            (NoSeed, why)
        }
        Err(e) => {
            tracing::warn!(target: "rails", namespace, error = %e, "rail: refused — the group's register is unreadable");
            return Err(refuse(Kind::Fault, e.to_string()));
        }
    };
    Err(refused(namespace, word, why))
}

/// The people in a group as an app reads them: one row per key with person, hex key, first key, join time and
/// `computer` or `browser`; one shape for all.
pub(crate) fn standing_json(s: &BTreeMap<String, Member>) -> Value {
    s.iter()
        .map(|(key, m)| svrngs_contract::PeopleRow {
            person: &m.person,
            key,
            person_key: &m.person_key,
            joined: m.joined,
            device: Some(m.device),
        })
        .map(|row| serde_json::to_value(row).expect("names and keys serialize as JSON"))
        .collect()
}

/// Who is visiting `r`'s group now from the fold's visits (GUESTS §5), and whether `me` hosts each; `None` when the
/// clock can't be read, never nobody.
pub(crate) fn visiting(r: &crate::register::Register, me: &str) -> Option<Vec<Value>> {
    let now = crate::door::unix_now()?;
    let live = (r.visits.iter()).filter(|(_, g)| live(g.span(&r.cut), now, VISIT_AHEAD));
    let on = live.map(|(id, g)| {
        let host = r.members.get(&g.host);
        let visit = svrngs_contract::Visit {
            id,
            guest: &g.visit.guest,
            host: host.map(|m| &m.person),
            host_key: host.map(|m| &m.person_key),
            until: g.visit.until,
            yours: g.host == me,
        };
        serde_json::to_value(visit).expect("names and keys serialize as JSON")
    });
    let on: Vec<_> = on.collect();
    tracing::debug!(target: "rails", visits = r.visits.len(), on = on.len(), "rail: who is visiting now, the fold's visits live at this computer's time");
    Some(on)
}

/// Which door asked for an entry. Only a local program supplies a general record body.
pub(crate) enum Purpose<'a> {
    Program(&'a Value),
    Yes(&'a str),
    Stop(&'a str),
}

struct Local<'a> {
    namespace: &'a str,
    actor: String,
    purpose: Purpose<'a>,
}

pub(crate) fn parse(body: &Value) -> Result<RailAct, Response> {
    RailAct::from_json(body.clone()).map_err(|e| refuse(Kind::Path, e.to_string()))
}

impl Command for Local<'_> {
    type Refusal = Response;
    fn decide(&self, read: &Admission) -> Result<Vec<RailAct>, Response> {
        let namespace = self.namespace;
        let act = match self.purpose {
            Purpose::Program(body) => {
                let part = read.write_app(body);
                let theirs = |p: &str| read.runs().brought.contains_key(p);
                tracing::debug!(target: "rails", namespace, ?part, "rail: a program asked to write in this part");
                if body["op"] == "runs" || part.is_some_and(theirs) {
                    return Err(refused(namespace, NotItsPart, NOT_ITS_PART));
                }
                stamp(read, &self.actor, namespace, body)?;
                let act = parse(body)?;
                if read.charged_app(&act).is_some_and(theirs) {
                    return Err(refused(namespace, NotItsPart, NOT_ITS_PART));
                }
                act
            }
            Purpose::Yes(app) => crate::folder::carried::version(read, app)?,
            Purpose::Stop(visit) => {
                let held = &read.membership().visits;
                let hosted = held
                    .iter()
                    .find(|(id, g)| id.to_string() == visit && g.host == self.actor);
                tracing::debug!(target: "home", namespace, visit, hosts = hosted.is_some(), "home: only the host stops a visit");
                let (id, _) =
                    hosted.ok_or_else(|| refuse(Kind::Closed, "you host no such visit here"))?;
                RailAct::Correct {
                    corrects: id.clone(),
                    replacement: None,
                }
            }
        };
        Append { act }.decide(read).map_err(|_| {
            tracing::debug!(target: "rails", namespace, "rail: refused — the register's acts and a seal are not an app's to write");
            refused(namespace, NotAnAppAct, "an app writes records and corrections; admitting, removing, inviting and sealing are not an app's")
        })
    }
}

pub(crate) fn local(rail: &RingRail, namespace: &str, purpose: Purpose<'_>) -> Response {
    let actor = actor_of(rail.signer());
    let command = Local {
        namespace,
        actor,
        purpose,
    };
    one(rail, namespace, "This computer", command)
}

pub(crate) fn one(
    rail: &RingRail,
    namespace: &str,
    who: &str,
    command: impl Command<Refusal = Response>,
) -> Response {
    match rail.commit_said(namespace, &command) {
        Ok(Err(no)) => no,
        Ok(Ok(recorded)) => match recorded.lines() {
            [op] => written(namespace, op),
            _ => refuse(Kind::Fault, "The record returned no unique entry."),
        },
        Err(e) => failed(who, e),
    }
}

fn written(namespace: &str, op: &svrngs_core::Op<svrngs_core::SignedOp>) -> Response {
    // The whole op rides beside the flat fields, so a client speaking the rail's types reads back an
    // `Op<SignedOp>` without re-deriving it (ARCH §10.6).
    let out = svrngs_contract::Written {
        id: &op.id,
        seq: op.kind.seq,
        actor: &op.actor,
        ts_unix: op.ts_unix,
        namespace,
        op,
    };
    Json(out).into_response()
}

pub(crate) fn failed(who: &str, error: RailError) -> Response {
    match error {
        RailError::NotInRoster { actor, namespace } => {
            // `kind` carries the refusal typed, not only as prose: the KV pump's defer-on-not-in-roster must survive
            // the dial without sentence matching (ARCH 9).
            tracing::debug!(target: "rails", namespace = %namespace, actor = %actor, "rail: refused — this computer's key does not stand in the group");
            let why = format!("this computer is not in {namespace}, so nothing it writes would count; someone in it must let it in");
            let mut said = refusal(NotInRoster.kind(), why);
            (said.refused, said.actor) = (Some(NotInRoster.as_str()), Some(actor));
            said.namespace = Some(namespace);
            refuse_with(said)
        }
        RailError::Rejected(why) => refuse(Kind::Path, why),
        RailError::Paced { retry_after } => {
            tracing::debug!(target: "rails", who, retry_after, "rail: refused — this computer has written its data lines for the hour");
            let words = format!("{who} is writing faster than the group allows, so this computer waits before it writes more. It can write again in {retry_after} seconds.");
            crate::folder::carried::wait_refused(words, retry_after)
        }
        e => refuse(Kind::Fault, e.to_string()),
    }
}

/// Whether the body names only this computer's own person, if anyone: a
/// name that is not one is `not_a_name`, and anyone else's `not_yours`.
fn stamp(read: &Admission, me: &str, namespace: &str, body: &Value) -> Result<(), Response> {
    let Some(name) = body.get("on_behalf_of").filter(|n| !n.is_null()) else {
        return Ok(());
    };
    let raw = name.as_str().ok_or_else(|| {
        tracing::debug!(target: "rails", namespace, named = %name, "rail: refused — on_behalf_of is not text");
        refused(namespace, NotAName, "on_behalf_of names a person, as text")
    })?;
    let named = Person::parse(raw).map_err(|why| {
        tracing::debug!(target: "rails", namespace, raw, why = %why, "rail: refused — on_behalf_of is not a name");
        refused(namespace, NotAName, format!("on_behalf_of is not a name: {why}"))
    })?;
    let own = read.membership().person_of(me).map(|(_, p)| p);
    tracing::debug!(target: "rails", namespace, %named, own = ?own, "rail: a program here writes as this computer's own person, or nobody's");
    match own {
        Some(own) if own == &named => Ok(()),
        own => Err(refused(namespace, NotYours, format!(
            "This computer writes only as {}. Another person's entry is signed on their own phone or computer.",
            own.map_or("its own person", Person::as_str)
        ))),
    }
}

/// Where a device's own line is carried ([`carry`]), on the members' and
/// the holders' protocols, and asked by [`crate::origin`]'s holder write.
pub(crate) const CARRY_ROUTE: &str = "/carry";

/// `POST /carry`: a device-signed line carried unchanged into this copy, writing none of its own; refused in words if
/// unverified or standing nowhere.
pub(crate) async fn carry(
    State(at): State<crate::node::Asking>,
    by: Option<axum::Extension<crate::iroh::Dialer>>,
    Json((group, line)): Json<(String, svrngs_core::Op<svrngs_core::SignedOp>)>,
) -> Response {
    use svrngs_core::RingVerifier;
    let rail = &at.host.rail;
    let id = svrngs_core::derive_id(&line, &group);
    let signed =
        id == line.id && svrngs_core::Ed25519Verifier.verify(&line.actor, &id, &line.kind.sig);
    let held =
        (line.kind.grant.as_ref()).is_none_or(|p| svrngs_core::authority::held(p, &line.actor));
    let allowed = |read: &svrngs_core::Admission, known: bool| {
        let stands = read.membership().standing.contains(line.stands_as());
        tracing::debug!(target: "rails", group, %id, signer = %line.actor, as_ = line.stands_as(), by = ?by.map(|d| d.actor()), signed, held, stands, "rail: a line a device signed, carried here unchanged, or why not");
        if !(signed && held && stands) {
            let why = format!("This entry was not signed by anyone in {group}.");
            return Err(refused(&group, NotSigned, why));
        }
        // A folder change is sent by the computer holding its bytes (synced.rs `step`); no device carries one here.
        if matches!(line.kind.act, svrngs_core::RailAct::Synced { .. }) {
            tracing::debug!(target: "rails", group, %id, signer = %line.actor, "rail: refused — a folder change, which only its own computer sends");
            let why = "A change to a shared folder is sent by the computer that holds its files.";
            return Err(refused(&group, NotCarried, why));
        }
        if line.kind.grant.as_ref().is_some_and(|p| p.op.is_none())
            && !read.membership().counts(&id)
        {
            tracing::debug!(target: "rails", group, %id, signer = %line.actor, "rail: refused — a holder's line naming no approved content, which the group's copy here does not already count");
            let why = "An app's new entry needs its person's approval of that exact content.";
            return Err(refused(&group, NotApproved, why));
        }
        if !known {
            if let Some(no) = line_spent(read, &line) {
                return Err(no);
            }
        }
        Ok(())
    };
    match rail.carry(&group, &line, allowed) {
        Ok(Ok(counted)) => {
            Json(serde_json::json!({ "id": id, "counted": counted })).into_response()
        }
        Ok(Err(no)) => no,
        Err(e) => refuse(Kind::Fault, e.to_string()),
    }
}

/// The record's refusal of something in `namespace`: `word`, its finer word, under its `Kind`, at that word's status.
pub(crate) fn refused(namespace: &str, word: RecordWord, why: impl Into<String>) -> Response {
    let mut said = refusal(word.kind(), why);
    (said.refused, said.namespace) = (Some(word.as_str()), Some(namespace.into()));
    refuse_with(said)
}

/// GET /v1/rail/log: the namespace's admitted acts in one order, each gap's sentence, held count, completeness, and the
/// people standing after them.
pub async fn log(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
) -> Result<Json<impl serde::Serialize>, Response> {
    let namespace = &namespace_of(&q)?;
    standing_of(&api.rail, namespace)?;
    // ONE read, admitted once: the ops, the gaps and the people all come from
    // the same admission, so no write can land between them.
    let admission =
        (api.rail.admission(namespace)).map_err(|e| refuse(Kind::Fault, e.to_string()))?;
    let Ok(ops) = serde_json::to_value(admission.wire()) else {
        tracing::warn!(target: "rails", namespace, "rail: the log refused — its acts could not be written out");
        return Err(refuse(
            Kind::Fault,
            "the group's acts could not be written out",
        ));
    };
    let gaps: Vec<Value> = admission
        .gaps()
        .iter()
        .map(|g| {
            let mut v = serde_json::to_value(g).unwrap_or_default();
            if let Some(obj) = v.as_object_mut() {
                obj.insert("message".into(), Value::String(g.to_string()));
            }
            v
        })
        .collect();
    let people = crate::register::members_of(admission.membership());
    Ok(Json(svrngs_contract::Log {
        namespace: namespace.clone(),
        ops,
        gaps,
        held: admission.held(),
        complete: admission.is_complete(),
        people: standing_json(&people),
    }))
}

/// GET /v1/rail/people: the people in the group, each with the key they stand by, from the register (DESIGN §3), so an
/// app needs no second source.
pub async fn people(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
) -> Result<Json<impl serde::Serialize>, Response> {
    let namespace = namespace_of(&q)?;
    let people = standing_of(&api.rail, &namespace)?;
    Ok(Json(svrngs_contract::People {
        namespace,
        people: standing_json(&people),
    }))
}

/// POST /v1/rail/append.
pub async fn append(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
    Json(body): Json<Value>,
) -> Handled {
    let namespace = namespace_of(&q)?;
    standing_of(&api.rail, &namespace)?;
    Ok(local(&api.rail, &namespace, Purpose::Program(&body)))
}

/// Why a program's act is refused as [`NotItsPart`]: what a folder app keeps is its page's and its person's to write.
const NOT_ITS_PART: &str = "a program writes in no folder app's part of the record: write there through the app's own page, and say yes to an app's files on your home page";

// ── The live lane ────────────────────────────────────────────

/// How many payloads one namespace's buffer holds before evicting the oldest; bounded, since an untrusted local process
/// can fill it.
const LIVE_BUFFER_CAPACITY: usize = 256;

/// The largest live payload in wire bytes, the daemon's cap; read only by the push door, so what this daemon accepts is
/// exactly what it keeps.
pub(crate) const LIVE_PAYLOAD_MAX_BYTES: usize = 4096;

/// One arrived payload and its sender: the dialer's acceptor-verified key and their person's first key (ON_AIR §4.3),
/// so payloads need no signing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Live {
    pub payload: String,
    pub key: String,
    pub person_key: String,
}

/// The arrived-payload buffer: bounded, in memory, and the only place a
/// live payload ever sits. Keyed by namespace, the way append and log are.
#[derive(Debug, Default)]
pub struct LiveBuffer {
    #[expect(
        clippy::disallowed_types,
        reason = "the live lane's buffer, this computer's only"
    )]
    inner: Mutex<HashMap<String, LiveBufferInner>>,
}

#[derive(Debug, Default)]
struct LiveBufferInner {
    payloads: VecDeque<Live>,
    /// Payloads evicted because the buffer was full, since the last drain.
    /// Eviction is a real loss and it is REPORTED, never silent.
    dropped: usize,
}

impl LiveBuffer {
    /// Take one arrived payload for `namespace`. Evicts that namespace's
    /// oldest when full.
    pub fn push(&self, namespace: &str, payload: Live) {
        let mut buffers = (self.inner.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        let inner = buffers.entry(namespace.to_string()).or_default();
        if inner.payloads.len() == LIVE_BUFFER_CAPACITY {
            inner.payloads.pop_front();
            inner.dropped += 1;
            tracing::warn!(
                target: "rails",
                namespace,
                capacity = LIVE_BUFFER_CAPACITY,
                dropped = inner.dropped,
                "rail live: buffer full, evicted the oldest payload — nobody \
                 is draining GET /v1/rail/live fast enough"
            );
        }
        inner.payloads.push_back(payload);
    }

    /// Empty `namespace`'s buffer, returning what was in it and how many
    /// were lost. Every other namespace's buffer is untouched.
    pub(crate) fn drain(&self, namespace: &str) -> (Vec<Live>, usize) {
        let mut buffers = (self.inner.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        match buffers.remove(namespace) {
            Some(inner) => (inner.payloads.into(), inner.dropped),
            None => (Vec::new(), 0),
        }
    }
}

/// POST /v1/rail/live: fans one ephemeral payload out to the group's keys, writing nothing; `delivered` counts takers,
/// so half up never reads as all.
pub async fn live_push(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
    body: axum::body::Bytes,
) -> Handled {
    let namespace = &namespace_of(&q)?;
    if body.len() > LIVE_PAYLOAD_MAX_BYTES {
        tracing::debug!(
            target: "rails",
            namespace,
            bytes = body.len(),
            "rail live: refused an oversize payload"
        );
        return Err(refuse(
            Kind::Path,
            format!(
                "live payload is {} bytes; the lane carries at most {} — \
                 send presence, not state",
                body.len(),
                LIVE_PAYLOAD_MAX_BYTES
            ),
        ));
    }
    let payload = std::str::from_utf8(&body).map_err(|e| {
        tracing::debug!(target: "rails", namespace, error = %e, "rail live: refused a non-UTF-8 payload");
        refuse(Kind::Path, format!(
                "live payload is not UTF-8 ({e}) — the lane carries text \
                 (base64 your bytes, as a rail act does)"
            ),
        )
    })?;
    let standing = standing_of(&api.rail, namespace)?;
    let meeting = crate::group::meeting(&api.rail, namespace, &api.build, &api.emergency);
    let at = (&meeting, api.held.borrow().tier);
    let peers = live_peers(&actor_of(api.rail.signer()), namespace, &standing, at);
    let peers = push_ephemeral(&*api.transport, peers, namespace, payload).await;
    let delivered = peers.iter().filter(|p| p.delivered).count();
    tracing::debug!(
        target: "rails",
        namespace,
        bytes = body.len(),
        peers = peers.len(),
        delivered,
        "rail live: fanned out one payload"
    );
    Ok(Json(svrngs_contract::LiveSent {
        bytes: body.len(),
        peers,
        delivered,
    })
    .into_response())
}

/// The peers a live payload is offered to: the keys the round dials ([`crate::node::dialled`]), so no browser's (u4-1)
/// or non-iroh key gets it.
fn live_peers(
    this: &str,
    namespace: &str,
    standing: &BTreeMap<String, Member>,
    meeting: (&svrngs_core::relay::Meeting, svrngs_core::relay::Tier),
) -> Vec<LivePeer> {
    let mut peers = Vec::new();
    let relay = |a: &str| standing.get(a)?.relay.as_ref();
    for (actor, person, contact) in dialled(this, namespace, standing, meeting, relay) {
        tracing::debug!(target: "rails", namespace, actor, %person, "rail live: a person stands in the group, to offer the payload");
        peers.push(LivePeer {
            node: actor.clone(),
            name: Some(person.to_string()),
            contact,
        });
    }
    peers
}

/// GET /v1/rail/live — drain the caller's namespace since the last call,
/// each payload with its sender ([`Live`]): `{payload, key, person_key}`.
pub async fn live_drain(State(api): State<RailApi>, Query(q): Query<RailQuery>) -> Handled {
    let namespace = namespace_of(&q)?;
    let (payloads, dropped) = api.live.drain(&namespace);
    if dropped > 0 {
        tracing::warn!(
            target: "rails",
            namespace,
            dropped,
            drained = payloads.len(),
            "rail live: drain reports evicted payloads — the presence map has \
             a hole in it"
        );
    }
    Ok(Json(svrngs_contract::LiveHeard { payloads, dropped }).into_response())
}

#[cfg(test)]
mod tests;
