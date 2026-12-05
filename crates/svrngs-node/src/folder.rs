// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's folders' bytes (gf-1, group folders' second spike, kept for
//! sy-1's synced folder; PLAN §2). A synced folder is one group's
//! (syp-4): its files go into this computer's iroh-blobs store, and its
//! acts, written in that group alone, name them by hash
//! ([`svrngs_core::SyncFolder`]). The provider serves a hash to a dialer
//! only while a synced folder of a group the dialer stands in places it,
//! asked of the record on every request. A fetch takes what the store lacks
//! of a hash, verified, from a holder the record names; bytes that do not match
//! the hash never reach the store, and each holder asked is named with why
//! it gave nothing. A group whose record cannot be read is said by name,
//! never read as one placing nothing (#115, #119). The store keeps what a
//! layout places and a synced directory holds, and drops every other
//! version once what it keeps changes (syp-4 b). Streaming a folder by range on loopback,
//! and the one-way share it served, were dropped at syp-1 (operator,
//! 2026-10-10): a group's folder is synced onto its members' disks. Bytes
//! an app places in a group by hash ride the same store, provider and
//! fetch, held until they lapse (blob.rs, onair-blob): the provider's one
//! rule serves a dialer a hash a synced folder or an app placed in a group
//! it stands in.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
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
use iroh_blobs::api::{Store, TempTag};
use iroh_blobs::protocol::GetRequest;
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

use crate::iroh::{key_actor, Alpn, Unsent, BLOBS_RECEIVE_WINDOW};
use crate::node::{Host, ANSWER_WITHIN};

#[path = "blob.rs"]
mod blob;
#[path = "carried.rs"]
pub(crate) mod carried;
#[path = "check.rs"]
pub mod check;
pub use carried::shelve;
pub(crate) use carried::{bring, shelf, yes};
#[path = "confined.rs"]
mod confined;
#[path = "synced.rs"]
mod synced;

/// How long a holder that did not answer within [`ANSWER_WITHIN`] is
/// taken as asleep: asked last, after every other holder, for this long
/// (syp-4 f). The one decider of who is asleep: the node's lends keep
/// none, asking every computer at once and waiting on none past
/// [`ANSWER_WITHIN`] (node.rs `Lends`), where a fetch asks its holders in
/// turn, and would wait out an asleep writer at every file.
const ASLEEP_FOR: Duration = Duration::from_secs(60);

/// How often the store asks whether what it keeps has changed, and drops
/// what it no longer keeps if so (syp-4 b).
const SWEEP: Duration = Duration::from_secs(1);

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
    /// Where a group's folder is placed ([`Self::place`]): `~/svrngs`, read
    /// from `$HOME` once by the command, the edge, so no test that starts a
    /// node can place one in the person's own (it gives its own); none when
    /// the computer names no home.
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
    /// The tag of each put carried since the keeper last took them, held
    /// from the store's sweep until the keeper's next answer (blob.rs
    /// `put`, [`Self::keeper`]).
    fresh: watch::Sender<Vec<TempTag>>,
    /// How many files no member gave, by each folder's writer (synced.rs).
    waiting: watch::Sender<synced::Waiting>,
    /// Each person's app writes' and reads' due time, by group, app, first
    /// key and budget (carried.rs `Folders::refill`).
    sealed: watch::Sender<BTreeMap<(Asker, &'static str), i64>>,
    /// How many subscriptions each person has opened of an app here
    /// (carried.rs `SUBSCRIPTIONS_MOST`).
    pub(crate) opened: watch::Sender<BTreeMap<Asker, u64>>,
}

/// A group, an app of it, and a person's first key.
pub(crate) type Asker = (String, String, String);

/// A group's synced folders' files where its record places them, what
/// runs of the apps it carries (`svrngs_core::Runs`), the set of the
/// hashes of both, and the record's digest when they were read: equal
/// digests hold equal acts (svrngs-core view.rs, `View`), as the store's
/// sweep reads them ([`Folders::read_at`]). Read again only when the
/// digest moved, which [`Folders::layout`] asks before each answer, so a
/// layout the record has moved past never answers.
#[derive(Clone)]
struct Layout {
    at: Digest,
    placed: Arc<[Placed]>,
    runs: Arc<Runs>,
    hashes: Arc<HashSet<ContentHash>>,
}

/// A file found under a synced directory: its path under it, where it is,
/// and its metadata then.
type Found = (String, PathBuf, std::fs::Metadata);

/// What the store's keep is read from: each synced group's digest, each
/// synced directory's kept state by its size and mtime, and what apps
/// placed that has not lapsed.
type ReadAt = (
    Vec<(String, Digest)>,
    Vec<(PathBuf, u64, std::time::SystemTime)>,
    BTreeSet<Hash>,
);

impl Folders {
    /// The store under `data_dir/blobs`, its sweep, and its provider; a
    /// group's folder placed under `places`. The store is the node's to
    /// shut ([`crate::node::Stop`]), and the sweep ends with the node.
    pub(crate) async fn start(
        (data_dir, places): (&Path, Option<PathBuf>),
        host: Arc<Host>,
        nudge: Arc<Notify>,
    ) -> Result<(Self, (Store, EventSender), FsStore), String> {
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
        // Nothing of the folders' is tagged since syp-4 (b): a tag a spike's
        // take left would keep its version past every layout.
        let untagged = store.tags().delete_all().await;
        let untagged = untagged.map_err(|e| format!("the blob store's tags: {e}"))?;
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
            sealed: watch::Sender::new(BTreeMap::new()),
            opened: watch::Sender::new(BTreeMap::new()),
        };
        tracing::info!(target: "folder", untagged, "folder: the store is open");
        let stopping = folders.host.stopping.clone();
        tokio::spawn(stopping.run_until_cancelled_owned(folders.clone().keeper(keep_asked)));
        let blobs = provider(&store, folders.clone());
        Ok((folders, blobs, fs))
    }

    /// Each of the store's sweeps answered with what it keeps, `None` to
    /// keep everything: none when no record and no directory moved since
    /// the last answer, nor when what it keeps is as it was then. A put's
    /// tag is let go here alone, as the first ask after its put was carried
    /// ends: a sweep asks only once the last is done (iroh-blobs `run_gc`),
    /// so one that asked before the put found its tag held, and this one is
    /// answered with the put carried, or told to keep everything.
    async fn keeper(self, mut keep_asked: mpsc::UnboundedReceiver<KeepAsk>) {
        let (mut last, mut read_at) = (None, None);
        while let Some(answer) = keep_asked.recv().await {
            // Taken before what is kept is read, so this answer carries each
            // one's put; let go as this ask ends.
            let fresh = self.fresh.send_replace(Vec::new());
            // Each sweep reading every group's layout cost each node a
            // whole record's admission a second: 25 nodes of 10,000 acts
            // reached none of 24 in the ceiling's canary (syp-4).
            #[expect(
                clippy::disallowed_methods,
                reason = "the sweep's adapter reads when it asks, so a lapse is read against it"
            )]
            let now = Instant::now();
            let at = self.read_at(now);
            if at.is_some() && at == read_at {
                tracing::debug!(target: "folder", puts_let_go = fresh.len(), "folder: the store's sweep drops nothing — no record and no directory moved since what it keeps was read");
                answer.send(None).ok();
                continue;
            }
            let keep = self.keep(now);
            read_at = at.filter(|_| keep.is_some());
            let sweep = keep.is_some() && keep != last;
            if sweep {
                let kept = keep.as_ref().map_or(0, HashSet::len);
                tracing::debug!(target: "folder", kept, puts_let_go = fresh.len(), "folder: what the store keeps changed, so it drops every other version");
                last.clone_from(&keep);
            }
            answer.send(keep.filter(|_| sweep)).ok();
        }
    }

    /// Every synced folder's files where the record of `group` places
    /// them, read whole only when its digest moved since the last read: a
    /// whole read once a get was 6.5 ms at 1,000 files and 399.6 at 100,000
    /// (perf-1's README §9). A record that cannot be read is said by the
    /// group's name, never read as one placing nothing (#115, #119).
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
        };
        self.layouts
            .send_modify(|m| drop(m.insert(group.into(), read.clone())));
        Ok(read)
    }

    /// Every file under `from`, by its path under the synced directory,
    /// `from_rel` being `from`'s. A link is not followed, since it may reach
    /// outside the folder.
    fn walk(&self, from: &Path, from_rel: &str) -> Result<Vec<Found>, FolderError> {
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

    /// The files at or under each of `paths` the OS named under `dir`, as
    /// [`Self::walk`] gives them, and each path's own path under `dir`: a
    /// file held under one but not found is a delete. A file written is
    /// itself; a directory moved in, or written whole, is walked; a path
    /// gone, a file deleted or renamed away or a directory moved out, finds
    /// nothing, so what was held under it is deleted. A save by rename names
    /// both its paths, the new file found at the one it replaced.
    fn look_at(
        &self,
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
            let rel = as_synced(rel);
            match std::fs::symlink_metadata(path) {
                Ok(m) if m.is_dir() => files.extend(self.walk(path, &rel)?),
                Ok(m) if m.is_file() => files.push((rel.clone(), path.clone(), m)),
                Ok(_) => {
                    tracing::debug!(target: "folder", path = %path.display(), "folder: not shared — a link, which may reach outside the folder")
                }
                Err(_) => {}
            }
            scopes.push(rel);
        }
        Ok((files, scopes))
    }

    /// The file at `path` copied into the store, held from the sweep
    /// while its tag lives. Copied, not referenced: the store serves a
    /// version after the directory has overwritten it — to a member still
    /// fetching it, or as a conflict's other side — and a referenced file
    /// edited in place would answer its old hash with new bytes, which
    /// every fetch refuses, so the version would reach no one.
    ///
    /// `None` when the file is not as `was` says through the take: written
    /// as it was taken, what the store hashed may be what neither stat saw,
    /// and an act sent 0 bytes of a 100 MiB hash so that no member's file
    /// matched what it held again (perf-2 h). A file the store would hold
    /// inline is read here, never past a byte more than `was`: the store
    /// reads one that small whole after a stat of its own, and holds one
    /// that grew between the two inline, or panics where debug asserts
    /// (iroh-blobs 0.103 `import_path_impl`, `finish_import_impl`).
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

    /// The groups a directory here syncs: a version is in the store only
    /// as one of their directories took or fetched it, so no other group's
    /// layout is read for what it keeps. `Err` when the list cannot be read.
    fn synced_groups(&self) -> Result<BTreeSet<String>, String> {
        let syncing = self.syncing.borrow();
        let kept = syncing
            .as_ref()
            .map_err(|(at, e)| format!("{}: {e}", at.display()))?;
        Ok(kept.keys().map(|(group, _)| group.clone()).collect())
    }

    /// What [`Self::keep`] is read from, cheaply: each synced group's
    /// digest, since equal digests hold equal acts (svrngs-core view.rs,
    /// `View`), and each kept state's size and mtime, since a step writes
    /// its kept state whenever it changes (perf-2 f), not each kept state
    /// read whole each second; and what apps placed that has not lapsed at
    /// `now`. `None` when any cannot be read, so `keep` is read and says why.
    fn read_at(&self, now: Instant) -> Option<ReadAt> {
        let groups = self.synced_groups().ok()?;
        let rail = &self.host.rail;
        let digests = groups
            .into_iter()
            .map(|ns| rail.digest(&ns).ok().map(|d| (ns, d)));
        let kept = self.kept_at().ok()?;
        Some((digests.collect::<Option<_>>()?, kept, self.carrying(now)))
    }

    /// What the store keeps: every version a synced folder's layout places
    /// in a group a directory here syncs, or a carried app runs at, a conflict's other side among
    /// them, and every version a synced directory holds as last taken or
    /// written, and every hash an app placed that has not lapsed at `now`;
    /// `None`, said, when any of it cannot be read, so nothing is dropped
    /// on a guess.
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
            Ok(Err(why)) => {
                tracing::warn!(target: "folder", namespace = group, folder, ?why, "folder: not written — this computer does not stand in the folder's group");
                return Err(FolderError::NotStanding(group.into()));
            }
            Err(e) => return Err(FolderError::Record(e.to_string())),
        };
        tracing::info!(target: "folder", namespace = group, folder, files, "folder: written to the record");
        Ok(done)
    }

    /// Whether a synced folder of a group `dialer` stands in places `hash`,
    /// whoever wrote it, or a version of an app it carries that runs holds
    /// it ([`Layout`]), or an app placed it in that group and it has not
    /// lapsed at `now` (blob.rs): the one rule of who receives a group's
    /// bytes. Who stands where is [`Host::standings`]'s, and a group whose
    /// record cannot be read places nothing it serves, said by its name.
    fn serves(&self, hash: Hash, dialer: &str, now: Instant) -> bool {
        let groups = self.host.rail.standings().unwrap_or_default();
        for (ns, _) in groups.iter().filter(|(_, m)| m.contains_key(dialer)) {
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

    /// Make `hash` held here whole, verified, in one get of what the store
    /// lacks, asking each holder in turn, one that did not answer lately
    /// last; a holder that stops mid-file leaves what the store still lacks
    /// to the next (perf-2 a). `Ok` names the holder it came from, or none
    /// when the store held it; `Err` names each holder asked and why it gave
    /// nothing.
    #[expect(
        clippy::disallowed_methods,
        reason = "the fetch is an adapter: it times what a holder takes, and when one did not answer"
    )]
    async fn hold(
        &self,
        hash: Hash,
        holders: &[String],
    ) -> Result<Option<String>, Vec<(String, String)>> {
        let mut lacks = self.lacks(hash).await?;
        let mut order: Vec<&String> = holders.iter().filter(|k| **k != self.host.actor).collect();
        let lately = self.unanswered.borrow().clone();
        order.sort_by_key(|k| lately.get(*k).is_some_and(|t| t.elapsed() < ASLEEP_FOR));
        let mut why = Vec::new();
        for key in order {
            let Some(missing) = lacks else {
                return Ok(None);
            };
            let t0 = Instant::now();
            let said = match self.fetch(key, missing).await {
                Ok(stats) => {
                    self.unanswered
                        .send_if_modified(|m| m.remove(key).is_some());
                    tracing::info!(target: "folder", hash = %hash, holder = %key, payload = stats.payload_bytes_read, other = stats.other_bytes_read, ms = t0.elapsed().as_millis() as u64, "folder: fetched, verified");
                    return Ok(Some(key.clone()));
                }
                Err(Nothing::Said(e)) => e,
                Err(Nothing::Silent) => {
                    // Kept whether new or not; nothing waits on a change.
                    let at = Instant::now();
                    self.unanswered
                        .send_if_modified(|m| m.insert(key.clone(), at).is_none());
                    format!("did not answer within {ANSWER_WITHIN:?}")
                }
            };
            tracing::warn!(target: "folder", hash = %hash, holder = %key, why = %said, "folder: a holder gave nothing of what the store lacks");
            why.push((key.clone(), said));
            lacks = self.lacks(hash).await?;
        }
        lacks.map_or(Ok(None), |_| Err(why))
    }

    /// What of `hash` the store lacks, as a get; `None` when it holds it whole.
    async fn lacks(&self, hash: Hash) -> Result<Option<GetRequest>, Vec<(String, String)>> {
        let local = self
            .store
            .remote()
            .local_for_request(GetRequest::blob(hash))
            .await;
        let local =
            local.map_err(|e| vec![(self.host.actor.clone(), format!("the store: {e}"))])?;
        Ok((!local.is_complete()).then(|| local.missing()))
    }

    /// `request` asked of `key` on its open connection, else one dialled;
    /// its dial, first byte and last byte, and the path iroh selected for
    /// the connection, traced (perf-1). The dial and the first byte wait
    /// [`ANSWER_WITHIN`], and each next byte as long after the last, never
    /// the whole file: 100 MiB at 25 MB/s takes 4 s (perf-1's README §10,
    /// candidate 1), and a large file's holder is not asleep.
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
                Some(GetProgressItem::Error(e)) => break Err(Nothing::Said(format!("{e:?}"))),
                None => break Err(Nothing::Said("the get ended without a result".into())),
            }
        };
        tracing::debug!(target: "folder", holder = %key, dial_ms, first_ms, last_ms = ms(t0), ok = done.is_ok(), "folder: the fetch's phases");
        if done.is_err() {
            self.host.transport.let_go(&peer.key, Alpn::Blobs);
        }
        done
    }
}

/// Why a holder gave nothing of a fetch.
enum Nothing {
    /// No byte within [`ANSWER_WITHIN`] of the ask or of the last byte:
    /// taken as asleep for [`ASLEEP_FOR`].
    Silent,
    /// An answer refused, or a dial that failed, by what it said.
    Said(String),
}

/// How often [`Sends`] looks at who is waiting: a waiting get must show its
/// fetcher a byte within [`ANSWER_WITHIN`] or be taken as asleep.
const SENDS_LOOK_EVERY: Duration = Duration::from_secs(1);

/// How many looks a turn lasts, about 3 s. A change of turn briefly queues
/// two windows, so a turn long beside that keeps it out of the ping's p95:
/// over a 40 Mbit/s uplink four fetchers at once read 116 ms at 3 s and 114
/// at 6 (`demo/runs/swarm/2026-11-09/`), so the shorter, which a small file
/// waits less behind.
const LOOKS_A_TURN: u32 = 3;

/// A get, by its connection and its request on it.
type Get = (u64, u64);

/// One large get sends at a time, across every fetcher of this computer, so
/// its uplink queues one receive window and not one for each get: four
/// fetchers at once read a ping p95 of 430 ms without this and 116 with it,
/// the fetch no slower (`demo/runs/swarm/2026-11-09/`). What it costs: this
/// computer's sends together go at one stream's rate, window ÷ RTT, so many
/// medium files over an open 40 ms path took 41% longer there. `A` is what
/// answers a get's ask to send, a parameter so the turns are tested alone.
struct Sends<A> {
    turn: Option<Get>,
    waiting: VecDeque<(Get, A)>,
    sent: BTreeMap<Get, u64>,
    looks: u32,
}

impl<A> Sends<A> {
    /// `get` asks to send `size` more bytes; the answer is handed back if it
    /// may. A get's first window goes without a turn: a small file cannot
    /// queue more than itself, and would wait a turn for nothing.
    fn ask(&mut self, get: Get, size: u64, asker: A) -> Option<A> {
        let sent = self.sent.entry(get).or_default();
        *sent += size;
        if *sent > u64::from(BLOBS_RECEIVE_WINDOW) && *self.turn.get_or_insert(get) != get {
            self.waiting.push_back((get, asker));
            return None;
        }
        Some(asker)
    }

    /// The turn to whoever waited longest; none waiting frees it.
    fn pass(&mut self) -> Option<A> {
        let next = self.waiting.pop_front();
        self.turn = next.as_ref().map(|(get, _)| *get);
        tracing::debug!(target: "folder", turn = ?self.turn, waiting = self.waiting.len(), "folder: a send's turn");
        next.map(|(_, asker)| asker)
    }

    /// `get` ended, however it ended.
    fn ended(&mut self, get: Get) -> Option<A> {
        self.sent.remove(&get);
        self.waiting.retain(|(g, _)| *g != get);
        (self.turn == Some(get)).then(|| self.pass()).flatten()
    }

    /// Every [`SENDS_LOOK_EVERY`]: the turn passes when it is up, and each
    /// waiting get sends one more chunk, so its fetcher sees it is alive.
    fn look(&mut self) -> Vec<A> {
        self.looks = (self.looks + 1) % LOOKS_A_TURN;
        let next = if self.looks == 0 { self.pass() } else { None };
        next.into_iter()
            .chain(self.waiting.drain(..).map(|(_, asker)| asker))
            .collect()
    }
}

/// The provider: every get asked of the record for its dialer, and its
/// bytes logged. Each connection's dialer is kept by its id from its
/// connect, which the provider awaits before it reads a request.
#[expect(
    clippy::disallowed_methods,
    reason = "times each get's read of the record for its trace (perf-1); no decision reads it"
)]
fn provider(store: &Store, folders: Folders) -> (Store, EventSender) {
    let mask = EventMask {
        connected: ConnectMode::Intercept,
        get: RequestMode::InterceptLog,
        observe: ObserveMode::Intercept,
        throttle: ThrottleMode::Intercept,
        ..EventMask::DEFAULT
    };
    let (events, mut rx) = EventSender::channel(32, mask);
    tokio::spawn(async move {
        let mut dialers: BTreeMap<u64, String> = BTreeMap::new();
        let mut sends: Sends<irpc::channel::oneshot::Sender<EventResult>> = Sends {
            turn: None,
            waiting: VecDeque::new(),
            sent: BTreeMap::new(),
            looks: 0,
        };
        let (ended, mut gets_ended) = mpsc::channel::<Get>(32);
        let mut looks = tokio::time::interval(SENDS_LOOK_EVERY);
        loop {
            let message = tokio::select! {
                message = rx.recv() => match message {
                    Some(message) => message,
                    None => break,
                },
                Some(get) = gets_ended.recv() => {
                    if let Some(asker) = sends.ended(get) {
                        asker.send(Ok(())).await.ok();
                    }
                    continue;
                }
                _ = looks.tick() => {
                    for asker in sends.look() {
                        asker.send(Ok(())).await.ok();
                    }
                    continue;
                }
            };
            // Every other request, an observe or a get of many, is refused by
            // its answer dropped.
            let asked = match message {
                ProviderMessage::ClientConnected(c) => {
                    let (conn, id) = (c.inner.connection_id, c.inner.endpoint_id);
                    dialers.extend(id.map(|id| (conn, key_actor(&id))));
                    c.tx.send(Ok(())).await.ok();
                    continue;
                }
                ProviderMessage::ConnectionClosed(c) => {
                    dialers.remove(&c.inner.connection_id);
                    continue;
                }
                ProviderMessage::Throttle(asked) => {
                    let get = (asked.inner.connection_id, asked.inner.request_id);
                    if let Some(asker) = sends.ask(get, asked.inner.size, asked.tx) {
                        asker.send(Ok(())).await.ok();
                    }
                    continue;
                }
                ProviderMessage::GetRequestReceived(asked) => asked,
                _ => continue,
            };
            let hash = asked.inner.request.hash;
            let ranges = format!("{:?}", asked.inner.request.ranges);
            let (conn, request) = (asked.inner.connection_id, asked.inner.request_id);
            // Each get asked of the record in a task of its own, so gets at
            // once are answered at once: in this one task 10,000 gets of a
            // member fetching 8 at once queued 1,178 ms of checks (perf-2 g).
            let (dialer, folders, ended) =
                (dialers.get(&conn).cloned(), folders.clone(), ended.clone());
            tokio::spawn(async move {
                let t0 = Instant::now();
                let shares = dialer.as_ref().is_some_and(|d| folders.serves(hash, d, t0));
                let record_ms = t0.elapsed().as_micros() as f64 / 1000.0;
                if !shares {
                    tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges, record_ms, "folder: refused — no synced folder or app of a group the dialer stands in places the hash, or it lapsed");
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                    return;
                }
                tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges, record_ms, "folder: serving — a synced folder or app of a group the dialer stands in places the hash");
                asked.tx.send(Ok(())).await.ok();
                let (mut updates, mut last) = (asked.rx, 0);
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
                ended.send((conn, request)).await.ok();
            });
        }
    });
    (store.clone(), events)
}

/// The directories this computer keeps in step with `group`'s folders, as
/// kept under `data_dir` (synced.rs `syncing_in`, the one list), for
/// `/v1/groups`; or why that list cannot be read.
pub(crate) fn dirs_of(data_dir: &Path, group: &str) -> Result<Vec<PathBuf>, String> {
    let kept =
        synced::syncing_in(data_dir).map_err(|(at, why)| format!("{}: {why}", at.display()))?;
    Ok(kept
        .into_iter()
        .filter_map(|((g, _), dir)| (g == group).then_some(dir))
        .collect())
}

/// `rel`, a path under a synced directory, as the folder names it: its
/// parts joined by `/` on every system. Windows's walk joins them by `\`,
/// which [`svrngs_core::SyncPath::parse`] refuses, so no file there
/// was shared (issue #6, run 46457532951); a `\` in a Unix name stays in its
/// part, and is refused.
fn as_synced(rel: &Path) -> String {
    let parts: Vec<_> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// Every directory this computer syncs, for Run, which keeps nothing in
/// one; or why the list cannot be read. A name that is not UTF-8 is read as
/// near as it can be: what is in it isn't UTF-8 either, and the keeper
/// keeps no path that isn't.
pub(crate) fn synced(data_dir: &Path) -> Result<Vec<String>, String> {
    let kept = synced::syncing_in(data_dir);
    let kept = kept.map_err(|(at, why)| format!("{UNSYNCED} ({}: {why})", at.display()))?;
    Ok(kept.values().map(|d| d.to_string_lossy().into()).collect())
}
const UNSYNCED: &str = "svrngs can't read which folders it syncs, so nothing was kept";

/// The record API's folder and blob routes: what this computer's apps
/// ask. POST keeps a directory in step with its folder; a blob is put and
/// got by hash (blob.rs), a put's body as large as the app sends.
pub(crate) fn router(folders: Folders) -> Router {
    let put = axum::routing::put(blob::put).layer(axum::extract::DefaultBodyLimit::disable());
    Router::new()
        .route("/v1/folders", post(ask))
        .route(PROGRAMS_ROUTE, post(carried::terms))
        .route("/v1/blob", put)
        .route("/v1/blob/{hash}", axum::routing::get(blob::get))
        .with_state(folders)
}

/// The members' route a computer asks of another what it holds of a hash
/// an app placed (blob.rs).
pub(crate) fn members_router(folders: Folders) -> Router {
    let asked = axum::routing::get(blob::asked);
    Router::new().route(blob::ASKED, asked).with_state(folders)
}

/// What `svrngs share --folder <dir> --group <group>` asks of the running
/// node, the one process that writes this computer's acts: keep `dir` in
/// step with the folder of its name in the group whose id is `group`
/// (sy-1; syp-4), `{"dir": dir, "group": id}`.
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

/// Where `svrngs share` asks the node running here for a group's own terms
/// for a program (carried.rs `terms`).
pub const PROGRAMS_ROUTE: &str = "/v1/programs";

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
