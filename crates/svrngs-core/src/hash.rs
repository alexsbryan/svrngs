// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai kernel-types/src/hash.rs@e1a43bcd2
//! [`ContentHash`]: identity from essence (ARCH §7.5), one decider (§10.6). Always BLAKE3-256 hex; SHA-256 content is
//! rehashed, never converted.

use alloc::format;
use alloc::string::String;
use core::fmt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The BLAKE3-256 digest of content, its identity (ARCH §7.5). Serializes as 64 lowercase hex, so stored `content_hash
/// TEXT` rows need no migration.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Hash content. **The** implementation: every content-hash site should reach this, not `blake3` directly, so the
    /// encoding cannot diverge again.
    pub fn of(content: &[u8]) -> Self {
        ContentHash(*blake3::hash(content).as_bytes())
    }

    /// Adopt a digest computed elsewhere. Named `from_bytes` rather than
    /// `new` so a reader sees that no hashing happened here and asks where it
    /// did.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        ContentHash(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Full 64-character lowercase hex — the canonical wire and storage form.
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// Parse the canonical form: `None` unless exactly 64 hex characters. A truncated `short()` is refused, never
    /// zero-extended (principle 6).
    pub fn from_hex(s: &str) -> Option<Self> {
        hex::decode(s.trim()).ok()?.try_into().ok().map(ContentHash)
    }

    /// The 16-character prefix (64 bits; safe under 10M items per corpus by the birthday bound): a display and
    /// bucketing key, never identity; never parsed.
    pub fn short(&self) -> String {
        hex::encode(&self.0[..8])
    }
}

impl fmt::Debug for ContentHash {
    /// Truncated for humans; [`to_hex`](ContentHash::to_hex) is the full value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({})", self.short())
    }
}

impl Serialize for ContentHash {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        ContentHash::from_hex(&s).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "expected 64 hex characters (BLAKE3-256), got {s:?}"
            ))
        })
    }
}

#[cfg(test)]
#[path = "hash_tests.rs"]
mod tests;
