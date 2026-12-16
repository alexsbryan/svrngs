//! Who can change the catalogue (HOUSE_ACCESS_WORK story 2): two groups choose curator lifecycles; Kim's changes reach
//! Ada's door each in its role.

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};
use tokio::io::AsyncBufReadExt;

use crate::film_night::{door_of, exchange, key_of, Record};
use crate::harness::{repo, Engine};
use crate::house_rules::{rules_at, says, steps, DRAWN};
use crate::people::{Browsers, Person, Scene};

/// The most days Ada offers at first: the lend's declared range (APP_CONTRACT "the first shape").
const OFFER: i64 = 5;
/// The most she lowers it to once house B has agreed 4, so B's most is the looser of the two; she restores [`OFFER`] after.
const LOWERED: i64 = 3;
/// Ada declares the one change her catalogue takes, featuring up to `days` (apps/catalogue README), read by the door at
/// each request.
fn offer(ada: &Person, days: i64) {
    let file = ada.home.join(".svrngs/lends/films.json");
    let mut lend: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    lend["governed"] = json!({ "v": 1, "ops": [{ "verb": "feature",
        "key": { "name": "days", "unit": "days", "min": 1, "max": days, "step": 1, "may_lower": false } }] });
    std::fs::write(&file, serde_json::to_string_pretty(&lend).unwrap()).unwrap();
}
/// Ada sets her most to `days` with her home page's own control and Save; once her lend file keeps it, the door's next
/// request reads it.
async fn sets(run: &mut Run, days: i64) {
    let at = format!("{}?view=computer&lend=films", run.ada.home_page());
    let field = r#"label:has-text("Feature: up to") input"#;
    steps(
        &mut run.browsers,
        "ada",
        json!([
            { "goto": at },
            { "wait": "Feature: up to", "within": 60_000 },
            { "fill": field, "value": days.to_string() },
            { "click": "Save", "until": "Feature: up to" },
        ]),
    )
    .await;
    let file = run.ada.home.join(".svrngs/lends/films.json");
    let read =
        || serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap_or_default()).ok();
    let most = |lend: &Value| lend["most"]["feature"]["value"].as_i64();
    let start = Instant::now();
    let lend = loop {
        match read() {
            Some(lend) if most(&lend) == Some(days) => break lend,
            _ => assert!(
                start.elapsed().as_secs() < 30,
                "Ada's Save never kept {days}"
            ),
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    let declared = lend["governed"]["ops"][0]["key"]["max"].as_i64();
    assert_eq!(
        declared,
        Some(OFFER),
        "her most is her own; the declared top stays {OFFER}: {lend}"
    );
}

/// The catalogue's words once a change is saved (apps/catalogue/page.js).
const SAVED: &str = "Saved: featured for";
/// A refusal's words end so (door/governed.rs `refused_words`); and "Nothing was sent." for a house not chosen.
const SENT_NOTHING: &str = "(nothing|Nothing) was sent";

/// apps/catalogue on this computer's loopback, keeping its period and what it heard in `keep`: its port.
async fn catalogue(keep: &Path) -> (u16, tokio::process::Child) {
    let mut child = tokio::process::Command::new("node")
        .arg(repo().join("apps/catalogue/server.mjs"))
        .arg("--keep")
        .arg(keep)
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs apps/catalogue");
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let line = lines.next_line().await.unwrap().expect("it says its port");
    let port = line.rsplit(':').next().unwrap().trim_end_matches('/');
    (port.parse().unwrap(), child)
}

/// Every change that reached the app, as it heard it (apps/catalogue `heard.jsonl`).
fn heard(keep: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(keep.join("heard.jsonl")).unwrap_or_default();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// The period the app saved last (apps/catalogue `featured.json`).
fn saved_period(keep: &Path) -> Value {
    let text = std::fs::read_to_string(keep.join("featured.json")).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// Each attestation Ada's door logged of a governed request, in order (governed.rs `Attest::on`).
fn attested(ada: &Person) -> Vec<Value> {
    let log = std::fs::read_to_string(ada.log()).unwrap_or_default();
    (log.lines()
        .filter(|l| l.contains("a governed request, attested")))
    .filter_map(|l| {
        let at = l.find("attest=")? + "attest=".len();
        let rest = &l[at..];
        // The field as tracing writes a string: quoted, its quotes escaped.
        let quoted: String = serde_json::from_str(&rest[..=closing(rest)?]).ok()?;
        serde_json::from_str(&quoted).ok()
    })
    .collect()
}

/// Where the quoted string `s` begins with closes.
fn closing(s: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices().skip(1) {
        match c {
            '\\' if !escaped => escaped = true,
            '"' if !escaped => return Some(i),
            _ => escaped = false,
        }
    }
    None
}

/// The day or days the catalogue's page says.
fn days(n: i64) -> String {
    format!("{n} {}", if n == 1 { "day" } else { "days" })
}

/// One change on the catalogue's page in `who`'s browser: `n` days in `house`, as curator or not; the button, the
/// answer, the attest, what was heard.
struct Made {
    button: String,
    answer: String,
    attest: Option<Value>,
    reached: Vec<Value>,
}

impl Made {
    fn json(&self) -> Value {
        json!({ "button": self.button, "answer": self.answer, "attest": self.attest, "app_heard": self.reached })
    }
}

/// The run's people, browsers and the catalogue, shared by each step.
struct Run {
    browsers: Browsers,
    /// Where each person's own svrngs opens Ada's films, by the driver's name for them.
    films: std::collections::BTreeMap<&'static str, String>,
    ada: Person,
    keep: PathBuf,
}

impl Run {
    async fn make(&mut self, who: &'static str, house: &str, (n, as_curator): (i64, bool)) -> Made {
        let (said_before, heard_before) = (attested(&self.ada).len(), heard(&self.keep).len());
        let role = if as_curator { "check" } else { "uncheck" };
        let done = steps(
            &mut self.browsers,
            who,
            json!([
                { "goto": self.films[who] },
                { "wait": "Make this change in your group" },
                { "check": format!("input[name=house][value='{house}']") },
                { role: "#in-role" },
                { "fill": "#days", "value": n.to_string() },
                { "read": true },
            ]),
        )
        .await;
        let text = done.last().unwrap()["text"].as_str().unwrap_or_default();
        let button = (text.lines())
            .find(|l| {
                l.starts_with("Feature it for")
                    && (l.contains(" as curator of ") || l.contains(" in no role"))
            })
            .unwrap_or_else(|| panic!("{who}'s page shows no change to make: {text}"))
            .trim()
            .to_string();
        let until = format!("{SAVED}|{SENT_NOTHING}|Not saved");
        let done = steps(
            &mut self.browsers,
            who,
            json!([{ "click": button, "until": until }]),
        )
        .await;
        let text = done.last().unwrap()["text"].as_str().unwrap_or_default();
        let answer = (text.lines())
            .rfind(|l| l.starts_with(SAVED) || l.contains("was sent") || l.starts_with("Not saved"))
            .unwrap_or_default()
            .to_string();
        let attest = attested(&self.ada).into_iter().nth(said_before);
        let reached = heard(&self.keep).split_off(heard_before);
        Made {
            button,
            answer,
            attest,
            reached,
        }
    }

    /// What `who`'s own catalogue page says is featured, once it says `n` days.
    async fn reads(&mut self, who: &'static str, n: i64) -> String {
        let done = steps(
            &mut self.browsers,
            who,
            json!([{ "poll": self.films[who], "re": format!("Featured for {}", days(n)), "within": 60_000, "every": 2_000 }]),
        )
        .await;
        let text = done.last().unwrap()["text"].as_str().unwrap_or_default();
        (text.lines())
            .find(|l| l.starts_with("Featured for"))
            .unwrap_or_default()
            .to_string()
    }
}

/// `made` saved through `house` once: handed off, the app heard exactly one change, its period `n` days.
fn saved_once(made: &Made, house: &str, n: i64) {
    assert!(made.answer.starts_with(SAVED), "{}", made.json());
    let a = made.attest.as_ref().expect("the door attested it");
    assert_eq!(
        // The receipt names the group it was made in (door/governed.rs `Attest`; the app still hears it as `house`).
        (a["outcome"].as_str(), a["group"].as_str()),
        (Some("handed_off"), Some(house)),
        "{}",
        made.json()
    );
    assert_eq!(made.reached.len(), 1, "{}", made.json());
    let reached = &made.reached[0];
    assert_eq!(
        (reached["did"].as_str(), reached["house"].as_str()),
        (Some("saved"), Some(house)),
        "{}",
        made.json()
    );
    assert_eq!(reached["body"], json!({ "days": n }).to_string());
    assert_eq!(
        reached["role"],
        Value::Null,
        "the door took the role off: {}",
        made.json()
    );
}

/// `made` refused in words holding `words`: attested refused before sent, nothing sent, nothing reached the app.
fn refused(made: &Made, words: &str) {
    assert!(made.answer.contains(words), "{words:?}: {}", made.json());
    let a = made.attest.as_ref().expect("the door attested it");
    assert_eq!(a["outcome"], "refused_before_sent", "{}", made.json());
    assert_eq!(a["sent"], Value::Null, "{}", made.json());
    assert!(made.reached.is_empty(), "{}", made.json());
}

scene!(
    /// Planted, watched failing: door/governed.rs `ruled` asking with no role named, so a change made as curator is
    /// refused as not taken up.
    curator
);
async fn curator(engine: Engine) {
    let scene = Scene::new("curator", engine).await;
    let dir = scene.scratch("record");
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Record::new("curator", dir);
    let computers = ["ada", "kim", "dee"].map(|w| (w, Engine::Chromium));
    let driver = "crates/svrngs/tests/scenes/drivers/house.mjs";
    let browsers = Browsers::driven(driver, engine, &computers).await;

    // A, Elm: Ada, Kim and Dee. B, the terrace: the same three. Ada lends the catalogue to both.
    let (ada, elm) = scene.founds("Ada", "Elm").await;
    let kim = scene.joins("Kim", &ada.invites(&elm).await, "Elm").await;
    let dee = scene.joins("Dee", &ada.invites(&elm).await, "Elm").await;
    let relay = crate::harness::relay_url(&scene.relay);
    let ada = scene
        .again(ada, &["new", "Terrace", "--as", "Ada", "--relay", &relay])
        .await;
    let terrace = ada.group_named("Terrace").await;
    let kim = scene
        .again(kim, &["join", &ada.invites(&terrace).await, "--as", "Kim"])
        .await;
    kim.group_named("Terrace").await;
    let dee = scene
        .again(dee, &["join", &ada.invites(&terrace).await, "--as", "Dee"])
        .await;
    dee.group_named("Terrace").await;
    let keep = scene.scratch("catalogue");
    let (port, _app) = catalogue(&keep).await;
    let share = [
        "share",
        &port.to_string(),
        "--kind",
        "catalogue",
        "--name",
        "films",
        "--group",
        "Elm",
        "--group",
        "Terrace",
    ]
    .map(String::from);
    let share: Vec<&str> = share.iter().map(String::as_str).collect();
    let shared = scene.command(&ada, &share, "\n").await;
    offer(&ada, OFFER);
    let films: std::collections::BTreeMap<_, _> = [
        ("kim", kim.lent_by(&elm, "Ada", "films").await),
        ("dee", dee.lent_by(&elm, "Ada", "films").await),
    ]
    .into();
    r.saw(
        "set up",
        json!({ "a (Elm)": elm, "b (Terrace)": terrace, "lent": shared.trim(), "offer_days": OFFER, "films": films }),
    );
    let mut run = Run {
        browsers,
        films,
        ada,
        keep: keep.clone(),
    };
    let (a, b) = (elm.as_str(), terrace.as_str());

    // Kim brings Group rules to each house; each agrees to decide by most and to set limits (Kim proposes, Dee agrees).
    for (group, name) in [(a, "Elm"), (b, "Terrace")] {
        steps(&mut run.browsers, "kim", json!([
            { "goto": kim.group_page(group) },
            { "summary": "Add an app" },
            { "wait": format!("Bring the ticked ones to {name}") },
            { "check": "#home label:visible:has-text('Group rules') input" },
            { "click": format!("Bring the ticked ones to {name}"), "until": "You brought|Nothing was brought|already" },
            says(&format!(r"You brought Group rules to {name}")),
        ])).await;
    }
    let mut at = std::collections::BTreeMap::new();
    for who in [&run.ada, &kim, &dee] {
        for group in [a, b] {
            at.insert(
                (who.name.clone(), group.to_string()),
                rules_at(who, group).await,
            );
        }
    }
    // Films' own page in each person's House rules.
    let rules =
        |who: &str, group: &str| format!("{}#films", at[&(who.to_string(), group.to_string())]);
    let agree = |rules: String, about: &str, done: &str| {
        json!([
            { "poll": rules, "re": about, "within": 180_000, "every": 5_000 },
            { "click": "Agree", "in": about, "until": format!("Agreed: [^\\n]*you|{done}") },
        ])
    };
    let opened = |rules: String, re: &str| json!([{ "poll": rules, "re": re, "within": 180_000, "every": 5_000 }]);
    let job = "Films: a job, curator, who may feature it";
    let t = Instant::now();
    for (group, takes) in [(a, "on_decision"), (b, "on_acceptance")] {
        // The job: featuring films kept for a curator, this house's start, taken up with each change (the default),
        // one proposal under the house's procedure.
        steps(&mut run.browsers, "kim", json!([
            { "poll": rules("Kim", group), "re": DRAWN, "within": 120_000, "every": 5_000 },
            { "check": "input[name=way][value=most]" },
            { "click": "Make this how your group decides", "until": r"Waiting for your answer\n|Jobs\n" },
            { "summary": "How your group works" },
            { "check": format!("input[name=takes][value={takes}]") },
            { "count": "input[name=takes-up][value=named]:checked" },
            { "summary": "Add a job" },
            { "fill": "#job-name", "value": "curator" },
            { "select": "#job-op", "label": "feature" },
            { "click": "Propose this job", "until": format!("Waiting: [^\\n]*{job}") },
        ])).await;
        steps(
            &mut run.browsers,
            "dee",
            agree(
                rules("Dee", group),
                &format!("Waiting: {job}"),
                // A limit is offered wherever the group has a procedure (index.js `shown`).
                "Propose a limit",
            ),
        )
        .await;
        // Agreed at Dee's yes: each page reads it so, and none writes anything more.
        steps(
            &mut run.browsers,
            "kim",
            // Dee may already have carried her yes before Kim reads the page.
            opened(
                rules("Kim", group),
                &format!("Waiting: {job}|Nobody is curator now"),
            ),
        )
        .await;
        steps(
            &mut run.browsers,
            "dee",
            opened(rules("Dee", group), "Nobody is curator now"),
        )
        .await;
        // Dee proposes Kim as the house's one curator; Ada agrees, on her own page.
        steps(&mut run.browsers, "dee", json!([
            { "poll": rules("Dee", group), "re": "Change…", "within": 180_000, "every": 5_000 },
            { "summary": "Change…" },
            { "select": "#give-0", "label": "Kim" },
            { "click": "Propose giving them this job", "until": "Waiting: Films: Kim as curator" },
        ])).await;
        let chosen = if takes == "on_decision" {
            "Kim is curator"
        } else {
            "waiting for Kim to accept"
        };
        steps(
            &mut run.browsers,
            "ada",
            agree(
                rules("Ada", group),
                "Waiting: Films: Kim as curator",
                chosen,
            ),
        )
        .await;
        steps(
            &mut run.browsers,
            "ada",
            json!([
                { "poll": rules("Ada", group), "re": chosen, "within": 180_000, "every": 5_000 },
            ]),
        )
        .await;
    }
    steps(&mut run.browsers, "kim", json!([
        { "poll": rules("Kim", a), "re": "You are curator", "within": 180_000, "every": 5_000 },
        r.shot("1-a-kim-is-curator-on-kims-page"),
        { "poll": rules("Kim", b), "re": "waiting for you to accept", "within": 180_000, "every": 5_000 },
        r.shot("1-b-waiting-for-kim-on-kims-page"),
    ])).await;
    r.saw(
        "1: both houses chose their lifecycle and Kim, on their pages",
        json!({ "secs": t.elapsed().as_secs() }),
    );

    // 1. Neither lets a change in that doesn't say it's made as curator.
    let made = run.make("kim", a, (1, false)).await;
    refused(&made, "this change doesn't say it's made as curator");
    r.saw("1: A, a change in no role", made.json());
    let made = run.make("kim", b, (1, false)).await;
    refused(
        &made,
        "Your group is waiting for you to accept being curator",
    );
    r.saw("1: B, a change in no role", made.json());

    // 2. As curator: A saves a day; B refuses until Kim accepts; once accepted, as curator saves there too.
    let made = run.make("kim", a, (1, true)).await;
    saved_once(&made, a, 1);
    r.saw("2: A, one day as curator", made.json());
    steps(
        &mut run.browsers,
        "kim",
        json!([{ "read": true }, r.shot("2-a-saved-on-the-catalogue-page")]),
    )
    .await;
    let read = run.reads("dee", 1).await;
    r.saw(
        "2: Dee reads",
        json!({ "page": read, "app_saved": saved_period(&keep) }),
    );
    let made = run.make("kim", b, (1, true)).await;
    refused(
        &made,
        "Your group is waiting for you to accept being curator",
    );
    r.saw("2: B, one day as curator before accepting", made.json());
    steps(
        &mut run.browsers,
        "kim",
        json!([
            { "goto": rules("Kim", b) },
            { "wait": "Accept being curator" },
            { "click": "Accept being curator", "until": "You are curator: may feature it" },
        ]),
    )
    .await;
    steps(&mut run.browsers, "ada", json!([
        { "poll": rules("Ada", b), "re": "Kim is curator: may feature it", "within": 180_000, "every": 5_000 },
    ])).await;
    let made = run.make("kim", b, (1, false)).await;
    refused(&made, "this change doesn't say it's made as curator");
    r.saw("2: B, accepted, a change in no role", made.json());
    let made = run.make("kim", b, (1, true)).await;
    saved_once(&made, b, 1);
    r.saw("2: B, accepted, one day as curator", made.json());

    // 3. B's most: 2, then 4, under Ada's 5; then Ada lowers hers to 3, under B's 4. Kim proposes, Dee agrees.
    let most = |n: i64| {
        json!([
            { "poll": rules("Kim", b), "re": "Propose a limit", "within": 180_000, "every": 5_000 },
            { "summary": "Propose a limit" },
            { "fill": "#most-feature", "value": n.to_string() },
            { "click": "Propose this most for feature", "until": format!("Waiting: Films: whoever may feature it, up to {n} days at a time") },
        ])
    };
    for n in [2, 4] {
        steps(&mut run.browsers, "kim", most(n)).await;
        let about = format!("Waiting: Films: whoever may feature it, up to {n} days at a time");
        // Said with both settings, Ada's and the house's (house.js `reasons`).
        let held = format!(
            "Feature up to {n} days at a time: (Ada|you) allows? {OFFER}, your group agreed {n}"
        );
        steps(
            &mut run.browsers,
            "dee",
            agree(rules("Dee", b), &about, &held),
        )
        .await;
        steps(
            &mut run.browsers,
            "ada",
            json!([
                { "poll": rules("Ada", b), "re": held, "within": 180_000, "every": 5_000 },
            ]),
        )
        .await;
        if n == 2 {
            let made = run.make("kim", b, (2, true)).await;
            saved_once(&made, b, 2);
            r.saw("3: B at most 2: two days", made.json());
            let made = run.make("kim", b, (3, true)).await;
            refused(
                &made,
                "Your group's rule lets its curator ask at most 2 days of films",
            );
            r.saw("3: B at most 2: three days", made.json());
        }
    }
    // Ada lowers hers to 3 after B agreed 4: the page says why hers applies (house.js `reasons`).
    sets(&mut run, LOWERED).await;
    r.saw("3: Ada lowers her most", json!({ "offer_days": LOWERED }));
    let hers = format!(
        r"Feature up to {LOWERED} days at a time: (Ada allows|you allow) {LOWERED} \(your group agreed 4, so (Ada’s|your) {LOWERED} applies\)"
    );
    steps(
        &mut run.browsers,
        "ada",
        json!([
            { "poll": rules("Ada", b), "re": hers, "within": 180_000, "every": 5_000 },
        ]),
    )
    .await;
    steps(
        &mut run.browsers,
        "dee",
        json!([
            { "poll": rules("Dee", b), "re": hers, "within": 180_000, "every": 5_000 },
            r.shot("3-dee-reads-adas-three-under-bs-four"),
        ]),
    )
    .await;
    let made = run.make("kim", b, (3, true)).await;
    saved_once(&made, b, 3);
    r.saw("3: B at most 4: three days", made.json());
    let made = run.make("kim", b, (4, true)).await;
    refused(&made, "Whoever lends films lets it take at most 3 days");
    r.saw("3: B at most 4: four days, over Ada's 3", made.json());
    let read = run.reads("dee", 3).await;
    r.saw(
        "3: Dee reads the last saved",
        json!({ "page": read, "app_saved": saved_period(&keep) }),
    );
    steps(
        &mut run.browsers,
        "dee",
        json!([r.shot("3-dee-reads-three-days")]),
    )
    .await;
    // Ada restores hers to 5, over B's 4: B's 4 applies again. Past the control run's 16 requests: 4 days saved, 5
    // refused, one more readback.
    sets(&mut run, OFFER).await;
    r.saw("3: Ada restores her most", json!({ "offer_days": OFFER }));
    let house = format!(
        r"Feature up to 4 days at a time: (Ada allows|you allow) {OFFER}, your group agreed 4"
    );
    steps(
        &mut run.browsers,
        "ada",
        json!([
            { "poll": rules("Ada", b), "re": house, "within": 180_000, "every": 5_000 },
            r.shot("3-ada-restores-her-five-under-bs-four"),
        ]),
    )
    .await;
    let made = run.make("kim", b, (4, true)).await;
    saved_once(&made, b, 4);
    r.saw("3: B at most 4, Ada's 5 restored: four days", made.json());
    let made = run.make("kim", b, (5, true)).await;
    refused(
        &made,
        "Your group's rule lets its curator ask at most 4 days of films",
    );
    r.saw(
        "3: B at most 4, Ada's 5 restored: five days, over B's 4",
        made.json(),
    );
    let read = run.reads("dee", 4).await;
    r.saw(
        "3: Dee reads the save after Ada restored hers",
        json!({ "page": read, "app_saved": saved_period(&keep) }),
    );
    steps(
        &mut run.browsers,
        "dee",
        json!([r.shot("3-dee-reads-four-days")]),
    )
    .await;

    // 4. B takes Kim back: Dee proposes, Ada agrees. Once Ada's page holds it, B refuses and A still saves.
    let kept = saved_period(&keep);
    steps(
        &mut run.browsers,
        "dee",
        json!([
            { "goto": rules("Dee", b) },
            { "wait": "Change…" },
            { "summary": "Change…" },
            { "click": "Propose taking Kim off this job", "until": "Waiting: take Kim off the curator job" },
        ]),
    )
    .await;
    steps(
        &mut run.browsers,
        "ada",
        agree(
            rules("Ada", b),
            "take Kim off the curator job",
            "Nobody is curator now",
        ),
    )
    .await;
    steps(&mut run.browsers, "ada", json!([
        { "poll": rules("Ada", b), "re": "Nobody is curator now", "within": 180_000, "every": 5_000 },
        r.shot("4-b-nobody-is-curator-on-adas-page"),
    ])).await;
    let made = run.make("kim", b, (1, true)).await;
    refused(&made, "Your group took back your appointment as curator");
    r.saw("4: B withdrew: one day as curator", made.json());
    let made = run.make("kim", b, (1, true)).await;
    refused(&made, "You can still use films");
    r.saw(
        "4: B withdrew: the same again in the open session",
        made.json(),
    );
    let made = run.make("dee", b, (1, true)).await;
    refused(&made, "nobody is curator now");
    r.saw("4: B withdrew: Dee as curator", made.json());
    let read = run.reads("dee", 4).await;
    assert_eq!(saved_period(&keep), kept, "the saved end date unchanged");
    r.saw(
        "4: Dee reads, unchanged",
        json!({ "page": read, "app_saved": saved_period(&keep) }),
    );
    let made = run.make("kim", a, (2, true)).await;
    saved_once(&made, a, 2);
    r.saw("4: A, two days as curator, a separate change", made.json());

    // 5. Kim contests: proposed again in B, Dee agrees; her old acceptance presented again leaves B waiting, a fresh
    // one lets her change in.
    let door = door_of(&run.ada).expect("lsof names Ada's svrngs's UDP ports");
    let held = exchange(&key_of(&kim), &door, &json!({ "namespace": b })).await;
    let ops = held["ops"].as_array().cloned().unwrap_or_default();
    let earlier: Vec<Value> = ops
        .into_iter()
        .filter(|o| o.to_string().contains("svrngs.accepts/1"))
        .collect();
    assert_eq!(earlier.len(), 1, "Kim's one acceptance in B's record");
    steps(
        &mut run.browsers,
        "kim",
        json!([
            { "goto": rules("Kim", b) },
            { "wait": "Change…" },
            { "summary": "Change…" },
            { "select": "#give-0", "label": "You" },
            { "click": "Propose giving them this job", "until": "Waiting: Films: You as curator" },
        ]),
    )
    .await;
    steps(
        &mut run.browsers,
        "dee",
        agree(
            rules("Dee", b),
            "Waiting: Films: Kim as curator",
            "waiting for Kim to accept",
        ),
    )
    .await;
    steps(&mut run.browsers, "ada", json!([
        { "poll": rules("Ada", b), "re": "waiting for Kim to accept", "within": 180_000, "every": 5_000 },
    ])).await;
    let again = exchange(
        &key_of(&kim),
        &door,
        &json!({ "namespace": b, "ops": earlier }),
    )
    .await;
    r.saw(
        "5: Kim's earlier acceptance presented again",
        json!({ "new_to_ada": again["ingested"] }),
    );
    let made = run.make("kim", b, (1, true)).await;
    refused(
        &made,
        "Your group is waiting for you to accept being curator",
    );
    r.saw(
        "5: B waits after the replay: one day as curator",
        made.json(),
    );
    steps(
        &mut run.browsers,
        "kim",
        json!([
            { "goto": rules("Kim", b) },
            { "wait": "Accept being curator" },
            r.shot("5-b-waiting-for-kims-fresh-acceptance"),
            { "click": "Accept being curator", "until": "You are curator: may feature it" },
        ]),
    )
    .await;
    steps(&mut run.browsers, "ada", json!([
        { "poll": rules("Ada", b), "re": "Kim is curator: may feature it", "within": 180_000, "every": 5_000 },
    ])).await;
    let made = run.make("kim", b, (1, true)).await;
    saved_once(&made, b, 1);
    r.saw("5: B, accepted afresh: one day as curator", made.json());
    let read = run.reads("dee", 1).await;
    steps(
        &mut run.browsers,
        "dee",
        json!([r.shot("5-dee-reads-one-day")]),
    )
    .await;
    r.saw(
        "5: Dee reads it take effect",
        json!({ "page": read, "app_saved": saved_period(&keep) }),
    );
    let all = heard(&keep);
    r.saw(
        "every change the app heard",
        json!({ "count": all.len(), "heard": all, "attested": attested(&run.ada).len() }),
    );
    drop((run, kim, dee));
}
