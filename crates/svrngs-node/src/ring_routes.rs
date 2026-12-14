// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/ring_routes.rs@e1a43bcd2
// `err`: ported from commonwealth-ai commonwealth/crates/commonwealth-rails/src/rail.rs@e1a43bcd2
//! The ring's peer routes (sync, same, live): served only on an iroh stream, each asking the register whether the
//! [`Dialer`]'s key stands (PLAN §4, U1).

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json};

use crate::iroh::Dialer;
use crate::peer_wire::{
    LiveEnvelope, RingSameRequest, RingSameResponse, RingSyncRequest, MAX_REQUEST_BODY_BYTES,
    RING_SYNC_OPS_BUDGET_BYTES,
};
use crate::rail::{Live, LiveBuffer, LIVE_PAYLOAD_MAX_BYTES};
use crate::register::{Member, Standing};
use crate::ring_sync::answer;
use crate::{ops_missing_from_within, Op, RailAct, RingRail, SignedOp};

// rail.rs's refusal body, forked with the route (PLAN §4, U1); each traced, so a refusal its route doesn't trace still
// leaves one (#149).
pub(crate) fn err(status: StatusCode, msg: impl Into<String>) -> Response {
    let msg = msg.into();
    tracing::debug!(target: "rails", %status, msg, "refused");
    (status, Json(serde_json::json!({ "error": msg }))).into_response()
}

/// What the ring routes read: the journals, the live lane's buffer, and the round's nudge, which a push landing its
/// asker's relay wakes.
#[derive(Clone)]
pub struct RingInbound {
    pub rail: Arc<RingRail>,
    pub live: Arc<LiveBuffer>,
    pub wake: Arc<tokio::sync::Notify>,
    /// This computer's app databases, whose sets [`ring_state`] exchanges.
    pub states: Arc<svrngs_db::States>,
}

/// The sync and live routes as a router; the sync route reads up to [`crate::peer_wire::READ_MOST`], so an older
/// build's long line still arrives.
pub fn router(state: RingInbound) -> axum::Router {
    axum::Router::new()
        .route(
            crate::ring_sync::SYNC_ROUTE,
            post(ring_sync).layer(DefaultBodyLimit::max(crate::peer_wire::READ_MOST)),
        )
        .route(crate::ring_sync::SAME_ROUTE, post(ring_same))
        .route("/internal/ring/live", post(ring_live))
        .route(
            crate::ring_sync::STATE_ROUTE,
            post(ring_state).layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES)),
        )
        .with_state(state)
}

/// The asker's key and its register row, to serve it; or why it may not have this namespace. Asked by the sync and live
/// routes, named by `route`.
pub(crate) fn standing_asker(
    rail: &RingRail,
    dialer: Option<Extension<Dialer>>,
    route: &'static str,
    namespace: &str,
) -> Result<(String, Member), String> {
    let Some(Extension(dialer)) = dialer else {
        tracing::warn!(
            target: "rails",
            route,
            namespace,
            "ring: refused — no verified dialer on the request, so it did not \
             come on an iroh stream, and this route is served only there"
        );
        return Err(format!(
            "{namespace} is served to its roster over iroh, and this request did not come on an iroh stream"
        ));
    };
    let asker = dialer.actor();
    // One sentence for every refusal below, so the answer never says whether
    // this node holds the ring; the log says which it was.
    let refusal = format!("{namespace} is not served to {asker} here");
    let standing = rail.standing(namespace);
    if let Some(row) = standing.as_ref().ok().and_then(|s| s.member(&asker)) {
        tracing::debug!(target: "rails", route, namespace, asker, "ring: the asker stands in the ring");
        return Ok((asker, row.clone()));
    }
    match standing {
        Ok(Standing::NotHeld) => {
            tracing::debug!(target: "rails", route, namespace, asker,
                "ring: refused — this node holds no such ring, answered as a stranger is");
        }
        Ok(_) => {
            tracing::debug!(target: "rails", route, namespace, asker,
                "ring: refused — the asker holds no standing in this ring");
        }
        Err(e) => {
            tracing::warn!(target: "rails", route, namespace, asker, error = %e,
                "ring: refused — this ring's register is unreadable, so nobody can be shown to stand in it");
        }
    }
    Err(refusal)
}

/// What a cut is told with (#179, #211): of `ops`, what a computer lacks of `by`'s acts through its last `Remove`, and
/// every `HandOn`, in one budget.
pub fn told_with(mut ops: Vec<Op<SignedOp>>, by: &str, ns: &str) -> Option<Vec<Op<SignedOp>>> {
    let cut = |op: &&Op<SignedOp>| op.actor == by && matches!(op.kind.act, RailAct::Remove { .. });
    let seq = ops.iter().filter(cut).map(|op| op.kind.seq).max()?;
    let keeping = |act: &RailAct| matches!(act, RailAct::HandOn { .. });
    ops.retain(|op| op.actor == by && op.kind.seq <= seq || keeping(&op.kind.act));
    let (none, verify) = (crate::Digest::default(), &crate::Ed25519Verifier);
    let (ops, more) = ops_missing_from_within(&ops, ns, verify, &none, RING_SYNC_OPS_BUDGET_BYTES);
    tracing::debug!(target: "rails", namespace = ns, by, seq, told = ops.len(), more, "ring sync: a cut told with its signer's acts through its highest Remove and the hand-ons lacked, one budget of them");
    Some(ops)
}

/// To an asker not standing in the group, only the `Remove` naming it, with what it covers, so a computer off at its
/// cut reads itself out once it asks.
fn told_cut(rail: &RingRail, req: &RingSyncRequest, asker: Option<&str>) -> Option<Response> {
    let (ns, digest, asker) = (req.namespace.clone(), req.digest.clone(), asker?);
    let lacks = rail.ops_missing_from_within(&ns, &digest, crate::NO_BUDGET);
    let (ops, _) = lacks
        .inspect_err(|e| tracing::warn!(target: "rails", namespace = ns, asker, error = %e, "ring sync: what an asker not standing lacks cannot be read here, so no cut is told it"))
        .ok()?;
    let cut = ops.iter().find(|op| op.kind.act.names() == Some(asker));
    let by = cut.map(|op| op.actor.clone())?;
    let ops = told_with(ops, &by, &ns)?;
    tracing::debug!(target: "rails", namespace = ns, asker, by, told = ops.len(), "ring sync: an asker not standing, told a Remove naming it with what it covers");
    let told = crate::peer_wire::RingSyncResponse {
        namespace: ns,
        digest,
        ops,
        ingested: 0,
    };
    Some(Json(told).into_response())
}

/// `POST /internal/ring/sync` — one anti-entropy exchange for one namespace.
/// The body is raw bytes so the gauge reads the direction with a limit.
pub async fn ring_sync(
    State(state): State<RingInbound>,
    dialer: Option<Extension<Dialer>>,
    body: axum::body::Bytes,
) -> Result<Response, Response> {
    let request_bytes = body.len();
    let req: RingSyncRequest = serde_json::from_slice(&body)
        .map_err(|e| err(StatusCode::BAD_REQUEST, format!("malformed body: {e}")))?;
    let asker = dialer.map(|Extension(d)| d.actor());
    if let Err(refusal) = standing_asker(&state.rail, dialer, "sync", &req.namespace) {
        if let Some(told) = told_cut(&state.rail, &req, asker.as_deref()) {
            return Ok(told);
        }
        return Err(err(StatusCode::FORBIDDEN, refusal));
    }
    let (response, more_for_caller) = answer(state.rail.as_ref(), &req)
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let bytes = serde_json::to_vec(&response)
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tracing::debug!(
        target: "rails",
        namespace = %req.namespace,
        request_bytes,
        offered = req.ops.len(),
        ingested = response.ingested,
        sending = response.ops.len(),
        more_for_caller,
        payload_bytes = bytes.len(),
        "ring sync: exchange"
    );
    // A newcomer says its relay in its join's second exchange, after the redemption's wake; wake the round again so
    // others hear it now, not next interval.
    let own_relay = |op: &&crate::Op<crate::SignedOp>| {
        Some(&op.actor) == asker.as_ref() && matches!(op.kind.act, crate::RailAct::Relay { .. })
    };
    if response.ingested > 0 && req.ops.iter().any(|op| own_relay(&op)) {
        tracing::debug!(target: "rails", namespace = %req.namespace, asker, "ring sync: the asker's own relay landed, so the round is woken");
        state.wake.notify_one();
    }
    if request_bytes >= RING_SYNC_OPS_BUDGET_BYTES {
        tracing::warn!(
            target: "rails",
            namespace = %req.namespace,
            request_bytes,
            budget_bytes = RING_SYNC_OPS_BUDGET_BYTES,
            limit_bytes = crate::peer_wire::READ_MOST,
            "ring sync: a caller filled its whole exchange budget — this ring is \
             carrying more history than one exchange holds"
        );
    }
    Ok((
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        bytes,
    )
        .into_response())
}

/// `POST /internal/ring/same`: whether this node holds the lines the asker's hash names; standing is asked first, so a
/// cut asker learns nothing here.
pub async fn ring_same(
    State(state): State<RingInbound>,
    dialer: Option<Extension<Dialer>>,
    body: axum::body::Bytes,
) -> Result<Response, Response> {
    let req: RingSameRequest = serde_json::from_slice(&body)
        .map_err(|e| err(StatusCode::BAD_REQUEST, format!("malformed body: {e}")))?;
    let (asker, _) = standing_asker(&state.rail, dialer, "same", &req.namespace)
        .map_err(|refusal| err(StatusCode::FORBIDDEN, refusal))?;
    let ours = (state.rail.same(&req.namespace))
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let same = ours == req.same;
    tracing::debug!(target: "rails", namespace = %req.namespace, asker, same, "ring same: whether the asker holds the verified lines held here, answered");
    Ok(Json(RingSameResponse { same }).into_response())
}

/// `POST /internal/ring/state`: one app database's call, only to a standing dialer; opened by plain name on this disk
/// only, else 404 (APP_STATE spike).
pub async fn ring_state(
    State(state): State<RingInbound>,
    dialer: Option<Extension<Dialer>>,
    body: axum::body::Bytes,
) -> Result<Response, Response> {
    let malformed =
        |e: postcard::Error| err(StatusCode::BAD_REQUEST, format!("malformed body: {e}"));
    let refused = |r: svrngs_db::Refused| {
        let word = r.said();
        err(
            StatusCode::from_u16(word.kind().status()).expect("a status"),
            word.as_str(),
        )
    };
    let ((group, app), call): ((svrngs_db::Name, svrngs_db::Name), &[u8]) =
        postcard::take_from_bytes(&body).map_err(malformed)?;
    let (group, app) = (group.as_str(), app.as_str());
    let (asker, _) = standing_asker(&state.rail, dialer, "state", group)
        .map_err(|why| err(StatusCode::FORBIDDEN, why))?;
    // The one database the call names, opened alone, and only one already
    // on this disk: never another of the group's, nor a path the wire names.
    let (g, a) = (group.to_owned(), app.to_owned());
    let db = crate::ring_sync::off(&state.states, move |s| s.open(&g, &a, None)).await;
    let ended = || Err(svrngs_db::Refused::Fault("its task ended".into()));
    let db = db.unwrap_or_else(ended).map_err(refused)?;
    let call: svrngs_db::Call = postcard::from_bytes(call).map_err(malformed)?;
    let (bound, from) = (
        crate::ring_sync::bound(&state.rail, group),
        svrngs_db::Device::parse(&asker),
    );
    let offered = call.sets.len();
    let answer = tokio::task::spawn_blocking(move || {
        db.ingest(&call, &bound, from.as_ref())
            .and(db.missing(&call.ask, RING_SYNC_OPS_BUDGET_BYTES))
    });
    let answer = (answer.await).unwrap_or_else(|e| Err(svrngs_db::Refused::Fault(e.to_string())));
    tracing::debug!(target: "rails", group, app, asker, offered, refused = ?answer.as_ref().err(), "ring state: a member's call taken and answered, or refused, its words said here alone");
    Ok(postcard::to_allocvec(&answer.map_err(refused)?)
        .expect("a call is written in memory")
        .into_response())
}

/// `POST /internal/ring/live`: buffers a peer's payload; oversize is refused against the push door's cap, then a
/// non-standing dialer or unheld group.
pub async fn ring_live(
    State(state): State<RingInbound>,
    dialer: Option<Extension<Dialer>>,
    body: axum::body::Bytes,
) -> Result<Response, Response> {
    let LiveEnvelope { namespace, payload } = serde_json::from_slice(&body).map_err(|e| {
        tracing::warn!(target: "rails", error = %e, "ring live: refused a malformed envelope");
        err(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("live envelope is not {{\"namespace\", \"payload\"}} JSON ({e})"),
        )
    })?;
    if payload.len() > LIVE_PAYLOAD_MAX_BYTES {
        tracing::warn!(target: "rails", namespace, bytes = payload.len(),
            max = LIVE_PAYLOAD_MAX_BYTES, "ring live: refused an oversize payload");
        return Err(err(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!(
                "live payload is {} bytes; this lane carries at most {}",
                payload.len(),
                LIVE_PAYLOAD_MAX_BYTES
            ),
        ));
    }
    // The dialer must stand in the group its envelope names; its key and person's first key are kept with the payload
    // so a drain says who spoke.
    let (key, member) = standing_asker(&state.rail, dialer, "live", &namespace)
        .map_err(|refusal| err(StatusCode::FORBIDDEN, refusal))?;
    let bytes = payload.len();
    let live = Live {
        payload,
        key,
        person_key: member.person_key,
    };
    tracing::debug!(target: "rails", namespace, bytes, live.key, live.person_key, "ring live: buffered, with its sender");
    state.live.push(&namespace, live);
    Ok(Json(serde_json::json!({ "buffered": bytes })).into_response())
}

#[cfg(test)]
mod tests;
