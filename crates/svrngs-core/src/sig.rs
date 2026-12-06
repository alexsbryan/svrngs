// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/sig.rs@e1a43bcd2
//! What a ring op is signed over: its id, the whole BLAKE3 of domain, namespace, actor, seq, prev, time and body, each
//! length-prefixed (U2; DESIGN §6).

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

use crate::hash::ContentHash;
use crate::op::{Op, OpId};
use crate::SignedOp;

// Every domain svrngs signs or hashes under lives here; `sig_tests.rs` holds that none begins another and no other core
// file spells one.

/// The act signature's domain, distinct from dial-info, the join proof and upstream's field-signing
/// `cwth-ring-op-binding:`; no signature is valid twice.
pub(crate) const RING_OP_DOMAIN: &[u8] = b"svrngs-act-id-binding:";

/// Domain separator for the id's hash, so an act id is never the hash of
/// anything else the record hashes (a view head, a payload).
const ACT_ID_DOMAIN: &[u8] = b"svrngs/act/v1\0";

/// Domain of the link key's signature over a request ([`crate::joining`]), never valid as an act's signature or a
/// consent, nor either as it.
pub(crate) const REQUEST_DOMAIN: &[u8] = b"svrngs-redeem-request:";

/// Domain separator for the link key's signature over an ask.
pub(crate) const ASK_DOMAIN: &[u8] = b"svrngs-redeem-ask:";

/// Domain separator for a lend name's hash in its label ([`crate::pass`]).
pub(crate) const LABEL_DOMAIN: &[u8] = b"svrngs-lend-label:";

/// Domain separator for a person's signature over a pass, so it is never
/// valid as an act's, a link's or a consent.
pub(crate) const PASS_DOMAIN: &[u8] = b"svrngs-pass:";

/// Domain separator for what a computer's key signs for an app
/// ([`crate::app`]): bytes the app chose, never an act's, a link's, a
/// pass's or a consent.
pub(crate) const APP_DOMAIN: &[u8] = b"svrngs-app:";
/// Domain of a device's signature over an app database change set ([`crate::set`]): never an act's, an app's bytes, a
/// pass or a consent.
pub(crate) const SET_DOMAIN: &[u8] = b"svrngs-db-set:";
/// Domain separator for a computer's signature over the write it prepared
/// for a phone to sign ([`crate::set::prepared`]): never a set's.
pub(crate) const PREPARED_DOMAIN: &[u8] = b"svrngs/db-prepared/v1\0";
/// Domain of a database's site hash, from its device key and nonce ([`crate::set::site`]), so a site never equals any
/// other svrngs hash.
pub(crate) const SITE_DOMAIN: &[u8] = b"svrngs/db-site/v1\0";
/// Domain separator for the hash of the `schema.sql` a set was written
/// under ([`crate::set::schema`]).
pub(crate) const SCHEMA_DOMAIN: &[u8] = b"svrngs/db-schema/v1\0";
/// Domain of a redemption's co-signature (U2), so the admitted key's consent is never valid as an act's signature, nor
/// one as the other.
pub(crate) const SOURCE_REDEMPTION_DOMAIN: &[u8] = b"svrngs-source-redemption-binding:";
/// Domain separator for a guest's consent to its host ([`visit_consent_message`]).
pub(crate) const VISIT_CONSENT_DOMAIN: &[u8] = b"svrngs-visit-consent:";

/// Domain of a group id's hash ([`crate::seed`]), so an id never equals another svrngs hash (acts use `svrngs/act/v1`).
/// Old groups' ids still name dirs.
pub(crate) const GROUP_ID_DOMAIN: &[u8] = b"svrngs/group/v1\0";
pub(crate) const SOURCE_GROUP_ID_DOMAIN: &[u8] = b"svrngs/group/sources-v1\0";

/// Domain separation and definition version for a view's fold
/// ([`crate::view`]). A second definition gets a second label; old heads
/// stay meaningful.
pub(crate) const VIEW_DOMAIN: &[u8] = b"cwth/view/1";

/// Domain separation for the hash of a copy's verified holdings
/// ([`crate::DigestFold::same`]), so it is never a view's head or an act's id.
pub(crate) const SAME_DOMAIN: &[u8] = b"svrngs/same/v1\0";

/// A node public key's hex, 64 lowercase characters, as a ring op names its signer: `Op::actor` is a String, cheaper
/// than a second wire form.
pub fn actor_of(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

/// Append `bytes` to `msg` behind its `u32` big-endian length: the ONE
/// framing every signed message here uses, so no field's end is ambiguous.
pub fn field(msg: &mut Vec<u8>, bytes: &[u8]) {
    msg.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    msg.extend_from_slice(bytes);
}

/// An act's id: whole BLAKE3 of `DOMAIN || ns || actor || seq || prev || ts || body`, length-prefixed so no field
/// bleeds; `prev` as a git parent.
pub fn act_id(
    namespace: &str,
    actor: &str,
    seq: u64,
    prev: Option<&OpId>,
    ts_unix: i64,
    body_json: &str,
) -> OpId {
    let mut input = Vec::with_capacity(ACT_ID_DOMAIN.len() + body_json.len() + 160);
    input.extend_from_slice(ACT_ID_DOMAIN);
    field(&mut input, namespace.as_bytes());
    field(&mut input, actor.as_bytes());
    input.extend_from_slice(&seq.to_be_bytes());
    match prev {
        None => input.push(0),
        Some(p) => {
            input.push(1);
            input.extend_from_slice(p.as_bytes());
        }
    }
    input.extend_from_slice(&ts_unix.to_be_bytes());
    field(&mut input, body_json.as_bytes());
    OpId::from_hash(ContentHash::of(&input))
}

/// The id `op`'s content derives in `namespace`, ignoring its line's `id` (ARCH §7.5): the one reading of identity, so
/// a rewritten id passes nowhere.
pub fn derive_id(op: &Op<SignedOp>, namespace: &str) -> OpId {
    content_id(namespace, &op.actor, op.ts_unix, &op.kind)
}

// Authoring and verification share one signed-field projection; the native
// golden vectors hold its bytes.
fn content_id(namespace: &str, actor: &str, ts_unix: i64, kind: &SignedOp) -> OpId {
    act_id(
        namespace,
        actor,
        kind.seq,
        kind.prev.as_ref(),
        ts_unix,
        &crate::body_json(
            &kind.act,
            kind.on_behalf_of.as_deref(),
            kind.view.as_ref(),
            kind.grant.as_ref(),
        ),
    )
}

/// The bytes signed and verified for one act: `DOMAIN || id`.
pub fn ring_op_message(id: &OpId) -> Vec<u8> {
    [RING_OP_DOMAIN, id.as_bytes().as_slice()].concat()
}

/// A redeeming Admit's key signs namespace, Invite id, person, key and device: a consent can't move group, link or
/// name; the joiner names its device.
pub fn source_redemption_message(
    namespace: &str,
    invite: &OpId,
    person: &crate::Person,
    key: &str,
    device: crate::Device,
) -> Vec<u8> {
    let mut bytes = SOURCE_REDEMPTION_DOMAIN.to_vec();
    field(&mut bytes, namespace.as_bytes());
    bytes.extend(
        serde_json::to_vec(&(invite, person, key, device))
            .expect("native joining choice serialises"),
    );
    bytes
}

/// What a visit's fresh `key` signs to be `host`'s guest: `DOMAIN || host || key`, length-prefixed; a Visit counts only
/// with it. Names no group or end.
pub fn visit_consent_message(host: &str, key: &str) -> Vec<u8> {
    let mut bytes = VISIT_CONSENT_DOMAIN.to_vec();
    field(&mut bytes, host.as_bytes());
    field(&mut bytes, key.as_bytes());
    bytes
}

/// Hex Ed25519 signature over `msg`: the one place a signature is made and spelled, as [`verify_hex`] is the one place
/// one is read.
pub fn sign_message(key: &SigningKey, msg: &[u8]) -> String {
    hex::encode(key.sign(msg).to_bytes())
}

/// Sign one act's id: hex 64-byte Ed25519, as the join proof and dial-info signatures are carried (serde has no `[u8;
/// 64]` impl).
pub fn sign_ring_op(key: &SigningKey, id: &OpId) -> String {
    sign_message(key, &ring_op_message(id))
}

/// Sign one act with `signer` as actor: derive its id, sign it, build the line. The one place an act is made, so signed
/// bytes have one definition.
#[allow(clippy::too_many_arguments)]
pub fn sign_act(
    signer: &SigningKey,
    namespace: &str,
    ts_unix: i64,
    seq: u64,
    prev: Option<OpId>,
    act: crate::RailAct,
    on_behalf_of: Option<&str>,
    view: Option<crate::Digest>,
    grant: Option<crate::pass::Pass>,
) -> Op<SignedOp> {
    let kind = SignedOp {
        seq,
        prev,
        sig: String::new(),
        act,
        on_behalf_of: on_behalf_of.map(str::to_string),
        view,
        grant,
    };
    let mut op = unsigned_act(actor_of(signer), namespace, ts_unix, kind);
    op.kind.sig = sign_ring_op(signer, &op.id);
    op
}

/// [`sign_act`]'s line unsigned, for a key that signs apart: a phone's holder, which no script holds (DESIGN §3), signs
/// [`ring_op_message`] of its id.
pub fn unsigned_act(actor: String, namespace: &str, ts_unix: i64, kind: SignedOp) -> Op<SignedOp> {
    Op {
        id: content_id(namespace, &actor, ts_unix, &kind),
        ts_unix,
        actor,
        kind,
    }
}

/// Verify an act's signature over `id` under its `actor` key; `false` on malformed input. Private beside the seam;
/// proves nothing without the roster.
pub(crate) fn verify_ring_op(actor: &str, id: &OpId, sig_hex: &str) -> bool {
    verify_hex(actor, &ring_op_message(id), sig_hex)
}

/// Verify `sig_hex` over `msg` under hex key `signer`: the one place hex keys and signatures are parsed; `false` on
/// malformed input, never a panic.
pub fn verify_hex(signer: &str, msg: &[u8], sig_hex: &str) -> bool {
    let parsed = || {
        let key: [u8; 32] = hex::decode(signer).ok()?.try_into().ok()?;
        let sig: [u8; 64] = hex::decode(sig_hex).ok()?.try_into().ok()?;
        let key = VerifyingKey::from_bytes(&key).ok()?;
        Some(key.verify(msg, &Signature::from_bytes(&sig)).is_ok())
    };
    parsed().unwrap_or(false)
}

#[cfg(test)]
#[path = "sig_tests.rs"]
mod tests;
