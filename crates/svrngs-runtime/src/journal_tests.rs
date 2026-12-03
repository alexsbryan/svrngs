// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail/src/journal.rs@e1a43bcd2
use super::*;

impl RingJournal {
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

/// **The fold is made from the lines [`Held`] kept, and is the fold of the
/// file read whole** (svrn-docs `rings/current/INCREMENTAL_FOLD.md` Stage 1):
/// after its own commits, another handle's append, a peer's line synced in,
/// a shorter log renamed over it as a restore would, and a commit after
/// that, the fold the register reads, kept by a commit or made at the read,
/// is `admit` over the file read whole.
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
        assert_eq!(kept, Some(a.admit(&r, &Ed25519Verifier).unwrap()), "{why}");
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

/// **An offer kept for a digest is the offer of the file read whole**
/// (svrn-docs group-scale/RECHECK_TIER1.md §2): asked twice for one digest
/// under the ring's kind of budget, after its own commits, another handle's
/// append, a peer's line synced in and a shorter log renamed over it, every
/// offer is `ops_missing_from_within` over the file read whole then. The
/// second ask in step reads nothing: a line overwritten in place, which only
/// a read sees, leaves its answer the first's (whether a kept offer should
/// see that is not judged here: the digest does not either, break 2.4).
/// Asked with no budget, the answer is whole and nothing is kept, so a
/// budget's cut never answers an unbudgeted ask (`told_cut`).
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
