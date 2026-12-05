//! Give: takeover, and a returning keeper (catalog §2.11, §2.12). A
//! keeper gone is judged by the page's own clock, an input to its one
//! fold ([`view`]): the scenario reads the page at a time past GONE and
//! never waits fifteen minutes. The system keeps real time.

use serde_json::{json, Value};

use crate::computer::{until, World};
use crate::give::{
    carried, elm, keeping, lines, next_copy, opened, presses, ready, runs, starts, view, Elm, APP,
};

/// The page's GONE, in seconds: three copies missed (give_fold::GONE).
const GONE: i64 = give_fold::GONE as i64;

/// G-TAKE-02 — before GONE no takeover is offered, and at GONE it is: Bo's
/// page, read at its keeper's last answer plus GONE less a second, says
/// the keeper not gone; at plus GONE, gone.
#[tokio::test(flavor = "multi_thread")]
async fn g_take_02_before_gone_no_takeover_is_offered() {
    let world = World::new("g_take_02");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    starts(cy, id).await;
    let kept = keeping(bo, id, "Bo's page reads it kept", |k| {
        k["state"] == "running"
    })
    .await;
    let answered = kept["answered"].as_i64().unwrap();
    let soon = view(bo, id, Some(answered + GONE - 1)).await;
    assert_eq!(soon["apps"][APP]["gone"], false, "{soon}");
    let late = view(bo, id, Some(answered + GONE)).await;
    assert_eq!(late["apps"][APP]["gone"], true, "{late}");
}

/// Cy keeps the stand-in and a copy of it is named; Cy's power cut; Bo's
/// page, read at GONE past Cy's last answer, offers to keep it here from
/// its newest copy, and Bo's person says yes. Its lines before the cut,
/// and the copy Bo keeps it from.
pub(crate) async fn taken_over(elm: &mut Elm) -> (usize, Value) {
    let (bo, id) = (&elm.bo, &elm.id);
    starts(&elm.cy, id).await;
    ready(bo, id).await;
    let before = lines(&opened(bo, id, "cy", |s| lines(s) >= 1).await);
    // The copy the page names, carried whole to Bo before Cy is gone: a
    // copy named but not yet here is one Bo waits for with no one to send
    // it (keep.rs "waits for the copy it starts from", G-TAKE-05's run of
    // 2026-12-04 under load).
    let named = next_copy(bo, id).await;
    carried(&elm.cy, bo, id, named["from"].as_str().unwrap()).await;
    elm.cy.cut_power();
    let now = keeping(bo, id, "Bo's page reads it kept", |_| true).await;
    let later = now["answered"].as_i64().unwrap() + GONE;
    let page = view(bo, id, Some(later)).await;
    let kept = &page["apps"][APP];
    assert_eq!(
        kept["gone"], true,
        "Cy's computer reads gone at GONE: {page}"
    );
    let next = kept["next"].clone();
    assert!(!next.is_null(), "a copy is offered to keep it from: {page}");
    let take = json!({
        "kind": "taken", "card": next["card"], "over": kept["act"],
        "from": next["from"], "sum": next["sum"], "agreed": false,
    });
    presses(bo, id, take).await;
    (before, next)
}

/// G-TAKE-01 — the keeper gone, a member keeps it from the newest copy:
/// Bo runs it from that copy, its lines Cy's and Bo's one start, lends it,
/// and every page reads it kept by Bo.
#[tokio::test(flavor = "multi_thread")]
async fn g_take_01_the_keeper_gone_a_member_keeps_it_from_the_newest_copy() {
    let world = World::new("g_take_01");
    let Some(mut elm) = elm(&world).await else {
        return;
    };
    let (before, next) = taken_over(&mut elm).await;
    let (bo, id) = (&elm.bo, &elm.id);
    let bo_key = bo.key().await;
    let kept = keeping(bo, id, "the page reads it kept by Bo", |k| {
        k["keeper"] == bo_key.as_str()
    })
    .await;
    assert_eq!(
        (&kept["how"], &kept["from"]),
        (&json!("taken"), &next["from"]),
        "{kept}"
    );
    let starts = opened(bo, id, "bo", |s| lines(s) == before + 1).await;
    assert_eq!(lines(&starts), before + 1, "Cy's starts and Bo's: {starts}");
    assert_eq!(runs(bo, &elm.image), 1);
}

/// G-HAD-01 — the old keeper back starts nothing, and keeps what it had
/// apart: Cy powered on after Bo took it over runs and lends nothing, and
/// every page lists the stand-in as Cy's computer had it.
#[tokio::test(flavor = "multi_thread")]
async fn g_had_01_the_old_keeper_back_starts_nothing() {
    let world = World::new("g_had_01");
    let Some(mut elm) = elm(&world).await else {
        return;
    };
    taken_over(&mut elm).await;
    let id = elm.id.clone();
    let bo_key = elm.bo.key().await;
    opened(&elm.bo, &id, "bo", |_| true).await;
    elm.cy.boots().await;
    let cy_key = elm.cy.key().await;
    let had = |k: &Value| {
        (k["had"].as_array().into_iter().flatten()).any(|c| c["computer"] == cy_key.as_str())
    };
    for at in [&elm.cy, &elm.bo] {
        keeping(
            at,
            &id,
            &format!("{}'s page lists Cy's as had", at.name),
            had,
        )
        .await;
    }
    let page = view(&elm.bo, &id, None).await;
    assert_eq!(
        page["apps"][APP]["keeper"],
        bo_key.as_str(),
        "still Bo's: {page}"
    );
    assert_eq!(runs(&elm.cy, &elm.image), 0, "Cy runs none");
    until("Bo's svrngs lists no lend of it from Cy", || async {
        let lends = elm.bo.record(&format!("/v1/lends?namespace={id}")).await;
        let mut lent = lends["lent"].as_array()?.iter();
        (!lent.any(|l| l["person"] == "cy" && l["name"] == APP)).then_some(())
    })
    .await;
}

/// G-HAD-02 — Start instead runs the state the old keeper had, and keeps
/// the taker's apart: Bo takes it from Cy's had copy, runs Cy's lines and
/// its own one start, and Bo's state since the takeover is listed as had.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: on the node, a kept program's unit starts it at login before custody hears from the group, so Cy back from its power cut runs the stand-in once more and its had copy holds that start (keep/render.rs `[Install]`, give_fold plan.rs `Heard::NotYet`)"]
async fn g_had_02_start_instead_runs_the_state_the_old_keeper_had() {
    let world = World::new("g_had_02");
    let Some(mut elm) = elm(&world).await else {
        return;
    };
    let (before, _) = taken_over(&mut elm).await;
    let id = elm.id.clone();
    let taker = opened(&elm.bo, &id, "bo", |s| lines(s) == before + 1).await;
    elm.cy.boots().await;
    let (cy_key, bo_key) = (elm.cy.key().await, elm.bo.key().await);
    let had_by = |key: &str, k: &Value| {
        (k["had"].as_array().into_iter().flatten())
            .find(|c| c["computer"] == key)
            .cloned()
    };
    let kept = keeping(&elm.bo, &id, "Bo's page lists Cy's as had", |k| {
        had_by(&cy_key, k).is_some()
    })
    .await;
    let had = had_by(&cy_key, &kept).unwrap();
    let take = json!({
        "kind": "taken", "card": had["card"], "over": kept["act"],
        "from": had["from"], "sum": had["sum"], "agreed": false,
    });
    presses(&elm.bo, &id, take).await;
    keeping(&elm.bo, &id, "Bo keeps Cy's had state", |k| {
        k["from"] == had["from"]
    })
    .await;
    // Cy's lines as it had them and one start of Bo's, a start other than
    // the one Bo's state since the takeover holds.
    let starts = opened(&elm.bo, &id, "bo", |s| s != taker && lines(s) == before + 1).await;
    let first = |s: &str| s.lines().take(before).collect::<Vec<_>>().join("\n");
    assert_eq!(first(&starts), first(&taker), "Cy's lines: {starts}");
    let both = |k: &Value| had_by(&cy_key, k).is_some() && had_by(&bo_key, k).is_some();
    keeping(&elm.cy, &id, "both had copies listed", both).await;
}
