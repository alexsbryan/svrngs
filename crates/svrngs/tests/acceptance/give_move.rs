//! Give: open and move (catalog §2.9, §2.10). A move is its two people's
//! word on their own pages, and the app starts on the other computer from
//! the state its keeper stopped with, the stop's own write in it.

use serde_json::json;

use crate::computer::until;
use crate::computer::World;
use crate::give::{
    carried, elm, keeping, lines, opened, presses, read_starts, ready, refused, runs, starts, view,
    APP,
};

/// G-MOVE-01 — Cy offers the stand-in to Bo's computer and Bo says yes:
/// Cy stops it, its last state copied with what the stop wrote (`saved`),
/// the record says the move, and Bo's computer starts it from exactly
/// that copy and lends it; Cy runs none, and Cy opens Bo's.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: a move copies the app's state while it runs, writes the move, then stops it, so what the app writes as it stops is in no copy: Bo's /saved answers 404 (apps/give/src/keep.rs:806-825, `hand`)"]
async fn g_move_01_a_move_on_its_persons_yes_starts_from_the_last_state() {
    let world = World::new("g_move_01");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    ready(bo, id).await;
    let before = lines(&opened(bo, id, "cy", |s| lines(s) >= 1).await);
    let bo_key = bo.key().await;
    presses(
        cy,
        id,
        json!({ "kind": "offered", "over": kept["act"], "to": bo_key }),
    )
    .await;
    let offer = keeping(bo, id, "Bo's page reads the offer", |k| {
        k["offer"]["answer"] == "waiting"
    })
    .await;
    presses(
        bo,
        id,
        json!({ "kind": "accepted", "offer": offer["offer"]["act"], "agreed": false }),
    )
    .await;
    let moved = keeping(cy, id, "the page reads it kept by Bo", |k| {
        k["keeper"] == bo_key.as_str()
    })
    .await;
    assert_eq!(moved["how"], "moved", "{moved}");
    let from = moved["from"]
        .as_str()
        .expect("a move names its copy")
        .to_string();
    carried(cy, bo, id, &from).await;
    let starts = opened(cy, id, "bo", |s| lines(s) == before + 1).await;
    assert_eq!(
        lines(&starts),
        before + 1,
        "Cy's starts and Bo's one: {starts}"
    );
    let saved = until("Cy opens what the stop saved on Bo's", || async {
        let lends = cy.record(&format!("/v1/lends?namespace={id}")).await;
        let lend =
            (lends["lent"].as_array()?.iter()).find(|l| l["person"] == "bo" && l["name"] == APP)?;
        let (status, _) = cy.opens(lend["origin"].as_str()?, "/saved").await;
        Some(status)
    })
    .await;
    assert_eq!(
        saved, 200,
        "the copy holds what the stand-in wrote as it stopped"
    );
    assert_eq!(runs(cy, &elm.image), 0, "Cy runs none");
    assert_eq!(runs(bo, &elm.image), 1, "Bo runs one");
}

/// G-MOVE-03 — a no leaves it where it was: Bo declines, Cy keeps it,
/// running and lent, and Cy may offer again.
#[tokio::test(flavor = "multi_thread")]
async fn g_move_03_a_no_leaves_it_where_it_was() {
    let world = World::new("g_move_03");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    ready(bo, id).await;
    let bo_key = bo.key().await;
    let offer = json!({ "kind": "offered", "over": kept["act"], "to": bo_key });
    presses(cy, id, offer.clone()).await;
    let asked = keeping(bo, id, "Bo's page reads the offer", |k| {
        k["offer"]["answer"] == "waiting"
    })
    .await;
    presses(
        bo,
        id,
        json!({ "kind": "declined", "offer": asked["offer"]["act"] }),
    )
    .await;
    let said = keeping(cy, id, "Cy's page reads the no", |k| {
        k["offer"]["answer"] == "no"
    })
    .await;
    assert_eq!(said["act"], kept["act"], "still Cy's keeping: {said}");
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    assert_eq!(runs(cy, &elm.image), 1);
    presses(cy, id, offer).await;
    keeping(cy, id, "Cy offers again", |k| {
        k["offer"]["answer"] == "waiting"
    })
    .await;
}

/// G-MOVE-04 — who may offer and answer: an offer by a person who does
/// not keep it, an offer to the keeper's own computer, and an answer by
/// anyone but the person it is offered to are each refused, and the app
/// runs on where it was.
#[tokio::test(flavor = "multi_thread")]
async fn g_move_04_who_may_offer_and_answer() {
    let world = World::new("g_move_04");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    ready(bo, id).await;
    let (cy_key, bo_key) = (cy.key().await, bo.key().await);
    let over = kept["act"].clone();
    refused(
        bo,
        id,
        json!({ "kind": "offered", "over": over, "to": bo_key }),
        "not_yours",
    )
    .await;
    refused(
        cy,
        id,
        json!({ "kind": "offered", "over": over, "to": cy_key }),
        "kept_there",
    )
    .await;
    presses(
        cy,
        id,
        json!({ "kind": "offered", "over": over, "to": bo_key }),
    )
    .await;
    let asked = keeping(cy, id, "the offer stands", |k| {
        k["offer"]["answer"] == "waiting"
    })
    .await;
    let answer = json!({ "kind": "accepted", "offer": asked["offer"]["act"], "agreed": false });
    refused(cy, id, answer, "not_asked").await;
    let page = view(bo, id, None).await;
    assert_eq!(page["apps"][APP]["keeper"], cy_key.as_str(), "{page}");
    assert_eq!(page["apps"][APP]["offer"]["answer"], "waiting", "{page}");
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    assert_eq!(runs(bo, &elm.image), 0, "Bo runs none");
}

/// G-OPEN-03 — Stop lending a given app on its keeper's home page, as
/// today has it: the stand-in runs on unlent, so Bo opens nothing, while
/// every Give page still reads it kept by Cy. The catalog leaves who may
/// unlend a given app, and what it means, to a ruling.
#[tokio::test(flavor = "multi_thread")]
async fn g_open_03_stop_lending_a_given_app_on_the_home_page() {
    let world = World::new("g_open_03");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    let (status, said) = cy
        .home_page("POST", "/lent", Some(json!({ "lend": APP, "to": "stop" })))
        .await;
    assert!(
        (200..300).contains(&status),
        "Stop lending: {status} {said}"
    );
    until("Bo opens it no more", || async {
        read_starts(bo, id, "cy").await.is_none().then_some(())
    })
    .await;
    assert_eq!(runs(cy, &elm.image), 1, "it runs on, unlent");
    let page = view(bo, id, None).await;
    assert_eq!(
        page["apps"][APP]["act"], kept["act"],
        "still kept by Cy: {page}"
    );
}
