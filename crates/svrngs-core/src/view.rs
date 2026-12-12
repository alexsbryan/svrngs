// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/view.rs@e1a43bcd2
//! The [`View`] commitment, a bounded proof of which ops a node holds (ARCH §10.6). The definition is the wire
//! contract; golden vectors pin it.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::hash::ContentHash;
use crate::op::{Op, OpId};
use serde::{Deserialize, Serialize};

use crate::SignedOp;

/// One actor's commitment to the run `[from, mark]` and `head`, the fold of all held in it; equal heads over equal runs
/// mean equal held sets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub from: u64,
    pub mark: u64,
    pub head: String,
}

impl View {
    /// Fold the ops held for `actor` in `[from, mark]`: a pure function of the set given, so equal sets fold equal
    /// whoever computes it.
    pub fn of<'a>(
        actor: &str,
        from: u64,
        mark: u64,
        ops: impl IntoIterator<Item = (&'a OpId, &'a Op<SignedOp>)>,
    ) -> Self {
        let pairs: Vec<(u64, String)> = ops
            .into_iter()
            .filter(|(_, op)| op.actor == actor && op.kind.seq >= from && op.kind.seq <= mark)
            .map(|(id, op)| (op.kind.seq, id.to_string()))
            .collect();
        Self::fold_pairs(actor, from, mark, &pairs)
    }

    /// The head after `h` with `id` at `seq`: one step of [`Self::fold_pairs`].
    pub(crate) fn step(h: ContentHash, seq: u64, id: &str) -> ContentHash {
        let seq = [&b"\0"[..], &seq.to_be_bytes(), b"\0"].concat();
        ContentHash::of(&[&h.as_bytes()[..], &seq[..], id.as_bytes()].concat())
    }

    /// The fold over `(seq, derived-id)` pairs, the formula `fixtures/view_golden.json` pins: per-seq ids sorted and
    /// deduped, pairs outside the run ignored.
    pub fn fold_pairs(actor: &str, from: u64, mark: u64, pairs: &[(u64, String)]) -> Self {
        let mut by_seq: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
        for (seq, id) in pairs.iter().filter(|(seq, _)| (from..=mark).contains(seq)) {
            by_seq.entry(*seq).or_default().insert(id.clone());
        }
        let mut h = ContentHash::of(&[crate::sig::VIEW_DOMAIN, b"\0", actor.as_bytes()].concat());
        for (seq, ids) in &by_seq {
            for id in ids {
                h = Self::step(h, *seq, id);
            }
        }
        View {
            from,
            mark,
            head: h.to_hex(),
        }
    }
}

/// The sync digest, `{actor → View}`, versioned (ARCH §18.3): v1 (marks only) is refused by name, and an unknown `v` is
/// refused naming the number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digest(BTreeMap<String, View>);

/// The one digest envelope this build speaks.
pub const DIGEST_V: u32 = 2;

impl Digest {
    pub fn get(&self, actor: &str) -> Option<&View> {
        self.0.get(actor)
    }
}

impl From<BTreeMap<String, View>> for Digest {
    fn from(entries: BTreeMap<String, View>) -> Self {
        Self(entries)
    }
}

impl Serialize for Digest {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("v", &DIGEST_V)?;
        map.serialize_entry("entries", &self.0)?;
        map.end()
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let raw = serde_json::Value::deserialize(deserializer)?;
        match raw.get("v") {
            Some(v) if v.as_u64() == Some(u64::from(DIGEST_V)) => {
                let entries = raw
                    .get("entries")
                    .cloned()
                    .ok_or_else(|| D::Error::custom("digest v2 carries no `entries`"))?;
                serde_json::from_value(entries).map(Digest).map_err(D::Error::custom)
            }
            Some(v) => Err(D::Error::custom(format!(
                "digest v{} is not spoken here (this node speaks v{DIGEST_V})",
                v.as_u64().map_or_else(|| v.to_string(), |n| n.to_string())
            ))),
            None if raw.as_object().is_some_and(|o| {
                !o.is_empty() && o.values().all(serde_json::Value::is_u64)
            }) =>
            {
                Err(D::Error::custom(
                    "digest v1 (marks-only) is refused: it cannot prove content — both ends must speak v2",
                ))
            }
            None => Err(D::Error::custom("unrecognised digest envelope")),
        }
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
