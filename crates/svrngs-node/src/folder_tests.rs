// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a folder decides alone: an app's write budget, what Run is told, a walked path's name.

use super::*;

/// A token holder's entries can overdraw the budget; the app's next write waits one refill, not one each. The rest is
/// held at tests/carried.rs.
#[test]
fn an_overdrawn_write_budget_waits_one_refill_and_no_more() {
    use super::carried::wait_after;
    let at = 1_000_000;
    assert_eq!(wait_after(std::iter::repeat_n(at, 199), at), 0, "room left");
    assert_eq!(
        wait_after(std::iter::repeat_n(at, 200), at),
        18,
        "just empty"
    );
    assert_eq!(
        wait_after(std::iter::repeat_n(at, 5_000), at),
        18,
        "overdrawn"
    );
    assert_eq!(
        wait_after(std::iter::repeat_n(at, 5_000), at + 18),
        0,
        "refilled"
    );
}

/// Run is told every synced directory, each group's (synced.rs `syncing_in`); an unreadable list refuses. Planted: one
/// group's directories alone.
#[test]
fn run_is_told_every_synced_directory_or_refuses() {
    let data = tempfile::tempdir().unwrap();
    assert_eq!(synced(data.path()), Ok(vec![]));
    let asks = [("/home/ada/svrngs/house", "g1"), ("/srv/shared", "g2")];
    let asks: Vec<_> = (asks.iter())
        .map(|(dir, group)| FolderAsk {
            dir: dir.into(),
            group: group.to_string(),
        })
        .collect();
    std::fs::write(
        data.path().join("synced.json"),
        serde_json::to_vec(&asks).unwrap(),
    )
    .unwrap();
    let mut said = synced(data.path()).unwrap();
    said.sort();
    assert_eq!(said, ["/home/ada/svrngs/house", "/srv/shared"]);
    std::fs::write(data.path().join("synced.json"), "not a list").unwrap();
    let refused = synced(data.path()).unwrap_err();
    assert!(
        refused.starts_with("svrngs can't read which folders it syncs, so nothing was kept ("),
        "{refused}"
    );
}

/// An app says its name and a line from `<title>` and `<meta name="description">`, plain text in bounds. Planted: first
/// `<meta>` read; no length bound.
#[test]
fn an_app_says_its_own_name_and_line_as_plain_text_in_bounds() {
    use super::carried::{own, shelf};
    let page = "<!doctype html><TITLE>Fridge  &amp; words</TITLE>\n<meta charset=utf-8>\n\
        <META content='A fridge of &quot;word&quot; magnets.' NAME=Description>";
    let said = (
        Some("Fridge & words".into()),
        Some("A fridge of \"word\" magnets.".into()),
    );
    assert_eq!(own(page), said);
    let line = |n: usize| format!("<meta name=description content=\"{}\">", "a".repeat(n));
    assert_eq!(own(&line(90)).1.map(|l| l.len()), Some(90));
    assert_eq!(own(&line(91)).1, None, "past 90 characters");
    assert_eq!(own(&format!("<title>{}</title>", "b".repeat(33))).0, None);
    let markup = "<meta name=\"description\" content=\"&lt;b&gt;bold\">";
    assert_eq!(own(&markup.replace("&lt;", "<")).1, None, "markup");
    assert_eq!(
        own("<title>Ana\u{202e}sdrawkcab</title>").0,
        None,
        "an override"
    );
    assert_eq!(
        own("<title> </title><meta name=viewport content=width>"),
        (None, None)
    );
    let money = shelf().as_array().unwrap()[0].clone();
    let words = "Who owes whom in your group, and for what.";
    assert_eq!(
        money,
        serde_json::json!({ "name": "Money", "words": words })
    );
}

/// A path the walk finds is named by `/` on every system: on Windows the
/// join below is `apps\Board\app.js`, which no folder carries.
#[test]
fn a_walked_path_is_named_by_slashes_everywhere() {
    let rel = Path::new("apps").join("Board").join("app.js");
    assert_eq!(as_synced(&rel), "apps/Board/app.js");
    assert!(svrngs_core::SyncPath::parse(&as_synced(&rel)).is_ok());
}
