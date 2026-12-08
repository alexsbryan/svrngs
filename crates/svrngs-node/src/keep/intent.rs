// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this computer's people decided, kept across restarts: a file per program, 0600 in a 0700 folder (cards hold
//! secrets), read via `Card::parse`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::os::write_whole;
use super::{Boot, Card, Copy, Images, Intent, Name, Native, Origin, Program, Rules, Source, Want};

/// A program as its file holds it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    runs: Runs,
    #[serde(default)]
    rules: Rules,
    boot: Boot,
    want: Want,
    origin: Origin,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Runs {
    Native {
        card: String,
    },
    /// A program of images was made only with its card's asks agreed
    /// ([`Images::of`]), so one saved was, and is read back so.
    Images {
        card: String,
        at: u16,
        from: Option<Copy>,
        when_stopped: Option<Copy>,
    },
}

/// The file `name`'s program, or its record (control.rs `saved`), is kept in, in the folder `dir`.
pub(super) fn file(dir: &Path, name: &Name) -> PathBuf {
    dir.join(format!("{}.json", name.as_str()))
}

/// `program` saved as `name`'s, whole.
pub fn save(dir: &Path, name: &Name, program: &Program) -> Result<(), String> {
    let runs = match &program.source {
        Source::Native(native) => Runs::Native {
            card: native.card().text.clone(),
        },
        Source::Images {
            images,
            from,
            when_stopped,
        } => Runs::Images {
            card: images.card().text.clone(),
            at: images.at(),
            from: from.clone(),
            when_stopped: when_stopped.clone(),
        },
    };
    let saved = Saved {
        runs,
        rules: program.rules,
        boot: program.boot,
        want: program.want,
        origin: program.origin.clone(),
    };
    let text = serde_json::to_string_pretty(&saved).expect("a program is JSON");
    write_whole(&file(dir, name), &text)
}

/// `name`'s file gone, where there was one.
pub fn forget(dir: &Path, name: &Name) -> Result<(), String> {
    let path = file(dir, name);
    crate::declared::gone(&path)
        .map(drop)
        .map_err(|e| format!("remove {}: {e}", path.display()))
}

/// `text` read as a program, or why not.
fn program(text: &str) -> Result<Program, String> {
    let saved: Saved = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let card = |text: &str| Card::parse(text).map_err(|e| e.to_string());
    let source = match saved.runs {
        Runs::Native { card: text } => {
            Source::Native(Native::of(card(&text)?).map_err(|e| e.to_string())?)
        }
        Runs::Images {
            card: text,
            at,
            from,
            when_stopped,
        } => Source::Images {
            images: Images::of(card(&text)?, at, true).map_err(|e| e.to_string())?,
            from,
            when_stopped,
        },
    };
    Ok(Program {
        source,
        rules: saved.rules,
        boot: saved.boot,
        want: saved.want,
        origin: saved.origin,
    })
}

/// Every program saved in `dir`, and each file there unreadable as one, with why: unread is never read as none, so the
/// loop holds rather than removes it.
pub fn load(dir: &Path) -> Result<(Intent, BTreeMap<Name, String>), String> {
    let mut intent = Intent::new();
    let mut unread = BTreeMap::new();
    for (name, path, text) in super::os::each_json(dir)? {
        match program(&text) {
            Ok(program) => {
                intent.insert(name, program);
            }
            Err(why) => {
                tracing::warn!(target: "keep", path = %path.display(), %why, "keep: a program's intent could not be read, so it is held as it stands");
                unread.insert(name, why);
            }
        }
    }
    tracing::debug!(target: "keep", programs = intent.len(), unread = unread.len(), "keep: intent read");
    Ok((intent, unread))
}

#[cfg(test)]
#[path = "intent/tests.rs"]
mod tests;
