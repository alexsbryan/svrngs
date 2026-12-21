//! House access demo 2 (HOUSE_ACCESS_RIGOR.md §2): Sam lends a real model through apps/model-adapter; Kim's and Bo's
//! chats keep its terms.

use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::Engine;
use crate::people::{Browsers, Person, Scene};

const DRIVER: &str = "crates/svrngs/tests/scenes/hold.mjs";
const HOUSE: &str = "House";
const TOKENS: u64 = 100_000;
/// Sam's idle time in seconds: the demo's 900, or `SCENES_MODEL_IDLE`'s; 899 and 900 are apps/model-
/// adapter/src/gate.rs's own test.
fn idle() -> u64 {
    std::env::var("SCENES_MODEL_IDLE")
        .ok()
        .and_then(|g| g.parse().ok())
        .unwrap_or(900)
}

async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Value {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    assert_ne!(got["failed"], true, "{who}'s browser: {got:#}");
    got
}

/// A chat of `words` words through `who`'s computer, with `max` reply tokens if given: its status and answer.
async fn chat(who: &Person, origin: &str, words: usize, max: Option<u64>) -> (u16, Value) {
    let mut body = json!({ "messages": [{ "role": "user", "content": "word ".repeat(words) }], "stream": false });
    if let Some(max) = max {
        body["max_tokens"] = json!(max);
    }
    who.on_lend_response(origin, "/v1/chat/completions", &body)
        .await
}

fn used(answer: &Value) -> u64 {
    answer["usage"]["prompt_tokens"].as_u64().unwrap_or(0)
        + answer["usage"]["completion_tokens"].as_u64().unwrap_or(0)
}

/// Each person's tokens as the adapter's journal keeps them, spent or held: the meter read as it is on disk.
fn journal(at: &std::path::Path) -> std::collections::BTreeMap<String, (u64, u64)> {
    let mut accounts = std::collections::BTreeMap::new();
    let mut holds = std::collections::BTreeMap::new();
    for line in std::fs::read_to_string(at)
        .expect("the adapter's journal")
        .lines()
    {
        let row: Value = serde_json::from_str(line).unwrap();
        match (row["hold"].as_u64(), row["close"].as_u64()) {
            (Some(hold), _) => drop(holds.insert(
                hold,
                (
                    row["account"].as_str().unwrap().to_string(),
                    row["maximum"].as_u64().unwrap(),
                    None,
                ),
            )),
            (_, Some(close)) => holds.get_mut(&close).unwrap().2 = row["actual"].as_u64(),
            _ => panic!("a journal line neither holds nor closes: {line}"),
        }
    }
    for (account, maximum, actual) in holds.into_values() {
        let (spent, open) = accounts.entry(account).or_insert((0, 0));
        *spent += actual.unwrap_or(maximum);
        *open += u64::from(actual.is_none());
    }
    accounts
}

scene!(inference);
async fn inference(engine: Engine) {
    let scene = Scene::new("inference", engine).await;
    let model = match crate::model::here() {
        Ok(model) => model,
        Err(why) => return scene.never_ran(&why),
    };
    let (_llama, llama) = crate::borrow::llama(&model, scene.scratch("llama.log"))
        .await
        .expect("llama-server");
    let built = std::process::Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "model-adapter"])
        .current_dir(crate::harness::repo())
        .status();
    assert!(built.is_ok_and(|s| s.success()), "model-adapter builds");
    let secret = format!(
        "{:032x}",
        std::process::id() as u128 * 0x9e37_79b9_7f4a_7c15
    );
    let data = scene.scratch("adapter");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("secret"), &secret).unwrap();
    // The lent port, one Find apps here offers, and Sam's own, held until both are known.
    let port = crate::people::offered_port().to_string();
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let own = held.local_addr().unwrap().port().to_string();
    drop(held);
    let _adapter =
        tokio::process::Command::new(crate::harness::repo().join("target/debug/model-adapter"))
            .args([
                "--listen",
                &port,
                "--owner",
                &own,
                "--model",
                &llama.to_string(),
            ])
            .arg("--secret")
            .arg(data.join("secret"))
            .arg("--data")
            .arg(&data)
            .stdout(std::fs::File::create(scene.scratch("adapter.log")).unwrap())
            .stderr(std::fs::File::create(scene.scratch("adapter.err")).unwrap())
            .kill_on_drop(true)
            .spawn()
            .unwrap();

    let mut browsers = Browsers::driven(DRIVER, engine, &[("sam", engine), ("bo", engine)]).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let invite = sam.invites(&house).await;
    let kim = scene.joins("Kim", &invite, HOUSE).await;
    let device = kim
        .on_home_page("/link", &json!({ "group": house, "device": true }))
        .await;
    let laptop = scene
        .start("KimLaptop", &["join", device["client"].as_str().unwrap()])
        .await;
    laptop.group_named(HOUSE).await;
    let bo = scene.joins("Bo", &invite, HOUSE).await;
    // A blank share on Sam's home page, its terms picked in the review: in force from Kim's first request.
    let (idle, row) = (idle(), format!("#running li:has-text('localhost:{port}')"));
    let field = |name: &str| format!("{row} [name=\"{name}\"]");
    let minutes = format!("{}", idle as f64 / 60.0);
    // Its caption says the idle time this run used: a short run is not shown as the demo's 15 minutes.
    let said = match idle % 60 {
        0 => format!("{} minutes", idle / 60),
        _ => format!("{idle} seconds"),
    };
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=share", sam.home_page()) },
        { "click": "Find apps here", "until": "Running here", "within": 60_000 },
        { "fill": "#share-source", "value": format!(":{port}") },
        { "unfold": format!("{row} details") },
        { "fill": field("name"), "value": "model" },
        { "fill": field("kind"), "value": "model" },
        { "check": format!("{row} label:has-text(\"{HOUSE}\") input") },
        { "pick": "^Review", "at": row, "until": "tokens per person", "within": 60_000 },
        { "fill": field("allowance tokens"), "value": TOKENS.to_string() },
        { "fill": field("when model.idle_seconds"), "value": minutes },
        { "select": field("how memory.available_bytes"), "value": "more_than" },
        { "fill": field("when memory.available_bytes"), "value": "8" },
        { "shot": "inference-terms-set", "say": format!("Sam lends the model to House from his home page: 100,000 tokens each, only after {said} idle and while more than 8 GB is free."), "at": field("when model.idle_seconds") },
        // An amount typed lets the review go: the next press reads it back, then the yes (GIVE_BUT_BOUNDED D).
        { "pick": "^Review", "at": row, "until": format!("{TOKENS} tokens each, until "), "within": 60_000 },
        { "shot": "inference-review", "say": "The review reads the amount back in the model's own unit.", "at": format!("{row} >> text=/{TOKENS} tokens each, until/") },
        { "click": "Yes, lend it", "at": row, "until": format!("Lent to {HOUSE}\\."), "within": 60_000 },
    ])).await;
    // The adapter's key, which the door sends with each ask: pasted once on the lend's page, as Sam would.
    let more = "#lent.lend details:has(> summary:text-is(\"More settings\"))";
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=computer&lend=model", sam.home_page()) },
        { "unfold": more },
        { "fill": format!("{more} input[name=secret]"), "value": format!("Bearer {secret}") },
        { "click": "Save the key", "at": more, "until": "svrngs gives model its key", "within": 60_000 },
    ])).await;
    let lend_file = sam.home.join(".svrngs/lends/model.json");
    let set = || {
        let read: Value =
            serde_json::from_str(&std::fs::read_to_string(&lend_file).unwrap_or_default())
                .unwrap_or_default();
        read["allowances"][0]["per_person"] == TOKENS
            && read["conditions"].as_array().is_some_and(|c| c.len() == 2)
    };
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        if set() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(
        set(),
        "the page's terms reached the lend: {}",
        std::fs::read_to_string(&lend_file).unwrap_or_default()
    );
    let mut report = json!({ "scene": "house-access-inference", "idle_seconds": idle, "bars": {} });
    // What a friend is shown of it: the amount alone, since the model's service keeps the count.
    steps(&mut browsers, "bo", json!([
        { "goto": bo.group_page(&house) },
        { "see": "text=/tokens each\\./", "within": 60_000 },
        { "shot": "inference-given", "say": "Bo's page says what Sam gives each person of the model." },
    ])).await;

    // Sam's own use holds Kim's start, spending none of her tokens; once idle long enough, she starts.
    let (on_kim, on_laptop) = (
        kim.lent_by(&house, "Sam", "model").await,
        laptop.lent_by(&house, "Sam", "model").await,
    );
    let owner = tokio::spawn({
        let at = format!("http://127.0.0.1:{own}/v1/chat/completions");
        async move {
            let body = json!({ "messages": [{ "role": "user", "content": "Count slowly." }], "max_tokens": 400 });
            reqwest::Client::new()
                .post(at)
                .json(&body)
                .send()
                .await
                .map(|r| r.status().as_u16())
        }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let (status, said) = chat(&kim, &on_kim, 20, Some(8)).await;
    assert_eq!(status, 503, "while Sam uses it: {said}");
    assert_eq!(owner.await.unwrap().unwrap(), 200, "Sam's own ask");
    let (status, said) = chat(&kim, &on_kim, 20, Some(8)).await;
    assert_eq!(status, 503, "right after Sam's use: {said}");
    tokio::time::sleep(Duration::from_secs(idle + 1)).await;
    let (status, first) = chat(&kim, &on_kim, 20, Some(8)).await;
    assert_eq!(status, 200, "{idle} s after Sam's use: {first}");
    report["bars"]["owner_and_idle"] = json!({ "verdict": "passed", "blocked_while_active": 503, "blocked_just_after": 503, "after_idle": 200 });

    // Kim spends from both computers, then two asks race for her last tokens.
    let mut spent = used(&first);
    let mut turn = 0;
    while TOKENS - spent > 12_000 {
        let (who, origin) = if turn % 2 == 0 {
            (&kim, &on_kim)
        } else {
            (&laptop, &on_laptop)
        };
        let (status, answer) = chat(who, origin, 5_000, Some(8)).await;
        assert_eq!(status, 200, "{answer}");
        spent += used(&answer);
        turn += 1;
    }
    let left = TOKENS - spent;
    let (one, two) = tokio::join!(
        chat(&kim, &on_kim, (left / 2 + 100) as usize, Some(8)),
        chat(&laptop, &on_laptop, (left / 2 + 100) as usize, Some(8))
    );
    let mut statuses = [one.0, two.0];
    statuses.sort();
    assert_eq!(
        statuses,
        [200, 429],
        "one of two asks for Kim's last tokens: {one:?} {two:?}"
    );
    spent += used(if one.0 == 200 { &one.1 } else { &two.1 });
    // A prompt that fits whose full reply would not: bounded before it starts, never past what is left.
    let left = TOKENS - spent;
    let (status, bounded) = chat(&kim, &on_kim, (left / 2) as usize, None).await;
    assert_eq!(status, 200, "{bounded}");
    spent += used(&bounded);
    assert!(spent <= TOKENS, "bounded to what was left: {spent}");
    let (status, said) = chat(&laptop, &on_laptop, 10, Some(8)).await;
    assert_eq!(status, 429, "a retry once spent cannot overdraw: {said}");
    let (status, bo_said) = chat(&bo, &bo.lent_by(&house, "Sam", "model").await, 20, Some(8)).await;
    assert_eq!(status, 200, "Bo's tokens are his own: {bo_said}");

    // The adapter's meter against what the model said each answer used.
    let kept = journal(&data.join("tokens.jsonl"));
    let mut charged: Vec<_> = kept.values().copied().collect();
    charged.sort();
    let mut counted = vec![(spent, 0), (used(&bo_said), 0)];
    counted.sort();
    eprintln!("inference: the meter {kept:?}; the model said {counted:?}");
    assert_eq!(
        charged, counted,
        "the adapter's meter against the model's own counts"
    );
    report["bars"]["tokens"] = json!({ "verdict": "passed", "kim": spent, "bo": used(&bo_said), "race": statuses, "meter": kept });
    std::fs::write(
        scene.scratch("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    eprintln!("inference: passed: {report}");
}
