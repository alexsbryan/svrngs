//! Give's scenarios that turn on its own minute (catalog §2.8, §2.10,
//! §2.11, §2.13, §2.14), and its upgrade (§2.6). Give tries a failed
//! start, move or stop again after RETRY and calls a copy bad only if it
//! exits within EARLY, each 60 s with no setting (apps/give/src/keep.rs
//! `RETRY`, `EARLY`). A scenario asserting "not before RETRY" or "after
//! EARLY" must move Give's clock, never wait a minute on the wall
//! (can-831cdf60283f), and the gate image has no clock to move: these say
//! never-ran, with what is missing, until it does.

/// What the gate image lacks to move Give's realtime clock.
const NO_CLOCK: &str = "Give's 60 s RETRY and EARLY are read off its realtime clock, with no setting, and the gate image has no libfaketime to move that clock under it (add the libfaketime package to scripts/gate/Containerfile)";

fn never_ran(name: &str, what: &str) {
    crate::unjudged::never_ran(&format!("{name}: {what}: {NO_CLOCK}"));
}

/// G-START-05 — a fresh start that never becomes healthy is not lent, is
/// stopped, and is tried again only after RETRY.
#[test]
fn g_start_05_an_unhealthy_start_is_tried_again_after_retry() {
    never_ran(
        "g_start_05",
        "an unhealthy start tried again only after RETRY",
    );
}

/// G-TAKE-05 — an app that exits after its first minute is not called a
/// bad copy: no `failed` act.
#[test]
fn g_take_05_an_exit_after_early_is_not_a_bad_copy() {
    never_ran("g_take_05", "an exit past EARLY");
}

/// G-CRASH-01 — an app the group keeps that crashes past its first minute
/// is started again, and lent.
#[test]
fn g_crash_01_a_crash_past_early_is_started_again() {
    never_ran("g_crash_01", "a crash past EARLY");
}

/// G-MOVE-07 — a move that fails before it is written leaves the app
/// running where it was, and completes after RETRY.
#[test]
fn g_move_07_a_failed_move_runs_on_where_it_was() {
    never_ran("g_move_07", "a failed move tried again after RETRY, and a volume export made to fail once, which the harness has no way to make");
}

/// G-STOP-03 — a stop that fails names its step, and finishes once the
/// fault clears, tried again after RETRY.
#[test]
fn g_stop_03_a_failed_stop_names_its_step_and_finishes() {
    never_ran("g_stop_03", "a failed stop tried again after RETRY, and an unlend, a pod stop and a volume export made to fail, which the harness has no way to make");
}

/// K-UP-05 — an update adopts what the last release's Give keeps.
#[test]
fn k_up_05_an_update_adopts_what_give_keeps() {
    crate::unjudged::never_ran("k_up_05: the last release's svrngs and give, which the gate image does not hold: build them into it at the last release's tag, as crates/svrngs/tests/scenes/last-release.sh builds a release's test binary");
}
