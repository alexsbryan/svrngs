// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this computer keeps of its lends' story, so why one stopped opening
//! can be told after the fact with no debug trace kept: each start and its
//! release, each write of a lend's declaration and which way of changing it
//! wrote it, and which svrngs, each lend taken back, each change in what
//! the door decides for a lend of its own, and each change in what a
//! friend's lend answered it. One line of JSON
//! each, with its Unix time, in [`FILE`] in the data directory, read back
//! at `GET /v1/events` ([`router`]). Kept on a best effort: a line that
//! can't be written is said at warn, and never fails the write or the
//! request it tells of.
//!
//! ```text
//!   <data dir>/events.jsonl     the newest, up to MOST bytes
//!   <data dir>/events.1.jsonl   the one before it, which the next takes the place of
//!   <data dir>/events.lock      locked by each writer, never renamed
//! ```

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use axum::extract::{Query, State};
use axum::Json;
use serde::Serialize;

use crate::door::LendRefusal;
use crate::lend::{Hold, LendName};

/// The newest events, and the file before it: the one home of their paths.
pub const FILE: &str = "events.jsonl";
const OLD: &str = "events.1.jsonl";
/// What every writer locks before it opens [`FILE`]: never renamed, so a
/// writer appends to the [`FILE`] at its path, never one made [`OLD`]
/// while it waited, which it would make [`OLD`] again, dropping the old.
const LOCK: &str = "events.lock";

/// How large [`FILE`] grows before it becomes [`OLD`], the one before it
/// dropped: two files of this at most, some thousands of events each.
pub(crate) const MOST: u64 = 1 << 20;

/// What is kept (AGENTS 9).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    /// The node started: which svrngs, and the data directory it holds,
    /// so two running on one computer are told apart.
    Start {
        #[serde(flatten)]
        svrngs: Svrngs,
        dir: String,
    },
    /// A lend's declaration written: by which way of changing it and which
    /// svrngs, a command's own process or the node's, what became of its
    /// approval, and the groups it is lent to after (`null` for one from
    /// before groups).
    LendWritten {
        lend: LendName,
        by: By,
        #[serde(flatten)]
        svrngs: Svrngs,
        approved: Change,
        groups: Option<Vec<String>>,
    },
    /// A lend taken back, its declaration removed: by which way, and which
    /// svrngs.
    LendWithdrawn {
        lend: LendName,
        by: By,
        #[serde(flatten)]
        svrngs: Svrngs,
    },
    /// What the door decides for a lend of this computer's own, as it changes.
    Verdict { lend: LendName, state: Opens },
    /// What a friend's lend, asked by its label, answered this computer, as
    /// it changes: the friend by their name, where a group or borrow link
    /// here names them, and their computer's key; the lend by its name,
    /// where a list or link here said it, and its label.
    Borrowed {
        lender: Option<String>,
        key: String,
        lend: Option<LendName>,
        label: String,
        state: Got,
    },
}

/// Which svrngs did it: its release, as `svrngs version` says it, its
/// process, and the program file it runs from, `null` where that can't be
/// read.
#[derive(Debug, Clone, Serialize)]
pub struct Svrngs {
    pub version: String,
    pub pid: u32,
    pub exe: Option<String>,
}

impl Svrngs {
    /// This process's.
    pub fn here() -> Self {
        let exe = std::env::current_exe().ok();
        Self {
            version: crate::api::build(),
            pid: std::process::id(),
            exe: exe.map(|e| e.display().to_string()),
        }
    }
}

/// Which way of changing a lend wrote its declaration (AGENTS 9): the one
/// argument every write is made with (`lend::changed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum By {
    /// `svrngs share`.
    Share,
    /// Share, on the home page, of a program running here.
    PageShare,
    /// `svrngs approve`.
    Approve,
    /// Keep sharing it, on the home page, or a program's approval.
    PageApprove,
    /// The door, renewing a lend kept to a unit that started again.
    Renewed,
    /// The door, holding a UDP lend where another program was seen.
    Held,
    /// The groups it is lent to, chosen on the home page.
    Groups,
    /// Its limit, set on the home page.
    Limit,
    /// Another of its terms changed on the home page: for programs, its
    /// sends, a key's computers at once, its sign-in, a link stopped.
    Page,
    /// Stop, on the home page, or its API's.
    PageStop,
    /// A key trusted: `svrngs trust`, or a borrow link made.
    Trust,
    /// `svrngs unshare`, of the lend or of some groups or keys.
    Unshare,
    /// A declaration from before groups lent to the groups held, at a start.
    Update,
    /// A test's declaration.
    #[cfg(any(test, feature = "test-support"))]
    Test,
}

/// What became of a lend's approval in a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    Added,
    Kept,
    /// Approved again, to what answers on its port now.
    Changed,
    Dropped,
    Absent,
}

impl Change {
    pub(crate) fn of<T: PartialEq>(had: Option<&T>, now: Option<&T>) -> Self {
        match (had, now) {
            (None, None) => Self::Absent,
            (None, Some(_)) => Self::Added,
            (Some(_), None) => Self::Dropped,
            (Some(a), Some(b)) if a == b => Self::Kept,
            (Some(_), Some(_)) => Self::Changed,
        }
    }
}

/// What the door decides for a lend of its own: carried, held and why, or
/// nothing there to carry to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    Open,
    Held(Hold),
    Away,
}

/// What a friend's lend answered: opened, refused by its door and the
/// kind it said, or its computer not reached. Why its door held it, that
/// computer keeps ([`Event::Verdict`]) and its list says.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Got {
    Opened,
    Refused(LendRefusal),
    Unreached,
}

/// An event as a line holds it: its Unix time, `null` where this
/// computer's clock reads before 1970, never a time made up.
#[derive(Serialize)]
struct Kept<'a> {
    at: Option<i64>,
    #[serde(flatten)]
    event: &'a Event,
}

/// `event` kept in `dir` at this time; [`FILE`] made [`OLD`] first when it
/// would grow past [`MOST`]. Each writer, in any process, holds [`LOCK`]
/// as it opens, measures and writes [`FILE`], so it never writes to, nor
/// measures, a file another made [`OLD`] meanwhile.
pub fn keep(dir: &Path, event: &Event) {
    let at = crate::door::unix_now();
    written(dir, &Kept { at, event });
}

fn written(dir: &Path, kept: &Kept) {
    let event = kept.event;
    let line = serde_json::to_string(kept).expect("an event is plain data") + "\n";
    let opened = |name| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(name))
    };
    let kept = opened(LOCK).and_then(|lock| {
        lock.lock()?;
        let file = opened(FILE)?;
        let full = file.metadata()?.len() + line.len() as u64 > MOST;
        if full {
            std::fs::rename(dir.join(FILE), dir.join(OLD))?;
        }
        tracing::debug!(target: "events", full, ?event, "events: kept, the file before it dropped when this one was full");
        let mut to = if full { opened(FILE)? } else { file };
        to.write_all(line.as_bytes())
    });
    if let Err(e) = kept {
        tracing::warn!(target: "events", dir = %dir.display(), error = %e, ?event, "events: not kept — the file can't be written");
    }
}

/// The last state kept of each lend, read from what is kept as it starts,
/// so a [`Event::Verdict`] or [`Event::Borrowed`] is kept once, as it
/// changes, never for each request; each with the time it became so.
#[derive(Default)]
pub(crate) struct Last(BTreeMap<String, (serde_json::Value, Option<i64>)>);

impl Last {
    pub(crate) fn read(dir: &Path) -> Self {
        let mut last = Self::default();
        for kept in read(dir).0 {
            last.changed(&kept);
        }
        last
    }

    /// Whether `event` changes its lend's last state, which it becomes;
    /// an event with no state changes nothing.
    fn changed(&mut self, event: &serde_json::Value) -> bool {
        let (Some(state), Some(whose)) = (event.get("state"), whose(event)) else {
            return false;
        };
        let changed = self.0.get(&whose).is_none_or(|(had, _)| had != state);
        if changed {
            self.0.insert(whose, (state.clone(), event["at"].as_i64()));
        }
        changed
    }

    /// `event` kept in `dir` when it changes its lend's last state.
    pub(crate) fn keep(&mut self, dir: &Path, event: Event) {
        let kept = Kept {
            at: crate::door::unix_now(),
            event: &event,
        };
        let changed = self.changed(&serde_json::json!(kept));
        tracing::debug!(target: "events", changed, ?event, "events: a lend's state, kept only where it changed");
        if changed {
            written(dir, &kept);
        }
    }

    /// When the door first judged `lend`, its own, held as it is now, by
    /// its last verdict kept: the door judges a lend only as it is listed
    /// or asked, so this can be long after it became so. None while it is
    /// not held, or where no time was kept.
    pub(crate) fn first_judged_held(&self, lend: &LendName) -> Option<i64> {
        let verdict = serde_json::json!({ "event": "verdict", "lend": lend });
        let (state, at) = self.0.get(&whose(&verdict)?)?;
        tracing::debug!(target: "events", %lend, ?state, at, "events: when the door first judged a lend of its own held as it is, by its last verdict");
        state.get("held").and(*at)
    }
}

/// Whose state `event` is: its kind, its lender's key, and its lend, a
/// friend's by its label, which its name may be kept without.
fn whose(event: &serde_json::Value) -> Option<String> {
    let lend = event.get("label").unwrap_or(&event["lend"]).as_str()?;
    Some(format!("{} {} {lend}", event["event"], event["key"]))
}

/// What is kept in `dir`, oldest first, and how many lines could not be
/// read as an event: a file not there holds none.
pub(crate) fn read(dir: &Path) -> (Vec<serde_json::Value>, usize) {
    let (mut kept, mut unread) = (Vec::new(), 0);
    for file in [OLD, FILE] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        for line in text.lines() {
            match serde_json::from_str::<serde_json::Value>(line) {
                Ok(event) if event.is_object() => kept.push(event),
                _ => unread += 1,
            }
        }
    }
    tracing::debug!(target: "events", kept = kept.len(), unread, "events: read back");
    (kept, unread)
}

#[derive(serde::Deserialize)]
struct Asked {
    lend: Option<String>,
}

/// `GET /v1/events[?lend=<name>]`: what is kept, oldest first, of `lend`
/// alone when named, a friend's by its name or label, with every start,
/// which dates the releases that ran;
/// and how many lines could not be read, never left out unsaid. Asked as
/// every route it is merged beside is ([`crate::api::router`]).
async fn events(
    State(dir): State<std::path::PathBuf>,
    Query(asked): Query<Asked>,
) -> Json<serde_json::Value> {
    let (kept, unread) = read(&dir);
    let of = |e: &serde_json::Value| {
        asked
            .lend
            .as_ref()
            .is_none_or(|l| e["lend"] == **l || e["label"] == **l || e["event"] == "start")
    };
    let events: Vec<_> = kept.into_iter().filter(of).collect();
    Json(serde_json::json!({ "events": events, "unread": unread }))
}

pub(crate) fn router(dir: std::path::PathBuf) -> axum::Router {
    axum::Router::new()
        .route("/v1/events", axum::routing::get(events))
        .with_state(dir)
}

#[cfg(test)]
mod tests;
