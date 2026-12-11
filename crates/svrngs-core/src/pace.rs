// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inflow bounded per writer: a computer paces its own data lines, and takes each writer's at a rate. When, never
//! whether, a line counts.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::num::NonZeroU32;

use crate::command::AHEAD_SECS;
use crate::{Op, SignedOp};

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
            data_an_hour: core::num::NonZeroU32::new(DATA_AN_HOUR)
                .unwrap_or(core::num::NonZeroU32::MIN),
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

/// Charges a writer's lines denser than its bound in claimed time (DESIGN §6). Backdating passes: a hostile member is
/// the keeper's to cut.
#[derive(Debug, Default)]
pub struct Taking {
    /// Each writer's bucket as the time, in ms, it is full again (GCRA's theoretical arrival time).
    full_at: BTreeMap<String, i64>,
    /// Each writer's claimed time as its verified lines held here say it ([`Self::seen`]).
    tails: BTreeMap<String, Tail>,
    /// Writers whose last offer here was taken only in part.
    late: BTreeSet<String>,
}

/// A writer's newest line by seq, `(seq, ts)`, and its lines counted by claimed hour from that line's hour on.
#[derive(Debug, Default, Clone)]
struct Tail {
    top: Option<(u64, i64)>,
    hours: BTreeMap<i64, u32>,
}

impl Tail {
    fn add(&mut self, seq: u64, ts: i64) {
        *self.hours.entry(ts.div_euclid(HOUR)).or_default() += 1;
        if self.top.is_none_or(|(top, _)| seq >= top) {
            self.top = Some((seq, ts));
            // A free line is never stamped before the newest, so no hour before its hour is read again.
            self.hours = self.hours.split_off(&ts.div_euclid(HOUR));
        }
    }

    /// Whether a line at `seq`, stamped `ts`, is denser than `per_hour` in claimed time, or stamped before the newest.
    fn dense(&self, seq: u64, ts: i64, per_hour: u32) -> bool {
        let earlier = self.top.is_some_and(|(top, at)| seq > top && ts < at);
        earlier
            || self
                .hours
                .get(&ts.div_euclid(HOUR))
                .is_some_and(|n| *n >= per_hour)
    }
}

impl Taking {
    /// A verified line held here, read into its writer's claimed time.
    pub fn seen(&mut self, op: &Op<SignedOp>) {
        let tail = self.tails.entry(op.actor.clone()).or_default();
        tail.add(op.kind.seq, op.ts_unix);
    }

    /// Of `fresh`, each writer's lines in seq order while its bucket pays the charged; a charged line not `verified`
    /// is dropped.
    pub fn take<'a>(
        &mut self,
        fresh: Vec<&'a Op<SignedOp>>,
        now_ms: i64,
        data_an_hour: NonZeroU32,
        verified: &dyn Fn(&Op<SignedOp>) -> bool,
    ) -> Vec<&'a Op<SignedOp>> {
        let (every, per_hour) = (
            taken_every_ms(data_an_hour),
            data_an_hour.get().saturating_mul(2),
        );
        let ahead = (now_ms / 1_000).saturating_add(AHEAD_SECS);
        let mut by_writer: BTreeMap<&str, Vec<&'a Op<SignedOp>>> = BTreeMap::new();
        for op in fresh {
            by_writer.entry(op.actor.as_str()).or_default().push(op);
        }
        let mut taken = Vec::new();
        for (writer, mut lines) in by_writer {
            lines.sort_by(|a, b| (a.kind.seq, &a.id).cmp(&(b.kind.seq, &b.id)));
            let offered = lines.len();
            let mut tail = self.tails.get(writer).cloned().unwrap_or_default();
            let mut full_at = self
                .full_at
                .get(writer)
                .map_or(now_ms, |at| (*at).max(now_ms));
            let (mut took, mut charged, mut forged) = (Vec::new(), 0_usize, 0_usize);
            let mut last: Option<&Op<SignedOp>> = None;
            for op in lines {
                let (seq, ts) = (op.kind.seq, op.ts_unix);
                // A second line at a seq is a fork, dense, when the first verified; a seq counts once in its hour.
                let again = last.is_some_and(|l| l.kind.seq == seq);
                let fork = again && last.is_some_and(verified);
                if fork || ts > ahead || tail.dense(seq, ts, per_hour) {
                    if !verified(op) {
                        forged += 1;
                        continue;
                    }
                    if now_ms.saturating_add(BURST_MS).saturating_sub(full_at) < every {
                        break;
                    }
                    (full_at, charged) = (full_at.saturating_add(every), charged + 1);
                }
                if !again {
                    tail.add(seq, ts);
                }
                last = Some(op);
                took.push(op);
            }
            self.full_at.insert(writer.to_string(), full_at);
            let late = took.len() + forged < offered;
            tracing::debug!(target: "rails", writer = %crate::actor_prefix(writer), offered, took = took.len(), charged, forged, late, "taking: a writer's lines in seq order, a dense one only while its bucket allows; the rest waits");
            match late {
                true => self.late.insert(writer.to_string()),
                false => self.late.remove(writer),
            };
            taken.extend(took);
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
