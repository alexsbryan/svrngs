// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-rail/src/journal.rs@e1a43bcd2
//! [`RingJournal`], the single-writer append log behind a ring namespace; split from `lib.rs` for size (ARCH §3.1),
//! re-exported at the old path.

use super::*;
// The rail stamps its own lines: it may not link `commonwealth-core` for a
// clock (Cargo.toml, and the [[forbid]] in quality/ARCH_LAYERS.toml).
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// One namespace's append-only journal and roster. The `Mutex` is the single-writer rule: one `write(2)` per append,
/// and no two appends share a seq.
pub(crate) struct RingJournal {
    namespace: String,
    dir: PathBuf,
    #[expect(
        clippy::disallowed_types,
        reason = "the journal's single-writer lock: O_APPEND makes one write atomic, this makes there be one"
    )]
    log: Mutex<Writer>,
}

/// The log, and what the two write doors need to know about it.
struct Writer {
    oplog: Oplog<SignedOp>,
    held: Held,
}

/// The log's write index, caught up from its tail (ids by content #189, verified signatures, newest seqs, folds), so a
/// write costs only new lines.
#[derive(Default)]
struct Held {
    cursor: crate::oplog::Cursor,
    newest: std::collections::HashMap<String, Newest>,
    ids: std::collections::HashSet<OpId>,
    lines: Lines,
    forged: std::collections::HashSet<(OpId, String)>,
    digest: DigestFold,
    passed: Passed,
    /// Every `Remove` held, in the log's order.
    removes: Vec<Op<SignedOp>>,
    /// Each actor's verified data lines of the last hour, by stamp: what pacing reads (svrngs-core `pace`).
    recent: std::collections::HashMap<String, svrngs_core::Recent>,
    derived: Derived,
}

/// What is derived from the lines [`Held`] holds; replaced whole when a
/// line enters.
#[derive(Default)]
struct Derived {
    /// The register last read, and the seed it was read under.
    standing: Option<(Roster, crate::register::Register)>,
    /// The group's fold of every line held, with its seed, extended by each line that moves no verdict (DESIGN §6).
    kept: Option<svrngs_core::Kept>,
    /// The last whole-log offer with the digest and budget it answered: every in-step peer presents one digest, so one
    /// slot serves all (RECHECK_TIER1 §2).
    offer: Option<(Digest, Bounded, Offer)>,
}

impl Derived {
    /// The fold kept under `seed`, else one made now from `lines` and kept;
    /// and whether it was kept.
    fn fold(&mut self, lines: &Lines, passed: &Passed, seed: &Roster, ns: &str) -> (&Arc<Admission>, bool) {
        self.kept.take_if(|(from, _)| from != seed);
        let kept = self.kept.is_some();
        let fold = || (seed.clone(), Arc::new(lines.fold(seed, ns, &Checked(passed))));
        (&self.kept.get_or_insert_with(fold).1, kept)
    }
}

/// An offer: the acts a peer lacks, and whether more remain past the budget.
type Offer = (Vec<Op<SignedOp>>, bool);

/// Every line held: acts parsed and unusable lines, numbered as the file numbers them; the commit gets the gaps with
/// the acts, so no fold omits them.
#[derive(Default)]
struct Lines {
    acts: ActSet,
    skipped: Vec<SkippedLine>,
    torn: Option<SkippedLine>,
}

impl Lines {
    /// What the lines could not give: each skipped, and the last not ended.
    fn gaps(&self) -> Vec<SkippedLine> {
        self.skipped.iter().chain(&self.torn).cloned().collect()
    }

    /// The group's fold of these lines under `seed`, their gaps carried.
    fn fold(&self, seed: &Roster, ns: &str, verifier: &dyn RingVerifier) -> Admission {
        admit(&self.acts, &self.gaps(), seed, ns, verifier)
    }
}

/// A byte budget: an unbudgeted offer ([`svrngs_core::NO_BUDGET`]) is never kept, so a non-standing computer cannot
/// park a whole journal here.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bounded(usize);

impl Bounded {
    fn of(budget_bytes: usize) -> Option<Self> {
        (budget_bytes != svrngs_core::NO_BUDGET).then_some(Self(budget_bytes))
    }
}

/// Each line whose signature [`Ed25519Verifier`] passed on entry: its actor, its content-derived id and its signature,
/// the three judged.
type Passed = std::collections::HashSet<(String, OpId, String)>;

/// [`Ed25519Verifier`] answered from the signatures [`Held`] checked on entry; a line not seen entering is checked now,
/// so nothing unchecked is trusted.
struct Checked<'a>(&'a Passed);

impl RingVerifier for Checked<'_> {
    fn name(&self) -> &'static str {
        "ed25519, each line checked once as it entered"
    }

    fn verify(&self, actor: &str, id: &OpId, sig_hex: &str) -> bool {
        if self.0.contains(&(actor.to_string(), id.clone(), sig_hex.to_string())) {
            return true;
        }
        let verified = Ed25519Verifier.verify(actor, id, sig_hex);
        tracing::debug!(actor, %id, verified,
            "ring rail: a signature not passed as its line entered, checked now");
        verified
    }
}

/// One actor's newest seq among the lines that actor signed, and each such
/// line held at it: the id its content derives and the signature it carries.
struct Newest {
    seq: u64,
    lines: Vec<(OpId, String)>,
}

impl Held {
    /// Fold in whatever the log gained since the last call; true when the
    /// fold began again from the top.
    fn catch_up(&mut self, oplog: &Oplog<SignedOp>, namespace: &str) -> Result<bool, RailError> {
        let tail = oplog.read_since(self.cursor).map_err(io)?;
        if tail.restarted {
            *self = Held::default();
        }
        // Held, but not verified under its claimed actor: no part of the
        // digest (svrngs-core sync.rs `DigestFold`).
        let mut unverified = 0usize;
        let mut fresh = Vec::new();
        for op in &tail.ops {
            // A line the log holds twice is one line: the fold and the pace each see it once.
            let new = self.lines.acts.insert(op.clone());
            let id = derive_id(op, namespace);
            let line = (id.clone(), op.kind.sig.clone());
            let verified = Ed25519Verifier.verify(&op.actor, &id, &op.kind.sig);
            // Only a line its claimed actor signed moves that actor's newest seq (U7; #16): a forged line left the door
            // signing past it, holes never filled.
            match self.newest.get_mut(&op.actor) {
                _ if !verified => {}
                Some(n) if n.seq > op.kind.seq => {}
                Some(n) if n.seq == op.kind.seq => n.lines.push(line),
                _ => {
                    self.newest.insert(
                        op.actor.clone(),
                        Newest {
                            seq: op.kind.seq,
                            lines: vec![line],
                        },
                    );
                }
            }
            if verified && new && op.kind.act.inert() {
                self.recent.entry(op.actor.clone()).or_default().add(op.ts_unix);
            }
            if verified {
                self.passed.insert((op.actor.clone(), id.clone(), op.kind.sig.clone()));
                self.digest.add(id.clone(), op);
                self.ids.insert(id);
            } else {
                self.forged.insert((id.clone(), op.kind.sig.clone()));
                unverified += 1;
            }
            if matches!(op.kind.act, RailAct::Remove { .. }) {
                self.removes.push(op.clone());
            }
            if new {
                fresh.push(op);
            }
        }
        // The fold reads every gap (G2): a line skipped, or a last line torn, ended or torn anew, folds it all again.
        let gaps = !tail.skipped.is_empty() || tail.torn != self.lines.torn;
        if gaps || !fresh.is_empty() {
            let derived = core::mem::take(&mut self.derived);
            let kept = derived.kept.filter(|_| !gaps);
            let extended = kept.and_then(|(seed, fold)| {
                let shared = Arc::strong_count(&fold) > 1;
                tracing::debug!(
                    namespace,
                    shared,
                    lines = fresh.len(),
                    "ring rail: extending the kept fold"
                );
                let fold = Arc::unwrap_or_clone(fold).extended(fresh, namespace, &Checked(&self.passed))?;
                Some((seed, Arc::new(fold)))
            });
            // Only lines that move no verdict extend, and the register reads none of them.
            if extended.is_some() {
                self.derived.standing = derived.standing;
            }
            self.derived.kept = extended;
        }
        self.lines.skipped.extend(tail.skipped);
        self.lines.torn = tail.torn;
        tracing::debug!(
            namespace,
            folded = tail.ops.len(),
            unverified,
            restarted = tail.restarted,
            held = self.ids.len(),
            "ring rail: write index caught up with the log"
        );
        self.cursor = tail.cursor;
        Ok(tail.restarted)
    }

    /// [`Self::catch_up`] past a write that already landed: a failure must not report the write failed, so it voids the
    /// fold; the next write rereads all.
    fn after_write(&mut self, oplog: &Oplog<SignedOp>, namespace: &str) {
        if let Err(e) = self.catch_up(oplog, namespace) {
            tracing::warn!(
                namespace,
                error = %e,
                "ring rail: the write landed, the index could not read it back; the next write \
                 re-reads the whole log"
            );
            *self = Held::default();
        }
    }
}

type Saved<'a> = BTreeMap<&'a str, Vec<Op<SignedOp>>>;

impl RingRail {
    /// Decide in lock order before writing. Only a storage failure can leave a prefix. Notify after unlocking.
    pub fn commit_many<'a, C: Command>(
        &self,
        commands: BTreeMap<&'a str, C>,
    ) -> Result<Result<Saved<'a>, C::Refusal>, RailError> {
        let journals = commands.keys().map(|ns| self.journal(ns));
        let journals = journals.collect::<Result<Vec<_>, _>>()?;
        let actor = actor_of(self.signer());
        let mut staged = Vec::new();
        for ((ns, command), journal) in commands.into_iter().zip(&journals) {
            let (mut writer, _) = journal.caught_up()?;
            let roster = journal.seed()?.ok_or_else(|| self.not_in(ns))?;
            let author = self.author(ns, &roster)?;
            let (lines, done) = writer.decide(&actor, |held| authored(held, &command, &author));
            if let Err(no) = self.said(ns, done)? {
                return Ok(Err(no));
            }
            staged.push((ns, writer, lines));
        }
        let mut saved = Saved::new();
        let outcome = staged.into_iter().try_for_each(|(ns, mut writer, lines)| {
            let ops = lines.lines().to_vec();
            writer.apply(ns, lines).map_err(|e| {
                let saved: Vec<_> = saved.values().flatten().map(|op| op.id.to_string()).collect();
                let uncertain: Vec<_> = ops.iter().map(|op| op.id.to_string()).collect();
                RailError::Io(format!(
                    "Saved {saved:?}. Check {uncertain:?} in {ns} before retrying. {e}"
                ))
            })?;
            if !ops.is_empty() {
                saved.insert(ns, ops);
            }
            Ok::<_, RailError>(())
        });
        for ns in saved.keys() {
            self.wrote(ns);
        }
        outcome?;
        Ok(Ok(saved))
    }

    /// Check live submissions under the writer. Replication and exact replays spend no local slot.
    pub fn carry<E>(
        &self,
        ns: &str,
        line: &Op<SignedOp>,
        check: impl FnOnce(&Admission, bool) -> Result<(), E>,
    ) -> Result<Result<bool, E>, RailError> {
        let journal = self.journal(ns)?;
        let (mut writer, _) = journal.caught_up()?;
        let seed = journal.roster_file()?;
        let held = writer.held.ids.contains(&line.id);
        let read = journal.reading(&mut writer, &seed);
        if let Err(no) = check(read, held) {
            return Ok(Err(no));
        }
        if held {
            return Ok(Ok(read.membership().counts(&line.id)));
        }
        journal.ingest_locked(&mut writer, std::slice::from_ref(line))?;
        // A failed tail read clears the index. Reconcile by ID before reporting any verdict.
        let Writer { held, oplog } = &mut *writer;
        if !held.ids.contains(&line.id) {
            held.catch_up(oplog, ns)?;
            if !held.ids.contains(&line.id) {
                return Err(RailError::Io(format!("Could not confirm {} in {ns}", line.id)));
            }
        }
        let counted = journal.reading(&mut writer, &seed).membership().counts(&line.id);
        drop(writer);
        self.wrote(ns);
        Ok(Ok(counted))
    }
}

impl RingJournal {
    /// Open (lazily — nothing is created until the first append) the journal
    /// for `namespace` under `root`.
    #[expect(clippy::disallowed_types, reason = "the journal's single-writer lock")]
    pub fn open(root: &Path, namespace: &str) -> Result<Self, RailError> {
        if !valid_namespace(namespace) {
            return Err(RailError::BadNamespace(namespace.to_string()));
        }
        let dir = ring_dir(root, namespace);
        Ok(Self {
            namespace: namespace.to_string(),
            log: Mutex::new(Writer {
                oplog: Oplog::new(dir.clone()),
                held: Held::default(),
            }),
            dir,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// This namespace's roster file, spelled once so reader, writer and error message cannot drift onto different files
    /// (ARCH §10.6).
    pub fn roster_path(&self) -> PathBuf {
        self.dir.join("roster.json")
    }

    fn log(&self) -> std::sync::MutexGuard<'_, Writer> {
        // A panic in another appender must not take the journal offline: the log is on disk, and the possibly
        // half-folded write index restarts from the file.
        self.log.lock().unwrap_or_else(|e| {
            let mut writer = e.into_inner();
            writer.held = Held::default();
            writer
        })
    }

    /// The log, its write index caught up from its tail ([`Held`]), and
    /// whether that fold began again from the top.
    fn caught_up(&self) -> Result<(std::sync::MutexGuard<'_, Writer>, bool), RailError> {
        let mut guard = self.log();
        let log = &mut *guard;
        let restarted = log.held.catch_up(&log.oplog, &self.namespace)?;
        Ok((guard, restarted))
    }

    /// The acts in apply order under `seed`, with gaps and their line numbers, from the kept fold caught up first
    /// (never older than the file).
    pub fn admission(&self, seed: &Roster) -> Result<Arc<Admission>, RailError> {
        let (mut guard, _) = self.caught_up()?;
        Ok(self.reading(&mut guard, seed).clone())
    }

    fn reading<'a>(&self, writer: &'a mut Writer, seed: &Roster) -> &'a Arc<Admission> {
        let held = &mut writer.held;
        let (fold, kept) = held.derived.fold(&held.lines, &held.passed, seed, &self.namespace);
        match kept {
            true => tracing::debug!(namespace = %self.namespace, "ring rail: admission answered from the kept fold"),
            false => tracing::debug!(namespace = %self.namespace, "ring rail: admission folded from the lines held"),
        }
        fold
    }

    /// What this node can honestly claim to need nothing below, per actor (~600 bytes); see [`DigestFold`]. Its trace
    /// line is what scale.rs counts.
    pub fn digest(&self) -> Result<Digest, RailError> {
        let (mut log, restarted) = self.caught_up()?;
        tracing::debug!(namespace = %self.namespace, restarted, "ring rail: digest caught up with the log");
        Ok(log.held.digest.digest())
    }

    /// The hash of the verified lines held ([`DigestFold::same`]), from the same caught-up fold as [`Self::digest`],
    /// under one lock; no copy is kept here.
    pub fn same(&self) -> Result<Same, RailError> {
        let (mut log, restarted) = self.caught_up()?;
        tracing::debug!(namespace = %self.namespace, restarted, "ring rail: digest caught up with the log");
        Ok(log.held.digest.same())
    }

    /// The group's register from `seed` ([`crate::register::register_of`]), from the kept fold; true when answered from
    /// the register kept since last call.
    pub(crate) fn folded(&self, seed: &Roster) -> Result<(crate::register::Register, bool), RailError> {
        let (mut guard, _) = self.caught_up()?;
        let held = &mut guard.held;
        if let Some((_, register)) = held.derived.standing.as_ref().filter(|(from, _)| from == seed) {
            return Ok((register.clone(), true));
        }
        // The interpreter reads every line held (G2), as `Held` kept them.
        let (fold, _) = held.derived.fold(&held.lines, &held.passed, seed, &self.namespace);
        let register = crate::register::register_of(fold.membership(), &held.removes, &self.namespace);
        held.derived.standing = Some((seed.clone(), register.clone()));
        Ok((register, false))
    }

    /// The `Remove` acts `actor` signed, as [`Held`] keeps them: a leave,
    /// which its leaver's round tells (#190).
    pub(crate) fn removes_by(&self, actor: &str) -> Result<Vec<Op<SignedOp>>, RailError> {
        let (log, _) = self.caught_up()?;
        let theirs = log.held.removes.iter().filter(|op| op.actor == actor);
        Ok(theirs.cloned().collect())
    }

    /// Every op held that `theirs` lacks, up to `budget_bytes`, author-blind; returns `(ops, more)` (see
    /// [`ops_missing_from_within`]). Budget: the caller's.
    pub fn ops_missing_from_within(
        &self,
        theirs: &Digest,
        budget_bytes: usize,
    ) -> Result<(Vec<Op<SignedOp>>, bool), RailError> {
        let (mut guard, restarted) = self.caught_up()?;
        let log = &mut *guard;
        tracing::debug!(namespace = %self.namespace, restarted, "ring rail: digest caught up with the log");
        let newest = log.held.newest.iter().map(|(actor, n)| (actor.as_str(), n.seq));
        if log.held.digest.missing_nothing(theirs, newest) {
            tracing::debug!(namespace = %self.namespace, "ring rail: offer answered unread, the peer's digest is ours");
            return Ok((Vec::new(), false));
        }
        let bounded = Bounded::of(budget_bytes);
        let kept = log.held.derived.offer.as_ref();
        if let Some((_, _, answer)) = kept.filter(|(d, b, _)| d == theirs && Some(*b) == bounded) {
            tracing::debug!(namespace = %self.namespace, "ring rail: offer answered from the one kept for this digest");
            return Ok(answer.clone());
        }
        let (ops, _) = log.oplog.read_all_with_skips().map_err(io)?;
        tracing::debug!(namespace = %self.namespace, lines = ops.len(), "ring rail: offer folded from the whole log");
        let verifier = Checked(&log.held.passed);
        let answer = ops_missing_from_within(&ops, &self.namespace, &verifier, theirs, budget_bytes);
        if let Some(bounded) = bounded {
            log.held.derived.offer = Some((theirs.clone(), bounded, answer.clone()));
        }
        Ok(answer)
    }

    /// Appends a batch of peer ops not already held; returns how many were new. One append, held ids from the write
    /// index, so catch-up never rereads the log.
    pub fn ingest_all(&self, ops: &[Op<SignedOp>]) -> Result<usize, RailError> {
        if ops.is_empty() {
            return Ok(0);
        }
        let (mut guard, _) = self.caught_up()?;
        self.ingest_locked(&mut guard, ops)
    }

    fn ingest_locked(&self, log: &mut Writer, ops: &[Op<SignedOp>]) -> Result<usize, RailError> {
        let mut batch = std::collections::BTreeSet::new();
        let mut fresh: Vec<Op<SignedOp>> = Vec::new();
        for op in ops {
            // Dedupes within the batch too, by the content-derived id (U2), held once a line verified; else by id and
            // signature, so forgeries never stand in (#189).
            let line = (derive_id(op, &self.namespace), op.kind.sig.clone());
            if !log.held.ids.contains(&line.0) && !log.held.forged.contains(&line) && batch.insert(line) {
                fresh.push(op.clone());
            }
        }
        let count = fresh.len();
        tracing::debug!(namespace = %self.namespace, offered = ops.len(), fresh = count, "ring rail: new peer lines to ingest");
        if count > 0 {
            log.oplog.append_all(&fresh).map_err(io)?;
            log.held.after_write(&log.oplog, &self.namespace);
        }
        Ok(count)
    }

    /// Seconds until `actor` may write a data line at `now`, `an_hour` an hour; `None` when it may now.
    pub fn paced(&self, actor: &str, now: i64, an_hour: u32) -> Result<Option<u64>, RailError> {
        let (log, _) = self.caught_up()?;
        Ok(log.held.recent.get(actor).and_then(|r| r.paced(now, an_hour)))
    }

    pub fn roster_file(&self) -> Result<Roster, RailError> {
        Ok(self.seed()?.unwrap_or_default())
    }

    /// The roster file as the group's seed: `None` when there is no file, so the register says no seed rather than an
    /// empty roster (ARCH 6).
    pub fn seed(&self) -> Result<Option<Roster>, RailError> {
        let path = self.roster_path();
        let bad = |e: &dyn std::fmt::Display| RailError::Io(format!("{}: {e}", path.display()));
        match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).map(Some).map_err(|e| bad(&e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(bad(&e)),
        }
    }

    pub fn set_roster(&self, roster: &Roster) -> Result<(), RailError> {
        let _guard = self.log();
        std::fs::create_dir_all(&self.dir).map_err(io)?;
        let raw = serde_json::to_string_pretty(roster).map_err(io)?;
        std::fs::write(self.roster_path(), raw).map_err(io)
    }
}

/// The journal's I/O refusal, in `e`'s words.
fn io(e: impl ToString) -> RailError {
    RailError::Io(e.to_string())
}

/// The wall clock in Unix seconds: the one place the write side reads it.
/// Unreadable is named, never defaulted (ROOT_CAUSE_FIXES C4).
#[expect(clippy::disallowed_methods, reason = "the write side's clock adapter")]
pub(crate) fn now_unix(namespace: &str) -> Result<i64, RailError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .map_err(|why| {
            tracing::warn!(target: "rail:door", ns = %namespace, %why,
                "append refused — the wall clock is unreadable");
            RailError::Clock
        })
}

impl svrngs_core::Store for RingJournal {
    type Error = RailError;

    fn append_with<R>(
        &self,
        actor: &str,
        f: impl FnOnce(svrngs_core::Held<'_>) -> (Option<svrngs_core::Authored>, R),
    ) -> Result<R, RailError> {
        let (mut guard, _) = self.caught_up()?;
        let (authored, answer) = guard.decide(actor, f);
        if let Some(lines) = authored {
            guard.apply(&self.namespace, lines)?;
        }
        Ok(answer)
    }
}

impl Writer {
    fn decide<R>(&mut self, actor: &str, f: impl FnOnce(svrngs_core::Held<'_>) -> R) -> R {
        let tip = self.held.newest.get(actor).map(|n| svrngs_core::Tip {
            seq: n.seq,
            lines: n.lines.clone(),
        });
        // The commit takes the kept fold and hands it back, extended or as it was, so nothing copies it.
        let kept = self.held.derived.kept.take();
        let gaps = self.held.lines.gaps();
        f(svrngs_core::Held {
            acts: &self.held.lines.acts,
            skipped: &gaps,
            tip,
            verifier: &Checked(&self.held.passed),
            kept,
            recent: self.held.recent.get(actor),
        })
    }
    fn apply(&mut self, ns: &str, authored: Authored) -> Result<(), RailError> {
        let (gaps, before) = (self.held.lines.gaps(), self.held.lines.acts.len());
        if authored.lines().is_empty() {
            self.held.derived.kept = authored.after();
            return Ok(());
        }
        self.oplog.append_all(authored.lines()).map_err(io)?;
        self.held.after_write(&self.oplog, ns);
        for op in authored.lines() {
            tracing::debug!(namespace = %ns, id = %op.id, actor = %op.actor,
                seq = op.kind.seq, "ring rail: appended by commit");
        }
        // The commit's own fold with its lines in it: the one kept next, when
        // they alone entered. A torn line their append ended is read anew.
        let lines = &self.held.lines;
        if (lines.acts.len(), lines.gaps()) == (before + authored.lines().len(), gaps) {
            self.held.derived.kept = authored.after();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "journal_tests.rs"]
mod tests;
