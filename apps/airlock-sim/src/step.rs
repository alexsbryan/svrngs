// SPDX-License-Identifier: AGPL-3.0-or-later
//! P's step controller: work steps registered for good before any vote, the funds held for each, and one way to P.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use ed25519_dalek::{Signature, Signer, SigningKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::device::{Device, Told};

/// The owner's physical ceiling on P, in °C: a step registered past it never runs, whatever was approved.
pub const CEILING: i64 = 260;

/// One registered work step: its number (never given again), its order and the order's revision, and the one action it
/// takes on P.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub step: u32,
    pub order: String,
    pub revision: u32,
    pub celsius: i64,
}

impl Work {
    /// The SHA-256 of its bytes as registered: a line whose bytes changed since no longer has it.
    fn digest(&self) -> String {
        hex(Sha256::digest(serde_json::to_vec(self).expect("a work serializes")))
    }
}

/// Whether `path` is this controller's alone: owned by the user it runs as, open to no one else (on Unix; README.md).
#[cfg(unix)]
fn own(meta: &std::fs::Metadata, path: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let (me, mode) = (rustix::process::geteuid().as_raw(), meta.mode() & 0o777);
    if meta.file_type().is_symlink() || meta.uid() != me || mode & 0o077 != 0 {
        return Err(format!(
            "{} is not this controller's alone (owner {}, mode {mode:o}): it must be owned by user {me} and open to no \
             one else, so nothing else can write its journal; chmod go= it, or start with a new folder",
            path.display(),
            meta.uid()
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn own(_: &std::fs::Metadata, _: &Path) -> Result<(), String> {
    Ok(())
}

/// The 32 bytes kept in hex as `name` in `state`, drawn from `fresh` and made 0600 on first start; one there is held to
/// [`own`] first.
pub fn kept(state: &Path, name: &str, fresh: fn() -> [u8; 32]) -> Result<String, String> {
    let path = state.join(name);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    match File::open(&path) {
        Ok(file) => {
            own(&file.metadata().map_err(said)?, &path)?;
            Ok(std::fs::read_to_string(&path).map_err(said)?.trim().to_string())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let bytes = fresh();
            let mut making = OpenOptions::new();
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut making, 0o600);
            let mut file = making.write(true).create_new(true).open(&path).map_err(said)?;
            (writeln!(file, "{}", hex(bytes)).and_then(|()| file.sync_all())).map_err(said)?;
            Ok(hex(bytes))
        }
        Err(e) => Err(said(e)),
    }
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let byte = |i: usize| u8::from_str_radix(text.get(i..i + 2)?, 16).ok();
    text.len()
        .is_multiple_of(2)
        .then(|| (0..text.len()).step_by(2).map(byte).collect())?
}

fn hex(digest: impl AsRef<[u8]>) -> String {
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The head after `text`: SHA-256 of the head before and the line, so a head names the whole journal up to it.
fn chained(head: &str, text: &str) -> String {
    hex(Sha256::new().chain_update(head).chain_update(text).finalize())
}

/// A claim's use: its parent, step, hold and who asked, digested, so a use changed after it was written is told apart.
fn used(parent: &str, step: u32, units: u64, request: &Option<String>, approval: &Option<String>) -> String {
    hex(Sha256::digest(
        serde_json::to_vec(&(parent, step, units, request, approval)).expect("a use serializes"),
    ))
}

/// What P is told for `work`: the work itself, so a queue holding other work runs nothing.
pub fn told(work: &Work) -> Told {
    Told::Run(work.clone())
}

/// One journal line, synced before its effect is answered. A cancel or claim names the head it was judged at: the first
/// appended wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "line", rename_all = "snake_case")]
enum Line {
    Fund {
        units: u64,
    },
    Register {
        work: Work,
        digest: String,
    },
    Reserve {
        step: u32,
        units: u64,
    },
    Cancel {
        step: u32,
        released: u64,
        parent: String,
    },
    /// The order ended by its claim, its `units` still held until P's outcome.
    Claim {
        step: u32,
        units: u64,
        request: Option<String>,
        approval: Option<String>,
        parent: String,
        digest: String,
    },
    /// P ran nothing for a claim: the claim given back, its hold kept.
    Unclaim {
        step: u32,
        why: String,
    },
    Done {
        step: u32,
        effect: u64,
        ran: Work,
        spent: u64,
        approval: Option<String>,
    },
}

/// Where a registered step stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Held {
    Registered,
    Reserved(u64),
    Cancelled,
    /// Claimed to run, its funds still held, its outcome not yet written.
    Claimed(u64),
    Done {
        effect: u64,
        ran: Work,
    },
    /// Its registered bytes changed, or it was registered twice: it never runs.
    Changed(&'static str),
}

/// Who asked: the request's own ID and the approval the door says it was let in on, kept beside the claim.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    pub request: Option<String>,
    pub approval: Option<String>,
}

/// What a request to run a step came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// It ran, as `effect`; `again` when this answers a step that had already run.
    Effect { effect: u64, ran: Work, again: bool },
    /// The step can't run: unknown, changed, cancelled, unfunded, past the ceiling, or P's queue holds other work.
    Refused(String),
    /// P's own safety stop: no fresh reading, or one at its cutoff. Nothing claimed; its hold kept.
    Stopped(String),
    /// Claimed before, and P has no record of running it: never run again, its hold kept until reconciled.
    Uncertain(String),
}

/// P's registered steps and its funds, as its journal says: its sole owner, holding the journal's lock while open.
pub struct Steps {
    journal: File,
    /// The controller's own key, kept in its folder: every journal line is signed by it, so no other writer adds one.
    key: SigningKey,
    /// The journal's head and its length in bytes, as this owner read and wrote it.
    head: String,
    len: u64,
    /// Why a write failed or the journal changed under it: nothing more is claimed or released until a person looks.
    broken: Option<String>,
    book: Book,
}

/// What the journal's lines add up to: the funds, what is spent, and where each registered step stands.
#[derive(Debug, Clone, Default)]
struct Book {
    fund: Option<u64>,
    spent: u64,
    highest: u32,
    effects: u64,
    steps: BTreeMap<u32, (Work, Held)>,
}

impl Steps {
    /// The journal in `state`, made 0700 with a key from `fresh` if new: locked, then read whole; a bad line stops it here.
    pub fn open(state: &Path, fresh: fn() -> [u8; 32]) -> Result<Steps, String> {
        let mut folder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        (folder.recursive(true).create(state)).map_err(|e| format!("{}: {e}", state.display()))?;
        own(&std::fs::symlink_metadata(state).map_err(|e| e.to_string())?, state)?;
        let key = unhex(&kept(state, "key", fresh)?).and_then(|k| <[u8; 32]>::try_from(k).ok());
        let key = SigningKey::from_bytes(&key.ok_or("its key is not 32 bytes in hex")?);
        let path = state.join("journal.jsonl");
        let mut opening = OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opening, 0o600);
        let journal = (opening.create(true).append(true).open(&path)).map_err(|e| e.to_string())?;
        own(&journal.metadata().map_err(|e| e.to_string())?, &path)?;
        // Exclusive before replay: a second owner, in this process or another, never reads it to write after.
        (journal.try_lock()).map_err(|e| format!("the journal has another owner, one at a time: {e}"))?;
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut steps = Steps {
            journal,
            key,
            head: String::new(),
            len: text.len() as u64,
            broken: None,
            book: Book::default(),
        };
        for (n, said) in text.lines().enumerate() {
            let at = |e: String| format!("journal line {}: {e}", n + 1);
            let line = steps.verified(said).map_err(at)?;
            let line = serde_json::from_str(line).map_err(|e| at(e.to_string()))?;
            steps.admit(&line).and_then(|()| steps.book.apply(line)).map_err(at)?;
            steps.head = chained(&steps.head, said);
        }
        Ok(steps)
    }

    /// `said`'s line, if this controller's key signed it at the journal's head: else another writer's, never taken.
    fn verified<'a>(&self, said: &'a str) -> Result<&'a str, String> {
        let foreign = "not written by this controller: its signature is not this controller's at that place. It takes no \
                       work until a person looks; every hold stands as written";
        let (signature, line) = said.split_once(' ').ok_or(foreign)?;
        let signature = unhex(signature)
            .and_then(|s| <[u8; 64]>::try_from(s).ok())
            .ok_or(foreign)?;
        let signed = format!("{}\n{line}", self.head);
        (self.key.verifying_key())
            .verify_strict(signed.as_bytes(), &Signature::from_bytes(&signature))
            .map_err(|_| foreign)?;
        Ok(line)
    }

    /// Whether `line` may follow the journal as it stands: a cancel or claim judged at this head, a claim's use unchanged.
    fn admit(&self, line: &Line) -> Result<(), String> {
        match line {
            Line::Cancel { parent, .. } | Line::Claim { parent, .. } if *parent != self.head => {
                Err("its parent is not the journal's head: it was judged before a later line".into())
            }
            Line::Claim {
                step,
                units,
                request,
                approval,
                parent,
                digest,
            } if *digest != used(parent, *step, *units, request, approval) => {
                Err(format!("step {step}'s claim: its use changed since it was written"))
            }
            _ => Ok(()),
        }
    }

    /// `line` judged on a copy first, so one the journal can't take is never written; appended only to the journal it read.
    fn write(&mut self, line: Line) -> Result<(), String> {
        if let Some(why) = &self.broken {
            return Err(format!(
                "nothing is written after {why}: a person looks, then restarts it"
            ));
        }
        self.admit(&line)?;
        let mut next = self.book.clone();
        next.apply(line.clone())?;
        let line_text = serde_json::to_string(&line).map_err(|e| e.to_string())?;
        let signature = self.key.sign(format!("{}\n{line_text}", self.head).as_bytes());
        let text = format!("{} {line_text}", hex(signature.to_bytes()));
        let wrote = match self.journal.metadata() {
            Ok(m) if m.len() == self.len => (writeln!(self.journal, "{text}"))
                .and_then(|()| self.journal.sync_data())
                .map_err(|e| e.to_string()),
            Ok(_) => Err("the journal changed under its owner: something other than this controller wrote it".into()),
            Err(e) => Err(e.to_string()),
        };
        // Not known to be durable, or not this owner's journal: no claim or release is granted on it again.
        if let Err(why) = wrote {
            self.broken = Some(why.clone());
            return Err(why);
        }
        self.len += text.len() as u64 + 1;
        self.head = chained(&self.head, &text);
        self.book = next;
        Ok(())
    }

    /// The claim of `step`'s hold of `units` for `asked`, judged at the journal's head.
    fn claim(&self, step: u32, units: u64, asked: &Asked) -> Line {
        let (parent, request, approval) = (self.head.clone(), asked.request.clone(), asked.approval.clone());
        let digest = used(&parent, step, units, &request, &approval);
        Line::Claim {
            step,
            units,
            request,
            approval,
            parent,
            digest,
        }
    }

    /// The funds P's steps draw on, set once.
    pub fn fund(&mut self, units: u64) -> Result<(), String> {
        match self.book.fund {
            Some(had) => Err(format!("P's funds were set once, at {had}")),
            None => self.write(Line::Fund { units }),
        }
    }

    /// `work` registered under its number, which must be past every number given before: never reused, after a
    /// restart too.
    pub fn register(&mut self, work: Work) -> Result<(), String> {
        if work.step <= self.book.highest {
            return Err(format!(
                "step {} is past: numbers are never given again (highest {})",
                work.step, self.book.highest
            ));
        }
        let digest = work.digest();
        self.write(Line::Register { work, digest })
    }

    /// What is free to hold: the funds less what is spent and what each held or claimed step holds.
    fn available(&self) -> u64 {
        let held: u64 = self.book.steps.values().map(|(_, h)| h.units()).sum();
        self.book
            .fund
            .unwrap_or(0)
            .saturating_sub(self.book.spent)
            .saturating_sub(held)
    }

    /// `units` held for `step`, if that many are free while every other hold stands.
    pub fn reserve(&mut self, step: u32, units: u64) -> Result<(), String> {
        match self.book.steps.get(&step).map(|s| &s.1) {
            Some(Held::Registered) => {}
            Some(held) => return Err(format!("step {step} can't be held now: {}", held.said())),
            None => return Err(format!("step {step} is not registered")),
        }
        let free = self.available();
        if units > free {
            return Err(format!("{units} can't be held for step {step}: {free} are free"));
        }
        self.write(Line::Reserve { step, units })
    }

    /// Pat's cancel of `step`, appended to the journal its claim is: before a claim, no run, its hold released once. Claimed
    /// or run, it stands.
    pub fn cancel(&mut self, step: u32) -> Result<u64, String> {
        let released = match self.book.steps.get(&step).map(|s| &s.1) {
            Some(Held::Registered) => 0,
            Some(Held::Reserved(units)) => *units,
            Some(Held::Cancelled) => return Ok(0),
            Some(held) => return Err(format!("step {step} can't be cancelled now: {}", held.said())),
            None => return Err(format!("step {step} is not registered")),
        };
        let parent = self.head.clone();
        self.write(Line::Cancel { step, released, parent })?;
        Ok(released)
    }

    /// The funds: set, spent, held for each step, and free.
    pub fn ledger(&self) -> serde_json::Value {
        let held: BTreeMap<String, u64> = (self.book.steps.iter())
            .filter(|(_, (_, h))| h.units() > 0)
            .map(|(n, (_, h))| (n.to_string(), h.units()))
            .collect();
        serde_json::json!({ "fund": self.book.fund, "spent": self.book.spent, "held": held, "available": self.available() })
    }

    /// Step `step` run on `device` for `asked`, with P's reading `measured` (fresh, or none): once, as registered; only a
    /// new claim tells P.
    pub fn run(&mut self, step: u32, asked: &Asked, measured: Option<f64>, device: &mut Device) -> Ran {
        let Some((work, held)) = self.book.steps.get(&step).cloned() else {
            return Ran::Refused(format!("step {step} is not registered"));
        };
        let units = match held {
            Held::Reserved(units) => units,
            Held::Done { effect, ran } => {
                return Ran::Effect {
                    effect,
                    ran,
                    again: true,
                };
            }
            Held::Claimed(units) => return self.reconcile(step, units, device),
            held => return Ran::Refused(format!("step {step} can't run: {}", held.said())),
        };
        if work.celsius > CEILING {
            return Ran::Refused(format!(
                "step {step} heats P to {} °C, past its owner's {CEILING} °C",
                work.celsius
            ));
        }
        // P's one queue: a step runs only from it, and only while it holds that step's work or nothing.
        match device.queued() {
            Some(other) if other != work => {
                return Ran::Refused(format!(
                    "P's queue holds step {} of {}, not step {step}",
                    other.step, other.order
                ));
            }
            Some(_) => {}
            None => {
                if let Err(e) = device.load(&work) {
                    return Ran::Refused(format!("P's queue can't be loaded: {e}"));
                }
            }
        }
        if let Some(why) = crate::stopped(measured) {
            return Ran::Stopped(why);
        }
        if let Err(e) = self.write(self.claim(step, units, asked)) {
            return Ran::Refused(format!("step {step} can't be claimed, nothing run, its hold kept: {e}"));
        }
        match device.take(&told(&work)) {
            Ok(ran) => self.done(step, units, ran, asked.approval.clone()),
            Err(why) => match self.write(Line::Unclaim { step, why: why.clone() }) {
                Ok(()) => Ran::Refused(why),
                Err(e) => Ran::Uncertain(format!(
                    "step {step}: P ran nothing ({why}), and that can't be written: {e}"
                )),
            },
        }
    }

    /// The outcome of a claimed step written beside the work P ran, its hold spent: one effect, one debit.
    fn done(&mut self, step: u32, units: u64, ran: Work, approval: Option<String>) -> Ran {
        let effect = self.book.effects + 1;
        match self.write(Line::Done {
            step,
            effect,
            ran: ran.clone(),
            spent: units,
            approval,
        }) {
            Ok(()) => Ran::Effect {
                effect,
                ran,
                again: false,
            },
            Err(e) => Ran::Uncertain(format!("step {step} ran, and its outcome can't be written: {e}")),
        }
    }

    /// A step claimed with no outcome written: done, if P's own log says it ran; else uncertain, never run again.
    fn reconcile(&mut self, step: u32, units: u64, device: &Device) -> Ran {
        match device.ran().into_iter().find(|w| w.step == step) {
            Some(ran) => match self.done(step, units, ran, None) {
                Ran::Effect { effect, ran, .. } => Ran::Effect {
                    effect,
                    ran,
                    again: true,
                },
                other => other,
            },
            None => Ran::Uncertain(format!(
                "step {step} was claimed and P has no record of running it: its hold is kept until that is known"
            )),
        }
    }
}

impl Book {
    /// `line` applied to what is held: the one place each line's meaning lives, for a write and a read-back alike.
    fn apply(&mut self, line: Line) -> Result<(), String> {
        // A step's next standing; a changed step stays changed whatever a later line says, never runnable again.
        fn moved(
            steps: &mut BTreeMap<u32, (Work, Held)>,
            step: u32,
            next: impl FnOnce(&Held) -> Result<Held, String>,
        ) -> Result<(), String> {
            let held = steps
                .get_mut(&step)
                .map(|s| &mut s.1)
                .ok_or(format!("step {step} is not registered"))?;
            if !matches!(held, Held::Changed(_)) {
                *held = next(held)?;
            }
            Ok(())
        }
        let steps = &mut self.steps;
        match line {
            Line::Fund { units } => self.fund = Some(units),
            Line::Register { work, digest } => {
                let step = work.step;
                self.highest = self.highest.max(step);
                // Bytes changed since written, or a number given twice: that step never runs.
                let held = match (steps.contains_key(&step), work.digest() == digest) {
                    (true, _) => Held::Changed("it was registered twice"),
                    (false, false) => Held::Changed("its registered bytes changed"),
                    (false, true) => Held::Registered,
                };
                steps.insert(step, (work, held));
            }
            Line::Reserve { step, units } => moved(steps, step, |_| Ok(Held::Reserved(units)))?,
            // A cancel releases only an unclaimed hold; a claim takes the same hold it names, and keeps it.
            Line::Cancel { step, released, .. } => moved(steps, step, |held| match held {
                Held::Registered | Held::Reserved(_) if held.units() == released => Ok(Held::Cancelled),
                _ => Err(format!("step {step} released {released} while {}", held.said())),
            })?,
            Line::Claim { step, units, .. } => moved(steps, step, |held| match held {
                Held::Reserved(had) if *had == units => Ok(Held::Claimed(units)),
                _ => Err(format!("step {step} claimed for {units} while {}", held.said())),
            })?,
            Line::Unclaim { step, .. } => moved(steps, step, |held| match held {
                Held::Claimed(units) => Ok(Held::Reserved(*units)),
                _ => Err(format!("step {step} given back while not claimed")),
            })?,
            Line::Done {
                step,
                effect,
                ran,
                spent,
                ..
            } => {
                moved(steps, step, |_| Ok(Held::Done { effect, ran }))?;
                self.spent += spent;
                self.effects = self.effects.max(effect);
            }
        }
        Ok(())
    }
}

impl Held {
    /// The funds it holds: a reservation's, until spent or released.
    fn units(&self) -> u64 {
        match self {
            Held::Reserved(units) | Held::Claimed(units) => *units,
            _ => 0,
        }
    }

    fn said(&self) -> &'static str {
        match self {
            Held::Registered => "no funds are held for it",
            Held::Reserved(_) => "funds are already held for it",
            Held::Cancelled => "it was cancelled",
            Held::Claimed(_) => "it is claimed to run",
            Held::Done { .. } => "it has run",
            Held::Changed(why) => why,
        }
    }
}

#[cfg(test)]
mod tests;
