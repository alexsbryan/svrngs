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

/// **The reason the mark is contiguous.** A node holding 0 and 2 must not
/// claim 2, or the peer answers "nothing above 2" and seq 1 is lost
/// forever while both sides believe they are in sync.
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

/// An actor we have never heard of is absent, and absence asks for
/// everything rather than defaulting to zero (which would ask for
/// everything ABOVE zero and silently skip their first op).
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

/// **An older copy is never sent what it pruned below the floor it claims.**
/// An older build that honoured a seal pruned below it and claims its run
/// from there, `from` its seal's seq (arch-seal). This build keeps every
/// line and claims from zero, and it keeps to the window the older copy
/// claims, or the older copy is sent the pruned prefix every round, to prune
/// it again. And the seal still travels, as an op, to a copy lacking it.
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

/// A line whose signature is `signer`'s while its `actor` field claims
/// somebody else: the shape one hostile journal line takes before anyone
/// verifies it. `act_id` is the same derivation the honest fixtures use,
/// so the id is self-consistent and only the signature gives it away.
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
        v: 1,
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

/// **A forged seal must not retire a member's past.** The floor is a
/// `max` ratchet — one pushed line claiming `actor(1)` at seq 5 makes the
/// digest claim 5 and every peer stop sending seq 3..=5 forever. Before
/// this bar the digest trusted `op.actor` off the wire; the signature is
/// the only field a writer cannot forge for somebody else.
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

/// The same hole one step down the ratchet: a forged record at the next
/// contiguous seq extends the mark, and the real op at that seq is never
/// requested — one silent lost op per pushed line.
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

/// **A forged line inside a window must not read as a fork.** The peer's
/// head folds only authenticated ops ([`DigestFold`]); a mismatch check that
/// folded everything held saw a disagreement no exchange could heal, and
/// resent the actor's whole window every call, forever — two nodes with
/// IDENTICAL holdings, one pushed line between them.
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

/// **A voided seal retires nothing.** `Correct` voids without erasure and
/// the void set is commutative — but the floor was computed before the
/// void set saw the light, so a seal the log itself calls wrong kept
/// suppressing its author's holes. Seq 1 is missing here and must come
/// back precisely because the seal that claimed to retire it is voided.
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

/// **The truncation is visible, and it is the lowest ops that go.** A
/// chunk that quietly dropped the tail would leave the peer with a hole
/// it could never name.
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

/// **A chunk of none would be the spin.** One op larger than the whole
/// budget still goes out alone; the receiver's refusal is the honest
/// failure, and a sender that returned nothing forever is not.
#[test]
fn an_op_bigger_than_the_whole_budget_is_still_sent_alone() {
    let held: Vec<_> = (0..3).map(|s| op(1, s, 100 + s as i64)).collect();
    let (sent, more) = ops_missing_from_within(&held, NS, &Ed25519Verifier, &Digest::default(), 1);
    assert_eq!(sent.len(), 1, "exactly one, never zero");
    assert_eq!(sent[0].kind.seq, 0);
    assert!(more);
}

/// **K9, in the small.** Repeating the chunked selection against a peer
/// that ingests what it is sent converges, and the bound on the number of
/// rounds is the count of ops rather than anything larger: every non-empty
/// chunk starts at an op the peer provably lacks, so every round moves the
/// peer's mark.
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

/// Journals of every shape the digest turns on — holes, forks, seals,
/// corrections (of seals too) and forged lines, among four actors — from a
/// fixed xorshift, so a failure names a journal that comes back.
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

/// **A fold caught up from the tail answers what a fold of the whole
/// journal would.** Each journal is folded in pieces, its digest asked
/// between them as a journal asks it between appends, and each answer is
/// the whole-journal digest of what was folded so far; so is its `same`,
/// asked between them too. Watched failing on a fold that did not refold
/// the other actors when a floor moved, and on a hash kept in the fold
/// and answered without settling it.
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

/// **`same` is equal exactly when the verified holdings are**, over pairs
/// of every shape the generated journals make: a journal and itself, its
/// prefix, it with a forged line, the two branches of a fork, it with a
/// verified line above a hole, and a fresh key's seq-1 line held by one
/// side or, reordered and duplicated, by both. And where it is equal, each
/// side's offer for the other's digest carries no verified line the other
/// lacks, so today's exchange between them would append none. Watched
/// failing on a leaf without the view's head (the fork pair is equal), a
/// leaf without the ids above the mark (the hole pair is equal), and the
/// digest's hash with the side test "nothing above a mark" in place of
/// the leaves (the pair both holding the fresh line never agrees).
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

/// **`same`'s encoding, pinned**, for a second build to reproduce: an
/// actor's run, the same key's line spelled in capitals, which verifies
/// and is a second actor in the digest and so a second leaf, never folded
/// onto the first, and a fresh key's line above its hole. Watched failing
/// on the actor decoded before hashing and on the leaf's fields swapped.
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

/// **An equal digest is answered unread exactly when the slow path would
/// send nothing.** For a peer in step (its digest ours), `missing_nothing`
/// and `ops_missing_from_within` agree on every journal; for a peer behind
/// (it holds the first half), `missing_nothing` never claims nothing is
/// missing when something is.
fn fold_of(ops: &[Op<SignedOp>]) -> DigestFold {
    let mut fold = DigestFold::default();
    for (id, op) in authentic(ops, NS, &Ed25519Verifier) {
        fold.add(id, op);
    }
    fold
}

/// `newest` as the product passes it: over the verified lines alone
/// (svrngs-runtime journal.rs `Held::newest`, U7), so for a peer in step
/// the slow path may still send a forged line, which counts for nothing.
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
