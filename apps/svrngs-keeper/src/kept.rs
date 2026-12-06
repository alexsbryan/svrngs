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

/// Write `bytes` at `path` 0600, whole or not at all: via a pid-named new file, on disk before it takes the name; a
/// stale one under that name goes first.
#[cfg(unix)]
pub fn private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let no_folder = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let (dir, name) = (
        path.parent().ok_or_else(no_folder)?,
        path.file_name().ok_or_else(no_folder)?,
    );
    let mut new = name.to_owned();
    new.push(format!(".{}.new", std::process::id()));
    let new = dir.join(new);
    let _ = std::fs::remove_file(&new);
    let written = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&new, path)?;
        // The folder holds the name: on the disk too, or a power cut
        // could give the old file back after this returned.
        std::fs::File::open(dir)?.sync_all()
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}

/// Keeper keeps nothing on Windows yet (issue #6): no file is written there
/// for its owner alone until it is, so [`private`] refuses.
#[cfg(not(unix))]
fn not_here() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, "Keeper keeps nothing on Windows yet")
}

#[cfg(not(unix))]
pub fn private(_path: &Path, _bytes: &[u8]) -> std::io::Result<()> {
    Err(not_here())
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

fn regular_text(path: &Path) -> Result<Option<String>, KeptError> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => std::fs::read_to_string(path).map(Some).map_err(file(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(file(path)(e)),
        Ok(_) => Err(KeptError::File {
            path: path.into(),
            why: "expected a regular file".into(),
        }),
    }
}

/// The folder of each card kept here, by name, in name order.
pub fn names(places: &Places) -> Result<Vec<String>, KeptError> {
    let mut names = match std::fs::read_dir(&places.data) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.path().join("compose.yaml").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(file(&places.data)(e)),
    };
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests;
