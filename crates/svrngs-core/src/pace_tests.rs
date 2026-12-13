// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A writer at its bound waits until its hour's oldest line leaves the hour. Plant: a count that never forgets: still
/// paced.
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

/// The inert acts are data: a record, a folder change or yes, a relay, a seal; never an authority act.
#[test]
fn data_acts_are_the_inert_ones_and_never_an_authority_act() {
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
    let through = alloc::vec::Vec::new;
    let line = crate::tests_support::stray_id(1);
    for (act, data) in [
        (RailAct::Seal, true),
        (RailAct::Signers { through: through() }, false),
        (RailAct::Holders { through: through() }, false),
        (RailAct::GuestSlots { per_computer: 1 }, false),
        (
            RailAct::Accept {
                hand_on: line.clone(),
            },
            false,
        ),
        (
            RailAct::Correct {
                corrects: line,
                replacement: None,
            },
            false,
        ),
        (
            crate::tests_support::invite_of(&crate::tests_support::key(9), 1, None),
            false,
        ),
        (record, true),
        (synced, true),
        (relay, true),
        (runs, true),
        (remove, false),
        (hand_on, false),
        (meets, false),
    ] {
        assert_eq!(act.inert(), data, "{act:?}");
    }
}

/// A computer's own data lines never pass its bound (DESIGN §6); an invite still goes. Plant: commit with no
/// pace.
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
    let too_many = Batch(alloc::vec![record("one"); 4]);
    let refused = commit(&store, &too_many, &at(999)).unwrap();
    assert!(matches!(refused, Err(Refused::TooMany)), "{refused:?}");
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

/// A bounds file's field that does not read, or names no data lines an hour, is said with what holds instead; the rest
/// is read. Plant: a silent default.
#[test]
fn a_bounds_field_that_does_not_read_is_said_with_what_holds() {
    let read = |raw: &str| Bounds::read(&serde_json::from_str(raw).unwrap());
    let (bounds, said) = read(r#"{"data_an_hour": 0, "path_window_secs": 5, "window": 1}"#);
    assert_eq!(
        bounds.data_an_hour,
        Bounds::default().data_an_hour,
        "the design's holds"
    );
    assert_eq!(bounds.path_window_secs, 5, "the field that reads is read");
    let fields: Vec<(&str, &str)> = said
        .iter()
        .map(|u| (u.field.as_str(), u.used.as_str()))
        .collect();
    assert_eq!(fields, [("data_an_hour", "600"), ("window", "nothing")]);
    assert_eq!(read("[]").1.len(), 1, "a file that is no object is said");
    assert_eq!(
        read("{}"),
        (Bounds::default(), Vec::new()),
        "control: an empty file is the design's, unsaid"
    );
}
