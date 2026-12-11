// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inflow, bounded per writer (A_RECORD_FOR_YEARS §3): a computer paces its own data lines, and how fast each writer's
//! lines are taken. Flow control, never law: it changes when a line goes, never whether it counts.

use alloc::collections::BTreeMap;
use serde::{Deserialize, Serialize};

use crate::command::AHEAD_SECS;

/// A writer's own data lines an hour, at most (A_RECORD_FOR_YEARS §9 item 2, provisional): an honest person never
/// meets it.
pub const DATA_AN_HOUR: u32 = 600;

/// An hour in seconds, the window every bound here counts over.
pub const HOUR: i64 = 3_600;

/// The bounds a computer keeps, each the design's recommendation unless its own `bounds.json` says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bounds {
    /// This computer's own data lines an hour ([`DATA_AN_HOUR`]); never none, so a writer always may write again.
    pub data_an_hour: core::num::NonZeroU32,
    /// Seconds a folder's path, once taken, waits before its next change goes (FOLDERS_FROM_ANYWHERE §8 choice 5).
    pub path_window_secs: u32,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            data_an_hour: core::num::NonZeroU32::new(DATA_AN_HOUR)
                .unwrap_or(core::num::NonZeroU32::MIN),
            path_window_secs: 60,
        }
    }
}

/// One writer's data lines by their stamps, the newest hour (and [`AHEAD_SECS`] more) kept: what [`Self::paced`]
/// reads, in time bounded by an hour's lines, never by history.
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
