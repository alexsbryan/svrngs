// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/sync.rs@e1a43bcd2
use super::*;
use crate::tests_support::{digest, key, marks, ops_missing_from, record, signed, NS};
use crate::{Ed25519Verifier, RailAct};

fn actor(seed: u8) -> String {
    crate::actor_of(&key(seed))
}

fn op(seed: u8, seq: u64, ts: i64) -> Op<SignedOp> {
    signed(&key(seed), ts, seq, record("x"))
}

/// The digest under the shipped verifier — what the bars assert on.
fn digest_of(ops: &[Op<SignedOp>]) -> Digest {
    digest(ops, NS, &Ed25519Verifier)
}

#[test]
fn a_contiguous_run_reports_its_last_seq() {
    let ops = vec![op(1, 0, 10), op(1, 1, 11), op(1, 2, 12)];
    assert_eq!(marks(&digest_of(&ops)), BTreeMap::from([(actor(1), 2)]));
}

/// **The reason the mark is contiguous.** A node holding 0 and 2 must not claim 2, or seq 1 is lost forever while both
/// sides think they are in sync.
#[test]
fn a_hole_lowers_the_mark_so_the_peer_re_sends_across_it() {
    let held = vec![op(1, 0, 10), op(1, 2, 12)];
    assert_eq!(marks(&digest_of(&held)), BTreeMap::from([(actor(1), 0)]));

    let peer_has = vec![op(1, 0, 10), op(1, 1, 11), op(1, 2, 12)];
    let sent = ops_missing_from(&peer_has, NS, &Ed25519Verifier, &digest_of(&held));
    assert_eq!(
        sent.iter().map(|o| o.kind.seq).collect::<Vec<_>>(),
        vec![1, 2],
        "the hole and everything above it come back"
    );
}

/// Missing seq 0 means we cannot make any contiguous claim, so we ask for
/// everything rather than quietly claiming a mark we do not have.
#[test]
fn an_actor_whose_first_op_is_missing_is_absent_from_the_digest() {
    let held = vec![op(1, 3, 13)];
    assert_eq!(digest_of(&held), Digest::default());
    let peer_has = vec![op(1, 0, 10), op(1, 1, 11), op(1, 3, 13)];
    assert_eq!(
        ops_missing_from(&peer_has, NS, &Ed25519Verifier, &digest_of(&held)).len(),
        3
    );
}

/// An unknown actor is absent, and absence asks for everything, not zero (which would ask above zero and silently skip
/// their first op).
#[test]
fn an_unknown_actor_gets_their_whole_history() {
    let peer_has = vec![op(2, 0, 10), op(2, 1, 11)];
    assert_eq!(
        ops_missing_from(&peer_has, NS, &Ed25519Verifier, &Digest::default()).len(),
        2
    );
}

#[test]
fn a_peer_that_is_already_caught_up_is_sent_nothing() {
    let ops = vec![op(1, 0, 10), op(1, 1, 11)];
    assert!(ops_missing_from(&ops, NS, &Ed25519Verifier, &digest_of(&ops)).is_empty());
}

/// Replication is author-blind: a node republishes what it HOLDS, so a
/// housemate who leaves does not take their half of the journal with them.
#[test]
fn a_node_republishes_ops_it_did_not_author() {
    let departed = op(3, 0, 10);
    let held = vec![op(1, 0, 11), departed.clone()];
    let sent = ops_missing_from(&held, NS, &Ed25519Verifier, &digest_of(&[op(1, 0, 11)]));
    assert_eq!(sent, vec![departed], "someone else's op, still republished");
}

/// Two nodes with the same holdings must produce the same bytes, or a
/// captured payload diff means nothing.
// ── a seal, held ─────────────────────────────────────

fn seal(seed: u8, seq: u64, ts: i64) -> Op<SignedOp> {
    signed(&key(seed), ts, seq, RailAct::Seal)
}

/// **An older copy is never sent what it pruned below its claimed floor** (arch-seal), or it is resent and re-prunes
/// every round. The seal still travels.
#[test]
fn an_older_copy_is_never_sent_below_the_floor_it_claims() {
    let retired: Vec<_> = (0..3).map(|s| op(1, s, 100 + s as i64)).collect();
    let pruned = vec![seal(1, 3, 103), op(1, 4, 104)];
    let holds: Vec<_> = retired.iter().chain(&pruned).cloned().collect();
    let ids: Vec<_> = pruned
        .iter()
        .map(|o| (o.kind.seq, crate::derive_id(o, NS).to_string()))
        .collect();
    let older = BTreeMap::from([(actor(1), crate::View::fold_pairs(&actor(1), 3, 4, &ids))]);
    assert!(
        ops_missing_from(&holds, NS, &Ed25519Verifier, &older.into()).is_empty(),
        "the older copy's pruned prefix is not sent to it"
    );
    assert_eq!(
        ops_missing_from(&holds, NS, &Ed25519Verifier, &digest_of(&retired))
            .iter()
            .map(|o| o.kind.seq)
            .collect::<Vec<_>>(),
        vec![3, 4],
        "the seal is an op, and travels as one"
    );
}

// ── authenticity: an unauthenticated line counts for nothing ──

/// A line signed by `signer` whose `actor` claims somebody else: a hostile line before verification; its id is
/// consistent, only the signature betrays it.
fn spoofed(signer: u8, claimed: u8, seq: u64, ts: i64, act: RailAct) -> Op<SignedOp> {
    spelled(signer, &actor(claimed), seq, ts, act)
}

/// A line `signer` signs for an actor spelled `as_actor`: another's key, a
/// forgery; its own in capitals, a line that verifies under a second actor.
fn spelled(signer: u8, as_actor: &str, seq: u64, ts: i64, act: RailAct) -> Op<SignedOp> {
    let body = crate::body_json(&act, None, None, None);
    let id = crate::act_id(crate::tests_support::NS, as_actor, seq, None, ts, &body);
    let sig = crate::sign_ring_op(&key(signer), &id);
    Op {
        id,
        ts_unix: ts,
        actor: as_actor.to_string(),
        kind: SignedOp {
            seq,
            prev: None,
            sig,
            act,
            on_behalf_of: None,
            view: None,
            grant: None,
        },
    }
}

/// **A forged seal must not retire a member's past**: one line claiming another's seq 5 would raise the floor forever.
/// Only signatures can't be forged.
#[test]
fn a_forged_seal_does_not_raise_the_floor() {
    let held = vec![
        op(1, 0, 10),
        op(1, 1, 11),
        op(1, 2, 12),
        spoofed(9, 1, 5, 15, RailAct::Seal),
    ];
    assert_eq!(
        marks(&digest_of(&held)),
        BTreeMap::from([(actor(1), 2)]),
        "the forged seal retires nothing and the mark stops at what is real"
    );
    let peer_has: Vec<_> = (0..=5).map(|s| op(1, s, 10 + s as i64)).collect();
    assert_eq!(
        ops_missing_from(&peer_has, NS, &Ed25519Verifier, &digest_of(&held))
            .iter()
            .map(|o| o.kind.seq)
            .collect::<Vec<_>>(),
        vec![3, 4, 5],
        "the real ops the forgery tried to retire still come back"
    );
}

/// One step down the ratchet: a forged record at the next contiguous seq would extend the mark, and the real op there
/// would never be requested.
#[test]
fn a_forged_record_does_not_extend_the_mark() {
    let held = vec![
        op(1, 0, 10),
        op(1, 1, 11),
        op(1, 2, 12),
        spoofed(9, 1, 3, 13, record("evil")),
    ];
    assert_eq!(marks(&digest_of(&held)), BTreeMap::from([(actor(1), 2)]));
}

/// **A forged line in a window must not read as a fork**: folding unauthenticated ops made identical holdings disagree
/// and resend the window forever.
#[test]
fn identical_holdings_with_a_forged_line_in_the_window_send_nothing() {
    let held = vec![
        op(1, 0, 10),
        spoofed(9, 1, 1, 11, record("evil")),
        op(1, 1, 11),
        op(1, 2, 12),
    ];
    assert!(
        ops_missing_from(&held, NS, &Ed25519Verifier, &digest_of(&held)).is_empty(),
        "same holdings, nothing to send"
    );
    let forked = vec![op(1, 0, 10), op(1, 1, 11), op(1, 1, 99), op(1, 2, 12)];
    assert_eq!(
        ops_missing_from(&forked, NS, &Ed25519Verifier, &digest_of(&held)).len(),
        4,
        "the control: a REAL fork in the same window still travels as the unit"
    );
}

/// **A voided seal retires nothing**: the floor was computed before voids, so a voided seal kept hiding its author's
/// holes. Seq 1 must come back.
#[test]
fn a_voided_seal_retires_nothing() {
    let seal = seal(1, 2, 102);
    let held = vec![
        op(1, 0, 10),
        seal.clone(),
        signed(
            &key(1),
            103,
            3,
            RailAct::Correct {
                corrects: seal.id.clone(),
                replacement: None,
            },
        ),
    ];
    assert_eq!(
        marks(&digest_of(&held)),
        BTreeMap::from([(actor(1), 0)]),
        "no floor, and the hole at seq 1 lowers the mark"
    );
}

#[test]
fn the_payload_order_is_content_derived_not_arrival_order() {
    let a = vec![op(1, 0, 10), op(2, 0, 11), op(1, 1, 12)];
    let b = vec![op(1, 1, 12), op(1, 0, 10), op(2, 0, 11)];
    assert_eq!(
        ops_missing_from(&a, NS, &Ed25519Verifier, &Digest::default()),
        ops_missing_from(&b, NS, &Ed25519Verifier, &Digest::default())
    );
}

// ── the byte budget ──────────────────────────────────

fn wire_bytes(ops: &[Op<SignedOp>]) -> usize {
    serde_json::to_vec(ops).unwrap().len()
}

/// The unbudgeted form is the budgeted one with a budget that cannot
/// bind — one selection rule, not two (ARCH §10.6).
#[test]
fn the_unbudgeted_form_is_the_budgeted_one_with_no_budget() {
    let held: Vec<_> = (0..20).map(|s| op(1, s, 100 + s as i64)).collect();
    let (all, more) =
        ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), NO_BUDGET);
    assert_eq!(
        all,
        ops_missing_from(&held, NS, &Ed25519Verifier, &Digest::default())
    );
    assert!(!more, "a budget that cannot bind never truncates");
}

/// A budget larger than the whole selection changes nothing and says so.
#[test]
fn a_budget_nothing_reaches_sends_everything_and_reports_no_more() {
    let held: Vec<_> = (0..20).map(|s| op(1, s, 100 + s as i64)).collect();
    let whole = wire_bytes(&held);
    let (sent, more) =
        ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), whole * 2);
    assert_eq!(sent.len(), 20);
    assert!(!more);
}

/// **The truncation is visible, and the lowest ops go first.** A chunk that quietly dropped the tail would leave the
/// peer an unnameable hole.
#[test]
fn a_budget_that_binds_sends_the_lowest_ops_and_reports_more() {
    let held: Vec<_> = (0..20).map(|s| op(1, s, 100 + s as i64)).collect();
    let five = wire_bytes(&held[..5]);
    let (sent, more) =
        ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), five);
    assert!(more, "the budget cut it short and must say so");
    assert!(
        (1..20).contains(&sent.len()),
        "a budget of five ops' bytes sent {} of 20",
        sent.len()
    );
    assert_eq!(
        sent.iter().map(|o| o.kind.seq).collect::<Vec<_>>(),
        (0..sent.len() as u64).collect::<Vec<_>>(),
        "the chunk is the contiguous LOW end, so the peer's mark advances"
    );
    assert!(
        wire_bytes(&sent) <= five,
        "the chunk must fit the budget it was given"
    );
}

/// **A chunk of none would be the spin.** An op bigger than the budget still goes alone; the receiver's refusal is the
/// honest failure.
#[test]
fn an_op_bigger_than_the_whole_budget_is_still_sent_alone() {
    let held: Vec<_> = (0..3).map(|s| op(1, s, 100 + s as i64)).collect();
    let (sent, more) = ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), 1);
    assert_eq!(sent.len(), 1, "exactly one, never zero");
    assert_eq!(sent[0].kind.seq, 0);
    assert!(more);
}

/// **K9, in the small.** Chunked selection against an ingesting peer converges within the op count: every non-empty
/// chunk moves the peer's mark.
#[test]
fn repeating_a_budgeted_chunk_converges_and_every_round_moves_the_mark() {
    let held: Vec<_> = (0..40).map(|s| op(1, s, 100 + s as i64)).collect();
    let budget = wire_bytes(&held[..3]);
    let mut peer: Vec<Op<SignedOp>> = Vec::new();
    let mut rounds = 0;
    loop {
        let (chunk, more) =
            ops_missing_from_within(&held, NS, &Ed25519Verifier, &digest_of(&peer), budget);
        if chunk.is_empty() {
            assert!(!more, "nothing to send cannot also mean more remains");
            break;
        }
        let before = digest_of(&peer);
        peer.extend(chunk);
        assert_ne!(
            digest_of(&peer),
            before,
            "round {rounds} sent a chunk that moved nothing — this is the spin"
        );
        rounds += 1;
        assert!(rounds <= 40, "a 40-op journal must not need 40+ rounds");
    }
    assert_eq!(peer.len(), 40, "converged, in {rounds} rounds");
    assert_eq!(digest_of(&peer), digest_of(&held), "two nodes, one claim");
    assert!(rounds > 1, "the control: this budget really did chunk");
}

// ── the kept fold ────────────────────────────────────

/// Journals of every shape the digest turns on (holes, forks, seals, corrections, forged lines; four actors) from a
/// fixed xorshift, so a failure repeats.
fn journals() -> impl Iterator<Item = Vec<Op<SignedOp>>> {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut rnd = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    (0..400).map(move |_| {
        let mut ops: Vec<Op<SignedOp>> = Vec::new();
        for _ in 0..rnd(24) {
            let a = rnd(4) as u8 + 1;
            let (seq, ts) = (rnd(8), 100 + rnd(5) as i64);
            let o = match rnd(10) {
                0 => seal(a, seq, ts),
                1 if !ops.is_empty() => {
                    let corrects = crate::derive_id(&ops[rnd(ops.len() as u64) as usize], NS);
                    signed(
                        &key(a),
                        ts,
                        seq,
                        RailAct::Correct {
                            corrects,
                            replacement: None,
                        },
                    )
                }
                2 => spoofed(a % 4 + 1, a, seq, ts, record("f")),
                3 => spoofed(a % 4 + 1, a, seq, ts, RailAct::Seal),
                _ => signed(
                    &key(a),
                    ts,
                    seq,
                    record(if rnd(2) == 0 { "x" } else { "y" }),
                ),
            };
            ops.push(o);
        }
        ops
    })
}

/// **A fold caught up from the tail answers as a whole-journal fold**, digest and `same` alike. Watched failing on
/// unrefolded actors, an unsettled hash.
#[test]
fn a_digest_folded_in_pieces_is_the_whole_journals() {
    for ops in journals() {
        let mut fold = DigestFold::default();
        let mut at = 0;
        while at < ops.len() {
            let to = (at + 1 + (at * 7 + ops.len()) % 5).min(ops.len());
            for (id, op) in authentic(&ops[at..to], NS, &Ed25519Verifier) {
                fold.add(id, op);
            }
            let whole = || fold_of(&ops[..to]);
            assert_eq!(fold.same(), whole().same(), "{:#?}", &ops[..to]);
            assert_eq!(fold.digest(), digest_of(&ops[..to]), "{:#?}", &ops[..to]);
            at = to;
        }
    }
}

/// The derived ids of the lines that verify: what a copy holds that counts.
fn verified(ops: &[Op<SignedOp>]) -> BTreeSet<OpId> {
    authentic(ops, NS, &Ed25519Verifier)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

/// **`same` is equal exactly when verified holdings are**, over every generated pair; then neither offer carries a line
/// the other lacks. Three plants.
#[test]
fn same_is_equal_exactly_when_the_verified_holdings_are() {
    let (mut equal, mut apart) = (0, 0);
    let fresh = signed(&key(9), 105, 1, record("t"));
    let branch = |what: &str| signed(&key(1), 106, 0, record(what));
    for ops in journals() {
        let with = |more: &[Op<SignedOp>]| [&ops[..], more].concat();
        let mut shuffled = with(&[
            fresh.clone(),
            ops.first().cloned().unwrap_or_else(|| fresh.clone()),
        ]);
        shuffled.reverse();
        let pairs = [
            (ops.clone(), ops.clone()),
            (ops.clone(), ops[..ops.len() / 2].to_vec()),
            (ops.clone(), with(&[spoofed(2, 1, 1, 107, record("f"))])),
            (with(&[branch("p")]), with(&[branch("q")])),
            (with(&[signed(&key(2), 108, 20, record("h"))]), ops.clone()),
            (with(&[fresh.clone()]), shuffled),
            (with(&[fresh.clone()]), ops.clone()),
        ];
        for (a, b) in pairs {
            let agree = fold_of(&a).same() == fold_of(&b).same();
            assert_eq!(agree, verified(&a) == verified(&b), "{a:#?}\n{b:#?}");
            if !agree {
                apart += 1;
                continue;
            }
            equal += 1;
            for (from, to) in [(&a, &b), (&b, &a)] {
                let sent =
                    ops_missing_from_within(from, NS, &Ed25519Verifier, &digest_of(to), NO_BUDGET)
                        .0;
                assert!(
                    verified(&sent).is_subset(&verified(to)),
                    "{from:#?}\n{to:#?}"
                );
            }
        }
    }
    assert!(
        equal > 100 && apart > 100,
        "both outcomes exercised: {equal} equal, {apart} apart"
    );
}

/// **`same`'s encoding, pinned** for a second build: a key spelled in capitals is a second actor and leaf. Watched
/// failing: decode first, swapped fields.
#[test]
fn same_is_pinned_and_hashes_each_actor_as_the_digest_keys_it() {
    let capitals = actor(1).to_uppercase();
    let ops = [
        op(1, 0, 10),
        op(1, 1, 11),
        spelled(1, &capitals, 0, 12, record("x")),
        signed(&key(2), 13, 3, record("x")),
    ];
    let mut fold = fold_of(&ops);
    assert_eq!(marks(&fold.digest()).len(), 2, "two spellings, two actors");
    let lower = fold_of(&ops[..2]).same();
    assert_ne!(
        fold_of(&[&ops[..2], &ops[3..]].concat()).same(),
        fold.same(),
        "the capitals' leaf counts"
    );
    assert_ne!(lower, fold.same());
    assert_eq!(
        serde_json::to_string(&fold.same()).unwrap(),
        "\"de366cd55aa751853513d799e2a95c78d325f8ba29609016b40d0fd8091d77c0\"",
        "the wire form: 64 lowercase hex"
    );
    let read: Same = serde_json::from_str(&serde_json::to_string(&fold.same()).unwrap()).unwrap();
    assert_eq!(read, fold.same(), "read back off the wire");
}

/// **An equal digest is answered unread exactly when the slow path sends nothing**; for a peer behind,
/// `missing_nothing` never claims nothing is missing.
fn fold_of(ops: &[Op<SignedOp>]) -> DigestFold {
    let mut fold = DigestFold::default();
    for (id, op) in authentic(ops, NS, &Ed25519Verifier) {
        fold.add(id, op);
    }
    fold
}

/// `newest` as the product passes it, over verified lines only (`Held::newest`, U7): the slow path may still send a
/// forged line, which counts as nothing.
#[test]
fn missing_nothing_agrees_with_the_slow_path() {
    let (mut unread, mut slow) = (0, 0);
    for ops in journals() {
        let ours = digest_of(&ops);
        let mut newest: BTreeMap<&str, u64> = BTreeMap::new();
        for (_, op) in authentic(&ops, NS, &Ed25519Verifier) {
            let n = newest.entry(op.actor.as_str()).or_default();
            *n = (*n).max(op.kind.seq);
        }
        let newest = || newest.iter().map(|(a, n)| (*a, *n));
        let behind = digest_of(&ops[..ops.len() / 2]);
        for theirs in [&ours, &behind] {
            let sent = ops_missing_from_within(&ops, NS, &Ed25519Verifier, theirs, NO_BUDGET).0;
            let judged = fold_of(&ops).missing_nothing(theirs, newest());
            if theirs == &ours {
                assert_eq!(judged, verified(&sent).is_empty(), "{ops:#?}");
                if judged {
                    unread += 1
                } else {
                    slow += 1
                }
            } else {
                assert!(!judged || sent.is_empty(), "{ops:#?}");
            }
        }
    }
    assert!(
        unread > 20 && slow > 20,
        "both answers exercised: {unread} unread, {slow} slow"
    );
}

/// One writer's backlog never keeps another's lines out of an offer (DESIGN §6). Plant: the key-order fill.
#[test]
fn a_hot_writer_with_a_backlog_never_keeps_the_others_out_of_an_offer() {
    let mut writers: Vec<u8> = (1..=4).collect();
    writers.sort_by_key(|seed| actor(*seed));
    let (hot, rest) = (writers[0], &writers[1..]);
    let mut held: Vec<_> = (0..1_000).map(|s| op(hot, s, 100 + s as i64)).collect();
    held.extend(
        rest.iter()
            .flat_map(|w| (0..3).map(|s| op(*w, s, 100 + s as i64))),
    );
    let budget = wire_bytes(&held[..40]);
    let (sent, more) =
        ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), budget);
    assert!(more, "control: the backlog did not fit");
    for w in rest {
        let theirs: Vec<u64> = sent
            .iter()
            .filter(|o| o.actor == actor(*w))
            .map(|o| o.kind.seq)
            .collect();
        assert_eq!(theirs, [0, 1, 2], "writer {w} offered whole, in seq order");
    }
    let hot_seqs: Vec<u64> = sent
        .iter()
        .filter(|o| o.actor == actor(hot))
        .map(|o| o.kind.seq)
        .collect();
    assert_eq!(
        hot_seqs,
        (0..hot_seqs.len() as u64).collect::<Vec<_>>(),
        "the hot writer's lowest seqs"
    );
    assert!(
        hot_seqs.len() > 9,
        "the share the others left goes to it: {}",
        hot_seqs.len()
    );
}

/// A fold fed lines one at a time, in any order, its views extended where they can be, equals a fold fed them at once.
#[test]
fn a_view_extended_line_by_line_is_the_view_of_the_lines_held() {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut draw = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let (mut adds, mut extended) = (0, 0);
    for round in 0..40 {
        let mut lines = Vec::new();
        for k in 1..=3u8 {
            for seq in 0..1 + draw(12) {
                lines.push(op(k, seq, seq as i64));
                if draw(8) == 0 {
                    lines.push(signed(&key(k), 1_000 + seq as i64, seq, record("beside")));
                }
            }
        }
        if round % 2 == 1 {
            for i in (1..lines.len()).rev() {
                lines.swap(i, draw(i as u64 + 1) as usize);
            }
        }
        let (mut kept, mut held) = (DigestFold::default(), Vec::new());
        for line in lines {
            kept.add(crate::derive_id(&line, NS), &line);
            adds += 1;
            extended += usize::from(kept.stale.is_empty());
            held.push(line);
            let mut whole = DigestFold::default();
            for l in &held {
                whole.add(crate::derive_id(l, NS), l);
            }
            assert_eq!(
                (kept.digest(), kept.same()),
                (whole.digest(), whole.same()),
                "round {round}"
            );
        }
    }
    assert!(
        extended * 3 > adds,
        "{extended} of {adds} adds extended a view"
    );
}
