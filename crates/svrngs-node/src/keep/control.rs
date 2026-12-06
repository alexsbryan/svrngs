// SPDX-License-Identifier: AGPL-3.0-or-later
//! The loop: one owner of what this computer keeps. It holds the intent and
//! the record of what it applied, and nothing else does; each round it
//! observes, plans ([`super::plan`]), writes every file at once and has the
//! manager read them, then hands each program's other effects to a worker
//! of that program's own, so a pull or a slow stop of one never holds up
//! another. A round comes on a new intent, on every outcome, and on a slow
//! tick; an effect that failed is tried again at the next tick or intent,
//! never in a burst. What it is waiting on is always said ([`Report`]).
//!
//! The intent is its too: a layer edits one program at a time through it
//! ([`Control::change`]), and the edit is saved ([`super::intent`]) before
//! the loop acts on it, so a program is never run from what was not kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::os::{read, write_whole, Os};
use super::{
    intent, plan, record, status, Applied, Effect, Intent, Name, Observed, Program, Record, Status,
};

/// A layer's edit of one program's intent: what it is to be, given what it
/// is (none for none), or why the edit is refused, the intent left as it was.
pub type Edit = Box<dyn FnOnce(Option<&Program>) -> Result<Option<Program>, String> + Send>;

/// How each program stands, and the last effect of each that failed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// What its people decided, as the loop holds it now.
    pub intent: Intent,
    pub programs: BTreeMap<Name, Status>,
    pub failed: BTreeMap<Name, String>,
    /// Why the OS could not be read at the last round, where it could not.
    pub unread: Option<String>,
    /// What the OS says now, where it could be read.
    pub observed: Option<Observed>,
    /// Programs with effects still to do, or being done: a layer waits for
    /// one to leave this before it says what became of it.
    pub changing: BTreeSet<Name>,
    /// What the loop last did to each program.
    pub applied: BTreeMap<Name, Applied>,
}

enum Message {
    Change {
        name: Name,
        edit: Edit,
        reply: Sender<Result<(), String>>,
    },
    Done {
        name: Name,
        effect: Box<Effect>,
        outcome: Result<(), String>,
    },
    Finished(Name),
    Report(Sender<Report>),
    Stop,
}

/// The running loop; dropped, it stops, and what it started runs on.
pub struct Control {
    to: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl Control {
    /// The loop over `os`, in `dir`, a folder its own: the intent saved
    /// there in `intent`, its record of what it applied in `applied`; a
    /// round at least every `tick`. A program whose intent could not be
    /// read is held as it stands, said failed, and never removed.
    pub fn start(os: Arc<dyn Os>, dir: &Path, tick: Duration) -> Result<Control, String> {
        let record = dir.join("applied");
        let mut applied = load(&record)?;
        let (intent, unread) = intent::load(&dir.join("intent"))?;
        applied.retain(|name, _| !unread.contains_key(name));
        let held: BTreeMap<Name, String> = unread
            .into_iter()
            .map(|(name, why)| (name, format!("its intent could not be read: {why}")))
            .collect();
        let (to, inbox) = channel();
        let owner = Owner {
            os,
            record,
            wants: dir.join("intent"),
            applied,
            intent,
            failed: held.clone(),
            held,
            busy: BTreeSet::new(),
            unread: None,
            to: to.clone(),
        };
        let thread = std::thread::Builder::new()
            .name("keep".into())
            .spawn(move || owner.run(&inbox, tick))
            .map_err(|e| format!("start the keep loop: {e}"))?;
        Ok(Control {
            to,
            thread: Some(thread),
        })
    }

    /// `name`'s intent edited by `edit`, saved, and acted on; or why not,
    /// the intent as it was.
    pub fn change(&self, name: &Name, edit: Edit) -> Result<(), String> {
        let stopped = || "svrngs's keep loop has stopped".to_string();
        let (reply, answer) = channel();
        let name = name.clone();
        let sent = self.to.send(Message::Change { name, edit, reply });
        sent.map_err(|_| stopped())?;
        answer.recv().map_err(|_| stopped())?
    }

    /// How each program stands now.
    pub fn report(&self) -> Option<Report> {
        let (reply, answer) = channel();
        self.to.send(Message::Report(reply)).ok()?;
        answer.recv().ok()
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        let _ = self.to.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Owner {
    os: Arc<dyn Os>,
    record: PathBuf,
    /// Where the intent is saved, a file a program.
    wants: PathBuf,
    /// Programs whose intent could not be read at start: failed, and left
    /// as they stand, until a layer gives them one again.
    held: BTreeMap<Name, String>,
    applied: BTreeMap<Name, Applied>,
    intent: Intent,
    /// Programs whose worker is still doing their effects.
    busy: BTreeSet<Name>,
    /// Programs whose last effect failed: left until the next tick or intent.
    failed: BTreeMap<Name, String>,
    unread: Option<String>,
    to: Sender<Message>,
}

impl Owner {
    #[expect(
        clippy::disallowed_methods,
        reason = "the controller's loop is its edge, its tick kept by the clock"
    )]
    fn run(mut self, inbox: &Receiver<Message>, tick: Duration) {
        // The tick is kept by the clock, not by a quiet inbox: a layer that
        // asks for a report more often than the tick (custody, every 2 s)
        // would otherwise hold off every tick, and an effect that failed
        // would never be tried again (G-STOP-03's first runs on the node:
        // a Render refused once, then never tried again once it could be).
        let mut next = Instant::now() + tick;
        // What a start finds is brought to its intent at once, before any
        // report is answered: an update from a release whose Keeper ran a
        // program, with no slice written, left it said waiting for the
        // slice until the first tick (K-UP-01, from v1.18.0).
        if self.round() {
            self.round();
        }
        loop {
            let message = inbox.recv_timeout(next.saturating_duration_since(Instant::now()));
            let ticked = Instant::now() >= next;
            if ticked {
                next = Instant::now() + tick;
                tracing::debug!(target: "keep", busy = self.busy.len(), failed = self.failed.len(), "keep: a tick");
                self.failed.clone_from(&self.held);
            }
            let asked = match message {
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) | Ok(Message::Stop) => return,
                Ok(Message::Change { name, edit, reply }) => {
                    let changed = self.change(&name, edit);
                    let round = changed.is_ok();
                    let _ = reply.send(changed);
                    if round {
                        self.failed.clone_from(&self.held);
                    }
                    round
                }
                // A worker's outcomes are recorded as they come, and its
                // program planned again once it is done.
                Ok(Message::Done {
                    name,
                    effect,
                    outcome,
                }) => {
                    self.outcome(&name, &effect, outcome);
                    false
                }
                Ok(Message::Finished(name)) => self.busy.remove(&name),
                Ok(Message::Report(reply)) => {
                    let _ = reply.send(self.report());
                    false
                }
            };
            // What a round wrote and had read changes what the next one
            // sees (a slice weighed lets its programs start): planned once
            // more, then left to the next message, so a write the OS never
            // reads back is not tried in a burst.
            if (ticked || asked) && self.round() {
                self.round();
            }
        }
    }

    /// `name`'s intent edited and saved, or why not.
    fn change(&mut self, name: &Name, edit: Edit) -> Result<(), String> {
        let now = edit(self.intent.get(name))?;
        match &now {
            Some(program) => intent::save(&self.wants, name, program)?,
            None => intent::forget(&self.wants, name)?,
        }
        tracing::debug!(target: "keep", name = name.as_str(), kept = now.is_some(), "keep: an intent changed and saved");
        self.held.remove(name);
        match now {
            Some(program) => self.intent.insert(name.clone(), program),
            None => self.intent.remove(name),
        };
        Ok(())
    }

    fn names(&self) -> BTreeSet<Name> {
        self.intent
            .keys()
            .chain(self.applied.keys())
            .cloned()
            .collect()
    }

    /// One round; whether it wrote a file or had the manager read them.
    fn round(&mut self) -> bool {
        let observed = match self.os.observe(&self.intent, &self.names()) {
            Ok(observed) => observed,
            Err(why) => {
                tracing::warn!(target: "keep", %why, "keep: the OS could not be read; nothing done until it can");
                self.unread = Some(why);
                return false;
            }
        };
        self.unread = None;
        let effects = plan(&self.intent, &observed, &self.applied);
        tracing::debug!(target: "keep", effects = effects.len(), busy = ?self.busy, "keep: a round");
        let left = |name: &Name| self.busy.contains(name) || self.failed.contains_key(name);
        let (now, later): (Vec<_>, Vec<_>) = effects
            .into_iter()
            .filter(|e| e.name().is_none_or(|name| !left(name)))
            .partition(|e| {
                matches!(
                    e,
                    Effect::Slice | Effect::Unslice | Effect::Reload | Effect::Render { .. }
                )
            });
        // Files first, then one reload: the workers start what was read.
        let wrote = !now.is_empty();
        for effect in now {
            let outcome = self.os.apply(&effect);
            let name = effect.name().cloned();
            match name {
                Some(name) => self.outcome(&name, &effect, outcome),
                None => {
                    if let Err(why) = outcome {
                        tracing::warn!(target: "keep", ?effect, %why, "keep: failed, for every program");
                    }
                }
            }
        }
        let mut each: BTreeMap<Name, Vec<Effect>> = BTreeMap::new();
        for effect in later {
            let name = effect
                .name()
                .cloned()
                .expect("only a program's effects are left");
            each.entry(name).or_default().push(effect);
        }
        for (name, effects) in each
            .into_iter()
            .filter(|(name, _)| !self.failed.contains_key(name))
        {
            self.busy.insert(name.clone());
            let (os, to) = (self.os.clone(), self.to.clone());
            let worker = std::thread::Builder::new().name(format!("keep {}", name.as_str()));
            let spawned = worker.spawn(move || {
                for effect in effects {
                    let outcome = os.apply(&effect);
                    let failed = outcome.is_err();
                    let _ = to.send(Message::Done {
                        name: name.clone(),
                        effect: Box::new(effect),
                        outcome,
                    });
                    if failed {
                        break;
                    }
                }
                let _ = to.send(Message::Finished(name));
            });
            if let Err(e) = spawned {
                tracing::warn!(target: "keep", error = %e, "keep: a program's worker could not start");
            }
        }
        wrote
    }

    /// What `effect` did to `name`, recorded.
    fn outcome(&mut self, name: &Name, effect: &Effect, outcome: Result<(), String>) {
        if let Err(why) = outcome {
            tracing::warn!(target: "keep", name = name.as_str(), ?effect, %why, "keep: failed; tried again at the next tick or intent");
            self.failed.insert(name.clone(), why);
            return;
        }
        self.failed.remove(name);
        let now = match record(self.applied.get(name), effect) {
            Record::Same => return,
            Record::Now(applied) => Some(applied),
            Record::Gone => None,
        };
        if let Err(why) = saved(&self.record, name, now.as_ref()) {
            // Kept in memory still: the next start reads the file, and
            // plans again from what the OS says then.
            tracing::warn!(target: "keep", name = name.as_str(), %why, "keep: its record could not be saved");
        }
        tracing::debug!(target: "keep", name = name.as_str(), ?now, "keep: recorded");
        match now {
            Some(applied) => self.applied.insert(name.clone(), applied),
            None => self.applied.remove(name),
        };
    }

    fn report(&self) -> Report {
        let observed = self.os.observe(&self.intent, &self.names()).ok();
        let (programs, mut changing) = match &observed {
            Some(observed) => {
                let effects = plan(&self.intent, observed, &self.applied);
                let named = effects.iter().filter_map(Effect::name).cloned().collect();
                (status(&self.intent, observed, &self.applied), named)
            }
            None => (BTreeMap::new(), BTreeSet::new()),
        };
        // What failed waits for the next tick: not changing until then.
        changing.retain(|name| !self.failed.contains_key(name));
        changing.extend(self.busy.iter().cloned());
        Report {
            intent: self.intent.clone(),
            programs,
            failed: self.failed.clone(),
            unread: self.unread.clone(),
            observed,
            changing,
            applied: self.applied.clone(),
        }
    }
}

/// `name`'s record in `folder` saved as `now`, or gone for none.
pub(super) fn saved(folder: &Path, name: &Name, now: Option<&Applied>) -> Result<(), String> {
    let path = folder.join(format!("{}.json", name.as_str()));
    match now {
        Some(applied) => write_whole(
            &path,
            &serde_json::to_string(applied).expect("a record is JSON"),
        ),
        None => std::fs::remove_file(&path)
            .or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            })
            .map_err(|e| format!("remove {}: {e}", path.display())),
    }
}

/// The record in `folder`: a file a program, named for it.
fn load(folder: &Path) -> Result<BTreeMap<Name, Applied>, String> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(format!("read {}: {e}", folder.display())),
    };
    let mut applied = BTreeMap::new();
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", folder.display()))?
            .path();
        let Some(stem) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        let Ok(name) = Name::new(stem) else { continue };
        let Some(text) = read(&path)? else { continue };
        match serde_json::from_str(&text) {
            Ok(was) => {
                applied.insert(name, was);
            }
            // An unreadable record is no record: the file it names is then
            // not this controller's, and is left as it is.
            Err(e) => {
                tracing::warn!(target: "keep", path = %path.display(), error = %e, "keep: a record could not be read")
            }
        }
    }
    Ok(applied)
}

#[cfg(test)]
#[path = "control/tests.rs"]
mod tests;
