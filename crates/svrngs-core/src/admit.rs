// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail-core/src/admit.rs@e1a43bcd2
//! [`admit`]: a bag of journal lines into the one order every node applies, plus what is missing; a function of the op
//! set, never of arrival order.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::op::{Op, OpId};
use crate::sig::derive_id;

use crate::payload::Payload;
use crate::{authority::SourceRoots, Person, RailAct, RingVerifier, Roster, SignedOp};

/// Something the rail could not account for: never fatal, always reported, about delivery or authenticity only;
/// `Display` is the one renderer (§10.6).
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    thiserror::Error,
)]
#[serde(tag = "gap", rename_all = "snake_case")]
pub enum RailGap {
    /// A journal line this build could not parse: a torn write, or a payload with no canonical form
    /// ([`SkippedLine::Malformed`](crate::op::SkippedLine)).
    #[error("journal line {line} could not be read")]
    MalformedLine { line: u64, error: String },
    /// A journal line written by a newer build: not guessed at, and the answer is reported as covering a strict subset
    /// (ARCH §18.3).
    #[error("journal line {line} was written by a newer build — upgrade to read it")]
    NewerVersionLine { line: u64, v: u32 },
    /// The signature does not verify under the public key the line names.
    /// The op is not admitted.
    #[error("an op whose signature does not verify ({})", crate::short_id(&.id.to_string()))]
    BadSignature { id: OpId, actor: String },
    /// The signature verifies, but no one in the roster signs with that key.
    /// Self-certifying is not the same as being a member. Not admitted.
    #[error("an op signed by {}… — nobody in the roster claims that key", crate::actor_prefix(.actor))]
    UnknownSigner { id: OpId, actor: String },
    /// The line's `id` is not what its content derives. Admission uses the derived id, so no outcome changes; reported,
    /// as a rewriting peer is worth seeing.
    #[error("a journal line whose id ({}) does not match its content", crate::short_id(&.claimed.to_string()))]
    TamperedId { claimed: OpId, derived: OpId },
    /// This actor's ops skip seqs `from` to `to` (both missing): what tells "nothing happened" from "never arrived".
    /// One gap a run, not a seq (#187).
    #[error("{}", hole(.actor, .from, .to))]
    SequenceHole { actor: String, from: u64, to: u64 },
    /// One actor used one seq for two ops (equivocation or a lost counter). Both count: forks void nothing (U7; DESIGN
    /// §6), lest an author retract by fork.
    #[error("{}… used one sequence number twice (#{seq}) — both acts count", crate::actor_prefix(.actor))]
    SequenceFork {
        actor: String,
        seq: u64,
        ids: Vec<OpId>,
    },
    /// A correction naming an op not held: it folds, its void applies when the target arrives, and it never flips
    /// completeness (ROOT_CAUSE_FIXES A2).
    #[error("a correction of {}, which this node does not hold", crate::short_id(&.missing.to_string()))]
    DanglingCorrection { by: OpId, missing: OpId },
    /// The signer is bound but the group's interpreter does not count the act (`Membership::uncounted` says why).
    /// Named, not dropped: it may be real.
    #[error("an op by actor {actor} does not count in the group")]
    NotAMember { id: OpId, actor: String },
    /// The signer's key is out of the group, cut or left, so the act does not count (U7; DESIGN §6). Nothing undoes a
    /// cut: refused for good.
    #[error("an act by {}… after they were removed from the group does not count", crate::actor_prefix(.actor))]
    Removed { id: OpId, actor: String },
    /// A counting cut names an act of the removed key this copy does not
    /// hold, so the acts it covers cannot all be told yet (U7).
    #[error("a removal names an act ({}) this node does not hold yet", crate::short_id(&.missing.to_string()))]
    UnheldCut { by: OpId, missing: OpId },
    /// `prev` is not its author's act at `seq − 1` held here (U2; DESIGN §6): not admitted, maybe real elsewhere.
    /// Parent not held: [`Self::SequenceHole`].
    #[error("an act from {}… does not follow the one before it (#{seq})", crate::actor_prefix(.actor))]
    WrongPrevious { id: OpId, actor: String, seq: u64 },
    /// An older svrngs made the group ([`Roster::older`]): nobody stands in
    /// it, so no act counts.
    #[error("{}", crate::made_older("This group"))]
    Older,
    /// A holder's line its pass does not grant (capability-signed; DESIGN §1): outside its part, lapsed, a decision,
    /// wrong key or signer. Nobody's act.
    #[error("an entry an app wrote as {}… does not count — {}", crate::actor_prefix(.actor), crate::grant::words(.why))]
    Ungranted {
        id: OpId,
        actor: String,
        why: crate::grant::Why,
    },
}

/// A [`RailGap::SequenceHole`]'s words: one act missing, or a run of them.
fn hole(actor: &str, from: &u64, to: &u64) -> String {
    let who = crate::actor_prefix(actor);
    match from == to {
        true => format!("an op from {who}… has not reached this node yet (#{from})"),
        false => format!("ops from {who}… have not reached this node yet (#{from} to #{to})"),
    }
}

/// Whether a gap can hide acts that belong in the fold (ARCH §10.6): split by coverage, not severity; a refused act may
/// be real, so is Absence (§18.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapClass {
    /// The fold may lack acts: an unreadable line, a refused or unattributable act (maybe real), a seq never arrived;
    /// [`Admission::is_complete`] is false.
    Absence,
    /// Every foldable act is folded: the gap is a claim nothing here backs (an underived id, a dangling citation, a
    /// fork; U7). Named beside a full answer.
    Contradiction,
}

impl RailGap {
    /// The one classification of what a gap means (ARCH §10.6); consumers ask their own question of it, e.g.
    /// completeness is `class() == Absence`.
    pub fn class(&self) -> GapClass {
        match self {
            Self::MalformedLine { .. }
            | Self::NewerVersionLine { .. }
            | Self::Older
            | Self::BadSignature { .. }
            | Self::UnknownSigner { .. }
            | Self::NotAMember { .. }
            | Self::UnheldCut { .. }
            | Self::WrongPrevious { .. }
            | Self::Ungranted {
                why: crate::grant::Why::Unheld,
                ..
            }
            | Self::SequenceHole { .. } => GapClass::Absence,
            Self::TamperedId { .. }
            | Self::DanglingCorrection { .. }
            | Self::SequenceFork { .. }
            | Self::Ungranted { .. }
            | Self::Removed { .. } => GapClass::Contradiction,
        }
    }
}

/// One op past admission for an app's reducer: id, signature, signer checked; in the total order. Deserialize too, so
/// clients fold `/v1/rail/log`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdmittedOp {
    /// Content-derived id. This is what a correction names, and what an app
    /// hands back to [`RailAct::Correct`](crate::RailAct::Correct).
    pub id: OpId,
    /// The signing public key — the only field on the line a writer cannot
    /// forge for someone else (ARCH §18.1).
    pub actor: String,
    /// Who the roster says that key is; admission refused every unknown key, so an app never renders a balance against
    /// a bare node key.
    pub person: Person,
    /// That person's first key ([`crate::Membership::person_of`]), the same on all their devices; `person` is a name
    /// two may share. `None` from old svrngs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_key: Option<String>,
    pub seq: u64,
    pub ts_unix: i64,
    /// What this op voids, when a correction. The void is **already applied**: carried so an app can say what changed,
    /// never to re-derive the void set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corrects: Option<OpId>,
    /// `true` when a correction voided this op; kept so an app can render history. The SDK's `fold` skips it; walking
    /// `ops` directly double-counts these.
    pub voided: bool,
    /// The app's act. `None` is a correction that only voids, and states no
    /// replacement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
    /// [`SignedOp::on_behalf_of`](crate::SignedOp::on_behalf_of), carried uninterpreted: never looked up or refused on;
    /// here so log readers can reach it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_behalf_of: Option<String>,
}

impl AdmittedOp {
    /// `op`, held as `id` and signed by the person whose first key is `first`, as the fold hands it to an app.
    pub(crate) fn of(
        id: OpId,
        op: &Op<SignedOp>,
        (first, person): (&str, &Person),
        voided: bool,
    ) -> Self {
        // Only a record or a correction carries an app's act: a seal does nothing (arch-seal); register acts mean
        // something to membership only (no-re-division).
        let corrects = match &op.kind.act {
            RailAct::Correct { corrects, .. } => Some(corrects.clone()),
            _ => None,
        };
        AdmittedOp {
            id,
            actor: op.actor.clone(),
            person: person.clone(),
            person_key: Some(first.into()),
            seq: op.kind.seq,
            ts_unix: op.ts_unix,
            corrects,
            voided,
            payload: op.kind.act.payload().cloned(),
            on_behalf_of: op.kind.on_behalf_of.clone(),
        }
    }

    /// Whether an app's reducer should see this op. The one definition of
    /// "surviving", so the SDK's fold and any Rust caller agree.
    pub fn applies(&self) -> bool {
        !self.voided && self.payload.is_some()
    }
}

/// What admission produced: the acts in their agreed order, and the honest
/// account of what could not be read. Only [`admit`] makes one.
///
/// ```
/// fn read(a: &svrngs_core::Admission) -> usize { a.held() }
/// ```
/// ```compile_fail
/// let a = svrngs_core::Admission { ..unimplemented!() };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    pub(crate) ops: Vec<AdmittedOp>,
    gaps: Vec<RailGap>,
    pub(crate) held: usize,
    pub(crate) membership: crate::membership::Membership,
    /// Every synced folder's change (sy-1).
    pub(crate) synced: crate::synced::Written,
    /// Each actor's newest acts held: chained, and named as `prev` by no
    /// other act of theirs. What a removal names (U7).
    pub(crate) tips: BTreeMap<String, Vec<OpId>>,
    /// How many lines whose signature verifies are timed at each second: what a commit times its lines after.
    pub(crate) stamps: BTreeMap<i64, usize>,
    /// Each actor's newest seq among its chained lines, with each line at it: where its next line extends (§6).
    pub(crate) seqs: BTreeMap<String, (u64, Vec<OpId>)>,
    /// Each app's entries per person, so a write's budget reads no record.
    pub(crate) dues: crate::budget::Dues,
    /// The interpreter's facts of this fold, kept to extend; none while nobody stands.
    pub(crate) facts: Option<eudoxia_community::Facts<crate::authority::Native>>,
}

impl Admission {
    /// Every admitted op in the total order `(ts_unix, actor, seq, id)`,
    /// voided ones included and marked.
    pub(crate) fn ops(&self) -> &[AdmittedOp] {
        &self.ops
    }

    /// Everything the rail could not account for, sorted and deduplicated.
    pub fn gaps(&self) -> &[RailGap] {
        &self.gaps
    }

    /// The distinct lines admitted from; `held() - ops().len()` were refused.
    pub fn held(&self) -> usize {
        self.held
    }

    /// Who is in: the one membership walk admission made.
    ///
    /// ```
    /// fn standing(a: &svrngs_core::Admission) -> usize {
    ///     a.membership().standing.len()
    /// }
    /// ```
    pub fn membership(&self) -> &crate::membership::Membership {
        &self.membership
    }

    /// `actor`'s newest acts this copy holds, by id (U7).
    pub(crate) fn tips(&self, actor: &str) -> &[OpId] {
        self.tips.get(actor).map_or(&[], Vec::as_slice)
    }

    /// Whether the answer covers every act that could be in it; `false` is what a UI must never hide. Only
    /// [`GapClass::Absence`] flips it, not Contradiction.
    pub fn is_complete(&self) -> bool {
        !self.gaps.iter().any(|g| g.class() == GapClass::Absence)
    }
}

// ── admission ────────────────────────────────────────────────

/// One op that passed the signature and roster checks, with the id the rail
/// actually uses.
struct Candidate<'a> {
    id: OpId,
    first: String,
    person: Person,
    op: &'a Op<SignedOp>,
}

/// Order a bag of journal lines as every node applies them. `roster`, `namespace`, `verifier` are parameters, never
/// folded state; the verifier is named.
pub fn admit(
    acts: &crate::ActSet,
    skipped: &[crate::op::SkippedLine],
    roster: &Roster,
    namespace: &str,
    verifier: &dyn RingVerifier,
) -> Admission {
    use crate::op::SkippedLine;

    let mut gaps: Vec<RailGap> = skipped
        .iter()
        .map(|s| match s {
            SkippedLine::Malformed { line, error } => RailGap::MalformedLine {
                line: *line,
                error: error.clone(),
            },
            SkippedLine::NewerVersion { line, v } => {
                RailGap::NewerVersionLine { line: *line, v: *v }
            }
        })
        .collect();

    // ── signature ───────────────────────────────────────────
    let mut authentic: BTreeMap<OpId, &Op<SignedOp>> = BTreeMap::new();
    let mut forged = BTreeSet::new();
    let mut stamps = BTreeMap::new();
    for op in acts.iter() {
        let derived = derive_id(op, namespace);
        if derived != op.id {
            gaps.push(RailGap::TamperedId {
                claimed: op.id.clone(),
                derived: derived.clone(),
            });
        }
        // What the verifier can't vouch for is a gap, never an act: no "could not tell, carry on" (ARCH §18.3). It
        // signs the derived id (U2), covering all.
        if !verifier.verify(&op.actor, &derived, &op.kind.sig) {
            forged.insert(derived.clone());
            gaps.push(RailGap::BadSignature {
                id: derived,
                actor: op.actor.clone(),
            });
            continue;
        }
        *stamps.entry(op.ts_unix).or_default() += 1;
        // Dedupe: an op arriving twice is normal under gossip, as is one act with two valid signatures, which is one
        // id.
        authentic.insert(derived, op);
    }

    // An older svrngs's group stands nobody (EUDOXIA_JUDGE §2a): no act counts, and an old link is refused in words.
    // Its lines are held as they are.
    if roster.older() {
        tracing::debug!(target: "rail:admit", namespace, held = acts.len(),
            "admit: an older svrngs made this group, so nobody stands in it and no act counts");
        let all: Vec<_> = authentic.iter().map(|(id, op)| (id, *op)).collect();
        let membership = crate::Membership {
            invites: crate::membership::invites(&all),
            ..Default::default()
        };
        return Admission {
            ops: Vec::new(),
            gaps: alloc::vec![RailGap::Older],
            held: acts.len(),
            membership,
            synced: Default::default(),
            tips: BTreeMap::new(),
            stamps,
            seqs: BTreeMap::new(),
            dues: crate::budget::Dues::new(),
            facts: None,
        };
    }
    let roots = SourceRoots::seeded(roster, namespace);

    // Passes are judged before chain and walk: an ungranted line is nobody's act; a granted one counts under its
    // signer's standing ([`Op::stands_as`]).
    let mut scopes = BTreeMap::new();
    let mut selected = BTreeMap::new();
    for (id, op) in &authentic {
        let Some(pass) = &op.kind.grant else {
            selected.insert(id.clone(), *op);
            continue;
        };
        let scope = scopes
            .entry(pass)
            .or_insert_with(|| crate::authority::read(pass));
        let verdict = crate::authority::select(scope, id, op, namespace, &authentic, &mut selected);
        if let Err(why) = verdict {
            tracing::debug!(target: "rail:admit", id = %id, actor = %op.actor, person = %pass.person, ?why,
                "admit refused — a holder's line its pass does not grant");
            gaps.push(RailGap::Ungranted {
                id: id.clone(),
                actor: op.actor.clone(),
                why,
            });
        }
    }
    let mut authentic = selected;

    // A group starts cut over (EUDOXIA_JUDGE §2c, G3): a holder's line counts only with its person's approval of its
    // exact content. Before voids, by design.
    authentic.retain(|id, op| {
        let allowed = op.kind.grant.as_ref().is_none_or(|p| p.op.is_some());
        if !allowed {
            tracing::debug!(target: "rail:admit", %id, "grant: refused — a holder's line naming no approved content");
            gaps.push(RailGap::Ungranted { id: id.clone(), actor: op.actor.clone(), why: crate::grant::Why::Unapproved });
        }
        allowed
    });

    // The chain: each act names its author's act at seq − 1 (U2; DESIGN §6), judged over authentic acts by derived id;
    // an unheld parent is a SequenceHole.
    let mut at: BTreeMap<(&str, u64), BTreeSet<OpId>> = BTreeMap::new();
    for (id, op) in &authentic {
        at.entry((op.actor.as_str(), op.kind.seq))
            .or_default()
            .insert(id.clone());
    }
    let mut newest: BTreeMap<String, (u64, Vec<OpId>)> = BTreeMap::new();
    for ((actor, seq), ids) in &at {
        newest.insert((*actor).into(), (*seq, ids.iter().cloned().collect()));
    }
    authentic.retain(|id, op| {
        let seq = op.kind.seq;
        let follows = match (seq.checked_sub(1), op.kind.prev.as_ref()) {
            (None, prev) => prev.is_none(),
            (Some(_), None) => false,
            (Some(parent), Some(prev)) => at
                .get(&(op.actor.as_str(), parent))
                .is_none_or(|held| held.contains(prev)),
        };
        if !follows {
            tracing::debug!(
                target: "rail:admit",
                id = %id,
                actor = %op.actor,
                seq,
                prev = ?op.kind.prev,
                "admit refused — the act does not name its author's act at seq − 1"
            );
            gaps.push(RailGap::WrongPrevious {
                id: id.clone(),
                actor: op.actor.clone(),
                seq,
            });
        }
        follows
    });
    let parents: BTreeSet<(&str, &OpId)> = authentic
        .values()
        .filter_map(|op| Some((op.actor.as_str(), op.kind.prev.as_ref()?)))
        .collect();
    let mut tips: BTreeMap<String, Vec<OpId>> = BTreeMap::new();
    for (id, op) in &authentic {
        if !parents.contains(&(op.actor.as_str(), id)) {
            let key = op.stands_as().to_string();
            tips.entry(key).or_default().push(id.clone());
        }
    }

    // Membership by Eudoxia's interpreter from the seed's roots (`roster` is the seed; RING_APPLICATIONS.md), so key
    // churn can't re-flip the past.
    let (m, facts) = crate::authority::interpreted(&authentic, forged, roots);
    for cut in m.cut.values() {
        gaps.extend(cut.unheld.iter().map(|missing| RailGap::UnheldCut {
            by: cut.by.clone(),
            missing: missing.clone(),
        }));
    }
    // Per-actor seq audit over every act of a bound signer, refused or removed alike: a refused act is reported as
    // itself, never as a hole (U7; DESIGN §6).
    let mut seqs: BTreeMap<&str, BTreeMap<u64, Vec<OpId>>> = BTreeMap::new();
    for (id, op) in (authentic.iter()).filter(|(_, op)| m.person_of(op.stands_as()).is_some()) {
        let of = seqs.entry(op.actor.as_str()).or_default();
        of.entry(op.kind.seq).or_default().push(id.clone());
    }
    let mut admitted: BTreeMap<OpId, Candidate<'_>> = BTreeMap::new();
    for (id, op) in authentic {
        let Some((first, person)) = m.person_of(op.stands_as()) else {
            gaps.push(RailGap::UnknownSigner {
                id,
                actor: op.actor.clone(),
            });
            continue;
        };
        if !m.counted.contains(&id) && !m.voided.contains(&id) {
            let actor = op.actor.clone();
            gaps.push(match m.cut.contains_key(op.stands_as()) {
                true => RailGap::Removed { id, actor },
                false => RailGap::NotAMember { id, actor },
            });
            continue;
        }
        admitted.insert(
            id.clone(),
            Candidate {
                id,
                first: first.into(),
                person: person.clone(),
                op,
            },
        );
    }

    // Forks void nothing (U7; DESIGN §6): both held, each weighed as itself, named beside a complete answer. Holes
    // count from zero; a seal hides none.
    for (actor, by_seq) in &seqs {
        let mut next = 0u64;
        for (&seq, ids) in by_seq {
            if ids.len() > 1 {
                let mut ids = ids.clone();
                ids.sort();
                tracing::debug!(target: "rail:admit", actor, seq, ?ids,
                    "admit: a fork — every branch counts");
                gaps.push(RailGap::SequenceFork {
                    actor: (*actor).to_string(),
                    seq,
                    ids,
                });
            }
            if seq > next {
                gaps.push(RailGap::SequenceHole {
                    actor: (*actor).to_string(),
                    from: next,
                    to: seq - 1,
                });
            }
            next = seq.saturating_add(1);
        }
    }

    // The void set is computed once, in `membership`; this pass only names corrections whose target nobody here holds:
    // the ask, not a hole (Contradiction).
    for a in admitted.values() {
        if let RailAct::Correct { corrects, .. } = &a.op.kind.act {
            if !admitted.contains_key(corrects) {
                gaps.push(RailGap::DanglingCorrection {
                    by: a.id.clone(),
                    missing: corrects.clone(),
                });
            }
        }
    }

    // A seal is held and retires nothing (the holes, audited from zero above).
    for c in (admitted.values()).filter(|c| matches!(c.op.kind.act, RailAct::Seal)) {
        tracing::debug!(namespace, id = %c.id, actor = %crate::actor_prefix(&c.op.actor), seq = c.op.kind.seq,
            "ring rail: a seal is held and retires nothing — an older build's act, read as one that does nothing");
    }

    // Total order `(ts_unix, actor, seq, id)`: seq orders one actor's acts within a second by causality, not hash (ARCH
    // §7.5); id last keeps it total.
    let mut order: Vec<&Candidate<'_>> = admitted.values().collect();
    order.sort_by_key(|a| (a.op.ts_unix, &a.op.actor, a.op.kind.seq, &a.id));

    let synced = crate::synced::written(
        order
            .iter()
            .map(|a| (a.first.as_str(), &a.person, &a.id, a.op)),
    );
    let out: Vec<AdmittedOp> = order
        .into_iter()
        .map(|a| {
            let voided = m.voided.contains(&a.id);
            AdmittedOp::of(a.id.clone(), a.op, (&a.first, &a.person), voided)
        })
        .collect();

    gaps.sort();
    gaps.dedup();

    tracing::debug!(
        namespace,
        verifier = verifier.name(),
        held = acts.len(),
        admitted = out.len(),
        applied = out.iter().filter(|o| o.applies()).count(),
        voided = m.voided.len(),
        gaps = gaps.len(),
        "ring rail: admission"
    );
    if !gaps.is_empty() {
        // At warn on purpose: an admission with gaps covers a subset, the one thing an operator reading logs must see
        // without debug.
        tracing::warn!(
            namespace,
            gaps = gaps.len(),
            first = ?gaps.first(),
            "ring rail: this answer covers a subset — the rail could not account for every op"
        );
    }

    let dues = crate::budget::dues(&out, i64::MAX);
    Admission {
        ops: out,
        gaps,
        held: acts.len(),
        membership: m,
        synced,
        tips,
        stamps,
        seqs: newest,
        dues,
        facts,
    }
}

/// The bytes the id covers: the act, payload canonical, then `on_behalf_of`, `view`, `grant`, signed so none is
/// stripped; each omitted when `None`.
pub fn body_json(
    act: &RailAct,
    on_behalf_of: Option<&str>,
    view: Option<&crate::Digest>,
    grant: Option<&crate::pass::Pass>,
) -> String {
    // A borrowing mirror of `SignedOp`'s signed half, not a second spelling: the act flattens in as it serialises
    // alone, the added fields after it.
    #[derive(serde::Serialize)]
    struct Body<'a> {
        #[serde(flatten)]
        act: &'a RailAct,
        #[serde(skip_serializing_if = "Option::is_none")]
        on_behalf_of: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        view: Option<&'a crate::Digest>,
        #[serde(skip_serializing_if = "Option::is_none")]
        grant: Option<&'a crate::pass::Pass>,
    }
    serde_json::to_string(&Body {
        act,
        on_behalf_of,
        view,
        grant,
    })
    // A `RailAct` always serialises; a silent `""` would sign empty bytes (ROOT_CAUSE_FIXES C4).
    .expect("a RailAct serialises — signing empty bytes is the named catastrophe")
}
