// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A writer at its bound waits until its hour's oldest line leaves the hour, and writes again then. Plant: a count
/// that never forgets: still paced an hour on.
#[test]
fn a_writer_at_its_bound_waits_until_its_oldest_line_of_the_hour_leaves_it() {
    let mut recent = Recent::default();
    for ts in 1_000..1_010 {
        recent.add(ts);
    }
    assert_eq!(recent.paced(1_010, 11), None, "one under the bound");
    assert_eq!(recent.paced(1_010, 10), Some(1_000 + 3_600 - 1_010));
    assert_eq!(
        recent.paced(1_000 + 3_600, 10),
        None,
        "the oldest has left the hour"
    );
    assert_eq!(
        recent.paced(1_009 + 3_600, 1),
        None,
        "an hour after the newest, none is counted"
    );
}

/// Many lines stamped alike count each; a bound of three waits for the stamp that leaves room. Plant: stamps counted
/// once each.
#[test]
fn lines_at_one_stamp_count_each() {
    let mut recent = Recent::default();
    (0..3).for_each(|_| recent.add(50));
    recent.add(60);
    assert_eq!(recent.paced(100, 4), Some(50 + 3_600 - 100));
    assert_eq!(recent.paced(100, 5), None);
}

/// What is kept stays an hour of lines however long the writer writes: what [`Recent::paced`] walks. Plant: no
/// pruning, a day kept.
#[test]
fn a_day_of_lines_keeps_an_hour() {
    let mut recent = Recent::default();
    (0..86_400).step_by(10).for_each(|ts| recent.add(ts));
    assert!(
        recent.0.len() <= ((HOUR + AHEAD_SECS) / 10 + 1) as usize,
        "{}",
        recent.0.len()
    );
}

/// Eudoxia's mapping decides which acts are data: an app's record, a folder change, a yes, a relay; never a
/// register act or a correction. Plant: every act data.
#[test]
fn data_acts_are_those_eudoxia_reads_as_inert() {
    use crate::RailAct;
    let record = crate::tests_support::record("one");
    let synced = RailAct::Synced {
        folder: "f".into(),
        changes: alloc::vec::Vec::new(),
    };
    let relay = RailAct::Relay { url: None };
    let runs = RailAct::Runs {
        app: "a".into(),
        files: Default::default(),
    };
    let remove = RailAct::Remove {
        key: "k".into(),
        through: alloc::vec::Vec::new(),
    };
    let hand_on = RailAct::HandOn { key: "k".into() };
    let meets = RailAct::Meets {
        relays: Default::default(),
    };
    for (act, data) in [
        (record, true),
        (synced, true),
        (relay, true),
        (runs, true),
        (remove, false),
        (hand_on, false),
        (meets, false),
    ] {
        assert_eq!(act.is_data(), data, "{act:?}");
    }
}

/// **A computer's own data lines never pass its bound** (A_RECORD_FOR_YEARS invariant 4): the fourth record of an
/// hour of three is refused with when to try again, nothing written; an invite goes. Plant: commit with no pace.
#[test]
fn a_commit_past_the_hour_s_data_lines_writes_nothing_and_says_when() {
    use crate::tests_support::*;
    use crate::{commit, Append, Author, Refused};
    let (signer, roster, store) = (key(1), ring(), Memory::holding(&[]));
    let at = |now| Author {
        signer: &signer,
        roster: &roster,
        namespace: NS,
        now,
        data_an_hour: 3,
    };
    for now in [1_000, 1_001, 1_002] {
        commit(&store, &Append { act: record("x") }, &at(now))
            .unwrap()
            .unwrap();
    }
    let held = store.0.borrow().len();
    let paced = commit(&store, &Append { act: record("y") }, &at(1_010)).unwrap();
    assert_eq!(
        paced,
        Err(Refused::Paced {
            retry_after: 1_000 + 3_600 - 1_010
        })
    );
    assert_eq!(store.0.borrow().len(), held, "nothing written");
    let invite = Fixture {
        act: invite_of(&key(9), 5_000, None),
    };
    assert!(
        commit(&store, &invite, &at(1_011)).unwrap().is_ok(),
        "an authority act is never paced"
    );
    let later = commit(&store, &Append { act: record("y") }, &at(1_000 + 3_600)).unwrap();
    assert!(later.is_ok(), "{later:?}");
}

/// A `bounds.json` naming no data lines an hour is refused whole, so the design's bounds stand. Plant: a bare `u32`
/// reads it, and no writer writes again.
#[test]
fn bounds_of_no_data_lines_an_hour_do_not_parse() {
    let read = |raw| serde_json::from_str::<Bounds>(raw);
    assert!(read(r#"{"data_an_hour": 0}"#).is_err());
    assert_eq!(
        read("{}").unwrap(),
        Bounds::default(),
        "control: an empty file is the design's"
    );
}
