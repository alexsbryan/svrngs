// SPDX-License-Identifier: AGPL-3.0-or-later
//! The limit and the share, on values; the time is an argument, so the window is crossed without waiting it out.
#![allow(clippy::disallowed_methods)]

use std::net::IpAddr;
use std::num::{NonZeroU16, NonZeroU32};
use std::time::{Duration, Instant};

use super::*;
use crate::lend::{Audience, Lend, LendName, Program};
use crate::network::guess;

const AWAY: Whereabouts = Whereabouts::Away;

/// A lend of 30 Mbit/s declared, to three people at once.
fn shelf(upload: Option<u64>) -> Lend {
    Lend {
        name: LendName::parse("shelf").unwrap(),
        source: crate::lend::Source::Port(NonZeroU16::new(8096).unwrap()),
        kind: Program::parse("k").unwrap(),
        terms: crate::lend::Terms {
            since: None,
            for_programs: false,
            display: None,
            tells_origin: false,
            audience: Audience::Selected(vec!["house".to_string()]),
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: Vec::new(),
            // Read as a declaration's `upload_bps` is.
            upload: upload.map(|b| serde_json::from_value(serde_json::json!(b)).unwrap()),
            allowances: Vec::new(),
            declares: Default::default(),
            conditions: Vec::new(),
            ends: None,
            governed: None,
            reads: Vec::new(),
            sign_in_with_svrngs: None,
            asks: None,
            sends: Vec::new(),
            drops: Vec::new(),
            approved: None,
            keep: None,
            follows: None,
            links: None,
            source: None,
            part_of: None,
            usual: None,
            revision: None,
        },
    }
}

fn let_in(people: u32, share: u64) -> Verdict {
    Verdict::In {
        people: NonZeroU32::new(people).unwrap(),
        share: Some(share),
    }
}

/// Three people streaming: ada, bo and cy each have a request in flight.
fn three_streaming(lend: &Lend, t0: Instant) -> Counts {
    let mut counts = Counts::default();
    assert_eq!(
        counts.ask((lend, None), "ada", AWAY, t0),
        let_in(1, 30_000_000)
    );
    assert_eq!(
        counts.ask((lend, None), "bo", AWAY, t0),
        let_in(2, 15_000_000)
    );
    assert_eq!(
        counts.ask((lend, None), "cy", AWAY, t0),
        let_in(3, 10_000_000)
    );
    counts
}

/// Three people streaming are each told a third of the upload, ada's seek beside her first request too. Planted: the
/// share divided by requests.
#[test]
fn three_people_streaming_are_each_told_a_third() {
    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let mut counts = three_streaming(&lend, t0);
    let t1 = t0 + Duration::from_secs(5);
    for who in ["ada", "bo", "cy"] {
        assert_eq!(
            counts.ask((&lend, None), who, AWAY, t1),
            let_in(3, 10_000_000),
            "{who} is one of three, however many requests they have in flight"
        );
    }
    assert_eq!(counts.used(&(lend.name.clone(), None), t1).0, 3);
}

/// A fourth is refused, with how many are using it: three.
#[test]
fn a_fourth_is_refused_naming_three() {
    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let mut counts = three_streaming(&lend, t0);
    assert_eq!(
        counts.ask((&lend, None), "dee", AWAY, t0),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap()
        }
    );
    assert_eq!(
        counts.used(&(lend.name.clone(), None), t0).0,
        3,
        "a refusal counts no one"
    );
}

/// One stops, and is counted until the window passes: just inside it the
/// fourth is still refused; at it, the fourth is let in, and each is told
/// a third.
#[test]
fn one_stops_and_after_the_window_the_fourth_is_let_in() {
    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let mut counts = three_streaming(&lend, t0);
    let stopped = t0 + Duration::from_secs(10);
    counts.end(&(lend.name.clone(), None), "cy", stopped);
    let inside = stopped + WINDOW - Duration::from_millis(1);
    assert_eq!(
        counts.ask((&lend, None), "dee", AWAY, inside),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap()
        },
        "cy stopped within the window, so is still counted"
    );
    let after = stopped + WINDOW;
    assert_eq!(counts.used(&(lend.name.clone(), None), after).0, 2);
    assert_eq!(
        counts.ask((&lend, None), "dee", AWAY, after),
        let_in(3, 10_000_000)
    );
    for who in ["ada", "bo"] {
        assert_eq!(
            counts.ask((&lend, None), who, AWAY, after),
            let_in(3, 10_000_000)
        );
    }
    assert_eq!(
        counts.ask((&lend, None), "cy", AWAY, after),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap()
        },
        "cy, gone past the window, is a newcomer again"
    );
}

/// A viewer on a private, link-local or unique-local address is guessed home: let in, uncounted. Planted: the local
/// guess skipped.
#[test]
fn a_viewer_on_a_private_address_is_not_counted() {
    let home: [&str; 7] = [
        "10.0.0.2",
        "172.16.5.1",
        "192.168.1.20",
        "169.254.3.3",
        "fd12:3456::1",
        "fe80::1",
        "::ffff:192.168.1.20",
    ];
    for addr in home {
        let ip: IpAddr = addr.parse().unwrap();
        assert_eq!(guess(Some(ip)), Whereabouts::Home, "{addr}");
    }
    for addr in ["8.8.8.8", "172.32.0.1", "127.0.0.1", "::1", "2001:db8::1"] {
        let ip: IpAddr = addr.parse().unwrap();
        assert_eq!(guess(Some(ip)), Whereabouts::Away, "{addr}");
    }
    assert_eq!(guess(None), Whereabouts::Away, "a relayed path is away");

    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let mut counts = three_streaming(&lend, t0);
    let sam_s_tv = guess(Some("192.168.1.20".parse().unwrap()));
    assert_eq!(
        counts.ask((&lend, None), "eve", sam_s_tv, t0),
        Verdict::Home
    );
    assert_eq!(counts.used(&(lend.name.clone(), None), t0).0, 3);
    assert_eq!(
        counts.ask((&lend, None), "ada", AWAY, t0),
        let_in(3, 10_000_000)
    );
}

/// A lend declaring no upload lets people in and counts them, and tells
/// none a share: no figure nobody stated.
#[test]
fn no_upload_declared_tells_no_share() {
    let (lend, t0) = (shelf(None), Instant::now());
    let mut counts = Counts::default();
    assert_eq!(
        counts.ask((&lend, None), "ada", AWAY, t0),
        Verdict::In {
            people: NonZeroU32::new(1).unwrap(),
            share: None
        }
    );
}

/// A request that was never let in ends as no one's: it frees no place.
#[test]
fn an_end_of_no_one_s_request_frees_nothing() {
    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let mut counts = three_streaming(&lend, t0);
    counts.end(&(lend.name.clone(), None), "dee", t0);
    assert_eq!(counts.used(&(lend.name.clone(), None), t0 + WINDOW).0, 3);
}

/// An app reads a lend a burst at once, then one per refill; each lend, app and person has its own (G2). Planted:
/// `Reads::read` always none.
#[test]
fn an_app_reads_a_burst_at_once_then_one_each_refill() {
    let (t0, each) = (Instant::now(), Duration::from_secs(60) / READS_A_MINUTE);
    let (films, notes) = (
        LendName::parse("films").unwrap(),
        LendName::parse("notes").unwrap(),
    );
    let (app, other) = (Label::of(&[1; 32], "night"), Label::of(&[1; 32], "other"));
    let at = |lend: &LendName, who: &str, app: &Label| (lend.clone(), who.to_string(), app.clone());
    let mut reads = Reads::default();
    for _ in 0..READS_A_MINUTE {
        assert_eq!(reads.read(at(&films, "ada", &app), t0), None);
    }
    assert_eq!(reads.read(at(&films, "ada", &app), t0), Some(each));
    assert_eq!(reads.read(at(&notes, "ada", &app), t0), None);
    assert_eq!(reads.read(at(&films, "ada", &other), t0), None);
    assert_eq!(reads.read(at(&films, "ben", &app), t0), None);
    assert_eq!(reads.read(at(&films, "ada", &app), t0 + each), None);
    assert_eq!(reads.read(at(&films, "ada", &app), t0 + each), Some(each));
    assert_eq!(
        reads.read(at(&films, "ada", &app), t0 + each * (READS_A_MINUTE + 1)),
        None,
        "a minute idle is a whole burst again"
    );
}

/// A key's computers are said to its lender after their answers end (LENDING_CLUB_BORROW.md). Planted: a key's
/// computers dropped once answers end.
#[test]
fn a_key_s_computers_are_said_after_their_answers_end() {
    let lend = shelf(None);
    let film: Key = serde_json::from_value(serde_json::json!({
        "key": "a".repeat(64), "name": "Film Club", "longest": 60, "since": 4,
    }))
    .unwrap();
    let (of, t0) = ((lend.name.clone(), Some(4)), Instant::now());
    let mut counts = Counts::default();
    assert_eq!(counts.used(&of, t0), (0, 0, None), "none before any");
    for computer in ["b", "c"] {
        assert!(matches!(
            counts.ask((&lend, Some(&film)), computer, AWAY, t0),
            Verdict::In { .. }
        ));
    }
    assert_eq!(counts.used(&of, t0), (2, 2, Some(0)));
    let ended = t0 + Duration::from_secs(5);
    counts.end(&of, "b", ended);
    counts.end(&of, "c", ended);
    let later = ended + WINDOW + Duration::from_secs(180);
    // A third asks after: the two before stay said, none counted against it.
    assert_eq!(counts.used(&of, later), (2, 0, Some(210)));
    assert!(
        matches!(counts.ask((&lend, Some(&film)), "d", AWAY, later), Verdict::In { people, .. } if people.get() == 1)
    );
    assert_eq!(counts.used(&of, later), (3, 1, Some(0)));
    counts.ask((&lend, None), "ada", AWAY, t0);
    counts.end(&(lend.name.clone(), None), "ada", ended);
    assert_eq!(
        counts.used(&(lend.name.clone(), None), later).0,
        0,
        "a lend's people only inside the window"
    );
}

/// Eudoxia's `lend::full` judges room as the door's own rule did, kept here as the witness, over counts at and around
/// each limit.
#[test]
fn room_for_one_more_is_eudoxia_s_and_as_before() {
    let old = |known: bool, using: usize, limit: Option<NonZeroU16>| {
        limit.filter(|l: &NonZeroU16| !known && using >= usize::from(l.get()))
    };
    for limit in [None, NonZeroU16::new(1), NonZeroU16::new(3)] {
        for using in 0..5 {
            for known in [false, true] {
                let new = eudoxia_community::lend::full(known, using, limit);
                assert_eq!(new, old(known, using, limit), "{known} {using} {limit:?}");
            }
        }
    }
}

/// Who a count counts is said by key, for the door to count each group's own; one past the window is no one. Planted:
/// every key ever let in.
#[test]
fn a_count_says_who_it_counts_by_key() {
    let lend = shelf(None);
    let (of, t0) = ((lend.name.clone(), None), Instant::now());
    let mut counts = Counts::default();
    assert!(counts.who(&of, t0).is_empty(), "none before any");
    for person in ["ada", "bo"] {
        counts.ask((&lend, None), person, AWAY, t0);
    }
    counts.end(&of, "ada", t0);
    assert_eq!(counts.who(&of, t0), ["ada", "bo"]);
    assert_eq!(counts.who(&of, t0 + WINDOW), ["bo"], "ada past the window");
}
