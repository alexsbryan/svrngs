// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one boundary between the controller and an operating system: what
//! the OS says ([`Os::observe`]) and one effect done there ([`Os::apply`]).
//! Two implement it, the OS's own service managers ([`super::systemd`],
//! [`super::launchd`]); a third, a test's, models one. An implementation
//! decides nothing: it reads what it is asked, does what it is told, and
//! says how that went.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use super::{Effect, Intent, Name, Observed};

pub trait Os: Send + Sync {
    /// What the OS says now of this computer and of each of `names`, the
    /// programs `intent` or a record names; or why it could not be read,
    /// in which case nothing is done until it can.
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String>;

    /// `effect` done, or why not.
    fn apply(&self, effect: &Effect) -> Result<(), String>;

    /// Whether `name`'s run alone answers on `port`: every listener there
    /// is in what its manager runs it as, the witness a program is kept
    /// by, never an approval to share it.
    fn answers(&self, name: &Name, port: u16) -> Result<bool, String> {
        let _ = (name, port);
        Err("this computer can't say which program answers".into())
    }

    /// The Podman a program of images runs by here, as this executor runs
    /// it; or why there is none. A layer that reads or copies what such a
    /// program holds (custody) asks this, never finds a Podman of its own.
    fn podman(&self) -> Result<svrngs_keeper::podman::Podman, String> {
        Err("this computer runs no program of images".into())
    }

    /// Keeper's own unit for `name`, a program of images an older release
    /// ran through Keeper's program: stopped, its pod with it, and its file
    /// gone, so this controller writes its own (adopt.rs). Its volumes
    /// stay. None where there is none.
    fn retire(&self, name: &Name) -> Result<(), String> {
        let _ = name;
        Err("this computer runs no program of images yet".into())
    }

    /// Keeper's own file of `name`'s stop, where an older release parked
    /// one aside (a Mac's `.stopped` agent), made this controller's file
    /// of a stopped program before it is read (adopt.rs). Nothing where
    /// Keeper parked nothing, as under systemd, whose stop is `disable`.
    fn unpark(&self, _: &Name) -> Result<(), String> {
        Ok(())
    }

    /// Give's own program from a release before svrngs kept Give's apps
    /// (`give keep`, kept at login by `install.sh --give` or Arch's
    /// svrngs-give-bin): stopped as its person's stop stops it, so it
    /// copies each app it keeps first, waited for, and taken off what runs
    /// at login, so it never keeps an app beside this controller nor is
    /// left naming a program gone (custody/adopt.rs). Whether it was here.
    fn retire_give(&self) -> Result<bool, String> {
        Ok(false)
    }

    /// How `name`'s last run ended and the last it printed, where the OS
    /// says: for a person told why it was not kept.
    fn ended(&self, name: &Name) -> (Option<String>, Option<String>) {
        let _ = name;
        (None, None)
    }
}

/// `text` as the file at `path`, written whole: a temporary file of its
/// own beside it, synced, then renamed over it, so an interrupted write
/// leaves the old file or the new one, never part of either; its person's
/// alone (0600), in a folder its person's alone (0700) where one is made.
/// A unit's text can hold the command its person gave, secrets and all.
pub fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let failed = |e: std::io::Error| format!("write {}: {e}", path.display());
    let dir = path
        .parent()
        .ok_or_else(|| format!("{} has no folder", path.display()))?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(failed)?;
    let part = dir.join(format!(
        ".{}.{}.new",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)
        .map_err(failed)?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(failed)?;
    std::fs::rename(&part, path).map_err(failed)?;
    std::fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(failed)
}

/// The last five lines a program printed, each cut short and shown as
/// plain text, or none (Keeper's, native_run.rs `tail`).
pub fn tail(text: &str) -> Option<String> {
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.chars().filter(|c| !c.is_control()).take(300).collect())
        .filter(|l: &String| !l.trim().is_empty() && !l.starts_with("-- "))
        .collect();
    let last = lines[lines.len().saturating_sub(5)..].join("\n");
    (!last.is_empty()).then_some(last)
}

/// Whether Podman's machine runs, from `podman machine list --format json`
/// (Give's reader, machine.rs `read`): the default one, else the first, as
/// Podman picks it. Where none runs, why, in its person's words, with the
/// fix; nothing here makes or starts one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn machine_runs(listed: &str) -> Result<(), String> {
    let machines = svrngs_keeper::machine::read(listed).map_err(|e| e.to_string())?;
    let chosen = machines.iter().find(|m| m.default).or(machines.first());
    tracing::debug!(target: "keep", ?chosen, "keep: Podman's machine, which a program of images runs in on a Mac");
    match chosen {
        None => Err(NO_MACHINE.into()),
        Some(m) if !m.running => Err(format!("Podman's machine {} is stopped, and a program from an image runs in it. Start it in Podman Desktop, or with `podman machine start`", m.name)),
        Some(_) => Ok(()),
    }
}

/// Whether a program of images runs here: Podman itself answering
/// (`answered`, `podman info`), by the connection it resolves, its default
/// machine's or the one CONTAINER_HOST or CONTAINER_CONNECTION names where
/// they are set. Where it doesn't, why, in its person's words: its machines
/// (`listed`, `podman machine list --format json`, one HOME's list, not
/// what Podman reaches) read only to word it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn podman_runs(
    answered: Result<(), String>,
    listed: impl FnOnce() -> Result<String, String>,
) -> Result<(), String> {
    tracing::debug!(target: "keep", ?answered, "keep: whether Podman answers here, by the connection it resolves");
    let Err(said) = answered else {
        return Ok(());
    };
    machine_runs(&listed()?)?;
    Err(format!("Podman's machine runs, but Podman doesn't answer ({said}). Stop and start it again in Podman Desktop, or with `podman machine stop` then `podman machine start`"))
}

/// Why an image's Intel build doesn't run on a Mac with Apple silicon now.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const NO_ROSETTA: &str = "it runs the Intel build of its image, which this Mac runs only through Rosetta, and Podman's machine has Rosetta off. Turn on Rosetta in Podman Desktop's settings, then start Podman's machine again";

/// Why no program of images runs on a Mac with no Podman machine.
pub const NO_MACHINE: &str = "Podman has no machine on this computer, and a program from an image runs in one. Make it in Podman Desktop, or with `podman machine init --now`";

/// Why none runs on a Mac with no Podman.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const NO_PODMAN: &str = "Podman isn't installed on this computer, and a program from an image runs in its machine. Install Podman Desktop from podman-desktop.io, then start its machine";

/// The text of the file at `path`; none where there is none, and why where
/// it can't be read.
pub fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}
