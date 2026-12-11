// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's synced folders' bytes in the iroh-blobs store, served only to dialers whose group places the hash, fetched
//! verified (PLAN §2; #115, #119).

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
#[path = "pacing.rs"]
mod pacing;
pub(crate) use pacing::Waits;
#[path = "synced.rs"]
mod synced;
pub(crate) use synced::Conflict;

/// How long a holder that missed [`ANSWER_WITHIN`] is taken as asleep, asked last (syp-4 f); the one decider of who is
/// asleep.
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
            loops: watch::Sender::new(BTreeMap::new()),
            vanished: watch::Sender::new(BTreeSet::new()),
            waits: watch::Sender::new(BTreeMap::new()),
            sealed: watch::Sender::new(BTreeMap::new()),
            opened: watch::Sender::new(BTreeMap::new()),
        };
        tracing::info!(target: "folder", untagged, "folder: the store is open");
        let stopping = folders.host.stopping.clone();
        tokio::spawn(stopping.run_until_cancelled_owned(folders.clone().keeper(keep_asked)));
        let blobs = provider(&store, folders.clone());
        Ok((folders, blobs, fs))
    }

    /// Answers each store sweep with what it keeps, `None` to keep all; a put's tag is let go only here, after the
    /// first ask following its put (`run_gc`).
    async fn keeper(self, mut keep_asked: mpsc::UnboundedReceiver<KeepAsk>) {
        let (mut last, mut read_at) = (None, None);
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

    /// The files at or under each OS-named path under `dir`: a held file not found is a delete; a save by rename names
    /// both paths.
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

    /// Whether a group `dialer` stands in places `hash` by synced folder, running app or unlapsed placement: the one
    /// rule of who receives a group's bytes.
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

    /// Make `hash` held here whole, verified, asking holders in turn, a lately silent one last (perf-2 a). `Ok` names
    /// the source; `Err` each holder and why.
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

/// Looks per turn, ~3 s: long beside a turn change's two queued windows, short so small files wait less (svrn-docs
/// rings/demo/runs/swarm/2026-11-09/).
const LOOKS_A_TURN: u32 = 3;

/// A get, by its connection and its request on it.
type Get = (u64, u64);

/// One large get at once: the uplink queues one window, not one per fetcher's get; costs throughput (svrn-docs
/// `rings/demo/runs/swarm/2026-11-09/`).
struct Sends<A> {
    turn: Option<Get>,
    waiting: VecDeque<(Get, A)>,
    sent: BTreeMap<Get, u64>,
    looks: u32,
}

impl<A> Sends<A> {
    /// `get` asks to send `size` more bytes; the answer is handed back if it may. A get's first window needs no turn: a
    /// small file queues only itself.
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

/// The provider: one blob per get, asked of the record for its dialer, its bytes logged; each connection's dialer is
/// kept by id from its connect.
#[expect(
    clippy::disallowed_methods,
    reason = "times each get's read of the record for its trace (perf-1); no decision reads it"
)]
fn provider(store: &Store, folders: Folders) -> (Store, EventSender) {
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
            // An observe is refused by its answer dropped; a get of many never comes here, the mask refuses it.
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
            let (conn, request) = (asked.inner.connection_id, asked.inner.request_id);
            // Each get is checked against the record in its own task, so concurrent gets are answered at once (perf-2
            // g).
            let (dialer, folders, ended) =
                (dialers.get(&conn).cloned(), folders.clone(), ended.clone());
            tokio::spawn(async move {
                let t0 = Instant::now();
                // One blob per get, the one `serves` is asked of: ranges past the root's own are refused (`is_blob`).
                let blob = asked.inner.request.ranges.is_blob();
                let shares = blob && dialer.as_ref().is_some_and(|d| folders.serves(hash, d, t0));
                let record_ms = t0.elapsed().as_micros() as f64 / 1000.0;
                if !shares {
                    tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges = ?asked.inner.request.ranges, blob, record_ms, "folder: refused — a get past one blob, or no synced folder or app of a group the dialer stands in places the hash, or it lapsed");
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                    return;
                }
                tracing::info!(target: "folder", %hash, conn, request, ?dialer, ranges = ?asked.inner.request.ranges, record_ms, "folder: serving — a synced folder or app of a group the dialer stands in places the hash");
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
        .route("/v1/folders", post(ask))
        .route(STOP_ROUTE, post(stop))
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
