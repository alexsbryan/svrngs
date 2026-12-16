// SPDX-License-Identifier: AGPL-3.0-or-later
//! A test's pause of the next governed request to one lend, just before or after its last check; behind `test-support`,
//! so no product path has it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::sync::oneshot;

type Waiting = (oneshot::Sender<()>, oneshot::Receiver<()>);

#[expect(
    clippy::disallowed_types,
    reason = "a test's pause, found by the door it was set for"
)]
static PAUSED: std::sync::Mutex<BTreeMap<PathBuf, Waiting>> =
    std::sync::Mutex::new(BTreeMap::new());

/// The pause set: when the request has reached it, and its release.
pub struct Paused(Option<oneshot::Receiver<()>>, Option<oneshot::Sender<()>>);

impl Paused {
    /// Once the paused request waits at handoff.
    pub async fn reached(&mut self) {
        let _ = self.0.take().expect("reached once").await;
    }
    pub fn resume(mut self) {
        let _ = self.1.take().expect("resumed once").send(());
    }
}

/// Pauses the next governed request to lend `name` of the computer keeping `dir`, before its last check.
pub fn before_handoff(dir: &Path, name: &str) -> Paused {
    set(dir.join(name))
}

/// Pauses the next governed request to lend `name` after its last check passed and it is marked handed, just before
/// it is written.
pub fn after_check(dir: &Path, name: &str) -> Paused {
    set(dir.join(name).join(HANDED))
}

/// Where a pause after the last check is kept, beside the one before it.
const HANDED: &str = "handed";

fn set(key: PathBuf) -> Paused {
    let ((reached, at), (go, wait)) = (oneshot::channel(), oneshot::channel());
    PAUSED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, (reached, wait));
    Paused(Some(at), Some(go))
}

pub(super) async fn at(dir: &Path, name: &str) {
    held(dir.join(name)).await;
}

/// Where a request marked handed waits, if a test paused it there ([`after_check`]).
pub(crate) async fn handed(dir: &Path, name: &str) {
    held(dir.join(name).join(HANDED)).await;
}

async fn held(key: PathBuf) {
    let at = key.display().to_string();
    let held = PAUSED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&key);
    if let Some((reached, wait)) = held {
        tracing::debug!(target: "door", at, "door: a test's pause of a governed request, at its last check or after it");
        let _ = reached.send(());
        let _ = wait.await;
    }
}
