// SPDX-License-Identifier: AGPL-3.0-or-later
//! The service a program runs in (svrn-docs
//! KEEP_SHARING_ON_RESTART §2): read to name the job on a lend's port
//! ([`crate::lend::Answer::Job`]), to grant a lend renewal through the
//! unit's restarts ([`Keep`]), and to renew it ([`now`], door/bound.rs
//! `renewed`). Read from the OS, never kept but as a grant.

#[cfg(any(target_os = "macos", test))]
pub(crate) mod mac;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// What a lend's lender granted when they approved a unit's job: the unit,
/// and a hash of the files that decide what it runs ([`Place`]): those
/// under `~/.config` (its unit file, its drop-ins there, its Quadlet
/// source) and, for a unit generated from such a source, the unit systemd
/// runs of it, which is where a drop-in of Podman's own changes the
/// command. The system's own files, which this account cannot write, are
/// left out, so an update of the distribution asks nothing again; and so
/// are the lines svrngs-keeper adds for a program's rules ([`Added`]), so
/// neither does a rule. A unit with a file anywhere else is never
/// granted. The generated unit costs this: a lend of a Quadlet container
/// is asked again when an update of Podman words the command it
/// generates differently. One the last release granted, by its source
/// alone, is not: that grant is taken once and written as one made now
/// ([`Now::grants`]).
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

/// A unit as its user manager says now, to renew: its grant as one made
/// now would be, its files hashed whole, and the cgroups of its subtree,
/// this boot's ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub keep: Keep,
    /// Its files under `~/.config/` hashed whole, as the last release
    /// made a grant: [`Added`]'s lines in, and a unit generated from a
    /// source there left out. On a Mac, where none are, `keep`'s own hash.
    pub whole: String,
    pub scope: Scope,
}

impl Now {
    /// Whether `granted` is a grant of this unit as it is now: by what
    /// runs, as every grant made now is ([`runs`]); or as the last release
    /// made one ([`Now::whole`]), so that a grant made then, over a unit of
    /// its person's own that holds one of [`Added`]'s lines or over a
    /// Quadlet container's source, stands with no approval asked again.
    /// It stands once: the renewal it lets through writes the grant made
    /// now in its place (door/bound.rs `renewed`). The one comparison of
    /// a grant (door/bound.rs `renewed`, `witnesses_job`), traced.
    pub fn grants(&self, granted: &Keep) -> bool {
        let runs = *granted == self.keep;
        let whole = granted.unit == self.keep.unit && granted.files == self.whole;
        tracing::debug!(target: "job", unit = %self.keep.unit, runs, whole, "job: a grant against its unit now, by what runs, by its files whole, or by neither");
        runs || whole
    }
}

/// A line svrngs-keeper adds to a unit it renders, for a program's rules
/// (its unit.rs `settings`): a closed set of six settings, each read
/// whole and from its first column. A grant leaves them out of what it
/// hashes ([`runs`]), since an approval binds what runs and not how much
/// of this computer it may take. None of them can change what runs, where
/// it listens or what it can read: `Slice` moves a unit between slices of
/// its own user manager; `OomScore` and `OomPolicy` rank it when memory is
/// short, and stop it whole; `Cores`, `Memory` and `NoSwap` bound its
/// processor and memory. This set is the door's: any other line Keeper
/// writes is its person's here, hashed, and asks its lender again. The
/// two programs do not link, so tests.rs holds Keeper's own render to it:
/// what Keeper adds for a rule is these lines and no other.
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

/// `body`, a unit file's, as a grant covers it, and the lines left out of
/// it: each of [`Added`]'s that stands as a setting of its own. systemd
/// joins a line to the one above it after a trailing backslash, comment
/// lines between passed over, and a line joined so is part of that
/// setting, so it is hashed as it stands. One is therefore left out only
/// where the line before it, if there is one, begins at a letter in its
/// first column, does not end in a backslash and holds no carriage return
/// or NUL, at which systemd also ends a line: a setting's own line or its
/// last, after which nothing is joined. Podman reads a Quadlet file by
/// its own rules and takes the blanks off a line's end before it looks
/// for that backslash, so the line before is read without them here too:
/// where either reader joins, the line is hashed. Lines end at `\n` alone
/// here, so a line with anything else in it is never one of the six.
///
/// And only where no earlier line of the file sets the same key, the
/// words before its `=`: systemd takes a setting's last line, so one of
/// the six below a line of its person's own for that key would replace
/// it. Left out, the six can add a limit or a place to a unit and never
/// take the place of one written above them; Keeper writes each key once.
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

/// The two hashes of a unit's `files`, each its path and body: as a grant
/// made now covers them ([`runs`]), and as the last release made one, of
/// those under `config` whole ([`Now::whole`]). Each file is
/// `path\0len\0` and its body, the length that of the body as hashed, so
/// a unit of its person's with none of [`Added`]'s lines hashes the same
/// both ways, as it always did.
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
    /// Under a generator's folder in the user manager's runtime folder,
    /// for a unit whose source is [`Place::Yours`]: what systemd runs of
    /// that source, hashed with it.
    Generated,
    /// Under `/usr/` or `/etc/`: the system's, which this account cannot
    /// write. Passed over.
    System,
    /// Anywhere else, where this account can write and no grant looks: a
    /// unit with one is not granted and not renewed.
    Elsewhere,
}

/// Where `path` lies, by where it leads ([`led`]); `made` is where a
/// generator's units are, for a unit that has a source of its person's,
/// and none for any other, and it and `config` are where they lead too
/// ([`settings`]). A path that climbs out of a folder (`..`) is under
/// none of them.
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

/// Where `path` leads, every link in it followed, as systemd reads it:
/// a home behind a link (Fedora Silverblue's and Kinoite's `/home`, a
/// link to `/var/home`) is the same folder by either name, and a file
/// under `~/.config/` that is a link to somewhere else lies there. A
/// path that leads nowhere is itself: a file that is gone can't be read,
/// so its unit is refused all the same ([`now`]).
fn led(path: &str) -> String {
    let to = std::fs::canonicalize(path);
    to.map_or_else(|_| path.to_owned(), |to| to.display().to_string())
}

/// The settings folder `~/.config/` of the home `home`, where it leads
/// ([`led`]), with its last `/`, as [`place`] reads one.
pub fn settings(home: &str) -> String {
    led(&format!("{home}/.config")) + "/"
}

/// The files of a unit that a grant hashes, in their order, or why it
/// can't be granted or renewed. Every file systemd names for it has a
/// [`Place`], traced: its `SourcePath` and its `FragmentPath`, each the
/// whole of its line, which is how systemd prints one path, then its
/// `DropInPaths`. Its person's and what is generated from theirs are
/// hashed, the system's passed over, and one anywhere else refuses the
/// unit, as do files its manager has not read since they changed
/// (`NeedDaemonReload`), since what it says of them is then not what is
/// on the disk. `said` is what its user manager says of it, `config`
/// this account's `~/.config/`, and `made` the folder that manager's
/// generators make units in, which counts only for a unit whose source
/// is its person's. No file is read here: the text in, the paths out.
///
/// `systemctl show` prints a list with a space between items, and an
/// item that holds a space or a character a shell reads in double
/// quotes, a backslash before each `"`, `\`, `$` and backquote in it
/// (systemd's `shell_maybe_quote`): a shell's own quoting, so it is read
/// by a shell's rules (`shlex`, as svrngs-keeper reads a unit's words),
/// and a path with a space is one path. `--json` would need no reading
/// back, and `show` has none. A list that can't be read so refuses the
/// unit: a quote left open, which systemd writes when a name holds a
/// line's end, so the list is not all on its line and is not guessed at.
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Cgroups(BTreeSet<u64>),
    #[cfg(target_os = "macos")]
    Agent(eudoxia_community::binding::Process),
}

/// A unit read now to renew, or why it can't be.
pub type Read = Result<Now, &'static str>;

/// What keeps svrngs itself running at login, by the one name each system
/// knows it by: launchd's label for its agent, and systemd's user unit.
/// `svrngs restart` asks them by these (svrngs `cli.rs`), a lend kept
/// through restarts is granted against them (`mac.rs`, plan/run.rs), and
/// packaging/arch ships the unit by its name; web/install.sh spells both in
/// shell, and svrngs's tests/install.rs holds the three to these. launchd
/// knows the agent by its [`label`].
pub const LOGIN_AGENT: &str = "sh.svrnme.svrngs";
pub const LOGIN_UNIT: &str = "svrngs.service";

/// The launchd label `base` ([`LOGIN_AGENT`], mac.rs `PREFIX` and a name)
/// is known by here: `SVRNGS_TEST_LABELS`, where a test sets it, before
/// `base`, else `base`. A test's computers are agents in its person's own
/// launchd domain, beside their real svrngs and its kept programs, so
/// each names its own apart (svrngs's tests/acceptance/mac.rs). No person
/// sets it or is told of it. The one reader in svrngs; svrngs-keeper's
/// launchd.rs `label` reads it too, linking no svrngs crate.
pub fn label(base: &str) -> String {
    std::env::var("SVRNGS_TEST_LABELS").unwrap_or_default() + base
}

/// The job svrngs keeps the program `name` as here, as its grant names it
/// ([`Keep::unit`]): its unit under systemd (svrngs-keeper's
/// `unit::unit_name`), its launch agent's label on a Mac (mac.rs `now`).
pub fn kept_as(name: &crate::keep::Name) -> String {
    #[cfg(target_os = "macos")]
    return format!("{}{}", mac::PREFIX, name.as_str());
    #[cfg(not(target_os = "macos"))]
    svrngs_keeper::unit::unit_name(name)
}

/// The unit of the user manager of `uid` whose cgroup `path` (a `0::`
/// line of `/proc/<pid>/cgroup`) lies in: the first that isn't a slice
/// below `user@<uid>.service`, when it is a service; none for a scope (a
/// terminal's, an app's), which systemd never starts again.
pub fn unit_of(path: &str, uid: u32) -> Option<&str> {
    let (_, below) = path.split_once(&format!("/user@{uid}.service/"))?;
    let unit = below.split('/').find(|c| !c.ends_with(".slice"))?;
    unit.ends_with(".service").then_some(unit)
}

/// The systemd service cgroup `path` lies in, of any manager, by its path:
/// the deepest component that is a service and no user manager, whose own
/// units lie below it; none outside one, as in a terminal's or an app's
/// scope.
pub fn service(path: &str) -> Option<&str> {
    let ends = path.split('/').scan(0, |at, c| {
        *at += c.len() + 1;
        Some((*at - 1, c))
    });
    let unit = |c: &str| c.ends_with(".service") && !c.starts_with("user@");
    let (end, _) = ends.filter(|(_, c)| unit(c)).last()?;
    Some(&path[..end])
}

/// Each cgroup at or below `dir`, by its path and id: its directory's inode
/// (kernfs), as sock_diag's `INET_DIAG_CGROUP_ID` names it. Without Unix
/// none: no systemctl says a ControlGroup there (`show`), nor sock_diag a
/// cgroup.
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

/// The job process `pid` runs in, when it is a unit of the user manager
/// of `uid` ([`unit_of`], by its `/proc/<pid>/cgroup`), as its approval
/// names it: the unit, and its `Description`.
pub fn of(pid: u32, uid: Option<u32>) -> Option<crate::lend::Answer> {
    let cgroups = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let unit = unit_of(cgroups.lines().find_map(|l| l.strip_prefix("0::"))?, uid?)?;
    // Unset, systemd says the unit's name.
    let description = show(unit).ok()?.remove("Description").filter(|d| d != unit);
    let unit = unit.to_owned();
    Some(crate::lend::Answer::Job { unit, description })
}

/// `unit` now: the grant an approval of its job makes now, and its
/// subtree's cgroups; or why it can't be granted or renewed: transient,
/// with files no grant can be made of ([`files`]) or none of its
/// lender's, or not running.
#[cfg(not(target_os = "macos"))]
pub fn now(unit: &str) -> Read {
    let mut said = show(unit)?;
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
    let cgroup = said.remove("ControlGroup").filter(|c| !c.is_empty());
    let at = format!("/sys/fs/cgroup{}", cgroup.ok_or("it isn't running")?);
    Ok(Now {
        keep,
        whole,
        scope: Scope::Cgroups(cgroups(at.into()).map(|(_, id)| id).collect()),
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
    let said = match systemctl {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        _ => Err("its user manager can't be asked"),
    };
    tracing::debug!(target: "job", unit, ?said, "job: what the user manager says of a unit");
    let lines = said?;
    let pairs = lines.lines().filter_map(|l| l.split_once('='));
    Ok(pairs.map(|(k, v)| (k.into(), v.into())).collect())
}
