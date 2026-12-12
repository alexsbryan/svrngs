// SPDX-License-Identifier: AGPL-3.0-or-later
//! A shown folder on disk: its handle, the walk, a file opened a name at a time with no link followed, the yes kept.

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::{by_name, of_file, Found, Held, Proposed, Read, Refused, SourcePath, Walked, Yes};
use super::{MOST_BYTES, MOST_VISITED, SNIFF, WALK_WITHIN};
use crate::lend::{Answer, Lend, LendError, LendName};

/// Why a file of a lend's code isn't read, a closed set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// Not in the list its lender said yes to, or no longer reached by the rules: ignored, named like a secret, or gone.
    NotListed,
    /// Listed, and held back now.
    Held(Held),
    /// Its folder can't be read as the one shown.
    Folder(Refused),
    /// Opened, and unreadable.
    Unreadable,
}

/// Where lend `name`'s yes is kept: beside its declaration, owner-only, and taken back with it ([`crate::lend::withdraw`]).
pub fn yes_path(data_dir: &Path, name: &LendName) -> PathBuf {
    data_dir.join("source").join(format!("{name}.json"))
}

/// Lend `name`'s yes, where its lend's file says its code is shown; none where it isn't, or no yes is kept.
pub fn kept(data_dir: &Path, name: &LendName, shown: bool) -> Option<Yes> {
    let read = shown.then(|| crate::declared::read_json(&yes_path(data_dir, name)));
    tracing::debug!(target: "source", lend = %name, shown, read = ?read.as_ref().map(|r| r.as_ref().map(Option::is_some)), "source: the yes kept for a lend, read only where its file says its code is shown");
    read?.ok()?
}

/// Keeps `yes` for lend `name` and marks its file shown since `now`, under the lend's lock; `false` if it lends none by
/// that name.
pub fn keep(data_dir: &Path, name: &LendName, yes: &Yes, now: i64) -> Result<bool, LendError> {
    let path = yes_path(data_dir, name);
    let mut wrote = Ok(());
    let lent = crate::lend::mutate(data_dir, name, |lend| {
        let text = serde_json::to_vec_pretty(yes).expect("a yes serializes");
        wrote = crate::declared::write_secret(&path, &text);
        if wrote.is_ok() {
            let code = super::Code {
                since: now,
                files: None,
            };
            lend.terms.source = Some(code);
        }
    })?;
    tracing::debug!(target: "source", lend = %name, lent, files = yes.files.len(), ok = wrote.is_ok(), "source: a yes kept, and the lend's file marked shown");
    wrote.map_err(|(path, source)| LendError::Unwritable { path, source })?;
    // A yes answers what was proposed.
    unpropose(data_dir, name)?;
    Ok(lent)
}

/// Lend `lend`'s yes to what `walked` shows of `folder` (`id`), for the groups it reaches now; kept from now.
pub fn said_yes(
    data_dir: &Path,
    lend: &Lend,
    (folder, id): (PathBuf, (u64, u64)),
    walked: &Walked,
) -> Result<bool, LendError> {
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let yes = Yes::of(folder, id, walked, ids.iter().cloned().collect());
    keep(
        data_dir,
        &lend.name,
        &yes,
        crate::door::unix_now().unwrap_or_default(),
    )
}

/// Stops showing lend `name`'s code: its file marked not shown, then its yes taken back, under the lend's lock.
pub fn stop(data_dir: &Path, name: &LendName) -> Result<bool, LendError> {
    let path = yes_path(data_dir, name);
    let mut gone = Ok(false);
    let lent = crate::lend::mutate(data_dir, name, |lend| {
        lend.terms.source = None;
        gone = crate::declared::gone(&path);
    })?;
    tracing::debug!(target: "source", lend = %name, lent, ?gone, "source: its code not shown any more, and its yes taken back");
    gone.map_err(|source| LendError::Unwritable { path, source })?;
    unpropose(data_dir, name)?;
    Ok(lent)
}

/// Where what was proposed for lend `name` is kept: beside its yes, read by its lender's page alone.
pub fn proposed_path(data_dir: &Path, name: &LendName) -> PathBuf {
    data_dir
        .join("source")
        .join(format!("{name}.proposed.json"))
}

/// Keeps `proposed` for lend `name`, owner-only, the newest in place of any before.
pub fn propose(data_dir: &Path, name: &LendName, proposed: &Proposed) -> Result<(), LendError> {
    let text = serde_json::to_vec_pretty(proposed).expect("what was proposed serializes");
    let wrote = crate::declared::write_secret(&proposed_path(data_dir, name), &text);
    tracing::debug!(target: "source", lend = %name, ok = wrote.is_ok(), "source: a folder proposed for a lend's code, never shown until a yes");
    wrote.map_err(|(path, source)| LendError::Unwritable { path, source })
}

/// What was proposed for lend `name`, where it is kept and readable.
pub fn proposed(data_dir: &Path, name: &LendName) -> Option<Proposed> {
    let read = crate::declared::read_json(&proposed_path(data_dir, name));
    tracing::debug!(target: "source", lend = %name, read = ?read.as_ref().map(Option::is_some), "source: what was proposed for a lend's code, read");
    read.ok()?
}

/// Drops what was proposed for lend `name`: a yes, Not now, stop or unshare. `false` where none was kept.
pub fn unpropose(data_dir: &Path, name: &LendName) -> Result<bool, LendError> {
    let path = proposed_path(data_dir, name);
    let gone = crate::declared::gone(&path);
    tracing::debug!(target: "source", lend = %name, ?gone, "source: what was proposed for a lend's code, dropped");
    gone.map_err(|source| LendError::Unwritable { path, source })
}

/// The folders this computer keeps in step with group `id`: never shown as a lend's code, being the group's already.
pub fn folders(data_dir: &Path, id: &str) -> Vec<PathBuf> {
    let dirs = crate::folder::dirs_of(data_dir, id);
    dirs.inspect_err(|why| tracing::debug!(target: "source", group = id, why, "source: a group's folders unreadable, so none is refused by it")).unwrap_or_default()
}

/// `folder` with `~` for the home folder, as its lender reads it.
pub fn shown(folder: &Path, home: Option<&Path>) -> String {
    let under = home.and_then(|h| folder.strip_prefix(h).ok());
    under.map_or(folder.display().to_string(), |p| {
        format!("~/{}", p.display())
    })
}

/// `typed` as a folder, its `~` the home folder.
pub fn expanded(typed: &str, home: Option<&Path>) -> PathBuf {
    match (
        typed.strip_prefix("~/").or((typed == "~").then_some("")),
        home,
    ) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(typed),
    }
}

/// The folder of the program answering on a lend's port, from `answers`; none where it runs from a place directly in home.
pub fn suggested(answers: &[Answer], home: Option<&Path>) -> Option<PathBuf> {
    let ran = answers.iter().find_map(|a| match a {
        Answer::Program {
            folder: Some(f), ..
        } => Some(expanded(f, home)),
        _ => None,
    });
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    // A program run from a place directly in home, Documents or ~/.config, has no folder of its own to suggest.
    ran.filter(|f| !super::personal(&whole(f), home.map(whole).as_deref()))
}

/// `folder` whole and as the one it is, and what a walk of it shows for lend `name`; or why it isn't shown.
pub fn looked(
    data_dir: &Path,
    folder: &Path,
    home: Option<&Path>,
    name: &LendName,
) -> Result<(PathBuf, (u64, u64), Walked), Refused> {
    let folder = std::fs::canonicalize(folder).map_err(|_| Refused::NotAFolder)?;
    let home = home.and_then(|h| std::fs::canonicalize(h).ok());
    let data = std::fs::canonicalize(data_dir).unwrap_or(data_dir.to_path_buf());
    let held = crate::group::groups(data_dir)
        .into_iter()
        .map(|s| (s.name().to_string(), s.id().to_string()));
    let groups: Vec<(String, PathBuf)> = held
        .flat_map(|(n, id)| {
            folders(data_dir, &id)
                .into_iter()
                .map(move |d| (n.clone(), d))
        })
        .collect();
    if let Some(refused) = super::refused(&folder, home.as_deref(), &data, &groups) {
        return Err(refused);
    }
    let (handle, id) = root(&folder, None)?;
    let walked = walk(&folder, &handle, None)?;
    super::fits(&walked)?;
    tracing::debug!(target: "source", lend = %name, folder = %folder.display(), shown = walked.shown().0.len(), "source: a folder looked through for a lend's code");
    Ok((folder, id, walked))
}

/// What stands of a lend's yes now: the yes, a walk of its folder or why none, files and groups waiting, and why files
/// added since aren't offered.
#[derive(Debug)]
pub struct Standing {
    pub yes: Option<Yes>,
    pub walked: Result<Walked, Refused>,
    /// Files the walk shows that the yes doesn't name, offered only within the limits.
    pub waiting: Vec<SourcePath>,
    /// Over the limits, so files added since aren't offered.
    pub unoffered: Option<Refused>,
    /// The ids of groups the lend reaches that the yes doesn't name.
    pub unasked: Vec<String>,
}

/// What stands of `lend`'s yes, its code shown: read now from its folder.
pub fn standing(data_dir: &Path, lend: &Lend) -> Standing {
    let yes = kept(data_dir, &lend.name, true);
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let unasked = (ids.iter())
        .filter(|id| yes.as_ref().is_some_and(|y| !y.groups.contains(*id)))
        .cloned()
        .collect();
    let walked = yes.as_ref().ok_or(Refused::NotAFolder).and_then(|y| {
        let (handle, _) = root(&y.folder, Some((y.dev, y.ino)))?;
        walk(&y.folder, &handle, None)
    });
    let unoffered = walked.as_ref().ok().and_then(|w| super::fits(w).err());
    let waiting = match (&yes, &walked, &unoffered) {
        (Some(yes), Ok(walked), None) => yes.waiting(walked).into_iter().cloned().collect(),
        _ => Vec::new(),
    };
    tracing::debug!(target: "source", lend = %lend.name, kept = yes.is_some(), read = walked.is_ok(), ?unoffered, waiting = waiting.len(), ?unasked, "source: what stands of a yes: files and groups added since, each waiting, files offered within the limits");
    Standing {
        yes,
        walked,
        waiting,
        unoffered,
        unasked,
    }
}

/// The folder `folder` opened as a handle; refused where it isn't a folder, or isn't the one `was`, its device and inode
/// at the yes.
#[cfg(unix)]
// A stat's fields differ in width across unix systems (st_dev is i32 on a Mac), so each is cast to one.
#[allow(clippy::unnecessary_cast)]
pub fn root(
    folder: &Path,
    was: Option<(u64, u64)>,
) -> Result<(std::os::fd::OwnedFd, (u64, u64)), Refused> {
    use rustix::fs::{FileType, Mode, OFlags};
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let opened = rustix::fs::open(folder, flags, Mode::empty())
        .and_then(|fd| Ok((rustix::fs::fstat(&fd)?, fd)));
    let refused = match &opened {
        Ok((stat, _)) if !FileType::from_raw_mode(stat.st_mode as _).is_dir() => {
            Some(Refused::NotAFolder)
        }
        Ok((stat, _)) if was.is_some_and(|w| w != (stat.st_dev as u64, stat.st_ino as u64)) => {
            Some(Refused::Replaced)
        }
        Ok(_) => None,
        Err(_) => Some(Refused::NotAFolder),
    };
    tracing::debug!(target: "source", folder = %folder.display(), ?refused, error = ?opened.as_ref().err(), "source: a folder opened as a handle, and held to the one shown");
    match (refused, opened) {
        (None, Ok((stat, fd))) => Ok((fd, (stat.st_dev as u64, stat.st_ino as u64))),
        (refused, _) => Err(refused.unwrap_or(Refused::NotAFolder)),
    }
}

/// A regular file beneath `root`: each name on `path` opened in turn, none a link. Never a path joined to a folder.
#[cfg(unix)]
fn opened(
    root: &std::os::fd::OwnedFd,
    path: &SourcePath,
) -> std::io::Result<(std::fs::File, rustix::fs::Stat)> {
    use rustix::fs::{FileType, Mode, OFlags};
    let names: Vec<&str> = path.names().collect();
    let (file, folders) = names.split_last().expect("a path names something");
    let mut at: Option<std::os::fd::OwnedFd> = None;
    let folder = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    for name in folders {
        let next = rustix::fs::openat(at.as_ref().unwrap_or(root), *name, folder, Mode::empty())?;
        at = Some(next);
    }
    // NONBLOCK, so a pipe named like a listed file is refused below, never waited on.
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let fd = rustix::fs::openat(at.as_ref().unwrap_or(root), *file, flags, Mode::empty())?;
    let stat = rustix::fs::fstat(&fd)?;
    if !FileType::from_raw_mode(stat.st_mode as _).is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok((std::fs::File::from(fd), stat))
}

/// Opening beneath a handle with no link followed exists only where svrngs has it; elsewhere nothing is shown.
#[cfg(not(unix))]
pub fn root(folder: &Path, _: Option<(u64, u64)>) -> Result<(std::fs::File, (u64, u64)), Refused> {
    tracing::debug!(target: "source", folder = %folder.display(), "source: refused — no open refusing every link on a path on this system");
    Err(Refused::Elsewhere)
}

#[cfg(not(unix))]
fn opened(_: &std::fs::File, _: &SourcePath) -> std::io::Result<(std::fs::File, Stat)> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(unix))]
struct Stat {
    st_size: u64,
    st_nlink: u64,
    st_mtime: i64,
}

#[cfg(unix)]
type Root = std::os::fd::OwnedFd;
#[cfg(not(unix))]
type Root = std::fs::File;

/// The opened file at `path` beneath `root`, held to the rules: its size, when it changed, and what holds it back.
// A stat's fields differ in width across unix systems (st_dev is i32 on a Mac), so each is cast to one.
#[allow(clippy::unnecessary_cast)]
fn look(root: &Root, path: &SourcePath) -> std::io::Result<(u64, i64, Option<Held>)> {
    let (file, stat) = opened(root, path)?;
    let mut head = Vec::with_capacity(SNIFF);
    file.take(SNIFF as u64).read_to_end(&mut head)?;
    let bytes = stat.st_size as u64;
    Ok((
        bytes,
        stat.st_mtime as i64,
        of_file(stat.st_nlink as u64, bytes, &head),
    ))
}

/// The files of `folder` (`root`) the rules reach: git's ignores read by a library, held names unentered; `only`: one.
pub fn walk(folder: &Path, root: &Root, only: Option<&SourcePath>) -> Result<Walked, Refused> {
    let began = crate::door::unix_now().unwrap_or_default();
    let mut walk = ignore::WalkBuilder::new(folder);
    walk.standard_filters(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(true)
        .parents(true);
    walk.require_git(false)
        .follow_links(false)
        .sort_by_file_name(Ord::cmp);
    let target = only.map(|p| folder.join(p.as_str()));
    walk.filter_entry(move |e| {
        let named = e.depth() == 0 || by_name(&e.file_name().to_string_lossy()).is_none();
        named && target.as_ref().is_none_or(|t| t.starts_with(e.path()))
    });
    let (mut walked, mut tops, mut visited) = (Walked::default(), BTreeSet::new(), 0);
    for entry in walk.build() {
        let Ok(entry) = entry.inspect_err(|e| tracing::debug!(target: "source", error = %e, "source: an entry the walk couldn't read, passed over")) else {
            continue;
        };
        visited += 1;
        let late = visited % 256 == 0
            && crate::door::unix_now().unwrap_or_default() - began > WALK_WITHIN.as_secs() as i64;
        if visited > MOST_VISITED || late {
            tracing::debug!(target: "source", folder = %folder.display(), visited, "source: refused — the walk ran past its time or its entries");
            return Err(Refused::TooSlow);
        }
        let relative = entry
            .path()
            .strip_prefix(folder)
            .ok()
            .and_then(Path::to_str);
        let Some(path) = relative
            .filter(|r| !r.is_empty())
            .and_then(|r| SourcePath::parse(r).ok())
        else {
            continue;
        };
        let kind = entry.file_type();
        if entry.depth() == 1 {
            tops.insert(path.to_string());
        }
        let (bytes, changed, held) = match kind {
            Some(k) if k.is_dir() => continue,
            Some(k) if k.is_symlink() => (0, 0, Some(Held::Link)),
            Some(k) if k.is_file() => match look(root, &path) {
                Ok(looked) => looked,
                Err(e) => {
                    tracing::debug!(target: "source", path = %path, error = %e, "source: not opened as a regular file beneath the folder, so not listed");
                    continue;
                }
            },
            _ => {
                tracing::debug!(target: "source", path = %path, ?kind, "source: a pipe, socket or device, never opened, so not listed");
                continue;
            }
        };
        walked.files.push(Found {
            path,
            bytes,
            changed,
            held,
        });
    }
    if only.is_none() {
        let top = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for entry in top.filter(|e| !tops.contains(&*e.file_name().to_string_lossy())) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let held = by_name(&name).unwrap_or(Held::Ignored);
            walked
                .held
                .push((name, entry.file_type().is_ok_and(|t| t.is_dir()), held));
        }
    }
    tracing::debug!(target: "source", folder = %folder.display(), only = ?only.map(SourcePath::as_str), visited, files = walked.files.len(), held = walked.held.len(), "source: a folder walked by the rules");
    Ok(walked)
}

/// The file at `path` of `yes`'s folder as text, every rule asked again now, on the handle that was opened.
// A stat's fields differ in width across unix systems (st_dev is i32 on a Mac), so each is cast to one.
#[allow(clippy::unnecessary_cast)]
pub fn read(yes: &Yes, path: &SourcePath) -> Result<Read, Unread> {
    if !yes.files.contains(path) {
        tracing::debug!(target: "source", %path, "source: refused — not in the list its lender said yes to");
        return Err(Unread::NotListed);
    }
    let (root, _) = root(&yes.folder, Some((yes.dev, yes.ino))).map_err(Unread::Folder)?;
    let walked = walk(&yes.folder, &root, Some(path)).map_err(Unread::Folder)?;
    let Some(found) = walked.files.into_iter().find(|f| f.path == *path) else {
        tracing::debug!(target: "source", %path, "source: refused — the rules no longer reach it: ignored, named like a secret, or gone");
        return Err(Unread::NotListed);
    };
    if let Some(held) = found.held {
        tracing::debug!(target: "source", %path, ?held, "source: refused — listed, and held back now");
        return Err(Unread::Held(held));
    }
    let (file, stat) = opened(&root, path).map_err(|_| Unread::Unreadable)?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Unread::Unreadable)?;
    let size = bytes.len() as u64;
    // Read whole, so `of_file` holds all of it to the text rule, not its head alone.
    let held = of_file(stat.st_nlink as u64, size, &bytes);
    tracing::debug!(target: "source", %path, bytes = size, ?held, "source: a file read on its handle, held to the rules once more, its bytes never traced");
    match held {
        Some(held) => Err(Unread::Held(held)),
        None => Ok(Read {
            path: path.clone(),
            bytes: size,
            changed: stat.st_mtime as i64,
            text: String::from_utf8(bytes).map_err(|_| Unread::Unreadable)?,
        }),
    }
}
