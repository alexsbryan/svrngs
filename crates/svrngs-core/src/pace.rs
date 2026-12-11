// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inflow bounded per writer: a computer paces its own data lines, and takes each writer's at a rate. When, never
//! whether, a line counts.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::num::NonZeroU32;
use serde::{Deserialize, Serialize};

use crate::command::AHEAD_SECS;
use crate::{Op, SignedOp};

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
    pub data_an_hour: NonZeroU32,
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

/// How long a receiver's bound lets a writer send at once: a day's worth, so a day offline catches up in one exchange.
const BURST_MS: i64 = 24 * HOUR * 1_000;

/// How often a receiver takes a writer's line past its burst: `2 ×` its data lines an hour.
fn taken_every_ms(data_an_hour: NonZeroU32) -> i64 {
    HOUR * 1_000 / (2 * i64::from(data_an_hour.get()))
}

/// [`taken_every_ms`] in whole seconds, at least one: how long a line past a writer's bound waits for the next.
pub fn taken_every_secs(bounds: Bounds) -> u32 {
    u32::try_from((taken_every_ms(bounds.data_an_hour) + 999) / 1_000)
        .unwrap_or(u32::MAX)
        .max(1)
}

/// A receiver's bound on each writer: `2 ×` its data lines an hour, a day's worth at once, by this computer's clock,
/// in memory.
#[derive(Debug, Default)]
pub struct Taking {
    /// Each writer's bucket as the time, in ms, it is full again (GCRA's theoretical arrival time).
    full_at: BTreeMap<String, i64>,
    /// Writers whose last offer here was taken only in part.
    late: BTreeSet<String>,
}

impl Taking {
    /// Of `fresh`, each writer's lowest seqs its bucket allows at `now_ms`; the rest dropped unread, so none skips a
    /// seq.
    pub fn take<'a>(
        &mut self,
        fresh: Vec<&'a Op<SignedOp>>,
        now_ms: i64,
        data_an_hour: NonZeroU32,
    ) -> Vec<&'a Op<SignedOp>> {
        let every = taken_every_ms(data_an_hour);
        let mut by_writer: BTreeMap<&str, Vec<&'a Op<SignedOp>>> = BTreeMap::new();
        for op in fresh {
            by_writer.entry(op.actor.as_str()).or_default().push(op);
        }
        let mut taken = Vec::new();
        for (writer, mut lines) in by_writer {
            lines.sort_by(|a, b| (a.kind.seq, &a.id).cmp(&(b.kind.seq, &b.id)));
            let full_at = self
                .full_at
                .get(writer)
                .map_or(now_ms, |at| (*at).max(now_ms));
            let may = (now_ms + BURST_MS - full_at) / every;
            let took = lines.len().min(usize::try_from(may).unwrap_or(0));
            let spent = every.saturating_mul(i64::try_from(took).unwrap_or(i64::MAX));
            self.full_at
                .insert(writer.to_string(), full_at.saturating_add(spent));
            let late = took < lines.len();
            tracing::debug!(target: "rails", writer = %crate::actor_prefix(writer), offered = lines.len(), took, late, "taking: a writer's lowest seqs, as many as its bucket here allows; the rest waits for a later offer");
            match late {
                true => self.late.insert(writer.to_string()),
                false => self.late.remove(writer),
            };
            taken.extend(lines.into_iter().take(took));
        }
        taken
    }

    /// Writers whose last offer here was taken only in part: their lines arrive late.
    pub fn late(&self) -> &BTreeSet<String> {
        &self.late
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
