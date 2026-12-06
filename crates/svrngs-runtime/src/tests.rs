// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail/src/tests.rs@e1a43bcd2
//! The journal on disk and the two-node drill; fixtures from `svrngs_core::tests_support`, so these and the sync tests
//! share one signed op (ARCH §10.6).

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
use crate::*;

#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;

use svrngs_core::tests_support::*;

fn open(dir: &std::path::Path) -> RingJournal {
    RingJournal::open(dir, NS).unwrap()
}

#[test]
fn the_write_teller_reports_changes_not_successful_no_ops() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let rail = RingRail::new(dir.path(), Arc::new(key(1)));
    rail.set_seed(NS, &ring()).unwrap();
    let writes = Arc::new(AtomicUsize::new(0));
    let told = writes.clone();
    rail.on_write(move |ns| {
        assert_eq!(ns, NS);
        told.fetch_add(1, Ordering::SeqCst);
    });
    let recorded = rail.commit(NS, &Batch(vec![record("one")])).unwrap().unwrap();
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(rail.ingest_all(NS, recorded.lines()).unwrap(), 0);
    assert_eq!(rail.ingest_all(NS, &[]).unwrap(), 0);
    assert!(rail.commit(NS, &Batch(vec![])).unwrap().unwrap().is_empty());
    assert_eq!(writes.load(Ordering::SeqCst), 1, "a no-op notified the write teller");
    assert!(rail
        .commit(
            NS,
            &svrngs_core::HandOnTo {
                person: Person::parse("Nobody").unwrap(),
                joined: None,
            }
        )
        .unwrap()
        .is_err());
    assert!(rail.commit("../bad", &Batch(vec![])).is_err());
    assert_eq!(writes.load(Ordering::SeqCst), 1, "a refusal notified the write teller");
    rail.on_write(|_| panic!("a second teller replaced the node's"));
    let peer = sign_act(&key(2), NS, 1000, 0, None, record("peer"), None, None, None);
    assert_eq!(rail.ingest_all(NS, &[peer]).unwrap(), 1);
    assert_eq!(writes.load(Ordering::SeqCst), 2);
}

/// A journal with one whole line, `whole`, then `tail` as a peer's malformed line or a torn write leaves it; its
/// directory kept alongside.
fn whole_then(tail: &str) -> (tempfile::TempDir, RingJournal) {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    journal
        .append(record("whole"), &key(1), &ring(), &Ed25519Verifier)
        .unwrap();
    let path = journal.dir().join("ring_oplog.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap() + tail;
    std::fs::write(&path, raw).unwrap();
    (dir, journal)
}

/// The tests' spellings of the round's doors: `ingest_all` of one op, and `ops_missing_from_within` with no budget (the
/// honest total a peer lacks).
pub(crate) trait Doors {
    fn ingest(&self, op: &Op<SignedOp>) -> Result<bool, RailError>;
    fn ops_missing_from(&self, theirs: &Digest) -> Result<Vec<Op<SignedOp>>, RailError>;
}

impl Doors for RingJournal {
    fn ingest(&self, op: &Op<SignedOp>) -> Result<bool, RailError> {
        Ok(self.ingest_all(std::slice::from_ref(op))? == 1)
    }
    fn ops_missing_from(&self, theirs: &Digest) -> Result<Vec<Op<SignedOp>>, RailError> {
        Ok(self.ops_missing_from_within(theirs, NO_BUDGET)?.0)
    }
}

#[test]
fn a_namespace_cannot_be_a_path() {
    let dir = tempfile::tempdir().unwrap();
    for bad in [
        "../../etc",
        "a/b",
        "",
        "Has-Caps",
        "with space",
        // A colon is refused deliberately: on NTFS it separates an alternate data stream, and this crate ships on
        // Windows. The one colon app_id was renamed.
        "has:colon",
        &"x".repeat(65),
    ] {
        assert!(
            matches!(RingJournal::open(dir.path(), bad), Err(RailError::BadNamespace(_))),
            "{bad:?} was accepted"
        );
    }
    assert!(RingJournal::open(dir.path(), "house-expenses_2").is_ok());
}

#[test]
fn appending_assigns_contiguous_sequence_numbers_per_actor() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();
    for i in 0..3 {
        let op = journal.append(record("x"), &key(1), &r, &Ed25519Verifier).unwrap();
        assert_eq!(op.kind.seq, i);
    }
    // A second actor writing to the same journal keeps its OWN counter.
    let op = journal.append(record("y"), &key(2), &r, &Ed25519Verifier).unwrap();
    assert_eq!(op.kind.seq, 0);

    let f = journal.admission(&r).unwrap();
    assert!(f.is_complete(), "{:?}", f.gaps());
    assert_eq!(wire_ops(&f).len(), 4);
}

/// A journal line is one flat JSON object — the envelope's fields and the
/// act's, side by side, the same shape the other three oplog tenants write.
#[test]
fn a_journal_line_is_one_flat_object_that_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();
    let written = journal.append(record("milk"), &key(1), &r, &Ed25519Verifier).unwrap();

    let raw = std::fs::read_to_string(journal.dir().join("ring_oplog.jsonl")).unwrap();
    let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap();
    for k in ["id", "v", "ts_unix", "actor", "seq", "sig", "op", "payload"] {
        assert!(v.get(k).is_some(), "line is missing {k}: {raw}");
    }
    assert_eq!(v["op"], "record");
    assert_eq!(v["payload"]["what"], "milk");

    let (back, skipped) = journal.read().unwrap();
    assert!(skipped.is_empty());
    assert_eq!(back, vec![written]);
}

/// **The one thing the door still refuses, and why**: a key not in the ring's roster makes ops every node reports
/// `UnknownSigner` forever.
#[test]
fn the_door_refuses_to_author_under_a_key_the_ring_does_not_know() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let stranger = journal.append(record("x"), &key(42), &ring(), &Ed25519Verifier);
    let Err(e @ RailError::NotInRoster { .. }) = stranger else {
        panic!("the door authored an op nobody in the ring can read");
    };
    // Typed, so a renderer can word it (`routes_rail::not_in_roster_refusal`); the Display names the register's fix, an
    // `Admit`.
    let why = e.to_string();
    assert!(why.contains("admit"), "the refusal must name the fix: {why}");
    assert_eq!(journal.read().unwrap().0.len(), 0, "nothing was written");

    // A member writes fine.
    assert!(journal.append(record("x"), &key(1), &ring(), &Ed25519Verifier).is_ok());
}

/// The rail no longer judges what an act means, the trade the opaque payload buys: an app's refusals are its own
/// validator's, at door and reducer.
#[test]
fn the_door_has_no_opinion_about_what_an_act_says() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let nonsense = RailAct::Record {
        payload: Payload::new(serde_json::json!({
            "kind": "expense",
            "amount_cents": -1,
            "participants": [],
        }))
        .unwrap(),
    };
    assert!(journal.append(nonsense, &key(1), &ring(), &Ed25519Verifier).is_ok());
}

/// A payload with no canonical form never becomes a journal line; from a peer it reads as a malformed line, not a
/// mysterious bad signature.
#[test]
fn a_payload_with_no_canonical_form_is_a_malformed_line() {
    let (_dir, journal) = whole_then(concat!(
        r#"{"id":"ring-abc","v":1,"ts_unix":1,"actor":"aa","seq":0,"sig":"x","op":"record","payload":{"amount":3.5}}"#,
        "\n"
    ));
    let r = ring();

    let f = journal.admission(&r).unwrap();
    assert_eq!(applied(&f), vec!["whole"]);
    assert!(
        f.gaps()
            .iter()
            .any(|g| matches!(g, RailGap::MalformedLine { line: 2, .. })),
        "{:?}",
        f.gaps()
    );
}

/// A seq-0 line `k` signs whose `Admit` names `joining` as raw `person`, as a hand could write it; id and signature
/// valid, only the name wrong.
fn admit_line(k: &SigningKey, joining: &SigningKey, person: &str) -> String {
    let held = signed(
        k,
        1,
        0,
        RailAct::Admit {
            person: p("PLACEHOLDER"),
            key: actor_of(joining),
            invite: None,
        },
    );
    let named = serde_json::to_string(person).unwrap();
    let body = body_json(&held.kind.act, None, None, None).replace("\"PLACEHOLDER\"", &named);
    let id = act_id(NS, &held.actor, 0, None, 1, &body);
    serde_json::to_string(&held)
        .unwrap()
        .replace("\"PLACEHOLDER\"", &named)
        .replace(&held.id.to_string(), &id.to_string())
        .replace(&held.kind.sig, &sign_ring_op(k, &id))
}

/// `line` as the whole of `journal`'s file.
fn write_lines(journal: &RingJournal, line: &str) {
    std::fs::create_dir_all(journal.dir()).unwrap();
    std::fs::write(journal.dir().join("ring_oplog.jsonl"), format!("{line}\n")).unwrap();
}

/// **A person's name parses, or the line is a gap** (u2-9; #23): empty, 10 KB or escape-code names are `MalformedLine`,
/// no standing, never synced.
#[test]
fn an_admit_naming_no_person_is_a_gap_on_every_copy() {
    let joining = key(5);
    let r = ring();
    for (bad, why) in [
        ("", "cannot be empty"),
        (&*"x".repeat(10 * 1024), "at most 64 bytes"),
        ("\x1b[2J", "control characters"),
        (" bo", "start or end with a space"),
    ] {
        for copy in ["sam", "alex"] {
            let dir = tempfile::tempdir().unwrap();
            let journal = open(dir.path());
            write_lines(&journal, &admit_line(&key(1), &joining, bad));
            let f = journal.admission(&r).unwrap();
            assert!(
                f.gaps().iter().any(|g| matches!(g,
                    RailGap::MalformedLine { line: 1, error } if error.contains(why))),
                "{copy}'s copy, {bad:?}: {:?}",
                f.gaps()
            );
            assert!(
                !f.membership().standing.contains(&actor_of(&joining)),
                "{copy}'s copy, {bad:?}: the key stands"
            );
        }
    }
    // A name that parses, redeemed under alex's link: no bare `Admit` counts
    // (release 2).
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let link = signed(
        &key(1),
        1,
        0,
        svrngs_core::tests_support::invite_of(&key(9), i64::MAX, None),
    );
    let zoe = svrngs_core::tests_support::redeeming(&link, "Zoë Ann", &joining, crate::Device::Computer);
    let zoe = svrngs_core::tests_support::after(&key(1), &link, 2, zoe);
    let lines = [link, zoe].map(|l| serde_json::to_string(&l).unwrap());
    write_lines(&journal, &lines.join("\n"));
    let f = journal.admission(&r).unwrap();
    assert!(f.gaps().is_empty(), "{:?}", f.gaps());
    let m = f.membership();
    assert!(m.standing.contains(&actor_of(&joining)));
    assert_eq!(m.person_of(&actor_of(&joining)).map(|(_, n)| n), Some(&p("Zoë Ann")));
}

/// **Held means the act, not the id a line claims** (U2; DESIGN §6): a line claiming a held id with other content
/// lands, and cannot block the real act.
#[test]
fn a_line_claiming_a_held_id_is_not_held_and_the_act_it_named_still_lands() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let held = signed(&key(1), 100, 0, record("held"));
    assert!(journal.ingest(&held).unwrap());

    let mut claims_held = signed(&key(2), 101, 0, record("other"));
    claims_held.id = held.id.clone();
    assert!(
        journal.ingest(&claims_held).unwrap(),
        "another act, though its line names one this journal holds"
    );

    let named = signed(&key(3), 102, 0, record("named"));
    let mut claims_named = after(&key(1), &held, 103, record("decoy"));
    claims_named.id = named.id.clone();
    assert_eq!(journal.ingest_all(&[claims_named]).unwrap(), 1);
    assert_eq!(
        journal.ingest_all(&[named]).unwrap(),
        1,
        "the act a line claimed lands when it arrives"
    );

    let f = journal.admission(&ring()).unwrap();
    let mut whats = applied(&f);
    whats.sort();
    assert_eq!(whats, vec!["decoy", "held", "named", "other"]);
    assert!(f.is_complete(), "{:?}", f.gaps());
    assert_eq!(
        f.gaps()
            .iter()
            .filter(|g| matches!(g, RailGap::TamperedId { .. }))
            .count(),
        2,
        "each claim is named: {:?}",
        f.gaps()
    );
}

/// A peer's op is written exactly as signed — not re-signed, not re-numbered —
/// and arriving twice is not an error.
#[test]
fn ingesting_a_peers_op_preserves_it_and_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let peer = signed(&key(2), 100, 0, record("x"));
    assert!(journal.ingest(&peer).unwrap());
    assert!(!journal.ingest(&peer).unwrap(), "second delivery is a no-op");
    let (back, _) = journal.read().unwrap();
    assert_eq!(back, vec![peer]);
    assert_eq!(wire_ops(&journal.admission(&ring()).unwrap()).len(), 1);
}

#[test]
fn a_missing_roster_is_an_empty_ring_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    assert_eq!(journal.roster_file().unwrap(), Roster::default());
    journal.set_roster(&ring()).unwrap();
    assert_eq!(journal.roster_file().unwrap(), ring());
}

// ── the two-node drill ───────────────────────────────────────

/// **Partition, write on both sides, heal, and agree**: the design's reason to exist, on two real journals on disk, not
/// `admit` alone.
#[test]
fn two_partitioned_nodes_converge_on_an_identical_admission() {
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(dir_a.path()), open(dir_b.path()));
    let r = ring();

    // Partitioned: neither node can see the other's write.
    a.append(record("groceries"), &key(1), &r, &Ed25519Verifier).unwrap();
    b.append(record("beer"), &key(2), &r, &Ed25519Verifier).unwrap();
    assert_ne!(
        a.admission(&r).unwrap(),
        b.admission(&r).unwrap(),
        "the fixture must actually be partitioned"
    );

    // Heal, both directions, one exchange each way.
    let for_a = b.ops_missing_from(&a.digest().unwrap()).unwrap();
    let for_b = a.ops_missing_from(&b.digest().unwrap()).unwrap();
    assert_eq!(a.ingest_all(&for_a).unwrap(), 1);
    assert_eq!(b.ingest_all(&for_b).unwrap(), 1);

    let (fa, fb) = (a.admission(&r).unwrap(), b.admission(&r).unwrap());
    assert_eq!(fa, fb, "two nodes, one answer");
    assert!(fa.is_complete(), "{:?}", fa.gaps());
    // Both acts survive in content-derived order (same second, tie broken by actor key); sorted, as the literal order
    // is a property of the fixture keys.
    let mut acts = applied(&fa);
    acts.sort();
    assert_eq!(acts, vec!["beer", "groceries"]);

    // And the exchange is idempotent: running it again moves nothing.
    let again = b.ops_missing_from(&a.digest().unwrap()).unwrap();
    assert!(again.is_empty());
    assert_eq!(a.ingest_all(&for_a).unwrap(), 0);
    assert_eq!(a.admission(&r).unwrap(), fa);
}

/// **A fork must meet**: marks-only digests would agree and exchange nothing; the content commitment makes the branches
/// meet, and both count (DESIGN §6).
#[test]
fn two_forked_nodes_exchange_until_both_hold_the_fork() {
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(dir_a.path()), open(dir_b.path()));
    let r = ring();

    let prefix = run(&key(1), 100, [record("shared-0"), record("shared-1")]);
    let left = after(&key(1), &prefix[1], 102, record("left"));
    let right = after(&key(1), &prefix[1], 102, record("right"));
    let mut a_holds = prefix.clone();
    a_holds.push(left);
    let mut b_holds = prefix.clone();
    b_holds.push(right);
    a.ingest_all(&a_holds).unwrap();
    b.ingest_all(&b_holds).unwrap();

    for round in 0..5 {
        let for_a = b.ops_missing_from(&a.digest().unwrap()).unwrap();
        let for_b = a.ops_missing_from(&b.digest().unwrap()).unwrap();
        if for_a.is_empty() && for_b.is_empty() {
            break;
        }
        assert!(round < 4, "the exchange is not converging");
        a.ingest_all(&for_a).unwrap();
        b.ingest_all(&for_b).unwrap();
    }
    assert_eq!(a.read().unwrap().0.len(), 4, "A holds both branches");
    assert_eq!(b.read().unwrap().0.len(), 4, "B holds both branches");

    let (fa, fb) = (a.admission(&r).unwrap(), b.admission(&r).unwrap());
    assert!(
        fa.gaps().iter().any(|g| matches!(g, RailGap::SequenceFork { .. })),
        "the fork is named, not silently merged: {:?}",
        fa.gaps()
    );
    assert_eq!(fa, fb, "two nodes, one answer");
    assert!(fa.is_complete(), "both branches fold: {:?}", fa.gaps());
    assert_eq!(applied(&fa), vec!["shared-0", "shared-1", "left", "right"]);
}

/// **The termination pin for the window rule**: a fork at a window's last seq converges under a tiny budget, as the
/// window travels as one atomic unit.
#[test]
fn a_forked_window_with_a_tiny_budget_still_converges() {
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(dir_a.path()), open(dir_b.path()));
    let r = ring();

    let mut a_holds = run(&key(1), 100, (0..20).map(|_| record("shared")));
    let mut b_holds = a_holds.clone();
    a_holds.push(after(&key(1), &b_holds[19], 120, record("left")));
    b_holds.push(after(&key(1), &a_holds[19], 120, record("right")));
    a.ingest_all(&a_holds).unwrap();
    b.ingest_all(&b_holds).unwrap();

    // Room for roughly two ops: a split window would never reach seq 20.
    let budget = 400;
    for round in 0..40 {
        let (for_a, more_a) = b.ops_missing_from_within(&a.digest().unwrap(), budget).unwrap();
        let (for_b, more_b) = a.ops_missing_from_within(&b.digest().unwrap(), budget).unwrap();
        if for_a.is_empty() && for_b.is_empty() && !more_a && !more_b {
            break;
        }
        assert!(round < 39, "the exchange is not converging");
        a.ingest_all(&for_a).unwrap();
        b.ingest_all(&for_b).unwrap();
    }
    let (fa, fb) = (a.admission(&r).unwrap(), b.admission(&r).unwrap());
    assert_eq!(a.read().unwrap().0.len(), 22, "A holds both branches");
    assert_eq!(b.read().unwrap().0.len(), 22, "B holds both branches");
    assert!(
        fa.gaps().iter().any(|g| matches!(g, RailGap::SequenceFork { .. })),
        "the fork is named: {:?}",
        fa.gaps()
    );
    assert_eq!(fa, fb);
}

/// **The mutual-removal resolver is deterministic across nodes**: cuts in opposite orders fold one survivor; the fold's
/// own battery is in membership.rs.
#[test]
fn two_nodes_that_receive_the_cuts_in_opposite_orders_agree() {
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(dir_a.path()), open(dir_b.path()));
    let r = ring();

    let alex_cut = signed(
        &key(1),
        100,
        0,
        RailAct::Remove {
            key: actor_of(&key(2)),
            through: Vec::new(),
        },
    );
    let bo_cut = signed(
        &key(2),
        101,
        0,
        RailAct::Remove {
            key: actor_of(&key(1)),
            through: Vec::new(),
        },
    );
    // Same SET, opposite ARRIVAL.
    a.ingest_all(&[alex_cut.clone(), bo_cut.clone()]).unwrap();
    b.ingest_all(&[bo_cut.clone(), alex_cut.clone()]).unwrap();

    let (fa, fb) = (a.admission(&r).unwrap(), b.admission(&r).unwrap());
    assert_eq!(fa, fb, "the rail's order picks one — the same one on both nodes");
    let removed = fa
        .gaps()
        .iter()
        .filter(|g| matches!(g, RailGap::Removed { .. }))
        .count();
    assert_eq!(removed, 1, "exactly bo's counter-cut is unstanding: {:?}", fa.gaps());
    assert!(
        wire_ops(&fa).iter().any(|o| o.id == alex_cut.id),
        "alex's cut counted — it sorted first, so bo was already out when theirs arrived"
    );
}

/// **A3's cost, measured once** (ROOT_CAUSE_FIXES): append time vs journal size is a `TIMING` reading; the act's size
/// is asserted. Figures: commit body.
#[test]
fn the_views_cost_is_measured_and_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();

    let mut sizes = Vec::new();
    for &n in &[200usize, 1000, 5000] {
        // Seed without paying the view cost (ingest does not mint views).
        let start = journal.read().unwrap().0.len();
        let ops: Vec<_> = (start..n)
            .map(|seq| signed(&key(1), 1_700_000_000 + seq as i64, seq as u64, record("seed")))
            .collect();
        journal.ingest_all(&ops).unwrap();

        let t = std::time::Instant::now();
        let written = journal
            .append(record("measured"), &key(2), &r, &Ed25519Verifier)
            .unwrap();
        let per_append = t.elapsed();
        let act_bytes = serde_json::to_vec(&written).unwrap().len();
        sizes.push((n, per_append, act_bytes));
        eprintln!("A3 cost: journal {n} ops; the act is {act_bytes} bytes");
        let ceiling = std::time::Duration::from_secs(5);
        timing::timing(&format!("append-at-{n}-ops"), per_append, Some(ceiling));
        assert!(act_bytes < 16 * 1024, "the act itself is {act_bytes} bytes");
    }
    // The shape is the point: cost grows with the journal (one verify per
    // held op per append). Recorded, not asserted — see the commit body.
    assert_eq!(sizes.len(), 3);
}

/// **A peer that dies mid-sync leaves a hole, and the hole is named**: the acts A got are real but a subset, and only
/// the gap says so.
#[test]
fn a_half_delivered_peer_is_a_named_hole_not_a_clean_answer() {
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(dir_a.path()), open(dir_b.path()));
    let r = ring();
    b.append(record("first"), &key(2), &r, &Ed25519Verifier).unwrap();
    b.append(record("second"), &key(2), &r, &Ed25519Verifier).unwrap();

    // Only the SECOND op lands — the connection dropped after one of them.
    let all = b.read().unwrap().0;
    let second = all.iter().find(|o| o.kind.seq == 1).unwrap().clone();
    a.ingest_all(&[second]).unwrap();

    let fa = a.admission(&r).unwrap();
    assert!(!fa.is_complete(), "A must not claim a complete answer");
    assert_eq!(
        fa.gaps(),
        vec![RailGap::SequenceHole {
            actor: actor_of(&key(2)),
            from: 0,
            to: 0,
        }]
    );

    // And the digest asks for the hole rather than claiming the high mark.
    assert!(
        a.digest().unwrap().get(&actor_of(&key(2))).is_none(),
        "A holds nothing contiguous from B, so it must claim nothing"
    );
    let repair = b.ops_missing_from(&a.digest().unwrap()).unwrap();
    assert_eq!(repair.len(), 2, "the hole and everything above it come back");
    a.ingest_all(&repair).unwrap();
    let healed = a.admission(&r).unwrap();
    assert!(healed.is_complete(), "{:?}", healed.gaps());
    assert_eq!(healed, b.admission(&r).unwrap());
}

/// A torn last line — the daemon died between the write and the sync — is a
/// reported gap, not an invisible subtraction.
#[test]
fn a_torn_last_line_is_reported_rather_than_quietly_dropped() {
    let (_dir, journal) = whole_then("{\"id\":\"ring-abc\",\"v\":1,\"ts_un");
    let r = ring();

    let f = journal.admission(&r).unwrap();
    assert_eq!(applied(&f), vec!["whole"], "the whole line still counts");
    assert!(
        f.gaps()
            .iter()
            .any(|g| matches!(g, RailGap::MalformedLine { line: 2, .. })),
        "{:?}",
        f.gaps()
    );
}

// ── a journal pruned by hand ─────────────────────────────────

/// The lines a naive truncation would keep: everything at or above `from`.
fn truncate_by_hand(journal: &RingJournal, from: u64) {
    let path = journal.dir().join("ring_oplog.jsonl");
    let kept: String = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .filter(|l| {
            serde_json::from_str::<Op<SignedOp>>(l)
                .map(|o| o.kind.seq >= from)
                .unwrap_or(true)
        })
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&path, kept).unwrap();
}

/// **A journal missing a prefix says so**: a locally deleted prefix reads as one `SequenceHole` per run (#187), seqs 0
/// to 2 here.
#[test]
fn deleting_a_prefix_makes_holes() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();
    for what in ["one", "two", "three", "after"] {
        journal.append(record(what), &key(1), &r, &Ed25519Verifier).unwrap();
    }
    truncate_by_hand(&journal, 3);

    let f = journal.admission(&r).unwrap();
    assert!(!f.is_complete());
    let hole = RailGap::SequenceHole {
        actor: actor_of(&key(1)),
        from: 0,
        to: 2,
    };
    assert_eq!(f.gaps(), [hole], "the deleted ops, and they never close");
}

/// Cy's signature over a line that claims to be alex's act at `seq`,
/// following `prev`: refused by admission, held on disk.
fn forged_as_alex(seq: u64, prev: &Op<SignedOp>) -> Op<SignedOp> {
    let ts = 100 + seq as i64;
    forged(&key(3), &key(1), ts, seq, Some(prev.id.clone()), record("forged"))
}

/// **The door follows its own act, never a line that claims its key** (U2): naming a forgery as previous would be
/// refused `WrongPrevious` everywhere.
#[test]
fn the_door_names_its_own_act_and_not_a_forgery_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();
    let one = journal.append(record("one"), &key(1), &r, &Ed25519Verifier).unwrap();
    let two = journal.append(record("two"), &key(1), &r, &Ed25519Verifier).unwrap();
    journal.ingest(&forged_as_alex(1, &one)).unwrap();
    let three = journal.append(record("three"), &key(1), &r, &Ed25519Verifier).unwrap();
    assert_eq!(three.kind.seq, 2);
    assert_eq!(three.kind.prev.as_ref(), Some(&two.id), "not the forgery");
    let f = journal.admission(&r).unwrap();
    assert!(matches!(f.gaps(), [RailGap::BadSignature { .. }]), "{:?}", f.gaps());
    assert_eq!(applied(&f), vec!["one", "two", "three"]);
}

/// **A forged line above a member's newest act never moves their next seq** (DESIGN §6; #16): alex's next is seq 1; the
/// one gap is the forgery.
#[test]
fn a_forged_line_above_a_members_newest_never_moves_their_next_seq() {
    let dir = tempfile::tempdir().unwrap();
    let journal = open(dir.path());
    let r = ring();
    let one = journal.append(record("one"), &key(1), &r, &Ed25519Verifier).unwrap();
    journal.ingest(&forged_as_alex(5, &one)).unwrap();
    let two = journal.append(record("two"), &key(1), &r, &Ed25519Verifier).unwrap();
    assert_eq!(two.kind.seq, 1, "the forgery moved nothing");
    assert_eq!(two.kind.prev.as_ref(), Some(&one.id));
    let f = journal.admission(&r).unwrap();
    assert!(matches!(f.gaps(), [RailGap::BadSignature { .. }]), "{:?}", f.gaps());
    assert_eq!(applied(&f), vec!["one", "two"]);
}

// ── an op never changes a roster ─────────────────────────────

/// **A peer's act naming a stranger's key arrives, is readable, and moves nothing** (`ra-roster-stays-independent`):
/// asserted on roster.json's bytes.
#[test]
fn a_peers_act_naming_a_key_arrives_readable_and_changes_no_roster_row() {
    let (mine, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (open(mine.path()), open(theirs.path()));
    let r = ring();
    // My roster, on disk, as `svrn ring roster add` would have left it.
    a.set_roster(&r).unwrap();
    let before = std::fs::read(a.roster_path()).unwrap();

    // bo — a member I already claim — writes an act naming a key nobody claims.
    let stranger = actor_of(&key(9));
    let says = Payload::new(serde_json::json!({
        "kind": "thing",
        "person": "dee",
        "key": stranger,
    }))
    .unwrap();
    let act = RailAct::Record { payload: says.clone() };
    let written = b.append(act, &key(2), &r, &Ed25519Verifier).unwrap();

    // Ring-sync, the way a peer delivers: digest out, missing ops back in.
    let for_me = b.ops_missing_from(&a.digest().unwrap()).unwrap();
    assert_eq!(a.ingest_all(&for_me).unwrap(), 1, "the op must actually arrive");

    // ── nothing moved ──
    assert_eq!(
        std::fs::read(a.roster_path()).unwrap(),
        before,
        "an arriving op rewrote {}",
        a.roster_path().display()
    );
    let on_disk = a.roster_file().unwrap();
    assert_eq!(on_disk, r, "and the roster it parses to is the one I wrote");
    assert!(
        !on_disk.members.contains_key(&Person::parse("dee").unwrap()),
        "dee is named, not admitted"
    );
    assert!(on_disk.members.values().flatten().all(|k| *k != stranger));

    // ── and the act is there to read ──
    let admission = a.admission(&r).unwrap();
    assert!(admission.is_complete(), "{:?}", admission.gaps());
    let ops = wire_ops(&admission);
    let op = ops
        .iter()
        .find(|o| o.id == written.id)
        .expect("the act is admitted — it was signed by a member");
    assert_eq!(op.person, Person::parse("bo").unwrap(), "and it says who wrote it");
    assert_eq!(op.payload.as_ref(), Some(&says), "readable, as it was written");
}

/// **A forged copy that lands first does not shadow the act** (#189): same id, bad signature; every copy, in any order,
/// still applies `x`.
#[test]
fn a_forged_copy_first_does_not_shadow_the_act() {
    let x = signed(&key(1), 100, 0, record("x"));
    let mut bad = x.clone();
    let first = if bad.kind.sig.starts_with('0') { "1" } else { "0" };
    bad.kind.sig.replace_range(0..1, first);
    let r = ring();
    let orders: [&[&[Op<SignedOp>]]; 4] = [
        &[&[bad.clone()], &[x.clone()]],
        &[&[x.clone()], &[bad.clone()]],
        &[&[bad.clone(), x.clone()]],
        &[&[x.clone(), bad.clone()]],
    ];
    for batches in orders {
        let dir = tempfile::tempdir().unwrap();
        let journal = open(dir.path());
        for batch in batches {
            journal.ingest_all(batch).unwrap();
        }
        let f = journal.admission(&r).unwrap();
        assert_eq!(applied(&f), vec!["x"], "{:?}", f.gaps());
    }
}

/// **An act appended after a torn line is whole** (#191): the torn line stays the reported gap; the next act starts its
/// own line and is applied.
#[test]
fn an_act_after_a_torn_line_is_whole() {
    let (_dir, journal) = whole_then("{\"id\":\"ring-abc\",\"v\":1,\"ts_un");
    let r = ring();
    journal.append(record("after"), &key(1), &r, &Ed25519Verifier).unwrap();

    let f = journal.admission(&r).unwrap();
    assert_eq!(applied(&f), vec!["whole", "after"], "{:?}", f.gaps());
    assert!(f
        .gaps()
        .iter()
        .any(|g| matches!(g, RailGap::MalformedLine { line: 2, .. })));
}
