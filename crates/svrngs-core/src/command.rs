// SPDX-License-Identifier: AGPL-3.0-or-later
//! The write side. [`commit`] and batched stores both call [`authored`] under the writer lock.

use alloc::{string::String, sync::Arc, vec::Vec};

use crate::{actor_of, RingVerifier, Roster, SigningKey};
use crate::{admit, sign_act, ActSet, Admission, Op, OpId, RailAct, SignedOp};

/// A request to change a group's record. A type implements this once, so a
/// command has exactly one decider.
///
/// ```
/// fn needs<C: svrngs_core::Command>() {}
/// needs::<svrngs_core::Redeem>();
/// ```
/// ```compile_fail
/// fn needs<C: svrngs_core::Command>() {}
/// struct NotACommand;
/// needs::<NotACommand>();
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a Command, so it cannot reach the record",
    label = "commit takes a Command",
    note = "add `impl Command for {Self}` in svrngs-core: `decide` over the Admission, and `confirm` when the fold must judge the result"
)]
pub trait Command {
    type Refusal;

    /// The acts to write, decided over what the group holds now.
    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, Self::Refusal>;

    /// The fold's verdict on the record with `written` in it.
    fn confirm(&self, _after: &Admission, _written: &[OpId]) -> Result<(), Self::Refusal> {
        Ok(())
    }
}

/// The adapter's facts: who signs, against which seed, in which group, when, and its data lines an hour at most.
pub struct Author<'a> {
    pub signer: &'a SigningKey,
    pub roster: &'a Roster,
    pub namespace: &'a str,
    pub now: i64,
    pub data_an_hour: u32,
}

/// A group's fold under the seed it was folded from, shared with readers rather than copied.
pub type Kept = (Roster, Arc<Admission>);

/// What a store hands a commit under its write lock: lines held and unusable, its [`Tip`], the verifier, the kept fold.
pub struct Held<'a> {
    pub acts: &'a ActSet,
    pub skipped: &'a [crate::SkippedLine],
    pub tip: Option<Tip>,
    pub verifier: &'a dyn RingVerifier,
    pub kept: Option<Kept>,
    /// The signer's data lines of the last hour, by stamp; none held yet when absent.
    pub recent: Option<&'a crate::Recent>,
}

/// Why a commit wrote nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused<R> {
    /// An older svrngs made the group ([`Roster::older`]): nothing in it
    /// changes, so nothing is written. Said by [`crate::made_older`].
    Older,
    /// The signer holds no standing in the group.
    NoStanding,
    /// The group's interpreter would not count a line the command asks
    /// for, so nothing is written: the write side is the replay.
    Uncounted(Uncounted),
    /// The signer has written its data lines for the hour ([`Author::data_an_hour`]): nothing is written, and it may
    /// write again in `retry_after` seconds.
    Paced {
        retry_after: u64,
    },
    /// More data than the entire hourly allowance. Waiting cannot make this batch fit.
    TooMany,
    /// A line longer than [`LINE_MOST`]: no exchange would carry it, and every later line of its signer would wait on it.
    TooLarge,
    Command(R),
}

/// Signed lines only [`authored`] makes: the one thing a [`Store`] may append.
///
/// ```
/// fn append(lines: &svrngs_core::Authored) -> usize { lines.lines().len() }
/// ```
/// ```compile_fail
/// let lines = svrngs_core::Authored(Vec::new(), None);
/// ```
pub struct Authored(Vec<Op<SignedOp>>, Option<Kept>);

impl Authored {
    pub fn lines(&self) -> &[Op<SignedOp>] {
        &self.0
    }

    /// The group's fold with these lines in it, for a store to keep as the fold of what it then holds; with no
    /// lines, the fold decided over, held as before.
    pub fn after(self) -> Option<Kept> {
        self.1
    }
}

/// Lines a store has appended. Only [`commit`] makes one, from what the store
/// returned after appending.
///
/// ```
/// fn proof(r: &svrngs_core::Recorded) -> usize { r.lines().len() }
/// ```
/// ```compile_fail
/// let r = svrngs_core::Recorded(Vec::new());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded(Vec<Op<SignedOp>>);

impl Recorded {
    pub fn lines(&self) -> &[Op<SignedOp>] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A signer's newest seq in a store, and each line held at it: where its
/// next line continues its chain. The store is the authority on its own lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub seq: u64,
    pub lines: Vec<(OpId, String)>,
}

/// The port the write side appends through.
pub trait Store {
    type Error;

    /// Under the write lock: hands `f` what it holds for `actor` ([`Held`]),
    /// appends what it authored, and returns its answer only once the append
    /// succeeded.
    fn append_with<R>(
        &self,
        actor: &str,
        f: impl FnOnce(Held<'_>) -> (Option<Authored>, R),
    ) -> Result<R, Self::Error>;
}

/// Decides `command` over what `store` holds and appends the acts it asks
/// for, all under one write lock.
pub fn commit<C: Command, S: Store>(
    store: &S,
    command: &C,
    author: &Author<'_>,
) -> Result<Result<Recorded, Refused<C::Refusal>>, S::Error> {
    let actor = actor_of(author.signer);
    store.append_with(&actor, |held| {
        let (authored, done) = authored(held, command, author);
        let done = done.map(|()| Recorded(authored.0.clone()));
        (Some(authored), done)
    })
}

/// What to append and keep, and whether the command was refused; a refusal appends nothing and keeps the fold it
/// decided over when that still holds.
pub fn authored<C: Command>(
    held: Held<'_>,
    command: &C,
    a: &Author<'_>,
) -> (Authored, Result<(), Refused<C::Refusal>>) {
    let actor = actor_of(a.signer);
    let refused = |why, kept| (Authored(Vec::new(), kept), Err(why));
    if a.roster.older() {
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor,
            "commit refused — an older svrngs made the group, so nothing in it changes");
        return refused(Refused::Older, held.kept);
    }
    let fold = |acts: &ActSet| admit(acts, held.skipped, a.roster, a.namespace, held.verifier);
    // The interpreter reads every line, so the store's kept fold of what it
    // holds is this decision's, and the write folds once (P8).
    let kept = held
        .kept
        .filter(|(seed, _)| seed == a.roster)
        .map(|(_, kept)| kept);
    tracing::debug!(target: "rail:door", ns = a.namespace, %actor, kept = kept.is_some(), "commit: the fold decided over, the store's kept one when it keeps one");
    let before = kept.unwrap_or_else(|| Arc::new(fold(held.acts)));
    let keep = |before| Some((a.roster.clone(), before));
    if !before.membership().standing.contains(&actor) {
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor,
            "commit refused — the signer holds no standing in the group");
        return refused(Refused::NoStanding, keep(before));
    }
    let acts = match command.decide(&before) {
        Ok(acts) => acts,
        Err(why) => return refused(Refused::Command(why), keep(before)),
    };
    if acts.is_empty() {
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor,
            "commit: the decision asks for nothing, so nothing is written");
        return (Authored(Vec::new(), keep(before)), Ok(()));
    }
    // Reserve the entire command, even when the writer has no earlier data.
    let data = acts.iter().filter(|act| act.inert()).count();
    if data > a.data_an_hour as usize {
        tracing::debug!(target: "rail:door", ns = a.namespace, data, "commit refused — the batch alone exceeds the hourly bound");
        return refused(Refused::TooMany, keep(before));
    }
    let wait = |n: usize| held.recent?.paced(a.now, a.data_an_hour - n as u32);
    if let Some(retry_after) = data.checked_sub(1).and_then(wait) {
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor, retry_after,
            "commit refused — a data act, and the signer has written its data lines for the hour");
        return refused(Refused::Paced { retry_after }, keep(before));
    }
    let lines = sign_lines(&before, held.tip, acts, a, held.verifier);
    let long = lines
        .iter()
        .map(|l| serde_json::to_vec(l).map_or(usize::MAX, |b| b.len()));
    if let Some(bytes) = long.max().filter(|b| *b > LINE_MOST) {
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor, bytes, "commit refused — a line longer than an exchange carries");
        return refused(Refused::TooLarge, keep(before));
    }
    // A reader still holding the fold leaves this commit a copy to extend; the store holds it alone otherwise.
    let shared = Arc::strong_count(&before) > 1;
    tracing::debug!(target: "rail:door", ns = a.namespace, %actor, shared, "commit: extending the fold decided over");
    let extended = Arc::unwrap_or_clone(before).extended(&lines, a.namespace, held.verifier);
    let after = extended.unwrap_or_else(|| {
        let mut with = held.acts.clone();
        for line in &lines {
            with.insert(line.clone());
        }
        fold(&with)
    });
    let ids: Vec<OpId> = lines.iter().map(|l| l.id.clone()).collect();
    if let Err(why) = command.confirm(&after, &ids) {
        return refused(Refused::Command(why), None);
    }
    // Write side equals replay (EUDOXIA_JUDGE §2): past the command's refusals, the group's interpreter decides whether
    // each line counts, never a rule here.
    if let Some(line) = lines.iter().find(|l| !after.membership().counts(&l.id)) {
        let why = after.membership().uncounted.get(&line.id).cloned();
        tracing::debug!(target: "rail:door", ns = a.namespace, %actor, id = %line.id, ?why,
            "commit refused — the group's interpreter would not count the line");
        return refused(Refused::Uncounted(Uncounted::of(&after, line, why)), None);
    }
    (Authored(lines, keep(Arc::new(after))), Ok(()))
}

/// The most bytes a line takes: one exchange's budget, half the 8 MiB body every release since v1.1.1 takes (peer_wire.rs).
pub const LINE_MOST: usize = 4 * 1024 * 1024;

/// Seconds past the writer's clock a held line may be timed and still followed: further out is wrong, not skewed (krb5
/// `clockskew`, 300 s; #188).
pub const AHEAD_SECS: i64 = 300;

/// Signs `acts` as the signer's next lines: after its newest seq, timed past its held lines up to [`AHEAD_SECS`] ahead
/// (#188); no view (arch-view).
fn sign_lines(
    before: &Admission,
    tip: Option<Tip>,
    acts: Vec<RailAct>,
    a: &Author<'_>,
    verifier: &dyn RingVerifier,
) -> Vec<Op<SignedOp>> {
    let actor = actor_of(a.signer);
    let first_seq = tip.as_ref().map_or(0, |t| t.seq + 1);
    let mut prev = tip.and_then(|t| {
        t.lines
            .iter()
            .find(|(id, sig)| verifier.verify(&actor, id, sig))
            .or(t.lines.first())
            .map(|(id, _)| id.clone())
    });
    let reach = a.now.saturating_add(AHEAD_SECS);
    // The fold counts each verified line by its time, so following them reads the seconds ahead, not every line.
    let stamps = &before.stamps;
    let followed = stamps.range(a.now..=reach).next_back();
    let after = followed.map_or(i64::MIN, |(ts, _)| ts.saturating_add(1));
    let ts_unix = a.now.max(after);
    let passed: usize = stamps
        .range(reach.saturating_add(1)..)
        .map(|(_, n)| n)
        .sum();
    tracing::debug!(target: "rail:door", ns = a.namespace, %actor, first_seq, ?prev,
        now = a.now, after, ts_unix, passed,
        "commit: follows the signer's newest act, timed after every act held its signer signed and at most AHEAD_SECS on, signing no view; `passed` verified lines past that are not followed");
    let mut lines = Vec::with_capacity(acts.len());
    for (seq, act) in (first_seq..).zip(acts) {
        let op = sign_act(
            a.signer,
            a.namespace,
            ts_unix,
            seq,
            prev.take(),
            act,
            None,
            None,
            None,
        );
        prev = Some(op.id.clone());
        lines.push(op);
    }
    lines
}

/// Why the interpreter would not count a line a command asked for, whose it was, and a correction's target; `Display`
/// says what stopped, why, what to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uncounted {
    pub why: Option<crate::authority::SourceFailure>,
    /// Who wrote the line, and whose entry a correction names, as named;
    /// "someone" when the record names nobody.
    pub by: String,
    pub owner: String,
}

impl Uncounted {
    fn of(
        after: &Admission,
        line: &Op<SignedOp>,
        why: Option<crate::authority::SourceFailure>,
    ) -> Self {
        let m = after.membership();
        let person = |key: &str| {
            m.person_of(key)
                .map_or("someone".into(), |(_, p)| p.as_str().into())
        };
        let target = match &line.kind.act {
            RailAct::Correct { corrects, .. } => after.ops().iter().find(|o| o.id == *corrects),
            _ => None,
        };
        let owner = target.map_or("someone".into(), |t| person(&t.actor));
        let by = person(line.stands_as());
        Self { why, by, owner }
    }
}

impl core::fmt::Display for Uncounted {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use crate::authority::{SourceFailure as Why, SourceFault as Fault};
        let (owner, by) = (&self.owner, &self.by);
        match &self.why {
            Some(Why::Refused { why: Fault::Correction }) => write!(f, "Only {owner} can change {owner}’s entry, so the record would not count {by}’s change. Ask {owner} to change it."),
            Some(Why::Refused { why: Fault::Office | Fault::Stale }) => f.write_str("Only whoever keeps the order of removals can do that, so the record would not count it. Ask them to."),
            Some(Why::Frozen { .. }) => f.write_str("Who keeps the order of removals is in dispute, so the record would not count this until the others agree who does."),
            Some(Why::Missing { .. }) => f.write_str("This computer lacks part of the group’s record this rests on, so it would not count yet. Try again once it has synced."),
            _ => f.write_str("The group’s record would not count this, so nothing changed."),
        }
    }
}
