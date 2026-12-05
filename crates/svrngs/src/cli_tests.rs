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

/// **An ask of launchd or systemd that does not return ends in a refusal
/// that says how to see why and let it go, never a wait with no end**
/// (`ask`): a program asked that sleeps past the ceiling is stopped
/// at it, and the command refused in `Refused::Unreturned`'s words, naming
/// the ask and the seconds; one that returns is taken by its exit. On
/// 2026-12-05 `svrngs open` waited over 30 minutes on `launchctl
/// kickstart` of an agent whose program was gone. Planted, watched
/// failing: `ask` waiting by `Command::output`, with no ceiling,
/// which took the sleep's exit 0 after 5 s for an ask taken.
#[cfg(unix)]
#[tokio::test]
async fn an_ask_that_does_not_return_is_refused_at_its_ceiling() {
    use super::{ask, Refusal, Refused};
    use std::time::Duration;
    let refused = ask("/bin/sleep", &["5"], Duration::from_millis(300)).await;
    let Err(Refusal::Refused(said @ Refused::Unreturned(..))) = refused else {
        panic!("not refused at the ceiling: {refused:?}");
    };
    let said = said.to_string();
    let words = "svrngs asked what keeps it running at login to start it, by `/bin/sleep 5`, which had not returned after 0 seconds, so svrngs stopped waiting. ";
    assert!(said.starts_with(words), "{said}");
    assert!(
        said.ends_with("and then `svrngs open` starts svrngs."),
        "{said}"
    );
    let short = Duration::from_secs(5);
    assert!(matches!(ask("true", &[], short).await, Ok(true)));
    assert!(matches!(ask("false", &[], short).await, Ok(false)));
}
