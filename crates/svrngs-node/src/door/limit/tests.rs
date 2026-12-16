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
            thing: None,
            for_programs: false,
            tells_origin: false,
            audience: Audience::Selected(vec!["house".to_string()]),
            keys: Vec::new(),
            limit: NonZeroU16::new(3),
            refused: Vec::new(),
            // Read as a declaration's `upload_bps` is.
            upload: upload.map(|b| serde_json::from_value(serde_json::json!(b)).unwrap()),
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
            governed: None,
            most: Default::default(),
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
        counts.ask((lend, None, None), "ada", AWAY, t0),
        let_in(1, 30_000_000)
    );
    assert_eq!(
        counts.ask((lend, None, None), "bo", AWAY, t0),
        let_in(2, 15_000_000)
    );
    assert_eq!(
        counts.ask((lend, None, None), "cy", AWAY, t0),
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
            counts.ask((&lend, None, None), who, AWAY, t1),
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
        counts.ask((&lend, None, None), "dee", AWAY, t0),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap(),
            whose: Bound::Lender,
        }
    );
    assert_eq!(
        counts.used(&(lend.name.clone(), None), t0).0,
        3,
        "a refusal counts no one"
    );
}

/// Three at once, to two houses, A letting one through it: each counts those it let in, the lender's three everyone.
#[test]
fn each_house_counts_its_own_and_the_lenders_number_counts_all() {
    let (lend, t0) = (shelf(None), Instant::now());
    let (a, b) = (
        ("a".to_string(), NonZeroU16::new(1)),
        ("b".to_string(), NonZeroU16::new(3)),
    );
    let mut counts = Counts::default();
    let mut ask = |who, house: &House| counts.ask((&lend, None, Some(house)), who, AWAY, t0);
    let full = |using, limit, whose| Verdict::Full {
        using,
        limit: NonZeroU16::new(limit).unwrap(),
        whose,
    };
    assert!(
        matches!(ask("cy", &b), Verdict::In { .. }),
        "B's member, first"
    );
    assert!(
        matches!(ask("ada", &a), Verdict::In { .. }),
        "B's members don't fill A's place"
    );
    assert_eq!(
        ask("bo", &a),
        full(1, 1, Bound::House),
        "A's one place is Ada's"
    );
    assert!(
        matches!(ask("dee", &b), Verdict::In { .. }),
        "A's member doesn't stop B's"
    );
    assert_eq!(
        ask("eve", &b),
        full(3, 3, Bound::Lender),
        "the lender's three count everyone"
    );
    assert!(
        matches!(ask("ada", &b), Verdict::In { .. }),
        "Ada, counted, keeps her place"
    );
}

/// A lets two through it: Ada at the lender's home fills one of A's places, but not the lender's three or the shares.
#[test]
fn a_house_counts_its_own_at_the_lenders_home_and_the_lenders_number_does_not() {
    let (lend, t0) = (shelf(Some(30_000_000)), Instant::now());
    let (a, b) = (
        ("a".into(), NonZeroU16::new(2)),
        ("b".into(), NonZeroU16::new(3)),
    );
    let home = guess(Some("192.168.1.20".parse().unwrap()));
    let mut counts = Counts::default();
    let mut ask = |who, house: &House, at| counts.ask((&lend, None, Some(house)), who, at, t0);
    assert_eq!(ask("ada", &a, home), Verdict::Home);
    assert_eq!(
        ask("bo", &a, AWAY),
        let_in(1, 30_000_000),
        "Ada at home takes no share"
    );
    let full = Verdict::Full {
        using: 2,
        limit: NonZeroU16::new(2).unwrap(),
        whose: Bound::House,
    };
    assert_eq!(ask("cy", &a, AWAY), full, "Ada and Bo fill A's two");
    assert_eq!(ask("cy", &a, home), full, "at home too");
    assert_eq!(ask("dee", &b, AWAY), let_in(2, 15_000_000));
    assert_eq!(
        ask("eve", &b, AWAY),
        let_in(3, 10_000_000),
        "the lender's three count no one at home"
    );
    counts.end(
        &(lend.name.clone(), None),
        &("ada".into(), true, Some("a".into())),
        t0,
    );
    let mut later = |who, at| counts.ask((&lend, None, Some(&a)), who, at, t0 + WINDOW);
    assert_eq!(
        later("cy", home),
        Verdict::Home,
        "Ada's place freed as her use ends"
    );
}

/// Film night: A two, the lender five. Bo at home and Cy away fill A, Dee gets in by B; Eli waits until A agrees three.
#[test]
fn film_night_a_house_counts_its_own_at_home_and_away() {
    let (mut lend, now) = (shelf(None), Instant::now());
    lend.terms.limit = NonZeroU16::new(5);
    let mut counts = Counts::default();
    let mut ask = |who, at, group: &str, most| {
        let house = (group.to_string(), NonZeroU16::new(most));
        counts.ask((&lend, None, Some(&house)), who, at, now)
    };
    let home = guess(Some("192.168.1.20".parse().unwrap()));
    assert_eq!(ask("bo", home, "a", 2), Verdict::Home);
    assert!(matches!(ask("cy", AWAY, "a", 2), Verdict::In { .. }));
    assert!(matches!(ask("dee", AWAY, "b", 2), Verdict::In { .. }));
    let third = ask("eli", AWAY, "a", 2);
    assert!(
        matches!(
            third,
            Verdict::Full {
                using: 2,
                whose: Bound::House,
                ..
            }
        ),
        "{third:?}"
    );
    assert!(matches!(ask("eli", AWAY, "a", 3), Verdict::In { .. }));
}

/// The lender's one, A's three: Ana's use away and at home are two places, so the one is hers while her use away lasts.
#[test]
fn a_persons_use_at_home_and_away_are_each_held_apart() {
    let (mut lend, t) = (shelf(None), Instant::now());
    lend.terms.limit = NonZeroU16::new(1);
    let a = ("a".to_string(), NonZeroU16::new(3));
    let home = guess(Some("192.168.1.20".parse().unwrap()));
    let lender = |v: Verdict| {
        matches!(
            v,
            Verdict::Full {
                whose: Bound::Lender,
                ..
            }
        )
    };
    // Away first, then at home too: Bo is refused, Ana's away place is still open.
    let mut counts = Counts::default();
    let mut ask = |who, at| counts.ask((&lend, None, Some(&a)), who, at, t);
    assert!(matches!(ask("ana", AWAY), Verdict::In { .. }));
    assert_eq!(ask("ana", home), Verdict::Home);
    let bo = ask("bo", AWAY);
    assert!(lender(bo), "{bo:?}");
    // At home first: Bo takes the lender's one, and Ana away is refused it.
    let mut counts = Counts::default();
    let mut ask = |who, at| counts.ask((&lend, None, Some(&a)), who, at, t);
    assert_eq!(ask("ana", home), Verdict::Home);
    assert!(matches!(ask("bo", AWAY), Verdict::In { .. }));
    let ana = ask("ana", AWAY);
    assert!(lender(ana), "{ana:?}");
}

/// A use at home through no house is counted nowhere, so its end releases nothing: Ana's use away still holds the one.
#[test]
fn the_end_of_an_uncounted_use_at_home_releases_no_other() {
    let (mut lend, t) = (shelf(None), Instant::now());
    lend.terms.limit = NonZeroU16::new(1);
    let home = guess(Some("192.168.1.20".parse().unwrap()));
    let mut counts = Counts::default();
    assert!(matches!(
        counts.ask((&lend, None, None), "ana", AWAY, t),
        Verdict::In { .. }
    ));
    assert_eq!(
        counts.ask((&lend, None, None), "ana", home, t),
        Verdict::Home
    );
    counts.end(&(lend.name.clone(), None), &("ana".into(), true, None), t);
    let bo = counts.ask((&lend, None, None), "bo", AWAY, t + WINDOW);
    assert!(
        matches!(
            bo,
            Verdict::Full {
                whose: Bound::Lender,
                ..
            }
        ),
        "{bo:?}"
    );
}

/// Ana uses the lend through house A; a separate use of hers through B meets B's own ceiling, its one place Cy's, while
/// her use through A stays A's.
#[test]
fn a_place_in_one_house_waives_no_other_houses_number() {
    let (mut lend, t) = (shelf(None), Instant::now());
    lend.terms.limit = NonZeroU16::new(5);
    let (a, b) = (
        ("a".into(), NonZeroU16::new(3)),
        ("b".into(), NonZeroU16::new(1)),
    );
    let mut counts = Counts::default();
    let mut ask = |who, house: &House| counts.ask((&lend, None, Some(house)), who, AWAY, t);
    assert!(matches!(ask("cy", &b), Verdict::In { .. }));
    assert!(matches!(ask("ana", &a), Verdict::In { .. }));
    let through_b = ask("ana", &b);
    assert!(
        matches!(
            through_b,
            Verdict::Full {
                whose: Bound::House,
                using: 1,
                ..
            }
        ),
        "{through_b:?}"
    );
    assert_eq!(
        ask("ana", &a),
        Verdict::In {
            people: NonZeroU32::new(2).unwrap(),
            share: None
        },
        "still A's"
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
    counts.end(
        &(lend.name.clone(), None),
        &("cy".into(), false, None),
        stopped,
    );
    let inside = stopped + WINDOW - Duration::from_millis(1);
    assert_eq!(
        counts.ask((&lend, None, None), "dee", AWAY, inside),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap(),
            whose: Bound::Lender,
        },
        "cy stopped within the window, so is still counted"
    );
    let after = stopped + WINDOW;
    assert_eq!(counts.used(&(lend.name.clone(), None), after).0, 2);
    assert_eq!(
        counts.ask((&lend, None, None), "dee", AWAY, after),
        let_in(3, 10_000_000)
    );
    for who in ["ada", "bo"] {
        assert_eq!(
            counts.ask((&lend, None, None), who, AWAY, after),
            let_in(3, 10_000_000)
        );
    }
    assert_eq!(
        counts.ask((&lend, None, None), "cy", AWAY, after),
        Verdict::Full {
            using: 3,
            limit: NonZeroU16::new(3).unwrap(),
            whose: Bound::Lender,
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
        counts.ask((&lend, None, None), "eve", sam_s_tv, t0),
        Verdict::Home
    );
    assert_eq!(counts.used(&(lend.name.clone(), None), t0).0, 3);
    assert_eq!(
        counts.ask((&lend, None, None), "ada", AWAY, t0),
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
        counts.ask((&lend, None, None), "ada", AWAY, t0),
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
    counts.end(&(lend.name.clone(), None), &("dee".into(), false, None), t0);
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
            counts.ask((&lend, Some(&film), None), computer, AWAY, t0),
            Verdict::In { .. }
        ));
    }
    assert_eq!(counts.used(&of, t0), (2, 2, Some(0)));
    let ended = t0 + Duration::from_secs(5);
    counts.end(&of, &("b".into(), false, None), ended);
    counts.end(&of, &("c".into(), false, None), ended);
    let later = ended + WINDOW + Duration::from_secs(180);
    // A third asks after: the two before stay said, none counted against it.
    assert_eq!(counts.used(&of, later), (2, 0, Some(210)));
    assert!(
        matches!(counts.ask((&lend, Some(&film), None), "d", AWAY, later), Verdict::In { people, .. } if people.get() == 1)
    );
    assert_eq!(counts.used(&of, later), (3, 1, Some(0)));
    counts.ask((&lend, None, None), "ada", AWAY, t0);
    counts.end(
        &(lend.name.clone(), None),
        &("ada".into(), false, None),
        ended,
    );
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

/// Each number refuses on its own, Home or Away varied; a place held is used again at capacity. Planted: one count;
/// Home waiving the group's too.
#[test]
fn home_or_away_changes_only_the_lenders_number_and_a_held_place_is_used_again() {
    let (mut lend, t) = (shelf(None), Instant::now());
    let home = guess(Some("192.168.1.20".parse().unwrap()));
    let full = |limit, whose| Verdict::Full {
        using: 1,
        limit: NonZeroU16::new(limit).unwrap(),
        whose,
    };
    // Ana holds the one place each case fills: the lender's, through no house; the house's, through it.
    let filled = |lend: &Lend, house: Option<&House>| {
        let mut counts = Counts::default();
        let ana = counts.ask((lend, None, house), "ana", AWAY, t);
        assert!(matches!(ana, Verdict::In { .. }), "{ana:?}");
        counts
    };
    lend.terms.limit = NonZeroU16::new(1);
    let free = ("a".to_string(), NonZeroU16::new(3));
    for (at, want) in [(AWAY, full(1, Bound::Lender)), (home, Verdict::Home)] {
        let mut counts = filled(&lend, None);
        let pat = counts.ask((&lend, None, Some(&free)), "pat", at, t);
        assert_eq!(pat, want, "lender's full, house's free, {at:?}");
        let ana = counts.ask((&lend, None, Some(&free)), "ana", AWAY, t);
        assert!(
            matches!(ana, Verdict::In { .. }),
            "Ana's own place, again: {ana:?}"
        );
    }
    lend.terms.limit = NonZeroU16::new(5);
    let one = ("a".to_string(), NonZeroU16::new(1));
    for at in [AWAY, home] {
        let mut counts = filled(&lend, Some(&one));
        let pat = counts.ask((&lend, None, Some(&one)), "pat", at, t);
        assert_eq!(
            pat,
            full(1, Bound::House),
            "lender's free, house's full, {at:?}"
        );
        let ana = counts.ask((&lend, None, Some(&one)), "ana", at, t);
        assert!(
            !matches!(ana, Verdict::Full { .. }),
            "Ana's place in the house, again, {at:?}: {ana:?}"
        );
    }
}
