//! House access demo 3 (HOUSE_ACCESS_RIGOR.md §3): Sam's printer takes commands only with Makerspace's yes too.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::Engine;
use crate::house_rules::rules_at;
use crate::people::{Browsers, Person, Scene};

const DRIVER: &str = "crates/svrngs/tests/scenes/hold.mjs";
const HOUSE: &str = "House";
const MAKER: &str = "Makerspace";

async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Value {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    assert_ne!(got["failed"], true, "{who}'s browser: {got:#}");
    got
}

/// Each line of the printer's log: what ran, what it dropped and why.
fn effects(log: &std::path::Path) -> Vec<Value> {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn ran(log: &std::path::Path) -> usize {
    effects(log).iter().filter(|e| e["ran"].is_string()).count()
}

/// Kim's command, retried while the answer is not `want` (the house's record reaches Sam's computer by sync): the last
/// status and answer.
async fn command(kim: &Person, origin: &str, want: u16, celsius: i64) -> (u16, Value) {
    let mut got = (0, Value::Null);
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        got = (kim.on_lend_response(
            origin,
            "/ops/v1/set_temperature",
            &json!({ "celsius": celsius }),
        ))
        .await;
        if got.0 == want {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    got
}

/// `who` agrees on their own House rules `page` to `n` proposals, one press a load: the buttons are a proposal's own.
async fn agrees(browsers: &mut Browsers, who: &str, page: &str, n: usize) {
    for _ in 0..n {
        let press = json!([
            { "poll": page, "re": "Agree Object", "within": 60_000, "every": 2_000 },
            { "click": "Agree", "until": "Saved\\." },
        ]);
        steps(browsers, who, press).await;
    }
}

/// Kim's command refused, retried while a house's withdrawal syncs (those sent meanwhile ran), then once more refused: the effects then.
async fn refused(kim: &Person, origin: &str, log: &std::path::Path, why: &str) -> usize {
    let (no, said) = command(kim, origin, 403, 240).await;
    let had = ran(log);
    let again = command(kim, origin, 403, 240).await;
    assert_eq!(
        (no, again.0, ran(log)),
        (403, 403, had),
        "{why}: refused, nothing sent: {said}"
    );
    had
}

async fn status(kim: &Person, origin: &str) -> u16 {
    kim.on_lend_get(&format!("{}/status", origin.trim_end_matches('/')), "")
        .await
        .0
}

scene!(airlock);
async fn airlock(engine: Engine) {
    let scene = Scene::new("airlock", engine).await;
    let built = std::process::Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "airlock-sim"])
        .current_dir(crate::harness::repo())
        .status();
    assert!(built.is_ok_and(|s| s.success()), "airlock-sim builds");
    // The printer's sensor: a measured temperature, fresh while `fresh` holds, written as the simulator reads it.
    let (sensor, log) = (scene.scratch("sensor"), scene.scratch("printer.jsonl"));
    let (celsius, fresh) = (
        Arc::new(AtomicI64::new(200)),
        Arc::new(AtomicBool::new(true)),
    );
    let _sensing = tokio::spawn({
        let (sensor, celsius, fresh) = (sensor.clone(), celsius.clone(), fresh.clone());
        async move {
            loop {
                if fresh.load(Ordering::SeqCst) {
                    let at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap();
                    let line = format!("{} {}", celsius.load(Ordering::SeqCst), at.as_secs());
                    let _ = std::fs::write(&sensor, line);
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    });
    let port = crate::people::offered_port().to_string();
    let _printer =
        tokio::process::Command::new(crate::harness::repo().join("target/debug/airlock-sim"))
            .args(["--listen", &port])
            .arg("--sensor")
            .arg(&sensor)
            .arg("--log")
            .arg(&log)
            .stdout(std::fs::File::create(scene.scratch("printer.out")).unwrap())
            .kill_on_drop(true)
            .spawn()
            .unwrap();

    let people = [("sam", engine), ("cy", engine), ("dee", engine)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let kim = scene.joins("Kim", &sam.invites(&house).await, HOUSE).await;
    // Bo may check its status but no command: Sam ticks Kim alone when he asks the house.
    let bo = scene.joins("Bo", &sam.invites(&house).await, HOUSE).await;
    let (cy, maker) = scene.founds("Cy", MAKER).await;
    let dee = scene.joins("Dee", &cy.invites(&maker).await, MAKER).await;
    let sam = scene
        .again(sam, &["join", &cy.invites(&maker).await, "--as", "Sam"])
        .await;
    sam.group_named(MAKER).await;
    sam.group_named(HOUSE).await;

    // Makerspace brings House rules, decides by most of it, and approves commands only when everyone agrees.
    let label = |app: &str| format!("#home label:has-text('{app}') input");
    steps(
        &mut browsers,
        "cy",
        json!([
            { "goto": cy.group_page(&maker) },
            { "unfold": "details:has(> summary:has-text('Add an app'))" },
            { "check": label("House rules") },
            { "click": format!("Bring the ticked ones to {MAKER}"), "until": "You brought" },
        ]),
    )
    .await;
    let shelf = |who: &Person| json!({ "poll": who.group_page(&maker), "re": "House rules", "within": 60_000, "every": 2_000 });
    steps(&mut browsers, "cy", json!([shelf(&cy)])).await;
    steps(&mut browsers, "cy", json!([
        { "goto": rules_at(&cy, &maker).await },
        { "wait": r"How does your house decide its rules\?", "within": 60_000 },
        { "check": "input[name=way][value=most]" },
        { "click": "Make this how your house decides", "until": r"How your house decides\n" },
        { "check": "input[name=room][value=everyone]" },
        { "click": "Make this how your house approves commands", "until": "Approve commands on shared things this way" },
    ])).await;
    steps(&mut browsers, "dee", json!([shelf(&dee)])).await;
    let dee_rules = rules_at(&dee, &maker).await;
    steps(&mut browsers, "dee", json!([
        { "poll": dee_rules, "re": "Approve commands on shared things this way", "within": 60_000, "every": 2_000 },
        { "click": "Agree", "until": "Each command is approved on its own", "within": 60_000 },
    ])).await;

    // Sam lends the printer to House from a blank share; its review asks whose agreement its commands need.
    let row = format!("#running li:has-text('localhost:{port}')");
    let field = |name: &str| format!("{row} [name=\"{name}\"]");
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=share", sam.home_page()) },
        { "click": "Find apps here", "until": "Running here", "within": 60_000 },
        { "fill": "#share-source", "value": format!(":{port}") },
        { "unfold": format!("{row} details") },
        { "fill": field("name"), "value": "printer" },
        { "fill": field("kind"), "value": "airlock" },
        { "check": format!("{row} label:has-text(\"{HOUSE}\") input") },
        { "pick": "^Review", "at": row, "until": "More settings", "within": 60_000 },
        // Whose agreement its commands also need is folded away: lending it yourself is the common way, and asks none.
        { "unfold": format!("{row} details:has(> summary:text-is(\"More settings\"))") },
        // The second Makerspace box: the first says who can open it, this one whose agreement its commands need.
        { "check": format!("{row} label:has-text(\"{MAKER}\") input >> nth=1") },
        { "shot": "airlock-share", "say": "Sam lends the printer to House; its commands also need Makerspace's agreement.", "at": row },
        { "click": "Yes, lend it", "at": row, "until": format!("Lent to {HOUSE}\\."), "within": 60_000 },
    ])).await;
    let origin = kim.lent_by(&house, "Sam", "printer").await;
    let mut report = json!({ "scene": "house-access-airlock", "bars": {} });

    // Before Makerspace agrees: Kim's command is refused at the door and nothing reaches the printer; status reads go on.
    let (no, said) = command(&kim, &origin, 403, 240).await;
    assert_eq!((no, ran(&log)), (403, 0), "before the house agrees: {said}");
    assert_eq!(status(&kim, &origin).await, 200, "status reads go on");

    // Sam copies the request his lend's page gives him into Makerspace's House rules, proposes it, and puts it to them.
    let got = steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": format!("{}?view=computer&lend=printer", sam.home_page()) },
            { "read": "#lent.lend label:has-text('About Kim') input[readonly]" },
        ]),
    )
    .await;
    let request = got["done"][1]["value"]
        .as_str()
        .expect("the request about Kim on Sam's lend page")
        .to_string();
    // Only whom it asks about crosses into Makerspace's app (house-review): Kim, never Bo's name or key.
    let (bo_person, kim_person) = (
        crate::mixed::keys(&sam, &house, "Bo").await.1,
        crate::mixed::keys(&sam, &house, "Kim").await.1,
    );
    let people: Value = serde_json::from_str::<Value>(&request).unwrap()["people"].clone();
    assert_eq!(
        people,
        json!([{ "key": kim_person, "name": "Kim" }]),
        "{request}"
    );
    assert!(
        !request.contains(&bo_person) && !request.contains("\"Bo\""),
        "{request}"
    );
    let sam_rules = rules_at(&sam, &maker).await;
    // Its picture is of the first ask alone: the second, after the withdrawal, is the same page again.
    let ask = |words: &str, shot: &str| {
        json!([
            { "poll": sam_rules, "re": "A request from something you lend", "within": 60_000, "every": 2_000 },
            { "fill": "#request", "value": words },
            { "click": "Show this request", "until": "Propose this to your house" },
        { "check": "#app label:has-text('Kim') input" },
        { "check": "#app label:has-text('set temperature') input" },
            { "shot": shot, "say": "Sam pastes the request into Makerspace's House rules and reads it in words.", "at": "#app" },
            { "click": "Propose this to your house", "until": "isn’t before your house yet", "within": 60_000 },
            { "click": "Put it before your house", "until": "Saved\\.", "within": 60_000 },
        ])
    };
    steps(&mut browsers, "sam", ask(&request, "airlock-ask")).await;
    for (who, page) in [
        ("cy", rules_at(&cy, &maker).await),
        ("dee", dee_rules.clone()),
    ] {
        agrees(&mut browsers, who, &page, 1).await;
    }
    let (yes, said) = command(&kim, &origin, 200, 240).await;
    assert_eq!(
        (yes, ran(&log)),
        (200, 1),
        "both approvals, a fresh cool reading: one command, one effect: {said}"
    );
    // Bo, in House but not chosen: his command refused, nothing sent; his status read goes on.
    let on_bo = bo.lent_by(&house, "Sam", "printer").await;
    let (no, said) = bo
        .on_lend_response(
            &on_bo,
            "/ops/v1/set_temperature",
            &json!({ "celsius": 240 }),
        )
        .await;
    assert_eq!((no, ran(&log)), (403, 1), "Bo, not chosen: {said}");
    assert_eq!(status(&bo, &on_bo).await, 200, "Bo reads its status");
    report["bars"]["approved"] = json!({ "verdict": "passed", "status": yes, "effects": 1 });
    // What each reads of it: Makerspace, who asks for whom by name; Sam, on his lend's page, that it agreed.
    let lend_page = format!("{}?view=computer&lend=printer", sam.home_page());
    let read =
        |url: &str, re: &str| json!({ "poll": url, "re": re, "within": 60_000, "every": 2_000 });
    steps(&mut browsers, "cy", json!([read(&rules_at(&cy, &maker).await, "Approved: Sam asks that Kim \\(…[0-9a-f]{6}\\) may set temperature"),
        { "shot": "airlock-approved-rules", "say": "Makerspace reads what it approved: Sam asks that Kim may set the temperature.", "at": "#app" }])).await;
    steps(&mut browsers, "sam", json!([read(&lend_page, &format!("{MAKER} agreed: Kim may set temperature")),
        { "shot": "airlock-agreed", "say": "Sam's lend page says Makerspace agreed.", "at": format!("#lent.lend >> text=/{MAKER} agreed: Kim may set temperature/"), "block": "end" }])).await;

    // Makerspace's approval withdrawn alone: refused at the door, nothing sent; status reads go on.
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": sam_rules.clone() },
            { "click": "Propose withdrawing it", "until": "Withdraw: " },
        ]),
    )
    .await;
    for (who, page) in [
        ("cy", rules_at(&cy, &maker).await),
        ("dee", dee_rules.clone()),
    ] {
        agrees(&mut browsers, who, &page, 1).await;
    }
    let had = refused(&kim, &origin, &log, "the house's approval withdrawn").await;
    assert_eq!(status(&kim, &origin).await, 200, "status reads go on");
    steps(
        &mut browsers,
        "sam",
        json!([read(
            &lend_page,
            &format!(
                "^(?![\\s\\S]*{MAKER} agreed: Kim)[\\s\\S]*{MAKER} must also agree before Kim"
            )
        )]),
    )
    .await;
    // Approved again, through the same path.
    steps(&mut browsers, "sam", ask(&request, "asked-again")).await;
    for (who, page) in [
        ("cy", rules_at(&cy, &maker).await),
        ("dee", dee_rules.clone()),
    ] {
        agrees(&mut browsers, who, &page, 1).await;
    }
    let (yes, said) = command(&kim, &origin, 200, 240).await;
    assert_eq!((yes, ran(&log)), (200, had + 1), "approved again: {said}");
    report["bars"]["house_withdrawal"] =
        json!({ "verdict": "passed", "withdrawn": 403, "restored": 200 });

    // Sam's own yes withdrawn alone (House unticked on his lend's page): refused; restored, heard again.
    let page = format!("{}?view=computer&lend=printer", sam.home_page());
    let tick = format!("#lent.lend label:has-text(\"{HOUSE}\") input");
    // Each save waits for the page to read the lend again (lend-change.js `again`), so no command of Kim's races it.
    let paused = "paused, no group can open it";
    let who = |on: bool| match on {
        true => json!([{ "goto": page }, { "check": tick },
            { "click": "Save who can open this", "until": format!("^(?![\\s\\S]*{paused})") }]),
        false => json!([{ "goto": page }, { "uncheck": tick },
            { "click": "Save who can open this", "until": paused }]),
    };
    steps(&mut browsers, "sam", who(false)).await;
    let had = refused(&kim, &origin, &log, "the lender's yes withdrawn").await;
    steps(&mut browsers, "sam", who(true)).await;
    let (yes, said) = command(&kim, &origin, 200, 240).await;
    assert_eq!(
        (yes, ran(&log)),
        (200, had + 1),
        "the lender's yes restored: {said}"
    );
    report["bars"]["owner_withdrawal"] =
        json!({ "verdict": "passed", "withdrawn": 403, "restored": yes });

    // The printer's own cutoff, whatever is permitted: 260 °C or no fresh reading drops it; cooling replays nothing.
    let had = ran(&log);
    celsius.store(260, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (hot, said) = kim
        .on_lend_response(
            &origin,
            "/ops/v1/set_temperature",
            &json!({ "celsius": 240 }),
        )
        .await;
    assert_eq!(
        (hot, ran(&log)),
        (409, had),
        "at 260 °C the printer drops it: {said}"
    );
    celsius.store(275, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (above, said) = command(&kim, &origin, 409, 240).await;
    assert_eq!(
        (above, ran(&log)),
        (409, had),
        "above 260 °C, dropped too: {said}"
    );
    fresh.store(false, Ordering::SeqCst);
    celsius.store(200, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(7)).await;
    let (stale, said) = kim
        .on_lend_response(
            &origin,
            "/ops/v1/set_temperature",
            &json!({ "celsius": 240 }),
        )
        .await;
    assert_eq!(
        (stale, ran(&log)),
        (409, had),
        "no fresh reading: dropped: {said}"
    );
    fresh.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(ran(&log), had, "cooling replays nothing");
    let (yes, said) = command(&kim, &origin, 200, 240).await;
    assert_eq!(
        (yes, ran(&log)),
        (200, had + 1),
        "a fresh command after cooling: {said}"
    );
    let dropped = effects(&log)
        .iter()
        .filter(|e| e["dropped"].is_string())
        .count();
    report["bars"]["cutoff"] = json!({ "verdict": "passed", "hot": hot, "above": above, "stale": stale, "dropped": dropped, "after": yes });
    report["effects"] = json!(effects(&log));
    std::fs::write(
        scene.scratch("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    eprintln!("airlock: passed: {report}");
    drop((dee, cy));
}
