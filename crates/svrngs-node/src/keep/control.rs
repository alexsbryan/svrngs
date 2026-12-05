// SPDX-License-Identifier: AGPL-3.0-or-later
//! The loop: one owner of what this computer keeps. It holds the intent and
//! the record of what it applied, and nothing else does; each round it
//! observes, plans ([`super::plan`]), writes every file at once and has the
//! manager read them, then hands each program's other effects to a worker
//! of that program's own, so a pull or a slow stop of one never holds up
//! another. A round comes on a new intent, on every outcome, and on a slow
//! tick; an effect that failed is tried again at the next tick or intent,
//! never in a burst. What it is waiting on is always said ([`Report`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use super::os::{read, write_whole, Os};
use super::{plan, record, status, Applied, Effect, Intent, Name, Record, Status};

/// How each program stands, and the last effect of each that failed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub programs: BTreeMap<Name, Status>,
    pub failed: BTreeMap<Name, String>,
    /// Why the OS could not be read at the last round, where it could not.
    pub unread: Option<String>,
}

enum Message {
    Intent(Intent),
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
    /// The loop over `os`, its record of what it applied in `record` (a
    /// folder its own), a round at least every `tick`.
    pub fn start(os: Arc<dyn Os>, record: PathBuf, tick: Duration) -> Result<Control, String> {
        let applied = load(&record)?;
        let (to, inbox) = channel();
        let owner = Owner {
            os,
            record,
            applied,
            intent: Intent::new(),
            busy: BTreeSet::new(),
            failed: BTreeMap::new(),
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

    /// What its people decide this computer runs, whole.
    pub fn intend(&self, intent: Intent) {
        let _ = self.to.send(Message::Intent(intent));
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
    fn run(mut self, inbox: &Receiver<Message>, tick: Duration) {
        loop {
            let round = match inbox.recv_timeout(tick) {
                Err(RecvTimeoutError::Timeout) => {
                    tracing::debug!(target: "keep", busy = self.busy.len(), failed = self.failed.len(), "keep: a tick");
                    self.failed.clear();
                    true
                }
                Err(RecvTimeoutError::Disconnected) | Ok(Message::Stop) => return,
                Ok(Message::Intent(intent)) => {
                    self.intent = intent;
                    self.failed.clear();
                    true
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
            if round && self.round() {
                self.round();
            }
        }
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
            .partition(|e| matches!(e, Effect::Slice | Effect::Reload | Effect::Render { .. }));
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
        let path = self.record.join(format!("{}.json", name.as_str()));
        let saved = match &now {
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
        };
        if let Err(why) = saved {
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
        let programs = match self.os.observe(&self.intent, &self.names()) {
            Ok(observed) => status(&self.intent, &observed, &self.applied),
            Err(_) => BTreeMap::new(),
        };
        Report {
            programs,
            failed: self.failed.clone(),
            unread: self.unread.clone(),
        }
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
