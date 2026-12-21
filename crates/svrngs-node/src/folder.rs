// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's synced folders' bytes in the iroh-blobs store, served only to dialers whose group places the hash, fetched
//! verified (PLAN §2; #115, #119).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::Metadata;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use iroh_blobs::api::blobs::{AddPathOptions, ImportMode};
use iroh_blobs::api::remote::GetProgressItem;
use iroh_blobs::api::{proto::Bitfield, Store, TempTag};
use iroh_blobs::protocol::{GetRequest, ERR_INTERNAL, ERR_LIMIT};
use iroh_blobs::provider::events::{
    AbortReason, ConnectMode, EventMask, EventResult, EventSender, ObserveMode, ProviderMessage,
    RequestMode, RequestUpdate, ThrottleMode,
};
use iroh_blobs::store::fs::{options::Options, FsStore};
use iroh_blobs::store::{GcConfig, ProtectCb, ProtectOutcome};
use iroh_blobs::{BlobFormat, Hash};
use n0_future::StreamExt as _;
use std::convert::Infallible;

use svrngs_core::{Command, ContentHash, Digest, Placed, Recorded, Runs};
use tokio::sync::{mpsc, oneshot, watch, Notify};

use crate::door::Door;
use crate::iroh::{key_actor, Alpn, Conns, Unsent};
use crate::node::{Host, ANSWER_WITHIN};

#[path = "blob.rs"]
mod blob;
#[path = "carried.rs"]
pub(crate) mod carried;
#[path = "check.rs"]
pub mod check;
pub use carried::shelve;
pub(crate) use carried::{bring, yes};
#[path = "confined.rs"]
mod confined;
#[path = "lent.rs"]
pub(crate) mod lent;
#[path = "pace.rs"]
mod pace;
#[path = "pacing.rs"]
mod pacing;
pub(crate) use pacing::Waits;
#[path = "swarm.rs"]
mod swarm;
#[path = "synced.rs"]
mod synced;
pub(crate) use synced::Conflict;

/// How long a holder that missed [`ANSWER_WITHIN`] is taken as asleep, asked last (syp-4 f); the one decider of who is
/// asleep.
const ASLEEP_FOR: Duration = Duration::from_secs(60);

/// How often the store asks whether what it keeps has changed, and drops
/// what it no longer keeps if so (syp-4 b).
const SWEEP: Duration = Duration::from_secs(1);

/// A group's record of what it holds here: a tag `ours/<group>/<hash>`, set only as its own sync, fetch or
/// app put the hash here.
const OURS: &str = "ours/";

/// The first tag name past every [`OURS`] one.
const OURS_END: &str = "ours0";

/// The tag that records `hash` held here for `group`.
fn ours(group: &str, hash: Hash) -> String {
    format!("{OURS}{group}/{hash}")
}

/// What the store's sweep asks the node: what to keep, or `None` to keep
/// everything this time.
type KeepAsk = oneshot::Sender<Option<HashSet<Hash>>>;

/// The store's sweep's ask of what to keep, sent to [`Folders::keeper`];
/// a sweep told nothing keeps everything.
fn protect(ask_keep: mpsc::UnboundedSender<KeepAsk>) -> ProtectCb {
    Arc::new(move |live| {
        let (tx, rx) = oneshot::channel();
        ask_keep.send(tx).ok();
        Box::pin(async move {
            let Ok(Some(keep)) = rx.await else {
                return ProtectOutcome::Abort;
            };
            live.extend(keep);
            ProtectOutcome::Continue
        })
    })
}

#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("the folder {0} cannot be read: {1}")]
    Read(PathBuf, std::io::Error),
    #[error("the store refused {0}: {1}")]
    Store(PathBuf, String),
    #[error("the record refused the folder: {0}")]
    Record(String),
    #[error("the record of the group {0} cannot be read here: {1}")]
    Unread(String, String),
    #[error("this computer does not stand in the group {0}")]
    NotStanding(String),
    #[error("{0} cannot be read, so nothing it keeps is synced: {1}")]
    Kept(PathBuf, String),
    #[error("{0} is not synced: one directory keeps one group's folder, and this folder or this directory is kept already")]
    Synced(PathBuf),
    #[error("{0} is not a folder this computer shares")]
    NotShared(PathBuf),
    #[error("{0} has one version now, so there is nothing to choose")]
    Settled(String),
    #[error("this computer is writing a lot, so its changes wait {0} seconds and then go as one")]
    Paced(u64),
    #[error("{0} is gone from this computer, as when its disk is unplugged, so nothing was deleted for the group: plug it back in, or stop sharing the folder")]
    Vanished(PathBuf),
}

/// This computer's folders and its fetches' memory: one per node.
#[derive(Clone)]
pub struct Folders {
    store: Store,
    /// The most bytes the store holds inline, as it was opened with:
    /// [`Self::take`] reads a file that small itself.
    inline: u64,
    /// The journals, the endpoint, this computer's key, and who stands
    /// where ([`Host::standings`]): the round's, read here too.
    pub(crate) host: Arc<Host>,
    pub(crate) nudge: Arc<Notify>,
    pub(crate) data_dir: PathBuf,
    /// Where a group's folder is placed: `~/svrngs`, read from `$HOME` once at the edge so no test places one in the
    /// person's own; none with no home.
    pub(crate) places: Option<PathBuf>,
    /// The directories this computer syncs (syp-4 e), written by `both_ways`
    /// alone.
    syncing: watch::Sender<synced::Syncing>,
    /// When each holder last did not answer.
    unanswered: watch::Sender<BTreeMap<String, Instant>>,
    /// Each group's layout as last read, with the record state it was read
    /// at (perf-2 c).
    layouts: watch::Sender<BTreeMap<String, Layout>>,
    /// Each group's acts taken since the node started, counted by the
    /// rail's teller: a synced directory's loop waits on its group's
    /// (perf-2 d).
    pub(crate) woken: watch::Sender<BTreeMap<String, u64>>,
    /// What apps placed, by hash and group, and when each lapses (blob.rs).
    carried: watch::Sender<blob::Carried>,
    /// The tag of each put carried since the keeper last took them, held from the store's sweep until the keeper's next
    /// answer (blob.rs `put`).
    fresh: watch::Sender<Vec<TempTag>>,
    /// How many files no member gave, by each folder's writer (synced.rs).
    waiting: watch::Sender<synced::Waiting>,
    /// Each synced directory's loop, by group and folder: its stop and its task, so stopping waits for it to end.
    loops: watch::Sender<synced::Loops>,
    /// The directories whose last step was refused, the directory itself gone or unreadable (synced.rs `step`).
    vanished: watch::Sender<BTreeSet<PathBuf>>,
    /// The directories whose changes wait, and why (pacing.rs `Waits`), for the home page.
    waits: watch::Sender<BTreeMap<PathBuf, pacing::Waits>>,
    /// Each person's app writes' and reads' due time, by group, app, first
    /// key and budget (carried.rs `Folders::refill`).
    sealed: watch::Sender<BTreeMap<(Asker, &'static str), i64>>,
    /// How many subscriptions each person has opened of an app here
    /// (carried.rs `SUBSCRIPTIONS_MOST`).
    pub(crate) opened: watch::Sender<BTreeMap<Asker, u64>>,
    /// The door's reads of a lend's answers and their grants (lent.rs).
    answers: watch::Sender<lent::Answers>,
    /// Each lender whose path was not direct: until when it rests, and the wait it rested (lent.rs `takes_hash`).
    resting: watch::Sender<BTreeMap<String, (Instant, Duration)>>,
    /// A group fetch waits, a duplicate background playback fetch skips ([`Folders::hold`]).
    fetching: watch::Sender<BTreeSet<FetchKey>>,
    /// The starter pack as last read, or why not (pack.rs `kept`): what Add an app offers beside svrngs's own apps.
    pub(crate) pack: watch::Sender<crate::pack::Held>,
}

/// A group, an app of it, and a person's first key.
pub(crate) type Asker = (String, String, String);

/// A group's synced files and app runs where its record places them, with the record's digest: re-read only when the
/// digest moved ([`Folders::layout`]).
#[derive(Clone)]
struct Layout {
    at: Digest,
    placed: Arc<[Placed]>,
    runs: Arc<Runs>,
    hashes: Arc<HashSet<ContentHash>>,
    /// Keys whose lines wait on lines not held here ([`svrngs_core::Admission::awaiting`]): none of their files leaves.
    awaiting: Arc<BTreeSet<String>>,
}

/// A file found under a synced directory: its path under it, where it is,
/// and its metadata then.
type Found = (String, PathBuf, std::fs::Metadata);

/// What the store's keep is read from: each synced group's digest, each synced dir's kept state by size and mtime, and
/// app placements not lapsed.
type ReadAt = (
    Vec<(String, Digest)>,
    Vec<(PathBuf, u64, std::time::SystemTime)>,
    BTreeSet<Hash>,
);

impl Folders {
    /// The store under `data_dir/blobs`, its sweep and provider; a group's folder placed under `places`. The node shuts
    /// the store; the sweep ends with it.
    pub(crate) async fn start(
        (data_dir, places): (&Path, Option<PathBuf>),
        host: Arc<Host>,
        nudge: Arc<Notify>,
    ) -> Result<(Self, (Store, EventSender, Conns), FsStore, DoorIn), String> {
        // The sweep runs on the store's own runtime and asks this node what
        // to keep ([`protect`]), answered by its keeper ([`Self::keeper`]).
        let (ask_keep, keep_asked) = mpsc::unbounded_channel::<KeepAsk>();
        let root = data_dir.join("blobs");
        let mut options = Options::new(&root);
        options.gc = Some(GcConfig {
            interval: SWEEP,
            add_protected: Some(protect(ask_keep)),
        });
        let inline = options.inline.max_data_inlined;
        let fs = FsStore::load_with_opts(root.join("blobs.db"), options)
            .await
            .map_err(|e| format!("the blob store: {e}"))?;
        let store: Store = (*fs).clone();
        // Nothing else of the folders' is tagged since syp-4 (b): a tag a spike's take left would keep its version
        // past every layout.
        let (tags, gone) = (store.tags(), |e| format!("the blob store's tags: {e}"));
        let lends_to_ours = tags.delete_range(lent::LEND_END..OURS).await;
        let untagged = tags.delete_range(..lent::LEND).await.map_err(gone)?
            + lends_to_ours.map_err(gone)?
            + tags.delete_range(OURS_END..).await.map_err(gone)?;
        let folders = Folders {
            store: store.clone(),
            inline,
            host,
            nudge,
            data_dir: data_dir.to_path_buf(),
            places,
            syncing: watch::Sender::new(synced::syncing_in(data_dir)),
            unanswered: watch::Sender::new(BTreeMap::new()),
            layouts: watch::Sender::new(BTreeMap::new()),
            woken: watch::Sender::new(BTreeMap::new()),
            carried: watch::Sender::new(BTreeMap::new()),
            fresh: watch::Sender::new(Vec::new()),
            waiting: watch::Sender::new(BTreeMap::new()),
            loops: watch::Sender::new(BTreeMap::new()),
            vanished: watch::Sender::new(BTreeSet::new()),
            waits: watch::Sender::new(BTreeMap::new()),
            sealed: watch::Sender::new(BTreeMap::new()),
            opened: watch::Sender::new(BTreeMap::new()),
            answers: Default::default(),
            resting: Default::default(),
            fetching: Default::default(),
            pack: watch::Sender::new(crate::pack::first()),
        };
        folders.placed_again().await;
        tracing::info!(target: "folder", untagged, "folder: the store is open");
        let stopping = folders.host.stopping.clone();
        // A debug build's pack is its checkout's, read once (pack.rs `first`); a release's is asked for again.
        if !cfg!(debug_assertions) {
            let pack = crate::pack::kept(data_dir.to_path_buf(), folders.pack.clone());
            tokio::spawn(stopping.clone().run_until_cancelled_owned(pack));
        }
        tokio::spawn(stopping.run_until_cancelled_owned(folders.clone().keeper(keep_asked)));
        let (door_in, door) = watch::channel(None);
        let blobs = provider(&store, folders.clone(), door);
        Ok((folders, blobs, fs, door_in))
    }

    /// Answers each store sweep with what it keeps, `None` to keep all; a put's tag is let go only here, after the
    /// first ask following its put (`run_gc`).
    async fn keeper(self, mut keep_asked: mpsc::UnboundedReceiver<KeepAsk>) {
        let (mut last, mut read_at, mut let_go) = (None, None, false);
        while let Some(answer) = keep_asked.recv().await {
            // Taken before what is kept is read, so this answer carries each
            // one's put; let go as this ask ends.
            let fresh = self.fresh.send_replace(Vec::new());
            // A sweep reading every group's layout cost each node a whole record's admission a second (syp-4 canary).
            #[expect(
                clippy::disallowed_methods,
                reason = "the sweep's adapter reads when it asks, so a lapse is read against it"
            )]
            let now = Instant::now();
            // A lend's tag let go was marked by the sweep that asked, so this one and the next sweep, though nothing moved.
            let gone = self.ended(now).await;
            if std::mem::replace(&mut let_go, gone) || gone {
                (last, read_at) = (None, None);
            }
            let at = self.read_at(now);
            if at.is_some() && at == read_at {
                tracing::debug!(target: "folder", puts_let_go = fresh.len(), "folder: the store's sweep drops nothing — no record and no directory moved since what it keeps was read");
                answer.send(None).ok();
                continue;
            }
            // Listed before what is kept is read, so a group's tag set since is never dropped.
            let tagged = self.store.tags().list_prefix(OURS).await;
            let tagged = tagged.inspect_err(|e| tracing::warn!(target: "folder", error = %e, "folder: the groups' tags cannot be listed, so none is dropped this time"));
            let tagged: Vec<_> = match tagged {
                Ok(tagged) => tagged.filter_map(Result::ok).collect().await,
                Err(_) => Vec::new(),
            };
            // A layout naming a lend's let-go hash keeps it only under that group's own tag (B22).
            let let_go = self.answers.borrow().let_go.clone();
            let ours = |h: &Hash| !let_go.contains(h) || tagged.iter().any(|t| t.hash == *h);
            let keep: Option<HashSet<Hash>> =
                self.keep(now).map(|k| k.into_iter().filter(ours).collect());
            read_at = at.filter(|_| keep.is_some());
            let sweep = keep.is_some() && keep != last;
            if let Some(kept) = keep.as_ref().filter(|_| sweep) {
                let stale: Vec<_> = tagged.iter().filter(|t| !kept.contains(&t.hash)).collect();
                for tag in &stale {
                    self.store.tags().delete(&tag.name).await.ok();
                }
                tracing::debug!(target: "folder", kept = kept.len(), stale = stale.len(), puts_let_go = fresh.len(), "folder: what the store keeps changed, so it drops every other version, and each group's tag of one");
                // This sweep marked those tags before it asked, so the next drops their bytes.
                last = keep.clone().filter(|_| stale.is_empty());
                read_at = read_at.filter(|_| stale.is_empty());
            }
            answer.send(keep.filter(|_| sweep)).ok();
        }
    }

    /// Every synced file `group`'s record places, read whole only when its digest moved (perf-1 README §9); an
    /// unreadable record is named (#115, #119).
    fn layout(&self, group: &str) -> Result<Layout, FolderError> {
        let unread =
            |e: svrngs_runtime::RailError| FolderError::Unread(group.into(), e.to_string());
        // The digest before the acts, so a layout is never older than the
        // digest it is kept with: an act between the two is read again.
        let at = self.host.rail.digest(group).map_err(unread)?;
        let kept = self.layouts.borrow().get(group).cloned();
        if let Some(kept) = kept.filter(|l| l.at == at) {
            return Ok(kept);
        }
        let admission = self.host.rail.admission(group).map_err(unread)?;
        let (placed, runs): (Arc<[Placed]>, Arc<Runs>) =
            (admission.layout().into(), admission.runs().clone().into());
        let ran =
            (runs.brought.values().chain(runs.said.values())).flat_map(|files| files.values());
        let hashes = Arc::new(placed.iter().map(|p| p.hash).chain(ran.copied()).collect());
        tracing::debug!(target: "folder", namespace = group, placed = placed.len(), "folder: the layout read again, the record having moved");
        let read = Layout {
            at,
            placed,
            runs,
            hashes,
            awaiting: admission.awaiting().into(),
        };
        self.layouts
            .send_modify(|m| drop(m.insert(group.into(), read.clone())));
        Ok(read)
    }

    /// Every file under `from`, by its path under the synced directory; a link is not followed, since it may reach
    /// outside the folder.
    fn walk(from: &Path, from_rel: &str) -> Result<Vec<Found>, FolderError> {
        let mut files = Vec::new();
        let mut walk = vec![from.to_path_buf()];
        while let Some(at) = walk.pop() {
            let entries = std::fs::read_dir(&at).map_err(|e| FolderError::Read(at.clone(), e))?;
            for entry in entries.flatten() {
                let path = entry.path();
                let meta = std::fs::symlink_metadata(&path)
                    .map_err(|e| FolderError::Read(path.clone(), e))?;
                if meta.is_dir() {
                    walk.push(path);
                } else if !meta.is_file() {
                    tracing::debug!(target: "folder", path = %path.display(), "folder: not shared — a link, which may reach outside the folder");
                } else {
                    let rel = as_synced(path.strip_prefix(from).unwrap_or(&path));
                    let rel = match from_rel {
                        "" => rel,
                        _ => format!("{from_rel}/{rel}"),
                    };
                    files.push((rel, path, meta));
                }
            }
        }
        Ok(files)
    }

    /// The files at or under each OS-named path under `dir`: a held file not found is a delete; a save by rename names
    /// both paths.
    fn look_at(
        dir: &Path,
        paths: &BTreeSet<PathBuf>,
    ) -> Result<(Vec<Found>, Vec<String>), FolderError> {
        // The OS names a path as it resolves it (macOS: /private/var for
        // /var), so it is matched against the directory resolved too.
        let real = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let (mut files, mut scopes) = (Vec::new(), Vec::new());
        for path in paths {
            let Some(rel) = [&real, dir].iter().find_map(|d| path.strip_prefix(d).ok()) else {
                continue;
            };
            // As in the walk, every directory between the folder and the path, as many as `rel` has above it, is one, not a link.
            let is_dir = |a: &Path| std::fs::symlink_metadata(a).is_ok_and(|m| m.is_dir());
            let mut between = path.ancestors().skip(1).zip(rel.ancestors().skip(2));
            let linked = between.any(|(a, _)| !is_dir(a));
            let rel = as_synced(rel);
            match std::fs::symlink_metadata(path) {
                Ok(m) if m.is_dir() && !linked => files.extend(Self::walk(path, &rel)?),
                Ok(m) if m.is_file() && !linked => files.push((rel.clone(), path.clone(), m)),
                Ok(_) => {
                    tracing::debug!(target: "folder", path = %path.display(), linked, "folder: not shared — a link or reached through one, which may lead outside the folder")
                }
                Err(_) => {}
            }
            scopes.push(rel);
        }
        Ok((files, scopes))
    }

    /// Copies `path` into the store, not referenced, so old versions stay servable; `None` when the file changed in the
    /// take (perf-2 h; iroh-blobs 0.103).
    async fn take(&self, path: &Path, was: &Metadata) -> Result<Option<TempTag>, FolderError> {
        let read = |e| FolderError::Read(path.to_path_buf(), e);
        let tag = if was.len() <= self.inline {
            let mut bytes = Vec::new();
            let file = std::fs::File::open(path).map_err(read)?;
            file.take(was.len() + 1)
                .read_to_end(&mut bytes)
                .map_err(read)?;
            if bytes.len() as u64 != was.len() {
                return Ok(None);
            }
            self.store.add_bytes(bytes).temp_tag().await
        } else {
            let options = AddPathOptions {
                path: path.to_path_buf(),
                mode: ImportMode::Copy,
                format: BlobFormat::Raw,
            };
            self.store.add_path_with_opts(options).temp_tag().await
        };
        let tag = tag.map_err(|e| FolderError::Store(path.to_path_buf(), e.to_string()))?;
        let now = std::fs::symlink_metadata(path).map_err(read)?;
        let same = now.len() == was.len() && now.modified().ok() == was.modified().ok();
        Ok(same.then_some(tag))
    }

    /// The groups a directory here syncs: only their layouts say what the store keeps. `Err` when the list cannot be
    /// read.
    fn synced_groups(&self) -> Result<BTreeSet<String>, String> {
        let syncing = self.syncing.borrow();
        let kept = syncing
            .as_ref()
            .map_err(|(at, e)| format!("{}: {e}", at.display()))?;
        Ok(kept.keys().map(|(group, _)| group.clone()).collect())
    }

    /// What [`Self::keep`] is read from, cheaply: group digests, kept states' size and mtime (perf-2 f), unlapsed
    /// placements; `None` if any is unreadable.
    fn read_at(&self, now: Instant) -> Option<ReadAt> {
        let groups = self.synced_groups().ok()?;
        let rail = &self.host.rail;
        let digests = groups
            .into_iter()
            .map(|ns| rail.digest(&ns).ok().map(|d| (ns, d)));
        let kept = self.kept_at().ok()?;
        Some((digests.collect::<Option<_>>()?, kept, self.carrying(now)))
    }

    /// What the store keeps: every version a synced layout, carried app, synced dir or unlapsed app placement holds;
    /// `None`, said, when any is unreadable.
    fn keep(&self, now: Instant) -> Option<HashSet<Hash>> {
        let groups = self.synced_groups();
        let groups = groups.inspect_err(|e| tracing::warn!(target: "folder", error = %e, "folder: the store keeps everything — the directories synced here cannot be listed")).ok()?;
        let (mut keep, mut why) = (HashSet::from_iter(self.carrying(now)), None);
        for ns in groups {
            match self.layout(&ns) {
                Ok(read) => keep.extend(read.hashes.iter().map(|h| Hash::from(*h.as_bytes()))),
                Err(e) => why = Some(e),
            }
        }
        match self.held_everywhere() {
            Ok(held) => keep.extend(held.iter().map(|h| Hash::from(*h.as_bytes()))),
            Err(e) => why = Some(e),
        }
        if let Some(why) = why {
            tracing::warn!(target: "folder", %why, "folder: the store keeps everything — what it keeps cannot be read");
            return None;
        }
        Some(keep)
    }

    /// `act` written in `group` alone, and the round nudged; what it
    /// recorded.
    async fn write<C: Command<Refusal = Infallible>>(
        &self,
        act: &C,
        group: &str,
        folder: &str,
        files: usize,
    ) -> Result<Recorded, FolderError> {
        let done = match self.host.rail.commit(group, act) {
            Ok(Ok(done)) => done,
            Ok(Err(svrngs_core::Refused::Paced { retry_after })) => {
                tracing::info!(target: "folder", namespace = group, folder, files, retry_after, "folder: not written — this computer has written its data lines for the hour, so the change waits");
                return Err(FolderError::Paced(retry_after));
            }
            Ok(Err(why)) => {
                tracing::warn!(target: "folder", namespace = group, folder, ?why, "folder: not written — this computer does not stand in the folder's group");
                return Err(FolderError::NotStanding(group.into()));
            }
            Err(e) => return Err(FolderError::Record(e.to_string())),
        };
        tracing::info!(target: "folder", namespace = group, folder, files, "folder: written to the record");
        Ok(done)
    }

    /// `hashes` held here for `group`, by its own sync, fetch or app: tagged ([`OURS`]), so it outlives a
    /// restart.
    async fn ours_in(&self, group: &str, hashes: impl IntoIterator<Item = Hash>) {
        for hash in hashes {
            let set = self.store.tags().set(ours(group, hash), hash).await;
            set.inspect_err(|e| tracing::warn!(target: "folder", %hash, namespace = group, error = %e, "folder: not tagged as held for the group, so not served to it")).ok();
        }
    }

    /// Whether `hash` is held here for `group` ([`Self::ours_in`]); an unread tag is none.
    async fn ours_of(&self, group: &str, hash: Hash) -> bool {
        let tag = self.store.tags().get(ours(group, hash)).await;
        tag.inspect_err(|e| tracing::warn!(target: "folder", %hash, namespace = group, error = %e, "folder: the group's tag cannot be read, so the hash is not held for it")).is_ok_and(|t| t.is_some())
    }

    /// Whether a group `dialer` stands in holds `hash` here and places it (folder, app or placement): the one
    /// rule of who gets a group's bytes.
    async fn serves(&self, hash: Hash, dialer: Option<&str>, now: Instant) -> bool {
        let Some(dialer) = dialer else { return false };
        let groups = self.host.rail.standings().unwrap_or_default();
        for (ns, _) in groups.iter().filter(|(_, m)| m.contains_key(dialer)) {
            if !self.ours_of(ns, hash).await {
                tracing::debug!(target: "folder", namespace = ns, dialer, "folder: not served by this group — its own sync and apps never placed the hash here");
                continue;
            }
            if matches!(self.held(hash, ns, now), blob::Holds::For { .. }) {
                tracing::debug!(target: "folder", namespace = ns, dialer, "folder: the dialer stands in a group an app placed the hash in, not lapsed");
                return true;
            }
            match self.layout(ns) {
                Ok(read) if read.hashes.contains(&ContentHash::from_bytes(hash.into())) => {
                    tracing::debug!(target: "folder", namespace = ns, dialer, "folder: the dialer stands in a group whose synced folder places the hash");
                    return true;
                }
                Ok(_) => {}
                Err(why) => {
                    tracing::warn!(target: "folder", namespace = ns, dialer, %why, "folder: a group the dialer stands in cannot be read, so nothing of it is served")
                }
            }
        }
        false
    }

    /// Make `hash` held here whole for `group`, verified, by parts from its holders at once ([`swarm`]), the lately
    /// silent last. `Ok` names who gave last.
    #[expect(
        clippy::disallowed_methods,
        reason = "the fetch is an adapter: it times what a holder takes, and when one did not answer"
    )]
    async fn download(&self, claim: OneFetch, holders: &[String]) -> Download {
        let OneFetch(_, (ref scope, hash)) = claim;
        let group = scope.as_deref();
        let mut order: Vec<&String> = holders.iter().filter(|k| **k != self.host.actor).collect();
        let lately = self.unanswered.borrow().clone();
        order.sort_by_key(|k| lately.get(*k).is_some_and(|t| t.elapsed() < ASLEEP_FOR));
        let keys: Vec<&str> = order.iter().map(|k| k.as_str()).collect();
        let swarm = swarm::Swarm::new(&keys, &self.host.actor, Instant::now());
        let (mut swarm, mut why, mut from) = (swarm, Vec::new(), None);
        let (told, mut bits) = mpsc::unbounded_channel();
        let (mut observes, mut gets) = (tokio::task::JoinSet::new(), tokio::task::JoinSet::new());
        for (h, key) in order.iter().enumerate() {
            observes.spawn(self.clone().told(hash, (h, key.to_string()), told.clone()));
        }
        loop {
            let local = self.store.observe(hash).await;
            let local =
                local.map_err(|e| vec![(self.host.actor.clone(), format!("the store: {e}"))])?;
            if local.is_complete() {
                // A lend's fetch keeps no group's record: its placement's tag holds it.
                let Some(group) = group else { return Ok(from) };
                // Our own get can fill the store before its answer is read (a tell woke the loop): await it, not `anew`.
                while from.is_none() {
                    match gets.join_next().await {
                        Some(Ok((part, h, Ok(_)))) => {
                            let key: &String = order[h];
                            tracing::debug!(target: "folder", %hash, part, holder = %key, "folder: whole once this fetch's own get was read, so the group's");
                            from = Some(key.clone());
                            self.ours_in(group, [hash]).await;
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
                if from.is_none() && !self.ours_of(group, hash).await {
                    return self.anew(hash, group, &order).await.map(Some);
                }
                tracing::info!(target: "folder", %hash, holder = ?from, "folder: fetched, verified");
                return Ok(from);
            }
            for (part, h, want) in swarm.asks(&local, Instant::now()) {
                let (folders, key) = (self.clone(), order[h].clone());
                tracing::debug!(target: "folder", %hash, part, holder = %key, "folder: a part asked of a holder that holds it, or said nothing");
                let request = GetRequest::blob_ranges(hash, want);
                gets.spawn(async move { (part, h, folders.fetch(&key, request).await) });
            }
            let now = Instant::now();
            let wakes = swarm.wakes(now);
            if gets.is_empty() && wakes.is_none() && swarm.ended() {
                return Err(why);
            }
            // With no get out and nothing to wait for, only a holder saying it holds more can move it, within the bound.
            let wake = wakes.unwrap_or(now + ANSWER_WITHIN);
            tokio::select! {
                Some(Ok((part, h, got))) = gets.join_next() => {
                    let key = order[h];
                    let got = match got {
                        Ok(stats) => {
                            tracing::debug!(target: "folder", %hash, part, holder = %key, payload = stats.payload_bytes_read, "folder: a part fetched, verified");
                            self.unanswered.send_if_modified(|m| m.remove(key).is_some());
                            // Its own holder's verified part makes it the group's, so its parts pass on from now on.
                            if let (None, Some(group)) = (from.replace(key.clone()), group) {
                                self.ours_in(group, [hash]).await;
                            }
                            swarm::Got::Part
                        }
                        Err(Nothing::TurnedAway) => {
                            tracing::debug!(target: "folder", %hash, part, holder = %key, "folder: a holder turned a part away, its queue past its bound; it rests");
                            swarm::Got::TurnedAway
                        }
                        Err(Nothing::Gap(e)) => {
                            tracing::debug!(target: "folder", %hash, part, holder = %key, why = %e, "folder: a holder lacked some of a part; it rests if it told what it holds, else leaves");
                            why.push((key.clone(), e));
                            swarm::Got::Gap
                        }
                        Err(nothing) => {
                            let silent = matches!(nothing, Nothing::Silent);
                            let said = self.gave_nothing(key, nothing, Instant::now());
                            tracing::warn!(target: "folder", %hash, part, holder = %key, why = %said, "folder: a holder gave nothing of what the store lacks; a silent one that tells what it holds rests");
                            why.push((key.clone(), said));
                            if silent { swarm::Got::Silent } else { swarm::Got::Nothing }
                        }
                    };
                    swarm.done(part, h, got, Instant::now());
                }
                Some((h, b)) = bits.recv() => swarm.told(h, b.as_ref(), Instant::now()),
                () = tokio::time::sleep_until(wake.into()) => {
                    if gets.is_empty() && wakes.is_none() {
                        tracing::warn!(target: "folder", %hash, "folder: no holder asked holds what the store lacks");
                        return Err(why);
                    }
                }
            }
        }
    }

    /// Claim the scope and hash before spawning. Dropping the task releases both.
    fn claim(&self, key: &FetchKey) -> Option<OneFetch> {
        let taken = self.fetching.send_if_modified(|f| f.insert(key.clone()));
        tracing::debug!(target: "folder", ?key, taken, "folder: fetch claimed or already in flight");
        taken.then(|| OneFetch(self.fetching.clone(), key.clone()))
    }

    /// A group's bytes can arrive before their tag, so wait for the fetch that owns the tag.
    async fn hold(&self, group: &str, hash: Hash, from: &[String]) -> Download {
        let key = (Some(group.to_string()), hash);
        let mut seen = self.fetching.subscribe();
        loop {
            if let Some(held) = self.claim(&key) {
                return self.download(held, from).await;
            }
            drop(seen.wait_for(|f| !f.contains(&key)).await);
        }
    }

    /// `hash`, held whole here for another group alone, asked whole again of `group`'s holders in turn: never taken as
    /// its own.
    #[expect(
        clippy::disallowed_methods,
        reason = "an adapter: it marks when a holder did not answer"
    )]
    async fn anew(&self, hash: Hash, group: &str, order: &[&String]) -> Result<String, Unheld> {
        tracing::debug!(target: "folder", %hash, namespace = group, "folder: held whole, but not for this group, so asked whole again of its holders");
        let mut why = Vec::new();
        for key in order {
            match self.fetch(key, GetRequest::blob(hash)).await {
                Ok(_) => {
                    tracing::info!(target: "folder", %hash, holder = %key, "folder: fetched whole again for the group, verified");
                    self.ours_in(group, [hash]).await;
                    return Ok(key.to_string());
                }
                Err(nothing) => why.push((
                    key.to_string(),
                    self.gave_nothing(key, nothing, Instant::now()),
                )),
            }
        }
        Err(why)
    }

    /// What `key`, `h` in a fetch's order, says it holds of `hash` each time it grows, sent `told` until the fetch ends.
    async fn told(
        self,
        hash: Hash,
        (h, key): (usize, String),
        told: mpsc::UnboundedSender<(usize, Option<Bitfield>)>,
    ) {
        let Some(peer) = self.host.contact(&key) else {
            told.send((h, None)).ok();
            return;
        };
        // Asked again while the fetch runs: a member refuses until its own group's first part makes the hash its own.
        loop {
            let seen = self.host.transport.observe(&peer, &self.store, hash).await;
            // One silent may hold nothing yet; an older version ends its observe unanswered (upgrade journey), so is unread.
            let mut told_any = false;
            if let Ok(mut seen) = seen {
                while let Some(Ok(bits)) = seen.next().await {
                    tracing::debug!(target: "folder", %hash, holder = %key, ranges = ?bits.ranges, size = bits.size(), "folder: a holder told what it holds, or how it grew");
                    told_any = true;
                    if told.send((h, Some(bits))).is_err() {
                        return;
                    }
                }
            }
            if !told_any {
                tracing::debug!(target: "folder", %hash, holder = %key, "folder: a holder's observe failed or ended untold, so it is asked as the record names it, and observed again");
                told.send((h, None)).ok();
            }
            tokio::time::sleep(ANSWER_WITHIN).await;
        }
    }

    /// What a holder that gave nothing said; one silent is taken as asleep for [`ASLEEP_FOR`] from `at`, new or not.
    fn gave_nothing(&self, key: &str, nothing: Nothing, at: Instant) -> String {
        match nothing {
            Nothing::Said(e) | Nothing::Gap(e) => e,
            Nothing::TurnedAway => "turned away".into(),
            Nothing::Silent => {
                self.unanswered
                    .send_if_modified(|m| m.insert(key.into(), at).is_none());
                format!("did not answer within {ANSWER_WITHIN:?}")
            }
        }
    }

    /// `request` asked of `key`, its dial, first and last byte traced (perf-1); each byte waits [`ANSWER_WITHIN`] after
    /// the last, never the whole file.
    #[expect(
        clippy::disallowed_methods,
        reason = "times the fetch's dial, first byte and last byte for their trace (perf-1); no decision reads it"
    )]
    async fn fetch(
        &self,
        key: &str,
        request: GetRequest,
    ) -> Result<iroh_blobs::get::Stats, Nothing> {
        let t0 = Instant::now();
        let ms = |t: Instant| t.elapsed().as_micros() as f64 / 1000.0;
        // By its key and the relay its group names (relay-in-record), on
        // the connection the transport keeps to it (#177).
        let peer =
            (self.host.contact(key)).ok_or(Nothing::Said("not a computer of the group".into()))?;
        let got = match self.host.transport.get(&peer, &self.store, request).await {
            Ok(got) => got,
            Err(Unsent::Asleep(_)) => return Err(Nothing::Silent),
            Err(e) => return Err(Nothing::Said(format!("the dial: {e}"))),
        };
        let dial_ms = ms(t0);
        let mut got = std::pin::pin!(got.stream());
        let (mut first_ms, mut by) = (None, t0 + ANSWER_WITHIN);
        let done = loop {
            let Ok(next) = tokio::time::timeout_at(by.into(), got.next()).await else {
                break Err(Nothing::Silent);
            };
            match next {
                Some(GetProgressItem::Progress(_)) => {
                    first_ms = first_ms.or(Some(ms(t0)));
                    by = Instant::now() + ANSWER_WITHIN;
                }
                Some(GetProgressItem::Done(stats)) => break Ok(stats),
                Some(GetProgressItem::Error(e)) if e.iroh_error_code() == Some(ERR_LIMIT) => {
                    break Err(Nothing::TurnedAway)
                }
                // A get for ranges its holder lacks fails at the gap (iroh-blobs provider.rs `handle_get`).
                Some(GetProgressItem::Error(e)) if e.iroh_error_code() == Some(ERR_INTERNAL) => {
                    break Err(Nothing::Gap(format!("{e:?}")))
                }
                Some(GetProgressItem::Error(e)) => break Err(Nothing::Said(format!("{e:?}"))),
                None => break Err(Nothing::Said("the get ended without a result".into())),
            }
        };
        tracing::debug!(target: "folder", holder = %key, dial_ms, first_ms, last_ms = ms(t0), ok = done.is_ok(), "folder: the fetch's phases");
        // A turn-away says the holder is busy, not that its connection failed.
        if matches!(done, Err(Nothing::Said(_) | Nothing::Silent)) {
            self.host.transport.let_go(&peer.key, Alpn::Blobs);
        }
        done
    }
}

/// None is playback. Identical bytes do not give two groups the same provenance.
type FetchKey = (Option<String>, Hash);
struct OneFetch(watch::Sender<BTreeSet<FetchKey>>, FetchKey);

impl Drop for OneFetch {
    fn drop(&mut self) {
        self.0.send_if_modified(|f| f.remove(&self.1));
    }
}

/// Each holder asked for a hash and why it gave nothing, or the store's own fault by this computer's key.
type Unheld = Vec<(String, String)>;
/// The last holder who supplied a part, none needed, or why the download failed.
type Download = Result<Option<String>, Unheld>;

/// Why a holder gave nothing of a fetch.
enum Nothing {
    /// No byte within [`ANSWER_WITHIN`] of the ask or of the last byte:
    /// taken as asleep for [`ASLEEP_FOR`].
    Silent,
    /// An answer refused, or a dial that failed, by what it said.
    Said(String),
    /// Its queue past its bound (`RateLimited`): asked again once it rests.
    TurnedAway,
    /// A reset at a gap in what it holds (`ERR_INTERNAL`), by what it said.
    Gap(String),
}

/// The provider: one blob per get, asked of the record for its dialer; writes paced, gets admitted by the uplink's
/// queue ([`pace`]).
#[expect(
    clippy::disallowed_methods,
    reason = "the pace's adapter: it reads the clock at each tick, write and get, and times each get's read of the record"
)]
fn provider(store: &Store, folders: Folders, door: DoorOut) -> (Store, EventSender, Conns) {
    let mask = EventMask {
        connected: ConnectMode::Intercept,
        get: RequestMode::InterceptLog,
        // svrngs never asks a get of many (`hold` asks one blob), so each is refused before it is read.
        get_many: RequestMode::Disabled,
        observe: ObserveMode::Intercept,
        throttle: ThrottleMode::Intercept,
        ..EventMask::DEFAULT
    };
    let (events, mut rx) = EventSender::channel(32, mask);
    let (conns_in, mut accepted) = mpsc::unbounded_channel::<iroh::endpoint::Connection>();
    tokio::spawn(async move {
        let (mut dialers, mut conns) = (BTreeMap::<u64, String>::new(), BTreeMap::new());
        let mut sends = pace::Sends::<
            irpc::channel::oneshot::Sender<EventResult>,
            oneshot::Sender<()>,
        >::new(Instant::now());
        let (ended, mut gets_ended) = mpsc::channel::<u64>(32);
        let mut ticks = tokio::time::interval(pace::TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut said = Instant::now();
        loop {
            let message = tokio::select! {
                message = rx.recv() => match message {
                    Some(message) => message,
                    None => break,
                },
                // Before the get that rides it, so its first write is paced.
                Some(conn) = accepted.recv() => {
                    conns.insert(conn.stable_id() as u64, conn);
                    continue;
                }
                Some(conn) = gets_ended.recv() => {
                    sends.ended(conn);
                    sends.next().into_iter().for_each(|go| _ = go.send(()));
                    continue;
                }
                _ = ticks.tick(), if sends.busy() => {
                    let now = Instant::now();
                    conns.retain(|_, c: &mut iroh::endpoint::Connection| c.close_reason().is_none());
                    sends.measured(conns.iter().filter_map(rtt));
                    for asker in sends.tick(now) {
                        asker.send(Ok(())).await.ok();
                    }
                    sends.next().into_iter().for_each(|go| _ = go.send(()));
                    if now.duration_since(said) >= SENDS_SAID_EVERY {
                        said = now;
                        let (rate, queue, [serving, queued, waiting]) = sends.said();
                        tracing::debug!(target: "folder", rate, ?queue, serving, queued, waiting, "folder: the pace, learned from the uplink's queue");
                    }
                    continue;
                }
            };
            // A get of many never comes here: the mask refuses it.
            let asked = match message {
                ProviderMessage::ClientConnected(c) => {
                    let (conn, id) = (c.inner.connection_id, c.inner.endpoint_id);
                    dialers.extend(id.map(|id| (conn, key_actor(&id))));
                    c.tx.send(Ok(())).await.ok();
                    continue;
                }
                ProviderMessage::ConnectionClosed(c) => {
                    dialers.remove(&c.inner.connection_id);
                    conns.remove(&c.inner.connection_id);
                    sends.closed(c.inner.connection_id);
                    continue;
                }
                ProviderMessage::Throttle(asked) => {
                    let (conn, size) = (asked.inner.connection_id, asked.inner.size);
                    let paced = conns.contains_key(&conn);
                    if let Some(asker) = sends.write(paced, size, asked.tx, Instant::now()) {
                        asker.send(Ok(())).await.ok();
                    }
                    continue;
                }
                ProviderMessage::GetRequestReceived(asked) => asked,
                ProviderMessage::ObserveRequestReceived(asked) => {
                    let (hash, conn) = (asked.inner.request.hash, asked.inner.connection_id);
                    let (dialer, folders) = (dialers.get(&conn).cloned(), folders.clone());
                    tokio::spawn(async move {
                        // Who may not get a hash may not learn what is held of it (B2), refused as a get is (B13); a
                        // lend's checked as it opens (g).
                        let lent = folders.record_check(hash, dialer.as_deref(), None);
                        let shares = lent
                            || folders
                                .serves(hash, dialer.as_deref(), Instant::now())
                                .await;
                        tracing::debug!(target: "folder", %hash, conn, ?dialer, lent, shares, "folder: an observe, told only as a get of the hash would be served");
                        let answer = shares.then_some(()).ok_or(AbortReason::Permission);
                        asked.tx.send(answer).await.ok();
                    });
                    continue;
                }
                _ => continue,
            };
            let hash = asked.inner.request.hash;
            let (conn, request) = (asked.inner.connection_id, asked.inner.request_id);
            // Earliest part first, as the spike's source served its seeders' pulls; the last chunk, asked alone, first of all.
            let ranges = &asked.inner.request.ranges;
            let first = ranges.iter().next().and_then(|r| r.boundaries().first());
            let part = first.map(|c| c.0).filter(|c| *c != u64::MAX).unwrap_or(0);
            let (go, turn) = oneshot::channel();
            match sends.admit(conn, part, go) {
                pace::Admit::Now(go) => _ = go.send(()),
                pace::Admit::Queued => {
                    tracing::debug!(target: "folder", %hash, conn, request, part, queue = ?sends.delay(), "folder: queued by its part — two gets served, or the uplink's queue past its bound");
                }
                pace::Admit::Away => {
                    // The asker goes to another holder, or back here once rested (B5); nothing is said of the hash.
                    tracing::debug!(target: "folder", %hash, conn, request, queue = ?sends.delay(), "folder: turned away — more wait than the pace answers within a get's bound");
                    asked.tx.send(Err(AbortReason::RateLimited)).await.ok();
                    continue;
                }
            }
            // Each get is checked against the record in its own task, so concurrent gets are answered at once (perf-2
            // g).
            let (dialer, folders, ended) =
                (dialers.get(&conn).cloned(), folders.clone(), ended.clone());
            let (path, door) = (conns.get(&conn).cloned(), door.clone());
            tokio::spawn(async move {
                // Dropped only as its connection closed: no get was let in, so none ends.
                if turn.await.is_err() {
                    asked.tx.send(Err(AbortReason::RateLimited)).await.ok();
                    return;
                }
                let t0 = Instant::now();
                // One blob per get, the one `serves` is asked of: ranges past the root's own are refused (`is_blob`).
                let blob = asked.inner.request.ranges.is_blob();
                // A lend's bytes never ride the relay (B4); a pipe the provider was not handed is a test's, direct.
                let root = asked.inner.request.ranges.iter().next();
                let root = root.cloned().unwrap_or_default();
                let lent = folders.lent_of(hash, &root);
                let relayed = path.as_ref().is_some_and(|c| on_relay(&c.paths()));
                // A holder's part of a lend by the record check (g), checked at each get, each one part (B17).
                let carried = lent.is_none()
                    && !relayed
                    && folders.record_check(hash, dialer.as_deref(), Some(&root));
                let via = path.clone().map(crate::iroh::Via);
                let at = via.and_then(|v| v.observe()?.addr);
                let door = door.borrow().clone();
                let shares = match (&lent, dialer.as_deref(), door) {
                    (Some(lend), Some(d), Some(door)) if blob && !relayed => {
                        crate::door::named::admits(&door, lend, d, crate::network::guess(at)).await
                    }
                    (Some(_), ..) => false,
                    (None, ..) => {
                        blob && (carried || folders.serves(hash, dialer.as_deref(), t0).await)
                    }
                };
                let record_ms = t0.elapsed().as_micros() as f64 / 1000.0;
                if !shares {
                    tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges = ?asked.inner.request.ranges, blob, ?lent, relayed, record_ms, "folder: refused — a get past one blob, or no synced folder or app of a group the dialer stands in places the hash, or it lapsed, or a lend's rides the relay");
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                } else {
                    tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges = ?asked.inner.request.ranges, record_ms, "folder: serving — a synced folder or app of a group the dialer stands in places the hash");
                    asked.tx.send(Ok(())).await.ok();
                    let (mut updates, mut last) = (asked.rx, 0);
                    // A lend's get watches its path while it sends, the watch dropped with the get.
                    let switch = path
                        .filter(|_| lent.is_some() || carried)
                        .map(|c| tokio::spawn(switched(c)));
                    let _switch = switch.map(n0_future::task::AbortOnDropHandle::new);
                    while let Ok(Some(update)) = updates.recv().await {
                        let (stats, done) = match update {
                            RequestUpdate::Progress(p) => {
                                last = p.end_offset;
                                continue;
                            }
                            RequestUpdate::Started(_) => continue,
                            RequestUpdate::Completed(c) => (c.stats, true),
                            RequestUpdate::Aborted(a) => (a.stats, false),
                        };
                        tracing::info!(target: "folder", %hash, conn, request, done, last, payload = stats.payload_bytes_sent, other = stats.other_bytes_sent, "folder: sent");
                    }
                }
                ended.send(conn).await.ok();
            });
        }
    });
    (store.clone(), events, conns_in)
}

/// Where the node hands its door to the provider, which asks it who gets a lend's part (B23).
pub(crate) type DoorIn = watch::Sender<Option<Door>>;
type DoorOut = watch::Receiver<Option<Door>>;

/// Whether `paths`' selected path rides the relay.
fn on_relay(paths: &iroh::endpoint::PathList) -> bool {
    paths.iter().any(|p| p.is_selected() && p.is_relay())
}

/// Closes `conn` once its selected path switches to the relay: abort alone let 813 KB cross (§13.4 f, B4).
async fn switched(conn: iroh::endpoint::Connection) {
    let mut paths = std::pin::pin!(conn.paths_stream());
    while let Some(l) = paths.next().await {
        if on_relay(&l) {
            tracing::info!(target: "folder", conn = conn.stable_id(), "folder: a lend's get cut — its path switched to the relay, so its connection is closed");
            return conn.close(0u32.into(), b"switched to the relay");
        }
    }
}

/// Connection `id`, its peer and its RTT on the path iroh selected; `None` while none is.
fn rtt((id, conn): (&u64, &iroh::endpoint::Connection)) -> Option<(u64, pace::Peer, Duration)> {
    let path = conn.paths().iter().find(|p| p.is_selected())?.rtt();
    Some((*id, *conn.remote_id().as_bytes(), path))
}

/// How often the provider says its pace while it serves.
const SENDS_SAID_EVERY: Duration = Duration::from_secs(1);

/// `$HOME`, read here alone, at the edge: the data dir and group folders live under it (svrngs cli.rs `places`). `None`
/// when unset or empty.
pub fn home() -> Option<PathBuf> {
    // Windows sets USERPROFILE, whose ACL is its user's, SYSTEM's and the
    // Administrators' alone, and which `.svrngs` and its secrets inherit.
    let named = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(named)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// The directories this computer keeps in step with `group`'s folders (synced.rs `syncing_in`, the one list), for
/// `/v1/groups`; or why unreadable.
pub(crate) fn dirs_of(data_dir: &Path, group: &str) -> Result<Vec<PathBuf>, String> {
    let kept =
        synced::syncing_in(data_dir).map_err(|(at, why)| format!("{}: {why}", at.display()))?;
    Ok(kept
        .into_iter()
        .filter_map(|((g, _), dir)| (g == group).then_some(dir))
        .collect())
}

/// Writes `terms`, the file `lend` was lent with, holding its kept paths, as `programs/<kind>.txt` in each group's own
/// folder ([`carried::own_folder`]).
pub fn save_terms(data_dir: &Path, lend: &crate::lend::Lend, terms: &str) -> String {
    let (kind, text) = (
        &lend.kind,
        crate::share::with_kept(&lend.kind, terms, &lend.terms.refused),
    );
    let (seeds, at) = (
        crate::group::groups(data_dir),
        Path::new("programs").join(format!("{kind}.txt")),
    );
    let none = "this computer keeps no folder of the group's own: `svrngs share --folder ~/svrngs/<group> --group <group>`";
    let saved = |group: &String| -> Result<(), String> {
        let seed = seeds.iter().find(|s| s.id() == *group);
        let dir = carried::own_folder(data_dir, group, seed)?.ok_or(none)?;
        let unwritten =
            |e: std::io::Error| format!("{} can't be written: {e}", dir.join(&at).display());
        confined::Root::open(&dir)
            .and_then(|root| root.write(&at, text.as_bytes()))
            .map_err(unwritten)
    };
    let saved = lend
        .terms
        .audience
        .ids()
        .unwrap_or_default()
        .iter()
        .try_for_each(saved);
    tracing::debug!(target: "folder", lend = %lend.name, ?saved, "folder: a lend's paths saved as its groups' terms in each one's own folder, or why not");
    match saved {
        Ok(()) => format!("Saved as your group's terms for {kind}."),
        Err(why) => format!("Not saved as your group's terms: {why}."),
    }
}

/// `rel` as the folder names it: parts joined by `/` on every system; Windows's `\` is refused by `SyncPath::parse`
/// (issue #6).
fn as_synced(rel: &Path) -> String {
    let parts: Vec<_> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// Every directory this computer syncs, for Run; or why the list cannot be read. A non-UTF-8 name is read lossily; the
/// keeper keeps none.
pub(crate) fn synced(data_dir: &Path) -> Result<Vec<String>, String> {
    let kept = synced::syncing_in(data_dir);
    let kept = kept.map_err(|(at, why)| format!("{UNSYNCED} ({}: {why})", at.display()))?;
    Ok(kept.values().map(|d| d.to_string_lossy().into()).collect())
}
const UNSYNCED: &str = "svrngs can't read which folders it syncs, so nothing was kept";

/// The record API's folder and blob routes for this computer's apps: POST syncs a directory; blobs put and got by hash,
/// a put's body unbounded.
pub(crate) fn router(folders: Folders) -> Router {
    let put = axum::routing::put(blob::put).layer(axum::extract::DefaultBodyLimit::disable());
    Router::new()
        .route("/v1/folders", post(ask).get(folders_gone))
        .route(STOP_ROUTE, post(stop))
        .route(PROGRAMS_ROUTE, post(carried::terms))
        .route("/v1/blob", put)
        .route("/v1/blob/{hash}", axum::routing::get(blob::get))
        .with_state(folders)
}

/// `GET /v1/folders`, which went with streaming (12d0ba2ff): `gone`, and where each group's folders are read now.
async fn folders_gone() -> Response {
    let why = "GET /v1/folders went with streaming: read each group's folders from GET /v1/groups, its `folders`";
    crate::door::refuse(crate::door::Kind::Gone, why)
}

/// The members' route a computer asks of another what it holds of a hash
/// an app placed (blob.rs).
pub(crate) fn members_router(folders: Folders) -> Router {
    let asked = axum::routing::get(blob::asked);
    Router::new().route(blob::ASKED, asked).with_state(folders)
}

/// What `svrngs share --folder <dir> --group <group>` asks of the running node, the one writer of acts: keep `dir` in
/// step with that group's folder.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FolderAsk {
    pub dir: PathBuf,
    pub group: String,
}

async fn ask(State(f): State<Folders>, Json(asked): Json<FolderAsk>) -> Response {
    match f.both_ways(asked.dir, asked.group) {
        Ok(name) => Json(serde_json::json!({ "name": name })).into_response(),
        Err(why) => (StatusCode::CONFLICT, why.to_string()).into_response(),
    }
}

/// What the home page's Keep this one and Keep both ask of a path with several versions: the one to keep at it, or
/// none.
#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct Keeping {
    pub group: String,
    pub dir: PathBuf,
    pub path: svrngs_core::SyncPath,
    pub keep: Option<svrngs_core::SyncPath>,
}

/// Where `svrngs share --folder <dir> --stop` asks the node running here to stop sharing `dir` on this computer.
pub const STOP_ROUTE: &str = "/v1/folders/stop";

/// What `svrngs share --folder <dir> --stop` asks: the directory, absolute.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FolderStop {
    pub dir: PathBuf,
}

/// The group and the folder `dir` kept, or why it was not stopped.
async fn stop(State(f): State<Folders>, Json(asked): Json<FolderStop>) -> Response {
    match f.stop(&asked.dir).await {
        Ok((group, name)) => {
            Json(serde_json::json!({ "group": group, "name": name })).into_response()
        }
        Err(why) => (StatusCode::CONFLICT, why.to_string()).into_response(),
    }
}

/// Where `svrngs share` asks the node running here for a group's own terms
/// for a program (carried.rs `terms`).
pub const PROGRAMS_ROUTE: &str = "/v1/programs";

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
