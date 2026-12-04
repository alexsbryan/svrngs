// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-peer-wire/src/lib.rs@e1a43bcd2
//! The daemon-to-daemon wire types no existing leaf can host.
//!
//! Both ends of an internal exchange must spell the body the same way or the
//! round-trip 422s, and the two speakers live in different crates: the
//! receiving route (in the daemon) and the sending loop (in `sovereign-mesh`).
//! A leaf both may name is the only home that does not make one the other's
//! dependency. Five items live here (domains `dm-daemon-api-edge` (a)):
//!
//! - [`MAX_REQUEST_BODY_BYTES`] — the receiver's `DefaultBodyLimit`, the ONE
//!   decider the sender's payload gauge warns against.
//! - [`RING_SYNC_OPS_BUDGET_BYTES`] — one ring-sync exchange's `ops` budget,
//!   derived from the body limit rather than re-typed.
//! - [`RingSyncRequest`] / [`RingSyncResponse`] — the anti-entropy exchange's
//!   two bodies.
//! - [`LiveEnvelope`] — the live lane's peer body (moved from the daemon's
//!   `routes_rail_live` when cw-rails began serving `/internal/ring/live`).
//!
//! The join and gossip bodies are NOT here: they already live in
//! `commonwealth_core::mesh::wire` and are re-exports at their old paths.

// The FOLD half's vocabulary, not the journal's: the bodies name no type that
// reads a disk, though the module now sits in the crate that does.
use serde::{Deserialize, Serialize};
use svrngs_core::{Digest, Op, Same, SignedOp};

/// The receiver's request-body cap — the ONE decider for "how big may one
/// request be". The mesh-store snapshot POST is rejected by the receiver's body
/// limit, and the sender's payload gauge has to warn against the SAME number
/// rather than a second copy of it (ARCH §10.6 — one decider, one name).
/// `sovereign-mesh::gossip` reads it.
pub const MAX_REQUEST_BODY_BYTES: usize = 8 * 1024 * 1024;

/// The byte budget one exchange's `ops` array may fill, in either direction.
///
/// **ONE decider** (ARCH §10.6): derived from the receiver's body limit and
/// never re-typed, the same shape `MESH_STORE_PAYLOAD_WARN_BYTES` uses at
/// `sovereign-mesh/src/gossip.rs:108`. Half the limit, so the digest, the
/// namespace and the JSON scaffolding around the array have four megabytes of
/// headroom they will never need — and a peer running a build whose limit is
/// lower than ours still has room under it.
///
/// It is a BUDGET, not a cap. `ops_missing_from_within` hands back what fits
/// and says that more remains; the sender repeats the exchange
/// (`sovereign-mesh/src/ring_sync.rs::exchange`) until nothing does. Before
/// this existed the whole selection went in one body, and past
/// ~9,599 ops of the measured fixture the receiver answered 413 at the
/// extractor — so the handler never ran, no gauge fired, and the refused peer
/// reported a complete and empty ring.
pub const RING_SYNC_OPS_BUDGET_BYTES: usize = MAX_REQUEST_BODY_BYTES / 2;

/// The room an app database's call has for its ask beside its sets: what a
/// request holds past one budget of them, derived, never retyped. Every key
/// a group's record binds has an equal share of it (`svrngs_db::Binds`), so
/// no one device fills what every copy's ask may carry and stalls the app's
/// sync at the body limit.
pub const ASK_ROOM_BYTES: usize = MAX_REQUEST_BODY_BYTES - RING_SYNC_OPS_BUDGET_BYTES;

#[derive(Debug, Serialize, Deserialize)]
pub struct RingSyncRequest {
    /// Which ring's journal. Named explicitly because this is peer-to-peer
    /// traffic and carries no grant — the grant scoping in `routes_rail` is
    /// about a deployed APP, which is a different principal from a peer node.
    pub namespace: String,
    /// What the caller holds. Empty means "I hold nothing", which asks for
    /// everything rather than defaulting to nothing.
    #[serde(default)]
    pub digest: Digest,
    /// Ops the caller believes this node lacks. Ingested as-signed.
    #[serde(default)]
    pub ops: Vec<Op<SignedOp>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RingSyncResponse {
    pub namespace: String,
    /// What THIS node holds, so the caller can compute what to send next.
    pub digest: Digest,
    /// Every op this node holds that the caller's digest says it lacks.
    pub ops: Vec<Op<SignedOp>>,
    /// How many of the caller's ops were new here. Zero is the steady state,
    /// not a failure.
    ///
    /// `#[serde(default)]` on the READ side only — this node always writes it.
    /// It preserves exactly the tolerance the sovereign-mesh client carried
    /// before it stopped declaring its own copy of this struct.
    #[serde(default)]
    pub ingested: usize,
}

/// The ask at the top of every chunk of an exchange (`ring_sync.rs`
/// `chunks`): the hash of the verified lines the caller holds. On its own
/// route, so no build reads it as a sync body: `digest` defaults to "I
/// hold nothing" there.
#[derive(Debug, Serialize, Deserialize)]
pub struct RingSameRequest {
    pub namespace: String,
    pub same: Same,
}

/// Its answer: whether this node holds the same. No default: a body
/// without it does not parse, and only a parsed yes ends an exchange.
#[derive(Debug, Serialize, Deserialize)]
pub struct RingSameResponse {
    pub same: bool,
}

/// What one peer posts to another's `/internal/ring/live`: the payload and
/// the namespace the SENDER's grant resolved it under. Built by
/// `push_ephemeral`, read by `routes_internal::ring_live` and by cw-rails'
/// `ring_routes::ring_live`. (svrngs, u3-3: built by
/// [`crate::live::push_ephemeral`], read by [`crate::ring_routes::ring_live`].)
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct LiveEnvelope {
    pub namespace: String,
    pub payload: String,
}
