// SPDX-License-Identifier: AGPL-3.0-or-later
//! The runtime: sole owner of each group's journal, projections and writes. Adapters (svrngs-node) use its queries and
//! `commit`, never a journal.

#![deny(unsafe_code)]

pub use svrngs_core::*;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
#[expect(
    clippy::disallowed_types,
    reason = "the open-journal map; an actor per journal replaces it (DESIGN §5)"
)]
use std::sync::{Arc, Mutex};

// The one type the core does NOT re-export: it is the writer, and nothing
// above this crate opens a journal directly.
use crate::oplog::Oplog;

/// A namespace names a directory, so it may only be a plain name.
pub fn valid_namespace(ns: &str) -> bool {
    let plain = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_');
    !ns.is_empty() && ns.len() <= 64 && ns.bytes().all(plain)
}

/// Every ring this node holds, as a directory: the one place the literal `rings` is spelled (ARCH §10.6).
fn rings_root(root: &Path) -> PathBuf {
    root.join("rings")
}

/// `<root>/rings/<namespace>/`, for a caller with only a root and a name; a [`RingJournal`] holder uses its `dir`,
/// which also checks the namespace.
fn ring_dir(root: &Path, namespace: &str) -> PathBuf {
    rings_root(root).join(namespace)
}

// ── The rail's storage ───────────────────────────────────────

/// Every ring namespace held and the one signing key. Journals open on first touch and are kept, so the append lock is
/// per namespace.
pub struct RingRail {
    root: PathBuf,
    signer: Arc<SigningKey>,
    #[expect(
        clippy::disallowed_types,
        reason = "the open-journal map; an actor per journal replaces it (DESIGN §5)"
    )]
    open: Mutex<BTreeMap<String, Arc<RingJournal>>>,
    /// Told a group's name after its journal changes, written here or
    /// ingested from a peer. The node owns the reactions to that change.
    on_write: OnceLock<Teller>,
    /// This computer's bounds, its `bounds.json` read once by the node; the design's when never set.
    bounds: OnceLock<Bounds>,
}

/// What [`RingRail::on_write`] tells.
type Teller = Box<dyn Fn(&str) + Send + Sync>;

impl RingRail {
    #[expect(clippy::disallowed_types, reason = "the open-journal map")]
    pub fn new(root: impl Into<PathBuf>, signer: Arc<SigningKey>) -> Self {
        Self {
            root: root.into(),
            signer,
            open: Mutex::new(BTreeMap::new()),
            on_write: OnceLock::new(),
            bounds: OnceLock::new(),
        }
    }

    /// `tell` told each group's name after its journal takes an act; one
    /// teller, the first set, for the rail's life.
    pub fn on_write(&self, tell: impl Fn(&str) + Send + Sync + 'static) {
        if self.on_write.set(Box::new(tell)).is_err() {
            tracing::warn!("ring rail: a second teller of writes refused; the first is kept");
        }
    }

    /// `bounds` kept as this computer's for the rail's life; a second refused, the first kept.
    pub fn bounded(&self, bounds: Bounds) {
        if self.bounds.set(bounds).is_err() {
            tracing::warn!("ring rail: second bounds refused; the first are kept");
        }
    }

    /// This computer's bounds: its own, else the design's.
    pub fn bounds(&self) -> Bounds {
        self.bounds.get().copied().unwrap_or_default()
    }

    fn wrote(&self, namespace: &str) {
        if let Some(tell) = self.on_write.get() {
            tell(namespace);
        }
    }

    pub fn signer(&self) -> &SigningKey {
        self.signer.as_ref()
    }

    /// The root this rail journals under, where the command finds its
    /// groups' files.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every namespace with a journal, read from disk, not the open map: at boot nothing is open yet, and replication
    /// needs the list. No `rings/` is empty.
    pub fn namespaces(&self) -> Result<Vec<String>, RailError> {
        namespaces_in(&self.root)
    }

    /// The journal for one namespace, opening it if this is the first touch.
    pub(crate) fn journal(&self, namespace: &str) -> Result<Arc<RingJournal>, RailError> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = open.get(namespace) {
            return Ok(existing.clone());
        }
        let journal = Arc::new(RingJournal::open(&self.root, namespace)?);
        open.insert(namespace.to_string(), journal.clone());
        Ok(journal)
    }
}

/// Every ring namespace under `root`, without a [`RingRail`]: a lister needs no signer, and `rings` keeps one spelling
/// (ARCH §10.6).
pub fn namespaces_in(root: &Path) -> Result<Vec<String>, RailError> {
    let dir = rings_root(root);
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(RailError::Io(format!("{}: {e}", dir.display()))),
    };
    let mut out: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        // A directory whose name this build would refuse to open is not a
        // namespace — skip it rather than surfacing a path we cannot use.
        .filter(|name| valid_namespace(name))
        .collect();
    out.sort();
    Ok(out)
}

/// The runtime's whole surface for adapters: queries, `commit`, and the
/// replication port. No adapter holds a journal.
///
/// ```
/// use std::sync::Arc;
/// fn reads(r: &svrngs_runtime::RingRail) -> Result<Arc<svrngs_runtime::Admission>, svrngs_runtime::RailError> {
///     r.admission("g")
/// }
/// ```
/// ```compile_fail
/// fn reads(r: &svrngs_runtime::RingRail) {
///     let _ = r.journal("g");
/// }
/// ```
impl RingRail {
    /// The group's admitted acts, from the fold its journal keeps of every line it holds, gaps carried; shared with
    /// the journal, never copied.
    pub fn admission(&self, namespace: &str) -> Result<std::sync::Arc<Admission>, RailError> {
        let journal = self.journal(namespace)?;
        journal.admission(&journal.roster_file()?)
    }

    /// Decides `command` under the group's write lock and writes what it asks
    /// for, signed by this computer at the clock's time.
    pub fn commit<C: Command>(
        &self,
        namespace: &str,
        command: &C,
    ) -> Result<Result<Recorded, Refused<C::Refusal>>, RailError> {
        let journal = self.journal(namespace)?;
        let roster = journal.roster_file()?;
        let author = Author {
            signer: self.signer(),
            roster: &roster,
            namespace,
            now: now_unix(namespace)?,
            data_an_hour: self.bounds().data_an_hour.get(),
        };
        let done = svrngs_core::commit(&*journal, command, &author);
        if matches!(&done, Ok(Ok(recorded)) if !recorded.is_empty()) {
            self.wrote(namespace);
        }
        done
    }

    /// [`Self::commit`], with standing nowhere as [`RailError::NotInRoster`] and an older svrngs's group as
    /// [`RailError::Older`]; the rest is the command's.
    pub fn commit_said<C: Command>(
        &self,
        namespace: &str,
        command: &C,
    ) -> Result<Result<Recorded, C::Refusal>, RailError> {
        match self.commit(namespace, command)? {
            Ok(recorded) => Ok(Ok(recorded)),
            Err(Refused::Command(why)) => Ok(Err(why)),
            Err(Refused::NoStanding) => Err(RailError::NotInRoster {
                actor: actor_of(self.signer()),
                namespace: namespace.to_string(),
            }),
            Err(Refused::Older) => Err(RailError::Older),
            Err(Refused::Uncounted(why)) => Err(RailError::Rejected(why.to_string())),
            Err(Refused::Paced { retry_after }) => Err(RailError::Paced { retry_after }),
        }
    }

    /// Seconds until this computer may write a data line in `namespace`, by the reading `commit` refuses by; `None` when
    /// it may now.
    pub fn paced(&self, namespace: &str) -> Result<Option<u64>, RailError> {
        let (me, now) = (actor_of(self.signer()), now_unix(namespace)?);
        self.journal(namespace)?
            .paced(&me, now, self.bounds().data_an_hour.get())
    }

    /// This computer's newest `Invite` naming link key `link`: its group, and for a device link the person it adds a
    /// device of (bash-devices).
    pub fn invite_for(&self, link: &str) -> Result<Option<(String, OpId, Option<Person>)>, RailError> {
        let me = actor_of(self.signer());
        for namespace in self.namespaces()? {
            // The lines it skipped reach only the admission's gaps, which no
            // invite reads.
            let admission = self.admission(&namespace)?;
            if let Some((id, invite)) = admission.newest_invite(&me, link) {
                let of = invite.device_of.as_deref();
                let m = admission.membership();
                let person = of.and_then(|f| m.person_of(f)).map(|(_, p)| p.clone());
                tracing::debug!(target: "register", namespace, invite = %id, ?of, ?person,
                    "runtime: this computer's newest Invite naming the link's key, and a device link's person");
                return Ok(Some((namespace, id.clone(), person)));
            }
        }
        Ok(None)
    }

    /// This computer's current invitation, not the newest for an old link key.
    pub fn current_invite(&self, namespace: &str) -> Result<Option<(OpId, svrngs_core::Invited)>, RailError> {
        Ok(self.admission(namespace)?.current_invite(&actor_of(self.signer())))
    }

    /// The `Remove` acts this computer signed in `namespace`: its leave, once
    /// it left (#190).
    pub fn own_removes(&self, namespace: &str) -> Result<Vec<Op<SignedOp>>, RailError> {
        self.journal(namespace)?.removes_by(&actor_of(self.signer()))
    }

    /// The group's directory, where the command keeps its own files.
    pub fn group_dir(&self, namespace: &str) -> Result<PathBuf, RailError> {
        Ok(self.journal(namespace)?.dir().to_path_buf())
    }

    /// Keeps `roster` as the group's seed: founding or joining a group.
    pub fn set_seed(&self, namespace: &str, roster: &Roster) -> Result<(), RailError> {
        self.journal(namespace)?.set_roster(roster)
    }

    pub fn digest(&self, namespace: &str) -> Result<Digest, RailError> {
        self.journal(namespace)?.digest()
    }

    pub fn same(&self, namespace: &str) -> Result<Same, RailError> {
        self.journal(namespace)?.same()
    }

    pub fn ops_missing_from_within(
        &self,
        namespace: &str,
        theirs: &Digest,
        budget_bytes: usize,
    ) -> Result<(Vec<Op<SignedOp>>, bool), RailError> {
        self.journal(namespace)?.ops_missing_from_within(theirs, budget_bytes)
    }

    pub fn ingest_all(&self, namespace: &str, ops: &[Op<SignedOp>]) -> Result<usize, RailError> {
        let taken = self.journal(namespace)?.ingest_all(ops)?;
        if taken > 0 {
            self.wrote(namespace);
        }
        Ok(taken)
    }

    /// Every line from the network, each writer's as this computer's bound allows now (`Taking`): taken, and left.
    pub fn ingest_offered(&self, namespace: &str, ops: &[Op<SignedOp>]) -> Result<(usize, usize), RailError> {
        let now_ms = journal::now_unix(namespace)?.saturating_mul(1_000);
        let (taken, left) = self.journal(namespace)?.ingest_offered(ops, now_ms, self.bounds())?;
        if taken > 0 {
            self.wrote(namespace);
        }
        Ok((taken, left))
    }

    /// Writers in `namespace` whose last offer here was taken only in part: their lines arrive late.
    pub fn late(&self, namespace: &str) -> Result<std::collections::BTreeSet<String>, RailError> {
        self.journal(namespace)?.late()
    }
}

/// A group's directory under `root`, without a runtime: the command lists the
/// groups a computer keeps before it starts one.
pub fn group_dir_in(root: &Path, namespace: &str) -> Result<PathBuf, RailError> {
    Ok(RingJournal::open(root, namespace)?.dir().to_path_buf())
}

// ── The journal on disk ──────────────────────────────────────

// `RingJournal` lives in a sibling file for size (ARCH §3.1), re-exported so `commonwealth_rail::RingJournal` is
// unchanged.
mod journal;
pub(crate) mod oplog;
pub(crate) use journal::{now_unix, RingJournal};
pub mod register;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_queries;
#[cfg(test)]
mod tests_write_index;
