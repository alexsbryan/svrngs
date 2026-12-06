//! Give scene 1 (GIVE.md §3, §7a): Cy starts the stand-in for Elm and Bo opens it; an app is lent only by the computer
//! the record names to keep it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::{repo, Engine};
use crate::people::{Browsers, Person, Scene};

/// The stand-in's name on Give's shelf: its card's folder.
pub(crate) const APP: &str = "standin";

/// The gate image's stand-in image reference, digest included (scripts/gate/Containerfile), which every computer's
/// Podman reads with no pull.
const STANDIN_REF: &str = "/usr/lib/svrngs-gate/standin.ref";

/// The stand-in's card for this host: in the gate its pinned image (give.rs `card_text`), so nothing pulls; else
/// busybox's (apps/give/tests/standin).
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

/// Why no app can be kept in `scene`, or none: every person's computer keeps a group's apps (people.rs
/// `Scene::keeps_apps`) and Podman answers.
pub(crate) fn unkeeping(scene: &mut Scene) -> Option<String> {
    scene.keeps_apps().err().or_else(no_podman)
}

/// `who` brings Give to `group` from their home page's shelf (carried.rs `bring`) and puts `card` on Give's shelf with
/// `svrngs card <card> --group`.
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

/// Give turned on for `who`, as acceptance's `lends_from_here`: Lend from this computer (can-02ce7fa3e4e7), then yes to
/// Give's shelf (can-e71d529ac3eb).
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

/// Whether the stand-in runs on `who`'s computer, by Podman: containers labelled for `give-<app>` after the computer's
/// labels (custody/run.rs `name`).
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

/// Where `who`'s browser opens their computer's Give: a write is signed by the computer the page is open on (carried.rs
/// `acts`), so Cy starts it there.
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
    /// Planted, to watch fail on the node: plan.rs `plan` without `k.keeper == me`, so Bo's computer, keeping nothing,
    /// runs and lends the stand-in too.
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

/// Elm made by `founder`, `member` joined by link, Give brought with the stand-in's card and turned on on both: the two
/// people and Elm's id.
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
