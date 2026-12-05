//! **Give, scene 1** (give-app-keep; svrn-docs rings/current/GIVE.md §3
//! scene 1, §7a), with the stand-in card ([`standin`]): Cy and Bo share
//! Elm. Cy brings Give to Elm from the shelf on Cy's home page and puts
//! the stand-in's card on Give's shelf, `svrngs card`. Each turns on Lend
//! from this computer and says yes to Give's shelf. On Give's page, Cy
//! presses **Start it for the group** on the stand-in's row, which then
//! reads "kept by your computer"; Bo's reads "kept by Cy’s computer". Cy's
//! computer starts the app and lends it, and Bo opens it through his own
//! svrngs, its page showing the one start it has had.
//!
//! Give is svrngs's own: an app on its shelf, whose apps each computer's
//! node keeps (crates/svrngs-node/src/custody). Each person runs svrngs as
//! a person's install runs it (people.rs `Scene::keeps_apps`): on Linux a
//! computer of their own, its own systemd user manager and Podman; on a Mac
//! svrngs beside the person's own launchd and Podman's machine, what it
//! keeps named after labels of its own and removed as the scene ends.
//! Where neither can be had, the scene is never-ran with why.
//!
//! The invariant it relies on: **an app is lent only by the computer the
//! group's record names to keep it** (apps/give/fold, the one fold the page
//! and the node both run), so every member reaches the one copy there is.
//!
//! What it shares with Give's scenes 3 to 5 (give_move.rs, give_gone.rs)
//! is here: the stand-in's card, Give brought and turned on, and the steps
//! pressed on its page.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::{repo, Engine};
use crate::people::{Browsers, Person, Scene};

/// The stand-in's name on Give's shelf: its card's folder.
pub(crate) const APP: &str = "standin";

/// Where the gate image keeps its stand-in image's reference, digest and
/// all (scripts/gate/Containerfile), which every computer's Podman there
/// reads with no pull.
const STANDIN_REF: &str = "/usr/lib/svrngs-gate/standin.ref";

/// The stand-in's card for this host, in a folder of its name in the
/// scene's place: in the gate, its stand-in image, as acceptance's cards
/// pin it (acceptance/give.rs `card_text`), so no computer pulls; else
/// apps/give/tests/standin's, busybox's.
pub(crate) fn standin(scene: &Scene) -> PathBuf {
    let dir = scene.scratch("cards").join(APP);
    std::fs::create_dir_all(&dir).unwrap();
    let card = repo().join("apps/give/tests/standin/compose.yaml");
    let text = match std::fs::read_to_string(STANDIN_REF) {
        Ok(image) => gate_card(image.trim()),
        Err(_) => std::fs::read_to_string(card).unwrap(),
    };
    std::fs::write(dir.join("compose.yaml"), text).unwrap();
    dir
}

/// The stand-in's card of the gate's `image`: `standin` its program, its
/// state the volume `data`, a line in `starts` each start.
fn gate_card(image: &str) -> String {
    format!(
        "services:
  web:
    image: {image}
    command: [\"--port\", \"8080\", \"--dir\", \"/data\", \"--save\"]
    volumes: [\"data:/data\"]
    ports: [\"8080:8080\"]
    healthcheck:
      test: [\"CMD\", \"wget\", \"-q\", \"-O\", \"/dev/null\", \"http://127.0.0.1:8080/starts\"]
      interval: 1s
      retries: 10
volumes:
  data: {{}}
x-svrngs:
  title: Stand-in
  about: A page that counts how often it has started.
  door: {{ port: 8080, protocol: http }}
  state: [data]
"
    )
}

/// Why no app can be kept in `scene`, or none: each of its people's
/// computers keeps a group's apps (people.rs `Scene::keeps_apps`), and
/// Podman answers here.
pub(crate) fn unkeeping(scene: &mut Scene) -> Option<String> {
    scene.keeps_apps().err().or_else(no_podman)
}

/// `who` brings Give to `group` (its id `id`) from the shelf on their home
/// page (carried.rs `bring`), and puts the card in `card` on Give's shelf
/// there as its author does, `svrngs card <card> --group <group>`.
pub(crate) async fn brings(scene: &Scene, who: &Person, id: &str, group: &str, card: &Path) {
    who.folder(id).await;
    who.on_home_page("/shelf", &json!([id, ["give"]])).await;
    let card = card.to_str().unwrap();
    let said = (scene.command(who, &["card", card, "--group", group], "")).await;
    assert!(
        said.contains(&format!("is on Give's shelf in {group}")),
        "{} puts {card} on Give's shelf in {group}: {said}",
        who.name
    );
}

/// Give turned on on `who`'s computer, as its person turns it on
/// (acceptance's computer.rs `lends_from_here`): Lend from this computer on
/// their home page (can-02ce7fa3e4e7), then their yes to Give's shelf in
/// `group` once their folder carries the card in `card` and they list Give
/// as carried (can-e71d529ac3eb).
pub(crate) async fn keeps(who: &Person, group: &str, card: &Path) {
    who.on_home_page("/run/lending", &json!(true)).await;
    let text = std::fs::read_to_string(card.join("compose.yaml")).unwrap();
    let shelf = who.folder(group).await.join("apps/give/cards.json");
    let carried = || {
        let read = std::fs::read(&shelf).ok();
        let read: Value = read
            .and_then(|r| serde_json::from_slice(&r).ok())
            .unwrap_or_default();
        (read.as_array().into_iter().flatten()).any(|e| e["text"] == text.as_str())
    };
    let lists = || async {
        let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
        (lends["lent"].as_array().into_iter().flatten()).any(|l| l["kind"] == "give")
    };
    let mut ready = false;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        ready = carried() && lists().await;
        if ready {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(
        ready,
        "{}'s folder carries the card on Give's shelf, and lists Give, within the hang guard; its log is {}",
        who.name,
        who.log().display()
    );
    who.on_home_page("/runs", &json!([group, "give"])).await;
}

/// Whether the stand-in runs on `who`'s computer now, as its person's
/// Podman says: its program named as svrngs names it there (custody/run.rs
/// `name`, `give-<app>` after the computer's labels), its containers by
/// that name's label (keep/render.rs `LABEL`).
pub(crate) fn runs(who: &Person) -> bool {
    let label = format!("label=svrngs.keep={}give-{APP}", who.labels);
    let filter = [
        "ps",
        "--quiet",
        "--filter",
        &label,
        "--filter",
        "status=running",
    ];
    let said = who.podman(&filter);
    assert!(
        said.status.success(),
        "{}'s podman ps: {}",
        who.name,
        String::from_utf8_lossy(&said.stderr)
    );
    !String::from_utf8_lossy(&said.stdout).trim().is_empty()
}

/// The steps the run's driver presses on `who`'s one page (house_rules.rs
/// `steps`): each step's words; a step that fails fails the scene.
pub(crate) async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    let last = done.last().cloned().unwrap_or(got.clone());
    let error = last["error"].as_str().unwrap_or_default();
    if got["failed"] == true
        && (error.contains(" ms") && error.contains("within") || error.contains("Timeout"))
    {
        panic!("{who}'s steps did not go as the scene says within their bound: {last:#}");
    }
    assert!(
        got["failed"] != true && got["errors"].as_array().is_none_or(|e| e.is_empty()),
        "{who}'s steps did not go as the scene says: {last:#}; the page's errors: {:#}",
        got["errors"]
    );
    done
}

/// The key of `who`'s computer in `group`, as their svrngs lists its people.
pub(crate) async fn computer_of(who: &Person, group: &str) -> String {
    let people = who.get(&format!("/v1/rail/people?namespace={group}")).await;
    let people = people["people"].as_array().cloned().unwrap_or_default();
    (people.iter())
        .find(|p| p["person"] == who.name.as_str() && p["device"] == "computer")
        .and_then(|p| p["key"].as_str().map(String::from))
        .expect("the person's computer is in the group")
}

/// Where `who`'s browser opens their own computer's copy of Give, as their
/// home page lists it: a write is signed by the computer the page is open
/// on (crates/svrngs-node/src/carried.rs `acts`), so Cy starts it there.
pub(crate) async fn give_at(who: &Person, group: &str) -> String {
    let key = computer_of(who, group).await;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
        let lends = lends["lent"].as_array().cloned().unwrap_or_default();
        let own = lends
            .iter()
            .find(|l| l["kind"] == "give" && l["key"] == key);
        if let Some(at) = own.and_then(|l| l["origin"].as_str()) {
            return at.to_string();
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{} lists no Give of its own within the hang guard; its log is {}",
        who.name,
        who.log().display()
    )
}

scene!(
    /// Planted, to be watched failing on the node: a computer starts what
    /// the record names another to keep (apps/give/fold/src/plan.rs `plan`,
    /// its `k.keeper == me` dropped), and Bo's computer, which keeps
    /// nothing, runs and lends the stand-in too.
    give
);
/// Why Podman can't run an app here, or none when it answers.
pub(crate) fn no_podman() -> Option<String> {
    let ready = std::process::Command::new("podman")
        .args(["info", "--format", "{{.Host.Security.Rootless}}"])
        .output();
    match ready {
        Ok(o) if o.status.success() => None,
        Ok(o) => Some(format!(
            "podman does not answer here: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Some(format!(
            "podman is not installed here ({e}), so no app can be kept"
        )),
    }
}

/// Elm made by `founder`, `member` joined by its link, Give brought by the
/// founder with the stand-in's card on its shelf, and turned on on both
/// computers: the two, and Elm's id.
pub(crate) async fn elm(scene: &Scene, founder: &str, member: &str) -> (Person, Person, String) {
    let (first, elm) = scene.founds(founder, "Elm").await;
    let second = scene.joins(member, &first.invites(&elm).await, "Elm").await;
    let card = standin(scene);
    brings(scene, &first, &elm, "Elm", &card).await;
    keeps(&first, &elm, &card).await;
    keeps(&second, &elm, &card).await;
    (first, second, elm)
}

async fn give(engine: Engine) {
    let mut scene = Scene::new("give", engine).await;
    if let Some(why) = unkeeping(&mut scene) {
        return scene.never_ran(&why);
    }
    let mut browsers = Browsers::driven(
        "demo/runs/canon/2026-10-17-house/people.mjs",
        engine,
        &[("cy", Engine::Chromium), ("bo", Engine::Chromium)],
    )
    .await;

    // Elm: Cy makes it; Bo joins by its link. Cy brings Give to Elm, and
    // each turns it on.
    let (cy, bo, elm) = elm(&scene, "Cy", "Bo").await;

    // Cy starts the stand-in for the group, on Cy's computer's own Give.
    let at = give_at(&cy, &elm).await;
    let poll = |re: &str| json!({ "poll": at.clone(), "re": re, "within": 60_000, "every": 2_000 });
    steps(
        &mut browsers,
        "cy",
        json!([
            { "goto": at },
            poll("Start it for the group"),
            { "click": "Start it for the group", "in": "Stand-in", "until": "kept by" },
            { "wait": "Stand-in · kept by your computer", "within": 10_000 },
        ]),
    )
    .await;

    // Bo reads who keeps it, and opens it through his own svrngs.
    let bos = give_at(&bo, &elm).await;
    steps(
        &mut browsers,
        "bo",
        json!([{ "goto": bos }, { "poll": bos, "re": "Stand-in · kept by Cy’s computer", "within": 60_000, "every": 2_000 }]),
    )
    .await;
    let lent = bo.lent_by(&elm, "Cy", APP).await;
    let starts = format!("{}starts", lent.trim_end_matches('/').to_string() + "/");
    let done = steps(
        &mut browsers,
        "bo",
        json!([{ "goto": starts }, { "poll": starts, "re": r"\d{2}:\d{2}:\d{2}", "within": 180_000, "every": 2_000 }]),
    )
    .await;
    eprintln!(
        "Bo opens the stand-in Cy's computer keeps: {:#}",
        done.last().cloned().unwrap_or_default()
    );

    // Only Cy's computer lends it: Bo's lists no stand-in of its own.
    let lends = bo.get(&format!("/v1/lends?namespace={elm}")).await;
    let lenders: Vec<_> = (lends["lent"].as_array().into_iter().flatten())
        .filter(|l| l["name"] == APP)
        .map(|l| l["person"].clone())
        .collect();
    assert_eq!(
        lenders,
        [json!("Cy")],
        "one copy, lent by the computer that keeps it: {lends:#}"
    );
    assert!(
        !runs(&bo),
        "Bo's computer, which keeps nothing, runs nothing"
    );
}
