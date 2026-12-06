//! A new build reaches the group's page at an invitation's address (web/tests/updated.mjs): the 2026-11-14 incident of
//! an old build until a hard reload.

use super::*;

in_both_engines!(
    /// **A new build runs at an invitation's address with no reload by hand.** `navigate` at an address with a fragment
    /// loads nothing (web/sw.js).
    a_new_build_runs_at_an_invitation_s_address_with_no_reload_by_hand
);
async fn a_new_build_runs_at_an_invitation_s_address_with_no_reload_by_hand(engine: Engine) {
    let seen = drive(engine, "updated.mjs", json!({ "site": site() }), None).await;
    let shown = json!({ "a": seen["a"], "b": seen["b"], "controlled": seen["controlled"],
        "alone": seen["alone"], "runs": seen["runs"], "urls": seen["urls"] });
    eprintln!("{shown:#}\n{:#}", seen["logs"]);
    assert_eq!(
        seen["controlled"], true,
        "A's worker took the page: {shown:#}"
    );
    assert_eq!(
        seen["alone"], true,
        "B's worker holds the origin alone: {shown:#}"
    );
    assert_eq!(
        seen["runs"],
        json!({ "opened": seen["b"], "left": seen["b"] }),
        "both tabs run build B: {shown:#}"
    );
}

in_both_engines!(
    /// **A new build reaches a page brought back in front with no reload by hand:** browsers say blur and focus, no
    /// `visibilitychange` (ui/view.js `onBack`).
    a_page_brought_back_in_front_runs_the_new_build
);
async fn a_page_brought_back_in_front_runs_the_new_build(engine: Engine) {
    let seen = drive(
        engine,
        "updates.mjs",
        json!({ "site": site(), "only": ["focused"] }),
        None,
    )
    .await;
    let focused = &seen["results"][0];
    eprintln!("{focused:#}");
    assert_eq!(
        focused["controlled"], true,
        "A's worker took the page: {focused:#}"
    );
    assert_eq!(
        focused["lands"], true,
        "the page runs build B alone, every module: {focused:#}"
    );
}
