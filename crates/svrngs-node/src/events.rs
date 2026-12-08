// SPDX-License-Identifier: AGPL-3.0-or-later
//! This computer's log of its lends, one JSON line each in [`FILE`], so why a lend stopped opening can be told later.
//! Best effort: never fails a write.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::door::LendRefusal;
use crate::lend::{Hold, LendName};

/// The newest events, and the file before it: the one home of their paths.
pub const FILE: &str = "events.jsonl";
const OLD: &str = "events.1.jsonl";
/// What every writer locks before opening [`FILE`]: never renamed, so a writer never appends to a file made [`OLD`]
/// while it waited.
const LOCK: &str = "events.lock";

/// How large [`FILE`] grows before it becomes [`OLD`], the one before it
/// dropped: two files of this at most, some thousands of events each.
pub(crate) const MOST: u64 = 1 << 20;

/// What is kept (AGENTS 9).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    /// The node started, and which svrngs, so two on one computer are told
    /// apart; the data directory is the one this file is in.
    Start(Svrngs),
    /// A lend's declaration written: by which code (`file:line:col` via `#[track_caller]`), which svrngs, and what
    /// became of its approval.
    LendWritten {
        lend: LendName,
        code: String,
        #[serde(flatten)]
        svrngs: Svrngs,
        approved: Change,
    },
    /// A lend taken back and which svrngs: no code is named, since `#[track_caller]` does not carry through an async
    /// fn.
    LendWithdrawn {
        lend: LendName,
        #[serde(flatten)]
        svrngs: Svrngs,
    },
    /// What the door decides for a lend of this computer's own, as it changes.
    Verdict { lend: LendName, state: Opens },
    /// What a lend's page answered a person's `GET /`, as it changes: the approval it said 503 under, else none.
    Page { lend: LendName, state: Under },
    /// What a friend's lend, asked by its label, answered this computer, as it changes: the friend's name and computer
    /// key, the lend's name and label.
    Borrowed {
        lender: Option<String>,
        key: String,
        lend: Option<LendName>,
        label: String,
        state: Got,
    },
}

/// The approval a lend's page said 503 under ([`Event::Page`]); none once it answers otherwise.
pub type Under = Option<crate::lend::Approved>;

/// Which svrngs did it: its release, as `svrngs version` says it, its
/// process, and the program file it runs from, `null` where that can't be
/// read.
#[derive(Debug, Clone, Serialize)]
pub struct Svrngs {
    pub version: String,
    pub pid: u32,
    pub exe: Option<String>,
}

impl Svrngs {
    /// This process's.
    pub fn here() -> Self {
        let exe = std::env::current_exe().ok();
        Self {
            version: crate::api::build(),
            pid: std::process::id(),
            exe: exe.map(|e| e.display().to_string()),
        }
    }
}

/// What became of a lend's approval in a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    Added,
    Kept,
    /// Approved again, to what answers on its port now.
    Changed,
    Dropped,
    Absent,
}

impl Change {
    pub(crate) fn of<T: PartialEq>(had: Option<&T>, now: Option<&T>) -> Self {
        match (had, now) {
            (None, None) => Self::Absent,
            (None, Some(_)) => Self::Added,
            (Some(_), None) => Self::Dropped,
            (Some(a), Some(b)) if a == b => Self::Kept,
            (Some(_), Some(_)) => Self::Changed,
        }
    }
}

/// What the door decides for a lend of its own: carried, held and why, or
/// nothing there to carry to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    Open,
    Held(Hold),
    Away,
}

/// What a friend's lend answered: opened, refused with its kind, or its computer not reached. Why it was held, that
/// computer keeps.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Got {
    Opened,
    Refused(LendRefusal),
    Unreached,
}

/// An event as a line holds it: its Unix time, `null` where this
/// computer's clock reads before 1970, never a time made up.
#[derive(Serialize)]
struct Kept<'a> {
    at: Option<i64>,
    #[serde(flatten)]
    event: &'a Event,
}

/// `event` kept in `dir`; [`FILE`] made [`OLD`] past [`MOST`]. Each writer holds [`LOCK`] to open, measure and write,
/// so none writes to an [`OLD`].
pub fn keep(dir: &Path, event: &Event) {
    let at = crate::door::unix_now();
    written(dir, &Kept { at, event });
}

fn written(dir: &Path, kept: &Kept) {
    let event = kept.event;
    let line = serde_json::to_string(kept).expect("an event is plain data") + "\n";
    let opened = |name| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(name))
    };
    let kept = opened(LOCK).and_then(|lock| {
        lock.lock()?;
        let file = opened(FILE)?;
        let full = file.metadata()?.len() + line.len() as u64 > MOST;
        if full {
            std::fs::rename(dir.join(FILE), dir.join(OLD))?;
        }
        tracing::debug!(target: "events", full, ?event, "events: kept, the file before it dropped when this one was full");
        let mut to = if full { opened(FILE)? } else { file };
        to.write_all(line.as_bytes())
    });
    if let Err(e) = kept {
        tracing::warn!(target: "events", dir = %dir.display(), error = %e, ?event, "events: not kept — the file can't be written");
    }
}

/// The last state kept of each lend, read back at start, so a verdict or borrow is kept once as it changes, never per
/// request; each with its time.
#[derive(Default)]
pub(crate) struct Last(BTreeMap<String, (serde_json::Value, Option<i64>)>);

impl Last {
    pub(crate) fn read(dir: &Path) -> Self {
        let mut last = Self::default();
        for kept in read(dir) {
            last.changed(&kept);
        }
        last
    }

    /// Whether `event` changes its lend's last state, which it becomes;
    /// an event with no state changes nothing.
    fn changed(&mut self, event: &serde_json::Value) -> bool {
        let (Some(state), Some(whose)) = (event.get("state"), whose(event)) else {
            return false;
        };
        let changed = self.0.get(&whose).is_none_or(|(had, _)| had != state);
        if changed {
            self.0.insert(whose, (state.clone(), event["at"].as_i64()));
        }
        changed
    }

    /// `event` kept in `dir` when it changes its lend's last state.
    pub(crate) fn keep(&mut self, dir: &Path, event: Event) {
        let kept = Kept {
            at: crate::door::unix_now(),
            event: &event,
        };
        let changed = self.changed(&serde_json::json!(kept));
        tracing::debug!(target: "events", changed, ?event, "events: a lend's state, kept only where it changed");
        if changed {
            written(dir, &kept);
        }
    }

    /// When the door first judged its own `lend` held as now, by the last verdict kept; may lag, as lends are judged
    /// only when listed or asked.
    pub(crate) fn first_judged_held(&self, lend: &LendName) -> Option<i64> {
        let verdict = serde_json::json!({ "event": "verdict", "lend": lend });
        let (state, at) = self.0.get(&whose(&verdict)?)?;
        tracing::debug!(target: "events", %lend, ?state, at, "events: when the door first judged a lend of its own held as it is, by its last verdict");
        state.get("held").and(*at)
    }

    /// When a person's `GET /` first got the 503 `lend`'s page gave last, if under `approved`, its approval now.
    pub(crate) fn unready(&self, lend: &LendName, approved: &serde_json::Value) -> Option<i64> {
        let page = serde_json::json!({ "event": "page", "lend": lend });
        let (state, at) = self.0.get(&whose(&page)?)?;
        tracing::debug!(target: "events", %lend, ?state, at, "events: a lend's page as it last answered a person's GET /, said not ready only under the approval it has now");
        (*at).filter(|_| !state.is_null() && state == approved)
    }
}

/// Whose state `event` is: its kind, its lender's key, and its lend, a
/// friend's by its label, which its name may be kept without.
fn whose(event: &serde_json::Value) -> Option<String> {
    let lend = event.get("label").unwrap_or(&event["lend"]).as_str()?;
    Some(format!("{} {} {lend}", event["event"], event["key"]))
}

/// What is kept in `dir`, oldest first, a line that is no event passed
/// over and counted at debug: a file not there holds none.
pub(crate) fn read(dir: &Path) -> Vec<serde_json::Value> {
    let (mut kept, mut unread) = (Vec::new(), 0);
    for file in [OLD, FILE] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        for line in text.lines() {
            match serde_json::from_str::<serde_json::Value>(line) {
                Ok(event) if event.is_object() => kept.push(event),
                _ => unread += 1,
            }
        }
    }
    tracing::debug!(target: "events", kept = kept.len(), unread, "events: read back, any line that is no event passed over");
    kept
}

#[cfg(test)]
mod tests;
