// SPDX-License-Identifier: AGPL-3.0-or-later
//! The turns one large send at a time takes ([`super::Sends`]).

use super::*;

const WINDOW: u64 = BLOBS_RECEIVE_WINDOW as u64;
const A: Get = (1, 1);
const B: Get = (2, 1);
const C: Get = (3, 1);

fn sends() -> Sends<&'static str> {
    Sends {
        turn: None,
        waiting: VecDeque::new(),
        sent: BTreeMap::new(),
        looks: 0,
    }
}

/// `get` past its first window, so it asks for a turn.
fn large(s: &mut Sends<&'static str>, get: Get, asker: &'static str) -> Option<&'static str> {
    s.ask(get, WINDOW, "free")
        .expect("a get's first window needs no turn");
    s.ask(get, 1, asker)
}

#[test]
fn a_gets_first_window_goes_without_a_turn() {
    let mut s = sends();
    assert_eq!(large(&mut s, A, "a"), Some("a"));
    assert_eq!(
        s.ask(B, WINDOW, "b"),
        Some("b"),
        "a small file does not wait"
    );
    assert_eq!(s.turn, Some(A));
}

#[test]
fn a_second_large_get_waits_and_the_turn_is_kept() {
    let mut s = sends();
    assert_eq!(large(&mut s, A, "a"), Some("a"));
    assert_eq!(large(&mut s, B, "b"), None);
    assert_eq!(s.ask(A, 1, "a again"), Some("a again"));
}

#[test]
fn a_waiting_get_sends_a_chunk_at_each_look_and_the_turn_passes_when_it_is_up() {
    let mut s = sends();
    large(&mut s, A, "a");
    large(&mut s, B, "b");
    for _ in 1..LOOKS_A_TURN {
        assert_eq!(s.look(), ["b"], "so its fetcher sees it alive");
        assert_eq!(s.turn, Some(A));
        assert_eq!(s.ask(B, 1, "b"), None);
    }
    assert_eq!(s.look(), ["b"], "the turn, handed to who waited");
    assert_eq!(s.turn, Some(B));
    assert_eq!(s.ask(A, 1, "a"), None, "and the last turn's get waits now");
}

#[test]
fn a_get_that_ends_hands_on_its_turn_and_one_that_waited_is_forgotten() {
    let mut s = sends();
    large(&mut s, A, "a");
    large(&mut s, B, "b");
    large(&mut s, C, "c");
    assert_eq!(s.ended(B), None, "it was not its turn");
    assert_eq!(s.ended(A), Some("c"));
    assert_eq!(s.turn, Some(C));
    assert_eq!(s.ended(C), None);
    assert_eq!(s.turn, None, "with none waiting the turn is free");
    assert!(s.sent.is_empty());
}

/// A token holder's entries can overdraw the budget; the app's next write waits one refill, not one each. The rest is
/// held at tests/carried.rs.
#[test]
fn an_overdrawn_write_budget_waits_one_refill_and_no_more() {
    use svrngs_core::budget::wait_after;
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
