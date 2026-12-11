// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/sync.rs@e1a43bcd2
//! Replication by digest: a per-actor contiguous high-water mark, ~600 bytes, not snapshot push. A missing actor asks
//! for all; everyone republishes all.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::op::{Op, OpId};

use crate::{ContentHash, Digest, RingVerifier, SignedOp, View, DIGEST_V};

/// Ops whose signature verifies under their claimed actor, with derived ids: the one reading of what this node honestly
/// holds, shared by both folds.
pub(crate) fn authentic<'a>(
    ops: &'a [Op<SignedOp>],
    namespace: &str,
    verifier: &dyn RingVerifier,
) -> Vec<(OpId, &'a Op<SignedOp>)> {
    ops.iter()
        .map(|op| (crate::derive_id(op, namespace), op))
        .filter(|(id, op)| verifier.verify(&op.actor, id, &op.kind.sig))
        .collect()
}

/// Per-actor verified holdings, folded as acts arrive: the contiguous mark and [`DigestFold::same`] from one fold (ARCH
/// 8). Forged ops count for nothing.
#[derive(Debug, Default)]
pub struct DigestFold {
    runs: BTreeMap<String, BTreeMap<u64, BTreeSet<OpId>>>,
    stale: BTreeSet<String>,
    actors: BTreeMap<String, Actor>,
}

/// One actor's entry: its view (when it holds seq 0) and its leaf, made in one step and inserted as one value, so they
/// can't drift; `stale` refolds both.
#[derive(Debug)]
struct Actor {
    view: Option<View>,
    leaf: ContentHash,
}

impl Actor {
    /// A leaf's start: whether there is a view, then the view.
    fn leaf(view: Option<&View>) -> Vec<u8> {
        let mut leaf = alloc::vec![u8::from(view.is_some())];
        if let Some(v) = view {
            leaf.extend([v.from.to_be_bytes(), v.mark.to_be_bytes()].concat());
            crate::sig::field(&mut leaf, v.head.as_bytes());
        }
        leaf
    }

    /// The view and leaf with `id` at `seq`, as [`View::fold_pairs`] makes them, when the view ends at `seq - 1`.
    fn extend(&mut self, actor: &str, seq: u64, id: &OpId) -> bool {
        let view = self.view.as_mut().filter(|v| v.mark + 1 == seq);
        let Some((view, head)) = view
            .and_then(|v| Some((ContentHash::from_hex(&v.head)?, v)))
            .map(|(h, v)| (v, h))
        else {
            return false;
        };
        view.head = View::step(head, seq, &id.to_string()).to_hex();
        view.mark = seq;
        self.leaf = ContentHash::of(&Self::leaf(Some(view)));
        tracing::debug!(target: "rail:sync", actor, seq, "digest: the actor's view extended by its next line");
        true
    }
}

/// A copy's verified holdings hashed ([`DigestFold::same`]): equal exactly when two copies hold the same verified
/// lines. Made by the fold or read as hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Same(ContentHash);

impl DigestFold {
    /// Fold in one act already verified under its claimed actor, beside the
    /// id its content derives ([`authentic`]'s pairs).
    pub fn add(&mut self, id: OpId, op: &Op<SignedOp>) {
        let (actor, seq) = (&op.actor, op.kind.seq);
        let run = self.runs.entry(actor.clone()).or_default();
        let next = run.last_key_value().map(|(n, _)| n + 1) == Some(seq);
        let at = run.entry(seq).or_default();
        if !at.insert(id.clone()) {
            return;
        }
        let entry = self
            .actors
            .get_mut(actor)
            .filter(|_| next && !self.stale.contains(actor));
        // Next after the actor's newest line: its view extends by it, reading none of the actor's other lines.
        let extended = entry.is_some_and(|a| a.extend(actor, seq, &id));
        if !extended {
            self.stale.insert(actor.clone());
        }
    }

    /// Each stale actor's view and leaf folded again, together.
    fn refold(&mut self) {
        for actor in core::mem::take(&mut self.stale) {
            let seqs = &self.runs[&actor];
            // Absent from the digest when the actor's first act is missing: some ops but not their start means "send me
            // theirs". With no mark, every line is above.
            let mark = (0..).take_while(|n| seqs.contains_key(n)).last();
            let held = seqs
                .iter()
                .flat_map(|(n, ids)| ids.iter().map(move |id| (*n, id)));
            let (run, above): (Vec<_>, Vec<_>) = held.partition(|(n, _)| Some(*n) <= mark);
            let run: Vec<_> = run.into_iter().map(|(n, id)| (n, id.to_string())).collect();
            let view = mark.map(|mark| View::fold_pairs(&actor, 0, mark, &run));
            // Whether there is a view, the view, then each line above it by
            // `(seq, id)`: fixed widths, so no two holdings write one leaf.
            let mut leaf = Actor::leaf(view.as_ref());
            for (n, id) in above {
                leaf.extend([&n.to_be_bytes()[..], id.as_bytes()].concat());
            }
            let leaf = ContentHash::of(&leaf);
            self.actors.insert(actor, Actor { view, leaf });
        }
    }

    /// The digest of everything added.
    pub fn digest(&mut self) -> Digest {
        self.refold();
        let views = (self.actors.iter()).filter_map(|(k, a)| Some((k.clone(), a.view.clone()?)));
        views.collect::<BTreeMap<_, _>>().into()
    }

    /// The hash of the leaves, made per ask, never kept: each verified actor as the digest keys it, with its leaf;
    /// covers lines past holes the digest misses.
    pub fn same(&mut self) -> Same {
        self.refold();
        let count = (self.actors.len() as u64).to_be_bytes();
        let mut all = [crate::sig::SAME_DOMAIN, &DIGEST_V.to_be_bytes(), &count].concat();
        for (actor, a) in &self.actors {
            crate::sig::field(&mut all, actor.as_bytes());
            all.extend(a.leaf.as_bytes());
        }
        Same(ContentHash::of(&all))
    }

    /// Whether [`ops_missing_from_within`] would send `theirs` no verified line, judged without the journal; `newest`
    /// is per actor, verified (THE_CEILING).
    pub fn missing_nothing<'a>(
        &mut self,
        theirs: &Digest,
        newest: impl Iterator<Item = (&'a str, u64)>,
    ) -> bool {
        let ours = self.digest();
        ours == *theirs && { newest }
            .all(|(actor, seq)| ours.get(actor).is_some_and(|v| seq <= v.mark))
    }
}

/// The budget that never binds: [`ops_missing_from_within`] gives the honest total. Named, as the pricing fast path
/// tests for it and skips costing.
pub const NO_BUDGET: usize = usize::MAX;

/// Ops `theirs` lacks, by `(actor, seq)`, up to `budget_bytes` of wire bytes; `more` says it was cut (ARCH §18.3).
/// Windows go whole; repeating ends.
pub fn ops_missing_from_within(
    ops: &[Op<SignedOp>],
    namespace: &str,
    verifier: &dyn RingVerifier,
    theirs: &Digest,
    budget_bytes: usize,
) -> (Vec<Op<SignedOp>>, bool) {
    let cost_of = |op: &Op<SignedOp>, budget_bytes: usize| match serde_json::to_vec(op) {
        // `+ 1` for the comma the enclosing array puts between elements.
        Ok(bytes) => bytes.len() + 1,
        // Unreachable for real ops, but an unpriceable op must not read as free: charge the whole budget so it goes
        // alone, and the receiver judges it.
        Err(_) => budget_bytes,
    };
    // Each op onto `out` while it fits the budget (one always fits an empty `out`); `false` at the first that does not.
    let fill = |ops: Vec<&Op<SignedOp>>, out: &mut Vec<Op<SignedOp>>, spent: &mut usize| {
        for op in ops {
            let cost = cost_of(op, budget_bytes);
            if budget_bytes != NO_BUDGET
                && !out.is_empty()
                && spent.saturating_add(cost) > budget_bytes
            {
                return false;
            }
            *spent = spent.saturating_add(cost);
            out.push(op.clone());
        }
        true
    };

    let trusted = authentic(ops, namespace, verifier);

    // Actors in order, ops by `(seq, id)` with the derived id (U2), so equal holdings give byte-identical bodies and
    // forks order alike everywhere.
    let mut by_actor: BTreeMap<&str, Vec<(OpId, &Op<SignedOp>)>> = BTreeMap::new();
    for op in ops {
        by_actor
            .entry(op.actor.as_str())
            .or_default()
            .push((crate::derive_id(op, namespace), op));
    }
    for held in by_actor.values_mut() {
        held.sort_by(|(a_id, a), (b_id, b)| (a.kind.seq, a_id).cmp(&(b.kind.seq, b_id)));
    }
    let by_actor: BTreeMap<&str, Vec<&Op<SignedOp>>> = by_actor
        .into_iter()
        .map(|(actor, held)| (actor, held.into_iter().map(|(_, op)| op).collect()))
        .collect();

    let mut out: Vec<Op<SignedOp>> = Vec::new();
    let mut spent: usize = 0;
    let mut more = false;
    for (actor, held) in &by_actor {
        let Some(view) = theirs.get(*actor) else {
            // Absent actor: absence asks for everything (module docs) — the
            // first non-fitting op stops the walk and names `more`.
            if !fill(held.clone(), &mut out, &mut spent) {
                return (out, true);
            }
            continue;
        };
        // What is held in the claimed run, and what is above its mark.
        let held_at = |at: &dyn Fn(u64) -> bool| -> Vec<&Op<SignedOp>> {
            held.iter().copied().filter(|op| at(op.kind.seq)).collect()
        };
        let window = held_at(&|seq| seq >= view.from && seq <= view.mark);
        let over = held_at(&|seq| seq > view.mark);
        // Folded over the window's authentic ops, as the peer's head was ([`authentic`]); the unit still carries
        // everything held, author-blind.
        let mismatch = View::of(
            actor,
            view.from,
            view.mark,
            trusted.iter().map(|(id, op)| (id, *op)),
        )
        .head
            != view.head;
        if !mismatch {
            if !fill(over, &mut out, &mut spent) {
                return (out, true);
            }
            continue;
        }
        // The mismatching window is one per-actor unit (the termination argument): the claimed run, then above the
        // mark, all in this call or none.
        let unit: Vec<&Op<SignedOp>> = window.into_iter().chain(over).collect();
        tracing::debug!(
            actor = %crate::actor_prefix(actor),
            from = view.from,
            mark = view.mark,
            ops = unit.len(),
            "rail sync: window_mismatch — the claimed run folds differently here, sending it as one unit"
        );
        if unit.is_empty() {
            continue;
        }
        let cost: usize = unit.iter().map(|op| cost_of(op, budget_bytes)).sum();
        if budget_bytes != NO_BUDGET && !out.is_empty() && spent.saturating_add(cost) > budget_bytes
        {
            more = true;
            continue;
        }
        spent = spent.saturating_add(cost);
        out.extend(unit.into_iter().map(|op| (*op).clone()));
    }
    (out, more)
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
