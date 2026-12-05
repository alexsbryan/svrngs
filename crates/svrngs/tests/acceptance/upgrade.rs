//! Keep: adopting an update (catalog §2.6). A computer kept programs
//! through the last release's Keeper, then updates to this build, which
//! keeps them itself: what ran runs on, what was stopped stays stopped,
//! each shows its row and takes its person's rules.

use serde_json::{json, Value};

use crate::computer::{Computer, Release, World};
use crate::keep::{kept, row};

/// The last release, with the Keeper its svrngs keeps programs through;
/// or none, said never-ran.
fn release_with_keeper(scenario: &str) -> Option<Release> {
    match Release::last() {
        Ok(release) if release.keeper.is_some() => Some(release),
        Ok(_) => {
            crate::unjudged::never_ran(&format!(
                "{scenario}: no KEEPER_TEST_PREVIOUS naming the last release's Keeper: crates/svrngs/tests/acceptance/gate.sh builds it with crates/svrngs/tests/scenes/last-release.sh last keeper"
            ));
            None
        }
        Err(why) => {
            crate::unjudged::never_ran(&format!("{scenario}: {why}"));
            None
        }
    }
}

/// A press on `name`'s row under Already running here.
async fn press(at: &Computer, name: &str, action: &str) -> (u16, Value) {
    at.home_page("POST", "/run/action", Some(json!([name, action])))
        .await
}

/// Keeper's card of `name` here, where it kept one.
fn keepers_card(at: &Computer, name: &str) -> std::path::PathBuf {
    at.home
        .join(".local/share/svrngs-keeper")
        .join(name)
        .join("compose.yaml")
}

/// K-UP-01 — programs the last release kept carry, with nothing started
/// again: on the last release Ana keeps pad and notes from the home page,
/// then stops notes. Updated to this build, pad runs on as the same run
/// and notes stays stopped; each has its row; Keeper's cards are gone;
/// pad takes cores as it runs; and svrngs started once more changes
/// nothing.
#[tokio::test(flavor = "multi_thread")]
async fn k_up_01_programs_the_last_release_kept_carry_with_nothing_started_again() {
    let world = World::new("k_up_01");
    let Some(release) = release_with_keeper("k_up_01") else {
        return;
    };
    let Some(mut ana) = world.computer_of("ana", Some(&release)).await else {
        return;
    };
    let (port, notes_port) = (ana.port(), ana.port());
    let was = kept(&ana, "pad", port).await;
    kept(&ana, "notes", notes_port).await;
    let (status, said) = press(&ana, "notes", "stop").await;
    assert_eq!(status, 200, "the release stops notes: {said}");
    crate::computer::until("notes stopped on the release", || async {
        ana.listeners(notes_port).is_empty().then_some(())
    })
    .await;
    assert!(
        keepers_card(&ana, "pad").is_file(),
        "the release's Keeper kept pad"
    );

    ana.updated().await;
    let now = ana.holder(port).expect("pad holds its port still");
    assert_eq!(
        (&now.name, &now.run),
        (&was.name, &was.run),
        "the same job and the same run: {now:?}"
    );
    let pad = row(&ana, "pad").await;
    let text = pad["text"].as_str().unwrap_or_default();
    assert!(
        text.starts_with("Run by svrngs, since "),
        "pad's row: {pad}"
    );
    let notes = row(&ana, "notes").await;
    assert_eq!(notes["text"], "Stopped.", "notes's row: {notes}");
    assert!(ana.listeners(notes_port).is_empty(), "notes stays stopped");
    assert!(
        !keepers_card(&ana, "pad").exists() && !keepers_card(&ana, "notes").exists(),
        "Keeper's cards are gone once svrngs keeps them"
    );

    if ana.cannot_bound().is_none() {
        let (status, answer) = ana
            .home_page(
                "POST",
                "/run/rules",
                Some(json!(["pad", { "cores": "0.5" }])),
            )
            .await;
        assert_eq!(
            (status, answer),
            (
                200,
                json!("pad was not restarted: it took them as it runs.")
            )
        );
        let ruled = ana.job(&was.name);
        assert_eq!(
            ruled.said.get("CPUQuotaPerSecUSec").map(String::as_str),
            Some("500ms"),
            "{ruled:?}"
        );
    }

    // svrngs started again, as at a login: nothing it keeps changes.
    ana.updated().await;
    let again = ana.holder(port).expect("pad holds its port still");
    assert_eq!(again.run, was.run, "the same run: {again:?}");
    assert!(ana.listeners(notes_port).is_empty(), "notes stays stopped");
}

/// K-UP-03 — a program of images the last release kept moves to svrngs
/// once and stops and starts after: on the last release Ana keeps the
/// stand-in's card through Keeper (`svrngs-keeper run --card`, as
/// its Run did). Updated, it is
/// started again once, as svrngs runs a program of images, from the same
/// volume; its row says svrngs runs it; Stop frees its port and Start
/// brings it back.
#[tokio::test(flavor = "multi_thread")]
async fn k_up_03_a_program_of_images_moves_to_svrngs_once_and_stops_and_starts() {
    let world = World::new("k_up_03");
    let Some(release) = release_with_keeper("k_up_03") else {
        return;
    };
    let Some(image) = crate::give::can_give(&world) else {
        return;
    };
    let Some(mut ana) = world.computer_of("ana", Some(&release)).await else {
        return;
    };
    let port = ana.port();
    let text = crate::give::card_text(&image, &[], (2, 3)).replace("8080", &port.to_string());
    let card = crate::give::card_at(&ana, "web", &text).join("compose.yaml");
    let at = port.to_string();
    let said = ana.keeper(&[
        "run",
        "web",
        "--port",
        &at,
        "--card",
        card.to_str().unwrap(),
    ]);
    assert_eq!(said.code, 0, "the release's Keeper keeps web: {said:?}");
    let was = ana
        .held(port, "web answers on the release", |j| j.running)
        .await;
    assert_eq!(
        ana.podman(&["volume", "exists", "web-data"]).code,
        0,
        "web's state is the volume web-data"
    );

    ana.updated().await;
    let now = ana
        .held(port, "web answers, run by svrngs", |j| {
            j.running && j.run != was.run
        })
        .await;
    let row = row(&ana, "web").await;
    let text = row["text"].as_str().unwrap_or_default();
    assert!(text.starts_with("Run by svrngs"), "web's row: {row}");
    assert_eq!(
        ana.podman(&["volume", "exists", "web-data"]).code,
        0,
        "from the same volume"
    );
    assert!(
        !keepers_card(&ana, "web").exists(),
        "Keeper's card is gone once svrngs keeps it"
    );

    let (status, said) = press(&ana, "web", "stop").await;
    assert_eq!(status, 200, "Stop web: {said}");
    assert!(
        ana.listeners(port).is_empty(),
        "web's port is free once stopped"
    );
    let (status, said) = press(&ana, "web", "start").await;
    assert_eq!(status, 200, "Start web: {said}");
    let back = ana.held(port, "web answers again", |j| j.running).await;
    assert_ne!(back.run, now.run, "a new run");
}
