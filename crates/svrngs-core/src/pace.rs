// SPDX-License-Identifier: AGPL-3.0-or-later
//! A computer paces its own data lines at commit: when, never whether, a line counts.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::num::NonZeroU32;

use crate::command::AHEAD_SECS;

/// A writer's own data lines an hour, at most (DESIGN §6, provisional): an honest person never
/// meets it.
pub const DATA_AN_HOUR: u32 = 600;

/// An hour in seconds, the window every bound here counts over.
pub const HOUR: i64 = 3_600;

/// The bounds a computer keeps, each the design's recommendation unless its own `bounds.json` says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// This computer's own data lines an hour ([`DATA_AN_HOUR`]); never none, so a writer always may write again.
    pub data_an_hour: NonZeroU32,
    /// Seconds a folder's path, once taken, waits before its next change goes (DESIGN §3, item 7).
    pub path_window_secs: u32,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            data_an_hour: NonZeroU32::new(DATA_AN_HOUR).unwrap_or(NonZeroU32::MIN),
            path_window_secs: 60,
        }
    }
}

/// A field of a bounds file not read, why, and the design's value used instead: said at start, never defaulted unsaid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub field: String,
    pub why: String,
    pub used: String,
}

impl Bounds {
    /// The bounds `file` names, each field read alone: one that does not read keeps the design's, and is in the list.
    pub fn read(file: &serde_json::Value) -> (Self, Vec<Unread>) {
        let (mut bounds, design) = (Self::default(), Self::default());
        let unread = |field: &str, why: String, used: String| Unread {
            field: field.to_string(),
            why,
            used,
        };
        let Some(fields) = file.as_object() else {
            return (
                bounds,
                alloc::vec![unread(
                    "(the file)",
                    "not a JSON object".into(),
                    "the design's bounds".into()
                )],
            );
        };
        let mut said = Vec::new();
        for (field, value) in fields {
            let why = |e: serde_json::Error| alloc::format!("{value}: {e}");
            let read = match field.as_str() {
                "data_an_hour" => serde_json::from_value(value.clone())
                    .map(|n| bounds.data_an_hour = n)
                    .map_err(|e| (why(e), design.data_an_hour.to_string())),
                "path_window_secs" => serde_json::from_value(value.clone())
                    .map(|n| bounds.path_window_secs = n)
                    .map_err(|e| (why(e), design.path_window_secs.to_string())),
                _ => Err(("no bound of that name".into(), "nothing".into())),
            };
            if let Err((why, used)) = read {
                tracing::debug!(target: "node", field, why, used, "bounds: a field not read; the design's value holds");
                said.push(unread(field, why, used));
            }
        }
        (bounds, said)
    }
}

/// One writer's data lines by stamp, the newest hour (and [`AHEAD_SECS`]) kept, so [`Self::paced`] costs an hour's
/// lines.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Recent(BTreeMap<i64, u32>);

impl Recent {
    /// A data line stamped `ts`, counted; stamps over an hour before the newest dropped.
    pub fn add(&mut self, ts: i64) {
        *self.0.entry(ts).or_default() += 1;
        let newest = self.0.keys().next_back().copied().unwrap_or(ts);
        self.0 = self.0.split_off(&newest.saturating_sub(HOUR + AHEAD_SECS));
    }

    /// Seconds until this writer may write a data line at `now`, holding `an_hour` an hour; `None` when it may now.
    pub fn paced(&self, now: i64, an_hour: u32) -> Option<u64> {
        let within = || self.0.range(now.saturating_sub(HOUR) + 1..);
        let mut over = within().map(|(_, n)| u64::from(*n)).sum::<u64>();
        if over < u64::from(an_hour) {
            return None;
        }
        // The stamp whose hour ending leaves room for one more line.
        let mut at = now;
        for (ts, n) in within() {
            (over, at) = (over - u64::from(*n), *ts);
            if over < u64::from(an_hour) {
                break;
            }
        }
        let wait = at.saturating_add(HOUR).saturating_sub(now).max(1);
        tracing::debug!(target: "rail:door", now, an_hour, wait, "pace: this writer's data lines this hour reach its bound; it waits");
        Some(wait.unsigned_abs())
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
