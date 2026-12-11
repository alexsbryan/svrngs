// SPDX-License-Identifier: AGPL-3.0-or-later
//! An app's write budget per person: GCRA over its entries in the record (DESIGN §3), arithmetic only.

/// Entries an app may write per person at once, and per hour: this number's one home. Ten times the fastest on record;
/// members keep each for good (G1).
pub const WRITES_AN_HOUR: i64 = 200;

/// Seconds before an entry after `stamps` is in budget at `now`. Token-written entries pass no budget; an empty budget
/// floors, so imports don't block.
pub fn wait_after(stamps: impl Iterator<Item = i64>, now: i64) -> i64 {
    let at = (now, WRITES_AN_HOUR);
    wait_at(stamps.fold(0, |due, ts| due_after(due, ts, at)), at)
}

/// GCRA's due time after `due` and an entry at `ts`, refilling `per_hour`; a future stamp counts as now, and an empty
/// budget floors ([`wait_after`]).
pub fn due_after(due: i64, ts: i64, (now, per_hour): (i64, i64)) -> i64 {
    let (each, ts) = (3600 / per_hour, ts.min(now));
    (due.max(ts) + each).min(ts + per_hour * each)
}

/// The seconds before an entry whose due time is `due` is in budget at `now`.
pub fn wait_at(due: i64, (now, per_hour): (i64, i64)) -> i64 {
    (due - now - (per_hour - 1) * (3600 / per_hour)).max(0)
}
