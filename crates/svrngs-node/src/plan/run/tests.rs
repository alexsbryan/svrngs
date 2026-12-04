// SPDX-License-Identifier: AGPL-3.0-or-later
//! What svrngs asks of the Keeper beside it as it starts.

use super::*;

/// **At start svrngs asks the Keeper beside it to `refresh`, as its own
/// build, and a Keeper it cannot ask is only said**: the program named
/// `svrngs-keeper` beside svrngs's own file is started with the build
/// this svrngs is and `refresh --json`, and what it prints is the answer.
/// The stand-in is `echo`, so the answer is the words it was given. With
/// no Keeper there the answer says it is missing: nothing panics, waits
/// or asks again. Planted, watched failing: the verb another word
/// (`"list"` where `refresh` says `"refresh"`).
#[cfg(unix)]
#[tokio::test]
async fn at_start_the_keeper_beside_svrngs_is_asked_to_refresh_and_one_missing_is_only_said() {
    let dir = tempfile::tempdir().unwrap();
    let svrngs = dir.path().join("svrngs");
    let missing = refresh(Ok(svrngs.clone())).await.unwrap_err();
    assert!(missing.starts_with("Keeper is missing. "), "{missing}");
    std::os::unix::fs::symlink("/bin/echo", dir.path().join(KEEPER)).unwrap();
    let build = option_env!("SVRNGS_COMMIT").unwrap_or("dev");
    assert_eq!(
        refresh(Ok(svrngs)).await,
        Ok(format!("--for-svrngs {build} refresh --json"))
    );
    let unread = refresh(Err(std::io::ErrorKind::NotFound.into())).await;
    assert_eq!(
        unread,
        Err(RUN_UNREAD.into()),
        "svrngs's own file not known"
    );
}

/// **A Run's answer is read whole**: a kept one gives the job the keeper
/// keeps it as and when it comes back, as svrngs-keeper's `Outcome`
/// serializes them; a refused one its why. Planted, watched failing: the
/// unit read under another key (`label`), so a kept Run was not read.
#[test]
fn a_run_s_answer_gives_the_job_the_keeper_keeps_it_as_or_why_not() {
    let verified =
        r#"{"kind":"verified","unit":"coder.service","port":8101,"back":"when you log in"}"#;
    let Ok(Started::Verified { unit, back }) = serde_json::from_str(verified) else {
        panic!("a kept Run is read");
    };
    assert_eq!(
        (unit.as_str(), back.as_str()),
        ("coder.service", "when you log in")
    );
    let refused = r#"{"kind":"refused","why":"Port 8101 is in use by python3."}"#;
    let Ok(Started::Refused { why }) = serde_json::from_str(refused) else {
        panic!("a refused Run is read");
    };
    assert_eq!(why, "Port 8101 is in use by python3.");
}

/// **A Keeper that fails or hangs when svrngs asks it at start is only
/// said, and one that hangs is stopped**: svrngs's start waits on no
/// answer (svrngs's cli.rs spawns the ask and drops what it says), so what
/// is held here is that the ask itself always ends. A Keeper that exits
/// with a failure is an answer that svrngs could not read it. One that
/// never answers is given 90 seconds, here on the test's own clock, then
/// the same is said, and it is killed and not left running. Its stand-in
/// is written by a shell and not by this test: a file this process had
/// open to write can be refused when run, while another test's child
/// still holds it. Planted, each watched failing: ten times the wait (the
/// answer came after 900 seconds); the Keeper not killed when the ask
/// ends (it was still running).
#[cfg(unix)]
#[tokio::test]
async fn a_keeper_that_fails_or_hangs_at_start_is_only_said_and_one_that_hangs_is_stopped() {
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let at = |file: &str| dir.path().join(file);
    let (svrngs, keeper, pid) = (at("svrngs"), at(KEEPER), at("pid"));
    std::os::unix::fs::symlink("/usr/bin/false", &keeper).unwrap();
    assert_eq!(refresh(Ok(svrngs.clone())).await, Err(RUN_UNREAD.into()));
    std::fs::remove_file(&keeper).unwrap();

    let write =
        "printf '#!/bin/sh\\necho $$ > %s\\nexec sleep 120\\n' \"$1\" > \"$2\" && chmod 755 \"$2\"";
    let written = std::process::Command::new("/bin/sh")
        .args(["-c", write, "sh"])
        .args([&pid, &keeper])
        .status();
    assert!(written.unwrap().success());
    let asked = refresh(Ok(svrngs));
    tokio::pin!(asked);
    // Until it runs, which is when it has said which process it is.
    let running = loop {
        tokio::select! {
            said = &mut asked => panic!("a Keeper that never answers answered {said:?}"),
            () = tokio::time::sleep(Duration::from_millis(20)) => {}
        }
        let said = std::fs::read_to_string(&pid).unwrap_or_default();
        if let Ok(running) = said.trim().parse::<u32>() {
            break running;
        }
    };
    tokio::time::pause();
    let began = tokio::time::Instant::now();
    assert_eq!(asked.await, Err(RUN_UNREAD.into()));
    let waited = began.elapsed();
    assert!(
        waited > Duration::from_secs(60) && waited <= Duration::from_secs(90),
        "{waited:?}"
    );
    // Killed: gone, or ended and not yet collected (`Z`).
    let state = || {
        let ps = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &running.to_string()])
            .output();
        String::from_utf8_lossy(&ps.unwrap().stdout)
            .trim()
            .to_string()
    };
    let ended = |state: &str| state.is_empty() || state.starts_with('Z');
    let mut tries = 0;
    while !ended(&state()) && tries < 200 {
        std::thread::sleep(Duration::from_millis(50));
        tries += 1;
    }
    assert!(ended(&state()), "still running: {}", state());
}
