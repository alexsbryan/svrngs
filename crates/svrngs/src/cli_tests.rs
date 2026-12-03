// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{up, Started};

#[tokio::test]
async fn a_queued_sign_in_task_can_answer_after_the_first_probe() {
    let root = tempfile::tempdir().unwrap();
    let mut probes = [None, Some("running")].into_iter();
    let answer = up(root.path(), Started::Scheduled, async || {
        probes.next().flatten()
    })
    .await
    .expect("a queued task can answer even if it has not yet taken the data lock");
    assert_eq!(answer, "running");
}
