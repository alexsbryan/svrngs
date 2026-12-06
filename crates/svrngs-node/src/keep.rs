// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this computer keeps running: one controller, which knows no group
//! and no app's workflow (svrn-docs rings/current/HOSTING_AND_GIVE_BOUNDARY.md,
//! "The architecture from first principles", option A).
//!
//! What runs here is a pure function of what its people decided and what
//! the computer reports; the OS runs it; svrngs only decides and converges.
//! Three values, one owner each:
//!
//! - [`Intent`]: what this computer's people decided, a [`Program`] a name.
//!   Only a person's act, through a layer above (Keep, Give), edits it;
//!   nothing here does, so the loop can never undo a person's stop.
//! - [`Observed`]: what the OS says now, read each round at the edge
//!   ([`os::Os::observe`]) and never stored as truth.
//! - [`Applied`]: what this controller last did to a program's file and
//!   running, recorded from each effect's outcome ([`control`]).
//!
//! [`plan`] is the one decider: pure, total and level-triggered, so the same
//! code recovers an interrupted change and runs a quiet computer. Its
//! [`Effect`]s are values the executors at the edge perform ([`os`]: systemd
//! on Linux, launchd on a Mac), each program's in order, each answering an
//! outcome. [`status`] says, from the same three values, what a person sees.
//!
//! An effect names only a program [`Intent`] or [`Applied`] holds: a unit,
//! agent or container this controller never wrote is read, never touched.

pub mod adopt;
pub mod control;
pub mod intent;
#[cfg(target_os = "macos")]
pub mod launchd;
pub mod mine;
pub mod os;
mod render;
pub mod systemd;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub use svrngs_keeper::card::Card;
use svrngs_keeper::machine::needs_rosetta;
pub use svrngs_keeper::rules::Rules;
pub use svrngs_keeper::runtime::Name;

/// What this computer's people decided it runs, a program a name.
pub type Intent = BTreeMap<Name, Program>;

/// One program this computer keeps: what it runs, what it may take, when
/// it comes back, whether its person wants it running, and whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub source: Source,
    pub rules: Rules,
    pub boot: Boot,
    pub want: Want,
    pub origin: Origin,
}

/// What a program runs, each read once into a value that can run here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A program installed on this computer, run directly: its native card
    /// (Keeper's `x-svrngs.native`), the command and folder its person gave.
    Native(Native),
    /// One service from a pinned image, in rootless Podman, its door on
    /// this computer's loopback; with the copy of its state it starts from
    /// and the one its person asked for when it stops. Only a program of
    /// images has state of its own to copy.
    Images {
        images: Images,
        from: Option<Copy>,
        when_stopped: Option<Copy>,
    },
}

/// A native card: one that names a program and no images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Native(Card);

impl Native {
    pub fn of(card: Card) -> Result<Native, Refused> {
        match card.native {
            Some(_) => Ok(Native(card)),
            None => Err(Refused::NotNative(card.title)),
        }
    }

    pub fn card(&self) -> &Card {
        &self.0
    }

    fn native(&self) -> &svrngs_keeper::card::Native {
        self.0
            .native
            .as_ref()
            .expect("Native::of holds a native card")
    }
}

/// A card of one service, its door published on 127.0.0.1 at `at`, the
/// terms it asks agreed to by whoever runs it here. One service: Podman's
/// generator keeps one container a unit, and a card of several needs its
/// pods (Podman 5), which Ubuntu 24.04's 4.9.3 has not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Images {
    card: Card,
    at: u16,
}

impl Images {
    /// `agreed`: whoever runs it here said yes to each of its card's asks.
    pub fn of(card: Card, at: u16, agreed: bool) -> Result<Images, Refused> {
        if card.native.is_some() || card.services.len() != 1 {
            return Err(Refused::NotOneService(card.title));
        }
        if !card.asks.is_empty() && !agreed {
            return Err(Refused::NotAgreed(card.title));
        }
        Ok(Images { card, at })
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    pub fn at(&self) -> u16 {
        self.at
    }
}

/// When a kept program comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Boot {
    /// With its person's login, as every kept program does.
    AtLogin,
    /// Before anyone logs in, where this account lingers: account-wide, so
    /// only its person turns it on, asked, and never this loop ([`Waits`]).
    AtBoot,
    /// Only when the layer that keeps it asks again, never with a login on
    /// its own: a group's app this computer keeps (custody) starts once
    /// svrngs has heard from the group, so a computer back from a power cut
    /// runs no copy another computer may have taken over since (G-HAD-02);
    /// and a program its person ran by hand, not at login, on a release
    /// before this one, still started only by them (keep/adopt.rs).
    WhenAsked,
}

impl Boot {
    /// Whether its manager starts it at login on its own.
    pub fn at_login(self) -> bool {
        self != Boot::WhenAsked
    }
}

/// Whether its person wants it running here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// Running. `starts` counts its person's starts: a program that ended
    /// or failed after this controller started it is said so ([`Status`])
    /// and started again only at a new one, so a crash loop is never hidden
    /// behind starts of the loop's own.
    Running { starts: u32 },
    /// Stopped by its person, across restarts: nothing here starts it.
    Stopped,
}

/// Who this program is kept for, as the layer that asked said it: carried,
/// never read here.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Origin(pub String);

/// A copy of a program's state: the layer's own name for it, and its path,
/// the folder a new copy is made in, or the copy one starts from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    pub id: String,
    pub path: PathBuf,
}

/// Why a card cannot be a program here.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("{0} runs images, not a program of this computer's")]
    NotNative(String),
    #[error("{0} is not one service from an image: svrngs keeps one container a program")]
    NotOneService(String),
    #[error("{0} asks its terms agreed by whoever runs it, and they were not")]
    NotAgreed(String),
}

/// What the OS says now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    pub host: Host,
    /// Each program this controller names (in [`Intent`] or [`Applied`]),
    /// as its manager and its file say it; one absent is [`Seen::NONE`].
    pub programs: BTreeMap<Name, Seen>,
}

/// This computer's service manager, and what it can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Host {
    Systemd {
        /// Rootless Podman here, or why a program of images can't run:
        /// observed once, gating every one.
        containers: Result<(), String>,
        /// The slice's file as it stands, and its processor weight as the
        /// manager says it (render.rs `SLICE`).
        slice: Option<String>,
        weighted: bool,
        /// Something runs in the slice now: a kept program, or a pod made
        /// in it (its manager counts tasks there, or can't say).
        occupied: bool,
        lingers: Option<bool>,
    },
    Launchd(Agents),
}

/// What a Mac's agents are written with: its person's home, the `PATH`
/// their programs are given, the label each is known by before its name
/// (job.rs `label`, where a test names its agents apart), and the folder
/// each program's output goes under, by its name (Keeper's, beside its
/// card).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agents {
    pub home: String,
    pub path: String,
    pub labels: String,
    pub logs: String,
    /// The `podman` an agent of images runs, its containers in Podman's
    /// machine; or why none can run now, in its person's words: observed
    /// once a round, gating every program of images.
    pub podman: Result<String, String>,
    /// This Mac's processor, as Rust names it (`aarch64`, `x86_64`).
    pub arch: String,
    /// Whether Podman's machine runs an image's Intel build, through its
    /// Rosetta (Give's machine.rs `needs_rosetta`, `rosetta_off`), or why
    /// not: asked only where a program asked for here names that build.
    pub rosetta: Result<(), String>,
}

/// One program as its manager and its file say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Its file where this controller writes it, whole; none where none is.
    pub file: Option<String>,
    pub unit: Unit,
    /// For a program of images, whether its image is here.
    pub image: Option<bool>,
}

impl Seen {
    pub const NONE: Seen = Seen {
        file: None,
        unit: Unit::Unknown,
        image: None,
    };
}

/// What the manager knows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    Unknown,
    Known {
        /// Its file changed since the manager read it.
        unread: bool,
        /// It is set to start with its person's manager.
        at_login: bool,
        state: State,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Running {
        invocation: Invocation,
        /// What it holds now, where the manager says.
        memory: Option<u64>,
        /// When it started, `HH:MM` as the manager says it, where it does.
        since: Option<String>,
    },
    Starting,
    Stopped,
    /// The manager gave up on it, with the result it gives.
    Failed(String),
}

/// One run of a program, as its manager names it: systemd's `InvocationID`,
/// launchd's process and run count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation(pub String);

/// What this controller last did to a program, recorded from each
/// effect's outcome, and read back at every start.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Applied {
    /// The hash of the text it last wrote as the program's file. A file
    /// that hashes to anything else was changed by another hand, and is
    /// left as it is.
    pub text: String,
    /// The run that was live when it wrote a text only a start takes:
    /// while that run runs, the program is not as written.
    pub stale: Option<String>,
    /// The person's start it last started the program for ([`Want`]).
    pub started: u32,
    /// The last copy it took, and the last it started from, by their ids.
    pub copied: Option<String>,
    pub restored: Option<String>,
}

/// What a program's file is to its manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A systemd user unit that runs it directly.
    Unit,
    /// A Quadlet container, which Podman's generator makes a unit of.
    Container,
    /// A launchd agent.
    Agent,
}

/// One thing for the edge to do; it decides nothing more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// The slice kept programs run in, its file written whole.
    Slice,
    /// The slice's file removed: nothing is kept here and nothing runs in
    /// it, so the computer is as it was before anything was.
    Unslice,
    /// `name`'s file written whole, and recorded as this controller's, with
    /// the run it takes effect at only by a start, where one is live.
    Render {
        name: Name,
        kind: Kind,
        text: String,
        stale: Option<Invocation>,
    },
    /// The manager reads its files again: once, after every file is written.
    Reload,
    /// Started now, and at login too where `at_login` ([`Boot::at_login`]),
    /// a failure of the manager's cleared first; recorded as started for
    /// the person's `starts`.
    Start {
        name: Name,
        kind: Kind,
        starts: u32,
        at_login: bool,
    },
    /// Stopped now and at login.
    Stop { name: Name, kind: Kind },
    /// Started again, to take a text only a start takes; recorded as a
    /// start for the person's `starts`, so one that fails is not started
    /// again by the loop; at login after as `at_login` says.
    Restart {
        name: Name,
        kind: Kind,
        starts: u32,
        at_login: bool,
    },
    /// Stopped, its file removed, and its record with it.
    Remove { name: Name, kind: Kind },
    /// Its image fetched, by the digest its card pins.
    Pull { name: Name, image: String },
    /// A copy of its stopped state made in `into.path`.
    Snapshot { name: Name, card: Card, into: Copy },
    /// Its state replaced by the copy at `from.path`.
    Restore { name: Name, card: Card, from: Copy },
}

impl Effect {
    /// The program it is done to; none for one of the whole computer's.
    pub fn name(&self) -> Option<&Name> {
        match self {
            Effect::Slice | Effect::Unslice | Effect::Reload => None,
            Effect::Render { name, .. }
            | Effect::Start { name, .. }
            | Effect::Stop { name, .. }
            | Effect::Restart { name, .. }
            | Effect::Remove { name, .. }
            | Effect::Pull { name, .. }
            | Effect::Snapshot { name, .. }
            | Effect::Restore { name, .. } => Some(name),
        }
    }
}

/// What an effect, done, makes of its program's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Same,
    Now(Applied),
    Gone,
}

/// What `effect`, done, makes of the record `was` of its program: the one
/// reader of an outcome, so the loop and a test's model record alike.
pub fn record(was: Option<&Applied>, effect: &Effect) -> Record {
    let was = was.cloned().unwrap_or_default();
    match effect {
        Effect::Render { text, stale, .. } => Record::Now(Applied {
            text: hash(text),
            stale: stale.clone().map(|s| s.0),
            ..was
        }),
        Effect::Start { starts, .. } | Effect::Restart { starts, .. } => Record::Now(Applied {
            started: *starts,
            ..was
        }),
        Effect::Snapshot { into, .. } => Record::Now(Applied {
            copied: Some(into.id.clone()),
            ..was
        }),
        Effect::Restore { from, .. } => Record::Now(Applied {
            restored: Some(from.id.clone()),
            ..was
        }),
        Effect::Remove { .. } => Record::Gone,
        Effect::Stop { .. }
        | Effect::Pull { .. }
        | Effect::Slice
        | Effect::Unslice
        | Effect::Reload => Record::Same,
    }
}

/// The BLAKE3 of a file's text, hex: Keeper's seal of a unit it wrote.
pub fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

/// How a program stands, for its person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Running,
    Starting,
    /// Stopped by its person.
    Stopped,
    /// It ended, or its manager gave up on it, after the start this
    /// controller made for its person: started again only at their next.
    Ended(Option<String>),
    /// Kept from what its person asked, and why.
    Waits(Waits),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waits {
    /// A file of its name stands that this controller did not write.
    NotOurs,
    /// Its file was changed since this controller wrote it.
    Edited,
    /// This computer runs no program of images now, and why.
    NoContainers(String),
    /// The slice its person's work comes first by is not weighted yet.
    Slice,
    /// It comes back before login only once its person has the account
    /// linger.
    Linger,
    /// The change it is being brought to is under way.
    Changing,
}

/// The effects that bring what runs here to `intent`, given what the OS
/// says and what was applied: pure and total. Planning again over their
/// outcome gives none ([`control`] runs it again on every outcome).
pub fn plan(
    intent: &Intent,
    observed: &Observed,
    applied: &BTreeMap<Name, Applied>,
) -> Vec<Effect> {
    let mut files = Vec::new();
    let mut acts = Vec::new();
    let mut reload = observed.programs.iter().any(|(name, seen)| {
        ours(applied.get(name), seen) && matches!(seen.unit, Unit::Known { unread: true, .. })
    });
    let slice = slice(intent, &observed.host);
    if let Some(Slice::Unwritten) = slice {
        files.push(Effect::Slice);
    }
    // The slice is the controller's: gone with the last program kept here
    // and the last thing running in it, Give's pods too; otherwise it stays.
    let unslice = intent.is_empty()
        && matches!(
            observed.host,
            Host::Systemd {
                slice: Some(_),
                occupied: false,
                ..
            }
        );
    tracing::debug!(target: "keep", unslice, "keep: whether the slice's file goes, nothing kept and nothing in it");
    files.extend(unslice.then_some(Effect::Unslice));
    reload |= unslice;
    reload |= slice.is_some_and(|s| s != Slice::Weighted);
    let held = slice.is_some_and(|s| s != Slice::Weighted);
    let names: BTreeSet<&Name> = intent.keys().chain(applied.keys()).collect();
    for name in names {
        let seen = observed.programs.get(name).unwrap_or(&Seen::NONE);
        let was = applied.get(name);
        match intent.get(name) {
            Some(program) => one(
                name,
                program,
                seen,
                was,
                &observed.host,
                held,
                &mut files,
                &mut acts,
            ),
            None => gone(name, seen, was, &observed.host, &mut acts),
        }
    }
    reload |= files.iter().any(|e| matches!(e, Effect::Render { .. }));
    reload |= acts.iter().any(|e| matches!(e, Effect::Remove { .. }));
    reload &= matches!(observed.host, Host::Systemd { .. });
    let mut effects = files;
    effects.extend(reload.then_some(Effect::Reload));
    effects.extend(acts);
    effects
}

/// Whether the file at `seen` is this controller's: it wrote the text the
/// file holds, or wrote one and the file is gone.
fn ours(was: Option<&Applied>, seen: &Seen) -> bool {
    match (was, &seen.file) {
        (Some(was), Some(file)) => hash(file) == was.text,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// The slice a program its person comes first by runs in, as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slice {
    /// Its file is not as written here.
    Unwritten,
    /// Its file is, and the manager has not read it yet.
    Unread,
    /// The manager weighs it as its file says: a program may start in it.
    Weighted,
}

/// How the slice stands, where some program asked runs in it under a
/// manager that has one; none otherwise.
fn slice(intent: &Intent, host: &Host) -> Option<Slice> {
    let Host::Systemd {
        slice, weighted, ..
    } = host
    else {
        return None;
    };
    let first = intent
        .values()
        .any(|p| p.rules.first == svrngs_keeper::rules::First::On);
    let is = match (slice.as_deref() == Some(render::SLICE), weighted) {
        (false, _) => Slice::Unwritten,
        (true, false) => Slice::Unread,
        (true, true) => Slice::Weighted,
    };
    tracing::debug!(target: "keep", first, ?is, "keep: the slice kept programs run in");
    first.then_some(is)
}

/// The kind of file `program` is here, or why it can't run here.
fn kind(program: &Program, host: &Host) -> Result<Kind, Waits> {
    match (&program.source, host) {
        (Source::Native(_), Host::Systemd { .. }) => Ok(Kind::Unit),
        (
            Source::Images { .. },
            Host::Systemd {
                containers: Ok(()), ..
            },
        ) => Ok(Kind::Container),
        (
            Source::Images { .. },
            Host::Systemd {
                containers: Err(why),
                ..
            },
        ) => Err(Waits::NoContainers(why.clone())),
        (Source::Native(_), Host::Launchd(_)) => Ok(Kind::Agent),
        // An agent that runs `podman run` attached: launchd keeps it as it
        // keeps a native one, its container in Podman's machine.
        (Source::Images { images, .. }, Host::Launchd(agents)) => {
            let rosetta = needs_rosetta(images.card(), "macos", &agents.arch);
            match (&agents.podman, rosetta, &agents.rosetta) {
                (Err(why), ..) | (Ok(_), true, Err(why)) => Err(Waits::NoContainers(why.clone())),
                _ => Ok(Kind::Agent),
            }
        }
    }
}

/// A program this controller wrote and no one wants now: removed, unless
/// another hand changed its file since.
fn gone(name: &Name, seen: &Seen, was: Option<&Applied>, host: &Host, acts: &mut Vec<Effect>) {
    let kind = match host {
        Host::Launchd(_) => Kind::Agent,
        // Its file says which it was: a container's has a [Container].
        Host::Systemd { .. }
            if seen
                .file
                .as_deref()
                .is_some_and(|f| f.contains("\n[Container]\n")) =>
        {
            Kind::Container
        }
        Host::Systemd { .. } => Kind::Unit,
    };
    let mine = ours(was, seen);
    tracing::debug!(target: "keep", name = name.as_str(), mine, "keep: a program no one wants now, removed where its file is this controller's");
    if mine {
        acts.push(Effect::Remove {
            name: name.clone(),
            kind,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn one(
    name: &Name,
    program: &Program,
    seen: &Seen,
    was: Option<&Applied>,
    host: &Host,
    held: bool,
    files: &mut Vec<Effect>,
    acts: &mut Vec<Effect>,
) {
    let kind = match kind(program, host) {
        Ok(kind) => kind,
        Err(waits) => {
            tracing::debug!(target: "keep", name = name.as_str(), ?waits, "keep: refused, it can't run here");
            return;
        }
    };
    let text = render::text(name, program, host);
    let owner = match (&seen.file, was) {
        (Some(file), None) if *file != text => Some(Waits::NotOurs),
        (Some(_), Some(_)) if !ours(was, seen) => Some(Waits::Edited),
        _ => None,
    };
    tracing::debug!(target: "keep", name = name.as_str(), ?kind, ?owner, "keep: whether its file is this controller's to write");
    if owner.is_some() {
        return;
    }
    let state = match &seen.unit {
        Unit::Known { state, .. } => state.clone(),
        Unit::Unknown => State::Stopped,
    };
    let live = match &state {
        State::Running { invocation, .. } => Some(invocation.clone()),
        _ => None,
    };
    // A text written now that only a start takes is stale for the run that
    // is live; one written before is stale for the run live then.
    let written = was.is_some() && seen.file.as_deref() == Some(text.as_str());
    let stale = match written {
        true => was.and_then(|w| w.stale.clone()).map(Invocation),
        false => {
            let takes = render::takes(seen.file.as_deref().unwrap_or(""), &text, kind, &state);
            let stale = live.clone().filter(|_| takes == render::Takes::Start);
            tracing::debug!(target: "keep", name = name.as_str(), ?takes, "keep: its file written again, and what takes it");
            files.push(Effect::Render {
                name: name.clone(),
                kind,
                text,
                stale: stale.clone(),
            });
            stale
        }
    };
    let held = held && program.rules.first == svrngs_keeper::rules::First::On;
    let at_login = matches!(seen.unit, Unit::Known { at_login: true, .. });
    let returns = program.boot.at_login();
    match program.want {
        Want::Stopped => {
            if live.is_some() || state == State::Starting || (at_login && kind != Kind::Container) {
                acts.push(Effect::Stop {
                    name: name.clone(),
                    kind,
                });
            }
            let ask = match &program.source {
                Source::Images {
                    images,
                    when_stopped: Some(copy),
                    ..
                } => Some((images, copy)),
                _ => None,
            };
            if let Some((images, copy)) =
                ask.filter(|(_, c)| was.and_then(|w| w.copied.as_deref()) != Some(c.id.as_str()))
            {
                acts.push(Effect::Snapshot {
                    name: name.clone(),
                    card: images.card.clone(),
                    into: copy.clone(),
                });
            }
            tracing::debug!(target: "keep", name = name.as_str(), "keep: stopped by its person, and kept stopped");
        }
        Want::Running { starts } => {
            let started = was.map_or(0, |w| w.started);
            let fresh = started < starts;
            let images = match &program.source {
                Source::Images { images, from, .. } => Some((images, from)),
                Source::Native(_) => None,
            };
            if let Some((images, _)) = images.filter(|_| seen.image == Some(false)) {
                acts.push(Effect::Pull {
                    name: name.clone(),
                    image: image_of(images),
                });
            }
            let restore = images.and_then(|(images, from)| {
                let from = from.as_ref()?;
                (was.and_then(|w| w.restored.as_deref()) != Some(from.id.as_str()))
                    .then_some((images, from))
            });
            let decided = match (&state, held, restore) {
                (_, true, _) => "waits for the slice its person comes first by",
                (_, _, Some((images, from))) => {
                    if live.is_some() || state == State::Starting {
                        acts.push(Effect::Stop {
                            name: name.clone(),
                            kind,
                        });
                    }
                    acts.push(Effect::Restore {
                        name: name.clone(),
                        card: images.card.clone(),
                        from: from.clone(),
                    });
                    acts.push(Effect::Start {
                        name: name.clone(),
                        kind,
                        starts,
                        at_login: returns,
                    });
                    "started from the copy it was asked to start from"
                }
                (State::Running { invocation, .. }, ..) if stale.as_ref() == Some(invocation) => {
                    acts.push(Effect::Restart {
                        name: name.clone(),
                        kind,
                        starts,
                        at_login: returns,
                    });
                    "running a text only a start takes: started again"
                }
                // A container's [Install], in its text, says it instead.
                (State::Running { .. }, ..) if at_login != returns && kind != Kind::Container => {
                    acts.push(Effect::Start {
                        name: name.clone(),
                        kind,
                        starts,
                        at_login: returns,
                    });
                    "running, and set to start at login, or not, as its boot says"
                }
                (State::Running { .. } | State::Starting, ..) => "running as written",
                (State::Stopped | State::Failed(_), ..) if fresh => {
                    acts.push(Effect::Start {
                        name: name.clone(),
                        kind,
                        starts,
                        at_login: returns,
                    });
                    "started for its person's start"
                }
                (State::Stopped | State::Failed(_), ..) => {
                    "ended after the start it was given: said, not started again"
                }
            };
            tracing::debug!(target: "keep", name = name.as_str(), starts, started, ?state, decided, "keep: wanted running");
        }
    }
}

fn image_of(images: &Images) -> String {
    images.card.services[0].image.as_str().to_string()
}

/// How each program stands, for its person: from the same three values
/// [`plan`] decides from.
pub fn status(
    intent: &Intent,
    observed: &Observed,
    applied: &BTreeMap<Name, Applied>,
) -> BTreeMap<Name, Status> {
    let effects = plan(intent, observed, applied);
    let changing: BTreeSet<&Name> = effects.iter().filter_map(Effect::name).collect();
    intent
        .iter()
        .map(|(name, program)| {
            let seen = observed.programs.get(name).unwrap_or(&Seen::NONE);
            let was = applied.get(name);
            let text =
                kind(program, &observed.host).map(|_| render::text(name, program, &observed.host));
            let state = match &seen.unit {
                Unit::Known { state, .. } => state.clone(),
                Unit::Unknown => State::Stopped,
            };
            let lingers = !matches!(
                observed.host,
                Host::Systemd {
                    lingers: Some(false) | None,
                    ..
                }
            );
            let is = match (text, &seen.file, program.want, &state) {
                (Err(waits), ..) => Status::Waits(waits),
                (Ok(text), Some(file), ..) if was.is_none() && *file != text => {
                    Status::Waits(Waits::NotOurs)
                }
                (Ok(_), Some(_), ..) if was.is_some() && !ours(was, seen) => {
                    Status::Waits(Waits::Edited)
                }
                (_, _, Want::Stopped, _) => Status::Stopped,
                _ if program.rules.first == svrngs_keeper::rules::First::On
                    && slice(intent, &observed.host).is_some_and(|s| s != Slice::Weighted) =>
                {
                    Status::Waits(Waits::Slice)
                }
                _ if changing.contains(name) => Status::Waits(Waits::Changing),
                (_, _, _, State::Running { .. }) if program.boot == Boot::AtBoot && !lingers => {
                    Status::Waits(Waits::Linger)
                }
                (_, _, _, State::Running { .. }) => Status::Running,
                (_, _, _, State::Starting) => Status::Starting,
                (_, _, _, State::Failed(result)) => Status::Ended(Some(result.clone())),
                (_, _, _, State::Stopped) => Status::Ended(None),
            };
            (name.clone(), is)
        })
        .collect()
}

#[cfg(test)]
#[path = "keep/tests.rs"]
mod tests;
