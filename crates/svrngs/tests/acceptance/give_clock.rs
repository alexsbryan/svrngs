//! Give's scenarios that turn on its own minute (catalog §2.8, §2.10,
//! §2.11, §2.13, §2.14), and its upgrade (§2.6). Give tries a failed
//! start, move or stop again after RETRY and calls a copy bad only if it
//! exits within EARLY, each 60 s with no setting (apps/give/fold/src/
//! plan.rs `RETRY`, `EARLY`). A scenario waits that minute out on the
//! wall, each wait an event the group or the computer says, under the
//! hang guard, never a bound on time (can-831cdf60283f): no clock is
//! moved, since svrngs holds the node to the wall by its own 60 s windows
//! (a session's proof, a pass between computers). Where a fault is
//! needed, this computer refuses the write a step makes (computer.rs
//! `unwritable`), as a full or read-only disk refuses it.

use std::path::PathBuf;

use serde_json::{json, Value};

use crate::computer::{until, Computer, Release, Tell, World};
use crate::give::{
    acts, can_give, card_at, card_text, crashes, elm_of, elm_with, keeping, lines, members, opened,
    presses, published, read_starts, ready, runs, said_by, starts, starts_of, view, APP, GIVE,
};
use crate::give_take::taken_over;

/// Give's EARLY, in seconds: the catalog's, as the plan has it.
const EARLY: i64 = 60;

/// Once `at`'s page reads a copy of the stand-in that the computer of
/// `key` said more than EARLY after `since`, by the record's own times:
/// that computer has looked at it past its first minute.
async fn copied_past_early(at: &Computer, id: &str, key: &str, since: &Value) {
    let since = since.as_i64().expect("a keeping says since when");
    let what = format!("{}'s page reads a copy said past EARLY", at.name);
    until(&what, || async {
        let read = acts(at, id).await;
        let past = (read["ops"].as_array()?.iter()).any(|o| {
            o["payload"]["kind"] == "copied"
                && o["actor"] == key
                && o["ts_unix"].as_i64().is_some_and(|t| t > since + EARLY)
        });
        past.then_some(())
    })
    .await;
}

/// Each running container of `app`'s on `at` (its program's, `give-<app>`).
fn running_of(at: &Computer, image: &str, app: &str) -> Vec<Value> {
    let named = |c: &Value| {
        (c["Names"].as_array().into_iter().flatten()).any(|n| {
            n.as_str()
                .is_some_and(|n| n.starts_with(&format!("give-{app}-")))
        })
    };
    at.running(image).into_iter().filter(named).collect()
}

/// G-START-05 — a fresh start that never becomes healthy is not lent, and
/// is tried again only after RETRY: Cy keeps alpha, and starts beta, which
/// never answers its health. Beta is stopped, lent nowhere, and every page
/// reads it kept by Cy, so Bo's reads "Starting on Cy's computer…"; read
/// right after its failure it has started once, and Cy's computer starts
/// it again once RETRY has passed.
#[tokio::test(flavor = "multi_thread")]
async fn g_start_05_an_unhealthy_start_is_tried_again_after_retry() {
    let world = World::new("g_start_05");
    let Some(image) = can_give(&world) else {
        return;
    };
    let Some((cy, bo, id)) = members(&world).await else {
        return;
    };
    let alpha = card_at(&cy, "alpha", &card_text(&image, &[], (1, 10)));
    let beta = card_at(&cy, "beta", &card_text(&image, &["--never-listen"], (1, 3)));
    cy.give_brought("elm", &[&alpha, &beta], GIVE).await;
    cy.give_on(&[&alpha, &beta], GIVE).await;
    starts_of(&cy, &id, "alpha").await;
    let key = cy.key().await;
    starts_of(&cy, &id, "beta").await;
    let failed = "beta did not start here";
    until("Cy's computer says beta did not start", || async {
        (cy.give_said(failed) >= 1).then_some(())
    })
    .await;
    assert_eq!(
        cy.give_said(failed),
        1,
        "one start, read right after its failure"
    );
    until("beta is stopped on Cy", || async {
        running_of(&cy, &image, "beta").is_empty().then_some(())
    })
    .await;
    let lends = bo.record(&format!("/v1/lends?namespace={id}")).await;
    let lent = (lends["lent"].as_array().into_iter().flatten()).any(|l| l["name"] == "beta");
    assert!(
        !lent,
        "beta is lent nowhere, so Bo's page reads it Starting: {lends}"
    );
    let page = view(&bo, &id, None).await;
    let beta_kept = &page["apps"]["beta"];
    assert_eq!(
        (
            &beta_kept["keeper"],
            &beta_kept["state"],
            &beta_kept["failed"]
        ),
        (&json!(key), &json!("running"), &Value::Null),
        "Bo's page reads beta kept by Cy, starting: {page}"
    );
    until("Cy's computer starts beta again past RETRY", || async {
        (cy.give_said(failed) >= 2).then_some(())
    })
    .await;
}

/// G-TAKE-05 — an app that exits after its first minute is not called a
/// bad copy: Bo keeps the stand-in from Cy's copy, Bo's computer copies it
/// past EARLY, then it exits 1; Bo's computer looks again, twice, and says
/// no `failed` of it, and no page reads it failed.
#[tokio::test(flavor = "multi_thread")]
async fn g_take_05_an_exit_after_early_is_not_a_bad_copy() {
    let world = World::new("g_take_05");
    let Some(mut elm) = elm_with(&world, &["cy", "bo"], None).await else {
        return;
    };
    let (before, _) = taken_over(&mut elm).await;
    let (bo, id) = (&elm.bo, &elm.id);
    let bo_key = bo.key().await;
    let kept = keeping(bo, id, "Bo keeps it", |k| k["keeper"] == bo_key.as_str()).await;
    opened(bo, id, "bo", |s| lines(s) == before + 1).await;
    copied_past_early(bo, id, &bo_key, &kept["since"]).await;
    crashes(bo, &elm.image).await;
    // Two copies said since it exited, Bo's computer having looked at it
    // between, or a `failed` said first.
    let n = said_by(bo, id, "copied", &bo_key).await.len();
    until("Bo's computer looks again since it exited", || async {
        let copied = said_by(bo, id, "copied", &bo_key).await.len() >= n + 2;
        let failed = !said_by(bo, id, "failed", &bo_key).await.is_empty();
        (copied || failed).then_some(())
    })
    .await;
    let failed = said_by(bo, id, "failed", &bo_key).await;
    assert!(failed.is_empty(), "no failed act: {failed:?}");
    let page = view(bo, id, None).await;
    assert_eq!(
        (&page["apps"][APP]["act"], &page["apps"][APP]["failed"]),
        (&kept["act"], &Value::Null),
        "no page reads it failed: {page}"
    );
}

/// G-CRASH-01 — an app the group keeps that crashes past its first minute
/// is started again: Cy's computer copies the stand-in past EARLY, then it
/// exits 1; it runs on Cy again, from its own state, lent, and Bo opens it
/// with its first start and the one after.
#[tokio::test(flavor = "multi_thread")]
async fn g_crash_01_a_crash_past_early_is_started_again() {
    let world = World::new("g_crash_01");
    let Some(elm) = elm_with(&world, &["cy", "bo"], None).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    let key = cy.key().await;
    copied_past_early(bo, id, &key, &kept["since"]).await;
    crashes(cy, &elm.image).await;
    opened(bo, id, "cy", |s| lines(s) == 2).await;
    assert_eq!(runs(cy, &elm.image), 1, "one stand-in runs on Cy");
}

/// Where `at`'s computer copies the stand-in into the group `id`'s folder
/// as it keeps it (custody/run.rs, `give/<app>/<key>`), made if missing.
async fn copies_dir(at: &Computer, id: &str) -> PathBuf {
    let dir = (at.folder(id).await)
        .join("give")
        .join(APP)
        .join(at.key().await);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// G-MOVE-07 — a move that fails before it is written leaves the app
/// running where it was: Cy's computer can't write the move's last copy
/// as Bo says yes, so it is not taken; Cy runs it on, on the same port,
/// lent again, its starts kept; nothing says it moved, and Bo runs none.
/// Once the copy can be written and RETRY has passed, the move completes.
#[tokio::test(flavor = "multi_thread")]
async fn g_move_07_a_failed_move_runs_on_where_it_was() {
    let world = World::new("g_move_07");
    let Some(elm) = elm_with(&world, &["cy", "bo"], None).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    ready(bo, id).await;
    let before = opened(bo, id, "cy", |s| lines(s) >= 1).await;
    let port = published(cy, &elm.image);
    let (cy_key, bo_key) = (cy.key().await, bo.key().await);
    let copies = copies_dir(cy, id).await;
    cy.unwritable(&copies, true);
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
    let yes = json!({ "kind": "accepted", "offer": offer["offer"]["act"], "agreed": false });
    presses(bo, id, yes).await;
    let failed = "standin did not move to";
    until("Cy's computer says the move failed", || async {
        (cy.give_said(failed) >= 1).then_some(())
    })
    .await;
    cy.unwritable(&copies, false);
    let again = opened(bo, id, "cy", |s| s.starts_with(&before)).await;
    assert!(again.starts_with(&before), "its own state: {again}");
    assert_eq!(published(cy, &elm.image), port, "on the same port");
    assert_eq!(runs(bo, &elm.image), 0, "Bo runs none");
    assert!(
        said_by(cy, id, "moved", &cy_key).await.is_empty(),
        "nothing says it moved"
    );
    let page = view(bo, id, None).await;
    assert_eq!(
        page["apps"][APP]["keeper"],
        cy_key.as_str(),
        "still Cy's: {page}"
    );
    keeping(cy, id, "the move completes past RETRY", |k| {
        k["keeper"] == bo_key.as_str()
    })
    .await;
    let after = opened(cy, id, "bo", |s| {
        s.starts_with(&before) && lines(s) > lines(&before)
    })
    .await;
    assert_eq!(
        lines(&after),
        lines(&before) + 2,
        "Cy's starts, its start again after the failed move, and Bo's one: {after}"
    );
    assert_eq!(runs(cy, &elm.image), 0, "Cy runs none");
}

/// The stop of the stand-in, as `at`'s page reads it, once the step it
/// says failed last is `step`.
async fn stop_failed(at: &Computer, id: &str, step: &str) -> Value {
    let what = format!("{}'s page reads the stop's {step} failed", at.name);
    keeping(at, id, &what, |k| k["stop"]["failed"]["step"] == step).await["stop"].clone()
}

/// Give's controller on `at` killed, and once what keeps it started it
/// again.
async fn controller_restarted(at: &Computer) {
    let was = at.controller(GIVE);
    at.controller_killed(GIVE);
    until("Give's controller started again", || async {
        let now = at.controller(GIVE);
        (now.running && now.run.is_some() && now.run != was.run).then_some(())
    })
    .await;
}

/// The one stand-in running on `at` is still `running`, the same
/// container: else what its podman says of each.
fn still(at: &Computer, image: &str, running: &Value, what: &str) {
    let now: Vec<_> = at.running(image).iter().map(|c| c["Id"].clone()).collect();
    assert!(
        now == [running.clone()],
        "{what}: {now:?}, of {}",
        at.podman(&["ps", "-a", "--format", "{{.ID}} {{.Names}} {{.Status}}"])
            .out
    );
}

/// G-STOP-03 — a stop that fails names its step, and the same stop
/// finishes: Cy's person stops the stand-in while Cy's computer can't
/// write its lends, then while its user manager refuses to stop the app's
/// job (a group's app stopped has the same file as running, render.rs
/// `container`, so no write of it fails the stop), then can't write the
/// copy, Cy's svrngs killed or RETRY passed between each. Each page reads each step
/// that failed, why, and the stop still pending; nothing is started or
/// lent again; once the last refusal clears and svrngs is killed again,
/// the stop finishes as the same stop, said once, with its copy.
#[tokio::test(flavor = "multi_thread")]
async fn g_stop_03_a_failed_stop_names_its_step_and_finishes() {
    let world = World::new("g_stop_03");
    let Some(elm) = elm_with(&world, &["cy", "bo"], None).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let kept = starts(cy, id).await;
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    let running = cy.running(&elm.image)[0]["Id"].clone();
    let lends = cy.home.join(".svrngs/lends");
    let containers = cy.running(&elm.image);
    let unit = containers[0]["Labels"]["PODMAN_SYSTEMD_UNIT"].as_str();
    let unit =
        unit.unwrap_or_else(|| panic!("the stand-in's job, as Podman names it: {containers:?}"));
    let copies = copies_dir(cy, id).await;
    cy.unwritable(&lends, true);
    presses(cy, id, json!({ "kind": "stop_asked", "over": kept["act"] })).await;
    let stop = stop_failed(bo, id, "unlend").await;
    let why = stop["failed"]["why"].as_str().unwrap_or_default();
    assert!(why.contains("ermission denied"), "{stop}");
    still(cy, &elm.image, &running, "it runs on, the same");

    cy.unwritable(&lends, false);
    cy.refuses_stop(unit, true);
    controller_restarted(cy).await;
    let next = stop_failed(bo, id, "stop").await;
    assert_eq!(next["act"], stop["act"], "the same stop: {next}");
    still(cy, &elm.image, &running, "not started again");
    until("Bo opens it no more: unlent", || async {
        read_starts(bo, id, "cy").await.is_none().then_some(())
    })
    .await;

    cy.refuses_stop(unit, false);
    cy.unwritable(&copies, true);
    let next = stop_failed(bo, id, "copy").await;
    assert_eq!(next["act"], stop["act"], "the same stop: {next}");
    assert_eq!(runs(cy, &elm.image), 0, "stopped, and not started again");

    cy.unwritable(&copies, false);
    controller_restarted(cy).await;
    let done = keeping(bo, id, "Bo's page reads it stopped", |k| {
        k["state"] == "stopped"
    })
    .await;
    assert_eq!(done["stop"]["act"], stop["act"], "the same stop: {done}");
    let copy = &done["stop"]["copy"];
    assert!(
        copy["from"].is_string() && copy["sum"].is_string(),
        "with its copy: {done}"
    );
    let cy_key = cy.key().await;
    let read = acts(bo, id).await;
    let said = (read["ops"].as_array().into_iter().flatten())
        .filter(|o| o["payload"]["kind"] == "stopped" && o["actor"] == cy_key.as_str())
        .count();
    assert_eq!(said, 1, "said once: {read}");
    assert_eq!(runs(cy, &elm.image), 0, "nothing runs");
    assert!(read_starts(bo, id, "cy").await.is_none(), "lent nowhere");
}

/// K-UP-05 — an update adopts what the last release's Give keeps: both
/// computers on the last release, Bo keeps the stand-in taken over from
/// Cy, whose copy every page lists as had. Bo's person stops it; Bo's
/// podman holds the copy's export while Bo's svrngs is stopped, so the
/// stop is written down with its copy, whole, and not said. Both updated
/// to this build, Bo's Give says the stop as the same stop, with the same
/// copy, once; nothing runs, and Cy's had copy is listed still.
#[tokio::test(flavor = "multi_thread")]
async fn k_up_05_an_update_adopts_what_give_keeps() {
    let world = World::new("k_up_05");
    let release = match Release::last() {
        Ok(release) => release,
        Err(why) => return crate::unjudged::never_ran(&format!("k_up_05: {why}")),
    };
    let on = ["cy", "bo"];
    let Some(mut elm) = elm_of(&world, &on, None, &["bo"], Some(&release)).await else {
        return;
    };
    taken_over(&mut elm).await;
    elm.cy.boots().await;
    let id = elm.id.clone();
    let (cy_key, bo_key) = (elm.cy.key().await, elm.bo.key().await);
    let had = |k: &Value| {
        (k["had"].as_array().into_iter().flatten()).any(|c| c["computer"] == cy_key.as_str())
    };
    let kept = keeping(&elm.bo, &id, "Bo keeps it, Cy's listed as had", |k| {
        k["keeper"] == bo_key.as_str() && had(k)
    })
    .await;

    let bo = &elm.bo;
    bo.hold("podman", "volume export");
    presses(
        bo,
        &id,
        json!({ "kind": "stop_asked", "over": kept["act"] }),
    )
    .await;
    bo.holding("podman").await;
    bo.tell("svrngs.service", Tell::Stop);
    bo.let_go("podman");
    let at = bo.home.join(".give").join(format!("{APP}.stopping"));
    let written = until("Bo's stop written down with its copy", || async {
        let text = std::fs::read_to_string(&at).ok()?;
        let lines: Vec<String> = text.lines().map(String::from).collect();
        (lines.len() == 3).then_some(lines)
    })
    .await;
    until("Bo's Give could not say it", || async {
        (bo.give_said("it is stopped and copied, and the group could not be told") > 0)
            .then_some(())
    })
    .await;

    elm.cy.updated().await;
    elm.bo.updated().await;
    let (cy, bo) = (&elm.cy, &elm.bo);
    let done = keeping(bo, &id, "Bo's page reads it stopped", |k| {
        k["state"] == "stopped"
    })
    .await;
    let copy = &done["stop"]["copy"];
    assert_eq!(
        (&done["stop"]["act"], &copy["from"], &copy["sum"]),
        (&json!(written[0]), &json!(written[1]), &json!(written[2])),
        "the same stop, with the same copy: {done}"
    );
    let read = acts(bo, &id).await;
    let said = (read["ops"].as_array().into_iter().flatten())
        .filter(|o| o["payload"]["kind"] == "stopped" && o["actor"] == bo_key.as_str())
        .count();
    assert_eq!(said, 1, "said once: {read}");
    assert_eq!(
        (runs(cy, &elm.image), runs(bo, &elm.image)),
        (0, 0),
        "nothing runs"
    );
    for at in [cy, bo] {
        let what = format!("{}'s page lists Cy's as had still", at.name);
        keeping(at, &id, &what, had).await;
    }
}

/// K-UP-06 — an update keeps what the last release's Give runs, its state
/// where it was and its person's yes with it: on the last release Bo, who
/// never brought Give's shelf, keeps the stand-in, started once, its volume
/// counting that start. Both updated to this build, Bo's svrngs stops that
/// Give, takes its keeping as its own and lends from Bo's computer, nothing
/// asked of Bo, no yes among them: the stand-in runs again from the same
/// volume, its count two starts, never one (its volume wiped), by the same
/// act, started once; Give's unit is stopped and gone, with its pod and
/// `~/.give`; one container runs.
#[tokio::test(flavor = "multi_thread")]
async fn k_up_06_an_update_keeps_what_give_runs_with_its_state() {
    let world = World::new("k_up_06");
    let release = match Release::last() {
        Ok(release) => release,
        Err(why) => return crate::unjudged::never_ran(&format!("k_up_06: {why}")),
    };
    let Some(mut elm) = elm_of(&world, &["bo"], None, &[], Some(&release)).await else {
        return;
    };
    let id = elm.id.clone();
    let kept = starts(&elm.bo, &id).await;
    opened(&elm.cy, &id, "bo", |s| lines(s) == 1).await;

    elm.cy.updated().await;
    elm.bo.updated().await;
    let (cy, bo) = (&elm.cy, &elm.bo);
    until("Bo's svrngs lends the stand-in it took up", || async {
        (bo.give_said(&format!("{APP} lent to")) > 0).then_some(())
    })
    .await;
    assert_eq!(
        bo.give_said("say yes to Give's cards"),
        0,
        "no yes asked of Bo"
    );
    let read = opened(cy, &id, "bo", |s| lines(s) > 0).await;
    assert_eq!(
        lines(&read),
        2,
        "the same volume, started once more: {read}"
    );
    let bo_key = bo.key().await;
    let now = keeping(cy, &id, "Bo keeps it still", |k| {
        k["keeper"] == bo_key.as_str()
    })
    .await;
    assert_eq!(now["act"], kept["act"], "the same act: {now}");
    let started = said_by(cy, &id, "started", &bo_key).await;
    assert_eq!(started.len(), 1, "started once: {started:?}");
    assert!(
        bo.home.join(".svrngs/custody/lending").is_file(),
        "lending from Bo's computer is on"
    );
    let give = bo.job("give.service");
    assert!(
        !give.running && !give.at_login,
        "Give's own program is stopped: {give:?}"
    );
    for gone in [".config/systemd/user/give.service", ".give"] {
        assert!(!bo.home.join(gone).exists(), "{gone} is gone");
    }
    let pod = bo.podman(&["pod", "exists", &format!("give-{APP}")]);
    assert_ne!(pod.code, 0, "Give's pod is gone: {pod:?}");
    assert_eq!(
        (runs(cy, &elm.image), runs(bo, &elm.image)),
        (0, 1),
        "one runs"
    );
}
