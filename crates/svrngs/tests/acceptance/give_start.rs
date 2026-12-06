//! Give: set up and start for the group (catalog §2.8): a computer whose
//! Give can keep says so, and Start it for the group runs the app on one
//! computer, lent to the group, every member reading who keeps it.

use serde_json::json;

use crate::computer::{until, World};
use crate::give::{
    acts, can_give, card_at, card_text, elm, elm_with, keeping, keeping_of, lines, members,
    offered, opened, presses, ready, runs, starts, starts_of, view, write, APP, GIVE,
};

/// G-SET-01 — a computer whose Give can keep says so, once: one `ready`
/// from each computer in the record, both counted among the computers
/// that can keep, and the stand-in kept by nobody, so each page offers
/// Start it for the group.
#[tokio::test(flavor = "multi_thread")]
async fn g_set_01_a_computer_that_can_keep_says_so_once() {
    let world = World::new("g_set_01");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    ready(cy, id).await;
    ready(bo, id).await;
    for at in [cy, bo] {
        let key = at.key().await;
        let read = crate::give::acts(bo, id).await;
        let readies = (read["ops"].as_array().unwrap().iter())
            .filter(|o| o["payload"]["kind"] == "ready" && o["actor"] == key.as_str())
            .count();
        assert_eq!(readies, 1, "{} said it can keep once: {read}", at.name);
        let page = view(at, id, None).await;
        assert!(
            page["apps"][APP].is_null(),
            "the stand-in is kept by nobody: {page}"
        );
        assert!(page["can_keep"].get(&key).is_some(), "{page}");
    }
}

/// G-SET-02 — a computer without Give says nothing it can't do: Bo, with
/// no Give turned on, writes no `ready`, so no page counts it among the
/// computers that can keep.
#[tokio::test(flavor = "multi_thread")]
async fn g_set_02_a_computer_without_give_is_not_counted() {
    let world = World::new("g_set_02");
    let Some(elm) = elm_with(&world, &["cy"], None).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    ready(cy, id).await;
    let bo_key = bo.key().await;
    for at in [cy, bo] {
        let page = view(at, id, None).await;
        assert!(
            page["can_keep"].get(&bo_key).is_none(),
            "{}: {page}",
            at.name
        );
    }
}

/// G-START-01 — Start it for the group: Cy's computer runs the stand-in,
/// one copy, published on loopback alone, and lends it to Elm; Cy's page
/// reads it kept by Cy's computer and Bo's by the same; Bo opens it and
/// reads its one start; Bo's computer runs and lends nothing of it.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_01_start_it_for_the_group() {
    let world = World::new("g_start_01");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    let cy_key = cy.key().await;
    let bos = view(bo, id, None).await;
    assert_eq!(
        bos["apps"][APP]["keeper"], kept["keeper"],
        "Bo's page reads who keeps it: {bos}"
    );
    assert_eq!(kept["keeper"], cy_key.as_str());
    let starts = opened(bo, id, "cy", |_| true).await;
    assert_eq!(lines(&starts), 1, "one start: {starts}");
    let running = cy.running(&elm.image);
    assert_eq!(running.len(), 1, "one stand-in on Cy: {running:?}");
    let published = running[0]["Ports"].as_array().cloned().unwrap_or_default();
    assert!(
        !published.is_empty() && published.iter().all(|p| p["host_ip"] == "127.0.0.1"),
        "published on loopback alone: {published:?}"
    );
    assert_eq!(runs(bo, &elm.image), 0, "Bo runs none");
    let lends = bo.record(&format!("/v1/lends?namespace={id}")).await;
    let lenders: Vec<_> = (lends["lent"].as_array().into_iter().flatten())
        .filter(|l| l["name"] == APP)
        .map(|l| l["person"].clone())
        .collect();
    assert_eq!(lenders, [json!("cy")], "one copy, lent by Cy: {lends}");
}

/// G-START-03 — a second start of a kept app is refused, and the first
/// stands: Bo's Start it for the group over Cy's keeping counts nowhere,
/// said refused, and Cy keeps it, Bo running none.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_03_a_second_start_is_refused() {
    let world = World::new("g_start_03");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    ready(bo, id).await;
    let version = offered(bo, id).await;
    let op = json!({ "kind": "started", "app": APP, "card": version, "agreed": false });
    let (status, said) = write(bo, id, op).await;
    assert!((200..300).contains(&status), "{status} {said}");
    let page = view(bo, id, None).await;
    assert_eq!(
        page["apps"][APP]["act"], kept["act"],
        "the first start stands: {page}"
    );
    let refused = page["refused"].as_array().unwrap();
    assert!(
        refused
            .iter()
            .any(|r| r["app"] == APP && r["refusal"] == "stale"),
        "the second is said refused: {page}"
    );
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    assert_eq!(runs(bo, &elm.image), 0, "Bo runs none");
}

/// G-START-04 — a start from a computer that never said it can keep is
/// refused: Bo, without Give, writes Start it for the group, the page says
/// it refused, nobody keeps it, and nothing runs anywhere.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_04_a_start_from_a_computer_that_cannot_keep_is_refused() {
    let world = World::new("g_start_04");
    let Some(elm) = elm_with(&world, &["cy"], None).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    ready(cy, id).await;
    let version = offered(bo, id).await;
    let op = json!({ "kind": "started", "app": APP, "card": version, "agreed": false });
    let (status, said) = write(bo, id, op).await;
    assert!((200..300).contains(&status), "{status} {said}");
    let page = view(cy, id, None).await;
    assert!(page["apps"][APP].is_null(), "nobody keeps it: {page}");
    let refused = page["refused"].as_array().unwrap();
    assert!(
        refused
            .iter()
            .any(|r| r["app"] == APP && r["refusal"] == "cannot_keep"),
        "{page}"
    );
    assert_eq!(
        runs(cy, &elm.image) + runs(bo, &elm.image),
        0,
        "nothing runs"
    );
}

/// G-START-06 — a keeper whose card differs from the page's says so to its
/// group: Bo brings Give with the stand-in's card A on its shelf, and Cy
/// lends from this computer, its yes to that shelf (can-e71d529ac3eb).
/// Cy's person starts the stand-in by its card B, a version Cy's computer
/// has never had. Cy's computer says in the group that it can't run that
/// version, why and what to do, and runs nothing.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_06_a_keeper_whose_card_differs_says_so() {
    let world = World::new("g_start_06");
    let Some(image) = can_give(&world) else {
        return;
    };
    let Some((cy, bo, id)) = members(&world).await else {
        return;
    };
    let a = card_at(&bo, APP, &card_text(&image, &[], (1, 10)));
    bo.give_brought("elm", &[&a], GIVE).await;
    cy.give_on(&[&a], GIVE).await;
    let b = card_text(&image, &["--listen-after", "0"], (1, 10));
    let b = svrngs_node::custody::cards::entry(APP, &b).unwrap()["version"].clone();
    ready(&cy, &id).await;
    let op = json!({ "kind": "started", "app": APP, "card": b, "agreed": false });
    let (status, said) = write(&cy, &id, op).await;
    assert!((200..300).contains(&status), "Cy starts B: {status} {said}");
    let key = cy.key().await;
    let kept = keeping(&cy, &id, "the page reads it kept by Cy", |k| {
        k["keeper"] == key.as_str()
    })
    .await;
    until(
        "Cy's computer tells its group it can't run this version",
        || async {
            let read = acts(&cy, &id).await;
            let mut ops = read["ops"].as_array()?.clone().into_iter();
            ops.any(|o| {
                o["actor"] == key.as_str()
                    && o["payload"]["kind"] == "failed"
                    && o["payload"]["app"] == APP
                    && o["payload"]["over"] == kept["act"]
            })
            .then_some(())
        },
    )
    .await;
    assert_eq!(runs(&cy, &image), 0, "nothing runs");
    let said = format!(
        "it was started with version {} of its card",
        b.as_str().unwrap()
    );
    assert_eq!(cy.give_said(&said), 1, "said to Cy once, with what to do");
}

/// G-START-08 — a slow start holds back no other app: Cy keeps alpha, and
/// starts beta, whose health stays Starting; Cy's person stops alpha, and
/// alpha is stopped with its copy while beta still starts.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_08_a_slow_start_holds_back_no_other_app() {
    let world = World::new("g_start_08");
    let Some(image) = can_give(&world) else {
        return;
    };
    let Some((cy, _bo, id)) = members(&world).await else {
        return;
    };
    let alpha = card_at(&cy, "alpha", &card_text(&image, &[], (1, 10)));
    let beta = card_at(
        &cy,
        "beta",
        &card_text(&image, &["--never-listen"], (1, 3600)),
    );
    cy.give_brought("elm", &[&alpha, &beta], GIVE).await;
    cy.give_on(&[&alpha, &beta], GIVE).await;
    let kept = starts_of(&cy, &id, "alpha").await;
    until("alpha runs on Cy", || async {
        (runs(&cy, &image) == 1).then_some(())
    })
    .await;
    starts_of(&cy, &id, "beta").await;
    // Beta's container runs, its health Starting, before alpha's stop is
    // asked: asked sooner, Give's round stopped alpha before it began
    // beta (the first run of this scenario passed so, proving nothing).
    until("beta's container runs on Cy beside alpha's", || async {
        (runs(&cy, &image) == 2).then_some(())
    })
    .await;
    presses(
        &cy,
        &id,
        json!({ "kind": "stop_asked", "app": "alpha", "over": kept["act"] }),
    )
    .await;
    keeping_of(
        &cy,
        &id,
        "alpha",
        "alpha is stopped while beta starts",
        |k| k["state"] == "stopped",
    )
    .await;
}
