// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Give's own program (`give keep`, in releases before svrngs kept
//! Give's apps, 1.18.0 the last) left on this computer, taken up once as
//! svrngs starts with a controller, so an update asks its person nothing:
//!
//! - the program, kept at login, retired first
//!   ([`crate::keep::os::Os::retire_give`]): stopped as its person's stop
//!   stops it, so it copies each app it keeps, and taken off what runs at
//!   login, so it never keeps an app beside custody;
//! - its files in `~/.give` (its main.rs `give_dir`), moved into custody's
//!   own, which hold the same lines (run.rs `read_held`, `read_stopping`):
//!   `<app>.act`, the keeping an app's volumes hold, to `held/<app>`, and
//!   `<app>.stopping`, a stop written down with the copy taken of it, to
//!   `stopping/<app>`. Its volumes are named as custody names its
//!   program's (run.rs `name`), so a start takes them up as its own, and a
//!   stop written down is carried out as custody's own (run.rs `halt`).
//!   Its person's yes to the card a keeping names comes with it
//!   (`yes/<app>`), as Give's program ran that card on their say;
//! - lending from this computer switched on where the program was kept at
//!   login, as it lent what it kept (run.rs `lend_from_here`); files left
//!   by a Give no longer kept are taken up with lending left as it was.
//!
//! Level: nothing is taken while Give's program may still run, and a file
//! goes only once custody holds its lines, so a start interrupted between
//! takes up the rest at the next. A file custody has its own of is left.

use std::path::{Path, PathBuf};

use super::run::{dir as custody, lend_from_here, name, read_held, read_stopping, write};

/// Give's files on this computer: `~/.give`, which no install moved.
pub fn dir(home: &Path) -> PathBuf {
    home.join(".give")
}

/// Where Give's file `file` goes in custody's folder, and its app; none for
/// a file of no app's.
pub fn place(file: &str) -> Option<(&'static str, &str)> {
    let (app, kind) = file.rsplit_once('.')?;
    let at = match kind {
        "act" => "held",
        "stopping" => "stopping",
        _ => return None,
    };
    name(app).filter(|_| !app.is_empty()).map(|_| (at, app))
}

/// Each of Give's files in `give` that reads as one, moved into custody's
/// folder `to` where custody has none of its own for it; `give` removed
/// once empty. The apps whose files were moved.
pub fn take(give: &Path, to: &Path) -> Vec<String> {
    let mut taken = Vec::new();
    for e in std::fs::read_dir(give).into_iter().flatten().flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let Some((at, app)) = place(&file) else {
            tracing::debug!(target: "custody", file, "custody: a file of Give's program of no app's, left");
            continue;
        };
        let (from, into) = (e.path(), to.join(at).join(app));
        // A keeping's act, which Give's program ran its card of; none for a
        // stop written down.
        let act = match at {
            "held" => read_held(&from).map(|h| Some(h.act)),
            _ => read_stopping(&from).map(|_| None),
        };
        let reads = act.is_some();
        let ours = into.exists();
        // Its person's yes to that card carried: `yes/<app>` names the act
        // (run.rs `Here::card`), written before the file it is of moves.
        let yes = |act: &String| write(&to.join("yes").join(app), &format!("{act}\n"));
        let moved = !ours
            && act.as_ref().is_some_and(|act| act.as_ref().is_none_or(yes))
            && std::fs::read_to_string(&from).is_ok_and(|text| write(&into, &text));
        let removed = moved.then(|| std::fs::remove_file(&from));
        tracing::debug!(target: "custody", file, reads, ours, moved, ?removed, "custody: a file of Give's program, taken into custody's own or why not");
        if moved {
            taken.push(app.to_owned());
        }
    }
    let gone = std::fs::remove_dir(give).map_err(|e| e.kind());
    tracing::debug!(target: "custody", ?gone, "custody: Give's program's folder removed, where it is empty");
    taken.sort();
    taken.dedup();
    taken
}

/// What Give's program left here taken up, `retired` whether it was here
/// and is stopped now, or why it could not be, and `give` its files'
/// folder, where known: lending switched on where it was here. The
/// apps whose files were taken; none while it may still run.
pub fn take_up(
    data_dir: &Path,
    give: Option<&Path>,
    retired: Result<bool, String>,
) -> Option<Vec<String>> {
    let retired = match retired {
        Ok(retired) => retired,
        Err(why) => {
            tracing::debug!(target: "custody", why, "custody: Give's program from before may still run, so nothing of it is taken");
            return None;
        }
    };
    let taken = give
        .map(|g| take(g, &custody(data_dir)))
        .unwrap_or_default();
    tracing::debug!(target: "custody", retired, ?taken, "custody: what Give's program left here, taken up; lending switched on where it was kept at login");
    match retired.then(|| lend_from_here(data_dir, true)) {
        Some(Ok(())) => {
            tracing::info!(target: "custody", "Lend from this computer is on, as Give kept apps here before this release; svrngs keeps them now.")
        }
        Some(Err(why)) => {
            tracing::warn!(target: "custody", "Lend from this computer could not be switched on for the apps Give kept here: {why}")
        }
        None => {}
    }
    Some(taken)
}

#[cfg(test)]
#[path = "adopt/tests.rs"]
mod tests;
