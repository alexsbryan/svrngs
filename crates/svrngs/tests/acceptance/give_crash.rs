//! Give: crash, reboot, shutdown (catalog §2.14): what a group keeps runs
//! on, and stays lent, whatever happens to the program that keeps it or
//! the computer it runs on.

use crate::computer::{until, World};
use crate::give::{elm, lines, opened, said_by, starts, GIVE};

/// Once the group hears from `keeper`'s computer again, keeping what it
/// keeps: two copies said past the `n` it had said (two, so neither is one
/// a program cut short had in flight), as the keeper says each while the
/// app runs there (keep.rs `Snapshot`).
pub(crate) async fn copies_again(at: &crate::computer::Computer, id: &str, key: &str, n: usize) {
    until("the keeper says copies again", || async {
        (said_by(at, id, "copied", key).await.len() >= n + 2).then_some(())
    })
    .await;
}

/// G-CRASH-02 — Give's program restarted while keeping runs the app on,
/// lent: Cy's controller killed and started again by what keeps it, the
/// stand-in still runs there, is copied to the group again, and Bo opens
/// it with every start it had (one more, at most, for a restart).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: Give's program started again stops the app and starts it on a new port, and svrngs refuses that share, \"standin is already shared from port …: add --replace\", so Give stops the app and tries again every 60 s for good (apps/give/src/keep.rs:633-657, crates/svrngs-node/src/share.rs:305)"]
async fn g_crash_02_give_restarted_runs_the_app_on_lent() {
    let world = World::new("g_crash_02");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    starts(cy, id).await;
    let before = opened(bo, id, "cy", |s| lines(s) == 1).await;
    let was = cy.controller(GIVE);
    cy.controller_killed(GIVE);
    let again =
        |j: &crate::computer::Job| (j.running && j.run.is_some() && j.run != was.run).then_some(());
    until("Give's controller started again", || async {
        again(&cy.controller(GIVE))
    })
    .await;
    let key = cy.key().await;
    let n = said_by(bo, id, "copied", &key).await.len();
    copies_again(bo, id, &key, n).await;
    let after = opened(bo, id, "cy", |s| s.starts_with(&before)).await;
    assert!(lines(&after) <= lines(&before) + 1, "{after}");
}

/// G-CRASH-03 — a computer whose power is cut while keeping runs the app
/// again once it is back, lent: Cy's computer cut off and started again,
/// its person logged in, the stand-in runs there from its own state, is
/// copied to the group again, and Bo opens it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "known failure: after the power cut Give starts the app on a new port, and svrngs, which keeps a lend across its restart, refuses that share, \"standin is already shared from port …: add --replace\", so Give stops the app and tries again every 60 s for good (apps/give/src/keep.rs:633-657, crates/svrngs-node/src/share.rs:305)"]
async fn g_crash_03_a_computer_back_from_a_power_cut_runs_the_app_lent() {
    let world = World::new("g_crash_03");
    let Some(mut elm) = elm(&world).await else {
        return;
    };
    starts(&elm.cy, &elm.id).await;
    let before = opened(&elm.bo, &elm.id, "cy", |s| lines(s) == 1).await;
    let key = elm.cy.key().await;
    let n = said_by(&elm.bo, &elm.id, "copied", &key).await.len();
    elm.cy.cut_power();
    elm.cy.boots().await;
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    copies_again(bo, id, &key, n).await;
    let after = opened(bo, id, "cy", |s| {
        s.starts_with(&before) && lines(s) > lines(&before)
    })
    .await;
    assert_eq!(
        lines(&after),
        lines(&before) + 1,
        "one start after the boot: {after}"
    );
    assert_eq!(
        crate::give::runs(cy, &elm.image),
        1,
        "one stand-in runs on Cy"
    );
}

/// G-CRASH-06 — svrngs killed under a running given app and started again
/// by the OS leaves the app running, the same containers, and lent: Bo
/// opens it with its one start.
#[tokio::test(flavor = "multi_thread")]
async fn g_crash_06_svrngs_restarting_leaves_a_given_app_running_and_lent() {
    let world = World::new("g_crash_06");
    let Some(elm) = elm(&world).await else {
        return;
    };
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    starts(cy, id).await;
    opened(bo, id, "cy", |s| lines(s) == 1).await;
    let ids = |at: &crate::computer::Computer| {
        let mut ids: Vec<_> = at
            .running(&elm.image)
            .iter()
            .map(|c| c["Id"].clone())
            .collect();
        ids.sort_by_key(|v| v.to_string());
        ids
    };
    let was = ids(cy);
    let api = cy.api_port();
    let svrngs = cy.holder(api).expect("svrngs's own job holds its api port");
    cy.kill("KILL", svrngs.pid.unwrap());
    cy.held(api, "svrngs started again by the OS", |j| {
        j.running && j.run != svrngs.run
    })
    .await;
    let after = opened(bo, id, "cy", |_| true).await;
    assert_eq!(lines(&after), 1, "the same run: {after}");
    assert_eq!(ids(cy), was, "the same containers");
}

/// G-SHUT-01 — a clean shutdown keeps the last state, and the app comes
/// back at the next login: Cy's person logs out and in, every program
/// told to stop and waited for; the stand-in then runs on Cy from its own
/// state (its start before, the line its stop wrote kept), lent, and Bo
/// opens it.
#[tokio::test(flavor = "multi_thread")]
async fn g_shut_01_a_clean_shutdown_and_the_next_login() {
    let world = World::new("g_shut_01");
    let Some(mut elm) = elm(&world).await else {
        return;
    };
    starts(&elm.cy, &elm.id).await;
    let before = opened(&elm.bo, &elm.id, "cy", |s| lines(s) == 1).await;
    elm.cy.restart(true).await;
    let (cy, bo, id) = (&elm.cy, &elm.bo, &elm.id);
    let after = opened(bo, id, "cy", |s| {
        s.starts_with(&before) && lines(s) > lines(&before)
    })
    .await;
    assert_eq!(
        lines(&after),
        2,
        "its start before and one after the login: {after}"
    );
    let saved = until("Bo opens what the stand-in saved as it stopped", || async {
        let lends = bo.record(&format!("/v1/lends?namespace={id}")).await;
        let lend = (lends["lent"].as_array()?.iter())
            .find(|l| l["person"] == "cy" && l["name"] == crate::give::APP)?;
        Some(bo.opens(lend["origin"].as_str()?, "/saved").await.0)
    })
    .await;
    assert_eq!(
        saved, 200,
        "the state it stopped with is the state it runs from"
    );
    assert_eq!(
        crate::give::runs(cy, &elm.image),
        1,
        "one stand-in runs on Cy"
    );
}
