//! Give scenes 4 and 5 (GIVE.md §3): a returning keeper keeps its state as a copy anyone may start, so none is
//! lost. Dee writes what Give's page writes.

use std::time::Duration;

use serde_json::{json, Value};

use crate::give::{elm, give_at, runs, unkeeping, APP};
use crate::give_move::lenders;
use crate::harness::Engine;
use crate::people::{Person, Scene};

/// Seconds between Bo's copies of the stand-in (custody/run.rs `every`, by GIVE_TEST_EVERY): one copy reaches Dee
/// before the power cut, no second begun.
const EVERY: u64 = 30;

/// How often, and how many times, a lend's or the record's change is looked for: the 180 s the page's driver gave.
const LOOK: (Duration, u32) = (Duration::from_secs(2), 90);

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

/// `path` at `origin` on `who`'s computer, asked as them (creator.rs `app_request`), `body` posted: status and answer.
async fn at(who: &Person, origin: &str, path: &str, body: Option<&Value>) -> (u16, String) {
    let url = reqwest::Url::parse(origin).unwrap();
    let port = url.port().unwrap();
    let token = std::fs::read_to_string(who.home.join(".svrngs/token")).unwrap();
    let host = format!("{}:{port}", url.host_str().unwrap());
    let ask = axum::http::Request::builder()
        .uri(url.join(path).unwrap().path())
        .header("host", host);
    let ask = match body {
        Some(body) => (ask.method("POST"))
            .header("content-type", "application/json")
            .body(body.to_string()),
        None => ask.body(String::new()),
    };
    let to = ([127, 0, 0, 1], port).into();
    let reply = svrngs_node::node::as_you_at(to, token.trim(), ask.unwrap()).await;
    let said = String::from_utf8_lossy(reply.body()).into_owned();
    (reply.status().as_u16(), said)
}

/// `op` written in the group from `who`'s computer's Give at `give`, as its page writes it (`write`, `svrngs/acts`).
async fn writes(who: &Person, give: &str, op: Value) {
    let (status, said) = at(who, give, "svrngs/acts", Some(&json!({ "op": op }))).await;
    assert!(
        (200..300).contains(&status),
        "{}'s Give writes {op}: {status} {said}",
        who.name
    );
}

/// The stand-in card's version on Give's shelf in `group`, as `who`'s folder carries it (the page's `cards.json`).
async fn version(who: &Person, group: &str) -> String {
    let shelf = who.folder(group).await.join("apps/give/cards.json");
    let cards: Value = serde_json::from_slice(&std::fs::read(shelf).unwrap()).unwrap();
    let card = (cards.as_array().into_iter().flatten()).find(|c| c["kind"] == APP);
    let version = card.and_then(|c| c["version"].as_str());
    version
        .expect("the stand-in is on Give's shelf")
        .to_string()
}

/// Whether `line` holds a time of day, `hh:mm:ss`, as `date` writes each of the stand-in's starts (compose.yaml).
fn stamp(line: &str) -> bool {
    line.as_bytes().windows(8).any(|b| {
        (0..8).all(|i| match i % 3 {
            2 => b[i] == b':',
            _ => b[i].is_ascii_digit(),
        })
    })
}

/// The stand-in's starts as `who` opens it at `lent`; each start adds its line before it answers (give_move.rs).
async fn starts(who: &Person, lent: &str) -> Vec<String> {
    let mut said = (0, String::new());
    for _ in 0..LOOK.1 {
        said = at(who, lent, "starts", None).await;
        let lines: Vec<String> = (said.1.lines().map(str::trim))
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        if said.0 == 200 && lines.first().is_some_and(|l| stamp(l)) {
            return lines;
        }
        tokio::time::sleep(LOOK.0).await;
    }
    panic!(
        "{} opens no start of the stand-in at {lent}: {said:?}",
        who.name
    )
}

/// The `give/<kind>` acts `by` wrote, as `who`'s record lists them, oldest first.
async fn acts(who: &Person, group: &str, kind: &str, by: &str) -> Vec<Value> {
    let log = who.get(&format!("/v1/rail/log?namespace={group}")).await;
    let kind = format!("give/{kind}");
    (log["ops"].as_array().into_iter().flatten())
        .filter(|o| o["payload"]["kind"] == kind.as_str() && o["person"] == by)
        .cloned()
        .collect()
}

/// `by`'s copy of its keeping `over` past the act `after` in `who`'s record: what it had once another kept the app.
async fn had(who: &Person, group: &str, by: &str, (over, after): (&str, &str)) -> Value {
    for _ in 0..LOOK.1 {
        let log = who.get(&format!("/v1/rail/log?namespace={group}")).await;
        let ops = log["ops"].as_array().cloned().unwrap_or_default();
        let since = ops.iter().skip_while(|o| o["id"] != after).skip(1);
        let mut copies =
            since.filter(|o| o["payload"]["kind"] == "give/copied" && o["person"] == by);
        if let Some(c) = copies.find(|c| c["payload"]["over"] == over) {
            return c["payload"].clone();
        }
        tokio::time::sleep(LOOK.0).await;
    }
    panic!(
        "{}'s record lists no copy of {by}'s keeping {over} after {after}",
        who.name
    )
}

/// Once `who`'s computer said it can keep apps (its `ready`): Give's page offers a start only then (index.js `canKeep`),
/// as one before is refused.
async fn ready(who: &Person, group: &str) {
    for _ in 0..crate::people::tries(LOOK.0) {
        if !acts(who, group, "ready", &who.name).await.is_empty() {
            return;
        }
        tokio::time::sleep(LOOK.0).await;
    }
    panic!(
        "{}'s computer never said it can keep apps; its log is {}",
        who.name,
        who.log().display()
    )
}

/// The id of the last `give/<kind>` act `by` wrote, as `who`'s record lists it.
async fn last(who: &Person, group: &str, kind: &str, by: &str) -> String {
    let said = acts(who, group, kind, by).await;
    let id = said.last().and_then(|o| o["id"].as_str());
    id.unwrap_or_else(|| panic!("{}'s record has no {kind} of {by}'s", who.name))
        .to_string()
}

/// Dee's computer keeps the stand-in from `copy` over the keeping `over`, as Give's page writes it (`take`).
fn taken(copy: &Value, over: &str) -> Value {
    let (card, from, sum) = (&copy["card"], &copy["from"], &copy["sum"]);
    json!({ "kind": "taken", "app": APP, "card": card, "over": over, "from": from, "sum": sum, "agreed": false })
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
async fn changed(dee: &Person, group: &str, not: &[String]) -> Vec<String> {
    for _ in 0..60 {
        let on_dees = dee.lent_by(group, "Dee", APP).await;
        let now = starts(dee, &on_dees).await;
        if now != not {
            return now;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    panic!("the stand-in on Dee's computer still shows {not:?}")
}

scene!(
    /// Planted, to watch on the node: a returning computer starting before hearing (plan.rs `unheard` made `false`).
    give_gone
);
async fn give_gone(engine: Engine) {
    let mut scene = Scene::new("give_gone", engine).await;
    if let Some(why) = unkeeping(&mut scene) {
        return scene.never_ran(&why);
    }

    // Elm: Dee makes it; Bo joins by its link. Dee brings Give, and each
    // turns it on.
    scene.sets("Bo", "GIVE_TEST_EVERY", &EVERY.to_string());
    let (dee, mut bo, elm) = elm(&scene, "Dee", "Bo").await;

    // Bo starts it for the group, as "Start it for the group" writes it; Dee opens it on Bo's computer.
    let (bos, dees) = (give_at(&bo, &elm).await, give_at(&dee, &elm).await);
    let card = version(&bo, &elm).await;
    ready(&bo, &elm).await;
    let start = json!({ "kind": "started", "app": APP, "card": card, "agreed": false });
    writes(&bo, &bos, start).await;
    let on_bos = dee.lent_by(&elm, "Bo", APP).await;
    let bo_had = starts(&dee, &on_bos).await;
    lenders(&dee, &elm, &["Bo"]).await;

    // Bo's computer copies it, and the copy reaches Dee's whole.
    let (bos_folder, dees_folder) = (bo.folder(&elm).await, dee.folder(&elm).await);
    let mut copy = None;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let said = acts(&dee, &elm, "copied", "Bo").await;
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
            acts(&bo, &elm, "copied", "Bo").await
        )
    };
    eprintln!("Bo's copy {copy} is whole on Dee's computer");

    // Bo's power is cut: svrngs and app stop at once.
    bo.cut_power().await;
    let said = acts(&dee, &elm, "copied", "Bo").await;
    let newest = said
        .last()
        .map(|c| c["payload"].clone())
        .unwrap_or_default();
    assert_eq!(
        newest["from"].as_str(),
        Some(copy.as_str()),
        "the copy Dee is offered is the one that reached Dee's computer"
    );

    // Fifteen minutes on, Dee's page asks to keep it (page.test.mjs's); Dee keeps it here from Bo's newest copy.
    let over = newest["over"].as_str().unwrap_or_default().to_string();
    writes(&dee, &dees, taken(&newest, &over)).await;

    // Dee's computer starts it from Bo's copy: Bo's start, and Dee's.
    let on_dees = dee.lent_by(&elm, "Dee", APP).await;
    let dee_had = starts(&dee, &on_dees).await;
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
    let had_bytes = std::fs::read_to_string(&log).unwrap_or_default().len();
    bo.boots().await;
    let first = first_step(&log, had_bytes).await;
    dee.lid(false);
    assert!(
        first.contains("step=Wait"),
        "Bo's svrngs, back, waits to hear from Elm before it starts anything: {first}"
    );
    // What Bo's computer had is listed to start instead, on both computers; Dee's keeps it, on both.
    let deesk = last(&dee, &elm, "taken", "Dee").await;
    let bos_had = had(&bo, &elm, "Bo", (&over, &deesk)).await;
    let theirs = had(&dee, &elm, "Bo", (&over, &deesk)).await;
    assert_eq!(
        bos_had, theirs,
        "Dee's record lists the copy Bo's computer had"
    );
    lenders(&bo, &elm, &["Dee"]).await;
    lenders(&dee, &elm, &["Dee"]).await;
    assert!(!runs(&bo), "Bo's computer, back, runs nothing");
    let on_dees = dee.lent_by(&elm, "Dee", APP).await;
    let still = starts(&dee, &on_dees).await;
    assert_eq!(
        still, dee_had,
        "Dee's state is untouched by Bo's coming back: nothing merged"
    );

    // Dee starts what Bo's computer had instead ("Start instead"): Bo's start, then this one; Dee's own state since
    // is kept as Dee's computer had it.
    writes(&dee, &dees, taken(&theirs, &deesk)).await;
    let instead = last(&dee, &elm, "taken", "Dee").await;
    had(&dee, &elm, "Dee", (&deesk, &instead)).await;
    let now = changed(&dee, &elm, &dee_had).await;
    eprintln!("Dee starts what Bo's computer had instead: {now:?}");
    assert_eq!(
        now.get(..1),
        Some(&bo_had[..]),
        "started from what Bo's had: {now:?}"
    );
    assert_eq!(now.len(), bo_had.len() + 1, "and one start more: {now:?}");
}
