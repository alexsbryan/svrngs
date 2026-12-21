// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai sovereign/crates/sovereign-peer-wire/src/lib.rs@e1a43bcd2
//! Daemon-to-daemon wire types both ends must spell alike or the round-trip 422s; a leaf both name so neither depends
//! on the other.

// The FOLD half's vocabulary, not the journal's: the bodies name no type that
// reads a disk, though the module now sits in the crate that does.
use serde::{Deserialize, Serialize};
use svrngs_core::{Digest, Op, Same, SignedOp};

/// The receiver's request-body cap: the one decider of request size, which the sender's payload gauge warns against too
/// (ARCH §10.6).
pub const MAX_REQUEST_BODY_BYTES: usize = 8 * 1024 * 1024;

/// One exchange's `ops` byte budget, half the body limit (ARCH §10.6): a budget, not a cap; the sender repeats until
/// nothing remains, avoiding a 413.
pub const RING_SYNC_OPS_BUDGET_BYTES: usize = MAX_REQUEST_BODY_BYTES / 2;

/// The most a sync body or a member's answer is read to: past the 8 MiB every release took, so a line an older build
/// wrote longer still arrives.
pub const READ_MOST: usize = 64 * 1024 * 1024;

// Each line this build writes fits one exchange's budget, so every build, old ones too, takes it in a body.
const _: () = assert!(svrngs_core::LINE_MOST <= RING_SYNC_OPS_BUDGET_BYTES);

/// The room an app database's call has for its ask beside its sets, derived, never retyped; each bound key shares it
/// equally (`svrngs_db::Binds`).
pub const ASK_ROOM_BYTES: usize = MAX_REQUEST_BODY_BYTES - RING_SYNC_OPS_BUDGET_BYTES;

#[derive(Debug, Serialize, Deserialize)]
pub struct RingSyncRequest {
    /// Which ring's journal; named explicitly since peer traffic carries no grant (`routes_rail`'s grant scoping is for
    /// a deployed app, another principal).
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
    /// How many of the caller's ops were new here; zero is the steady state. `#[serde(default)]` on read only, keeping
    /// old sovereign-mesh clients' tolerance.
    #[serde(default)]
    pub ingested: usize,
}

/// The ask atop each chunk of an exchange: the hash of the caller's verified lines. On its own route, as a sync body's
/// `digest` defaults to holding none.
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

/// What one peer posts to another's `/internal/ring/live`: the payload and the namespace the sender's grant resolved it
/// under.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct LiveEnvelope {
    pub namespace: String,
    pub payload: String,
}
