//! Give scenes 4 and 5 (GIVE.md §3): a returning keeper keeps its state apart as a copy anyone may start, so one copy
//! runs and none is lost.

use std::time::Duration;

use serde_json::{json, Value};

use crate::give::{elm, give_at, runs, steps, unkeeping, APP};
use crate::give_move::{lenders, starts};
use crate::harness::Engine;
use crate::people::{Browsers, Person, Scene};

/// apps/give/fold `GONE`, in milliseconds, and a minute past it: how far
/// ahead Dee's page reads its clock. The scenes link no part of Give.
const GONE: u64 = 15 * 60 * 1000;

/// Seconds between Bo's copies of the stand-in (custody/run.rs `every`, by GIVE_TEST_EVERY): one copy reaches Dee
/// before the power cut, no second begun.
const EVERY: u64 = 30;

/// The first stand-in step svrngs's traces in `log` say past `had` bytes, its custody's first since the computer came
/// back; colour escapes stripped.
async fn first_step(log: &std::path::Path, had: usize) -> String {
    let said = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        let ours = format!("app: \"{APP}\"");
        loop {
            let read = std::fs::read_to_string(log).unwrap_or_default();
            let read = uncoloured(read.get(had..).unwrap_or_default());
            let mut steps = read.lines().filter(|l| l.contains("custody: a step step="));
            if let Some(step) = steps.find(|l| l.contains(&ours)) {
                return step.to_string();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    said.await
        .expect("Bo's svrngs took a step for the stand-in within the hang guard")
}

/// `text` without the escapes that colour a terminal's text (`ESC [ ... m`).
fn uncoloured(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("\u{1b}[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        rest = after.find('m').map_or("", |end| &after[end + 1..]);
    }
    out.push_str(rest);
    out
}

/// Bo's computer's copies of the stand-in, as `who`'s record lists them.
async fn copies(who: &Person, group: &str) -> Vec<Value> {
    let log = who.get(&format!("/v1/rail/log?namespace={group}")).await;
    (log["ops"].as_array().into_iter().flatten())
        .filter(|o| o["payload"]["kind"] == "give/copied" && o["person"] == "Bo")
        .cloned()
        .collect()
}

/// Whether the copy at `from` in the group's folder is whole on `there`,
/// file for file as `here` wrote it.
fn whole(here: &std::path::Path, there: &std::path::Path, from: &str) -> bool {
    let Ok(files) = std::fs::read_dir(here.join(from)) else {
        return false;
    };
    files.flatten().all(|f| {
        let theirs = there.join(from).join(f.file_name());
        std::fs::read(f.path())
            .ok()
            .is_some_and(|b| std::fs::read(theirs).ok() == Some(b))
    })
}

/// The stand-in's starts on Dee's computer, once they are not `not`.
async fn changed(
    browsers: &mut Browsers,
    dee: &Person,
    group: &str,
    not: &[String],
) -> Vec<String> {
    for _ in 0..60 {
        let on_dees = dee.lent_by(group, "Dee", APP).await;
        let now = starts(browsers, "dee", &on_dees).await;
        if now != not {
            return now;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    panic!("the stand-in on Dee's computer still shows {not:?}")
}

scene!(
    /// Planted: the page never saying a computer stopped answering (index.js `takeover`); to watch on the node: a
    /// returning computer starting before hearing.
    give_gone
);
async fn give_gone(engine: Engine) {
    let mut scene = Scene::new("give_gone", engine).await;
    if let Some(why) = unkeeping(&mut scene) {
        return scene.never_ran(&why);
    }
    let mut browsers = Browsers::driven(
        "crates/svrngs/tests/scenes/drivers/house.mjs",
        engine,
        &[("dee", Engine::Chromium), ("bo", Engine::Chromium)],
    )
    .await;

    // Elm: Dee makes it; Bo joins by its link. Dee brings Give, and each
    // turns it on.
    scene.sets("Bo", "GIVE_TEST_EVERY", &EVERY.to_string());
    let (dee, mut bo, elm) = elm(&scene, "Dee", "Bo").await;

    // Bo starts it for the group; Dee opens it on Bo's computer.
    let bos = give_at(&bo, &elm).await;
    let dees = give_at(&dee, &elm).await;
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bos },
            { "poll": bos, "re": "Start it for the group", "within": 60_000, "every": 2_000 },
            { "click": "Start it for the group", "in": "Stand-in", "until": "Stand-in · kept by your computer" },
        ]),
    )
    .await;
    let on_bos = dee.lent_by(&elm, "Bo", APP).await;
    let bo_had = starts(&mut browsers, "dee", &on_bos).await;

    // Bo's computer copies it, and the copy reaches Dee's whole.
    let (bos_folder, dees_folder) = (bo.folder(&elm).await, dee.folder(&elm).await);
    let mut copy = None;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let said = copies(&dee, &elm).await;
        let from = said
            .last()
            .and_then(|c| c["payload"]["from"].as_str())
            .map(String::from);
        if let Some(from) = from.filter(|f| whole(&bos_folder, &dees_folder, f)) {
            copy = Some(from);
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let Some(copy) = copy else {
        panic!(
            "no copy of Bo's reached Dee's computer whole within the hang guard; Bo's says {:#?}",
            copies(&bo, &elm).await
        )
    };
    eprintln!("Bo's copy {copy} is whole on Dee's computer");

    // Bo's power is cut: browser, svrngs and app stop at once. (Give's page left open with svrngs down throws "Failed
    // to fetch" each round: a finding.)
    steps(&mut browsers, "bo", json!([{ "goto": "about:blank" }])).await;
    bo.cut_power().await;
    let said = copies(&dee, &elm).await;
    let newest = said.last().and_then(|c| c["payload"]["from"].as_str());
    assert_eq!(
        newest,
        Some(copy.as_str()),
        "the copy Dee is offered is the one that reached Dee's computer"
    );

    // Fifteen minutes on, Dee is asked and keeps it here; Bo's copy is already in Dee's record, so the page says Bo's
    // computer stopped answering.
    let read = steps(
        &mut browsers,
        "dee",
        json!([
            { "clock": GONE + 60_000 },
            { "goto": dees },
            { "poll": dees, "re": "Stand-in · kept by Bo’s computer", "within": 60_000, "every": 2_000 },
        ]),
    )
    .await;
    let row = read
        .last()
        .and_then(|d| d["text"].as_str())
        .unwrap_or_default();
    let asked = [
        "Stand-in’s computer hasn’t answered since ",
        ". You have a copy from ",
        ". Keep it here?",
    ];
    assert!(
        asked.iter().all(|w| row.contains(w)),
        "Dee's page, fifteen minutes on, asks Dee to keep it: {row}"
    );
    steps(
        &mut browsers,
        "dee",
        json!([
            { "click": "Keep it here", "in": "Stand-in", "until": "Stand-in · kept by your computer" },
            { "clock": 0 },
        ]),
    )
    .await;

    // Dee's computer starts it from Bo's copy: Bo's start, and Dee's.
    let on_dees = dee.lent_by(&elm, "Dee", APP).await;
    let dee_had = starts(&mut browsers, "dee", &on_dees).await;
    eprintln!("Dee keeps the stand-in from Bo's copy: {dee_had:?}");
    assert_eq!(
        dee_had.get(..bo_had.len()),
        Some(&bo_had[..]),
        "Dee's computer starts from Bo's copy: {dee_had:?}, Bo's {bo_had:?}"
    );
    lenders(&dee, &elm, &["Dee"]).await;

    // Bo's computer back lends and starts nothing, keeping its state as a listed copy; Dee's lid stays shut till Bo's
    // first step, so that step is the wait.
    dee.lid(true);
    let log = bo.log();
    let had = std::fs::read_to_string(&log).unwrap_or_default().len();
    bo.boots().await;
    let first = first_step(&log, had).await;
    dee.lid(false);
    assert!(
        first.contains("step=Wait"),
        "Bo's svrngs, back, waits to hear from Elm before it starts anything: {first}"
    );
    let bos = give_at(&bo, &elm).await;
    steps(
        &mut browsers,
        "bo",
        json!([{ "poll": bos, "re": r"Stand-in · kept by Dee’s computer[\s\S]*Stand-in as your computer had it at \d{2}:\d{2}", "within": 180_000, "every": 2_000 }]),
    )
    .await;
    steps(
        &mut browsers,
        "dee",
        json!([{ "poll": dees, "re": r"Stand-in · kept by your computer[\s\S]*Stand-in as Bo’s computer had it at \d{2}:\d{2}", "within": 120_000, "every": 2_000 }]),
    )
    .await;
    lenders(&dee, &elm, &["Dee"]).await;
    assert!(!runs(&bo), "Bo's computer, back, runs nothing");
    let on_dees = dee.lent_by(&elm, "Dee", APP).await;
    let still = starts(&mut browsers, "dee", &on_dees).await;
    assert_eq!(
        still, dee_had,
        "Dee's state is untouched by Bo's coming back: nothing merged"
    );

    // Dee starts what Bo's computer had instead: Bo's start, then this one;
    // and Dee's own state since is kept, as Dee's computer had it.
    steps(
        &mut browsers,
        "dee",
        json!([
            { "goto": dees },
            { "click": "Start instead", "in": "Stand-in", "until": "Stand-in · kept by your computer" },
            { "poll": dees, "re": r"Stand-in as Bo’s computer had it at \d{2}:\d{2}[\s\S]*Stand-in as your computer had it at \d{2}:\d{2}|Stand-in as your computer had it at \d{2}:\d{2}[\s\S]*Stand-in as Bo’s computer had it", "within": 180_000, "every": 2_000 },
        ]),
    )
    .await;
    let now = changed(&mut browsers, &dee, &elm, &dee_had).await;
    eprintln!("Dee starts what Bo's computer had instead: {now:?}");
    assert_eq!(
        now.get(..1),
        Some(&bo_had[..]),
        "started from what Bo's had: {now:?}"
    );
    assert_eq!(now.len(), bo_had.len() + 1, "and one start more: {now:?}");
}
