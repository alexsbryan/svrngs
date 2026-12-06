// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/tests.rs@e1a43bcd2
//! Convergence correctness, settled offline: each test is a failure mode the design was reviewed against. Nothing here
//! knows what an expense is.

use crate::*;

use crate::tests_support::*;

// ── the property the whole design exists to have ─────────────

/// Every permutation of one op set gives the identical admission, acts and gaps; exhaustive over 6 ops (720 orders) so
/// a failure is reproducible.
#[test]
fn the_admission_is_a_function_of_the_op_set_not_of_arrival_order() {
    let groceries = signed(&key(1), 100, 0, record("groceries"));
    let beer = signed(&key(2), 101, 0, record("beer"));
    let paid_back = signed(&key(3), 102, 0, record("paid-back"));
    // A correction whose timestamp is EARLIER than the op it corrects — a
    // clock-skew case that a positional walk would get wrong.
    let fix = after(
        &key(1),
        &groceries,
        99,
        RailAct::Correct {
            corrects: groceries.id.clone(),
            replacement: Some(payload("groceries-corrected")),
        },
    );
    // A correction pointing at an op nobody in this set holds.
    let dangling = after(
        &key(2),
        &beer,
        103,
        RailAct::Correct {
            corrects: stray_id(0xde),
            replacement: None,
        },
    );
    // An op from a key the roster does not know.
    let stranger = signed(&key(9), 104, 0, record("stranger"));

    let ops = vec![groceries, beer, paid_back, fix, dangling, stranger];
    let expected = admitted(&ops);
    assert!(!expected.ops().is_empty());
    assert!(
        !expected.gaps().is_empty(),
        "this fixture must exercise gaps too"
    );

    let mut seen = 0usize;
    for order in permutations(ops.len()) {
        let shuffled: Vec<_> = order.iter().map(|i| ops[*i].clone()).collect();
        assert_eq!(admitted(&shuffled), expected, "order {order:?} disagreed");
        seen += 1;
    }
    assert_eq!(seen, 720, "6! orderings");
}

fn permutations(n: usize) -> Vec<Vec<usize>> {
    fn go(current: &mut Vec<usize>, rest: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if rest.is_empty() {
            out.push(current.clone());
            return;
        }
        for i in 0..rest.len() {
            let taken = rest.remove(i);
            current.push(taken);
            go(current, rest, out);
            current.pop();
            rest.insert(i, taken);
        }
    }
    let mut out = Vec::new();
    go(&mut Vec::new(), &mut (0..n).collect(), &mut out);
    out
}

/// Two byte-identical acts in one second by one actor stay two: [`Op::new`]'s hash collides by design, and `seq` in
/// [`act_id`]'s input separates them.
#[test]
fn two_identical_acts_in_the_same_second_are_two_acts() {
    let a = signed(&key(1), 100, 0, record("coffee"));
    let b = after(&key(1), &a, 100, record("coffee"));
    assert_ne!(a.id, b.id, "seq must separate them");
    let f = admitted(&[a, b]);
    assert_eq!(applied(&f), vec!["coffee", "coffee"]);
    assert!(f.is_complete(), "{:?}", f.gaps());
}

// ── correction ───────────────────────────────────────────────

/// **The void set is built from every correction at once**, so a correction arriving before its target still voids it,
/// whatever the delivery order.
#[test]
fn a_correction_that_arrives_first_still_voids_its_target() {
    let target = signed(&key(1), 100, 0, record("wrong"));
    let fix = after(
        &key(1),
        &target,
        101,
        RailAct::Correct {
            corrects: target.id.clone(),
            replacement: Some(payload("right")),
        },
    );
    let fix_first = admitted(&[fix.clone(), target.clone()]);
    let target_first = admitted(&[target, fix]);
    assert_eq!(fix_first, target_first);
    assert_eq!(applied(&fix_first), vec!["right"]);
}

/// The total order is `(ts_unix, actor, seq, id)`, but the void set does not
/// consult it at all — so a correction stamped in the past still corrects.
#[test]
fn a_correction_stamped_in_the_past_still_corrects() {
    let target = signed(&key(1), 500, 0, record("wrong"));
    let fix = after(
        &key(1),
        &target,
        1,
        RailAct::Correct {
            corrects: target.id.clone(),
            replacement: Some(payload("right")),
        },
    );
    let f = admitted(&[target, fix]);
    assert_eq!(applied(&f), vec!["right"]);
}

/// **One actor's acts inside one second fold in seq order**: `ts_unix` is seconds, and the id tie-break ran a unit
/// twice on 2026-09-09.
#[test]
fn one_actors_acts_inside_one_second_fold_in_seq_order() {
    let mut ops = vec![signed(&key(1), 700, 0, record("first"))];
    for what in ["second", "third"] {
        let next = after(&key(1), ops.last().unwrap(), 700, record(what));
        ops.push(next);
    }
    // Precondition that makes this a gate: the ids do NOT already sort in seq order, so the old comparator gave a
    // different answer.
    let by_id: Vec<String> = {
        let mut v: Vec<_> = ops.iter().collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v.iter()
            .map(|o| match &o.kind.act {
                RailAct::Record { payload } => serde_json::to_value(payload).expect("a payload")
                    ["what"]
                    .as_str()
                    .expect("what")
                    .to_string(),
                _ => unreachable!(),
            })
            .collect()
    };
    assert_ne!(
        by_id,
        vec!["first", "second", "third"],
        "these three payloads sort the same by id as by seq, so this test \
         cannot tell the two comparators apart — pick different ones"
    );

    assert_eq!(
        applied(&admitted(&ops)),
        vec!["first", "second", "third"],
        "one actor's acts must fold in the order it wrote them"
    );
}

/// **A correction never resurrects**: correcting a correction leaves the original voided, keeping the void set one
/// commutative scan; rewrite to restore.
#[test]
fn correcting_a_correction_does_not_resurrect_the_original() {
    let original = signed(&key(1), 100, 0, record("original"));
    let first = after(
        &key(1),
        &original,
        101,
        RailAct::Correct {
            corrects: original.id.clone(),
            replacement: Some(payload("replacement")),
        },
    );
    let second = after(
        &key(1),
        &first,
        102,
        RailAct::Correct {
            corrects: first.id.clone(),
            replacement: None,
        },
    );
    let f = admitted(&[original, first, second]);
    assert!(
        applied(&f).is_empty(),
        "neither the original nor its replacement comes back: {:?}",
        applied(&f)
    );
    assert!(f.is_complete(), "{:?}", f.gaps());
}

/// A voided op stays in the list, marked, so an app can render what changed —
/// and `applied()` is the one definition of which ops a reducer sees.
#[test]
fn a_voided_op_is_still_visible_but_is_never_applied() {
    let target = signed(&key(1), 100, 0, record("wrong"));
    let fix = after(
        &key(1),
        &target,
        101,
        RailAct::Correct {
            corrects: target.id.clone(),
            replacement: Some(payload("right")),
        },
    );
    let f = admitted(&[target.clone(), fix.clone()]);
    assert_eq!(f.ops().len(), 2, "history is kept");
    let voided = f.ops().iter().find(|o| o.id == target.id).unwrap();
    assert!(voided.voided);
    assert!(!voided.applies());
    assert!(
        voided.payload.is_some(),
        "the app can still show what was corrected away"
    );
    let correction = f.ops().iter().find(|o| o.id == fix.id).unwrap();
    assert_eq!(correction.corrects.as_ref(), Some(&target.id));
    assert_eq!(applied(&f), vec!["right"]);
}

// ── lines this build cannot read ─────────────────────────────

/// **Every gap kind has a named verdict** (ARCH §10.6), by whether it can hide acts: a refused act can; tampered id,
/// dangling citation and fork cannot.
#[test]
fn every_gap_class_is_classified() {
    let actor = actor_of(&key(1));
    let id = stray_id(0);
    let absences = [
        RailGap::MalformedLine {
            line: 1,
            error: "torn".into(),
        },
        RailGap::NewerVersionLine { line: 2, v: 2 },
        RailGap::BadSignature {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::UnknownSigner {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::NotAMember {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::WrongPrevious {
            id: id.clone(),
            actor: actor.clone(),
            seq: 1,
        },
        RailGap::SequenceHole {
            actor: actor.clone(),
            from: 4,
            to: 4,
        },
        RailGap::Ungranted {
            id: id.clone(),
            actor: actor.clone(),
            why: crate::grant::Why::Unheld,
        },
    ];
    for gap in &absences {
        assert_eq!(
            gap.class(),
            GapClass::Absence,
            "{gap:?} can hide acts that belong in the fold"
        );
    }
    let contradictions = [
        RailGap::TamperedId {
            claimed: id.clone(),
            derived: id.clone(),
        },
        RailGap::DanglingCorrection {
            by: id.clone(),
            missing: id.clone(),
        },
        RailGap::SequenceFork {
            actor: actor.clone(),
            seq: 3,
            ids: vec![id.clone()],
        },
        RailGap::Ungranted {
            id: id.clone(),
            actor: actor.clone(),
            why: crate::grant::Why::OtherKind,
        },
    ];
    for gap in &contradictions {
        assert_eq!(
            gap.class(),
            GapClass::Contradiction,
            "{gap:?} hides nothing — a claim the record makes"
        );
    }
}

/// **Leg 4, the lost laptop**: a replacement key leaves every past act admitted, since resolution binds in the record.
/// Red against inert Admit/Remove.
#[test]
fn a_replacement_key_leaves_every_past_act_admitted() {
    let old = signed(&key(4), 100, 0, record("old-key-writes"));
    let past = after(&key(4), &old, 101, record("more-past"));
    // The replacement key, let in by dee's own device link: no bare
    // `Admit` counts (release 2).
    let link = invite_of(&key(9), 1_000, Some(actor_of(&key(4))));
    let link = after(&key(4), &past, 102, link);
    let admit_new = after(
        &key(4),
        &link,
        102,
        redeeming(&link, "dee", &key(5), Device::Computer),
    );
    let cut_old = signed(
        &key(1),
        103,
        0,
        RailAct::Remove {
            key: actor_of(&key(4)),
            through: vec![admit_new.id.clone()],
        },
    );
    let new_writes = signed(&key(5), 104, 0, record("new-key-writes"));
    let old_after_cut = after(&key(4), &admit_new, 105, record("after-the-cut"));
    let after_cut_id = old_after_cut.id.clone();

    // The seed names dee with the OLD key — the replacement changes the key,
    // not the person.
    let mut members = std::collections::BTreeMap::new();
    members.insert(Person::parse("alex").unwrap(), vec![actor_of(&key(1))]);
    members.insert(Person::parse("dee").unwrap(), vec![actor_of(&key(4))]);
    let seed = Roster::new(members);

    let f = admit(
        &crate::ActSet::of(&[
            old.clone(),
            past,
            link,
            admit_new,
            cut_old,
            new_writes.clone(),
            old_after_cut,
        ]),
        &[],
        &seed,
        NS,
        &Ed25519Verifier,
    );
    assert!(
        f.ops().iter().any(|o| o.id == old.id),
        "every past act of the old key stays admitted"
    );
    let kept = f.ops().iter().find(|o| o.id == old.id).unwrap();
    assert_eq!(
        kept.person,
        Person::parse("dee").unwrap(),
        "under the person it always had"
    );
    assert!(
        f.ops()
            .iter()
            .any(|o| o.id == new_writes.id && o.person == Person::parse("dee").unwrap()),
        "the replacement key counts under the same person"
    );
    assert!(
        !f.ops().iter().any(|o| o.id == after_cut_id),
        "and the old key's post-cut write does not count: {:?}",
        f.gaps()
    );
}

/// **One renderer, and it survives a name**: byte slicing panics on a char boundary (ROOT_CAUSE_FIXES B1); `lib.rs`
/// renderers are the only spelling.
#[test]
fn a_gap_renders_multi_byte_names_without_panicking() {
    let wide_actor = "日本語のキー";
    let wide_id = stray_id(0xaa);
    let gaps = [
        RailGap::BadSignature {
            id: wide_id.clone(),
            actor: wide_actor.to_string(),
        },
        RailGap::UnknownSigner {
            id: wide_id.clone(),
            actor: wide_actor.to_string(),
        },
        RailGap::NotAMember {
            id: wide_id.clone(),
            actor: wide_actor.to_string(),
        },
        RailGap::WrongPrevious {
            id: wide_id.clone(),
            actor: wide_actor.to_string(),
            seq: 3,
        },
        RailGap::SequenceHole {
            actor: wide_actor.to_string(),
            from: 4,
            to: 4,
        },
        RailGap::SequenceFork {
            actor: wide_actor.to_string(),
            seq: 5,
            ids: vec![wide_id.clone()],
        },
        RailGap::TamperedId {
            claimed: wide_id.clone(),
            derived: wide_id.clone(),
        },
        RailGap::DanglingCorrection {
            by: wide_id.clone(),
            missing: wide_id,
        },
    ];
    for gap in &gaps {
        assert!(!gap.to_string().is_empty(), "{gap:?} renders");
    }
}

/// **An un-upgraded node says its answer covers a subset**: a newer-format line it cannot read is a gap, not a bare
/// omission (§18.3).
#[test]
fn a_line_from_a_newer_build_is_a_gap_not_an_invisible_omission() {
    let ops = vec![signed(&key(1), 100, 0, record("readable"))];
    let skipped = vec![
        SkippedLine::NewerVersion { line: 4, v: 2 },
        SkippedLine::Malformed {
            line: 7,
            error: "expected value".into(),
        },
    ];
    let f = admit(
        &crate::ActSet::of(&ops),
        &skipped,
        &ring(),
        NS,
        &Ed25519Verifier,
    );
    assert_eq!(
        applied(&f),
        vec!["readable"],
        "what it CAN read is still right"
    );
    assert!(f
        .gaps()
        .contains(&RailGap::NewerVersionLine { line: 4, v: 2 }));
    assert!(f
        .gaps()
        .iter()
        .any(|g| matches!(g, RailGap::MalformedLine { line: 7, .. })));
    assert!(!f.is_complete());
}

// ── admission ────────────────────────────────────────────────

/// A body byte flipped after signing is caught by the signature, not by `actor`, which the writer supplies.
#[test]
fn a_tampered_body_fails_its_signature_and_is_not_admitted() {
    let mut op = signed(&key(1), 100, 0, record("small"));
    op.kind.act = record("enormous");
    let f = admitted(&[op]);
    assert!(f.ops().is_empty(), "nothing admitted");
    assert!(
        f.gaps()
            .iter()
            .any(|g| matches!(g, RailGap::BadSignature { .. })),
        "{:?}",
        f.gaps()
    );
    // Both facts are reported: the id mismatch says the line was edited, the signature says not by its author.
    assert!(
        f.gaps()
            .iter()
            .any(|g| matches!(g, RailGap::TamperedId { .. })),
        "{:?}",
        f.gaps()
    );
}

/// Signing under your own fresh key proves only that you hold it. The roster
/// is what makes a signature mean membership.
#[test]
fn a_perfectly_signed_op_from_a_stranger_is_refused() {
    let op = signed(&key(42), 100, 0, record("x"));
    let f = admitted(&[op]);
    assert!(f.ops().is_empty());
    assert!(matches!(f.gaps(), [RailGap::UnknownSigner { .. }]));
}

/// An op replayed into another namespace fails: the namespace is in the signed id (svrngs, U2), so the derived id
/// differs and the signature fails.
#[test]
fn an_op_signed_for_another_namespace_cannot_be_replayed_here() {
    let op = signed_in("tool-lending", &key(1), 100, 0, record("x"));
    let f = admitted(&[op]);
    assert!(f.ops().is_empty());
    assert!(
        matches!(
            f.gaps(),
            [RailGap::BadSignature { .. }, RailGap::TamperedId { .. }]
        ),
        "{:?}",
        f.gaps()
    );
}

/// The line's id is advisory; admission uses the derived one, so a rewritten id cannot impersonate a correction target.
/// It is still reported.
#[test]
fn a_rewritten_id_changes_no_outcome_and_is_still_reported() {
    let mut op = signed(&key(1), 100, 0, record("x"));
    let real = op.id.clone();
    op.id = stray_id(0xff);
    let f = admitted(&[op]);
    assert_eq!(applied(&f), vec!["x"], "the op still counts");
    assert_eq!(f.ops()[0].id, real, "under the id its content derives");
    assert!(f.gaps().contains(&RailGap::TamperedId {
        claimed: stray_id(0xff),
        derived: real,
    }));
}

/// **Each act names its author's act at seq − 1** (svrngs, U2; DESIGN §6): a mismatched `prev` is a gap, not admitted;
/// a parent not held is not judged.
#[test]
fn an_act_whose_previous_act_is_not_its_authors_at_seq_minus_one_is_a_gap() {
    let alex = actor_of(&key(1));
    let a = signed(&key(1), 100, 0, record("a"));
    let b = after(&key(1), &a, 101, record("b"));
    let honest = admitted(&[a.clone(), b]);
    assert!(honest.gaps().is_empty(), "{:?}", honest.gaps());
    assert_eq!(applied(&honest), vec!["a", "b"]);

    let wrong = |op: &Op<SignedOp>, seq| RailGap::WrongPrevious {
        id: op.id.clone(),
        actor: op.actor.clone(),
        seq,
    };
    // Another branch's child: it names an act at seq 0 this copy does not
    // hold, and this copy holds `a` there.
    let elsewhere = signed(&key(1), 100, 0, record("a-elsewhere"));
    let follows_elsewhere = after(&key(1), &elsewhere, 101, record("b"));
    // None above seq 0.
    let names_none = sign_act(&key(1), NS, 102, 1, None, record("c"), None, None, None);
    // One at seq 0.
    let names_one_at_zero = sign_act(
        &key(2),
        NS,
        100,
        0,
        Some(a.id.clone()),
        record("x"),
        None,
        None,
        None,
    );
    for (child, gap) in [
        (&follows_elsewhere, wrong(&follows_elsewhere, 1)),
        (&names_none, wrong(&names_none, 1)),
        (&names_one_at_zero, wrong(&names_one_at_zero, 0)),
    ] {
        let f = admitted(&[a.clone(), child.clone()]);
        assert!(f.gaps().contains(&gap), "{:?}", f.gaps());
        assert_eq!(applied(&f), vec!["a"], "the act is not admitted");
        assert!(!f.is_complete());
    }

    // A parent not held is not judged — the hole is the report.
    let f = admitted(std::slice::from_ref(&follows_elsewhere));
    assert_eq!(
        f.gaps(),
        vec![RailGap::SequenceHole {
            actor: alex,
            from: 0,
            to: 0,
        }]
    );
    assert_eq!(applied(&f), vec!["b"]);
}

/// **An act far past its signer's chain is one hole** (#187): missing seqs make one gap, also at `u64::MAX`. Red at
/// 71be570f: 999,999 gaps.
#[test]
fn an_act_far_past_its_chain_is_one_hole() {
    let first = signed(&key(1), 100, 0, record("first"));
    for seq in [1_000_000, u64::MAX] {
        let far = signed(&key(1), 101, seq, record("far"));
        let f = admitted(&[first.clone(), far]);
        let hole = RailGap::SequenceHole {
            actor: actor_of(&key(1)),
            from: 1,
            to: seq - 1,
        };
        assert_eq!(f.gaps(), [hole]);
        assert_eq!(applied(&f), vec!["first", "far"]);
    }
}

/// **The one thing that distinguishes "nothing happened" from "it never
/// reached me."** Alex wrote three ops and we hold two.
#[test]
fn a_hole_in_an_actors_sequence_is_reported() {
    let ops = vec![
        signed(&key(1), 100, 0, record("a")),
        signed(&key(1), 102, 2, record("c")),
    ];
    let f = admitted(&ops);
    assert_eq!(
        f.gaps(),
        vec![RailGap::SequenceHole {
            actor: actor_of(&key(1)),
            from: 1,
            to: 1,
        }]
    );
    assert_eq!(
        applied(&f),
        vec!["a", "c"],
        "what we hold is still admitted"
    );
}

/// One actor, one seq, two ops: since U7 forks void nothing (DESIGN §6), so both count and the fork is named. The test
/// name predates U7, kept on purpose.
#[test]
fn one_sequence_number_used_twice_excludes_both_ops() {
    let a = signed(&key(1), 100, 0, record("a"));
    let b = signed(&key(1), 101, 0, record("b"));
    let f = admitted(&[a.clone(), b.clone()]);
    assert_eq!(applied(&f), vec!["a", "b"]);
    assert!(f.is_complete());
    let mut ids = vec![a.id, b.id];
    ids.sort();
    assert_eq!(
        f.gaps(),
        vec![RailGap::SequenceFork {
            actor: actor_of(&key(1)),
            seq: 0,
            ids
        }]
    );
}

/// Gossip delivers the same op many times. That is the normal case, not an
/// anomaly, and it must not double-count.
#[test]
fn the_same_op_delivered_three_times_is_admitted_once() {
    let op = signed(&key(1), 100, 0, record("x"));
    let f = admitted(&[op.clone(), op.clone(), op]);
    assert_eq!(applied(&f), vec!["x"]);
    assert_eq!(f.held(), 1, "a line delivered three times is held once");
    assert!(f.is_complete(), "{:?}", f.gaps());
}

#[test]
fn admission_is_a_function_of_the_set_of_lines() {
    let a = signed(&key(1), 100, 0, record("a"));
    let correction = RailAct::Correct {
        corrects: a.id.clone(),
        replacement: Some(payload("a2")),
    };
    let lines = vec![
        a.clone(),
        after(&key(1), &a, 101, correction),
        signed(&key(2), 100, 0, record("c")),
        signed(&key(2), 102, 0, record("d")),
        forged(&key(3), &key(1), 103, 2, None, record("e")),
        Op {
            id: stray_id(9),
            ..a.clone()
        },
    ];
    let once = admitted(&lines);
    let mut order: Vec<usize> = (0..lines.len()).collect();
    let mut seen = 0;
    permute(&mut order, 0, &mut |order| {
        let shuffled: Vec<_> = order.iter().map(|&i| lines[i].clone()).collect();
        assert_eq!(admitted(&shuffled), once, "order {order:?}");
        seen += 1;
    });
    assert_eq!(seen, 720);
    for (i, line) in lines.iter().enumerate() {
        let twice = [lines.clone(), vec![line.clone()]].concat();
        assert_eq!(admitted(&twice), once, "line {i} delivered twice");
    }
}

pub(crate) fn permute(v: &mut Vec<usize>, k: usize, f: &mut impl FnMut(&[usize])) {
    if k == v.len() {
        f(v);
        return;
    }
    for i in k..v.len() {
        v.swap(k, i);
        permute(v, k + 1, f);
        v.swap(k, i);
    }
}

// ── what the rail refuses to know ────────────────────────────

/// The rail admits an act it cannot read: a payload nonsensical to its app is not the rail's business.
#[test]
fn an_act_the_rail_cannot_interpret_is_still_admitted() {
    let weird = Payload::new(serde_json::json!({
        "kind": "something-this-build-has-never-heard-of",
        "nested": { "z": 1, "a": [1, 2, 3] },
    }))
    .unwrap();
    let op = signed(
        &key(1),
        100,
        0,
        RailAct::Record {
            payload: weird.clone(),
        },
    );
    let f = admitted(&[op]);
    assert!(f.is_complete(), "{:?}", f.gaps());
    assert_eq!(f.ops()[0].payload.as_ref(), Some(&weird));
    assert_eq!(f.ops()[0].person, p("alex"), "and it says who wrote it");
}

/// **Canonical payload, end to end**: two key orders of one act sign the same bytes and derive the same id, so client
/// serialisers cannot fork the ring.
#[test]
fn payload_key_order_does_not_change_the_id_or_the_signature() {
    let one: Payload = serde_json::from_str(r#"{"b":1,"a":2}"#).unwrap();
    let other: Payload = serde_json::from_str(r#"{"a":2,"b":1}"#).unwrap();
    let a = signed(&key(1), 100, 0, RailAct::Record { payload: one });
    let b = signed(&key(1), 100, 0, RailAct::Record { payload: other });
    assert_eq!(a.id, b.id);
    assert_eq!(a.kind.sig, b.kind.sig);
    assert!(admitted(&[a]).is_complete());
}

/// **A refusal reaching a housemate is a sentence**, not a raw serde dump; an opaque payload adds a second serializer,
/// so this is tested.
#[test]
fn a_refused_act_comes_back_as_a_sentence_not_a_serde_dump() {
    let float = serde_json::json!({ "op": "record", "payload": { "amount": 3.5 } });
    let Err(RailError::Rejected(why)) = RailAct::from_json(float) else {
        panic!("a fractional payload was accepted");
    };
    assert!(why.contains("whole number"), "{why}");
    assert!(!why.contains('{'), "rendered as a dump: {why}");
    assert!(!why.contains("line 0"), "carries a phantom position: {why}");

    let scalar = serde_json::json!({ "op": "record", "payload": 42 });
    let Err(RailError::Rejected(why)) = RailAct::from_json(scalar) else {
        panic!("a bare scalar payload was accepted");
    };
    assert!(why.contains("JSON object"), "{why}");

    // And a well-formed act reads back through the same door.
    let good = serde_json::json!({ "op": "record", "payload": { "kind": "thing" } });
    assert!(RailAct::from_json(good).is_ok());
}

/// Every gap the rail can emit renders as a sentence; an unhandled variant reaching a housemate as a serde dump is what
/// the renderer stops.
#[test]
fn every_gap_renders_as_a_sentence() {
    let id = stray_id(0x01);
    let actor = actor_of(&key(1));
    let all = vec![
        RailGap::MalformedLine {
            line: 3,
            error: "x".into(),
        },
        RailGap::NewerVersionLine { line: 4, v: 2 },
        RailGap::BadSignature {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::UnknownSigner {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::TamperedId {
            claimed: id.clone(),
            derived: id.clone(),
        },
        RailGap::SequenceHole {
            actor: actor.clone(),
            from: 2,
            to: 2,
        },
        RailGap::WrongPrevious {
            id: id.clone(),
            actor: actor.clone(),
            seq: 2,
        },
        RailGap::SequenceFork {
            actor,
            seq: 1,
            ids: vec![id.clone()],
        },
        RailGap::DanglingCorrection {
            by: id.clone(),
            missing: id,
        },
    ];
    for gap in &all {
        let sentence = gap.to_string();
        assert!(
            !sentence.contains('{'),
            "{gap:?} rendered as a dump: {sentence}"
        );
        assert!(
            sentence.len() > 15,
            "{gap:?} rendered as a fragment: {sentence}"
        );
        // Round-trips, because the CLI reads these back off the wire and
        // renders them through this same impl.
        let json = serde_json::to_value(gap).unwrap();
        assert_eq!(&serde_json::from_value::<RailGap>(json).unwrap(), gap);
    }
}

/// **A person's name has one rule** (u2-9; REVIEW_FINDINGS #23): trimmed, 1..=64 bytes, no control chars; a kept name
/// is already trimmed (signed bytes).
#[test]
fn a_person_is_made_only_from_a_name() {
    assert_eq!(Person::parse("  Zoë Ann ").unwrap().as_str(), "Zoë Ann");
    for (raw, why) in [
        ("", NotAName::Empty),
        ("   ", NotAName::Empty),
        (&*"x".repeat(65), NotAName::TooLong),
        ("\x1b[2J", NotAName::Control),
        ("bo\nby", NotAName::Control),
    ] {
        assert_eq!(Person::parse(raw), Err(why), "{raw:?}");
    }
    assert!(Person::parse(&"é".repeat(32)).is_ok(), "64 bytes is a name");
    let zoe: Person = serde_json::from_str("\"Zoë Ann\"").unwrap();
    assert_eq!(serde_json::to_string(&zoe).unwrap(), "\"Zoë Ann\"");
    for raw in ["\"\"", "\" bo\"", "\"\\u001b[2J\""] {
        assert!(serde_json::from_str::<Person>(raw).is_err(), "{raw}");
    }
}

// ── the roster's bytes ───────────────────────────────────────

/// **A roster reads the same with or without upstream's `vouches`**, and serializes to a deployed `roster.json`'s
/// bytes. Red with deny_unknown_fields.
#[test]
fn a_roster_written_with_or_without_vouches_reads_as_its_members() {
    let before = r#"{
  "members": {
    "alex": [
      "aaaa",
      "bbbb"
    ],
    "bo": [
      "cccc"
    ]
  }
}"#;
    let with_vouches = r#"{
  "members": { "alex": ["aaaa", "bbbb"], "bo": ["cccc"] },
  "vouches": { "bbbb": { "op": "ring-0123456789abcdef", "by": "aaaa", "at": 200 } }
}"#;
    let roster: Roster = serde_json::from_str(before).expect("a deployed roster.json must parse");
    assert_eq!(roster.members.len(), 2);
    assert_eq!(roster.members[&p("alex")], vec!["aaaa", "bbbb"]);
    let vouched: Roster =
        serde_json::from_str(with_vouches).expect("a roster with upstream's vouches must parse");
    assert_eq!(vouched, roster, "and to the same members");
    assert_eq!(serde_json::to_string_pretty(&roster).unwrap(), before);
    assert_eq!(serde_json::to_string_pretty(&vouched).unwrap(), before);
}

/// The one rendering every surface uses to show a person an op id.
#[test]
fn an_op_id_reads_short_enough_to_say() {
    assert_eq!(short_id("ring-0123456789abcdef"), "ring-0123456…");
    assert_eq!(short_id("short"), "short");
}

/// **Who wrote an act is told by key, beside the name** (WHAT_CAN_ACT_AS_YOU.md §7.4): two dees differ, one person's
/// devices match. Red: name only.
#[test]
fn each_act_names_its_writer_s_first_key_beside_their_name() {
    // Two people let in as dee by alex's link, each a person of their own.
    let link = signed(&key(1), 100, 0, invite_of(&key(9), 1_000, None));
    let dee = |k: u8| redeeming(&link, "dee", &key(k), Device::Computer);
    let six = after(&key(1), &link, 101, dee(6));
    let mut ops = vec![link.clone(), six.clone(), after(&key(1), &six, 102, dee(8))];
    ops.extend([6, 8, 4].map(|k| signed(&key(k), 110, 0, record(&format!("by {k}")))));
    let mut seed = ring().members;
    seed.entry(p("bo")).or_default().push(actor_of(&key(4)));
    let a = admit(
        &ActSet::of(&ops),
        &[],
        &Roster::new(seed),
        NS,
        &Ed25519Verifier,
    );
    let wire = serde_json::to_value(a.wire()).unwrap();
    let whose = |what: &str| {
        let of = wire.as_array().unwrap().iter();
        let op = of.clone().find(|o| o["payload"]["what"] == what);
        op.map(|o| (o["person"].clone(), o["person_key"].clone()))
    };
    let said = |name: &str, k: u8| {
        Some((
            serde_json::json!(name),
            serde_json::json!(actor_of(&key(k))),
        ))
    };
    assert_eq!(
        ["by 6", "by 8", "by 4"].map(whose),
        [said("dee", 6), said("dee", 8), said("bo", 2)],
        "(each dee by her own key, bo's phone by his first)"
    );
}
