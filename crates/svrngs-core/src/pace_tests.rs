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

/// A bound changes when a line is taken, never whether it counts (DESIGN §6). Plant: a bucket taking
/// the highest seqs.
#[test]
fn a_bounded_writer_is_taken_as_a_prefix_and_folds_as_if_never_bounded() {
    use crate::{tests_support::*, RailAct};
    use alloc::collections::BTreeSet;
    // Two lines a claimed hour free, then one each half hour, 48 at once; sixty stamped in one hour.
    let (one, half_hour, start) = (NonZeroU32::MIN, 1_800_000, 2_000_000);
    let mut acts: Vec<RailAct> = (0..60).map(|n| record(&alloc::format!("a{n}"))).collect();
    acts[55] = RailAct::Meets {
        relays: BTreeSet::new(),
    };
    assert!(!acts[55].inert(), "control: an authority act in its chain");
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
        for op in taking.take(fresh, start + offers * half_hour, one, &|_| true) {
            // Read as the journal reads what it wrote (journal.rs `catch_up`).
            taking.seen(op);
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
            assert_eq!(
                seqs.len(),
                50,
                "two free in the hour, and a day's worth at once"
            );
            assert!(
                bo.iter().all(|op| ids.contains(&op.id)),
                "bo's lines on time"
            );
            assert!(taking.late().contains(&alex[0].actor), "alex said late");
        }
        offers += 1;
    }
    assert_eq!(offers, 11, "the ten past the burst, one each half hour");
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

/// A line at `seq` of `writer`, stamped `ts`, its signature as a test's `verified` says.
fn line(writer: u8, seq: u64, ts: i64, act: crate::RailAct) -> Op<SignedOp> {
    let mut op = crate::tests_support::signed(&crate::tests_support::key(writer), 0, 0, act);
    (op.kind.seq, op.ts_unix) = (seq, ts);
    op
}

/// History four times the burst at an honest pace, and the act behind it, pass free in one take (DESIGN §6). Plant:
/// all charged: 288.
#[test]
fn honest_history_past_the_burst_is_taken_whole_with_the_act_behind_it() {
    use crate::tests_support::record;
    // Six data lines an hour: twelve a claimed hour free, a burst of 288.
    let (six, start, n) = (NonZeroU32::new(6).unwrap(), 1_700_000_000, 1_200_u64);
    let at = |seq: u64| start + seq as i64 * 600;
    let mut lines: Vec<_> = (0..n)
        .map(|seq| line(1, seq, at(seq), record("r")))
        .collect();
    let behind = crate::RailAct::Meets {
        relays: Default::default(),
    };
    lines.push(line(1, n, at(n), behind));
    let now_ms = at(n + 1) * 1_000;
    let taken = Taking::default().take(lines.iter().collect(), now_ms, six, &|_| true);
    assert_eq!(
        taken.len(),
        lines.len(),
        "the whole history and the act behind it"
    );
    assert!(matches!(
        taken[taken.len() - 1].kind.act,
        crate::RailAct::Meets { .. }
    ));
}

/// A writer stamping 5,000 lines in one claimed hour is taken at the bound: two free, then a day's worth. Plant: a
/// bucket that charges nothing.
#[test]
fn a_writer_stamping_one_hour_densely_is_taken_at_the_bound() {
    let lines: Vec<_> = (0..5_000)
        .map(|seq| line(1, seq, 1_000, crate::tests_support::record("r")))
        .collect();
    let mut taking = Taking::default();
    let taken = taking.take(lines.iter().collect(), 2_000_000, NonZeroU32::MIN, &|_| {
        true
    });
    assert_eq!(taken.len(), 2 + 48);
    assert!(taking.late().contains(&lines[0].actor));
}

/// A forged line claiming bo spends no one's bucket, and bo's own dense lines are taken as his bucket allows. Plant:
/// a charged line paid for unverified.
#[test]
fn a_forged_line_claiming_a_writer_spends_none_of_its_bucket() {
    use crate::tests_support::record;
    let bo = |seq| line(2, seq, 1_000, record("bo's"));
    let forged: Vec<_> = (100..148)
        .map(|seq| line(2, seq, 1_000, record("forged")))
        .collect();
    let genuine: Vec<_> = (0..50).map(bo).collect();
    let is_bo = |op: &Op<SignedOp>| op.kind.seq < 100;
    let mut taking = Taking::default();
    let first = taking.take(forged.iter().collect(), 2_000_000, NonZeroU32::MIN, &is_bo);
    assert_eq!(
        first.len(),
        2,
        "the forged hour's free lines only; the rest dropped, unpaid"
    );
    let then = taking.take(genuine.iter().collect(), 2_000_000, NonZeroU32::MIN, &is_bo);
    assert_eq!(then.len(), 50, "bo's two free and his day's worth, all his");
}
