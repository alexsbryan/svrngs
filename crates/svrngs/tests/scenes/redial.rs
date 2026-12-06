//! Grapevine step 12 alone: after Jo's svrngs restarts, Sam's write reaches Jo's copy by a woken round, not a timed one
//! (grapevine.rs `no_timed_round`).

use std::time::{Duration, Instant};

use serde_json::json;

use crate::grapevine::{mark, no_timed_round, RESTARTED_WITHIN};
use crate::harness::Engine;
use crate::people::{Person, Scene};

mod restarted {
    #[tokio::test(flavor = "multi_thread")]
    async fn alone() {
        super::restarted().await
    }
}

/// Whether `who`'s copy of `group` holds `mark`.
async fn holds(who: &Person, group: &str, mark: &str) -> bool {
    let log = who.get(&format!("/v1/rail/log?namespace={group}")).await;
    log["ops"].to_string().contains(mark)
}

/// `mark` written to Sam's copy of `group`, as a program on Sam's computer
/// writes, and how long until Jo's copy holds it, inside the hang guard.
async fn reached(sam: &Person, jo: &Person, group: &str, mark: &str) -> Option<Duration> {
    let act = json!({ "op": "record", "payload": { "redial": mark } });
    let (status, said) = sam
        .post(&format!("/v1/rail/append?namespace={group}"), &act)
        .await;
    assert!(status < 300, "Sam's record takes the act: {status} {said}");
    let t0 = Instant::now();
    while !holds(jo, group, mark).await {
        if t0.elapsed() >= crate::timing::HANG_GUARD {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Some(t0.elapsed())
}

async fn restarted() {
    let scene = Scene::new("redial", Engine::Chromium).await;
    let (sam, page) = scene.founds("Sam", "1400 Page").await;
    let link = sam.invites(&page).await;
    let jo = scene.joins("Jo", &link, "1400 Page").await;
    // Sam's round dials Jo and keeps the connection (iroh.rs `kept`).
    let before = reached(&sam, &jo, &page, "before").await;
    assert!(
        before.is_some(),
        "Sam's act reaches Jo before any restart, within the hang guard; Sam's log is {}",
        sam.log().display()
    );

    let marks = [mark(&sam), mark(&jo)];
    let jo = scene.again(jo, &[]).await;
    let Some(took) = reached(&sam, &jo, &page, "after").await else {
        panic!(
            "Sam's write is not in Jo's copy within the hang guard after Jo restarted; Sam's log is {}",
            sam.log().display()
        );
    };
    no_timed_round(&[(&sam, marks[0]), (&jo, marks[1])], "Sam's write");
    crate::timing::timing("redialed-after-a-restart", took, Some(RESTARTED_WITHIN));
    drop((sam, jo));
}
