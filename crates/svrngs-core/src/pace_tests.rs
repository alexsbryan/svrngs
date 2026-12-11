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

/// Eudoxia's mapping decides which acts are data: a record, a folder change, a relay; never a register act. Plant:
/// all data.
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

/// A computer's own data lines never pass its bound (invariant 4); an invite still goes. Plant: commit with no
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

/// A bound changes when a line is taken, never whether it counts (invariants 1, 2). Plant: a bucket taking the
/// highest seqs.
#[test]
fn a_bounded_writer_is_taken_as_a_prefix_and_folds_as_if_never_bounded() {
    use crate::{tests_support::*, RailAct};
    use alloc::collections::BTreeSet;
    // Two lines an hour, one each half hour, and 48 at once.
    let (one, half_hour) = (NonZeroU32::MIN, 1_800_000);
    let mut acts: Vec<RailAct> = (0..60).map(|n| record(&alloc::format!("a{n}"))).collect();
    acts[55] = RailAct::Meets {
        relays: BTreeSet::new(),
    };
    assert!(
        !acts[55].is_data(),
        "control: an authority act in its chain"
    );
    let alex = run(&key(1), 1_000, acts);
    let bo = run(
        &key(2),
        1_000,
        (0..3).map(|n| record(&alloc::format!("b{n}"))),
    );
    let all: Vec<_> = alex.iter().chain(&bo).cloned().collect();
    let (mut taking, mut held, mut ids) = (Taking::default(), Vec::new(), BTreeSet::new());
    let mut offers = 0_i64;
    while held.len() < all.len() {
        // The sender offers every line not held here, in an order of its own.
        let fresh = all
            .iter()
            .rev()
            .filter(|op| !ids.contains(&op.id))
            .collect();
        for op in taking.take(fresh, offers * half_hour, one) {
            ids.insert(op.id.clone());
            held.push(op.clone());
        }
        let mut seqs: Vec<u64> = held
            .iter()
            .filter(|o| o.actor == alex[0].actor)
            .map(|o| o.kind.seq)
            .collect();
        seqs.sort_unstable();
        assert_eq!(
            seqs,
            (0..seqs.len() as u64).collect::<Vec<_>>(),
            "offer {offers}: a prefix of alex's chain"
        );
        if offers == 0 {
            assert_eq!(seqs.len(), 48, "a day's worth at once");
            assert!(
                bo.iter().all(|op| ids.contains(&op.id)),
                "bo's lines on time"
            );
            assert!(taking.late().contains(&alex[0].actor), "alex said late");
        }
        offers += 1;
    }
    assert_eq!(offers, 13, "the twelve past the burst, one each half hour");
    assert!(
        taking.late().is_empty(),
        "taken whole at last, late no more"
    );
    let wire = |ops: &[Op<SignedOp>]| serde_json::to_value(admitted(ops).wire()).unwrap();
    assert_eq!(
        wire(&held),
        wire(&all),
        "the fold is the fold of all at once"
    );
}
