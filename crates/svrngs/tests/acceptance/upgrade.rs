//! Keep: adopting an update (catalog §2.6). A computer kept programs
//! through the last release's Keeper, then updates to this build, which
//! keeps them itself: what ran runs on, what was stopped stays stopped,
//! each shows its row and takes its person's rules.

use serde_json::{json, Value};

use crate::computer::{Computer, Job, Release, Tell, World};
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

/// A press on `name`'s row under What you lend.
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
/// sets each of pad's rules (cores, memory, her own work not first), then
/// stops notes. Updated to this build, pad runs on as the same run, held to
/// those rules, which its row shows; notes stays stopped; each has its row;
/// Keeper's cards are gone; pad takes new cores as it runs; and svrngs
/// started once more changes nothing. Plant for the rules: keep/adopt.rs
/// `read_kept` taking `Rules::default()` in place of `kept::rules_of`, so
/// pad's row shows no rules and its next unit drops them.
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
    kept(&ana, "pad", port).await;
    kept(&ana, "notes", notes_port).await;
    // Each of the release's rules (its running-here.js `Rules`), set from
    // its page; its own work not first moves pad out of the slice, so the
    // run held after is the one to carry.
    // A computer that can't bound a job takes no rules (rules.rs).
    let bounding = ana.cannot_bound().is_none();
    if bounding {
        let ruled = json!({ "first": "off", "cores": "0.5", "memory": "2G" });
        let (status, said) = ana
            .home_page("POST", "/run/rules", Some(json!(["pad", ruled])))
            .await;
        assert_eq!(status, 200, "the release sets pad's rules: {said}");
    }
    let was = ana
        .held(port, "pad runs under its rules on the release", |j| {
            let quota = j.said.get("CPUQuotaPerSecUSec").map(String::as_str);
            j.running && (!bounding || quota == Some("500ms"))
        })
        .await;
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
    // Held to the rules its person set on the release, as its row says.
    if bounding {
        let job = ana.job(&was.name);
        let held = ["CPUQuotaPerSecUSec", "MemoryMax", "MemorySwapMax", "Slice"]
            .map(|k| job.said.get(k).cloned().unwrap_or_default());
        assert_eq!(
            held[..3],
            ["500ms", "2147483648", "0"].map(String::from),
            "{held:?}"
        );
        assert_ne!(held[3], "kept.slice", "her own work not first: {held:?}");
        assert_eq!(
            (&pad["rules"]["first"], &pad["rules"]["cores"]),
            (&json!("off"), &json!("0.5")),
            "pad's row: {pad}"
        );
        assert!(
            pad["rules"]["memory"]
                .as_str()
                .is_some_and(|m| !m.is_empty())
                && text.contains("At most 0.5 cores.")
                && text.contains("of memory."),
            "pad's row: {pad}"
        );
    }
    let notes = row(&ana, "notes").await;
    assert_eq!(notes["text"], "Stopped.", "notes's row: {notes}");
    assert!(ana.listeners(notes_port).is_empty(), "notes stays stopped");
    assert!(
        !keepers_card(&ana, "pad").exists() && !keepers_card(&ana, "notes").exists(),
        "Keeper's cards are gone once svrngs keeps them"
    );

    if bounding {
        let (status, answer) = ana
            .home_page("POST", "/run/rules", Some(json!(["pad", { "cores": "1" }])))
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
            Some("1s"),
            "{ruled:?}"
        );
        assert_eq!(ruled.run, was.run, "the same run: {ruled:?}");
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
/// brings it back. Ana lends it to Elm on the release (`svrngs share`,
/// which approves what answers), and Bo, on this build, opens it there:
/// once svrngs runs it, he opens it again with nothing asked of Ana, its
/// approval carried to the unit svrngs runs it as (keep/adopt.rs
/// `carried`).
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
    let Some(bo) = world.computer("bo").await else {
        return;
    };
    let elm = ana.founds("elm").await;
    bo.joins(&ana.invites(&elm).await, "elm").await;
    let shared = ana
        .svrngs(&[
            "share",
            &at,
            "--program",
            "web",
            "--name",
            "web",
            "--group",
            "elm",
        ])
        .await;
    assert_eq!(shared.code, 0, "Ana lends web on the release: {shared:?}");
    let opens = || async {
        let origin = bo.lend_of(&elm, "ana", "web").await;
        (bo.opens(&origin, "/starts").await.0 == 200).then_some(())
    };
    crate::computer::until("Bo opens web on the release", opens).await;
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
    crate::computer::until("Bo opens web, run by svrngs", opens).await;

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

/// K-UP-07 — a program the last release left failed, and one its person
/// ran but not at login, carry as they were: on the last release Ana keeps
/// pad, which keeps crashing until its manager leaves it failed
/// (crash.rs `keeps_crashing`), and radio, which she stops for good and
/// starts again with her own tool, so it runs but starts only when she
/// starts it (`systemctl --user disable --now`, then `restart`; the
/// release's Keeper said it "starts only when you start it"). Updated to
/// this build, once svrngs has taken them on (Keeper's cards gone), and
/// again once svrngs is started once more: pad is not started, still
/// failed with the same last run and nothing on its port, its row saying
/// it keeps stopping and offering Start; radio runs on as the same run and
/// still does not start at login (keep/adopt.rs `adopted`).
#[tokio::test(flavor = "multi_thread")]
async fn k_up_07_a_failed_program_and_one_run_by_hand_carry_as_they_were() {
    let world = World::new("k_up_07");
    let Some(release) = release_with_keeper("k_up_07") else {
        return;
    };
    let Some(mut ana) = world.computer_of("ana", Some(&release)).await else {
        return;
    };
    let (pad_port, radio_port) = (ana.port(), ana.port());
    let failed = crate::crash::keeps_crashing(&ana, "pad", pad_port).await;
    let radio = kept(&ana, "radio", radio_port).await;
    ana.stops_for_good(&radio.name);
    ana.tell(&radio.name, Tell::Restart);
    let by_hand = ana
        .held(
            radio_port,
            "radio runs, started by hand on the release",
            |j| j.running && !j.at_login,
        )
        .await;

    ana.updated().await;
    crate::computer::until("svrngs takes on what Keeper kept", || async {
        let cards = [keepers_card(&ana, "pad"), keepers_card(&ana, "radio")];
        cards.iter().all(|c| !c.exists()).then_some(())
    })
    .await;
    as_they_were(&ana, (&failed, pad_port), (&by_hand, radio_port)).await;
    // svrngs started again, as at a login: still as they were.
    ana.updated().await;
    as_they_were(&ana, (&failed, pad_port), (&by_hand, radio_port)).await;
}

/// K-UP-07's claim, once svrngs runs on this build: `failed` left failed,
/// not started, and `by_hand` running on as the same run, not at login.
async fn as_they_were(
    ana: &Computer,
    (failed, pad_port): (&Job, u16),
    (by_hand, radio_port): (&Job, u16),
) {
    let pad = ana.job(&failed.name);
    let state = pad.said.get("ActiveState").map(String::as_str);
    assert_eq!(
        (state, &pad.run),
        (Some("failed"), &failed.run),
        "pad is not started again: {pad:?}"
    );
    assert!(
        ana.listeners(pad_port).is_empty(),
        "nothing answers on pad's port"
    );
    let row = row(ana, "pad").await;
    let says = "pad keeps stopping, so it was left stopped. Check it from your terminal, then press Start pad.";
    assert_eq!(
        (&row["text"], &row["button"]),
        (&json!(says), &json!("Start pad")),
        "pad's row: {row}"
    );
    let radio = ana.holder(radio_port).expect("radio holds its port");
    assert_eq!(
        (&radio.run, radio.at_login),
        (&by_hand.run, false),
        "radio runs on as it ran, started only when Ana starts it: {radio:?}"
    );
}
