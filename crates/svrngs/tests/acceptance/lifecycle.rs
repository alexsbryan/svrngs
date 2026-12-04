//! Keep: lifecycle, start, stop, remove (catalog §2.3): what the home
//! page's Start and Stop do to a kept program, and what they leave alone.

use serde_json::{json, Value};

use crate::computer::{Computer, World};
use crate::keep::{
    bo_opens, keep_it_running, kept, kept_words, lent_by_hand, lent_row, row, words,
};

/// The home page's Start, Stop (or another action) on `name`'s row, as the
/// page posts it (running-here.js `act`).
async fn press(at: &Computer, name: &str, action: &str) -> (u16, Value) {
    at.home_page("POST", "/run/action", Some(json!([name, action])))
        .await
}

/// K-LIFE-01 — Stop stops it and keeps it stopped: nothing answers on its
/// port, its job neither runs nor starts at login, its row offers Start,
/// and the computer started again leaves it so.
#[tokio::test(flavor = "multi_thread")]
async fn k_life_01_stop_stops_it_and_keeps_it_stopped() {
    let world = World::new("k_life_01");
    let Some(mut ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    let (status, said) = press(&ana, "pad", "stop").await;
    assert_eq!(status, 200, "{said}");
    let stopped = ana.job(&was.name);
    assert!(!stopped.running && !stopped.at_login, "{stopped:?}");
    assert!(
        ana.listeners(port).is_empty(),
        "something answers on pad's port"
    );
    let row = row(&ana, "pad").await;
    assert_eq!(
        (&row["text"], &row["button"]),
        (&json!("Stopped."), &json!("Start pad")),
        "{row}"
    );
    ana.restart(true).await;
    let after = ana.job(&was.name);
    assert!(
        !after.running && !after.at_login,
        "a restart started it: {after:?}"
    );
    assert!(
        ana.listeners(port).is_empty(),
        "something answers on pad's port after a restart"
    );
}

/// K-LIFE-02 — Start starts it again: its job runs, a new run, and starts
/// at login again.
#[tokio::test(flavor = "multi_thread")]
async fn k_life_02_start_starts_it_again() {
    let world = World::new("k_life_02");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    assert_eq!(press(&ana, "pad", "stop").await.0, 200);
    let (status, said) = press(&ana, "pad", "start").await;
    assert_eq!(status, 200, "{said}");
    let now = ana.held(port, "pad runs again", |j| j.running).await;
    assert!(now.at_login && now.run != was.run, "{now:?}");
    assert_eq!(now.name, was.name);
}

/// K-LIFE-03 — Start twice and Stop twice are each one change: the second
/// press leaves the world as the first left it.
#[tokio::test(flavor = "multi_thread")]
async fn k_life_03_start_twice_and_stop_twice_are_one_change_each() {
    let world = World::new("k_life_03");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    assert_eq!(press(&ana, "pad", "start").await.0, 200);
    let now = ana.holder(port).expect("pad holds its port");
    assert_eq!(
        now.run, was.run,
        "Start on a running program started it again"
    );
    assert_eq!(press(&ana, "pad", "stop").await.0, 200);
    let once = ana.world(&[port]);
    assert_eq!(press(&ana, "pad", "stop").await.0, 200);
    assert_eq!(
        ana.world(&[port]),
        once,
        "a second Stop changed the computer"
    );
}

/// K-LIFE-04 — a kept program can be removed from svrngs's own surface:
/// Remove on its row leaves no job of it, nothing on its port, and no row.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: no remove on svrngs's surface, its Action is Start or Stop alone (crates/svrngs-node/src/plan/words.rs:139-142)"]
async fn k_life_04_a_kept_program_can_be_removed() {
    let world = World::new("k_life_04");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    let was = kept(&ana, "pad", port).await;
    let (status, said) = press(&ana, "pad", "remove").await;
    assert_eq!(status, 200, "{said}");
    assert!(
        ana.listeners(port).is_empty(),
        "something answers on pad's port"
    );
    let jobs = ana.world(&[]).0;
    assert!(
        !jobs.iter().any(|j| j.contains(&was.name)),
        "{} is still known: {jobs:?}",
        was.name
    );
    assert!(row(&ana, "pad").await.is_null(), "pad still has a row");
}

/// K-LIFE-06 — a name svrngs doesn't keep is refused, and the computer is
/// as it was (the world; its words are [`k_life_06_words`]).
#[tokio::test(flavor = "multi_thread")]
async fn k_life_06_world() {
    let world = World::new("k_life_06_world");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let port = ana.port();
    kept(&ana, "pad", port).await;
    let before = ana.world(&[port]);
    for action in ["start", "stop"] {
        let (status, said) = press(&ana, "ghost", action).await;
        assert!(!(200..300).contains(&status), "{action} ghost: {said}");
        assert_eq!(
            ana.world(&[port]),
            before,
            "{action} ghost changed the computer"
        );
    }
}

/// K-LIFE-06 — a name svrngs doesn't keep is refused in words that name it,
/// never "couldn't verify".
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: Keeper's refusal of a Start or Stop is dropped, and the page says svrngs couldn't verify it (crates/svrngs-node/src/home.rs:868-873, crates/svrngs-node/src/plan/run.rs:145)"]
async fn k_life_06_words() {
    let world = World::new("k_life_06_words");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    for action in ["start", "stop"] {
        let (status, said) = press(&ana, "ghost", action).await;
        let said = words(&said);
        assert!(!(200..300).contains(&status), "{action} ghost: {said}");
        assert!(
            said.contains("ghost") && !said.contains("couldn’t verify"),
            "{action} ghost: {said}"
        );
    }
}

/// K-LIFE-08 — Stop lending leaves the program running, and Stop running
/// leaves the lend: `svrngs unshare pad` leaves pad's job running and at
/// login, no lend of it; Stop on its row leaves pad lent, and Bo's open
/// reaches no program.
#[tokio::test(flavor = "multi_thread")]
async fn k_life_08_lending_and_running_stop_apart() {
    let world = World::new("k_life_08");
    let Some(ana) = world.computer("ana").await else {
        return;
    };
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let (elm, port, program, folder) = lent_by_hand(&ana, &bo, "pad").await;
    let command = format!("{} {port}", program.display());
    assert_eq!(
        keep_it_running(&ana, "pad", port, &folder, &command).await,
        (200, kept_words("pad"))
    );
    let (_, lent) = lent_row(&ana, "pad").await;
    let approve = json!({ "token": lent["token"], "keep": true });
    let (status, said) = ana
        .home_page("POST", "/v1/lends/pad/approve", Some(approve))
        .await;
    assert!((200..300).contains(&status), "{status} {said}");
    bo_opens(&bo, &elm, port).await;
    // Stop running: the lend stays, and nothing answers Bo.
    assert_eq!(press(&ana, "pad", "stop").await.0, 200);
    let origin = bo.lend_of(&elm, "ana", "pad").await;
    let (status, body) = bo.opens(&origin, "/").await;
    assert_ne!(status, 200, "Bo opened a stopped pad: {body}");
    assert!(!body.contains("standin answers"), "{body}");
    let (_, lent) = lent_row(&ana, "pad").await;
    assert_eq!(lent["name"], "pad", "pad is still lent: {lent}");
    // Stop lending: the program runs on.
    assert_eq!(press(&ana, "pad", "start").await.0, 200);
    let was = ana.held(port, "pad runs again", |j| j.running).await;
    let unshared = ana.svrngs(&["unshare", "pad"]).await;
    assert_eq!(unshared.code, 0, "{unshared:?}");
    let now = ana.holder(port).expect("pad holds its port once unshared");
    assert!(now.running && now.at_login && now.run == was.run, "{now:?}");
    let (status, lent) = lent_row(&ana, "pad").await;
    assert!(
        status == 200 && lent.get("name").is_none(),
        "pad is still lent: {lent}"
    );
}
