// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one boundary between the controller and an OS: observe, and apply one effect; systemd and launchd implement it,
//! a test models one. No decisions.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use super::{Effect, Intent, Name, Observed, Source};

/// What runs a kept program, as its manager names it, for whoever reads this computer's sockets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job<'a> {
    /// A unit, by its `ControlGroup` where its manager says one.
    Unit(Option<&'a str>),
    /// A launch agent, by its process.
    #[cfg(target_os = "macos")]
    Agent(u32),
}

/// Who holds every TCP socket on a port: the job alone, Podman's forwarder alone (gvproxy), or anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    Job,
    Forwarder,
    Other,
}

/// Who answers on a port, by the caller's read of this computer's sockets (svrngs's uid.rs): Keeper reads none.
pub type Answers = fn(Job<'_>, u16) -> Result<Holds, String>;

pub trait Os: Send + Sync {
    /// What the OS says now of this computer and each of `names`; or why it can't be read, and then nothing is done
    /// until it can.
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String>;

    /// `effect` done, or why not.
    fn apply(&self, effect: &Effect) -> Result<(), String>;

    /// Whether `name`'s run alone answers on `port`, every listener in what its manager runs: the witness a program is
    /// kept by, never approval to share it.
    fn answers(&self, name: &Name, port: u16) -> Result<bool, String> {
        let _ = (name, port);
        Err("this computer can't say which program answers".into())
    }

    /// The Podman a program of images runs by here, or why none; a layer reading or copying such a program's data
    /// (custody) asks this, never finds its own.
    fn podman(&self) -> Result<crate::podman::Podman, String> {
        Err("this computer runs no program of images".into())
    }

    /// Keeper's own unit for an images program an older release ran: stopped with its pod, its file gone, so this
    /// controller writes its own. Volumes stay.
    fn retire(&self, name: &Name) -> Result<(), String> {
        let _ = name;
        Err("this computer runs no program of images yet".into())
    }

    /// Keeper's parked stop of `name` (a Mac's `.stopped` agent), made this controller's stop before it is read
    /// (adopt.rs). Nothing under systemd.
    fn unpark(&self, _: &Name) -> Result<(), String> {
        Ok(())
    }

    /// Retires Give's own pre-custody program: stopped so it copies each app first, and off login so it never runs
    /// beside this controller. Whether here.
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

/// A Pull, Snapshot or Restore done by `podman`, or why not; any other effect is no work of Podman's.
pub fn images(podman: &crate::podman::Podman, effect: &Effect) -> Result<(), String> {
    use crate::runtime::{App, stamp};
    match effect {
        Effect::Pull { image, .. } => podman.run(&["pull", image]).map(drop).map_err(|e| e.to_string()),
        Effect::Snapshot { name, card, into } => (App::new(podman, card, name.clone()))
            .snapshot_at(&into.path, stamp)
            .map(drop)
            .map_err(|e| e.to_string()),
        Effect::Restore { name, card, from } => (App::new(podman, card, name.clone()))
            .restore(&from.path)
            .map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}

/// Whether `name`'s image is in Podman's store, asked only of a program of images where images `run`; else none.
pub fn image_here(os: &dyn Os, intent: &Intent, name: &Name, run: bool) -> Result<Option<bool>, String> {
    match intent.get(name).map(|p| &p.source) {
        Some(Source::Images { images, .. }) if run => {
            let image = images.card().services[0].image.as_str();
            let here = os.podman()?.answers(&["image", "exists", image]);
            here.map(Some).map_err(|e| e.to_string())
        }
        _ => Ok(None),
    }
}

/// A manager's answer `out` to `what` asked with `args`: what it printed, or what it said on failing.
pub fn answer(what: &str, args: &[&str], out: std::process::Output) -> Result<String, String> {
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(format!(
            "{what} {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}

/// `text` written whole at `path` via a synced temp file renamed over it, so a crash leaves old or new; 0600 in a 0700
/// folder, as units may hold secrets.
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
    std::fs::File::open(dir).and_then(|d| d.sync_all()).map_err(failed)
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

/// Whether Podman's machine runs (`podman machine list --format json`): the default, else the first; if not, why and
/// the fix. Never makes or starts one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn machine_runs(listed: &str) -> Result<(), String> {
    let machines = crate::machine::read(listed).map_err(|e| e.to_string())?;
    let chosen = machines.iter().find(|m| m.default).or(machines.first());
    tracing::debug!(target: "keep", ?chosen, "keep: Podman's machine, which a program of images runs in on a Mac");
    match chosen {
        None => Err(NO_MACHINE.into()),
        Some(m) if !m.running => Err(format!(
            "Podman's machine {} is stopped, and a program from an image runs in it. Start it in Podman Desktop, or with `podman machine start`",
            m.name
        )),
        Some(_) => Ok(()),
    }
}

/// Whether images can run: Podman answering by the connection it resolves (CONTAINER_HOST/CONTAINER_CONNECTION); if
/// not, why, `listed` only to word it.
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
    Err(format!(
        "Podman's machine runs, but Podman doesn't answer ({said}). Stop and start it again in Podman Desktop, or with `podman machine stop` then `podman machine start`"
    ))
}

/// Why an image's Intel build doesn't run on a Mac with Apple silicon now.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const NO_ROSETTA: &str = "it runs the Intel build of its image, which this Mac runs only through Rosetta, and Podman's machine has Rosetta off. Turn on Rosetta in Podman Desktop's settings, then start Podman's machine again";

/// Why no program of images runs on a Mac with no Podman machine.
pub const NO_MACHINE: &str = "Podman has no machine on this computer, and a program from an image runs in one. Make it in Podman Desktop, or with `podman machine init --now`";

/// Why none runs on a Mac with no Podman.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const NO_PODMAN: &str = "Podman isn't installed on this computer, and a program from an image runs in its machine. Install Podman Desktop from podman-desktop.io, then start its machine";

/// Each `<name>.json` in `folder` whose name is a program's, with its path and text; none for a missing folder.
pub fn each_json(folder: &Path) -> Result<Vec<(Name, std::path::PathBuf, String)>, String> {
    let entries = present(std::fs::read_dir(folder));
    let entries = entries.map_err(|e| format!("read {}: {e}", folder.display()))?;
    let mut each = Vec::new();
    for entry in entries.into_iter().flatten() {
        let path = entry.map_err(|e| format!("read {}: {e}", folder.display()))?.path();
        let stem = (path.file_name().and_then(|n| n.to_str())).and_then(|n| n.strip_suffix(".json"));
        let Some(Ok(name)) = stem.map(Name::new) else {
            continue;
        };
        if let Some(text) = read(&path)? {
            each.push((name, path, text));
        }
    }
    Ok(each)
}

/// The text of the file at `path`; none where there is none, and why where
/// it can't be read.
pub fn read(path: &Path) -> Result<Option<String>, String> {
    let read = present(std::fs::read_to_string(path));
    read.map_err(|e| format!("read {}: {e}", path.display()))
}

/// What a file's read or removal gave, none where no file was there; any other failure stays the error.
pub fn present<T>(done: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match done {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        done => done.map(Some),
    }
}

/// `path` removed: true if it was there, false if it wasn't; any other failure is the error.
pub fn gone(path: impl AsRef<Path>) -> std::io::Result<bool> {
    present(std::fs::remove_file(path)).map(|removed| removed.is_some())
}
