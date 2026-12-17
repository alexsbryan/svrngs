// SPDX-License-Identifier: AGPL-3.0-or-later
//! A test's pause at a request's handoff (house-review's stall): no product path sets one. Its signals are files.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often each side looks for the other's file.
const LOOK: Duration = Duration::from_millis(5);

/// One lend's pause: set, then reached by the door, then let go by the test.
pub struct Stall(PathBuf);

impl Stall {
    /// Holds `lend`'s next request on the node at `data_dir` at its handoff, open and shaken, until [`Stall::release`].
    pub fn at_handoff(data_dir: &Path, lend: &str) -> Stall {
        let at = data_dir.join("stall").join(lend);
        std::fs::create_dir_all(&at).expect("a test's stall folder");
        std::fs::write(at.join("set"), b"").expect("a test's stall");
        Stall(at)
    }

    /// Until a request of its lend waits at the handoff.
    pub async fn reached(&self) {
        while !self.0.join("reached").exists() {
            tokio::time::sleep(LOOK).await;
        }
    }

    pub fn release(&self) {
        std::fs::write(self.0.join("go"), b"").expect("a test's release");
    }
}

/// Waits at `lend`'s pause if a test set one, taking it: the next request passes.
pub(super) async fn pause(data_dir: &Path, lend: &str) {
    let at = data_dir.join("stall").join(lend);
    if std::fs::remove_file(at.join("set")).is_err() {
        return;
    }
    tracing::debug!(target: "door", lend, "door: held at its handoff by a test");
    let _ = std::fs::write(at.join("reached"), b"");
    while std::fs::remove_file(at.join("go")).is_err() {
        tokio::time::sleep(LOOK).await;
    }
    let _ = std::fs::remove_file(at.join("reached"));
}
