// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail/src/journal.rs@e1a43bcd2
use super::*;

impl RingJournal {
    /// Every op on disk, plus the lines that could not be read: the file
    /// read whole, which a test holds the journal's kept values to.
    pub fn read(&self) -> Result<(Vec<Op<SignedOp>>, Vec<SkippedLine>), RailError> {
        self.log().oplog.read_all_with_skips().map_err(io)
    }

    /// A test's fixture, written through [`commit`](svrngs_core::commit) like
    /// every other act: never compiled outside tests.
    pub fn append(
        &self,
        act: RailAct,
        signer: &SigningKey,
        roster: &Roster,
        _verifier: &dyn RingVerifier,
    ) -> Result<Op<SignedOp>, RailError> {
        let fixture = svrngs_core::tests_support::Fixture { act };
        let author = svrngs_core::Author {
            signer,
            roster,
            namespace: &self.namespace,
            now: now_unix(&self.namespace)?,
            data_an_hour: svrngs_core::DATA_AN_HOUR,
        };
        match svrngs_core::commit(self, &fixture, &author)? {
            Ok(recorded) => Ok(recorded.lines()[0].clone()),
            Err(_) => Err(RailError::NotInRoster {
                actor: actor_of(signer),
                namespace: self.namespace.clone(),
            }),
        }
    }
}

/// **The fold is made from the lines [`Held`] kept, and is the fold of the file read whole** (INCREMENTAL_FOLD.md Stage
/// 1), through appends and restore.
#[test]
fn the_fold_of_the_kept_lines_is_the_fold_of_the_file_read_whole() {
    use crate::tests::Doors;
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (
        RingJournal::open(dir.path(), NS).unwrap(),
        RingJournal::open(dir.path(), NS).unwrap(),
    );
    let r = ring();
    let same = |why: &str| {
        a.folded(&r).unwrap();
        let kept = a.log().held.derived.kept.clone().map(|(_, fold)| fold);
        assert_eq!(kept.as_deref(), Some(&read_whole(&a, &r)), "{why}");
    };
    for _ in 0..3 {
        a.append(record("x"), &key(1), &r, &Ed25519Verifier).unwrap();
    }
    same("its own commits");
    b.append(record("y"), &key(2), &r, &Ed25519Verifier).unwrap();
    same("another handle's append, from the tail");
    assert!(a.ingest(&signed(&key(3), 9, 0, record("from a peer"))).unwrap());
    same("a peer's line synced in");
    let first = a.read().unwrap().0.remove(0);
    crate::oplog::Oplog::<SignedOp>::new(a.dir().to_path_buf())
        .replace_all(&[first])
        .unwrap();
    same("a shorter log renamed over it, as a restore would");
    a.append(record("z"), &key(1), &r, &Ed25519Verifier).unwrap();
    same("a commit after the restore");
}

/// `admit` over the file read whole, its skipped lines carried: what every
/// fold the journal keeps must equal.
fn read_whole(journal: &RingJournal, seed: &Roster) -> Admission {
    let (ops, skipped) = journal.read().unwrap();
    admit(
        &ActSet::of(&ops),
        &skipped,
        seed,
        svrngs_core::tests_support::NS,
        &Ed25519Verifier,
    )
}

/// **The admission is the kept fold of every line held, gaps and line numbers included, and the fold of the file read
/// whole** (RECHECK_TIER1.md §4).
#[test]
fn the_kept_admission_is_the_fold_of_the_file_read_whole_gaps_included() {
    use std::io::Write;
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (
        RingJournal::open(dir.path(), NS).unwrap(),
        RingJournal::open(dir.path(), NS).unwrap(),
    );
    let r = ring();
    let path = a.dir().join("ring_oplog.jsonl");
    let raw = |text: &str| {
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    };
    let same = |seed: &Roster, why: &str| {
        let whole = read_whole(&a, seed);
        assert!(
            !whole.gaps().is_empty() || why == "a restore",
            "the control: {why} has gaps"
        );
        for ask in ["first", "second"] {
            assert_eq!(*a.admission(seed).unwrap(), whole, "{why}, the {ask} ask");
        }
    };
    a.append(record("x"), &key(1), &r, &Ed25519Verifier).unwrap();
    raw("not json at all\n");
    same(&r, "a line no build reads");
    raw("\n\n");
    a.append(record("y"), &key(1), &r, &Ed25519Verifier).unwrap();
    raw("also not json\n");
    same(&r, "a second, numbered across two tails and two blank lines");
    let mut newer = serde_json::to_value(signed(&key(2), 5, 0, record("newer"))).unwrap();
    newer["v"] = 9_999.into();
    raw(&format!("{newer}\n"));
    let mut forged = signed(&key(3), 6, 0, record("forged"));
    forged.actor = actor_of(&key(2));
    raw(&format!("{}\n", serde_json::to_string(&forged).unwrap()));
    same(&r, "a newer build's line and a forged one");
    b.append(record("from b"), &key(2), &r, &Ed25519Verifier).unwrap();
    same(&r, "another handle's append");
    a.append(record("z"), &key(1), &r, &Ed25519Verifier).unwrap();
    same(&r, "the commit's own fold, kept");
    raw(r#"{"id":"ring-"#);
    same(&r, "a torn last line");
    a.append(record("w"), &key(1), &r, &Ed25519Verifier).unwrap();
    same(&r, "a commit that ended the torn line");
    let mut seed = std::collections::BTreeMap::new();
    seed.insert(p("bo"), vec![actor_of(&key(2))]);
    same(&Roster::new(seed), "another seed");
    let first = a.read().unwrap().0.remove(0);
    crate::oplog::Oplog::<SignedOp>::new(a.dir().to_path_buf())
        .replace_all(&[first])
        .unwrap();
    same(&r, "a restore");
    // The second ask answers from the slot, not a fold made again: a marker
    // put there is what it says.
    let marker = admit(&ActSet::of(&[]), &[], &r, NS, &Ed25519Verifier);
    a.log().held.derived.kept = Some((r.clone(), marker.clone().into()));
    assert_eq!(*a.admission(&r).unwrap(), marker, "the second ask folded again");
}

/// **An offer kept for a digest is the offer of the file read whole** (RECHECK_TIER1.md §2); an unbudgeted ask is
/// answered whole, nothing kept.
#[test]
fn an_offer_kept_for_a_digest_is_the_offer_of_the_file_read_whole() {
    use crate::tests::Doors;
    use std::io::{Seek, SeekFrom, Write};
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (
        RingJournal::open(dir.path(), NS).unwrap(),
        RingJournal::open(dir.path(), NS).unwrap(),
    );
    let (r, peer, budget) = (ring(), Digest::default(), 1_000);
    let whole = |budget| {
        let ops = a.read().unwrap().0;
        svrngs_core::ops_missing_from_within(&ops, NS, &Ed25519Verifier, &peer, budget)
    };
    let same = |why: &str| {
        for ask in ["first", "second"] {
            let offer = a.ops_missing_from_within(&peer, budget).unwrap();
            assert_eq!(offer, whole(budget), "{why}, the {ask} ask");
        }
    };
    for _ in 0..3 {
        a.append(record("x"), &key(1), &r, &Ed25519Verifier).unwrap();
    }
    same("its own commits");
    b.append(record("y"), &key(2), &r, &Ed25519Verifier).unwrap();
    same("another handle's append between two asks");
    assert!(a.ingest(&signed(&key(3), 9, 0, record("from a peer"))).unwrap());
    same("a peer's line synced in between two asks");
    let first = a.read().unwrap().0.remove(0);
    crate::oplog::Oplog::<SignedOp>::new(a.dir().to_path_buf())
        .replace_all(&[first])
        .unwrap();
    same("a shorter log renamed over it, as a restore would");

    for _ in 0..4 {
        a.append(record("z"), &key(2), &r, &Ed25519Verifier).unwrap();
    }
    let kept = a.ops_missing_from_within(&peer, budget).unwrap();
    assert!(kept.1, "the control: the journal is past one budget");
    let path = a.dir().join("ring_oplog.jsonl");
    // The line of the first act the kept answer sends, overwritten.
    let raw = std::fs::read_to_string(&path).unwrap();
    let at = raw.find(&serde_json::to_string(&kept.0[0].id).unwrap()).unwrap();
    let start = raw[..at].rfind('\n').map_or(0, |i| i + 1);
    let len = raw[start..].find('\n').unwrap();
    let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.seek(SeekFrom::Start(start as u64)).unwrap();
    f.write_all("#".repeat(len).as_bytes()).unwrap();
    drop(f);
    assert_eq!(
        a.ops_missing_from_within(&peer, budget).unwrap(),
        kept,
        "the second ask for the digest read the log again"
    );
    a.append(record("w"), &key(1), &r, &Ed25519Verifier).unwrap();
    assert!(a.ops_missing_from_within(&peer, budget).unwrap().1);
    let unbudgeted = a.ops_missing_from_within(&peer, NO_BUDGET).unwrap();
    assert_eq!(
        unbudgeted,
        whole(NO_BUDGET),
        "one budget's cut answered an unbudgeted ask"
    );
    a.append(record("v"), &key(1), &r, &Ed25519Verifier).unwrap();
    a.ops_missing_from_within(&peer, NO_BUDGET).unwrap();
    assert!(a.log().held.derived.offer.is_none(), "an unbudgeted answer is kept");
}

/// A line the log holds twice paces its writer once, as the fold holds it once (DESIGN §6). Plant: `Recent` counting
/// every line read.
#[test]
fn a_line_held_twice_paces_its_writer_once() {
    use std::io::Write;
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let journal = RingJournal::open(dir.path(), NS).unwrap();
    let line = signed(&key(2), 1_000, 0, record("once"));
    assert_eq!(journal.ingest_all(std::slice::from_ref(&line)).unwrap(), 1);
    let path = journal.dir().join("ring_oplog.jsonl");
    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", serde_json::to_string(&line).unwrap()).unwrap();
    let actor = actor_of(&key(2));
    let two = journal.read().unwrap().0.iter().filter(|o| o.id == line.id).count();
    assert_eq!(two, 2, "control: the log holds the line twice");
    assert_eq!(
        journal.paced(&actor, 1_000, 2).unwrap(),
        None,
        "one line of two an hour"
    );
}

/// At the point a phone spends the last slot even a second handle must wait. No sleep or scheduler race.
#[test]
fn a_carried_line_is_decided_inside_the_only_writer() {
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let rail = RingRail::new(dir.path(), Arc::new(key(1)));
    rail.set_seed(NS, &ring()).unwrap();
    let journal = rail.journal(NS).unwrap();
    let first = signed(&key(2), 1000, 0, record("last"));
    let next = signed(&key(3), 1000, 0, record("late"));
    let take = |op: &Op<SignedOp>| {
        rail.carry(NS, op, |read, held| {
            assert!(matches!(
                journal.log.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ));
            if !held && read.membership().counts(&first.id) {
                return Err("spent");
            }
            Ok(())
        })
        .unwrap()
    };
    assert_eq!(take(&first), Ok(true));
    assert_eq!(take(&next), Err("spent"));
    assert_eq!(take(&first), Ok(true));
    assert_eq!(journal.read().unwrap().0, [first]);
    assert_eq!(
        rail.ingest_all(NS, &[next]).unwrap(),
        1,
        "sync never spends a local slot"
    );
    // A previously held, verified ID can still be outside the counted projection.
    let outsider = signed(&key(9), 1000, 0, record("elsewhere"));
    rail.ingest_all(NS, std::slice::from_ref(&outsider)).unwrap();
    let reply = rail
        .carry(NS, &outsider, |_, known| {
            assert!(known);
            Ok::<_, ()>(())
        })
        .unwrap();
    assert_eq!(reply, Ok(false));
    std::fs::write(journal.roster_path(), b"{").unwrap();
    assert!(rail
        .carry(
            NS,
            &signed(&key(1), 1000, 0, record("fault")),
            |_, _| -> Result<(), ()> { panic!("unread") }
        )
        .is_err());
    assert_eq!(journal.read().unwrap().0.len(), 3);
}

#[test]
fn two_groups_check_the_whole_computer_budget_before_either_writes() {
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let bounds = Bounds {
        data_an_hour: 2.try_into().unwrap(),
        ..Bounds::default()
    };
    let rail = RingRail::new(dir.path(), Arc::new(key(1))).bounded(bounds);
    for ns in ["alpha", "beta"] {
        rail.set_seed(ns, &ring()).unwrap();
    }
    let one = || Batch(vec![record("one")]);
    let two = || Batch(vec![record("two"), record("three")]);
    rail.commit_said("beta", &one()).unwrap().unwrap();
    let answer = BTreeMap::from([("beta", two()), ("alpha", one())]);
    assert!(matches!(rail.commit_many(answer), Err(RailError::Paced { .. })));
    assert!(rail.journal("alpha").unwrap().read().unwrap().0.is_empty());
    assert_eq!(rail.journal("beta").unwrap().read().unwrap().0.len(), 1);
    let (send, got) = std::sync::mpsc::channel();
    let journals = ["alpha", "beta"].map(|ns| rail.journal(ns).unwrap());
    rail.on_write(move |ns| {
        assert!(
            journals.iter().all(|j| j.log.try_lock().is_ok()),
            "locks held during notification"
        );
        send.send(ns.to_string()).unwrap();
    });
    let answer = BTreeMap::from([("beta", one()), ("alpha", two())]);
    let done = rail.commit_many(answer).unwrap().unwrap();
    assert_eq!(got.try_iter().collect::<Vec<_>>(), ["alpha", "beta"]);
    assert_eq!(done["alpha"][1].kind.seq, 1);
    for ns in ["alpha", "beta"] {
        assert_eq!(done[ns].last(), rail.journal(ns).unwrap().read().unwrap().0.last());
    }
}

#[test]
fn a_disk_fault_names_the_saved_ids_and_the_uncertain_group() {
    use svrngs_core::tests_support::*;
    struct FailOnAppend(Option<PathBuf>);
    impl Command for FailOnAppend {
        type Refusal = ();
        fn decide(&self, _: &Admission) -> Result<Vec<RailAct>, ()> {
            if let Some(path) = &self.0 {
                std::fs::create_dir(path).unwrap();
            }
            Ok(vec![record("a")])
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let rail = RingRail::new(dir.path(), Arc::new(key(1)));
    for ns in ["one", "two"] {
        rail.set_seed(ns, &ring()).unwrap();
    }
    let (send, got) = std::sync::mpsc::channel();
    rail.on_write(move |ns| send.send(ns.to_string()).unwrap());
    let blocked = rail.group_dir("two").unwrap().join(SignedOp::FILE);
    let commands = BTreeMap::from([("one", FailOnAppend(None)), ("two", FailOnAppend(Some(blocked)))]);
    let fault = rail.commit_many(commands).unwrap_err().to_string();
    assert_eq!(got.try_iter().collect::<Vec<_>>(), ["one"]);
    drop(rail);
    let reopened = RingRail::new(dir.path(), Arc::new(key(1)));
    let saved = reopened.journal("one").unwrap().read().unwrap().0;
    assert_eq!(saved.len(), 1);
    assert!(
        fault.contains(&saved[0].id.to_string()) && fault.contains("two"),
        "{fault}"
    );
}

#[test]
fn opposite_answer_orders_serialize_in_both_journals() {
    use svrngs_core::tests_support::*;
    let dir = tempfile::tempdir().unwrap();
    let rail = RingRail::new(dir.path(), Arc::new(key(1)));
    for ns in ["alpha", "beta"] {
        rail.set_seed(ns, &ring()).unwrap();
    }
    let start = std::sync::Barrier::new(2);
    let write = |order: [&str; 2]| {
        let cmds = order.map(|ns| (ns, Batch(vec![record(order[0])])));
        start.wait();
        let saved = rail.commit_many(cmds.into()).unwrap().unwrap();
        assert_eq!(saved["alpha"][0].kind.seq, saved["beta"][0].kind.seq);
        saved["alpha"][0].kind.seq
    };
    std::thread::scope(|scope| {
        let a = scope.spawn(|| write(["alpha", "beta"]));
        let b = write(["beta", "alpha"]);
        assert_ne!(a.join().unwrap(), b);
    });
}
