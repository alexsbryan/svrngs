// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a line's signer may do as a person (capability-signed; DESIGN §1). Holder scope is read through Eudoxia;
//! membership decides if the issuer stands.

use alloc::format;
use serde_json::Value;

/// Why a holder may not: the community profile's (EUDOXIA_JUDGE §3, R1).
pub use crate::authority::Why;

/// What a person reads for [`Why`]. The profile gives a closed reason; the
/// words are svrngs's.
pub fn words(why: &Why) -> &'static str {
    match why {
        Why::Unapproved => "its person did not approve this exact entry",
        Why::Unsigned => "its pass is not signed by the person it names",
        Why::NotTheHolder => "its pass is another key's",
        Why::Lapsed => "its pass had lapsed",
        Why::OtherKind => "an app writes only its own part of the record",
        Why::Decides => "an app decides nothing for its person",
        Why::Unheld => "what it corrects is not held here yet",
    }
}

/// The content a per-entry grant binds, before that grant is attached.
pub fn bare_id(line: &crate::Op<crate::SignedOp>, group: &str) -> crate::OpId {
    let mut bare = line.clone();
    bare.kind.grant = None;
    crate::derive_id(&bare, group)
}

impl crate::Op<crate::SignedOp> {
    /// The key whose standing this line counts under: its signer's, or for a holder, its pass's signer's. Read only of
    /// lines admission kept.
    pub fn stands_as(&self) -> &str {
        self.kind.grant.as_ref().map_or(&self.actor, |p| &p.person)
    }
}

/// The act an app `kind`'s page asks for (`{op}` or `{corrects, op}`; null `op` voids), kind under `<kind>/`; None with
/// no `op` kind (DESIGN §3).
pub fn app_act(kind: &str, body: &[u8]) -> Option<Value> {
    entry(kind, &serde_json::from_slice(body).ok()?)
}

/// A service answer or Give supplies the same entry already decoded.
pub fn entry(kind: &str, body: &Value) -> Option<Value> {
    let mut op = body.get("op")?.clone();
    if let Some(fields) = op.as_object_mut() {
        let own = fields.get("kind")?.as_str()?;
        fields.insert("kind".into(), format!("{kind}/{own}").into());
    }
    Some(match body.get("corrects") {
        None => serde_json::json!({ "op": "record", "payload": op }),
        Some(id) => serde_json::json!({ "op": "correct", "corrects": id, "replacement": op }),
    })
}
