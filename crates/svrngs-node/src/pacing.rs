// SPDX-License-Identifier: AGPL-3.0-or-later
//! When a shared folder's changes go, decided with the clock passed in, so the core could take it whole. The disk is
//! the queue.

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime};

use svrngs_core::SyncPath;

/// How long a path stays as found before its change goes: a file written 1 MiB each 100 ms went part-written at once.
pub(super) const STILL_FOR: Duration = Duration::from_secs(1);

/// A path as a step found it: a file's size and mtime, or none where it is gone.
pub(super) type Found = Option<(u64, Option<SystemTime>)>;

/// Why a folder's changes wait now, as its row on the home page says it (AGENTS 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub(crate) enum Waits {
    /// A path changes often, so its changes go once each `every` seconds.
    Often { every: u64 },
    /// This computer has written its data lines for the hour: the folder's changes go as one at `at` (Unix seconds).
    Paced { at: i64 },
}

/// A changed path not yet gone: as last found, since when, and when this run of writes to it began.
#[derive(Debug)]
struct Seen {
    found: Found,
    since: Instant,
    began: Instant,
}

/// When each path last went, each changed path as found, which wait, and until when the whole folder waits: never a
/// change's bytes.
#[derive(Debug, Default)]
pub(super) struct Pace {
    window: Duration,
    went: BTreeMap<SyncPath, Instant>,
    seen: BTreeMap<SyncPath, Seen>,
    waiting: BTreeMap<SyncPath, Instant>,
    whole: Option<Instant>,
}

impl Pace {
    pub(super) fn new(window: Duration) -> Self {
        Self {
            window,
            ..Self::default()
        }
    }

    /// Whether `path`'s change, `found` so at `now`, goes: once still, or never still for a window; a version waits out
    /// its window; none while paced.
    pub(super) fn goes(&mut self, path: &SyncPath, found: Found, now: Instant) -> bool {
        let seen = self.seen.entry(path.clone()).or_insert(Seen {
            found,
            since: now,
            began: now,
        });
        if seen.found != found {
            // Found still since longer ago than STILL_FOR, its last write had ended: this one begins anew.
            if now > seen.since + STILL_FOR {
                seen.began = now;
            }
            (seen.found, seen.since) = (found, now);
        }
        let still = (seen.since + STILL_FOR).min(seen.began + self.window);
        // A delete brings no bytes and follows a version that waited, so a path still writes two lines a window at most.
        let after = self.went.get(path).filter(|_| found.is_some());
        // None orders first, so the later of the two, or whichever there is.
        let window = after.map(|at| *at + self.window).max(self.whole);
        let due = Some(still).max(window).filter(|due| *due > now);
        tracing::debug!(target: "folder", path = %path, ?due, "pace: a change goes once still, or waits for that, its path's window or the writer's hour");
        match due {
            Some(due) => drop(self.waiting.insert(path.clone(), due)),
            None => drop(self.waiting.remove(path)),
        }
        due.is_none()
    }

    /// `paths` went as one act at `now`; a path past its window, and one found long ago and never again, is forgotten.
    pub(super) fn went<'a>(&mut self, paths: impl Iterator<Item = &'a SyncPath>, now: Instant) {
        let window = self.window;
        self.went.retain(|_, at| *at + window > now);
        // A path left as found a window ago is a temp name gone, never asked again; a paced one is found anew.
        self.seen.retain(|_, s| s.since + window + STILL_FOR > now);
        for path in paths {
            self.seen.remove(path);
            self.went.insert(path.clone(), now);
        }
        self.whole = self.whole.filter(|until| *until > now);
    }

    /// The writer paced until `until`: `paths`, and every change after them, wait until then and go as one.
    pub(super) fn paced<'a>(&mut self, paths: impl Iterator<Item = &'a SyncPath>, until: Instant) {
        self.whole = Some(until);
        self.waiting.extend(paths.map(|p| (p.clone(), until)));
    }

    /// Why the folder's changes wait at `now`, said as of `unix`, the same moment's Unix seconds; none when none waits
    /// but to stay still.
    pub(super) fn waits(&self, now: Instant, unix: i64) -> Option<Waits> {
        let paced = self.whole.filter(|until| *until > now);
        let at = |until: Instant| unix.saturating_add_unsigned((until - now).as_secs());
        let often = Waits::Often {
            every: self.window.as_secs(),
        };
        let taken = |p| self.went.get(p).is_some_and(|at| *at + self.window > now);
        paced.map(|until| Waits::Paced { at: at(until) }).or(self
            .waiting
            .keys()
            .any(taken)
            .then_some(often))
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
