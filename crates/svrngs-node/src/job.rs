// SPDX-License-Identifier: AGPL-3.0-or-later
//! The service a program runs in, read from the OS to name, grant and renew a lend kept through restarts (svrn-docs
//! KEEP_SHARING_ON_RESTART §2).

#[cfg(any(target_os = "macos", test))]
pub(crate) mod mac;

use std::collections::{BTreeMap, BTreeSet};

use eudoxia_community::binding::{self, Process};
use serde::{Deserialize, Serialize};

/// What a lender granted approving a unit's job: the unit and a hash of the files deciding what it runs, less system
/// files and Keeper's [`Added`] lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    pub unit: String,
    pub files: String,
}

impl std::fmt::Display for Keep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.unit)
    }
}

/// A unit as its user manager says now, to renew: its grant as one made now, its files hashed whole, and its subtree's
/// cgroups (this boot's ids).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub keep: Keep,
    /// Its `~/.config/` files hashed whole, as the last release granted: [`Added`]'s lines in, generated units out. On
    /// a Mac, `keep`'s own hash.
    pub whole: String,
    pub scope: Scope,
}

impl Now {
    /// Whether `granted` covers this unit now: by what runs, or once by the last release's whole-file hash, then
    /// rewritten as made now. The one comparison.
    pub fn grants(&self, granted: &Keep) -> bool {
        let runs = *granted == self.keep;
        let whole = granted.unit == self.keep.unit && granted.files == self.whole;
        tracing::debug!(target: "job", unit = %self.keep.unit, runs, whole, "job: a grant against its unit now, by what runs, by its files whole, or by neither");
        runs || whole
    }
}

/// The six settings svrngs-keeper adds for a program's rules, left out of a grant's hash: none changes what runs.
/// Keeper is held to them in tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    /// `Slice=kept.slice`
    Slice,
    /// `OOMScoreAdjust=1000`
    OomScore,
    /// `OOMPolicy=kill`
    OomPolicy,
    /// `CPUQuota=<digits>%`
    Cores,
    /// `MemoryMax=<digits>`
    Memory,
    /// `MemorySwapMax=0`
    NoSwap,
}

impl Added {
    /// `line`, without its newline, as one of them; none is its person's.
    pub fn read(line: &[u8]) -> Option<Added> {
        let digits = |n: &[u8]| !n.is_empty() && n.iter().all(u8::is_ascii_digit);
        let cores = line.strip_prefix(b"CPUQuota=");
        let cores = cores.and_then(|n| n.strip_suffix(b"%"));
        match (line, cores, line.strip_prefix(b"MemoryMax=")) {
            (b"Slice=kept.slice", ..) => Some(Added::Slice),
            (b"OOMScoreAdjust=1000", ..) => Some(Added::OomScore),
            (b"OOMPolicy=kill", ..) => Some(Added::OomPolicy),
            (b"MemorySwapMax=0", ..) => Some(Added::NoSwap),
            (_, Some(n), _) if digits(n) => Some(Added::Cores),
            (_, _, Some(n)) if digits(n) => Some(Added::Memory),
            _ => None,
        }
    }
}

/// `body` as a grant covers it, and the [`Added`] lines left out: standalone settings neither systemd nor Podman joins,
/// not overriding an earlier key.
pub fn runs(body: &[u8]) -> (Vec<u8>, Vec<Added>) {
    let (mut kept, mut left, mut whole) = (Vec::with_capacity(body.len()), Vec::new(), true);
    let mut keys = BTreeSet::new();
    for line in body.split_inclusive(|&b| b == b'\n') {
        let text = line.strip_suffix(b"\n").unwrap_or(line);
        let key = text.split(|&b| b == b'=').next().unwrap_or(text);
        let first = keys.insert(key.trim_ascii());
        match Added::read(text).filter(|_| whole && first) {
            Some(added) => left.push(added),
            None => kept.extend_from_slice(line),
        }
        whole = text.first().is_some_and(u8::is_ascii_alphabetic)
            && !String::from_utf8_lossy(text).trim_end().ends_with('\\')
            && !text.iter().any(|b| matches!(b, b'\r' | 0));
    }
    (kept, left)
}

/// A unit's two hashes: as a grant made now covers its files, and as the last release did, under `config` whole; with
/// no [`Added`] lines they agree.
pub fn hashes(files: &[(String, Vec<u8>)], config: &str) -> (String, String) {
    let hashed = |files: &[(String, Vec<u8>)]| {
        let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
        for (path, body) in files {
            hash.update(format!("{path}\0{}\0", body.len()).as_bytes());
            hash.update(body);
        }
        hex::encode(hash.finish())
    };
    let cover = |(path, body): &(String, Vec<u8>)| {
        let (kept, left) = runs(body);
        tracing::debug!(target: "job", path, ?left, "job: the lines of Keeper's left out of one of a unit's files, as its grant covers it");
        (path.clone(), kept)
    };
    let covered: Vec<_> = files.iter().map(cover).collect();
    let yours = |(path, _): &&(String, Vec<u8>)| place(path, config, None) == Place::Yours;
    let then: Vec<_> = files.iter().filter(yours).cloned().collect();
    (hashed(&covered), hashed(&then))
}

/// Where a file systemd names for a unit lies, which is what a grant
/// does with it: a closed set, so none is passed over unsaid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Under `~/.config/`: its person's, hashed.
    Yours,
    /// Under a generator's folder in the user manager's runtime folder, for a [`Place::Yours`] source: what systemd
    /// runs of it, hashed with it.
    Generated,
    /// Under `/usr/` or `/etc/`: the system's, which this account cannot
    /// write. Passed over.
    System,
    /// Anywhere else, where this account can write and no grant looks: a
    /// unit with one is not granted and not renewed.
    Elsewhere,
}

/// Where `path` lies, by where it leads ([`led`]); `made` counts only for a unit with a source of its person's. A path
/// climbing out (`..`) is under none.
fn place(path: &str, config: &str, made: Option<&str>) -> Place {
    let to = led(path);
    let under = |dir: &str| to.starts_with(dir) && !to.contains("/../");
    let place = match () {
        () if under(config) => Place::Yours,
        () if made.is_some_and(under) => Place::Generated,
        () if under("/usr/") || under("/etc/") => Place::System,
        () => Place::Elsewhere,
    };
    tracing::debug!(target: "job", path, led = to, config, ?made, ?place, "job: where a unit's file leads, and so where it lies");
    place
}

/// Where `path` leads, links followed as systemd reads it, so `/home` linked to `/var/home` is one folder; a missing
/// path is itself and its unit refused.
fn led(path: &str) -> String {
    let to = std::fs::canonicalize(path);
    to.map_or_else(|_| path.to_owned(), |to| to.display().to_string())
}

/// The settings folder `~/.config/` of the home `home`, where it leads
/// ([`led`]), with its last `/`, as [`place`] reads one.
pub fn settings(home: &str) -> String {
    led(&format!("{home}/.config")) + "/"
}

/// A unit's files a grant hashes, in order, or why not: systemd's paths read by shell rules (`shlex`); a file elsewhere
/// or `NeedDaemonReload` refuses.
pub fn files(said: &Said, config: &str, made: Option<&str>) -> Result<Vec<String>, &'static str> {
    let one = |key: &str| said.get(key).cloned().unwrap_or_default();
    if one("NeedDaemonReload") == "yes" {
        return Err("its files changed and it has not read them yet");
    }
    let (source, fragment) = (one("SourcePath"), one("FragmentPath"));
    let made = made.filter(|_| place(&source, config, None) == Place::Yours);
    let rest = shlex::split(&one("DropInPaths")).ok_or("the list of its files can't be read")?;
    let paths = [source, fragment].into_iter().chain(rest);
    let placed = |path: String| (place(&path, config, made), path);
    let mut named: Vec<_> = paths.filter(|path| !path.is_empty()).map(placed).collect();
    tracing::debug!(target: "job", unit = one("Id"), ?named, "job: each file its user manager names for a unit, and where it lies");
    if named.iter().any(|(place, _)| *place == Place::Elsewhere) {
        return Err("a file outside your settings folder decides what it runs");
    }
    named.retain(|(place, _)| *place != Place::System);
    Ok(named.into_iter().map(|(_, path)| path).collect())
}

/// What a job runs as, to judge a socket by: a unit's cgroup subtree (this boot's ids), or a Mac agent's root process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Cgroups(BTreeSet<u64>),
    #[cfg(target_os = "macos")]
    Agent(Process),
}

/// The subtree a unit's `ControlGroup` names, under `/sys/fs/cgroup`; none for none or the root, which holds every
/// program.
pub fn subtree(group: &str) -> Option<Scope> {
    let rooted = group.starts_with('/') && group != "/";
    let ids = rooted.then(|| cgroups(format!("/sys/fs/cgroup{group}").into()).map(|(_, id)| id));
    let scope = ids.map(|ids| Scope::Cgroups(ids.collect()));
    tracing::debug!(target: "job", group, ?scope, "job: the cgroups a unit's processes run in, or none");
    scope
}

/// Whether `scope` holds a socket: made in one of its cgroups, or held by one process at least, each below its agent.
pub fn holds(
    scope: &Scope,
    cgroup: Option<u64>,
    holders: &BTreeSet<Process>,
    descends: impl Fn(Process, Process) -> bool,
) -> bool {
    #[cfg(not(target_os = "macos"))]
    let _ = (holders, descends);
    match scope {
        Scope::Cgroups(ids) => cgroup.is_some_and(|c| ids.contains(&c)),
        #[cfg(target_os = "macos")]
        Scope::Agent(root) => !holders.is_empty() && holders.iter().all(|&p| descends(p, *root)),
    }
}

/// Whether `scope` alone answers on `read`'s port: a socket at least, any address, each it [`holds`], none unlisted.
pub fn alone(
    read: &binding::Read,
    scope: &Scope,
    descends: impl Fn(Process, Process) -> bool,
) -> bool {
    let each = |s: &binding::Socket| holds(scope, s.cgroup, &s.holders, &descends);
    let alone = !read.unlisted && !read.sockets.is_empty() && read.sockets.iter().all(each);
    tracing::debug!(target: "job", ?scope, sockets = ?read.sockets, unlisted = read.unlisted, alone, "job: whether one job alone holds every socket on a port");
    alone
}

/// A unit read now to renew, or why it can't be.
pub type Read = Result<Now, &'static str>;

/// What keeps svrngs running at login, by each system's one name: launchd's agent label and systemd's user unit;
/// tests/install.rs holds all to these.
pub const LOGIN_AGENT: &str = "sh.svrnme.svrngs";
pub const LOGIN_UNIT: &str = "svrngs.service";

/// The launchd label for `base`, prefixed by `SVRNGS_TEST_LABELS` so a test's or `cargo dev`'s agents stand apart; no
/// person sets it. Read here alone.
pub fn label(base: &str) -> String {
    std::env::var("SVRNGS_TEST_LABELS").unwrap_or_default() + base
}

/// The job svrngs keeps program `name` as, as its grant names it: its systemd unit (Keeper's `unit::unit_name`), or
/// launch agent label on a Mac.
#[cfg(unix)]
pub fn kept_as(name: &crate::keep::Name) -> String {
    #[cfg(target_os = "macos")]
    return format!("{}{}", mac::PREFIX, name.as_str());
    #[cfg(not(target_os = "macos"))]
    svrngs_keeper::unit::unit_name(name)
}

/// The `uid` manager's unit holding cgroup `path`: the first non-slice below `user@<uid>.service`, if a service; none
/// for a scope, never restarted.
pub fn unit_of(path: &str, uid: u32) -> Option<&str> {
    let (_, below) = path.split_once(&format!("/user@{uid}.service/"))?;
    let unit = below.split('/').find(|c| !c.ends_with(".slice"))?;
    unit.ends_with(".service").then_some(unit)
}

/// The systemd service cgroup `path` lies in: its deepest component that is a service and no user manager; none in a
/// scope, as a terminal's or an app's.
pub fn service(path: &str) -> Option<&str> {
    let ends = path.split('/').scan(0, |at, c| {
        *at += c.len() + 1;
        Some((*at - 1, c))
    });
    let unit = |c: &str| c.ends_with(".service") && !c.starts_with("user@");
    let (end, _) = ends.filter(|(_, c)| unit(c)).last()?;
    Some(&path[..end])
}

/// Each cgroup at or below `dir`, by path and id: its directory's inode (kernfs), as sock_diag's `INET_DIAG_CGROUP_ID`
/// names it; none without Unix.
pub fn cgroups(dir: std::path::PathBuf) -> impl Iterator<Item = (std::path::PathBuf, u64)> {
    let mut stack = vec![dir];
    let each = std::iter::from_fn(move || {
        let dir = stack.pop()?;
        let subs = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        stack.extend(subs.filter_map(|e| e.file_type().ok()?.is_dir().then(|| e.path())));
        #[cfg(unix)]
        let id = std::fs::metadata(&dir).map(|m| std::os::unix::fs::MetadataExt::ino(&m));
        #[cfg(not(unix))]
        let id = Err::<u64, _>(std::io::ErrorKind::Unsupported);
        Some((dir, id.ok()))
    });
    each.filter_map(|(dir, id)| Some((dir, id?)))
}

/// The job process `pid` runs in, when a unit of `uid`'s user manager ([`unit_of`]), as its approval names it: the unit
/// and its `Description`.
pub fn of(pid: u32, uid: Option<u32>) -> Option<crate::lend::Answer> {
    let cgroups = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let unit = unit_of(cgroups.lines().find_map(|l| l.strip_prefix("0::"))?, uid?)?;
    // Unset, systemd says the unit's name.
    let description = show(unit).ok()?.remove("Description").filter(|d| d != unit);
    let unit = unit.to_owned();
    Some(crate::lend::Answer::Job { unit, description })
}

/// `unit` now: the grant an approval makes now and its subtree's cgroups; or why not: transient, files no grant covers
/// or none its lender's, not running.
#[cfg(not(target_os = "macos"))]
pub fn now(unit: &str) -> Read {
    let said = show(unit)?;
    if said.get("Transient").map(String::as_str) != Some("no") {
        return Err("it is transient, or its user manager doesn't know it");
    }
    let config = std::env::var("HOME").map(|h| settings(&h));
    let config = config.map_err(|_| "this account's home can't be read")?;
    let made = std::env::var("XDG_RUNTIME_DIR").map(|dir| led(&(dir + "/systemd/generator")));
    let files = files(&said, &config, made.as_deref().ok())?;
    files.first().ok_or("it has no file of yours")?;
    let read = |file: String| std::fs::read(&file).map(|body| (file, body));
    let read: Result<Vec<_>, _> = files.into_iter().map(read).collect();
    let read = read.map_err(|_| "one of its files can't be read")?;
    let (files, whole) = hashes(&read, &config);
    let unit = unit.to_owned();
    let keep = Keep { unit, files };
    let scope = said.get("ControlGroup").and_then(|g| subtree(g));
    Ok(Now {
        keep,
        whole,
        scope: scope.ok_or("it isn't running")?,
    })
}

#[cfg(target_os = "macos")]
pub use mac::now;

#[cfg(test)]
mod tests;

/// What a user manager says of a unit, by property.
pub type Said = BTreeMap<String, String>;

/// What `/usr/bin/systemctl --user show` says of `unit`, by property, each
/// read traced.
pub(crate) fn show(unit: &str) -> Result<Said, &'static str> {
    let asked =
        "Id,Description,Transient,NeedDaemonReload,SourcePath,FragmentPath,DropInPaths,ControlGroup,UnitFileState,WantedBy";
    let systemctl = std::process::Command::new("/usr/bin/systemctl")
        .args(["--user", "show", "-p", asked, "--", unit])
        .output();
    let text = match systemctl {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        _ => Err("its user manager can't be asked"),
    };
    tracing::debug!(target: "job", unit, ?text, "job: what the user manager says of a unit");
    Ok(said(&text?).next().unwrap_or_default())
}

/// `systemctl show`'s answer, a block of properties for each unit asked, in order.
pub fn said(text: &str) -> impl Iterator<Item = Said> + '_ {
    let pairs = |block: &str| {
        block
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    };
    text.split("\n\n").map(pairs)
}
