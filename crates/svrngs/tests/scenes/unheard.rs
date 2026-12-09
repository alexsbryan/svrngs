//! "Not listed yet" clears by itself, with nothing done by Cy; reached by who is running, never a race
//! (home/page/group-reading.js `later`).

use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::Engine;
use crate::people::{Browsers, Person};

/// The line Cy's page says of Bo while Bo's computer has not heard of
/// Cy's (index.js `UNLISTED.unheard`, question.js `computers`).
const UNHEARD: &str =
    "Bo.s computer has not heard of yours yet, so what they lend is not listed yet";

/// Whether `who`'s node, asked now what Elm's people lend, names `person`
/// among the computers that have not heard of `who`'s (node.rs `Unlisted`).
async fn names_unheard(who: &Person, group: &str, person: &str) -> bool {
    let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
    let unheard = lends["unheard"].as_array().cloned().unwrap_or_default();
    unheard.iter().any(|n| n["person"] == person)
}

/// Until `who`'s node says `person` unheard or not, as `heard` is false or
/// true: the state the page is read in, reached before it is read.
async fn until_node(who: &Person, group: &str, person: &str, heard: bool) {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        if names_unheard(who, group, person).await != heard {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let state = if heard { "heard" } else { "unheard" };
    panic!(
        "{}'s node did not name {person} {state} within the hang guard; logs under {}",
        who.name,
        who.home.parent().unwrap().display()
    )
}

/// `steps` on Cy's page; what each said, or the scene fails with the
/// page's words when one did not go as it says.
async fn on_cy(browsers: &mut Browsers, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": "cy", "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    assert!(
        got["failed"] != true,
        "Cy's home page: {:#}",
        done.last().cloned().unwrap_or(got.clone())
    );
    done
}

scene!(
    /// Planted, watched failing: group-reading.js with no `later`, which keeps the line; and index.js
    /// `UNLISTED.unheard` cut to "is off".
    unheard
);
async fn unheard(engine: Engine) {
    let scene = crate::people::Scene::new("unheard", engine).await;
    let mut browsers = Browsers::driven(
        "crates/svrngs/tests/scenes/drivers/house.mjs",
        engine,
        &[("cy", Engine::Chromium)],
    )
    .await;

    // Elm: Ana makes it, Bo joins, and Bo's computer goes off.
    let (ana, elm) = scene.founds("Ana", "Elm").await;
    let bo = scene.joins("Bo", &ana.invites(&elm).await, "Elm").await;
    bo.stop().await;
    // Cy joins while Bo's computer is off, so Bo's record has no Cy; Ana's goes off before Bo's returns, so Bo can hear
    // of Cy's admission from nobody.
    let cy = scene.joins("Cy", &ana.invites(&elm).await, "Elm").await;
    ana.stop().await;
    let bo = scene.start("Bo", &[]).await;
    until_node(&cy, &elm, "Bo", false).await;

    // Held: Cy's page, open on Elm, says Bo's computer has not heard.
    let at = format!("{}?group={elm}", cy.home_page());
    on_cy(
        &mut browsers,
        json!([{ "goto": at }, { "wait": UNHEARD, "within": 60_000 }]),
    )
    .await;

    // Released: Ana's computer back, Bo's hears of Cy's from it.
    let ana = scene.start("Ana", &[]).await;
    until_node(&cy, &elm, "Bo", true).await;
    // With no event sent to the page, it stops saying Bo's has not heard.
    let cleared = format!("^(?![\\s\\S]*{UNHEARD})");
    on_cy(
        &mut browsers,
        json!([{ "wait": cleared, "within": 60_000 }]),
    )
    .await;
    drop((ana, bo, cy));
}
