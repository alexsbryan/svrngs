// SPDX-License-Identifier: AGPL-3.0-or-later
//! A directory kept in step both ways with its folder in one group (sy-1; syp-4; PLAN §2); never touches a file changed
//! on disk since it was last taken.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use iroh_blobs::api::{proto::ExportRangesItem as Item, TempTag};
use iroh_blobs::Hash;
use n0_future::{BufferedStreamExt as _, StreamExt as _};
use notify::event::{AccessKind::Close, AccessMode, EventKind::Access};
use notify::{RecursiveMode, Watcher as _};
use serde::{Deserialize, Serialize};
use svrngs_core::{folded, Change, ContentHash, Person, Placed, SyncFolder, SyncPath};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::pacing::Pace;
use super::{FolderAsk, FolderError, Folders};

/// The keys standing in the group a step syncs with.
type Holders = BTreeSet<String>;

/// How many files each writer's key leaves unfetched in a group's folder, by
/// the folder's group and name: what a step last found no member gave.
pub(super) type Waiting = BTreeMap<(String, String), BTreeMap<String, usize>>;

/// Each synced directory's loop, by group and folder: its stop and its task, so stopping waits for it to end.
pub(super) type Loops = BTreeMap<(String, String), (CancellationToken, JoinHandle<Option<()>>)>;

/// Why a file the layout places here was not written (AGENTS 9).
enum Unfetched {
    /// No member gave it: it is still only on its writer's computer.
    NoHolder,
    /// It arrived or could have, but the store or the disk would not take it.
    NotWritten,
}

/// Each known path by its name as a disk that ignores case compares it.
type Folds = BTreeMap<String, SyncPath>;

fn folds<'a>(paths: impl Iterator<Item = &'a SyncPath>) -> Folds {
    paths.map(|p| (folded(p.as_str()), p.clone())).collect()
}

/// The known path `rel` at `path` names under `dir`, if both are one file: a disk that keeps case may hold both apart.
fn received(dir: &Path, (rel, path): (SyncPath, &Path), known: &Folds) -> SyncPath {
    let one = |p: &&SyncPath| same_file::is_same_file(dir.join(p.as_str()), path).unwrap_or(false);
    let at = known.get(&folded(rel.as_str())).filter(one);
    tracing::debug!(target: "folder", path = %rel, ?at, "synced: found on disk; the known path it is where the disk ignores case, or itself");
    at.cloned().unwrap_or(rel)
}

/// Where the directories this computer syncs are kept.
const SYNCED: &str = "synced.json";

/// How many changed files a step takes into the store at once: one after
/// another, 100,000 took 98.4 s at load 70 (perf-1's README §9; perf-2 e).
const TAKE_AT_ONCE: usize = 8;

/// How many files a step fetches at once: one after another, a member
/// joining 10,000 files waited each behind the last (perf-2 g).
const FETCH_AT_ONCE: usize = 8;

/// How often a watched directory is walked whole, for what the OS's events missed (perf-2 f); a directory the OS cannot
/// watch is walked each second.
const SWEEP_EVERY: Duration = Duration::from_secs(600);

/// How long a step waits after the OS's first event, so a burst of writes
/// is one step and one act.
const GATHER_FOR: Duration = Duration::from_millis(50);

/// First retry for a step that left a placed file unwritten, doubling to [`RETRY_UP_TO`] (syp-6 a); without it, nothing
/// woke it before the 600 s sweep.
const RETRY_FIRST: Duration = Duration::from_secs(1);

/// The longest wait between asks for an unwritten file: iroh drops a dead path within its 15 s idle timeout (iroh-1.0.2
/// socket.rs:117); more only delays.
const RETRY_UP_TO: Duration = Duration::from_secs(15);

/// What a step looks at on disk.
enum Look {
    /// Every file under the directory: the sweep.
    Everything,
    /// The paths the OS said changed, each a file, a directory moved or
    /// written whole, or gone; none when the record woke the step.
    Paths(BTreeSet<PathBuf>),
}

/// Whether `rel` is `scope` or under it; every path is under `""`.
fn under(rel: &SyncPath, scope: &str) -> bool {
    let rel = rel.as_str();
    scope.is_empty()
        || rel
            .strip_prefix(scope)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Dirs synced here by group and folder, one loop owning each and its kept state (#121); or why the kept list cannot be
/// read, so nothing overwrites it.
pub(super) type Syncing = Result<BTreeMap<(String, String), PathBuf>, (PathBuf, String)>;

/// The folder `dir` keeps in `group`: its name less [`crate::group::apart`]'s suffix, so it lines up with everyone's
/// folder, not one of its own.
pub(super) fn folder_of(dir: &Path, group: &str) -> String {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let placed = name.strip_suffix(&crate::group::apart(group));
    tracing::debug!(target: "folder", namespace = group, dir = %dir.display(), apart = placed.is_some(), "synced: the folder a directory keeps — its name, less the id's start a group's folder beside another's carries");
    placed.unwrap_or(&name).to_string()
}

/// The directories kept under `data_dir`: none when none was ever kept, and
/// a list that cannot be read said by its path.
pub(super) fn syncing_in(data_dir: &Path) -> Syncing {
    let at = data_dir.join(SYNCED);
    let asks: Vec<FolderAsk> = crate::declared::read_json(&at)
        .map_err(|e| (at.clone(), e))?
        .unwrap_or_default();
    let key = |a: &FolderAsk| (a.group.clone(), folder_of(&a.dir, &a.group));
    let kept: BTreeMap<_, _> = asks.iter().map(|a| (key(a), a.dir.clone())).collect();
    asks.iter().filter(|a| kept.get(&key(a)) != Some(&a.dir)).for_each(|a| tracing::warn!(target: "folder", namespace = a.group, dir = %a.dir.display(), "synced: a directory left out — a later one in the list keeps the same folder of the group, as a share from before a group's folder beside another's lined up with everyone's may"));
    Ok(kept)
}

/// Writes `bytes` at `path` whole or not at all: a stop mid-write leaves the last whole one, never a torn file the next
/// start would refuse.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), FolderError> {
    crate::declared::write_whole(path, bytes).map_err(|(at, e)| FolderError::Read(at, e))
}

/// A path with several versions in a folder this computer shares, as the home page lists it: each version's place,
/// the one at the path first.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Conflict {
    dir: PathBuf,
    path: SyncPath,
    copies: Vec<SyncPath>,
}

/// The device `dir` is on: `None` when it is not a directory here, `Some(None)` where std cannot say, as on Windows.
fn device_of(dir: &Path) -> Option<Option<u64>> {
    let meta = std::fs::metadata(dir).ok().filter(|m| m.is_dir())?;
    #[cfg(unix)]
    let on = Some(std::os::unix::fs::MetadataExt::dev(&meta));
    // Windows: std's volume serial is unstable (`windows_by_handle`), so there only a directory gone is caught.
    #[cfg(not(unix))]
    let on = {
        drop(meta);
        None
    };
    Some(on)
}

/// Watches each of `made` and each directory under it, watching before listing: notify 8.2.0 lists a new directory
/// first (inotify.rs `add_watch`).
pub(super) fn watch_made<W: notify::Watcher>(mut w: W, mut made: Vec<PathBuf>) -> W {
    // FSEvents and ReadDirectoryChangesW watch a tree whole, so no directory under it waits on a watch of its own.
    let inotify = cfg!(any(target_os = "linux", target_os = "android"));
    while let Some(at) = made.pop().filter(|_| inotify) {
        let watched = w.watch(&at, RecursiveMode::Recursive);
        let listed = std::fs::read_dir(&at);
        tracing::debug!(target: "folder", dir = %at.display(), watched = ?watched.err(), listed = listed.is_ok(), "synced: a directory made, watched before it is listed, so one made in it is listed or told");
        let under = listed.into_iter().flatten().flatten();
        let under = under.filter(|d| d.file_type().is_ok_and(|t| t.is_dir()));
        made.extend(under.map(|d| d.path()));
    }
    w
}

/// What this computer last took or wrote at a path: the record's entry, and
/// the file's mtime then.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Held {
    p: Placed,
    mtime: SystemTime,
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> FolderError + '_ {
    move |e| FolderError::Read(path.to_path_buf(), e)
}

impl Folders {
    /// Makes the app's database in `group` from its `schema.sql` before the act placing it, as the root every copy
    /// syncs from (APP_STATE §7, invariant 8).
    async fn root(&self, group: &str, read: &super::Layout, (rel, hash): (&SyncPath, ContentHash)) {
        let parts: Vec<&str> = rel.as_str().split('/').collect();
        let ["apps", app, svrngs_db::SCHEMA] = parts[..] else {
            return;
        };
        let brought = read.runs.brought.get(app);
        if brought.is_some_and(|files| files.contains_key(rel)) {
            return;
        }
        let held = self.store.get_bytes(Hash::from(*hash.as_bytes())).await;
        let text = held.map_err(|e| e.to_string());
        let text = text.and_then(|b| String::from_utf8(b.to_vec()).map_err(|e| e.to_string()));
        let (g, a) = (group.to_owned(), app.to_owned());
        let carry = move |t: String| {
            move |s: &svrngs_db::States| s.carry(&g, &a, &t).map_err(|r| r.to_string())
        };
        let made = match text {
            Ok(t) => crate::ring_sync::off(&self.host.states, carry(t)).await,
            Err(why) => Some(Err(why)),
        };
        let made = made.unwrap_or_else(|| Err("its task ended".into()));
        tracing::debug!(target: "folder", group, app, root = made.is_ok(), "synced: an app's schema carried here first, its database made the root every other copy is synced from");
        if let Err(why) = made {
            tracing::warn!(target: "folder", group, app, why, "synced: an app's schema carried here first, but its database couldn't be made, so its copies say syncing until one is");
        }
    }

    /// Keeps `dir` in step with its namesake folder in `group`; its name, or why not: group not stood in, sync list
    /// unreadable, or either already synced.
    pub fn both_ways(&self, dir: PathBuf, group: String) -> Result<String, FolderError> {
        let folder = folder_of(&dir, &group);
        let standing = self.host.rail.standing(&group);
        let standing = standing.map_err(|e| FolderError::Unread(group.clone(), e.to_string()))?;
        if !standing.names(&self.host.actor) {
            tracing::debug!(target: "folder", namespace = group, folder, "synced: refused — this computer does not stand in the group");
            return Err(FolderError::NotStanding(group));
        }
        let key = (group.clone(), folder.clone());
        let mut added = Ok(false);
        self.syncing.send_if_modified(|kept| {
            added = match kept {
                Err((at, why)) => Err(FolderError::Kept(at.clone(), why.clone())),
                Ok(kept) if kept.get(&key) == Some(&dir) => Ok(false),
                Ok(kept) if kept.contains_key(&key) || kept.values().any(|d| d == &dir) => {
                    Err(FolderError::Synced(dir.clone()))
                }
                Ok(kept) => {
                    let asks = (kept.iter().map(|((g, _), d)| (g, d))).chain([(&group, &dir)]);
                    self.write_kept(asks)
                        .map(|()| kept.insert(key, dir.clone()).is_none())
                }
            };
            matches!(added, Ok(true))
        });
        match added {
            Ok(true) => {
                // Shared now, on the disk the person chose: a device kept from an earlier share gives way.
                // Unkept, the first step keeps it instead.
                if let Some(Some(on)) = device_of(&dir) {
                    drop(self.keep_device(&group, &folder, on));
                }
                self.keep_in_step(dir, group, folder.clone())
            }
            Ok(false) => {
                tracing::debug!(target: "folder", namespace = group, folder, "synced: kept in step already, as asked")
            }
            Err(why) => {
                tracing::warn!(target: "folder", namespace = group, folder, %why, "synced: refused");
                return Err(why);
            }
        }
        Ok(folder)
    }

    /// The device a folder's directory was on when shared, kept beside its kept state; none before it was kept.
    fn kept_device(&self, group: &str, folder: &str) -> Option<u64> {
        let name = format!("synced-{group}-{folder}.device");
        let at = self.data_dir.join(name);
        std::fs::read_to_string(at).ok()?.trim().parse().ok()
    }

    /// Keeps the device a folder's directory is on, so a step on an unplugged disk's empty mount point is refused.
    fn keep_device(&self, group: &str, folder: &str, on: u64) -> Result<(), FolderError> {
        let name = format!("synced-{group}-{folder}.device");
        let at = self.data_dir.join(name);
        tracing::debug!(target: "folder", namespace = group, folder, on, "synced: the device the folder's directory is on, kept");
        write_whole(&at, on.to_string().as_bytes())
    }

    /// `synced.json` written whole as `asks`, each a group and the directory that keeps one of its folders.
    fn write_kept<'a>(
        &self,
        asks: impl Iterator<Item = (&'a String, &'a PathBuf)>,
    ) -> Result<(), FolderError> {
        let asks: Vec<FolderAsk> = asks
            .map(|(group, dir)| FolderAsk {
                dir: dir.clone(),
                group: group.clone(),
            })
            .collect();
        let bytes = serde_json::to_vec(&asks).unwrap_or_default();
        write_whole(&self.data_dir.join(SYNCED), &bytes)
    }

    /// Every directory kept as synced resumed, at the node's start; none
    /// when the list kept cannot be read, said by its path.
    pub(crate) fn resume(&self) {
        let kept = self.syncing.borrow().clone();
        match kept {
            Ok(kept) => {
                for ((group, folder), dir) in kept {
                    self.keep_in_step(dir, group, folder);
                }
            }
            Err((at, why)) => {
                tracing::warn!(target: "folder", at = %at.display(), why, "synced: the directories this computer syncs cannot be read, so none resumes and none is added")
            }
        }
    }

    /// `dir`'s one loop: stepped on OS events, group acts and retries, walked whole at start and each [`SWEEP_EVERY`];
    /// per-second walks cost (perf-1 §9).
    #[expect(
        clippy::disallowed_methods,
        reason = "the loop is an adapter: it reads the clock for when the next sweep is due"
    )]
    fn keep_in_step(&self, dir: PathBuf, group: String, folder: String) {
        tracing::info!(target: "folder", namespace = group, folder, dir = %dir.display(), "synced: the directory kept in step with the group's folder");
        let f = self.clone();
        let mut woken = self.woken.subscribe();
        // Stopping ends the loop between steps, never inside one, so an act sent always has its kept state written.
        let stop = self.host.stopping.child_token();
        let stopped = stop.clone();
        let key = (group.clone(), folder.clone());
        let run = tokio::spawn(self.host.stopping.clone().run_until_cancelled_owned(async move {
            let count = |m: &BTreeMap<String, u64>| m.get(&group).copied().unwrap_or(0);
            // `tx` lives with the loop, so a watcher that could not start
            // leaves the channel open and the sweep its only waker.
            let (tx, mut events) = mpsc::unbounded_channel();
            // An open changes no file, but notify 8.2.0 reports inotify's `OPEN` and a step opens its directory, so
            // each woke the next (phone-home/2026-11-20, 3).
            let opened = |e: &notify::Event| e.kind.is_access() && e.kind != Access(Close(AccessMode::Write));
            let arm = || {
                let told = tx.clone();
                let handler = move |e: notify::Result<notify::Event>| match e {
                    Ok(e) if opened(&e) => tracing::trace!(target: "folder", paths = ?e.paths, "synced: not woken by an open"),
                    e => drop(told.send(e)),
                };
                // The walk follows no link, so neither does the watch: a linked tree elsewhere is not the folder's.
                notify::RecommendedWatcher::new(handler, notify::Config::default().with_follow_symlinks(false))
                .and_then(|mut w| w.watch(&dir, RecursiveMode::Recursive).map(|()| w))
                .map(|w| watch_made(w, vec![dir.clone()]))
            };
            let mut watching = arm();
            let every = match &watching {
                Ok(_) => {
                    tracing::debug!(target: "folder", namespace = group, folder, "synced: the OS's file events watched, the directory walked whole each {SWEEP_EVERY:?}");
                    SWEEP_EVERY
                }
                Err(why) => {
                    tracing::warn!(target: "folder", namespace = group, folder, %why, "synced: the OS's file events cannot be watched here, so the directory is walked each second");
                    Duration::from_secs(1)
                }
            };
            let (mut held, mut look, mut due) = (None, Look::Everything, Instant::now());
            let window = Duration::from_secs(f.host.rail.bounds().path_window_secs.into());
            let mut pace = Pace::new(window);
            // When the step is woken again for a file not written; none
            // while every file is, so an idle directory wakes nothing.
            let mut retry: Option<Duration> = None;
            let mut was_gone = false;
            loop {
                if stopped.is_cancelled() {
                    tracing::debug!(target: "folder", namespace = group, folder, "synced: the loop ends between steps, its kept state kept");
                    break;
                }
                if matches!(look, Look::Everything) {
                    due = Instant::now() + every;
                }
                // Read before the step, so an act taken during it wakes the next.
                let seen = count(&woken.borrow_and_update());
                let (now, unix) = (Instant::now(), crate::door::unix_now());
                let stepped = f.step(&dir, &group, &folder, &mut held, (&look, &mut pace, now)).await;
                let waits = unix.and_then(|unix| pace.waits(now, unix));
                f.waits.send_if_modified(|w| match waits {
                    Some(why) => w.insert(dir.clone(), why) != Some(why),
                    None => w.remove(&dir).is_some(),
                });
                let gone = matches!(stepped, Err(FolderError::Vanished(_)));
                f.vanished.send_if_modified(|v| if gone { v.insert(dir.clone()) } else { v.remove(&dir) });
                // Back, its disk plugged in again: the watch on the directory that went is dead, so it is set again now.
                if std::mem::replace(&mut was_gone, gone) && !gone {
                    drop(std::mem::replace(&mut watching, arm()));
                    tracing::info!(target: "folder", namespace = group, folder, watched = watching.is_ok(), "synced: the directory is back, its file events watched again");
                }
                match stepped {
                    Ok(0) => retry = None,
                    Ok(unwritten) => {
                        let next = retry.map_or(RETRY_FIRST, |d| (d * 2).min(RETRY_UP_TO));
                        retry = Some(next);
                        tracing::debug!(target: "folder", namespace = group, folder, unwritten, again_in = ?next, "synced: files the layout places here not written, so the step is woken again");
                    }
                    Err(why) => {
                        // Read again from the last whole kept state, as each
                        // step read it before: what this one changed is not kept.
                        held = None;
                        // A folder gone is looked for again soon, not at the next sweep, so its return is found.
                        if gone {
                            retry = Some(retry.map_or(RETRY_FIRST, |d| (d * 2).min(RETRY_UP_TO)));
                        }
                        tracing::warn!(target: "folder", namespace = group, folder, %why, "synced: the step stopped short; the next one tries again, its kept state read again");
                    }
                }
                let waited = pace.due();
                look = tokio::select! {
                    first = events.recv() => {
                        tokio::time::sleep(GATHER_FOR).await;
                        let mut said = vec![first];
                        while let Ok(e) = events.try_recv() {
                            said.push(Some(e));
                        }
                        let (mut paths, mut made, mut whole) = (BTreeSet::new(), Vec::new(), false);
                        for e in said.into_iter().flatten() {
                            match e {
                                Ok(e) if !e.need_rescan() => {
                                    let to = e.kind.is_create() || matches!(e.kind, notify::EventKind::Modify(notify::event::ModifyKind::Name(_)));
                                    made.extend(e.paths.iter().filter(|p| to && std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())).cloned());
                                    paths.extend(e.paths);
                                }
                                _ => whole = true,
                            }
                        }
                        // Dropped events may have named a directory made, so a rescan watches every directory again.
                        watching = watching.map(|w| watch_made(w, if whole { vec![dir.clone()] } else { made }));
                        if whole {
                            tracing::debug!(target: "folder", namespace = group, folder, "synced: the OS says it dropped events, so the directory is walked whole");
                            Look::Everything
                        } else {
                            tracing::debug!(target: "folder", namespace = group, folder, paths = paths.len(), "synced: the step woken, the OS saying files changed");
                            Look::Paths(paths)
                        }
                    }
                    // The guard `wait_for` answers is dropped inside, never
                    // held across the other branch's settle.
                    () = async { drop(woken.wait_for(|m| count(m) != seen).await) } => {
                        tracing::debug!(target: "folder", namespace = group, folder, "synced: the step woken, the group's record having taken an act");
                        Look::Paths(BTreeSet::new())
                    }
                    // A branch with nothing to wait for is off: its sleep is made, never polled (tokio `select!`, `if`).
                    () = tokio::time::sleep(retry.unwrap_or_default()), if retry.is_some() => {
                        tracing::debug!(target: "folder", namespace = group, folder, was_gone, "synced: the step woken again, for a file not written or a directory gone");
                        // A directory back from a disk unplugged may hold anything, so it is walked whole.
                        if was_gone { Look::Everything } else { Look::Paths(BTreeSet::new()) }
                    }
                    () = tokio::time::sleep_until(waited.unwrap_or(due).into()), if waited.is_some() => {
                        let paths = pace.take_waiting();
                        tracing::debug!(target: "folder", namespace = group, folder, paths = paths.len(), "synced: the step woken for changes that waited their window or the hour");
                        Look::Paths(paths.iter().map(|p| dir.join(p.as_str())).collect())
                    }
                    _ = tokio::time::sleep_until(due.into()) => Look::Everything,
                    () = stopped.cancelled() => continue,
                };
            }
        }));
        self.loops.send_modify(|m| drop(m.insert(key, (stop, run))));
    }

    /// Stops sharing `dir` on this computer alone (canon can-9694ce11928b): no act, no file deleted, its kept state kept
    /// so sharing again resends nothing.
    pub(crate) async fn stop(&self, dir: &Path) -> Result<(String, String), FolderError> {
        let mut stopped = Err(FolderError::NotShared(dir.to_path_buf()));
        self.syncing.send_if_modified(|kept| {
            let kept = match kept {
                Ok(kept) => kept,
                Err((at, why)) => {
                    stopped = Err(FolderError::Kept(at.clone(), why.clone()));
                    return false;
                }
            };
            let found = kept.iter().find(|(_, d)| d.as_path() == dir);
            let Some(key) = found.map(|(k, _)| k.clone()) else {
                return false;
            };
            let rest = kept.iter().filter(|(k, _)| **k != key);
            let rest = rest.map(|((g, _), d)| (g, d));
            stopped = self.write_kept(rest).map(|()| key.clone());
            stopped.is_ok() && kept.remove(&key).is_some()
        });
        let key = stopped.inspect_err(|why| tracing::debug!(target: "folder", dir = %dir.display(), %why, "synced: not stopped"))?;
        let mut run = None;
        self.loops.send_modify(|m| run = m.remove(&key));
        if let Some((stop, run)) = run {
            stop.cancel();
            // Answered once the loop has ended, so sharing again never runs two loops on one directory.
            drop(run.await);
        }
        self.waiting.send_modify(|m| drop(m.remove(&key)));
        self.vanished.send_modify(|v| {
            v.remove(dir);
        });
        tracing::info!(target: "folder", namespace = key.0, folder = key.1, dir = %dir.display(), "synced: stopped sharing here — no act written, no file deleted");
        Ok(key)
    }

    /// Writers whose files no member gave in `group`'s folders here, with counts, as last found, for `/v1/groups`;
    /// `None` when the register can't be read.
    pub(crate) fn waiting_in(&self, group: &str) -> Option<Vec<(Option<Person>, usize)>> {
        let register = self.host.rail.register(group).ok()?;
        let all = self.waiting.borrow();
        let here = all.iter().filter(|((g, _), _)| g == group);
        let who = |k: &String| register.members.get(k).map(|m| m.person.clone());
        let writers = here.flat_map(|(_, on)| on.iter().map(|(k, n)| (who(k), *n)));
        Some(writers.collect())
    }

    /// Every path with more than one version in `group`'s folders kept in `dirs`, for `/v1/groups`; `None` when its
    /// record cannot be read.
    pub(crate) fn conflicts_in(&self, group: &str, dirs: &[PathBuf]) -> Option<Vec<Conflict>> {
        let read = self.layout(group).ok()?;
        let mut out = Vec::new();
        for dir in dirs {
            let folder = folder_of(dir, group);
            let mut heads: BTreeMap<&SyncPath, Vec<SyncPath>> = BTreeMap::new();
            let here = |p: &&Placed| p.folder == folder && !p.path.never_synced();
            for p in read.placed.iter().filter(here) {
                heads.entry(&p.entry.path).or_default().push(p.path.clone());
            }
            // The layout's order: each path's first version is the one at it.
            let several = heads.into_iter().filter(|(_, copies)| copies.len() > 1);
            out.extend(several.map(|(path, copies)| Conflict {
                dir: dir.clone(),
                path: path.clone(),
                copies,
            }));
        }
        tracing::debug!(target: "folder", namespace = group, conflicts = out.len(), "synced: paths with several versions, for the home page");
        Some(out)
    }

    /// Settles `k.path`'s versions as this computer's person: `keep` at the path, others deleted; none chosen, each
    /// copy beside it its own file.
    pub(crate) async fn keep_versions(&self, k: &super::Keeping) -> Result<(), FolderError> {
        let folder = folder_of(&k.dir, &k.group);
        let read = self.layout(&k.group)?;
        let at = |p: &&Placed| p.folder == folder && p.entry.path == k.path;
        let heads: Vec<&Placed> = read.placed.iter().filter(at).collect();
        let chosen = k.keep.as_ref().map(|c| heads.iter().find(|p| p.path == *c));
        let change = |p: &Placed, path: &SyncPath, now: bool| Change {
            path: path.clone(),
            now: now.then_some((p.hash, p.size)),
            base: Some(p.entry.clone()),
        };
        let changes: Vec<Change> = match chosen {
            _ if heads.len() < 2 => return Err(FolderError::Settled(k.path.to_string())),
            Some(None) => return Err(FolderError::Settled(k.path.to_string())),
            // Each copy beside the path stays where it is on every disk, now a file of its own.
            None => heads
                .iter()
                .filter(|p| p.beside)
                .map(|&p| change(p, &p.path, true))
                .collect(),
            // The chosen version's bytes at the path, unless already there; every other version deleted.
            Some(Some(c)) => (heads.iter())
                .filter(|p| p.entry != c.entry || p.beside)
                .map(|&p| change(p, &k.path, p.entry == c.entry))
                .collect(),
        };
        tracing::info!(target: "folder", namespace = k.group, folder, path = %k.path, keep = ?k.keep, changes = changes.len(), "synced: a path's versions settled by this computer's person");
        let files = changes.len();
        let act = SyncFolder {
            folder: folder.clone(),
            changes,
        };
        self.write(&act, &k.group, &folder, files).await.map(drop)
    }

    /// Which of `dirs` last refused a step, the directory itself gone or unreadable, for `/v1/groups`.
    pub(crate) fn vanished_of(&self, dirs: &[PathBuf]) -> Vec<PathBuf> {
        let gone = self.vanished.borrow();
        dirs.iter().filter(|d| gone.contains(*d)).cloned().collect()
    }

    /// Which of `dirs` have changes that wait, and why, for `/v1/groups`.
    pub(crate) fn waits_of(&self, dirs: &[PathBuf]) -> Vec<(PathBuf, super::pacing::Waits)> {
        let waits = self.waits.borrow();
        let waiting = |d: &PathBuf| Some((d.clone(), *waits.get(d)?));
        dirs.iter().filter_map(waiting).collect()
    }

    /// Who stands in `group`, as [`crate::RingRail::standings`] reads it;
    /// a group it leaves out is one whose register cannot be read here.
    pub(super) fn holders(&self, group: &str) -> Result<Holders, FolderError> {
        let groups = self.host.rail.standings().unwrap_or_default();
        let found = groups.into_iter().find(|(ns, _)| ns == group);
        let unread = || FolderError::Unread(group.into(), "who stands in it cannot be read".into());
        Ok(found.ok_or_else(unread)?.1.into_keys().collect())
    }

    /// Each synced directory's kept state on this computer, by its path.
    fn kept_files(&self) -> Result<Vec<PathBuf>, FolderError> {
        let unread = |e| FolderError::Read(self.data_dir.clone(), e);
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&self.data_dir).map_err(unread)? {
            let path = entry.map_err(unread)?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with("synced-") && name.ends_with(".json") {
                out.push(path);
            }
        }
        Ok(out)
    }

    /// Each kept state's path, size and mtime: whether one moved.
    pub(super) fn kept_at(&self) -> Result<Vec<(PathBuf, u64, SystemTime)>, FolderError> {
        let stat = |path: PathBuf| {
            let meta = std::fs::metadata(&path).map_err(io(&path))?;
            let mtime = meta.modified().map_err(io(&path))?;
            Ok((path, meta.len(), mtime))
        };
        self.kept_files()?.into_iter().map(stat).collect()
    }

    /// Every version a synced directory on this computer holds, as each
    /// was last taken or written: what the store keeps beside the layouts.
    pub(super) fn held_everywhere(&self) -> Result<Vec<ContentHash>, FolderError> {
        let mut out = Vec::new();
        for path in self.kept_files()? {
            let bytes = std::fs::read(&path).map_err(io(&path))?;
            let held: BTreeMap<SyncPath, Held> = serde_json::from_slice(&bytes)
                .map_err(|e| FolderError::Kept(path.clone(), e.to_string()))?;
            out.extend(held.into_values().map(|h| h.p.hash));
        }
        Ok(out)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "times each phase of a step for its trace (perf-1); no decision reads it"
    )]
    async fn step(
        &self,
        dir: &Path,
        group: &str,
        folder: &str,
        held: &mut Option<BTreeMap<SyncPath, Held>>,
        (look, pace, now): (&Look, &mut Pace, Instant),
    ) -> Result<usize, FolderError> {
        let t0 = Instant::now();
        let ms = |t: Instant| t.elapsed().as_millis() as u64;
        // A directory gone, or on another device than kept, is an unplugged disk, not a delete of its files.
        let on = device_of(dir);
        let kept_on = self.kept_device(group, folder);
        if on.is_none() || kept_on.is_some_and(|k| on != Some(Some(k))) {
            tracing::warn!(target: "folder", folder, dir = %dir.display(), ?on, ?kept_on, "synced: refused — the folder's directory is gone, or not on its disk, so nothing is deleted for the group");
            return Err(FolderError::Vanished(dir.into()));
        }
        if let (None, Some(Some(on))) = (kept_on, on) {
            self.keep_device(group, folder, on)?;
        }
        // Read before anything is sent or deleted, so a group that cannot
        // be read stops the step by its name.
        let (holders, placed) = (self.holders(group)?, self.layout(group)?);
        tracing::debug!(target: "folder", folder, placed = placed.placed.len(), holders = holders.len(), ms = ms(t0), "synced: the layout read");
        let kept = self.data_dir.join(format!("synced-{group}-{folder}.json"));
        // Kept state read once, then held and written on change (perf-2 f); unreadable is never read as nothing held,
        // or every file would resend without a base.
        let first = held.is_none();
        let held = match held {
            Some(held) => held,
            None => {
                let read: Option<BTreeMap<SyncPath, Held>> = crate::declared::read_json(&kept)
                    .map_err(|e| FolderError::Kept(kept.clone(), e))?;
                // A never-synced path is out of the copy's reach: held, walked or placed, never sent, taken or deleted.
                let read = read.unwrap_or_default().into_iter();
                held.insert(read.filter(|(rel, _)| !rel.never_synced()).collect())
            }
        };
        let was = held.clone();
        // An older record's `Apps/`-style path is let go, never deleted: its file stays, unsynced.
        held.retain(|rel, _| !rel.apps_by_case());
        let mut changes = Vec::new();
        let mut taken = BTreeMap::new();
        // What the record places at each path of this folder, so a file never held with those bytes is adopted.
        let ours = |p: &&Placed| p.folder == folder && !p.beside;
        let here = placed.placed.iter().filter(ours);
        let at: BTreeMap<&SyncPath, &Placed> = here.map(|p| (&p.path, p)).collect();
        let (mut seen, mut found, mut known) = (BTreeSet::new(), Vec::new(), None);
        // What this step took or fetched, held from the store's sweep until
        // the kept state names it.
        let mut hold: Vec<TempTag> = Vec::new();
        let (read_ms, t) = (ms(t0), Instant::now());
        // What is looked at: every file, or what the OS named; and under
        // which paths a file held but not found is a delete.
        let (walked, scopes) = match look {
            Look::Everything => (Self::walk(dir, "")?, vec![String::new()]),
            Look::Paths(paths) => Self::look_at(dir, paths)?,
        };
        let (walk_ms, t) = (ms(t), Instant::now());
        for (rel, path, meta) in walked {
            // Parsed on the write that makes it (syp-4 c): a name this
            // computer's disk holds that no folder carries is not sent.
            let mut rel = match SyncPath::parse(&rel) {
                Ok(rel) if rel.never_synced() => continue,
                Ok(rel) => rel,
                Err(why) => {
                    tracing::debug!(target: "folder", folder, path = rel, %why, "synced: not shared — not a path a folder carries");
                    continue;
                }
            };
            if rel.apps_by_case() {
                tracing::debug!(target: "folder", folder, path = %rel, "synced: not shared — its first part reads as `apps` where case is ignored, yet is not `apps`");
                continue;
            }
            // A disk that ignores case names a path it was given its own way; held as given, it is never sent as new.
            if !held.contains_key(&rel) && !at.contains_key(&rel) {
                let all = || folds(held.keys().chain(at.keys().copied()));
                rel = received(dir, (rel, &path), known.get_or_insert_with(all));
            }
            // Judged by the walk's stat of the file, as `take` judges what it
            // took against (folder.rs, its `was`).
            let same = |h: &Held| meta.len() == h.p.size && meta.modified().ok() == Some(h.mtime);
            if !seen.insert(rel.clone()) || held.get(&rel).is_some_and(same) {
                continue;
            }
            let was = held.get(&rel).map(|h| (h.p.size, h.mtime));
            tracing::debug!(target: "folder", folder, path = %rel, size = meta.len(), mtime = ?meta.modified().ok(), ?was, "synced: found on disk, changed since it was last held");
            found.push((rel, path, meta));
        }
        // A path not yet still, changed again within its window, or while this computer is paced, waits on the disk.
        found
            .retain(|(rel, _, meta)| pace.goes(rel, Some((meta.len(), meta.modified().ok())), now));
        // Taken several at once, each answered in the walk's order, never
        // the order the imports finished: the act names them so (perf-2 e).
        let took = n0_future::stream::iter(found)
            .map(|(rel, path, meta)| async move {
                let took = Instant::now();
                let tag = self.take(&path, &meta).await;
                (rel, path, meta, tag, ms(took))
            })
            .buffered_ordered(TAKE_AT_ONCE)
            .collect::<Vec<_>>()
            .await;
        for (rel, path, meta, tag, took_ms) in took {
            // Held as it was, so the next step, which the write wakes, takes it.
            let Some(tag) = tag? else {
                tracing::debug!(target: "folder", folder, path = %rel, ms = took_ms, "synced: not taken — written as it was taken; the next step takes it");
                continue;
            };
            let hash = tag.hash();
            hold.push(tag);
            tracing::debug!(target: "folder", folder, path = %rel, %hash, ms = took_ms, "synced: taken into the store");
            let hash = ContentHash::from_bytes(hash.into());
            let mtime = meta.modified().map_err(io(&path))?;
            // Never held, a file with the bytes placed there is adopted: sent with no base, it would be a conflict copy.
            let had = held.get(&rel).map(|h| &h.p).or(at.get(&rel).copied());
            if let Some(p) = had.filter(|p| p.hash == hash).cloned() {
                tracing::debug!(target: "folder", folder, path = %rel, held = held.contains_key(&rel), "synced: not sent — the bytes held or placed there, touched; held with its new mtime");
                held.insert(rel, Held { p, mtime });
                continue;
            }
            let base = held.get(&rel).map(|h| h.p.entry.clone());
            if base.is_none() {
                self.root(group, &placed, (&rel, hash)).await;
            }
            let now = Some((hash, meta.len()));
            let path = rel.clone();
            changes.push(Change { path, now, base });
            taken.insert(rel, (hash, mtime));
        }
        changes.extend(
            held.iter()
                .filter(|(rel, _)| !seen.contains(*rel) && scopes.iter().any(|s| under(rel, s)))
                .filter(|(rel, _)| pace.goes(rel, None, now))
                .map(|(rel, h)| Change {
                    path: rel.clone(),
                    now: None,
                    base: Some(h.p.entry.clone()),
                }),
        );
        let (take_ms, t) = (ms(t), Instant::now());
        let mut sent = changes.len();
        if !changes.is_empty() {
            let mut act = SyncFolder {
                folder: folder.into(),
                changes,
            };
            match self.write(&act, group, folder, act.changes.len()).await {
                Ok(_) => pace.went(act.changes.iter().map(|c| &c.path), now),
                Err(FolderError::Paced(secs)) => {
                    // Nothing is held as sent, so each change is found again when the hour allows, and goes as one.
                    pace.paced(
                        act.changes.iter().map(|c| &c.path),
                        now + Duration::from_secs(secs),
                    );
                    (sent, act.changes) = (0, Vec::new());
                    taken.clear();
                }
                Err(why) => return Err(why),
            }
            for c in act.changes {
                tracing::info!(target: "folder", folder, path = %c.path, now = ?c.now, base = ?c.base, "synced: a change sent");
                // Sent, its bytes are the group's, though another head may take its path and this step hold none of them.
                self.ours_in(group, c.now.map(|(h, _)| Hash::from(*h.as_bytes())))
                    .await;
                held.remove(&c.path);
            }
        }
        let (write_ms, t) = (ms(t), Instant::now());
        // Re-read past this step's own act; if the record turns unreadable between, the kept state stays and the next
        // step resends: a second head, never lost.
        let placed = match sent {
            0 => placed,
            _ => self.layout(group)?,
        };
        let awaiting = placed.awaiting.clone();
        let ours = |p: &&Placed| p.folder == folder && !p.path.never_synced();
        let placed: Vec<&Placed> = placed.placed.iter().filter(ours).collect();
        let (fetched, unwritten, waiting) = self
            .apply(
                dir,
                (group, folder),
                (&placed, &awaiting),
                &holders,
                held,
                &taken,
            )
            .await;
        hold.extend(fetched);
        self.waiting
            .send_modify(|m| drop(m.insert((group.into(), folder.into()), waiting)));
        let (apply_ms, t) = (ms(t), Instant::now());
        // Durable before the kept state names it: the store batches commits up to 500 ms apart (iroh-blobs 0.103
        // `BatchOptions`); a stop lost bytes (syp-4).
        if !hold.is_empty() {
            let synced = self.store.sync_db().await;
            synced.map_err(|e| FolderError::Store(dir.into(), e.to_string()))?;
            tracing::debug!(target: "folder", folder, held = hold.len(), "synced: what the step took or fetched made durable");
        }
        // Each new version tagged as this group's; all at a first read, so a kept state from before the tags counts.
        let new = held
            .iter()
            .filter(|(path, h)| first || was.get(*path) != Some(*h));
        let new: Vec<_> = new.map(|(_, h)| Hash::from(*h.p.hash.as_bytes())).collect();
        self.ours_in(group, new).await;
        let wrote = match *held == was {
            true => Ok(()),
            false => write_whole(&kept, &serde_json::to_vec(&held).unwrap_or_default()),
        };
        drop(hold);
        // Each file looked at once, though the OS named it and its directory.
        let files = seen.len();
        tracing::debug!(target: "folder", folder, files, sent, unwritten, read_ms, walk_ms, take_ms, write_ms, apply_ms, kept_ms = ms(t), ms = ms(t0), "synced: a step");
        wrote.map(|()| unwritten)
    }

    /// Writes the layout into `dir`, updating `held`, deleting no `awaiting` key's file: what it fetched, files left
    /// unwritten, and whose no member gave.
    async fn apply(
        &self,
        dir: &Path,
        (group, folder): (&str, &str),
        (placed, awaiting): (&[&Placed], &BTreeSet<String>),
        standing: &Holders,
        held: &mut BTreeMap<SyncPath, Held>,
        taken: &BTreeMap<SyncPath, (ContentHash, SystemTime)>,
    ) -> (Vec<TempTag>, usize, BTreeMap<String, usize>) {
        let mut hold = Vec::new();
        let root = match super::confined::Root::open(dir) {
            Ok(root) => root,
            Err(why) => {
                tracing::warn!(target: "folder", folder, %why, "synced: the directory cannot be opened, so no incoming path is touched");
                return (hold, placed.len(), BTreeMap::new());
            }
        };
        tracing::debug!(target: "folder", folder, placed = placed.len(), "synced: the layout to write");
        let paths: BTreeSet<&SyncPath> = placed.iter().map(|p| &p.path).collect();
        for (rel, h) in held.clone() {
            if paths.contains(&rel) {
                continue;
            }
            if awaiting.contains(&h.p.entry.key) {
                tracing::debug!(target: "folder", folder, path = %rel, key = h.p.entry.key, "synced: not deleted, though the record places nothing there — its writer's lines wait on lines not held here");
                continue;
            }
            if root.unchanged(Path::new(rel.as_str()), Some((h.p.size, h.mtime))) {
                let gone = root.remove(Path::new(rel.as_str()));
                tracing::info!(target: "folder", folder, path = %rel, ?gone, "synced: deleted, the record placing nothing there");
                if gone.is_ok() {
                    held.remove(&rel);
                }
            } else {
                tracing::debug!(target: "folder", folder, path = %rel, "synced: not deleted, the record placing nothing there — the disk changed since it was last held");
            }
        }
        // This computer's entries by path and hash, each taken file found by key: a scan per file was 95.3 s of 100,000
        // files' first step (perf-1 §9; perf-2 b).
        let mut mine: BTreeMap<(&SyncPath, ContentHash), &Placed> = BTreeMap::new();
        for &q in placed.iter().filter(|q| q.entry.key == self.host.actor) {
            mine.entry((&q.entry.path, q.hash)).or_insert(q);
        }
        for (path, &(hash, mtime)) in taken {
            if let Some(q) = mine.get(&(path, hash)) {
                let p = Placed {
                    path: path.clone(),
                    ..(*q).clone()
                };
                held.insert(path.clone(), Held { p, mtime });
            }
        }
        let mut fetches = Vec::new();
        for &p in placed {
            let before = held.get(&p.path);
            if before.is_some_and(|h| h.p.entry == p.entry) {
                continue;
            }
            let was = before.map(|h| (h.p.size, h.mtime));
            if !root.unchanged(Path::new(p.path.as_str()), was) {
                tracing::debug!(target: "folder", folder, path = %p.path, "synced: not written — the disk changed since it was last held, and is never written over");
                continue;
            }
            if before.is_none_or(|h| h.p.hash != p.hash) {
                fetches.push((p.clone(), was));
                continue;
            }
            match root.metadata(Path::new(p.path.as_str())) {
                Ok((_, mtime)) => {
                    let p = p.clone();
                    held.insert(p.path.clone(), Held { p, mtime });
                }
                Err(why) => {
                    tracing::warn!(target: "folder", folder, path = %p.path, %why, "synced: the bytes held, now another entry's, but its mtime cannot be read, so it is held as before");
                }
            }
        }
        // Fetched FETCH_AT_ONCE at once, each written when it is held
        // (perf-2 g).
        let root = &root;
        let fetched = n0_future::stream::iter(fetches)
            .map(|(p, expected)| async move {
                let tag = self
                    .fetch_placed((group, folder), &p, root, standing, expected)
                    .await;
                (p, tag)
            })
            .buffered_unordered(FETCH_AT_ONCE)
            .collect::<Vec<_>>()
            .await;
        let (mut unwritten, mut waiting) = (0, BTreeMap::new());
        for (p, tag) in fetched {
            let tag = match tag {
                Ok(tag) => tag,
                Err(why) => {
                    unwritten += 1;
                    if matches!(why, Unfetched::NoHolder) {
                        *waiting.entry(p.entry.key.clone()).or_default() += 1;
                    }
                    continue;
                }
            };
            hold.push(tag);
            match root.metadata(Path::new(p.path.as_str())) {
                Ok((_, mtime)) => drop(held.insert(p.path.clone(), Held { p, mtime })),
                Err(why) => {
                    tracing::warn!(target: "folder", folder, path = %p.path, %why, "synced: written, but its mtime cannot be read, so it is not held");
                    unwritten += 1;
                }
            }
        }
        (hold, unwritten, waiting)
    }

    /// Blob `hash` as one store export of `size` + 1 bytes, to tell a longer blob; not `BlobReader`, which re-exports
    /// on each pause (slow on Windows). Fused.
    fn exported(&self, hash: Hash, size: u64) -> impl tokio::io::AsyncRead + Unpin {
        let all = 0..size.saturating_add(1);
        let items = self.store.blobs().export_ranges(hash, all).stream().fuse();
        tokio_util::io::StreamReader::new(Box::pin(items.filter_map(|item| match item {
            Item::Data(leaf) => Some(Ok(leaf.data)),
            Item::Size(_) => None,
            Item::Error(e) => Some(Err(std::io::Error::other(e))),
        })))
    }

    /// Fetches `p`'s version from a member in the group, writer first, and writes it at `at`; held from the sweep by
    /// its tag, or why not ([`Unfetched`]).
    #[expect(
        clippy::disallowed_methods,
        reason = "times each fetch and each export for their traces (perf-1); no decision reads it"
    )]
    async fn fetch_placed(
        &self,
        (group, folder): (&str, &str),
        p: &Placed,
        root: &super::confined::Root,
        standing: &Holders,
        expected: Option<(u64, SystemTime)>,
    ) -> Result<TempTag, Unfetched> {
        let ms = |t: Instant| t.elapsed().as_millis() as u64;
        let hash = Hash::from_bytes(*p.hash.as_bytes());
        tracing::debug!(target: "folder", folder, path = %p.path, %hash, size = p.size, from = p.entry.key, seq = p.entry.seq, "synced: to fetch, the layout placing it here");
        let tag = self.store.tags().temp_tag(hash).await;
        let tag = tag.inspect_err(|why| tracing::warn!(target: "folder", folder, path = %p.path, %hash, %why, "synced: not fetched — the store cannot hold it from its sweep")).map_err(|_| Unfetched::NotWritten)?;
        let fetched = Instant::now();
        let mut from = vec![p.entry.key.clone()];
        from.extend(standing.iter().filter(|k| **k != p.entry.key).cloned());
        if let Err(why) = self.hold(group, hash, &from).await {
            tracing::warn!(target: "folder", folder, path = %p.path, %hash, ?why, "synced: not written — no member gave it, verified");
            return Err(Unfetched::NoHolder);
        }
        let (fetch_ms, exported) = (ms(fetched), Instant::now());
        let wrote = root
            .copy(
                Path::new(p.path.as_str()),
                self.exported(hash, p.size),
                expected,
                p.size,
            )
            .await;
        if let Err(why) = wrote {
            tracing::warn!(target: "folder", folder, path = %p.path, %hash, %why, "synced: not written into the directory");
            return Err(Unfetched::NotWritten);
        }
        tracing::info!(target: "folder", folder, path = %p.path, %hash, from = p.entry.key, seq = p.entry.seq, beside = p.beside, fetch_ms, export_ms = ms(exported), "synced: written into the directory");
        Ok(tag)
    }
}
