//! Give takeover and a returning keeper (catalog §2.11, §2.12): GONE is judged by the page's own clock ([`view`]), so
//! no scenario waits fifteen minutes.

use serde_json::{json, Value};

use crate::computer::{until, World};
use crate::give::{
    carried, elm, keeping, lines, next_copy, opened, presses, ready, runs, starts, view, Elm, APP,
};

/// The page's GONE, in seconds: three copies missed (give_fold::GONE).
const GONE: i64 = give_fold::GONE as i64;

/// G-TAKE-02: Bo's page read at the keeper's last answer plus GONE less a second says not gone; at plus GONE, gone and
/// a takeover offered.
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

/// Cy keeps the stand-in with a named copy, loses power; Bo takes it over from the newest copy past GONE. Returns its
/// lines before the cut and that copy.
pub(crate) async fn taken_over(elm: &mut Elm) -> (usize, Value) {
    let (bo, id) = (&elm.bo, &elm.id);
    starts(&elm.cy, id).await;
    ready(bo, id).await;
    let before = lines(&opened(bo, id, "cy", |s| lines(s) >= 1).await);
    // Carry the named copy whole to Bo before Cy is gone: a copy named but not here leaves Bo waiting with no one to
    // send it (G-TAKE-05, 2026-12-04).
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

/// G-TAKE-01: the keeper gone, Bo keeps it from the newest copy: Cy's lines plus one start of Bo's, lent, every page
/// reading it kept by Bo.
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

/// G-HAD-01: the old keeper back starts nothing: Cy powered on after Bo's takeover runs and lends nothing; every page
/// lists the stand-in as Cy had it.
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

/// G-HAD-02: Start instead runs the old keeper's state and keeps the taker's apart: Bo runs Cy's had copy; Bo's state
/// since takeover is listed as had.
#[tokio::test(flavor = "multi_thread")]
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
