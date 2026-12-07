// SPDX-License-Identifier: AGPL-3.0-or-later
//! Takes up once what Give's own program (`give keep`, to 1.18.0) left here: the program retired, `~/.give` moved to
//! custody, lending switched on.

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

/// Each of Give's files in `give` moved into custody's folder `to` where custody has none of its own; `give` removed
/// once empty. Returns the apps moved.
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

/// Takes up what Give's program left, given `retired` and its folder `give`; lending on where it ran. Returns the apps
/// taken; none while it may run.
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
            tracing::info!(target: "custody", "“Allow your groups to run apps on this computer” is on, as Give kept apps here before this release; svrngs keeps them now.")
        }
        Some(Err(why)) => {
            tracing::warn!(target: "custody", "“Allow your groups to run apps on this computer” could not be switched on for the apps Give kept here: {why}")
        }
        None => {}
    }
    Some(taken)
}

#[cfg(test)]
#[path = "adopt/tests.rs"]
mod tests;
