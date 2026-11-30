// SPDX-License-Identifier: AGPL-3.0-or-later
//! Getting the newest svrngs from the page this computer came from
//! (PLAN §1, the update row): the page's `get/SHA256SUMS` is the one
//! decider of what the release is, and `release` in the data dir is the one
//! record of what this computer installed. A computer whose record is that
//! hash is current; one whose record differs downloads the tarball the
//! sums name, checks it, and stages both executables before replacing
//! either. The page is not the trust: its sums
//! are read only once [`signed`] finds them signed by a key built into
//! svrngs, the signature made no earlier than the svrngs running: its own
//! commit ([`BUILT`]), or the signature this computer last accepted, which
//! `release` keeps, whichever is later (DESIGN §7, "A computer updates only
//! from a signed release"). Keeper goes first; `plan::run` refuses a mixed
//! pair if activation is interrupted. The release running is never put
//! over itself: a Keeper missing beside it is put there alone, at start
//! with no step from the person ([`complete`]).
//!
//! A refusal keeps the running binary. A check that cannot be judged — no
//! page kept, no line for this platform, a page that does not answer — is
//! never said as "current" (ARCH 6). The caller restarts the node into the
//! new binary; this module only puts it in place.
//!
//! Whoever installed svrngs updates it. A package that puts svrngs in
//! `<prefix>/bin` puts [`UPDATED_BY`] in `<prefix>/lib/svrngs`, saying how
//! it is updated; this svrngs then never replaces itself, and says that
//! instead (svrn-docs `rings/current/SVRNGS_PACKAGE.md`).

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ring::digest::{digest, SHA256};
use svrngs_core::link::Origin;

use crate::plan::run::KEEPER;

pub mod signed;

/// What `install.sh` writes, and the updater reads and writes: the hash of
/// the tarball this computer installed, under the data dir, and on a second
/// line the time of the signature an update accepted it under, which
/// `install.sh` never writes. `web/install.sh` spells the same file in
/// shell; `tests/install.rs` pins the pair.
pub const RELEASE_FILE: &str = "release";

/// When this svrngs's own commit was made, in seconds since 1970, as
/// build.rs reads it: a release's exactly, as scripts/build-release.sh says
/// it; a dev build's no later. No release signed before it is installed,
/// whatever [`RELEASE_FILE`] keeps or lacks. A release is signed after its
/// commit, so its own still passes.
pub const BUILT: u32 = include!(concat!(env!("OUT_DIR"), "/built.rs"));

/// What a package beside svrngs's binary says of how it is updated, from
/// the binary's own directory: `/usr/bin/svrngs` reads
/// `/usr/lib/svrngs/updated-by`.
pub const UPDATED_BY: &str = "../lib/svrngs/updated-by";

/// Said when [`UPDATED_BY`] is there but says nothing that can be read.
const PACKAGED: &str = "svrngs updates with this computer's system updates.";

const LOCK_FILE: &str = "update.lock";
const MAX_SUMS: usize = 64 * 1024;
const MAX_SIG: usize = 4 * 1024;
const MAX_TARBALL: usize = 64 * 1024 * 1024;

struct Latest {
    want: String,
    tarball: String,
    base: String,
    installed: Option<String>,
    signed: signed::Signed,
}

/// Whether the page has a svrngs this computer is not running, or a
/// package updates this one, in the package's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Current,
    Available,
    Packaged(String),
}

/// What an update did: nothing, the new binary put in place, or nothing
/// because a package updates this one, in its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Current,
    Updated,
    Packaged(String),
}

/// What [`UPDATED_BY`] beside `exe` says, if it is there: its first line,
/// at most 300 characters, or [`PACKAGED`] when it says nothing.
pub fn packaged(exe: &Path) -> Option<String> {
    let said = fs::read_to_string(exe.parent()?.join(UPDATED_BY));
    tracing::debug!(target: "update", packaged = said.is_ok(), "update: whether a package updates this svrngs");
    let said = said.ok()?;
    let line = said.lines().map(str::trim).find(|l| !l.is_empty());
    Some(line.unwrap_or(PACKAGED).chars().take(300).collect())
}

/// Why an update was not judged, or was refused. The words are a person's
/// (DESIGN §1); what is behind each is traced where it is raised.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("this computer does not know the page svrngs came from, so it cannot update: run the install line from your group’s page once")]
    NoPage,
    #[error("this computer is not one the release is built for, so nothing changed")]
    Platform,
    #[error("the page lists no svrngs for this computer, so nothing changed")]
    NotListed,
    #[error("the new svrngs does not match the page’s checksum, so nothing changed")]
    Mismatch,
    #[error("an update is running already")]
    Busy,
    /// The page has no such file, as [`fetch`] reads a 404.
    #[error("the page answered 404 Not Found")]
    Missing,
    #[error("No update: {0} offers a new svrngs without the svrngs release key’s signature (get/SHA256SUMS.sig), so it can’t be told from anyone’s. Whoever runs that page can add the signature from the release.")]
    Unsigned(String),
    #[error("No update: {0} offers a new svrngs whose signature (get/SHA256SUMS.sig) is not the svrngs release key’s ({1}), so it can’t be told from anyone’s. Whoever runs that page can put the release’s own signature there.")]
    BadSignature(String, signed::Refusal),
    #[error("No update: {0} offers a svrngs older than the one this computer runs, and svrngs never goes back, so nothing changed. Whoever runs that page can put the newest release there.")]
    Older(String),
    #[error("{0}")]
    CouldNotJudge(String),
    #[error("{0}")]
    Refused(String),
}

impl UpdateError {
    /// Whether the update ran and refused, rather than being unable to
    /// judge the page (the command's exit 1, against exit 3).
    pub fn judged(&self) -> bool {
        matches!(
            self,
            Self::Mismatch
                | Self::Busy
                | Self::Refused(_)
                | Self::Unsigned(_)
                | Self::BadSignature(..)
                | Self::Older(_)
        )
    }
}

/// What reads the page's file at a URL, at most so many bytes: [`fetch`],
/// or a test's page with no socket under it.
pub trait Get: AsyncFn(&str, usize) -> Result<Vec<u8>, UpdateError> {}
impl<F: AsyncFn(&str, usize) -> Result<Vec<u8>, UpdateError>> Get for F {}

/// What an update may put in place: the page's release, as the person
/// asks; or, at start, only the Keeper of the release svrngs runs
/// ([`complete`]), never a newer svrngs the person did not ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Release,
    Keeper,
}

/// At start: the Keeper of the release this svrngs runs, put beside it if
/// it is missing, as V1.13.3's updater leaves it, which replaced svrngs
/// alone. The person chose this release already, so it is completed in
/// place, with no button and no restart. Each way it cannot be is said at
/// warn; the next start tries again, as does the home page's Update.
/// Neither runs on a timer, so nothing loops.
pub async fn complete(dir: PathBuf) {
    // The svrngs an update put aside on Windows, which runs no more.
    #[cfg(windows)]
    let _ = std::env::current_exe().map(|e| fs::remove_file(e.with_extension("exe.old")));
    let missing = !keeper_installed();
    tracing::debug!(target: "update", missing, "update: at start, whether Keeper is missing beside this svrngs");
    if !missing {
        return;
    }
    let why = match apply(&dir, Scope::Keeper).await {
        Ok(Outcome::Packaged(words)) => words,
        // Put in place, which `apply_at` says.
        Ok(_) => return,
        Err(e) => e.to_string(),
    };
    tracing::warn!(target: "update", why, "update: Keeper is missing beside this svrngs, and was not added; the next start tries again");
}

/// Whether the page offers a svrngs this computer does not run, unless a
/// package updates this one; then the page is not asked.
pub async fn check(dir: &Path) -> Result<Check, UpdateError> {
    match std::env::current_exe().ok().as_deref().and_then(packaged) {
        Some(words) => Ok(Check::Packaged(words)),
        None => {
            let check = check_by(dir, fetch, signed::RELEASE_KEYS).await?;
            Ok(match check {
                Check::Current if !keeper_installed() => Check::Available,
                check => check,
            })
        }
    }
}

/// The programs a release puts side by side: svrngs and its Keeper, or on
/// Windows svrngs alone, where Keeper does not run (issue #6).
pub const PROGRAMS: &[&str] = if cfg!(windows) {
    &["svrngs.exe"]
} else {
    &["svrngs", KEEPER]
};

fn keeper_installed() -> bool {
    let exe = std::env::current_exe();
    exe.is_ok_and(|p| PROGRAMS[1..].iter().all(|k| p.with_file_name(k).is_file()))
}

/// [`check`], the page's files read by `get`, its sums signed by one of
/// `keys`.
pub async fn check_by(dir: &Path, get: impl Get, keys: &[[u8; 32]]) -> Result<Check, UpdateError> {
    let latest = latest(dir, &get, keys).await?;
    let current = latest.installed.as_deref() == Some(latest.want.as_str());
    tracing::debug!(target: "update", page = %latest.base, want = %latest.want, installed = ?latest.installed, created = latest.signed.created(), current, "update: the page’s release read");
    Ok(if current {
        Check::Current
    } else {
        Check::Available
    })
}

/// Put the page’s release in place over this computer’s svrngs, unless it
/// is the one running, as far as `scope` lets. The caller restarts the
/// node after `Updated`.
pub async fn apply(dir: &Path, scope: Scope) -> Result<Outcome, UpdateError> {
    let exe =
        std::env::current_exe().map_err(refused("this computer cannot find the svrngs it runs"))?;
    apply_at(dir, &exe, fetch, signed::RELEASE_KEYS, scope).await
}

/// [`apply`] over `exe`, the page's files read by `get`, its sums signed by
/// one of `keys`: for a test whose svrngs is not the running one, whose
/// page is no socket, and whose release a key of its own signed.
pub async fn apply_at(
    dir: &Path,
    exe: &Path,
    get: impl Get,
    keys: &[[u8; 32]],
    scope: Scope,
) -> Result<Outcome, UpdateError> {
    if let Some(words) = packaged(exe) {
        return Ok(Outcome::Packaged(words));
    }
    let bin = exe.parent().ok_or(UpdateError::Platform)?;
    let _held = claim(dir)?;
    let latest = latest(dir, &get, keys).await?;
    let keeper = PROGRAMS[1..]
        .iter()
        .all(|k| exe.with_file_name(k).is_file());
    let current = latest.installed.as_deref() == Some(latest.want.as_str());
    tracing::debug!(target: "update", tarball = %latest.tarball, current, keeper, ?scope, "update: whether the release is the one this computer installed, and its Keeper beside svrngs");
    if current && keeper {
        return Ok(Outcome::Current);
    }
    if !current && scope == Scope::Keeper {
        let why = "the page offers a newer svrngs: Update on the home page puts it in place, with its Keeper";
        return Err(UpdateError::Refused(why.into()));
    }
    // The release running is never put over itself, so nothing restarts
    // for it: its Keeper alone.
    let names = &PROGRAMS[usize::from(current)..];
    // Asked before the download: a svrngs that cannot write beside itself
    // was put there by someone else, who updates it.
    let temp = tempfile::tempdir_in(bin)
        .map_err(refused("whoever installed svrngs where it is updates it"))?;
    let url = format!("{}{}", latest.base, latest.tarball);
    let bytes = get(&url, MAX_TARBALL).await?;
    if hash(&bytes) != latest.want {
        tracing::debug!(target: "update", url, "update: refused — the tarball does not match the page’s checksum");
        return Err(UpdateError::Mismatch);
    }
    let tarball = temp.path().join("svrngs.tar.gz");
    fs::write(&tarball, &bytes).map_err(refused("the update’s tarball cannot be kept"))?;
    let tar = Command::new("tar")
        .arg("-xzf")
        .arg(&tarball)
        .arg("-C")
        .arg(temp.path())
        .args(names)
        .status()
        .map_err(refused("the update cannot be unpacked"))?;
    if !tar.success() {
        tracing::debug!(target: "update", url, "update: refused — the tarball did not unpack");
        let why = format!("the release could not unpack {}", names.join(" and its "));
        return Err(UpdateError::Refused(why));
    }
    for name in names {
        let file = temp.path().join(name);
        if !fs::symlink_metadata(&file)
            .map_err(refused("the new release cannot be read"))?
            .is_file()
        {
            return Err(UpdateError::Refused(format!(
                "the new {name} is not a regular file"
            )));
        }
        #[cfg(unix)]
        let runnable =
            fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755));
        // Windows runs any .exe.
        #[cfg(not(unix))]
        let runnable = Ok(());
        // Opened to write: Windows flushes no file opened to read (error 5).
        runnable
            .and_then(|_| fs::OpenOptions::new().write(true).open(&file)?.sync_all())
            .map_err(refused("the new release cannot be made runnable"))?;
    }
    for k in &PROGRAMS[1..] {
        fs::rename(temp.path().join(k), exe.with_file_name(k))
            .map_err(refused("the new Keeper cannot be installed"))?;
    }
    if current {
        tracing::info!(target: "update", exe = %exe.display(), "update: Keeper is in place beside the svrngs this computer runs, from its release");
        return Ok(Outcome::Current);
    }
    // Windows renames nothing over a running program, but renames the
    // running one aside: there it goes aside first and comes back if the
    // new one does not go in, and the next start deletes it (`complete`).
    #[cfg(windows)]
    let aside = exe.with_extension("exe.old");
    #[cfg(windows)]
    let _ = fs::remove_file(&aside);
    #[cfg(windows)]
    fs::rename(exe, &aside)
        .map_err(refused("this svrngs cannot be moved aside for the new one"))?;
    let placed = fs::rename(temp.path().join(PROGRAMS[0]), exe);
    #[cfg(windows)]
    if placed.is_err() {
        let back = fs::rename(&aside, exe);
        tracing::warn!(target: "update", back = back.is_ok(), "update: the new svrngs did not go in, so this one was put back");
    }
    placed.map_err(refused(
        "the new svrngs cannot replace this one; run the verified installer to repair the pair",
    ))?;
    // Keep the hash of the release now in place, and when its signature was
    // made, the floor the next is held to. A failure here is said and not
    // fatal: the bytes are already the release, and the next check reads
    // the page and the running bytes again.
    let path = dir.join(RELEASE_FILE);
    let created = latest.signed.created();
    if let Err(e) = fs::write(&path, format!("{}\n{created}\n", latest.want)) {
        tracing::warn!(target: "update", path = %path.display(), error = %e, "update: the new svrngs is in place, but what it installed cannot be kept");
    }
    tracing::info!(target: "update", exe = %exe.display(), release = %latest.want, created, "update: the new svrngs is in place");
    Ok(Outcome::Updated)
}

/// The page’s release, its sums read only once found signed by one of
/// `keys` no earlier than the floor [`installed`] decides, and this
/// computer’s record of what it installed.
async fn latest(dir: &Path, get: &impl Get, keys: &[[u8; 32]]) -> Result<Latest, UpdateError> {
    let page = page(dir)?;
    let platform =
        platform_of(std::env::consts::OS, std::env::consts::ARCH).ok_or(UpdateError::Platform)?;
    let tarball = format!("svrngs-{platform}.tar.gz");
    let base = format!("{}/get/", page.as_str().trim_end_matches('/'));
    let sums = get(&format!("{base}SHA256SUMS"), MAX_SUMS).await?;
    let named = named(&page);
    let sig = match get(&format!("{base}SHA256SUMS.sig"), MAX_SIG).await {
        Err(UpdateError::Missing) => {
            tracing::debug!(target: "update", page = %named, "update: refused — the page serves its sums with no signature");
            return Err(UpdateError::Unsigned(named));
        }
        sig => sig?,
    };
    let signed = match signed::verify(&sums, &sig, keys) {
        Ok(signed) => signed,
        Err(why) => {
            tracing::debug!(target: "update", page = %named, ?why, "update: refused — the page’s sums are not signed by a release key");
            return Err(UpdateError::BadSignature(named, why));
        }
    };
    let (installed, floor) = installed(dir)?;
    if signed.created() < floor {
        tracing::debug!(target: "update", page = %named, created = signed.created(), floor, built = BUILT, "update: refused — the page’s release was signed before the svrngs this computer runs");
        return Err(UpdateError::Older(named));
    }
    tracing::debug!(target: "update", created = signed.created(), floor, built = BUILT, "update: the page’s sums are signed by a release key, no earlier than the svrngs this computer runs");
    let sums = String::from_utf8(sums)
        .map_err(|e| UpdateError::CouldNotJudge(format!("the page’s answer is not text: {e}")))?;
    let want = wanted(&sums, &tarball)?;
    Ok(Latest {
        want,
        tarball,
        base,
        installed,
        signed,
    })
}

/// What this computer last installed, as `release` keeps it, the tarball’s
/// hash, and the floor: the one decider of it, the later of [`BUILT`] and
/// the time of the signature the last update was accepted under, kept on
/// the second line. No file is none installed, held to [`BUILT`] alone.
fn installed(dir: &Path) -> Result<(Option<String>, u32), UpdateError> {
    let unread = |e: &dyn std::fmt::Display| {
        let why = format!("what this computer last installed cannot be read: {e}");
        tracing::debug!(target: "update", why, "update: the floor cannot be judged");
        UpdateError::CouldNotJudge(why)
    };
    let raw = match fs::read_to_string(dir.join(RELEASE_FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        raw => raw.map_err(|e| unread(&e))?,
    };
    let mut lines = raw.lines().map(str::trim).map(str::to_ascii_lowercase);
    let hash = lines.next().filter(|hash| !hash.is_empty());
    let kept = lines.next().filter(|line| !line.is_empty());
    let kept = kept.map(|kept| kept.parse::<u32>()).transpose();
    let kept = kept.map_err(|e| unread(&e))?;
    Ok((hash, kept.map_or(BUILT, |kept| kept.max(BUILT))))
}

/// The page as a person names it: its address with no scheme, nor a last
/// `/`.
fn named(page: &Origin) -> String {
    let raw = page.as_str();
    let named = raw.split_once("://").map_or(raw, |(_, rest)| rest);
    named.trim_end_matches('/').to_string()
}

/// The page this computer was installed from, kept by `install.sh`.
fn page(dir: &Path) -> Result<Origin, UpdateError> {
    match crate::invite::kept_page(dir) {
        Ok(Some(page)) => Ok(page),
        Ok(None) => {
            tracing::debug!(target: "update", "update: no page kept, so an update cannot be judged");
            Err(UpdateError::NoPage)
        }
        Err(e) => {
            tracing::debug!(target: "update", error = %e, "update: the kept page cannot be read");
            Err(UpdateError::CouldNotJudge(format!(
                "the page svrngs came from cannot be read: {e}"
            )))
        }
    }
}

/// The release’s name for this computer, as `install.sh` and
/// `scripts/build-release.sh` spell it: `<os>-<arch>`.
fn platform_of(os: &str, arch: &str) -> Option<String> {
    let os = match os {
        "macos" => "darwin",
        "linux" => "linux",
        "windows" => "windows",
        _ => return None,
    };
    let arch = match (os, arch) {
        ("windows", "x86_64") | ("darwin" | "linux", "aarch64" | "x86_64") => arch,
        _ => return None,
    };
    Some(format!("{os}-{arch}"))
}

/// The hash `SHA256SUMS` names for `tarball`, or why it names none.
fn wanted(sums: &str, tarball: &str) -> Result<String, UpdateError> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        if file.trim_start_matches('*') != tarball {
            continue;
        }
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            tracing::debug!(target: "update", tarball, hash, "update: refused — the page’s line for this computer is not a SHA-256");
            return Err(UpdateError::CouldNotJudge(
                "the page’s line for this computer is not a SHA-256".to_string(),
            ));
        }
        return Ok(hash.to_ascii_lowercase());
    }
    tracing::debug!(target: "update", tarball, "update: the page lists no tarball for this computer");
    Err(UpdateError::NotListed)
}

/// `url`’s bytes, refused past `max` and on any answer but success, asked
/// with the one HTTP client, from [`crate::http`].
#[expect(clippy::disallowed_methods, reason = "dial: the update page")]
pub async fn fetch(url: &str, max: usize) -> Result<Vec<u8>, UpdateError> {
    // Each way the file is not read: traced with the page's address, and said.
    let unread = |why: String| {
        tracing::debug!(target: "update", url, why, "update: the page’s file was not read");
        UpdateError::CouldNotJudge(why)
    };
    let client = crate::http::client();
    let client = client.map_err(|e| unread(format!("this computer cannot ask the page: {e}")))?;
    let asked = client.get(url).timeout(Duration::from_secs(30)).send();
    let answer = asked.await;
    let answer =
        answer.map_err(|e| unread(format!("cannot reach the page svrngs came from: {e}")))?;
    if answer.status() == reqwest13::StatusCode::NOT_FOUND {
        tracing::debug!(target: "update", url, "update: the page has no such file");
        return Err(UpdateError::Missing);
    }
    if !answer.status().is_success() {
        return Err(unread(format!("the page answered {}", answer.status())));
    }
    let bytes = answer.bytes().await;
    let bytes =
        bytes.map_err(|e| unread(format!("the page’s answer stopped before it ended: {e}")))?;
    if bytes.len() > max {
        let why = format!("the page’s answer is larger than {max} bytes");
        return Err(unread(why));
    }
    tracing::debug!(target: "update", url, len = bytes.len(), "update: the page’s file read");
    Ok(bytes.to_vec())
}

/// The SHA-256 of `bytes`, as the page spells it.
fn hash(bytes: &[u8]) -> String {
    hex::encode(digest(&SHA256, bytes).as_ref())
}

/// The update refused where `what` could not be done, and the error why.
fn refused(what: &str) -> impl FnOnce(std::io::Error) -> UpdateError + '_ {
    move |e| UpdateError::Refused(format!("{what}: {e}"))
}

/// Why the update’s place, its lock or its folder, cannot be kept.
fn unplaced(e: std::io::Error) -> UpdateError {
    UpdateError::CouldNotJudge(format!("this computer cannot keep the update’s place: {e}"))
}

/// The update’s place, held for as long as the update runs: one update at
/// a time, in this process and in any other using the same data dir.
fn claim(dir: &Path) -> Result<File, UpdateError> {
    let path = dir.join(LOCK_FILE);
    let file = File::create(&path).map_err(unplaced)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            tracing::debug!(target: "update", path = %path.display(), "update: refused — another update holds this computer’s place");
            Err(UpdateError::Busy)
        }
        Err(std::fs::TryLockError::Error(e)) => Err(unplaced(e)),
    }
}

#[cfg(test)]
mod tests;
