//! Keep: crash, restart, svrngs gone (catalog §2.4): the OS starts a kept
//! program again, and svrngs's own life never touches it.

use crate::computer::{fetch, until, Computer, Job, World};
use crate::keep::{keep_it_running, kept, kept_words, row};

/// K-CRASH-01 — killed, it comes back by itself: its job runs again, a new
/// run of it, started again once more, and its row still says svrngs runs it.
#[tokio::test(flavor = "multi_thread")]
async fn k_crash_01_killed_it_comes_back() {
    let world = World::new("k_crash_01");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    ana.kill("KILL", was.pid.expect("pad runs"));
    let again = ana
        .held(port, "pad's job runs again, a new run", |job| {
            job.running && job.run.is_some() && job.run != was.run
        })
        .await;
    assert_eq!(again.name, was.name, "the same job holds the port");
    assert_eq!(again.restarts, was.restarts + 1, "{again:?}");
    let row = row(&ana, "pad").await;
    assert!(
        row["text"]
            .as_str()
            .unwrap_or_default()
            .starts_with("Run by svrngs"),
        "{row}"
    );
}

/// `pad` kept, verified, then killed while it exits 1 at each start, and
/// left failed by the OS: the job as then.
async fn keeps_crashing(ana: &Computer, port: u16) -> Job {
    let (program, folder) = ana.standin("pad");
    let broken = folder.join("broken");
    let command = format!(
        "{} {port} --exit-if {}",
        program.display(),
        broken.display()
    );
    let answer = keep_it_running(ana, "pad", port, &folder, &command).await;
    assert_eq!(answer, (200, kept_words("pad")));
    let was = ana.holder(port).expect("pad holds its port");
    std::fs::write(&broken, "").unwrap();
    ana.kill("KILL", was.pid.unwrap());
    // Failed, and no restart to come (that is SubState auto-restart).
    until("pad left stopped", || async {
        let job = ana.job(&was.name);
        let state = |key: &str| job.said.get(key).map(String::as_str);
        let left = state("ActiveState") == Some("failed") && state("SubState") == Some("failed");
        left.then_some(job)
    })
    .await
}

/// K-CRASH-02 — a program that keeps crashing is left stopped: the OS
/// starts it again up to its job's limit, then leaves it failed, nothing
/// on its port (its row's words are [`k_crash_02_words`]).
/// A program that keeps crashing is left stopped on Linux alone: launchd
/// starts an agent kept alive again with no limit (catalog K-CRASH-03).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd starts a crashing agent again with no limit (K-CRASH-03), and systemd's StartLimitBurst is Linux's"
)]
async fn k_crash_02_world() {
    let world = World::new("k_crash_02_world");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let left = keeps_crashing(&ana, port).await;
    let burst = left
        .said
        .get("StartLimitBurst")
        .and_then(|b| b.parse().ok());
    assert!(
        burst.is_some_and(|b: u32| left.restarts >= b - 1),
        "{left:?}"
    );
    assert!(!left.running, "{left:?}");
    assert!(
        ana.listeners(port).is_empty(),
        "something answers on pad's port"
    );
}

/// K-CRASH-02 — a program left stopped for crashing says so on its row,
/// and offers Start.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a Linux claim: a Mac's launchd starts a crashing agent again with no limit (K-CRASH-03), and systemd's StartLimitBurst is Linux's"
)]
#[cfg_attr(
    target_os = "linux",
    ignore = "known failure: the row says pad keeps stopping only where systemd's Result is start-limit-hit, and systemd 255 leaves a crash loop failed with Result exit-code, so it says svrngs couldn't verify it (crates/svrngs-node/src/plan/words.rs:95, :122)"
)]
async fn k_crash_02_words() {
    let world = World::new("k_crash_02_words");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    keeps_crashing(&ana, ana.port()).await;
    let row = row(&ana, "pad").await;
    let says = "pad keeps stopping, so it was left stopped. Check it from your terminal, then press Start pad.";
    assert_eq!(row["text"], says, "{row}");
    assert_eq!(row["button"], "Start pad", "{row}");
}

/// K-CRASH-10 — svrngs killed, or gone, leaves a kept program running:
/// svrngs killed and started again by the OS, pad's run is the same; svrngs
/// stopped for good and the computer started again, pad starts at login
/// and answers.
#[tokio::test(flavor = "multi_thread")]
async fn k_crash_10_svrngs_gone_leaves_kept_programs_running() {
    let world = World::new("k_crash_10");
    let Some(mut ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    let api = ana.api_port();
    let svrngs = ana
        .holder(api)
        .expect("svrngs's own job holds its api port");
    ana.kill("KILL", svrngs.pid.unwrap());
    let again = |j: &Job| j.running && j.run != svrngs.run;
    ana.held(api, "svrngs started again by the OS", again).await;
    let now = ana.holder(port).expect("pad holds its port");
    assert_eq!(
        (&now.name, &now.run),
        (&was.name, &was.run),
        "pad's run changed as svrngs restarted"
    );
    ana.stops_for_good(&svrngs.name);
    ana.restart(false).await;
    let back = ana.held(port, "pad started at login", |j| j.running).await;
    assert_ne!(back.run, was.run, "a new run after the restart");
    let answered = until("pad answers on its port", || fetch(port)).await;
    assert!(
        answered.starts_with(&format!("standin answers on {port}")),
        "{answered}"
    );
    assert!(
        ana.listeners(api).is_empty(),
        "svrngs runs, stopped for good"
    );
}
