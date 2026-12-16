// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs mine` (LENDER_HOLD.md §3.9): a lender using their own lend, words drawn from what the hold does; and `share
//! --limit` asking before pausing.

use std::num::NonZeroU16;
use svrngs::cli::{self, Verb};
use svrngs_node::lend::{self, Back, LendName};

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("svrngs")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// `mine` reads an hour, minutes, until, or done, else refuses: no panic on non-ASCII, no wrap on a long span. Plants:
/// bare minutes, `5é`, overflow.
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

/// `mine` keeps the hold, says what it does, and leaves the lend's terms; `share --limit 1` on a one-place hold asks
/// for `--pause`. Plant: "1 minutes".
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

    assert!(lend::mutate(root.path(), &name, |l| l.terms.limit = NonZeroU16::new(4)).unwrap());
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

/// `share <name> --most` lowers and raises it; above, another unit or undeclared is refused. Plant: "feature: up to".
#[test]
fn share_most_lowers_it_and_refuses_what_the_declaration_does_not_take() {
    let name = LendName::parse("films").unwrap();
    let Ok(Verb::Most(got, asked)) =
        cli::parse(argv(&["share", "films", "--most", "feature=2days"]))
    else {
        panic!("--most read")
    };
    assert_eq!(
        (&got, Some(&asked)),
        (&name, cli::MostAsked::parse("feature=2 days").as_ref())
    );
    for bad in [
        &["share", "films", "--most", "feature"][..],
        &["share", "films", "--most", "feature=days"],
        &["share", "films", "--most", "=2days"],
        &["share", "films", "--most", "feature=2"],
        &["share", "films", "--most", "feature=2days", "--limit", "2"],
        &[
            "share",
            "films",
            "--most",
            "feature=2days",
            "--group",
            "home",
        ],
        &["mine", "films", "--most", "feature=2days"],
    ] {
        assert!(cli::parse(argv(bad)).is_err(), "{bad:?}");
    }
    let root = tempfile::tempdir().unwrap();
    let dir = lend::lends_dir(root.path());
    std::fs::create_dir_all(&dir).unwrap();
    let body = serde_json::json!({ "port": 8096, "kind": "k", "groups": [], "refused": [],
        "governed": { "v": 1, "ops": [{ "verb": "feature",
            "key": { "name": "days", "unit": "days", "min": 1, "max": 3, "step": 1, "may_lower": false } }] } });
    std::fs::write(dir.join("films.json"), body.to_string()).unwrap();
    let said = cli::set_most(root.path(), &name, &asked).unwrap();
    assert_eq!(
        said,
        "films: Feature: up to 2 days at a time, from the next request.\n"
    );
    let back = cli::MostAsked::parse("feature=3days").unwrap();
    let said = cli::set_most(root.path(), &name, &back).unwrap();
    assert_eq!(
        said,
        "films: Feature: up to 3 days at a time, from the next request.\n"
    );
    let before = std::fs::read(dir.join("films.json")).unwrap();
    for (raw, words) in [
        (
            "feature=4days",
            "Feature goes up to 3 days at a time, no higher. Nothing changed.",
        ),
        (
            "feature=1hours",
            "Feature is counted in days, not hours. Nothing changed.",
        ),
        (
            "pin=1days",
            "It takes no change called “pin”: it takes feature. Nothing changed.",
        ),
    ] {
        let asked = cli::MostAsked::parse(raw).unwrap();
        let refused = cli::set_most(root.path(), &name, &asked).unwrap_err();
        assert_eq!(refused.to_string(), words, "{raw}");
    }
    assert_eq!(
        std::fs::read(dir.join("films.json")).unwrap(),
        before,
        "nothing changed"
    );
}
