// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's code shown to its groups: the rules a file is held to, without I/O. Walk and open: disk.rs; routes: served.rs.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};

use crate::lend::{Lend, LendName, Source};

pub mod disk;
pub mod page;
pub mod served;

/// The most files shown of one folder, after what's held back.
pub const MOST_FILES: usize = 2_000;
/// The most bytes of one file shown.
pub const MOST_BYTES: u64 = 1 << 20;
/// The most bytes of all the files shown of one folder.
pub const MOST_TOTAL: u64 = 20 << 20;
/// The most entries a walk visits, held back or not.
pub const MOST_VISITED: usize = 20_000;
/// How long a walk may look through a folder.
pub const WALK_WITHIN: Duration = Duration::from_secs(5);
/// Reads of one lend's code, its list or a file, one person may make a minute.
pub const READS_A_MINUTE: u32 = 120;
/// Reads of shown code this computer answers at once.
pub const AT_ONCE: usize = 4;
/// How much of a file is looked at for a NUL, as git looks.
pub const SNIFF: usize = 8 << 10;
/// The longest path asked for, in bytes, and the most names in it.
const MOST_PATH: (usize, usize) = (1024, 32);

/// Folders that hold keys: never shown, wherever they are in a path.
const KEY_FOLDERS: [&str; 6] = [
    ".ssh",
    ".gnupg",
    ".aws",
    ".kube",
    ".docker",
    ".password-store",
];

/// A file's place in a shown folder: names only, no `..`, `.`, empty, `\`, NUL or drive. Only matched against a walk's.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SourcePath(String);
svrngs_core::text_newtype!(SourcePath);

impl SourcePath {
    /// `raw` as a path in a shown folder, or why it is none.
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let parts: Vec<&str> = raw.split('/').collect();
        let drive = raw.as_bytes().get(1) == Some(&b':');
        let refused = match () {
            _ if raw.len() > MOST_PATH.0 => Some("longer than 1,024 bytes"),
            _ if parts.len() > MOST_PATH.1 => Some("more than 32 names deep"),
            _ if raw.contains(['\\', '\0']) || drive => Some("not a path in a folder"),
            _ if parts.iter().any(|p| matches!(*p, "" | "." | "..")) => {
                Some("an empty name, `.` or `..`")
            }
            _ => None,
        };
        tracing::debug!(target: "source", path = raw, ?refused, "source: a path parsed, or refused before any lookup");
        refused.map_or_else(|| Ok(Self(raw.to_string())), Err)
    }

    /// Each name in it, the file's last.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// Its first name: the file itself, or the folder it is in at the top.
    pub fn top(&self) -> &str {
        self.names().next().unwrap_or_default()
    }
}

impl TryFrom<String> for SourcePath {
    type Error = &'static str;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        Self::parse(&raw)
    }
}

/// Why a file or folder is held back, a closed set: each its lender's words, and the word a borrower reads, none for
/// what a borrower never sees listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    Ignored,
    Secret,
    Data,
    History,
    Installed,
    Link,
    OtherName,
    Binary,
    TooBig(u64),
}

/// What a borrower is told of a listed file that isn't shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    Binary,
    TooBig,
    Link,
    OtherName,
}

impl Held {
    /// The lender's words for it.
    pub fn said(self) -> String {
        match self {
            Held::Ignored => "in .gitignore".into(),
            Held::Secret => "named like a secrets file".into(),
            Held::Data => "data, not code: it may hold people's things".into(),
            Held::History => "its history, which stays with git".into(),
            Held::Installed => "installed, not written here".into(),
            Held::Link => "a link, which svrngs doesn't follow".into(),
            Held::OtherName => "has another name elsewhere on this computer".into(),
            Held::Binary => "a picture or other binary file".into(),
            Held::TooBig(n) => format!("too big to show ({})", size(n)),
        }
    }

    /// The word a borrower reads; none for a file never listed to one, by name or by count.
    pub fn why(self) -> Option<Why> {
        match self {
            Held::Binary => Some(Why::Binary),
            Held::TooBig(_) => Some(Why::TooBig),
            Held::Link => Some(Why::Link),
            Held::OtherName => Some(Why::OtherName),
            Held::Ignored | Held::Secret | Held::Data | Held::History | Held::Installed => None,
        }
    }
}

/// Endings of what a program writes as it runs, never code: databases, their journals, logs, exports, dumps, backups.
const DATA: [&str; 13] = [
    ".db", ".sqlite", ".sqlite3", ".log", ".jsonl", ".ndjson", ".csv", ".sql", ".dump", ".bak",
    "-wal", "-journal", "-shm",
];

/// Whether an entry named `name`, file or folder, is held back by its name alone; case aside, as a Mac's disk reads it.
pub fn by_name(name: &str) -> Option<Held> {
    let n = name.to_lowercase();
    let ends = |all: &[&str]| all.iter().any(|e| n.ends_with(e));
    let starts = |all: &[&str]| all.iter().any(|s| n.starts_with(s));
    let secret = starts(&[
        ".env",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
        "credentials",
        "secrets",
    ]) || ends(&[".pem", ".key", ".p12", ".pfx", ".jks", ".keystore", ".kdbx"])
        || [".npmrc", ".pypirc", ".netrc", ".git-credentials"].contains(&n.as_str())
        || n.contains("service-account") && n.ends_with(".json");
    let held = match () {
        _ if secret || KEY_FOLDERS.contains(&n.as_str()) => Some(Held::Secret),
        _ if n == ".git" => Some(Held::History),
        _ if ["node_modules", ".venv", "venv", "__pycache__"].contains(&n.as_str()) => {
            Some(Held::Installed)
        }
        _ if ends(&DATA) => Some(Held::Data),
        _ => None,
    };
    if held.is_some() {
        tracing::debug!(target: "source", name, ?held, "source: held back by its name");
    }
    held
}

/// Whether an opened regular file is held back: `links` names on this computer, `bytes` long, `head` its first bytes.
pub fn of_file(links: u64, bytes: u64, head: &[u8]) -> Option<Held> {
    let held = match () {
        _ if links != 1 => Some(Held::OtherName),
        _ if bytes > MOST_BYTES => Some(Held::TooBig(bytes)),
        _ if !text(head, (head.len() as u64) < bytes) => Some(Held::Binary),
        _ => None,
    };
    tracing::debug!(target: "source", links, bytes, ?held, "source: an opened file held to its rules");
    held
}

/// Whether `bytes` is text: no NUL, and UTF-8, a character cut at its end allowed when `cut`.
pub fn text(bytes: &[u8], cut: bool) -> bool {
    let valid = match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(e) => cut && e.error_len().is_none(),
    };
    valid && !bytes.contains(&0)
}

/// Why a folder isn't shown, a closed set, each said with what stopped it, why, and the fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Home,
    Svrngs,
    Group(String),
    Keys(String),
    NotAFolder,
    TooMany,
    TooBig(u64),
    TooSlow,
    /// Another folder stands at its path since the yes.
    Replaced,
    /// This system has no open that refuses every link on a path.
    Elsewhere,
}

impl Refused {
    /// Its words, the folder as its lender reads it, `shown`, for the lend `name`.
    pub fn said(&self, shown: &str, name: &LendName) -> String {
        let own = format!("Name the folder with {name}'s own code");
        match self {
            Refused::Home => format!("{shown} is your whole home folder. {own}."),
            Refused::Svrngs => format!("{shown} is svrngs's own, and holds this computer's keys. {own}."),
            Refused::Group(group) => format!("{shown} is {group}'s folder, so {group} has it already."),
            Refused::Keys(at) => format!("{shown} is in {at}, which holds keys, so it's never shown."),
            Refused::NotAFolder => format!("{shown} isn't a folder on this computer. Check the path and try again."),
            Refused::TooMany => format!("{shown} holds more than the {} files svrngs shows, after what's held back. {own}, or add what isn't code to a .gitignore there.", MOST_FILES.to_string().replace("000", ",000")),
            Refused::TooBig(n) => format!("{shown} holds {} after what's held back, more than the {} svrngs shows. {own}, or add what isn't code to a .gitignore there.", size(*n), size(MOST_TOTAL)),
            Refused::TooSlow => format!("svrngs looked through {shown} for {} seconds and didn't finish. {own}.", WALK_WITHIN.as_secs()),
            Refused::Replaced => format!("{shown} was replaced by another folder since you showed it, so nobody can read {name}'s code. Look at the list again to show the new one."),
            Refused::Elsewhere => "Showing code isn't available on Windows yet.".into(),
        }
    }
}

/// Whether `folder` sits directly in `home`, never suggested as a program's code: Documents, Dropbox, .config, in
/// any language.
pub fn personal(folder: &Path, home: Option<&Path>) -> bool {
    let rest = home.and_then(|h| folder.strip_prefix(h).ok());
    let personal = rest.is_some_and(|r| r.components().count() == 1);
    tracing::debug!(target: "source", folder = %folder.display(), personal, "source: a program's folder, suggested unless a place directly in home");
    personal
}

/// Whether `folder`, whole, is refused before any walk: `home`, svrngs's `data`, a group's `(name, folder)` inside it or
/// holding it, or keys.
pub fn refused(
    folder: &Path,
    home: Option<&Path>,
    data: &Path,
    groups: &[(String, PathBuf)],
) -> Option<Refused> {
    let either = |other: &Path| folder.starts_with(other) || other.starts_with(folder);
    let keys = folder.components().find_map(|c| match c {
        Component::Normal(n) => KEY_FOLDERS.iter().find(|k| n.eq_ignore_ascii_case(k)),
        _ => None,
    });
    let group = groups.iter().find(|(_, dir)| either(dir));
    let refused = match () {
        _ if home.is_some_and(|h| h.starts_with(folder)) => Some(Refused::Home),
        _ if either(data) => Some(Refused::Svrngs),
        _ if group.is_some() => group.map(|(name, _)| Refused::Group(name.clone())),
        _ if keys.is_some() => keys.map(|k| Refused::Keys(k.to_string())),
        _ => None,
    };
    tracing::debug!(target: "source", folder = %folder.display(), ?refused, "source: a folder held to the folders never shown");
    refused
}

/// A file a walk found: shown, or held back for a reason a borrower is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: SourcePath,
    pub bytes: u64,
    /// When it last changed, Unix seconds.
    pub changed: i64,
    pub held: Option<Held>,
}

/// What a walk of a folder found: each file the rules reach, and what is held back at its top that no borrower sees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walked {
    pub files: Vec<Found>,
    /// Each name at the folder's top held back, whether it is a folder, and why.
    pub held: Vec<(String, bool, Held)>,
}

impl Walked {
    /// The files it would show, and their bytes in all.
    pub fn shown(&self) -> (Vec<&Found>, u64) {
        let shown: Vec<&Found> = self.files.iter().filter(|f| f.held.is_none()).collect();
        let bytes = shown.iter().map(|f| f.bytes).sum();
        (shown, bytes)
    }
}

/// Whether what `walked` would show is within the limits a yes is held to.
pub fn fits(walked: &Walked) -> Result<(), Refused> {
    let (shown, bytes) = walked.shown();
    let refused = match () {
        _ if shown.len() > MOST_FILES => Some(Refused::TooMany),
        _ if bytes > MOST_TOTAL => Some(Refused::TooBig(bytes)),
        _ => None,
    };
    tracing::debug!(target: "source", files = shown.len(), bytes, ?refused, "source: what a yes would show, held to the limits");
    refused.map_or(Ok(()), Err)
}

/// A lend's code shown, in its lend's file: since when. Absent, nothing of it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    pub since: i64,
    /// The route its list is read at, given only at its origin here (surface.rs `told`); never declared or listed.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
}

/// [`Code`] from another computer's answer, `null`, absent or unreadable as none: an older or newer svrngs never fails a
/// list by it.
pub fn lenient<'de, D: Deserializer<'de>>(sent: D) -> Result<Option<Code>, D::Error> {
    let sent = Option::<serde_json::Value>::deserialize(sent)?;
    Ok(sent.and_then(|v| serde_json::from_value(v).ok()))
}

/// Whether `lend`'s code is asked about at all: a port's, of a kind svrngs ships no terms for, whose code is upstream's.
pub fn askable(lend: &Lend) -> bool {
    let port = matches!(lend.source, Source::Port(_) | Source::Raw(..));
    let shipped = (crate::share::PROGRAMS.iter()).any(|(kind, _)| *kind == lend.kind.as_str());
    tracing::debug!(target: "source", lend = %lend.name, port, shipped, "source: whether a lend's code is asked about: a port's, of a kind svrngs ships no terms for");
    port && !shipped
}

/// An opaque name for what a press shows: `folder` as the one it is (`id`), and the files and groups named; a list
/// changed since has another.
pub fn token(folder: &Path, id: (u64, u64), files: &[&SourcePath], groups: &[&String]) -> String {
    let bytes = serde_json::to_vec(&(folder, id, files, groups)).expect("a list serializes");
    hex::encode(ring::digest::digest(&ring::digest::SHA256, &bytes))
}

/// The yes its lender gave, beside the lend's file: the folder and which one it was, the files in the list they saw, and
/// the groups it was given for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Yes {
    pub folder: PathBuf,
    /// The folder's device and inode at the yes: another folder at its path is refused.
    pub dev: u64,
    pub ino: u64,
    pub files: BTreeSet<SourcePath>,
    /// The groups' ids: one the lend reaches later waits for a yes of its own, as a file added since does.
    pub groups: BTreeSet<String>,
}

/// What an agent's share suggested in place of a yes, which only a person gives: the folder, and when. Owner-only,
/// never served to anyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposed {
    pub folder: PathBuf,
    pub at: i64,
}

impl Yes {
    /// The yes for `groups` to what `walked` shows of `folder`, the folder `id`, device and inode.
    pub fn of(
        folder: PathBuf,
        (dev, ino): (u64, u64),
        walked: &Walked,
        groups: BTreeSet<String>,
    ) -> Self {
        let files = (walked.shown().0.into_iter())
            .map(|f| f.path.clone())
            .collect();
        Self {
            folder,
            dev,
            ino,
            files,
            groups,
        }
    }

    /// The files `walked` shows that this yes doesn't name: added since, each waiting for a yes of its own.
    pub fn waiting<'a>(&self, walked: &'a Walked) -> Vec<&'a SourcePath> {
        let shown = walked.shown().0.into_iter().map(|f| &f.path);
        shown.filter(|p| !self.files.contains(*p)).collect()
    }
}

/// A file as a borrower's list says it: shown, or not and why; `read`, its route, is the borrower's svrngs's to add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: SourcePath,
    pub bytes: u64,
    pub changed: i64,
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub shown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
}

fn yes() -> bool {
    true
}

/// A lend's code as its lender's computer lists it: each file in the yes still reached, and how many wait for a yes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub name: LendName,
    pub read_at: i64,
    pub files: Vec<Entry>,
    pub waiting: usize,
}

/// One file of a lend's code, as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    pub path: SourcePath,
    pub bytes: u64,
    pub changed: i64,
    pub text: String,
}

/// What a borrower sees of `walked` under `yes`: each yes'd file the walk reached; and how many wait for a yes.
pub fn listed(yes: &Yes, walked: &Walked) -> (Vec<Entry>, usize) {
    let (approved, waiting): (Vec<&Found>, Vec<&Found>) =
        (walked.files.iter()).partition(|f| yes.files.contains(&f.path));
    let entries = approved.into_iter().filter_map(|f| {
        let why = match f.held {
            Some(held) => Some(held.why()?),
            None => None,
        };
        Some(Entry {
            path: f.path.clone(),
            bytes: f.bytes,
            changed: f.changed,
            shown: why.is_none(),
            why,
            read: None,
        })
    });
    let entries: Vec<Entry> = entries.collect();
    let waiting = waiting.iter().filter(|f| f.held.is_none()).count();
    tracing::debug!(target: "source", listed = entries.len(), waiting, "source: the yes's files a walk still reaches, and those waiting for a yes");
    (entries, waiting)
}

/// `n` bytes as a person reads a size: 812 bytes, 41 KB, 2.4 MB.
pub fn size(n: u64) -> String {
    match n {
        0..1_000 => format!("{n} bytes"),
        1_000..1_000_000 => format!("{} KB", n.div_ceil(1_000)),
        _ => format!("{:.1} MB", n as f64 / 1e6),
    }
}

/// Everything `walked` holds back, a folder's name ending `/`, each with why, by reason then name.
pub fn held(walked: &Walked) -> Vec<(String, Held)> {
    let held = (walked
        .held
        .iter()
        .map(|(n, dir, h)| (format!("{n}{}", if *dir { "/" } else { "" }), *h)))
    .chain((walked.files.iter()).filter_map(|f| Some((f.path.to_string(), f.held?))));
    let mut held: Vec<(String, Held)> = held.collect();
    held.sort_by_key(|(n, h)| (*h, n.clone()));
    held
}

/// What a lender reads before the question: the top of the folder, at most 12 lines; and what's held back, at most 8.
pub fn told(walked: &Walked, name: &LendName) -> String {
    let (shown, bytes) = walked.shown();
    let mut tops: Vec<(String, usize)> = Vec::new();
    for f in &shown {
        let top = f.path.top();
        match tops.last_mut() {
            Some((t, n)) if t == top => *n += 1,
            _ => tops.push((top.to_string(), 1)),
        }
    }
    let line = |(top, n): &(String, usize)| {
        let folder = shown
            .iter()
            .any(|f| f.path.top() == top && f.path.as_str() != top);
        match () {
            _ if folder => format!(
                "    {:<20} {n} {}",
                format!("{}/", plain(top)),
                if *n == 1 { "file" } else { "files" }
            ),
            _ => format!("    {}", plain(top)),
        }
    };
    let mut lines = vec![format!(
        "  Shown: {} {}, {}",
        shown.len(),
        if shown.len() == 1 { "file" } else { "files" },
        size(bytes)
    )];
    lines.extend(tops.iter().take(12).map(line));
    if tops.len() > 12 {
        lines.push(format!("    and {} more", tops.len() - 12));
    }
    let held = held(walked);
    if !held.is_empty() {
        lines.push("  Held back:".into());
        lines.extend(
            held.iter()
                .take(8)
                .map(|(n, h)| format!("    {:<20} {}", plain(n), h.said())),
        );
    }
    if held.len() > 8 {
        lines.push(format!("    and {} more held back", held.len() - 8));
    }
    lines.push(format!(
        "To see every file shown, open Code beside {name} in your group on your home page."
    ));
    lines.join("\n")
}

/// Every file a yes to `walked` would show, one a line, as its lender lists them before saying yes.
pub fn every(walked: &Walked) -> String {
    let (shown, _) = walked.shown();
    let lines = shown
        .iter()
        .map(|f| format!("    {:<40} {}", plain(f.path.as_str()), size(f.bytes)));
    lines.collect::<Vec<_>>().join("\n")
}

/// `name` as a terminal prints it inert: each control character escaped, so a file's name can't rewrite a line.
pub fn plain(name: &str) -> String {
    let escaped = |c: char| match c.is_control() {
        true => c.escape_default().to_string(),
        false => c.to_string(),
    };
    name.chars().map(escaped).collect()
}

#[cfg(test)]
mod tests;
