//! Give: stop with a copy, and start again (catalog §2.13). Only the
//! person whose computer keeps an app stops it; their computer unlends
//! it, stops it and keeps its last state as a copy in the group's folder,
//! and a member starts it again from exactly that copy.

use serde_json::{json, Value};

use crate::computer::{until, World};
use crate::give::{
    acts, elm, keeping, lines, opened, presses, read_starts, ready, refused, runs, starts, Elm, APP,
};

/// Cy keeps the stand-in, Bo opens it, and Cy's person stops it: the
/// keeping once every page reads it stopped, and its lines before.
async fn stopped(elm: &Elm) -> (Value, usize) {
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    let before = lines(&opened(bo, id, "cy", |s| lines(s) >= 1).await);
    presses(cy, id, json!({ "kind": "stop_asked", "over": kept["act"] })).await;
    for at in [cy, bo] {
        keeping(
            at,
            id,
            &format!("{}'s page reads it stopped", at.name),
            |k| k["state"] == "stopped",
        )
        .await;
    }
    (keeping(bo, id, "stopped", |_| true).await, before)
}

/// G-STOP-01 — the keeper's person stops it, and every page says so: Cy's
/// pod is gone, it is lent nowhere, and the copy its stop names is Cy's.
#[tokio::test(flavor = "multi_thread")]
async fn g_stop_01_the_keepers_person_stops_it() {
    let world = World::new("g_stop_01");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let (kept, _) = stopped(&elm).await;
    let cy_key = cy.key().await;
    let copy = &kept["stop"]["copy"];
    assert_eq!(
        copy["computer"],
        cy_key.as_str(),
        "the stop's copy is Cy's: {kept}"
    );
    assert!(
        copy["from"].is_string() && copy["sum"].is_string(),
        "{kept}"
    );
    assert!(
        cy.containers(&elm.image).is_empty(),
        "Cy's pod is gone: {:?}",
        cy.containers(&elm.image)
    );
    until("Bo opens it no more", || async {
        read_starts(bo, id, "cy").await.is_none().then_some(())
    })
    .await;
}

/// G-STOP-02 — only the keeper's person stops it: Bo's stop of Cy's
/// keeping is refused, and it runs on for Bo.
#[tokio::test(flavor = "multi_thread")]
async fn g_stop_02_only_the_keepers_person_stops_it() {
    let world = World::new("g_stop_02");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    refused(
        bo,
        id,
        json!({ "kind": "stop_asked", "over": kept["act"] }),
        "not_yours",
    )
    .await;
    let still = keeping(bo, id, "Bo's page reads it", |_| true).await;
    assert_eq!(
        (&still["state"], &still["act"]),
        (&json!("running"), &kept["act"]),
        "{still}"
    );
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    assert_eq!(runs(cy, &elm.image), 1);
}

/// G-STOP-06 — a stop asked twice is one stop with one copy: the second
/// ask is refused, and the record holds one `stopped`.
#[tokio::test(flavor = "multi_thread")]
async fn g_stop_06_a_stop_asked_twice_is_one_stop() {
    let world = World::new("g_stop_06");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, id) = (&elm.cy, &elm.id);
    let (kept, _) = stopped(&elm).await;
    refused(
        cy,
        id,
        json!({ "kind": "stop_asked", "over": kept["act"] }),
        "stopped",
    )
    .await;
    let read = acts(cy, id).await;
    let said = (read["ops"].as_array().into_iter().flatten())
        .filter(|o| o["payload"]["kind"] == "stopped" && o["payload"]["app"] == APP)
        .count();
    assert_eq!(said, 1, "one stopped: {read}");
}

/// G-AGAIN-01 — Start again on another computer, from exactly the stopped
/// copy: Bo takes it from the stop's copy, runs Cy's lines and one start
/// of its own, with what the stand-in wrote as it stopped (`saved`), and
/// lends it.
#[tokio::test(flavor = "multi_thread")]
async fn g_again_01_start_again_from_exactly_the_stopped_copy() {
    let world = World::new("g_again_01");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let (kept, before) = stopped(&elm).await;
    ready(bo, id).await;
    let copy = &kept["stop"]["copy"];
    let take = json!({
        "kind": "taken", "card": copy["card"], "over": kept["act"],
        "from": copy["from"], "sum": copy["sum"], "agreed": false,
    });
    presses(bo, id, take).await;
    let bo_key = bo.key().await;
    keeping(bo, id, "Bo keeps it", |k| k["keeper"] == bo_key.as_str()).await;
    let starts = opened(cy, id, "bo", |s| lines(s) == before + 1).await;
    assert_eq!(
        lines(&starts),
        before + 1,
        "Cy's lines and Bo's start: {starts}"
    );
    let saved = until("Cy opens the stand-in's saved on Bo's", || async {
        let lends = cy.record(&format!("/v1/lends?namespace={id}")).await;
        let lend =
            (lends["lent"].as_array()?.iter()).find(|l| l["person"] == "bo" && l["name"] == APP)?;
        Some(cy.opens(lend["origin"].as_str()?, "/saved").await.0)
    })
    .await;
    assert_eq!(
        saved, 200,
        "the stopped copy holds what the stand-in wrote as it stopped"
    );
    assert_eq!(runs(bo, &elm.image), 1);
}
