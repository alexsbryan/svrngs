// SPDX-License-Identifier: AGPL-3.0-or-later
//! When a shared folder's changes go (A_RECORD_FOR_YEARS §3; FOLDERS_FROM_ANYWHERE §8 choice 5): decided with the
//! clock passed in, so a later move into the core takes it whole. The disk is the queue.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use svrngs_core::SyncPath;

/// Why a folder's changes wait now, as its row on the home page says it (AGENTS 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub(crate) enum Waits {
    /// A path changes often, so its changes go once each `every` seconds.
    Often { every: u64 },
    /// This computer has written its data lines for the hour: the folder's changes go as one at `at` (Unix seconds).
    Paced { at: i64 },
}

/// When each path last went and which wait, and until when the whole folder waits: never a change's bytes.
#[derive(Debug)]
pub(super) struct Pace {
    window: Duration,
    went: BTreeMap<SyncPath, Instant>,
    waiting: BTreeMap<SyncPath, Instant>,
    whole: Option<Instant>,
}

impl Pace {
    pub(super) fn new(window: Duration) -> Self {
        let (went, waiting, whole) = Default::default();
        Self {
            window,
            went,
            waiting,
            whole,
        }
    }

    /// Whether `path`'s change goes at `now`, else when it may: a path's first at once, one within the window of its
    /// last at the window's end, none while the writer is paced.
    pub(super) fn goes(&mut self, path: &SyncPath, now: Instant) -> bool {
        let after = self.went.get(path).map(|at| *at + self.window);
        let due = [after, self.whole]
            .into_iter()
            .flatten()
            .max()
            .filter(|due| *due > now);
        tracing::debug!(target: "folder", path = %path, ?due, "pace: a change goes now, or waits until its path's window or the writer's hour allows");
        match due {
            Some(due) => drop(self.waiting.insert(path.clone(), due)),
            None => drop(self.waiting.remove(path)),
        }
        due.is_none()
    }

    /// `paths` went as one act at `now`; a path past its window is forgotten.
    pub(super) fn went<'a>(&mut self, paths: impl Iterator<Item = &'a SyncPath>, now: Instant) {
        self.went.retain(|_, at| *at + self.window > now);
        self.went.extend(paths.map(|p| (p.clone(), now)));
        self.whole = self.whole.filter(|until| *until > now);
    }

    /// The writer paced until `until`: `paths`, and every change after them, wait until then and go as one.
    pub(super) fn paced<'a>(&mut self, paths: impl Iterator<Item = &'a SyncPath>, until: Instant) {
        self.whole = Some(until);
        self.waiting.extend(paths.map(|p| (p.clone(), until)));
    }

    /// Why the folder's changes wait at `now`, said as of `unix`, the same moment's Unix seconds; none when none waits.
    pub(super) fn waits(&self, now: Instant, unix: i64) -> Option<Waits> {
        let paced = self.whole.filter(|until| *until > now);
        let at = |until: Instant| unix.saturating_add_unsigned((until - now).as_secs());
        let often = Waits::Often {
            every: self.window.as_secs(),
        };
        paced
            .map(|until| Waits::Paced { at: at(until) })
            .or((!self.waiting.is_empty()).then_some(often))
    }

    /// When the loop wakes for a change that waits.
    pub(super) fn due(&self) -> Option<Instant> {
        self.waiting.values().min().copied()
    }

    /// The paths that wait, each looked at again now and waiting anew if it still must.
    pub(super) fn take_waiting(&mut self) -> Vec<SyncPath> {
        std::mem::take(&mut self.waiting).into_keys().collect()
    }
}

#[cfg(test)]
#[path = "pacing_tests.rs"]
mod tests;
