// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/payload.rs@e1a43bcd2
//! [`Payload`]: an app's opaque bytes, canonical by construction (sorted keys, no floats), so signatures survive serde
//! features; meaning is the app's.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// The largest canonical payload carried: past 64 KiB an act is a file, and every op replicates to every peer forever
/// and is re-read on every fold.
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// One app-authored act, canonical and opaque. [`Payload::new`] refuses what has no stable canonical form;
/// deserialising applies the same rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Payload(Value);

/// Why a payload cannot go on the rail. Every variant renders as a sentence
/// naming the fix, because this text reaches an app author as a 422 body.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    #[error(
        "a rail payload must be a JSON object — the rail carries acts, and an \
         act needs a name for what it is (try `{{\"kind\": \"...\"}}`)"
    )]
    NotAnObject,
    #[error(
        "a rail payload may not contain the fractional number {0} — two nodes \
         must derive identical bytes from it and JSON does not promise that \
         for fractions. Pick a unit and use a whole number (cents, grams, \
         milliseconds)"
    )]
    Fractional(String),
    #[error(
        "this payload is {0} bytes and the rail carries at most 65536 — a \
         journal line is an act, not a file, and every peer in the ring keeps \
         a copy of it forever"
    )]
    TooLarge(usize),
}

impl Payload {
    pub(crate) fn part(&self) -> Option<&str> {
        let app = self.app();
        (!app.is_empty()).then_some(app)
    }

    /// The app the act belongs to: its `kind`'s part before the first `/`,
    /// as the carried route names it; `""` for a kind of no app's.
    pub fn app(&self) -> &str {
        Self::parts(&self.0).map_or("", |(app, _)| app)
    }

    pub(crate) fn parts(payload: &Value) -> Option<(&str, &str)> {
        payload.get("kind")?.as_str()?.split_once('/')
    }

    /// Canonicalize and check one app-authored value.
    pub fn new(value: Value) -> Result<Self, PayloadError> {
        if !value.is_object() {
            return Err(PayloadError::NotAnObject);
        }
        let canonical = canonicalize(value)?;
        let bytes = serde_json::to_string(&canonical).map_or(0, |s| s.len());
        if bytes > MAX_PAYLOAD_BYTES {
            return Err(PayloadError::TooLarge(bytes));
        }
        Ok(Self(canonical))
    }
}

/// Rebuild `value` in its one canonical spelling: objects keyed in sorted
/// order, recursively. Array order is data and is left alone.
fn canonicalize(value: Value) -> Result<Value, PayloadError> {
    Ok(match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.cmp(b));
            // Inserted sorted so an IndexMap-backed `Map` (`preserve_order`, on here) iterates as a BTreeMap one does;
            // that equivalence is the point (module docs).
            let out = entries
                .into_iter()
                .map(|(k, v)| canonicalize(v).map(|v| (k, v)));
            Value::Object(out.collect::<Result<_, _>>()?)
        }
        // An array collects into `Value::Array`, its order kept.
        Value::Array(items) => items
            .into_iter()
            .map(canonicalize)
            .collect::<Result<_, _>>()?,
        Value::Number(n) if n.is_f64() => return Err(PayloadError::Fractional(n.to_string())),
        other => other,
    })
}

/// Deserialising canonicalizes too: a correct peer's line always verifies; one that can't be is a
/// [`MalformedLine`](crate::RailGap::MalformedLine).
impl<'de> Deserialize<'de> for Payload {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        Payload::new(value).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
#[path = "payload_tests.rs"]
mod tests;
