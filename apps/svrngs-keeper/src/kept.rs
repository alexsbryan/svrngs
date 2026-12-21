//! Where Keeper kept a card, its rules and unit seal, read when svrngs takes over (`<data>/svrngs-keeper/<name>/`);
//! each may hold a key: [`private`].

use std::path::{Path, PathBuf};

use crate::card::Refused;
use crate::rules::{Refusal, Rules};
use crate::runtime::Name;

#[derive(Debug, thiserror::Error)]
pub enum KeptError {
    #[error("{0}")]
    Card(#[from] Refused),
    #[error("{path}: {why}")]
    File { path: PathBuf, why: String },
    #[error("{0}")]
    Rule(#[from] Refusal),
    /// A rules file that is there and not read is never the defaults.
    #[error(
        "{path} holds {name}'s rules and could not be read ({why}), so nothing was started or changed: \
         rules are never guessed. Put the file right, or delete it to go back to the defaults."
    )]
    Rules { name: String, path: PathBuf, why: String },
    #[error("HOME is not set, so Keeper's folders are not known")]
    NoHome,
}

fn file(path: &Path) -> impl FnOnce(std::io::Error) -> KeptError + '_ {
    move |e| KeptError::File {
        path: path.to_path_buf(),
        why: e.to_string(),
    }
}

/// Where kept cards and their units live.
#[derive(Debug, Clone)]
pub struct Places {
    /// `$XDG_DATA_HOME/svrngs-keeper`, or `~/.local/share/svrngs-keeper`.
    pub data: PathBuf,
    /// `$XDG_CONFIG_HOME/systemd/user`, or `~/.config/systemd/user`: where
    /// the user's manager reads units.
    pub units: PathBuf,
}

impl Places {
    /// From `HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` as the caller read
    /// them; an empty XDG value is unset, as the XDG spec has it.
    pub fn of(home: &Path, data_home: Option<&str>, config_home: Option<&str>) -> Places {
        let or = |v: Option<&str>, default: &str| {
            v.filter(|v| !v.is_empty())
                .map_or_else(|| home.join(default), PathBuf::from)
        };
        Places {
            data: or(data_home, ".local/share").join("svrngs-keeper"),
            units: or(config_home, ".config").join("systemd/user"),
        }
    }

    /// Places for whoever runs this, from their environment: where the command keeps its cards, and where a pod started
    /// via this library (Give) finds them.
    pub fn here() -> Result<Places, KeptError> {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or(KeptError::NoHome)?;
        let var = |k: &str| std::env::var(k).ok();
        let places = Places::of(
            &home,
            var("XDG_DATA_HOME").as_deref(),
            var("XDG_CONFIG_HOME").as_deref(),
        );
        #[cfg(target_os = "macos")]
        let places = Places {
            units: home.join("Library/LaunchAgents"),
            ..places
        };
        Ok(places)
    }

    /// The folder a card kept under `name` lives in.
    pub fn card_dir(&self, name: &Name) -> PathBuf {
        self.data.join(name.as_str())
    }

    pub fn card_path(&self, name: &Name) -> PathBuf {
        self.card_dir(name).join("compose.yaml")
    }

    /// The rules of the program or pod named `name`, beside its card if
    /// Keeper keeps one: only what its person set ([`rules_of`]).
    pub fn rules_path(&self, name: &Name) -> PathBuf {
        self.card_dir(name).join(RULES)
    }
}

/// The file a program's rules are kept in ([`Places::rules_path`]).
const RULES: &str = "rules.json";

/// The seal on a unit Keeper wrote: names of texts it may hold and be Keeper's ([`saved_unit`]), a line each; one name
/// except mid-change ([`sealed`]).
pub const SEAL: &str = "unit.hash";

/// The rules of program or pod `name`. No file is the defaults; an unreadable file or unknown word is refused, never
/// defaulted, lest a guess give more.
pub fn rules_of(places: &Places, name: &Name) -> Result<Rules, KeptError> {
    let path = places.rules_path(name);
    let read = match regular_text(&path) {
        Ok(None) => Ok(Rules::default()),
        Ok(Some(text)) => Rules::read(&text),
        Err(KeptError::File { why, .. }) => Err(why),
        Err(other) => Err(other.to_string()),
    };
    tracing::debug!(name = name.as_str(), path = %path.display(), ?read, "kept: its rules, as kept");
    read.map_err(|why| KeptError::Rules {
        name: name.as_str().into(),
        path,
        why,
    })
}

/// What a file's read, open or removal gave, `None` where no file was there: the one reading of an absence as none;
/// any other failure stays the error.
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

fn regular_text(path: &Path) -> Result<Option<String>, KeptError> {
    match present(std::fs::symlink_metadata(path)).map_err(file(path))? {
        Some(m) if m.is_file() => std::fs::read_to_string(path).map(Some).map_err(file(path)),
        None => Ok(None),
        Some(_) => Err(KeptError::File {
            path: path.into(),
            why: "expected a regular file".into(),
        }),
    }
}

/// The folder of each card kept here, by name, in name order.
pub fn names(places: &Places) -> Result<Vec<String>, KeptError> {
    let entries = present(std::fs::read_dir(&places.data)).map_err(file(&places.data))?;
    let mut names: Vec<_> = (entries.into_iter().flatten().flatten())
        .filter(|e| e.path().join("compose.yaml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}
