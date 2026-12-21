// SPDX-License-Identifier: AGPL-3.0-or-later
//! A folder synced both ways (sy-1; PLAN §2): each change names path, bytes by hash and base; every live head is
//! placed, so no edit is lost.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::convert::Infallible;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::{Admission, ContentHash, Person};

/// A path under a synced folder (syp-4 c): named parts only, nothing that climbs or another system reads as a
/// separator. Made only by [`Self::parse`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SyncPath(String);

/// Why some text is not a [`SyncPath`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotASyncPath {
    #[error("a path under a folder cannot be empty")]
    Empty,
    #[error("`{0}` is not under the folder: it has an empty part, a root or a doubled `/`")]
    EmptyPart(String),
    #[error("`{0}` is not under the folder: it has a `.` or `..` part")]
    Climbs(String),
    #[error("`{0}` is not under the folder: it holds a `\\` or a NUL")]
    Separator(String),
    #[error("`{0}` is not under the folder: it starts with a drive")]
    Prefix(String),
}

impl SyncPath {
    /// A path under a folder from `raw`, or why it is not one.
    pub fn parse(raw: &str) -> Result<Self, NotASyncPath> {
        let parts: Vec<&str> = raw.split('/').collect();
        let drive = |p: &str| matches!(p.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic());
        let why = match () {
            _ if raw.is_empty() => NotASyncPath::Empty,
            _ if parts.contains(&"") => NotASyncPath::EmptyPart(raw.into()),
            _ if parts.iter().any(|p| matches!(*p, "." | "..")) => NotASyncPath::Climbs(raw.into()),
            _ if raw.contains(['\\', '\0']) => NotASyncPath::Separator(raw.into()),
            _ if drive(parts[0]) => NotASyncPath::Prefix(raw.into()),
            _ => return Ok(Self(raw.into())),
        };
        tracing::debug!(target: "rail:folder", raw, %why, "synced: not a path under the folder");
        Err(why)
    }

    /// Whether its first part reads as `apps` where case is ignored, yet is not `apps`: never written, and in an older
    /// line counted, never placed.
    pub fn apps_by_case(&self) -> bool {
        let first = self.0.split('/').next().unwrap_or_default();
        first != "apps" && folded(first) == "apps"
    }

    /// Whether no copy sends, takes or deletes this path: a line of `never_synced.txt` at any depth, ignoring case.
    pub fn never_synced(&self) -> bool {
        let lines = NEVER_SYNCED.lines().map(str::trim);
        let mut lines = lines.filter(|l| !l.is_empty() && !l.starts_with('#'));
        // At any depth, so a vault kept in a subfolder of a shared folder is covered too.
        let at = format!("/{}/", self.0.to_lowercase());
        let line =
            lines.find(|l| at.contains(&format!("/{}/", l.trim_end_matches('/').to_lowercase())));
        if let Some(line) = line {
            tracing::debug!(target: "rail:folder", path = self.0.as_str(), line, "synced: never synced — under a line of the shipped list");
        }
        line.is_some()
    }
}
crate::text_newtype!(SyncPath);

/// `name` as a disk that ignores case compares it: each char upper- then lower-cased (`ſ` is `s`), HFS+'s ignored
/// marks dropped.
pub fn folded(name: &str) -> String {
    let kept = |c: &char| !matches!(c, '\u{200C}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{206A}'..='\u{206F}' | '\u{FEFF}');
    let upper = name.chars().filter(kept).flat_map(char::to_uppercase);
    upper.flat_map(char::to_lowercase).collect()
}

/// Paths an app runs as code from a folder, so a member could plant it in everyone's (canon can-fa9142f80bf9).
const NEVER_SYNCED: &str = include_str!("never_synced.txt");

impl TryFrom<String> for SyncPath {
    type Error = NotASyncPath;
    fn try_from(raw: String) -> Result<Self, NotASyncPath> {
        Self::parse(&raw)
    }
}

/// One change in the record: whose, which act, which path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    pub seq: u64,
    pub path: SyncPath,
}

/// One file's change, as its writer saw it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub path: SyncPath,
    /// Its bytes now, by hash and size; none is its delete.
    pub now: Option<(ContentHash, u64)>,
    /// The entry it replaces; none for a path its writer held nothing at.
    pub base: Option<Entry>,
}

/// A file where the record places it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub folder: String,
    /// Where it sits under the folder: its entry's path, or beside it.
    pub path: SyncPath,
    pub hash: ContentHash,
    pub size: u64,
    pub entry: Entry,
    /// Beside its entry's path, named as a conflict.
    pub beside: bool,
}

/// This computer's changes to its folder `folder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncFolder {
    pub folder: String,
    pub changes: Vec<Change>,
}

/// What a line adds to its act, its id, time, actor, seq, parent and signature, under 600 bytes, with room to spare.
const LINE_ROOM: usize = 4 * 1024;

impl Command for SyncFolder {
    type Refusal = Infallible;

    /// The changes as acts in their order, each line within [`crate::LINE_MOST`]: one of 50,000 files was 10.44 MiB.
    fn decide(&self, _before: &Admission) -> Result<Vec<crate::RailAct>, Infallible> {
        let act = |changes| crate::RailAct::Synced {
            folder: self.folder.clone(),
            changes,
        };
        let empty = serde_json::to_vec(&act(Vec::new())).map_or(0, |b| b.len());
        let (most, mut acts, mut part, mut bytes) =
            (crate::LINE_MOST - LINE_ROOM, vec![], vec![], empty);
        for c in &self.changes {
            // A change that cannot be priced is charged a whole line, so it goes alone and the commit judges it.
            let n = serde_json::to_vec(c).map_or(most, |b| b.len() + 1);
            if !part.is_empty() && bytes + n > most {
                acts.push(act(core::mem::take(&mut part)));
                bytes = empty;
            }
            bytes += n;
            part.push(c.clone());
        }
        acts.push(act(part));
        tracing::debug!(target: "rail:folder", changes = self.changes.len(), acts = acts.len(), "synced: a folder's changes as acts in order, each line within an exchange's budget");
        Ok(acts)
    }
}

/// An app's files by path, as one version of it holds them.
pub type Files = BTreeMap<SyncPath, ContentHash>;

/// What runs of each app a group carries (canon-pin; DESIGN §3), each by
/// its kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Runs {
    /// As it was brought: each path under `apps/<kind>/` as the record
    /// first placed it, so a member's later change runs as nobody until
    /// they say yes to it.
    pub brought: BTreeMap<String, Files>,
    /// Each person's last yes, by kind and first key (never name, which two may share); signed on their own device,
    /// naming only files a folder act placed.
    pub said: BTreeMap<(String, String), Files>,
    /// Who last changed its files, by first key and by name for display,
    /// and when (Unix seconds).
    pub changed: BTreeMap<String, (String, Person, i64)>,
    /// Who first placed its files, so brought it, as [`Self::changed`]
    /// says who last changed them.
    pub brought_by: BTreeMap<String, (String, Person, i64)>,
}

impl Runs {
    /// The files of the app `kind` that run as the person whose first key
    /// is `first`: those they last said yes to, else those it was brought
    /// with.
    pub fn of(&self, kind: &str, first: &str) -> Option<&Files> {
        let said = self.said.get(&(kind.into(), first.into()));
        tracing::debug!(target: "rail:folder", kind, first, said = said.is_some(), "synced: what runs as the person, by their first key, their yes, else as it was brought");
        said.or_else(|| self.brought.get(kind))
    }

    /// A person's yes to the app `kind` at `files`, or none: at least one file, each under `apps/<kind>/`. A page signs
    /// no other yes.
    pub fn yes(kind: &str, files: Files) -> Option<crate::RailAct> {
        let under = format!("apps/{kind}/");
        let ok = !files.is_empty() && files.keys().all(|p| p.as_str().starts_with(&under));
        tracing::debug!(target: "rail:folder", kind, files = files.len(), ok, "synced: a yes names only files under its app, or is no act");
        let app = String::from(kind);
        ok.then_some(crate::RailAct::Runs { app, files })
    }
}

/// Where one head sorts among an entry's: its act's time and id, and its place in the act.
type Tie = (i64, crate::OpId, usize);

/// Every change held, kept by entry rather than by admission's order, so a change folds in wherever it sorts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Written {
    replaced: BTreeSet<Entry>,
    /// Each head by its entry, then by its act's time and id and its place in the act: admission's order of a tie.
    heads: BTreeMap<Entry, BTreeMap<Tie, (Placed, Person)>>,
    put: BTreeSet<(SyncPath, ContentHash)>,
    /// Each person's own yes naming bytes no folder act placed, by kind and first key, in admission's order.
    pending: Vec<(String, String, Files)>,
    runs: Runs,
}

/// An act with its signer's first key and person, and its id.
pub(crate) type Act<'a> = (
    &'a str,
    &'a Person,
    &'a crate::OpId,
    &'a crate::Op<crate::SignedOp>,
);

/// The acts in admission's order.
pub(crate) fn written<'a>(acts: impl Iterator<Item = Act<'a>>) -> Written {
    let mut out = Written::default();
    let mut yeses = Vec::new();
    for act in acts {
        yeses.extend(own_yes(act));
        out.place(act);
    }
    for (app, first, files) in yeses {
        out.say(app, first, files);
    }
    out
}

/// `op`'s yes by kind and first key: its person's own devices' alone, as Eudoxia counts no line signed for another.
fn own_yes((first, _, _, op): Act<'_>) -> Option<(String, String, Files)> {
    let crate::RailAct::Runs { app, files } = &op.kind.act else {
        return None;
    };
    Some((app.clone(), String::from(first), files.clone()))
}

impl Written {
    /// A folder act's changes: each base replaced, each placement a head unless replaced, its bytes put, and a file
    /// under `apps/<kind>/` brought and changed.
    fn place(&mut self, (first, person, id, op): Act<'_>) {
        let (key, seq, act) = (op.actor.as_str(), op.kind.seq, &op.kind.act);
        let crate::RailAct::Synced { folder, changes } = act else {
            return;
        };
        for (index, c) in changes.iter().enumerate() {
            if let Some(base) = &c.base {
                self.heads.remove(base);
                self.replaced.insert(base.clone());
            }
            if c.path.apps_by_case() {
                tracing::debug!(target: "rail:folder", path = %c.path, "synced: counted, never placed nor an app — its first part reads as `apps` where case is ignored");
                continue;
            }
            let Some((hash, size)) = c.now else {
                continue;
            };
            let path = c.path.clone();
            self.put.insert((path.clone(), hash));
            if let Some(kind) = app_kind(&path) {
                let brought = self.runs.brought.entry(kind.into()).or_default();
                brought.entry(path.clone()).or_insert(hash);
                let by = (String::from(first), person.clone(), op.ts_unix);
                let runs = &mut self.runs;
                runs.brought_by.entry(kind.into()).or_insert(by.clone());
                runs.changed.insert(kind.into(), by);
            }
            let entry = Entry {
                key: key.into(),
                seq,
                path,
            };
            if self.replaced.contains(&entry) {
                continue;
            }
            let placed = Placed {
                folder: folder.clone(),
                path: entry.path.clone(),
                hash,
                size,
                entry: entry.clone(),
                beside: false,
            };
            let at = (op.ts_unix, id.clone(), index);
            let heads = self.heads.entry(entry).or_default();
            heads.insert(at, (placed, person.clone()));
        }
    }

    /// A person's own yes: what runs as them if it names only bytes a folder act placed at their paths (shortfall 8),
    /// else held until it does.
    fn say(&mut self, app: String, first: String, files: Files) {
        let put = |(p, h): (&SyncPath, &ContentHash)| self.put.contains(&(p.clone(), *h));
        let placed = files.iter().all(put);
        tracing::debug!(target: "rail:folder", app, first, placed, "synced: a yes counts only naming bytes a folder act placed at their paths");
        match placed {
            true => drop(self.runs.said.insert((app, first), files)),
            false => self.pending.push((app, first, files)),
        }
    }

    /// `op` folded in as [`written`] would; false, changing nothing, if its place decides what runs and it is not `last`.
    pub(crate) fn extend(&mut self, act: Act<'_>, last: bool) -> bool {
        let (_, _, id, op) = act;
        match &op.kind.act {
            crate::RailAct::Runs { .. } if !last => {
                tracing::debug!(target: "rail:folder", %id, "synced: a yes that sorts before an act held is folded whole, as the last yes counts");
                false
            }
            crate::RailAct::Synced { changes, .. } => {
                let put = changes.iter().filter(|c| !c.path.apps_by_case());
                let mut put = put.filter_map(|c| Some((&c.path, c.now?.0)));
                let waits = |(path, hash): (&SyncPath, ContentHash)| {
                    let named =
                        |(_, _, files): &(String, String, Files)| files.get(path) == Some(&hash);
                    app_kind(path).is_some() && !last || self.pending.iter().any(named)
                };
                let whole = put.any(waits);
                tracing::debug!(target: "rail:folder", %id, whole, "synced: a change under apps/ that sorts before an act held, or bytes a held yes waits on, folds whole");
                if !whole {
                    self.place(act);
                }
                !whole
            }
            _ => {
                if let Some((app, first, files)) = own_yes(act) {
                    self.say(app, first, files);
                }
                true
            }
        }
    }
}

/// The kind of app a path under `apps/<kind>/` is a file of.
fn app_kind(path: &SyncPath) -> Option<&str> {
    match path.as_str().split('/').collect::<Vec<_>>()[..] {
        ["apps", kind, _, ..] => Some(kind),
        _ => None,
    }
}

/// `dir/notes.txt` by Ben becomes `dir/notes (conflict Ben).txt`; a `/` or `\` in the name becomes `∕`, so a person
/// cannot name a directory.
fn beside(path: &SyncPath, person: &Person) -> SyncPath {
    let person = person.as_str().replace(['/', '\\'], "∕");
    // Split after the last `/`, so `dir` keeps it and is empty at the top.
    let (dir, file) = path.0.split_at(path.0.rfind('/').map_or(0, |at| at + 1));
    SyncPath(match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{dir}{stem} (conflict {person}).{ext}"),
        _ => format!("{dir}{file} (conflict {person})"),
    })
}

impl Admission {
    /// What runs of each app the group carries ([`Runs`]).
    pub fn runs(&self) -> &Runs {
        &self.synced.runs
    }

    /// Keys with a line not judged yet for want of a line this copy lacks, as a cut ahead of its writer's lines: no
    /// change that counts.
    pub fn awaiting(&self) -> BTreeSet<String> {
        use crate::{
            authority::SourceFailure as Why,
            RailGap::{NotAMember, Removed},
        };
        let unheld = |id| {
            matches!(
                self.membership().uncounted.get(id),
                Some(Why::Missing { .. })
            )
        };
        let keys = self.gaps().iter().filter_map(|g| match g {
            Removed { id, actor } | NotAMember { id, actor } if unheld(id) => Some(actor.clone()),
            _ => None,
        });
        let keys: BTreeSet<String> = keys.collect();
        tracing::debug!(target: "rail:folder", ?keys, "synced: keys whose lines wait on lines not held here");
        keys
    }

    /// Every synced file where the record places it: each path's live heads, the first at its path, others beside it;
    /// all-delete heads are absent.
    pub fn layout(&self) -> Vec<Placed> {
        let Written {
            replaced, heads, ..
        } = &self.synced;
        let mut heads: Vec<&(Placed, Person)> = heads.values().flat_map(|at| at.values()).collect();
        heads.sort_by_key(|(p, _)| (&p.folder, &p.entry.path, &p.entry));
        let mut out: Vec<Placed> = Vec::new();
        for (p, person) in heads {
            let mut p = p.clone();
            p.beside = out
                .last()
                .is_some_and(|l| l.folder == p.folder && l.entry.path == p.entry.path);
            if p.beside {
                p.path = beside(&p.path, person);
            }
            out.push(p);
        }
        tracing::debug!(target: "rail:folder", replaced = replaced.len(), placed = out.len(),
            conflicts = out.iter().filter(|p| p.beside).count(), "synced: each path's heads placed, a second beside as a conflict");
        out
    }
}

#[cfg(test)]
#[path = "synced_tests.rs"]
mod tests;
