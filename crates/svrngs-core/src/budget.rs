// SPDX-License-Identifier: AGPL-3.0-or-later
//! An app's write budget per person: GCRA over its entries in the record (DESIGN §3), each person's due time kept
//! with the fold.

use alloc::collections::BTreeMap;
use alloc::string::String;

use crate::{AdmittedOp, OpId, Payload};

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

/// One app's entries as one person, folded as if no stamp were ahead of the clock: the due time and the latest stamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Due {
    due: i64,
    latest: i64,
}

impl Default for Due {
    fn default() -> Self {
        Self {
            due: 0,
            latest: i64::MIN,
        }
    }
}

impl Due {
    fn after(self, ts: i64) -> Self {
        Self {
            due: due_after(self.due, ts, (i64::MAX, WRITES_AN_HOUR)),
            latest: self.latest.max(ts),
        }
    }
}

/// Each app's entries per person, by app and the person's first key; kept with the fold, so a write reads no record.
pub(crate) type Dues = BTreeMap<(String, String), Due>;

/// The app an act's own entry is of: its kind's part before the first `/`.
fn app_of(op: &AdmittedOp) -> Option<&str> {
    op.payload
        .as_ref()
        .map(Payload::app)
        .filter(|app| !app.is_empty())
}

/// Every app's entries per person in `ops`, stamps past `now` as now: acts of the app's own part, or voiding one.
fn folded(ops: &[AdmittedOp], now: i64) -> Dues {
    let apps: BTreeMap<&OpId, &str> = ops
        .iter()
        .filter_map(|o| Some((&o.id, app_of(o)?)))
        .collect();
    let mut dues = Dues::new();
    for op in ops {
        let Some(first) = &op.person_key else {
            continue;
        };
        let voids = op.corrects.as_ref().and_then(|id| apps.get(id).copied());
        let own = app_of(op);
        let others = voids.filter(|v| Some(*v) != own);
        for app in own.into_iter().chain(others) {
            let due = dues.entry((app.into(), first.clone())).or_default();
            *due = due.after(op.ts_unix.min(now));
        }
    }
    dues
}

/// [`folded`] with no clock: what a fold keeps.
pub(crate) fn dues(ops: &[AdmittedOp]) -> Dues {
    folded(ops, i64::MAX)
}

/// `dues` with `ops[at]`, which voids nothing, newly placed: one step when it is its app's and person's latest, else
/// that pair folded again.
pub(crate) fn extend(dues: &mut Dues, ops: &[AdmittedOp], at: usize) {
    let op = &ops[at];
    let (Some(app), Some(first)) = (app_of(op), &op.person_key) else {
        return;
    };
    let key = (String::from(app), first.clone());
    let due = dues.entry(key.clone()).or_default();
    if op.ts_unix >= due.latest {
        *due = due.after(op.ts_unix);
        return;
    }
    tracing::debug!(target: "rail:admit", app, person = %first, "budget: an entry timed before this person's latest in its app, so their entries fold again");
    *due = folded(ops, i64::MAX).remove(&key).unwrap_or_default();
}

impl crate::Admission {
    /// Seconds before `more` entries of `app` by `key`'s person fit [`WRITES_AN_HOUR`] at `now`, from the kept due time.
    pub fn writes_wait(&self, app: &str, key: &str, more: usize, now: i64) -> i64 {
        let first = self.membership().person_of(key).map_or(key, |(f, _)| f);
        let at = (now, WRITES_AN_HOUR);
        let key = (String::from(app), String::from(first));
        let kept = self.dues.get(&key).copied().unwrap_or_default();
        let ahead = kept.latest > now;
        let due = match ahead {
            true => folded(self.ops(), now).get(&key).map_or(0, |d| d.due),
            false => kept.due,
        };
        let due = (1..more).fold(due, |due, _| due_after(due, now, at));
        let wait = wait_at(due, at);
        tracing::debug!(target: "rail:admit", app, first, more, ahead, wait, "budget: an app's entries as this person, and the seconds before as many more fit");
        wait
    }

    /// The app whose own part act `id` is of, if it is held.
    pub fn app_of(&self, id: &OpId) -> Option<&str> {
        self.ops().iter().find(|o| &o.id == id).and_then(app_of)
    }
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;
