// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs mine` (svrn-docs rings/current/LENDER_HOLD.md §3.9): its lender
//! using a lend, read as the command line says it and kept beside its
//! declaration, its words drawn from what the hold does, never decided
//! here; and `share --limit` asking first when it would pause sharing.

use std::num::NonZeroU16;
use svrngs::cli::{self, Verb};
use svrngs_node::lend::{self, Back, LendName};

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("svrngs")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// **`mine` reads an hour, minutes, until said, or done, and nothing
/// else**: a span ending in a letter not ASCII is refused, never a panic,
/// and one too long to be a hold is refused, never wrapped into the past.
/// Planted, each watched failing: `--for` reading a bare number as
/// minutes; `5é` split inside its last letter (a panic); `99999999999h`
/// multiplied unchecked (taken).
#[test]
fn mine_reads_how_long_or_done() {
    let name = LendName::parse("films").unwrap();
    for (args, want) in [
        (&["mine", "films"][..], Some(None)),
        (&["mine", "films", "--for", "1h"][..], Some(Some(60))),
        (&["mine", "films", "--for", "90m"][..], Some(Some(90))),
        (&["mine", "films", "--done"][..], None),
    ] {
        let Ok(Verb::Mine(got, span)) = cli::parse(argv(args)) else {
            panic!("{args:?}")
        };
        let minutes = span.map(|s| s.map(cli::ForSpan::minutes));
        assert_eq!((got, minutes), (name.clone(), want), "{args:?}");
    }
    for bad in [
        &["mine", "films", "--for", "90"][..],
        &["mine", "films", "--for", "0h"],
        &["mine", "films", "--for", "0m"],
        &["mine", "films", "--for", "5é"],
        &["mine", "films", "--for", "99999999999h"],
        &["mine", "films", "--for", "1h", "--done"],
        &["share", "80", "--for", "1h"],
        &["mine"],
    ] {
        assert!(cli::parse(argv(bad)).is_err(), "{bad:?}");
    }
}

/// **`mine` keeps the hold, says what it does, and leaves the lend's terms
/// as they were**: no limit is a pause; four keeps one place; done is
/// shared again; nothing lent is refused. And `share --limit 1` on a lend
/// held as one place is refused, asking for `--pause`. Its span is said as
/// typed, one minute or hour singular. Planted, watched failing: `mine`
/// saying a pause for a limit of 4 (its words decided here, not by
/// `Held::of`); "for 1 minutes" (a Mac↔Fedora run, 2026-11-30).
#[tokio::test]
async fn mine_keeps_the_hold_and_says_what_it_does() {
    let root = tempfile::tempdir().unwrap();
    let dir = lend::lends_dir(root.path());
    std::fs::create_dir_all(&dir).unwrap();
    let body = serde_json::json!({ "port": 8096, "kind": "k", "groups": [], "refused": [] });
    std::fs::write(dir.join("films.json"), body.to_string()).unwrap();
    let name = LendName::parse("films").unwrap();
    let before = std::fs::read(dir.join("films.json")).unwrap();

    let said = cli::mine(root.path(), &name, Some(None)).unwrap();
    assert!(
        said.starts_with("Sharing is paused while you use films, until you say"),
        "{said}"
    );
    let held = lend::mine(root.path(), &name, Some(0)).unwrap().unwrap();
    assert_eq!(held.back, Back::Done);
    assert_eq!(
        std::fs::read(dir.join("films.json")).unwrap(),
        before,
        "its terms untouched"
    );
    let said = cli::mine(root.path(), &name, Some(cli::ForSpan::parse("1h"))).unwrap();
    assert_eq!(said, "Sharing is paused while you use films, for 1 hour.\n");
    let said = cli::mine(root.path(), &name, Some(cli::ForSpan::parse("1m"))).unwrap();
    assert_eq!(
        said,
        "Sharing is paused while you use films, for 1 minute.\n"
    );

    assert!(
        lend::mutate(root.path(), &name, svrngs_node::events::By::Test, |l| l
            .terms
            .limit =
            NonZeroU16::new(4))
        .unwrap()
    );
    let said = cli::mine(root.path(), &name, Some(None)).unwrap();
    assert!(
        said.starts_with("You keep one place of films until you say"),
        "{said}"
    );
    assert_eq!(
        lend::pauses(root.path(), &name, NonZeroU16::new(1)),
        Some("This pauses sharing while you use it.")
    );
    assert_eq!(lend::pauses(root.path(), &name, NonZeroU16::new(3)), None);

    assert_eq!(
        cli::mine(root.path(), &name, None).unwrap(),
        "You’re done with films. It’s shared again.\n"
    );
    assert_eq!(lend::mine(root.path(), &name, Some(0)).unwrap(), None);
    let other = LendName::parse("pad").unwrap();
    assert!(
        cli::mine(root.path(), &other, Some(None)).is_err(),
        "nothing lent by that name"
    );
}
