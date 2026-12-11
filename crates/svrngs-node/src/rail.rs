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
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

// rail.rs's refusal body came over with the sync route (u1-3), so there is one.
use crate::folder::carried::{budget_refused, line_spent, Budgeted};
use crate::live::{push_ephemeral, LivePeer};
use crate::node::dialled;
use crate::register::{Member, Standing};
use crate::ring_routes::err;
use crate::{actor_of, Person, RailAct, RailError, RingRail};
use svrngs_core::{Admission, Append};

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
        err(
            StatusCode::BAD_REQUEST,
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
    let refused = |status, kind: &str, why| refused_as(status, namespace, kind, why);
    if !crate::valid_namespace(namespace) {
        tracing::debug!(target: "rails", namespace, "rail: refused a namespace that is not one");
        let why = RailError::BadNamespace(namespace.to_string()).to_string();
        return Err(refused(StatusCode::BAD_REQUEST, "bad_namespace", why));
    }
    let (status, kind, why) = match rail.standing(namespace) {
        Ok(Standing::Members(people) | Standing::Left(people)) => {
            tracing::debug!(target: "rails", namespace, people = people.len(), "rail: the group is held here, left or not, and its register read");
            return Ok(people);
        }
        Ok(Standing::NotHeld) => {
            tracing::debug!(target: "rails", namespace, "rail: refused — this computer holds no such group");
            let why = format!("this computer is in no group {namespace}");
            (StatusCode::NOT_FOUND, "not_held", why)
        }
        Ok(Standing::Older) => {
            tracing::debug!(target: "rails", namespace, "rail: refused — an older svrngs made the group, so nobody stands in it");
            (StatusCode::GONE, "older", RailError::Older.to_string())
        }
        Ok(Standing::NoSeed) => {
            tracing::warn!(target: "rails", namespace, "rail: refused — the group is held with no seed, so nobody can be shown to be in it");
            let why = format!("nobody can be shown to be in {namespace} on this computer");
            (StatusCode::CONFLICT, "no_seed", why)
        }
        Err(e) => {
            tracing::warn!(target: "rails", namespace, error = %e, "rail: refused — the group's register is unreadable");
            return Err(err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
        }
    };
    Err(refused(status, kind, why))
}

/// The people in a group as an app reads them: one row per key with person, hex key, first key, join time and
/// `computer` or `browser`; one shape for all.
pub(crate) fn standing_json(s: &BTreeMap<String, Member>) -> serde_json::Value {
    s.iter()
        .map(|(key, m)| serde_json::json!({ "person": m.person, "key": key, "person_key": m.person_key, "joined": m.joined, "device": m.device }))
        .collect()
}

/// Who is visiting `r`'s group now from the fold's visits (GUESTS §5), and whether `me` hosts each; `None` when the
/// clock can't be read, never nobody.
pub(crate) fn visiting(r: &crate::register::Register, me: &str) -> Option<Vec<serde_json::Value>> {
    let now = crate::door::unix_now()?;
    let live = (r.visits.iter()).filter(|(_, g)| g.live(&r.cut, now));
    let on: Vec<_> = live.map(|(id, g)| { let host = r.members.get(&g.host); serde_json::json!({ "id": id, "guest": g.visit.guest, "host": host.map(|m| &m.person), "host_key": host.map(|m| &m.person_key), "until": g.visit.until, "yours": g.host == me }) }).collect();
    tracing::debug!(target: "rails", visits = r.visits.len(), on = on.len(), "rail: who is visiting now, the fold's visits live at this computer's time");
    Some(on)
}

/// POST /v1/rail/append signs one act; seq, signature, time and id are the door's. Writes only as this computer's
/// person (WHAT_CAN_ACT_AS_YOU.md §4).
pub(crate) async fn append_act(
    rail: &RingRail,
    namespace: &str,
    body: serde_json::Value,
    budget: Option<(&crate::lend::AppName, &str, usize)>,
) -> Response {
    if let Err(refusal) = stamp(rail, namespace, &body) {
        return refusal;
    }
    // Taken as a `Value`, not `Json<RailAct>`, so a refusal is the rail's sentence, not axum's (ARCH §10.6). An app's
    // seal is refused (WHO_KNOWS_WHOM §3).
    let append = match RailAct::from_json(body) {
        Ok(act) => Append { act },
        Err(e) => return err(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()),
    };
    let done = match budget {
        Some((app, key, n)) => rail.commit_said(namespace, &Budgeted(append, app, key, n)),
        None => rail.commit_said(namespace, &append).map(|d| d.map_err(Ok)),
    };
    if let (Ok(Err(Err(wait))), Some((app, ..))) = (&done, budget) {
        return budget_refused(app.as_str(), *wait);
    }
    match done {
        Ok(Err(_)) => {
            tracing::debug!(target: "rails", namespace, "rail: refused — the register's acts and a seal are not an app's to write");
            refused(
                namespace,
                "not_an_app_act",
                "an app writes records and corrections; admitting, removing, inviting and sealing are not an app's".into(),
            )
        }
        Ok(Ok(recorded)) => {
            let op = &recorded.lines()[0];
            // The whole op rides beside the flat fields, so a client speaking the rail's types reads back an
            // `Op<SignedOp>` without re-deriving it (ARCH §10.6).
            let out = serde_json::json!({
                "id": op.id,
                "seq": op.kind.seq,
                "actor": op.actor,
                "ts_unix": op.ts_unix,
                "namespace": namespace,
                "op": op,
            });
            Json(out).into_response()
        }
        Err(RailError::NotInRoster { actor, namespace }) => {
            // `kind` carries the refusal typed, not only as prose: the KV pump's defer-on-not-in-roster must survive
            // the dial without sentence matching (ARCH 9).
            tracing::debug!(target: "rails", namespace = %namespace, actor = %actor, "rail: refused — this computer's key does not stand in the group");
            let refusal = serde_json::json!({
                "error": format!(
                    "this computer is not in {namespace}, so nothing it writes would count; \
                     someone in it must let it in"
                ),
                "kind": "not_in_roster",
                "actor": actor,
                "namespace": namespace,
            });
            (StatusCode::UNPROCESSABLE_ENTITY, Json(refusal)).into_response()
        }
        Err(RailError::Rejected(why)) => err(StatusCode::UNPROCESSABLE_ENTITY, why),
        Err(RailError::Paced { retry_after }) => {
            tracing::debug!(target: "rails", namespace, retry_after, "rail: refused — this computer has written its data lines for the hour");
            let who = budget.map_or("This computer", |(app, ..)| app.as_str());
            let words = format!("{who} is writing faster than the group allows, so this computer waits before it writes more. It can write again in {retry_after} seconds.");
            crate::folder::carried::wait_refused(words, retry_after)
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// Whether the body names only this computer's own person, if anyone: a
/// name that is not one is `not_a_name`, and anyone else's `not_yours`.
fn stamp(rail: &RingRail, namespace: &str, body: &serde_json::Value) -> Result<(), Response> {
    let raw = match body.get("on_behalf_of") {
        None | Some(serde_json::Value::Null) => return Ok(()),
        Some(serde_json::Value::String(raw)) => raw,
        Some(other) => {
            tracing::debug!(target: "rails", namespace, named = %other, "rail: refused — on_behalf_of is not text");
            let why = "on_behalf_of names a person, as text".into();
            return Err(refused(namespace, "not_a_name", why));
        }
    };
    let named = Person::parse(raw).map_err(|why| {
        tracing::debug!(target: "rails", namespace, raw, why = %why, "rail: refused — on_behalf_of is not a name");
        refused(namespace, "not_a_name", format!("on_behalf_of is not a name: {why}"))
    })?;
    let read = rail.admission(namespace).ok();
    let me = actor_of(rail.signer());
    let own = (read.as_ref()).and_then(|a| Some(a.membership().person_of(&me)?.1.clone()));
    tracing::debug!(target: "rails", namespace, %named, own = ?own, "rail: a program here writes as this computer's own person, or nobody's");
    match own {
        Some(own) if own == named => Ok(()),
        own => Err(refused(namespace, "not_yours", format!(
            "This computer writes only as {}. Another person's entry is signed on their own phone or computer.",
            own.as_ref().map_or("its own person", Person::as_str)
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
    let read = rail.admission(&group).ok();
    let held =
        (line.kind.grant.as_ref()).is_none_or(|p| svrngs_core::authority::held(p, &line.actor));
    let stands =
        (read.as_ref()).is_some_and(|a| a.membership().standing.contains(line.stands_as()));
    tracing::debug!(target: "rails", group, %id, signer = %line.actor, as_ = line.stands_as(), by = ?by.map(|d| d.actor()), signed, held, stands, "rail: a line a device signed, carried here unchanged, or why not");
    if !(signed && held && stands) {
        let why = format!("This entry was not signed by anyone in {group}.");
        return refused(&group, "not_signed", why);
    }
    // A folder change is sent by the computer holding its bytes (synced.rs `step`); no device carries one here.
    if matches!(line.kind.act, svrngs_core::RailAct::Synced { .. }) {
        tracing::debug!(target: "rails", group, %id, signer = %line.actor, "rail: refused — a folder change, which only its own computer sends");
        let why =
            "A change to a shared folder is sent by the computer that holds its files.".into();
        return refused(&group, "not_carried", why);
    }
    if line.kind.grant.as_ref().is_some_and(|p| p.op.is_none())
        && read.as_ref().is_none_or(|a| !a.membership().counts(&id))
    {
        tracing::debug!(target: "rails", group, %id, signer = %line.actor, "rail: refused — a holder's line naming no approved content, which the group's copy here does not already count");
        return refused(
            &group,
            "not_approved",
            "An app's new entry needs its person's approval of that exact content.".into(),
        );
    }
    if let Some(no) = read.as_ref().and_then(|a| line_spent(a, &line)) {
        return no;
    }
    match rail.ingest_offered(&group, std::slice::from_ref(&line)) {
        Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Ok((_, left)) if left > 0 => {
            tracing::debug!(target: "rails", group, %id, signer = %line.actor, "rail: refused — past its writer's bound here, so it waits");
            let wait = u64::from(svrngs_core::pace::taken_every_secs(rail.bounds()));
            let words = format!("This device is sending faster than {group} allows, so this computer takes its next change in {wait} seconds.");
            return crate::folder::carried::wait_refused(words, wait);
        }
        Ok(_) => {}
    }
    let counted = (rail.admission(&group)).is_ok_and(|a| a.membership().counts(&id));
    Json(serde_json::json!({ "id": id, "counted": counted })).into_response()
}

/// A typed refusal: the sentence, its `kind`, and the group, refused 422.
fn refused(namespace: &str, kind: &str, why: String) -> Response {
    refused_as(StatusCode::UNPROCESSABLE_ENTITY, namespace, kind, why)
}

/// A typed refusal at `status`: the shape every door that refuses a group
/// by `kind` answers.
pub(crate) fn refused_as(status: StatusCode, namespace: &str, kind: &str, why: String) -> Response {
    let said = serde_json::json!({ "error": why, "kind": kind, "namespace": namespace });
    (status, Json(said)).into_response()
}

/// `admission`'s ops as the wire spells them; `None` when they cannot be written out, which each route refuses, never
/// an empty list.
pub(crate) fn ops_json(admission: &Admission) -> Option<serde_json::Value> {
    serde_json::to_value(admission.wire()).ok()
}

/// GET /v1/rail/log: the namespace's admitted acts in one order, each gap's sentence, held count, completeness, and the
/// people standing after them.
pub async fn log(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
) -> Result<Json<serde_json::Value>, Response> {
    let namespace = &namespace_of(&q)?;
    standing_of(&api.rail, namespace)?;
    // ONE read, admitted once: the ops, the gaps and the people all come from
    // the same admission, so no write can land between them.
    let admission = (api.rail.admission(namespace))
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let Some(ops) = ops_json(&admission) else {
        tracing::warn!(target: "rails", namespace, "rail: the log refused — its acts could not be written out");
        return Err(err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the group's acts could not be written out",
        ));
    };
    let gaps: Vec<serde_json::Value> = admission
        .gaps()
        .iter()
        .map(|g| {
            let mut v = serde_json::to_value(g).unwrap_or_default();
            if let Some(obj) = v.as_object_mut() {
                obj.insert("message".into(), serde_json::Value::String(g.to_string()));
            }
            v
        })
        .collect();
    let people = crate::register::members_of(admission.membership());
    Ok(Json(serde_json::json!({
        "namespace": namespace,
        "ops": ops,
        "gaps": gaps,
        "held": admission.held(),
        "complete": admission.is_complete(),
        "people": standing_json(&people),
    })))
}

/// GET /v1/rail/people: the people in the group, each with the key they stand by, from the register (DESIGN §3), so an
/// app needs no second source.
pub async fn people(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
) -> Result<Json<serde_json::Value>, Response> {
    let namespace = namespace_of(&q)?;
    let people = standing_of(&api.rail, &namespace)?;
    Ok(Json(serde_json::json!({
        "namespace": namespace,
        "people": standing_json(&people),
    })))
}

/// POST /v1/rail/append.
pub async fn append(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, Response> {
    let namespace = namespace_of(&q)?;
    standing_of(&api.rail, &namespace)?;
    Ok(append_act(&api.rail, &namespace, body, None).await)
}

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
) -> Result<Response, Response> {
    let namespace = &namespace_of(&q)?;
    if body.len() > LIVE_PAYLOAD_MAX_BYTES {
        tracing::debug!(
            target: "rails",
            namespace,
            bytes = body.len(),
            "rail live: refused an oversize payload"
        );
        return Err(err(
            StatusCode::PAYLOAD_TOO_LARGE,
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
        err(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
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
    Ok(Json(serde_json::json!({
        "bytes": body.len(),
        "peers": peers,
        "delivered": delivered,
    }))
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
pub async fn live_drain(
    State(api): State<RailApi>,
    Query(q): Query<RailQuery>,
) -> Result<Response, Response> {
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
    Ok(Json(serde_json::json!({
        "payloads": payloads,
        "dropped": dropped,
    }))
    .into_response())
}

#[cfg(test)]
mod tests;
