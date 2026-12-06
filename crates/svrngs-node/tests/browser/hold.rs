//! I'm using it on a lend's row (svrn-docs rings/current/LENDER_HOLD.md
//! §3.7): with the row closed, the lender opens I'm using it, reads what it
//! will do before pressing, holds it for an hour, reads what it does now,
//! and is done; the hold kept beside the declaration and gone again, the
//! lend's terms as they were. Every control a native element with its
//! words as its name.

use super::*;

in_both_engines!(i_m_using_it_says_what_it_does_then_holds_and_is_done);
async fn i_m_using_it_says_what_it_does_then_holds_and_is_done(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let (ada, group) = house(dir.path(), &relay, &signing(7)).await;
    let (origin, _) = origins::head_origin().await;
    let lends = svrngs_node::lend::lends_dir(dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let body = json!({ "port": origin.port(), "kind": "llama", "groups": [group] });
    std::fs::write(
        lends.join("model.json"),
        svrngs_node::node::approving(&body),
    )
    .unwrap();
    let name = svrngs_node::lend::LendName::parse("model").unwrap();
    // Approved as approvals are now, with what it follows recorded, as the
    // door records it from what answers (door/bound.rs `followed`), so the
    // terms compared below are a hold's alone.
    let raw = svrngs_node::lend::Raw::Tcp;
    let answering = svrngs_node::uid::answering(raw, origin.port(), None).unwrap();
    let follows = answering
        .follows
        .unwrap_or(svrngs_node::lend::Follows::Nothing);
    svrngs_node::lend::mutate(dir.path(), &name, |l| l.terms.follows = Some(follows)).unwrap();
    let before = svrngs_node::lend::read(dir.path(), &name).unwrap();
    let act = |selector: &str, words: &str| json!([selector, null, true, words]);
    let row = "#lent li:has-text('model')";
    let seen = home_page(
        engine,
        &ada,
        json!({
            "at": COMPUTER,
            "all": "#lent li",
            "do": [
                [format!("{row} details:has(> summary:text-is('I’m using it')) > summary"), null, "opens"],
                act(&format!("{row} button:text-is('For an hour')"), "You’re using it. Sharing is paused until"),
            ],
            "text": true,
        }),
    )
    .await;
    let page = seen["text"].as_str().unwrap_or_default();
    let shown = seen["after"].to_string();
    assert!(
        shown.contains("Sharing will pause while you use model.")
            || page.contains("You’re using it"),
        "{seen:#}"
    );
    let held = svrngs_node::lend::mine(dir.path(), &name, svrngs_node::door::unix_now()).unwrap();
    assert!(
        matches!(held.map(|m| m.back), Some(svrngs_node::lend::Back::At(_))),
        "{seen:#}"
    );
    assert_eq!(
        svrngs_node::lend::read(dir.path(), &name).unwrap(),
        before,
        "its terms untouched"
    );
    let done = home_page(
        engine,
        &ada,
        json!({ "at": COMPUTER, "all": "#lent li", "do": [act(&format!("{row} button:text-is('I’m done')"), "I’m using it")] }),
    )
    .await;
    let held = svrngs_node::lend::mine(dir.path(), &name, svrngs_node::door::unix_now()).unwrap();
    assert_eq!(held, None, "{done:#}");
    ada.endpoint().close().await;
}
