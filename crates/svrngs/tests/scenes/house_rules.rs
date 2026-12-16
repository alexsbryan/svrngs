//! House rules (svrn-docs rings/demo/house-rules.md): a rule is counted with whoever held a say when proposed, so a
//! person leaving never unmakes it.

use serde_json::{json, Value};

use crate::harness::{repo, Engine};
use crate::people::{Browsers, Person, Scene};

const QUIET: &str = "Quiet hours are 10pm to 7am";
const WHY: &str = "I work late on Fridays";
const DAY: &str = r"\d{1,2} \w{3}";
/// The rules page drawn, its way of deciding chosen or still asked.
pub(crate) const DRAWN: &str = r"Waiting for your answer\n|How does your group decide its rules\?";

/// The run's plants (`SCENES_PLANT=house-rules:<name>`) are made by hand in apps/canon/house.js, built into svrngs; the
/// scene only checks one is there.
fn planted() {
    let plant = match std::env::var("SCENES_PLANT").as_deref() {
        // A past entry counted only with the people in the house today.
        Ok("house-rules:now") => "(read.people ?? []).includes(o.on_behalf_of ?? o.person)",
        _ => return,
    };
    let house = std::fs::read_to_string(repo().join("apps/canon/house.js")).unwrap();
    assert!(
        house.contains(plant),
        "the plant is in apps/canon/house.js: {plant}"
    );
}

/// `steps` pressed on `who`'s one page by the run's driver: each step's
/// words. A step that fails fails the scene, with the page's words then.
pub(crate) async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    // A step's wait that ran out: the driver's own words for it
    // (`until`'s and a poll's "within", Playwright's "Timeout … exceeded").
    let last = done.last().cloned().unwrap_or(got.clone());
    let error = last["error"].as_str().unwrap_or_default();
    if got["failed"] == true
        && (error.contains(" ms") && error.contains("within") || error.contains("Timeout"))
    {
        let logs = &got["logs"];
        panic!("{who}'s steps did not go as svrn-docs rings/demo/house-rules.md says within their bound: {last:#}\n{logs:#}");
    }
    assert!(
        got["failed"] != true && got["errors"].as_array().is_none_or(|e| e.is_empty()),
        "{who}'s steps did not go as svrn-docs rings/demo/house-rules.md says: {:#}",
        done.last().cloned().unwrap_or(got.clone())
    );
    done
}

/// A step that the page says `re`, a JavaScript regular expression as the
/// run's driver reads one, within 5 s of the step before.
pub(crate) fn says(re: &str) -> Value {
    json!({ "wait": re, "within": 5_000 })
}

/// The address `who`'s own **House rules** link holds: their computer's
/// copy (doc.py `rules_at`), as their home page lists it, once it has arrived.
pub(crate) async fn rules_at(who: &Person, group: &str) -> String {
    let people = who.get(&format!("/v1/rail/people?namespace={group}")).await;
    let people = people["people"].as_array().cloned().unwrap_or_default();
    let key = people
        .iter()
        .find(|p| p["person"] == who.name.as_str() && p["device"] == "computer")
        .map(|p| p["key"].clone())
        .expect("the person's computer is in the group");
    // Brought apps arrive "in a few seconds" (house_rules step 5): a folder takes a new file once it is still (#68).
    let by = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
        let lends = lends["lent"].as_array().cloned().unwrap_or_default();
        let own = lends
            .iter()
            .find(|l| l["kind"] == "House-rules" && l["key"] == key);
        if let Some(origin) = own.and_then(|l| l["origin"].as_str()) {
            return origin.to_string();
        }
        assert!(
            std::time::Instant::now() < by,
            "{} lists no House rules of its own: {lends:#?}",
            who.name
        );
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

scene!(
    /// Planted, watched failing: `SCENES_PLANT=house-rules:now`, past entries counted with today's people: once Bo
    /// leaves, Ana's page has no rules.
    house_rules
);
async fn house_rules(engine: Engine) {
    planted();
    let scene = Scene::new("house_rules", engine).await;
    let mut browsers = Browsers::driven(
        "crates/svrngs/tests/scenes/drivers/house.mjs",
        engine,
        &[
            ("ana", Engine::Chromium),
            ("bo", Engine::Chromium),
            ("cy", Engine::Chromium),
        ],
    )
    .await;

    // Elm: Ana makes it; Bo and Cy join by its link.
    let (ana, elm) = scene.founds("Ana", "Elm").await;
    let bo = scene.joins("Bo", &ana.invites(&elm).await, "Elm").await;
    let cy = scene.joins("Cy", &ana.invites(&elm).await, "Elm").await;
    // House rules in Elm's index by name, beside it in quotes its page's own <meta name="description"> line (carried.rs
    // `own`).
    let open_it = |who: &Person| json!({ "poll": who.group_page(&elm), "re": "Group rules “The rules your group agrees on\\.”", "within": 60_000, "every": 2_000 });

    // 5. Ana brings Group rules, its box ticked; none starts ticked (operator, 2026-10-26). The shelf is under Elm's
    // "Add an app" (grouped.js).
    let label = |app: &str| format!("#home label:has-text('{app}') input");
    let ticked = |app: &str| format!("#home label:has-text('{app}') input:checked");
    let done = steps(
        &mut browsers,
        "ana",
        json!([
            { "goto": ana.group_page(&elm) },
            { "summary": "Add an app" },
            { "wait": "Bring the ticked ones to Elm" },
            { "count": ticked("Money") },
            { "count": ticked("Events") },
            { "count": ticked("Group rules") },
            { "check": label("Group rules") },
            { "click": "Bring the ticked ones to Elm", "until": "You brought|Nothing was brought|already" },
            says(r"You brought Group rules to Elm: everyone in it can open it in a few seconds\."),
        ]),
    )
    .await;
    let ticked: Vec<_> = done[3..6].iter().map(|d| d["value"].clone()).collect();
    assert_eq!(
        ticked,
        [0, 0, 0],
        "step 5: none of Money, Events and Group rules ticked"
    );

    // 6. Ana says how the house decides: most of you agree.
    steps(&mut browsers, "ana", json!([open_it(&ana)])).await;
    let done = steps(
        &mut browsers,
        "ana",
        json!([
            { "goto": rules_at(&ana, &elm).await },
            { "wait": DRAWN, "within": 60_000 },
            says(r"How does your group decide its rules\?"),
            says(r"Most of you agree\."),
            { "count": "input[name=way]" },
            { "count": "input[name=way]:checked" },
            { "check": "input[name=way][value=most]" },
            { "click": "Make this how your group decides", "until": r"Waiting for your answer\n" },
            // How it decides is in "How your house works", closed until opened.
            { "summary": "How your group works" },
            says(r"A rule holds once more than half of the people in your group when it was proposed agree, whoever proposed it among them\."),
        ]),
    )
    .await;
    let ways: Vec<_> = done[4..6].iter().map(|d| d["value"].clone()).collect();
    assert_eq!(ways, [3, 0], "step 6: three ways, none ticked");

    // 7. Ana proposes quiet hours.
    steps(
        &mut browsers,
        "ana",
        json!([
            { "fill": "#rule", "value": QUIET },
            { "click": "Propose this rule to everyone in your group", "until": "You proposed it on" },
            says(&format!(r"Waiting: {QUIET}\n+You proposed it on {DAY}\.")),
        ]),
    )
    .await;

    // 8. Cy objects, with a reason: still proposed.
    steps(&mut browsers, "cy", json!([open_it(&cy)])).await;
    steps(
        &mut browsers,
        "cy",
        json!([
            { "goto": rules_at(&cy, &elm).await },
            { "wait": QUIET, "within": 60_000 },
            { "click": "Object", "in": QUIET, "until": r"Why do you object\?" },
            { "fill": "input.why", "value": WHY },
            { "click": "Send your objection", "until": "You object" },
            says(&format!("You object: “{WHY}”")),
            says(r"Your group has no rules yet\."),
        ]),
    )
    .await;

    // 9. Bo agrees: two of three, so it holds, on Bo's page and on Ana's.
    steps(&mut browsers, "bo", json!([open_it(&bo)])).await;
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": rules_at(&bo, &elm).await },
            { "wait": format!("Cy objects: “{WHY}”"), "within": 60_000 },
            { "click": "Agree", "in": QUIET, "until": format!("Your group’s rules\n+{QUIET}") },
            says(&format!(r"{QUIET} \(Ana proposed it on {DAY}\)")),
        ]),
    )
    .await;
    let ana_rules = rules_at(&ana, &elm).await;
    steps(
        &mut browsers,
        "ana",
        json!([
            { "goto": &ana_rules },
            { "wait": DRAWN, "within": 60_000 },
            says(&format!(r"{QUIET} \(you proposed it on {DAY}\)")),
        ]),
    )
    .await;

    // 10. Bo leaves Elm; quiet hours still hold on Ana's page, which says who has a say now, the two in either order
    // (svrngs's `spans`).
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bo.group_page(&elm) },
            { "summary": "Manage this group" },
            { "wait": "Leave Elm" },
            { "click": "Leave Elm", "until": r"You left Elm\." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "ana",
        json!([
            { "poll": ana_rules, "re": r"Everyone in your group has a say: (Cy and you|you and Cy)\.", "within": 60_000, "every": 2_000 },
            says(&format!(r"Your group’s rules\n+{QUIET} \(you proposed it on {DAY}\)")),
            says(&format!(r"Bo had a say from {DAY} until {DAY}, when they left\.")),
        ]),
    )
    .await;
    drop((ana, bo, cy));
}
