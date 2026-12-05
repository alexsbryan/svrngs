//! The keeper program: `give keep`, on a computer that keeps apps (GIVE.md
//! §7, §7a). Each round it reads give's acts in every group this computer
//! holds, folds them ([`give_fold`], the page's fold too), and keeps the
//! apps the fold names this computer for, and only those:
//!
//! - it lends an app's door (`svrngs share`) only while the fold names this
//!   computer, from a healthy start;
//! - it writes a snapshot into the group's folder,
//!   `<folder>/give/<app>/<this computer's key>/<time>/`, at each
//!   [`EVERY`] and at a clean stop, each naming its card version, and says
//!   each in the record (`copied`): the page offers the newest when this
//!   computer stops answering (GIVE.md §3 scene 4);
//! - it unlends and stops an app the fold names another computer for, with
//!   a last copy of the state it had, kept apart under `had/`, which
//!   nothing removes (scene 5);
//! - on a yes to an offer of an app it keeps, it unlends it, stops it,
//!   takes a last snapshot of its stopped state, and writes the move naming
//!   that snapshot and its sum (GIVE.md §3 scene 3, §7 "Moving");
//! - it starts an app moved or taken over to it only from the copy the act
//!   names, once its copy in the group's folder here sums to what it names;
//! - a copy that does not become healthy, or exits within [`EARLY`], it
//!   unlends and stops, and says did not start (`failed`), so the page
//!   offers the copy before it. It never tries that copy again on its own;
//! - back after the fold named another computer, it copies the state it
//!   had (`had/`) before anything replaces it;
//! - started again over the state it holds for an app it keeps, after a
//!   crash or a boot, it runs the app on the port it lent it from, so
//!   svrngs's lend, which outlives both, stands; that port taken, it moves
//!   only its own lend to another ([`port`], [`Svrngs::share`]); its state
//!   held from before it wrote that port down, it moves a lend only from a
//!   port nothing answers on ([`free`]), and writes the port down;
//! - asked by its person to stop an app it keeps
//!   (docs/APP_ACCESS_AND_STOP.md B), it says it began, unlends the app,
//!   stops it, copies its stopped state apart under `stopped/`, which
//!   nothing removes, and says it stopped naming that copy. A step that
//!   fails is said, and the same stop tried again after [`RETRY`]; it
//!   never starts the app again on its own, nor lends it;
//! - it starts nothing in a group svrngs has not heard from since it came
//!   up ([`Heard`]): the record here may be from before this computer was
//!   away, and name it for an app another keeps now. It waits until
//!   svrngs's round over the group has ended, whether a computer answered
//!   it or none was there to. What stops, copies or removes waits on
//!   nothing.
//!
//! It says `ready` in each group once, that it stops apps with a copy, and
//! the rules its fold reads by, so the fold counts this computer among
//! those that can keep. What to do
//! is [`plan`], pure over the folds
//! and what runs here; [`Keeper`] does it, and reads the clock.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use give_fold::{Keeping, Kept};
use serde_json::{Value, json};

use crate::card::{Card, Transport};
use crate::lend::Svrngs;
use crate::podman::Podman;
use crate::record::{Group, Heard, Record};
use crate::runtime::{Agreed, App, CARD, Name, RunError, file};
use crate::shelf::Shelf;

/// How often a kept app's state is snapshotted into the group's folder:
/// [`give_fold::EVERY`], whose doc says why.
pub const EVERY: Duration = Duration::from_secs(give_fold::EVERY);

/// How many of its own snapshots of an app this computer leaves in the
/// folder: [`give_fold::KEEP`], whose doc says why.
pub use give_fold::KEEP;

/// How long a start that failed waits before the same act is tried again.
pub const RETRY: Duration = Duration::from_secs(60);

/// How long after its start an app that exits did not start: a minute
/// (GIVE.md §4, "a copy that fails it, or exits within a minute"). A game
/// that loads its world and then fails on it fails in that time; one that
/// exits later ran, and its copies stand.
pub const EARLY: Duration = Duration::from_secs(60);

/// How long a round waits for the next.
pub const ROUND: Duration = Duration::from_secs(2);

/// An app this computer keeps now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub group: String,
    /// The act it keeps it by.
    pub act: String,
    /// Where its door listens on this computer's loopback.
    pub at: u16,
    /// When its last snapshot was taken, in seconds.
    pub snapshot: u64,
    /// When it started, in seconds.
    pub began: u64,
    /// The copy this start restored, if any: what [`EARLY`] judges, so
    /// what an exit within it tells the group did not start. A start over
    /// the state held here, a restart, runs from its own volumes: none.
    pub from: Option<String>,
}

/// The state an app's volumes hold on this computer: the keeping it was
/// kept by, in which group, whether it is in the group's folder as it is,
/// from a clean stop, and the port this computer lent it from, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub group: String,
    pub act: String,
    pub copied: bool,
    pub at: Option<u16>,
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Say in `group` that this computer can keep.
    Ready {
        group: String,
    },
    Start {
        group: String,
        app: String,
        keeping: Keeping,
    },
    /// Start nothing yet: `act` names this computer to keep `app`, in a
    /// group svrngs has not heard from since it came up ([`Heard::NotYet`]).
    Wait {
        group: String,
        app: String,
        act: String,
    },
    Snapshot {
        app: String,
    },
    /// Whether an app started within [`EARLY`] still runs.
    Check {
        app: String,
    },
    /// Unlend it, stop it, snapshot it, and write its move to the computer
    /// whose person said yes.
    Move {
        app: String,
        keeping: Keeping,
    },
    /// Unlend it and stop it: with a copy of the state it had, kept apart,
    /// or, for a copy that did not start, none.
    Stop {
        app: String,
        why: String,
        copy: bool,
    },
    /// Copy the state held here, kept by `act`, which the record no longer
    /// names this computer for, as this computer had it.
    Had {
        group: String,
        app: String,
        act: String,
    },
    /// Carry out the stop with a copy its person asked of an app this
    /// computer keeps: say it began, unlend it, stop it, copy its stopped
    /// state apart, say it stopped naming that copy.
    Halt {
        group: String,
        app: String,
        keeping: Keeping,
    },
    /// A keeping this computer will not take up, and why.
    Refuse {
        group: String,
        app: String,
        why: String,
    },
}

/// Whether this computer, `me`, has to say again in a group what it can't
/// run, that it stops apps with a copy, or the rules its fold reads by:
/// what its latest `ready` among `acts` said, none being nothing, is not
/// `cannot`, `stops` and [`give_fold::RULES`]. The page and the fold read
/// that latest `ready` (page/index.js `row`, give_fold `Computer::stops`,
/// `Computer::rules`).
pub fn resay(acts: &[Value], me: &str, cannot: &Value) -> bool {
    let said = (acts.iter().rev())
        .find(|op| op["actor"] == me && op["payload"]["kind"] == "ready")
        .map(|op| &op["payload"]);
    let none = json!({});
    let said = said.map(|p| {
        (
            if p["cannot"].is_null() { &none } else { &p["cannot"] },
            p["stops"] == true,
            p["rules"].as_u64(),
        )
    });
    said != Some((cannot, true, Some(give_fold::RULES)))
}

/// What this computer says with its `ready`: what it can't run here, that
/// its program stops apps with a copy (docs/APP_ACCESS_AND_STOP.md §4, the
/// version this contract needs), and the rules its fold reads by.
pub fn readiness(cannot: Value) -> Value {
    json!({ "kind": "ready", "cannot": cannot, "stops": true, "rules": give_fold::RULES })
}

/// What this computer does now: `folds` being each group's fold and
/// whether svrngs has heard from the group since it came up, `running`
/// what it keeps now, `held` the state each app's volumes hold here,
/// `failed` each app's last start, move or copy that failed (its act or
/// its offer's, and when), and `now` the time in seconds. Stops and copies
/// of what was held come first, so an app that changes keeping here stops,
/// and its state is copied, before it starts again.
///
/// No start is planned in a group not heard from yet ([`Heard::NotYet`]):
/// its fold is of the record as this computer last had it, so a keeping it
/// names may be one another computer took over since. The start waits
/// ([`Step::Wait`]) for svrngs's round to end, which it does whether a
/// computer answered ([`Heard::From`]) or none did ([`Heard::FromNone`]:
/// alone, or offline, it starts what it keeps). Nothing else waits: what a
/// stale record has this computer stop, copy or hand on, a newer one does
/// too, or names it for again.
pub fn plan(
    me: &str,
    folds: &[(String, Heard, Kept)],
    running: &BTreeMap<String, Running>,
    held: &BTreeMap<String, Held>,
    failed: &BTreeMap<String, (String, u64)>,
    now: u64,
    every: Duration,
) -> Vec<Step> {
    let (mut steps, mut starts, mut halts) = (Vec::new(), Vec::new(), Vec::new());
    let mut wanted: BTreeMap<&str, (&str, &Keeping)> = BTreeMap::new();
    // What a stop holds here, by app and group: stopping or stopped, never
    // wanted running, given up, nor copied as another's (docs/
    // APP_ACCESS_AND_STOP.md §4, "Until completion, `plan` must not...").
    let mut still: BTreeMap<&str, &str> = BTreeMap::new();
    let waits = |app: &str, act: &str| {
        (failed.get(app)).is_some_and(|(a, at)| a == act && now.saturating_sub(*at) < RETRY.as_secs())
    };
    let unheard = |group: &str| folds.iter().any(|(g, heard, _)| g == group && *heard == Heard::NotYet);
    for (group, _, kept) in folds {
        if !kept.can_keep.contains_key(me) {
            steps.push(Step::Ready { group: group.clone() });
        }
        for (app, keeping) in kept.apps.iter().filter(|(_, k)| k.keeper == me) {
            match &keeping.state {
                give_fold::State::Running => {}
                give_fold::State::StopPending(stop) => {
                    still.insert(app, group);
                    if !waits(app, &stop.act) {
                        let (group, app, keeping) = (group.clone(), app.clone(), keeping.clone());
                        halts.push(Step::Halt { group, app, keeping });
                    }
                    continue;
                }
                give_fold::State::Stopped(..) => {
                    still.insert(app, group);
                    continue;
                }
            }
            // svrngs lends a port to every group its person is in, under one
            // name, so this computer keeps one app of a kind at a time.
            if let Some((other, _)) = wanted.get(app.as_str()) {
                let why = format!("this computer keeps {app} for {other} already");
                steps.push(Step::Refuse {
                    group: group.clone(),
                    app: app.clone(),
                    why,
                });
                continue;
            }
            wanted.insert(app, (group, keeping));
        }
    }
    for (app, r) in running {
        if still.get(app.as_str()) == Some(&r.group.as_str()) {
            continue;
        }
        match wanted.get(app.as_str()) {
            Some((g, k)) if *g == r.group && k.act == r.act && k.failed.is_some() => steps.push(Step::Stop {
                app: app.clone(),
                why: "the copy it started from did not start, so the group chooses another".into(),
                copy: false,
            }),
            Some((g, k)) if *g == r.group && k.act == r.act => {
                let yes = (k.offer.as_ref()).filter(|o| o.answer == give_fold::Answer::Yes);
                if now.saturating_sub(r.began) < EARLY.as_secs() {
                    steps.push(Step::Check { app: app.clone() });
                }
                if let Some(yes) = yes {
                    if !waits(app, &yes.act) {
                        let keeping = (*k).clone();
                        steps.push(Step::Move {
                            app: app.clone(),
                            keeping,
                        });
                    }
                } else if now.saturating_sub(r.snapshot) >= every.as_secs() {
                    steps.push(Step::Snapshot { app: app.clone() });
                }
            }
            other => steps.push(Step::Stop {
                app: app.clone(),
                why: match other {
                    Some(_) => "it is kept here by another act now, so it starts again from that",
                    None => "the group's record names another computer to keep it, or none",
                }
                .into(),
                copy: true,
            }),
        }
    }
    let stopping = |app: &str, h: &Held| still.get(app) == Some(&h.group.as_str());
    for (app, h) in (held.iter()).filter(|(app, h)| !running.contains_key(*app) && !h.copied && !stopping(app, h)) {
        let named = (wanted.get(app.as_str())).is_some_and(|(_, k)| k.act == h.act);
        if !named && !waits(app, &h.act) {
            steps.push(Step::Had {
                group: h.group.clone(),
                app: app.clone(),
                act: h.act.clone(),
            });
        }
    }
    for (app, (group, k)) in wanted {
        let same = running.get(app).is_some_and(|r| r.group == group && r.act == k.act);
        if same || waits(app, &k.act) {
            continue;
        }
        if k.failed.is_some() {
            let why = "the copy it started from did not start here; it waits for a person to choose another".into();
            steps.push(Step::Refuse {
                group: group.into(),
                app: app.into(),
                why,
            });
            continue;
        }
        starts.push(if unheard(group) {
            Step::Wait {
                group: group.into(),
                app: app.into(),
                act: k.act.clone(),
            }
        } else {
            Step::Start {
                group: group.into(),
                app: app.into(),
                keeping: k.clone(),
            }
        });
    }
    steps.extend(halts);
    steps.extend(starts);
    steps
}

/// Why a start did not happen.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("this computer has no card for {0}; give here is older or newer than the one that started it")]
    NoCard(String),
    #[error("{app} was started with version {wanted} of its card, and this computer has version {here}")]
    OtherVersion { app: String, wanted: String, here: String },
    #[error("whoever keeps {0} has not said yes to what its makers ask of whoever runs it")]
    NotAgreed(String),
    #[error("this computer keeps no folder of {0}, so it has nowhere to keep copies of the app")]
    NoFolder(String),
    /// Not a failure: the copy it starts from is still on its way here.
    #[error("{app}'s copy {from} has not all reached this computer yet")]
    NotHereYet { app: String, from: String },
    /// The copy it started from did not start: the copy's, not this
    /// computer's, so the record is told.
    #[error("the copy it started from did not start: {0}")]
    DidNotStart(RunError),
    #[error("{0}")]
    Runtime(#[from] RunError),
    #[error("{0}")]
    Machine(#[from] crate::machine::MachineError),
    #[error("{0}")]
    Lend(#[from] crate::lend::LendError),
    #[error("{0}")]
    Record(#[from] crate::record::RecordError),
    #[error("{path}: {why}")]
    File { path: PathBuf, why: String },
    /// The card a copy keeps is not one this computer runs it by: refused
    /// by the card's rules, or not the version the act names. The copy's,
    /// as a copy that does not start is.
    #[error("{app}'s copy keeps a card it can't start by: {why}")]
    CopyCard { app: String, why: String },
}

/// The keeper program's state, and what it reaches through.
pub struct Keeper {
    pub record: Record,
    pub podman: Podman,
    pub svrngs: Svrngs,
    pub shelf: Shelf,
    /// What the app's pod and volumes are named by: `<prefix><app>`.
    pub prefix: String,
    /// give's own files on this computer: which keeping each app's volumes
    /// hold (`<dir>/<app>.act`, [`Held`]).
    pub dir: PathBuf,
    pub every: Duration,
    pub running: BTreeMap<String, Running>,
    pub failed: BTreeMap<String, (String, u64)>,
    /// Each group's folder, as the last round read it.
    folders: BTreeMap<String, PathBuf>,
    /// The refusals already traced, by act, so a round says each once.
    told: std::collections::BTreeSet<String>,
    /// The failure last said of each stop, by its act, so a stop tried
    /// again says one only when it changes.
    said_stop: BTreeMap<String, String>,
    /// Where a started app's door listens, given the port it was lent from,
    /// if any: [`port`], or a test's.
    pub port: fn(Transport, Option<u16>) -> std::io::Result<u16>,
    /// What a snapshot is named by: [`crate::runtime::stamp`], or a test's.
    pub stamp: fn() -> u128,
}

impl Keeper {
    pub fn new(record: Record, shelf: Shelf, prefix: String, dir: PathBuf, every: Duration) -> Keeper {
        Keeper {
            record,
            podman: Podman::default(),
            svrngs: Svrngs::default(),
            shelf,
            prefix,
            dir,
            every,
            running: BTreeMap::new(),
            failed: BTreeMap::new(),
            folders: BTreeMap::new(),
            told: Default::default(),
            said_stop: BTreeMap::new(),
            port,
            stamp: crate::runtime::stamp,
        }
    }

    /// One round, at `now` in seconds: read, fold, plan, do. This
    /// computer's key, as svrngs says it.
    pub fn round(&mut self, now: u64) -> Result<String, crate::record::RecordError> {
        // Whether svrngs has heard from each group is read before the
        // group's acts: a round that ends between the two only adds to
        // them, so acts read as heard from are never older than that.
        let groups = self.record.groups()?;
        let mut folds = Vec::new();
        let cannot = self.cannot();
        for Group { id, folder, heard, .. } in &groups.groups {
            let acts = self.record.acts(id)?;
            let kept = give_fold::fold(&acts);
            if kept.can_keep.contains_key(&groups.key) && resay(&acts, &groups.key, &cannot) {
                tracing::debug!(group = id, %cannot, "keep: what this computer can't run changed, so said again");
                if let Err(why) = self.record.write(id, readiness(cannot.clone())) {
                    eprintln!("give: could not say in {id} what this computer can't run: {why}");
                }
            }
            for r in kept.refused.iter().filter(|r| self.told.insert(r.act.clone())) {
                tracing::debug!(group = id, act = r.act, refusal = r.code(), why = %r, "keep: the fold refused an act");
            }
            if let Some(folder) = folder {
                self.folders.insert(id.clone(), folder.clone());
            }
            folds.push((id.clone(), *heard, kept));
        }
        let held = self.held();
        let steps = plan(&groups.key, &folds, &self.running, &held, &self.failed, now, self.every);
        for step in steps {
            tracing::debug!(?step, "keep: a step");
            self.step(&groups.key, step, now);
        }
        Ok(groups.key)
    }

    fn step(&mut self, me: &str, step: Step, now: u64) {
        match step {
            Step::Ready { group } => match self.ready() {
                Ok(()) => match self.record.write(&group, readiness(self.cannot())) {
                    Ok(()) => println!("This computer can keep apps for {group} now."),
                    Err(why) => eprintln!("give: could not say so in {group}: {why}"),
                },
                Err(why) => {
                    tracing::debug!(group, %why, "keep: not ready, so not said");
                    if self.told.insert(format!("ready {why}")) {
                        eprintln!("give: this computer can't keep apps yet. {why}");
                    }
                }
            },
            Step::Refuse { group, app, why } => tracing::debug!(group, app, why, "keep: refused"),
            Step::Wait { group, app, act } => {
                tracing::debug!(
                    group,
                    app,
                    act,
                    "keep: not started yet: svrngs has not heard from the group since it came up, so its record here may be an older one"
                );
                if self.told.insert(format!("{act}#heard")) {
                    println!("Waiting to hear from the group before starting {app}.");
                }
            }
            Step::Start { group, app, keeping } => match self.start(me, &group, &app, &keeping, now) {
                Ok(r) => {
                    println!("Keeping {app} for {group}, on 127.0.0.1:{}.", r.at);
                    self.failed.remove(&app);
                    self.running.insert(app, r);
                }
                Err(StartError::NotHereYet { app, from }) => {
                    tracing::debug!(
                        group,
                        app,
                        from,
                        act = keeping.act,
                        "keep: waits for the copy it starts from"
                    );
                    if self.told.insert(format!("{}#here", keeping.act)) {
                        println!("Waiting for {app}'s copy to reach this computer.");
                    }
                }
                Err(why @ (StartError::DidNotStart(_) | StartError::CopyCard { .. })) => {
                    tracing::debug!(group, app, act = keeping.act, %why, "keep: the copy did not start, so the record is told");
                    eprintln!("give: {app} did not start here from its copy: {why}");
                    self.failed.insert(app.clone(), (keeping.act.clone(), now));
                    self.say_failed(&group, &app, &keeping.act);
                }
                Err(why) => {
                    tracing::debug!(group, app, act = keeping.act, %why, "keep: refused or failed to start");
                    eprintln!("give: {app} did not start here: {why}");
                    self.failed.insert(app, (keeping.act, now));
                }
            },
            Step::Snapshot { app } => {
                if !self.running.contains_key(&app) {
                    return tracing::debug!(app, "keep: stopped this round, so no copy");
                }
                if let Err(why) = self.copy(me, &app, false) {
                    eprintln!("give: {app} was not copied to the group: {why}");
                }
                if let Some(r) = self.running.get_mut(&app) {
                    r.snapshot = now;
                }
            }
            Step::Check { app } => self.check(me, &app, now),
            Step::Move { app, keeping } => self.hand(me, &app, &keeping, now),
            Step::Halt { group, app, keeping } => self.halt(me, &group, &app, &keeping, now),
            Step::Stop { app, why, copy } => {
                tracing::debug!(app, why, copy, "keep: stopping");
                self.stop(me, &app, copy.then_some(As::Had));
                println!("Stopped keeping {app}: {why}.");
            }
            Step::Had { group, app, act } => match self.had(me, &group, &app, &act) {
                Ok(()) => println!("Copied {app} to the group as this computer had it; another computer keeps it now."),
                Err(why) => {
                    tracing::debug!(group, app, act, %why, "keep: the state held here was not copied, so it waits");
                    eprintln!("give: {app}, as this computer had it, was not copied to the group: {why}");
                    self.failed.insert(app, (act, now));
                }
            },
        }
    }

    /// The cards on the shelf this computer can't run now, each with why: one
    /// that needs Rosetta where podman's machine has it off (give-install
    /// (c)). Said with `ready`, so the page says what to turn on; where it
    /// can't be read, nothing is said of it, and why is traced.
    fn cannot(&self) -> Value {
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        let needs: serde_json::Map<_, _> = (self.shelf.cards())
            .filter(|(_, card)| crate::machine::needs_rosetta(card, os, arch))
            .map(|(kind, _)| (kind.clone(), json!("rosetta")))
            .collect();
        if needs.is_empty() {
            return json!({});
        }
        match crate::machine::rosetta_off(&self.podman) {
            Ok(true) => Value::Object(needs),
            Ok(false) => json!({}),
            Err(why) => {
                tracing::debug!(%why, "keep: whether podman's machine has Rosetta on can't be read, so nothing is said of it");
                json!({})
            }
        }
    }

    /// Whether this computer can keep: podman answers, rootless
    /// ([`crate::runtime::rootless`], whose refusal says how to make it so).
    fn ready(&self) -> Result<(), RunError> {
        crate::runtime::rootless(&self.podman).map(drop)
    }

    fn name(&self, app: &str) -> Result<Name, RunError> {
        Name::new(&format!("{}{app}", self.prefix))
    }

    fn card(&self, app: &str) -> Result<&Card, StartError> {
        self.shelf.get(app).ok_or_else(|| StartError::NoCard(app.into()))
    }

    /// `app` as the runtime runs it here: its card, under its name.
    fn run(&self, app: &str) -> Result<App<'_>, StartError> {
        Ok(App::new(&self.podman, self.card(app)?, self.name(app)?))
    }

    /// Where the copy `dir` is in `group`'s folder, and what it sums to:
    /// what a move, a stop or a copy said in the record names.
    fn named(&self, group: &str, dir: &Path) -> Result<(String, String), StartError> {
        let sum = crate::runtime::sum(dir)?;
        let from = dir.strip_prefix(self.folder(group)?).unwrap_or(dir);
        Ok((from.to_string_lossy().to_string(), sum))
    }

    /// `app` unlent. svrngs's `unshare` refusing, exit 1, is nothing lent by
    /// that name (crates/svrngs/src/cli.rs `exit_code`, `NotLent`): unlent
    /// already. Any other failure is the caller's.
    fn unlent(&self, app: &str) -> Result<(), crate::lend::LendError> {
        let unlent = self.svrngs.unshare(app);
        tracing::debug!(
            app,
            ?unlent,
            "keep: unlent, exit 1 being nothing lent here by that name"
        );
        match unlent {
            Err(crate::lend::LendError::Failed { code: 1, .. }) => Ok(()),
            unlent => unlent,
        }
    }

    fn folder(&self, group: &str) -> Result<&PathBuf, StartError> {
        self.folders
            .get(group)
            .ok_or_else(|| StartError::NoFolder(group.into()))
    }

    /// The state each app's volumes hold here, as the last start or stop
    /// wrote it down.
    fn held(&self) -> BTreeMap<String, Held> {
        let Ok(read) = std::fs::read_dir(&self.dir) else {
            return BTreeMap::new();
        };
        (read.flatten())
            .filter_map(|e| {
                let name = e.file_name().to_str()?.strip_suffix(".act")?.to_string();
                Some((name, read_held(&e.path())?))
            })
            .collect()
    }

    fn held_at(&self, app: &str) -> PathBuf {
        self.dir.join(format!("{app}.act"))
    }

    fn start(&self, me: &str, group: &str, app: &str, k: &Keeping, now: u64) -> Result<Running, StartError> {
        let card = self.card(app)?;
        if card.version != k.card {
            let (wanted, here) = (k.card.clone(), card.version.clone());
            return Err(StartError::OtherVersion {
                app: app.into(),
                wanted,
                here,
            });
        }
        if !card.asks.is_empty() && !k.agreed {
            return Err(StartError::NotAgreed(app.into()));
        }
        let folder = self.folder(group)?;
        let held = self.held_at(app);
        // This keeping's state held here: a restart, its lend made from `own`.
        let had = read_held(&held).filter(|h| h.act == k.act);
        let (holds, own) = (had.is_some(), had.and_then(|h| h.at));
        // A move or a takeover names its copy's sum: start only from exactly that.
        if let (Some(from), Some(sum), false) = (&k.from, &k.sum, holds) {
            let here = crate::runtime::sum(&folder.join(from)).ok();
            tracing::debug!(app, from, sum, ?here, "keep: the copy it starts from, as it is here");
            if here.as_ref() != Some(sum) {
                let (app, from) = (app.into(), from.clone());
                return Err(StartError::NotHereYet { app, from });
            }
            pinned(&folder.join(from), app, &k.card)?;
        }
        crate::machine::ensure(&self.podman, card)?;
        // Podman as root since this computer said it can keep is refused
        // before anything is pulled, stopped or removed, not only at launch.
        self.ready()?;
        let run = self.run(app)?;
        run.pull()?;
        run.stop()?;
        if !holds {
            // The state here is about to be another keeping's: whatever it
            // was is in the group's folder already (a `Had` comes first).
            remove(&held)?;
        }
        match (&k.from, holds) {
            // The volumes here are this keeping's already: a restart.
            (_, true) => tracing::debug!(app, act = k.act, "keep: the state here is this keeping's"),
            (Some(from), false) => run.restore(&folder.join(from))?,
            (None, false) => run.remove()?,
        }
        let at = (self.port)(card.door.protocol.transport(), own).map_err(|e| file(Path::new("127.0.0.1:0"), e))?;
        tracing::debug!(app, at, ?own, "keep: the port it was lent from, if free still");
        // Give's own lend: from the port its record names, or, its state held
        // from before ports were written down, from one nothing answers on.
        let ours = |p| own == Some(p) || (holds && own.is_none() && free(card.door.protocol.transport(), p));
        run.start(at, &Agreed::to(&card.asks))?;
        let lent = match run.wait_healthy() {
            Err(why @ (RunError::Exited { .. } | RunError::Unhealthy { .. })) if k.from.is_some() && !holds => {
                Err(StartError::DidNotStart(why))
            }
            healthy => healthy.map_err(StartError::from),
        };
        let lent = lent.and_then(|()| Ok(self.svrngs.share(at, app, card.door.protocol, group, &ours)?));
        if let Err(why) = lent {
            let _ = run.stop();
            return Err(why);
        }
        write_held(&held, group, &k.act, false, Some(at))?;
        tracing::debug!(app, group, me, at, act = k.act, "keep: kept, and lent");
        Ok(Running {
            group: group.into(),
            act: k.act.clone(),
            at,
            snapshot: now,
            began: now,
            from: k.from.clone().filter(|_| !holds),
        })
    }

    /// Say in `group` that the copy `app` started from by `act` did not start.
    fn say_failed(&self, group: &str, app: &str, act: &str) {
        let said = self
            .record
            .write(group, json!({ "kind": "failed", "app": app, "over": act }));
        match said {
            Ok(()) => println!("Told the group {app}'s copy didn't start here, so it can try the one before."),
            Err(why) => eprintln!("give: could not tell the group {app}'s copy didn't start: {why}"),
        }
    }

    /// An app started within [`EARLY`]: one that has exited did not start.
    /// It is unlent and stopped as a copy that did not start is (`stop`,
    /// no copy), and, started from a copy, the record told.
    fn check(&mut self, me: &str, app: &str, now: u64) {
        let Some(r) = self.running.get(app).cloned() else {
            return;
        };
        let health = (self.run(app).map_err(|e| e.to_string())).and_then(|run| run.health().map_err(|e| e.to_string()));
        tracing::debug!(
            app,
            act = r.act,
            ?health,
            "keep: still running, within a minute of its start?"
        );
        let Ok(crate::runtime::Health::Exited { service, code }) = health else {
            return;
        };
        eprintln!("give: {app} exited within a minute of starting here ({service}, code {code})");
        self.stop(me, app, None);
        self.failed.insert(app.into(), (r.act.clone(), now));
        if r.from.is_some() {
            self.say_failed(&r.group, app, &r.act);
        }
    }

    /// A snapshot of `app` into its group's folder: this computer's own,
    /// or, `had`, the state it had after another took the app over, kept
    /// apart where nothing removes it.
    fn snapshot(&self, me: &str, group: &str, app: &str, had: bool) -> Result<PathBuf, StartError> {
        let into = self.folder(group)?.join("give").join(app).join(me);
        let into = if had { into.join("had") } else { into };
        let snapshot = self.run(app)?.snapshot_at(&into, self.stamp)?;
        tracing::debug!(app, dir = %snapshot.dir.display(), paused = ?snapshot.paused, had, "keep: copied to the group");
        Ok(snapshot.dir)
    }

    /// Say a copy in `group`'s record: `dir`, of `app` as `over` kept it.
    fn said(&self, group: &str, app: &str, over: &str, dir: &Path) -> Result<(), StartError> {
        let (from, sum) = self.named(group, dir)?;
        let card = &self.card(app)?.version;
        let copied = json!({ "kind": "copied", "app": app, "card": card, "over": over, "from": from, "sum": sum });
        self.record.write(group, copied)?;
        tracing::debug!(app, over, from, sum, "keep: the copy said in the record");
        Ok(())
    }

    /// A copy of a running `app`, said in the record; this computer's older
    /// own past [`KEEP`] then removed, once the newest is said.
    fn copy(&self, me: &str, app: &str, had: bool) -> Result<(), StartError> {
        let r = self.running.get(app).ok_or_else(|| StartError::NoCard(app.into()))?;
        let dir = self.snapshot(me, &r.group, app, had)?;
        self.said(&r.group, app, &r.act, &dir)?;
        if !had {
            prune(dir.parent().unwrap_or(&dir), KEEP);
        }
        Ok(())
    }

    /// The state held here for `app`, kept by `act`, which another computer
    /// keeps now: unlent, stopped if it runs, copied as this computer had
    /// it, said. svrngs keeps a lend across its own restart (its
    /// `lends/<name>`), so a computer back after losing power lends the app
    /// again, at a port nothing listens on, until it is unlent here
    /// (crates/svrngs/tests/scenes/give_gone.rs); a failure to unlend
    /// fails the step.
    fn had(&self, me: &str, group: &str, app: &str, act: &str) -> Result<(), StartError> {
        self.unlent(app)?;
        self.run(app)?.stop()?;
        let dir = self.snapshot(me, group, app, true)?;
        self.said(group, app, act, &dir)?;
        remove(&self.held_at(app))
    }

    /// Move `app` on the yes to its offer: unlend it, stop it, take a last
    /// snapshot of its stopped state, and write the move naming it and its
    /// sum. Stopped before it is copied, as a stop with a copy is (`halt`),
    /// so what the app writes up to its stop is in the copy the next keeper
    /// starts from. A step before the move is written that fails is said,
    /// the app started again here as a restart starts it (`start`): from
    /// its own volumes, on the port it was lent from, and lent again. The
    /// move is tried again after [`RETRY`]. A write
    /// of the move that fails may have reached the record all the same, its
    /// answer lost: the record's fold says whether this computer keeps it
    /// still, and only then is it started again here. Its last copy is
    /// written down as the state held here before the move is written, so
    /// back after a crash, the move standing, nothing is copied as had.
    fn hand(&mut self, me: &str, app: &str, k: &Keeping, now: u64) {
        let Some((yes, r)) = k.offer.clone().zip(self.running.get(app).cloned()) else {
            return tracing::debug!(app, "keep: no yes, or not kept here, so not moved");
        };
        let failed = |keeper: &mut Keeper, why: String| {
            tracing::debug!(
                app,
                offer = yes.act,
                why,
                "keep: the move failed, so it waits to be tried again"
            );
            eprintln!("give: {app} did not move to {}’s computer: {why}", yes.person);
            keeper.failed.insert(app.into(), (yes.act.clone(), now));
            // Its act still held here: started again as a restart starts it.
            match keeper.start(me, &r.group, app, k, now) {
                Ok(again) => drop(keeper.running.insert(app.into(), again)),
                Err(why) => {
                    // Not running here: the next round starts it again.
                    eprintln!("give: {app} could not be started and lent again here: {why}");
                    keeper.running.remove(app);
                }
            }
        };
        if let Err(why) = self.svrngs.unshare(app) {
            return failed(self, format!("it could not be unlent: {why}"));
        }
        if let Err(why) = self.run(app).and_then(|run| Ok(run.stop()?)) {
            return failed(self, format!("it could not be stopped: {why}"));
        }
        let last = self.snapshot(me, &r.group, app, false).and_then(|dir| {
            prune(dir.parent().unwrap_or(&dir), KEEP);
            self.named(&r.group, &dir)
        });
        let (from, sum) = match last {
            Ok(last) => last,
            Err(why) => return failed(self, format!("its last copy was not taken: {why}")),
        };
        let held = self.held_at(app);
        if let Err(why) = write_held(&held, &r.group, &k.act, true, Some(r.at)) {
            return failed(self, format!("its last copy was not written down here: {why}"));
        }
        let moved = json!({ "kind": "moved", "app": app, "card": k.card, "over": k.act, "from": from, "sum": sum });
        if let Err(why) = self.record.write(&r.group, moved) {
            let acts = self.record.acts(&r.group);
            let stays = acts.map(|acts| give_fold::fold(&acts).apps.get(app).is_some_and(|now| now.act == k.act));
            tracing::debug!(app, %why, ?stays, "keep: the move's write failed: whether this computer keeps it still");
            match stays {
                Ok(true) => return failed(self, format!("the move was not written: {why}")),
                Ok(false) => tracing::debug!(app, "keep: the move was written, its answer lost"),
                Err(read) => {
                    // Stopped and unlent: the next round's fold starts it
                    // again here only if it keeps it still (`plan`, `start`).
                    eprintln!("give: whether {app}'s move was written can't be read yet: {read}");
                    self.failed.insert(app.into(), (yes.act.clone(), now));
                    return drop(self.running.remove(app));
                }
            }
        }
        tracing::debug!(
            app,
            to = yes.to,
            from,
            sum,
            "keep: stopped, and moved from its last copy"
        );
        self.running.remove(app);
        match remove(&held) {
            Ok(()) => println!("Moved {app} to {}’s computer, from its last copy.", yes.person),
            Err(why) => eprintln!("give: {app} moved: {why}"),
        }
    }

    /// Carry out the stop its person asked of `app`, kept by `k` in `group`
    /// (docs/APP_ACCESS_AND_STOP.md §4): the intention written down here
    /// and said in the record before anything is done, then unlent,
    /// stopped and seen gone, its stopped state copied apart, and the
    /// stop said naming that copy. Each step is safe to take again, so a
    /// crash at any point resumes here: a lend already gone, or a pod
    /// already absent, is done; a copy already whole, awaiting its word in
    /// the record, is said rather than taken again (`<dir>/<app>.stopping`).
    fn halt(&mut self, me: &str, group: &str, app: &str, k: &Keeping, now: u64) {
        let give_fold::State::StopPending(stop) = &k.state else {
            return tracing::debug!(app, act = k.act, "keep: no stop pending, so none carried out");
        };
        let at = self.dir.join(format!("{app}.stopping"));
        let kept = read_stopping(&at).filter(|(act, _)| *act == stop.act);
        tracing::debug!(app, stop = stop.act, begun = ?stop.begun, ?kept, "keep: a stop to carry out, as it stands");
        let wait = |keeper: &mut Keeper, why: String| {
            tracing::debug!(app, stop = stop.act, why, "keep: the stop waits to be tried again");
            eprintln!("give: {app} was not stopped yet: {why}");
            keeper.failed.insert(app.into(), (stop.act.clone(), now));
        };
        if kept.is_none()
            && let Err(why) = write(&at, &format!("{}\n", stop.act))
        {
            return wait(self, format!("the stop could not be written down here: {why}"));
        }
        if stop.begun.is_none() {
            let begun = json!({ "kind": "stop_begun", "app": app, "over": k.act, "stop": stop.act });
            if let Err(why) = self.record.write(group, begun) {
                return wait(self, format!("the group could not be told it began: {why}"));
            }
        }
        let step = |keeper: &mut Keeper, step: give_fold::StopStep, why: String| {
            keeper.stop_failed(group, app, k, &stop.act, step, why, now)
        };
        if let Err(why) = self.unlent(app) {
            return step(self, give_fold::StopStep::Unlend, why.to_string());
        }
        let card = match self.card(app) {
            Ok(card) => card.clone(),
            Err(why) => return step(self, give_fold::StopStep::Stop, why.to_string()),
        };
        let gone = self.name(app).map_err(StartError::from).and_then(|name| {
            App::new(&self.podman, &card, name.clone()).stop()?;
            match self.podman.answers(&["pod", "exists", name.as_str()]) {
                Ok(false) => Ok(()),
                Ok(true) => Err(StartError::File {
                    path: PathBuf::from(name.as_str()),
                    why: "it still runs after it was stopped".into(),
                }),
                Err(why) => Err(RunError::from(why).into()),
            }
        });
        if let Err(why) = gone {
            return step(self, give_fold::StopStep::Stop, why.to_string());
        }
        tracing::debug!(app, "keep: stopped, and seen gone");
        self.running.remove(app);
        let whole = |(from, sum): &(String, String)| {
            let folder = self.folders.get(group)?;
            (crate::runtime::sum(&folder.join(from)).ok().as_ref() == Some(sum)).then_some(())
        };
        let copy = match kept.and_then(|(_, copy)| copy).filter(|c| whole(c).is_some()) {
            Some(copy) => {
                tracing::debug!(
                    app,
                    from = copy.0,
                    "keep: the stopped copy is whole already, so said, not taken again"
                );
                Ok(copy)
            }
            None => self.last_copy(me, group, app, &card).and_then(|(from, sum)| {
                write(&at, &format!("{}\n{from}\n{sum}\n", stop.act))?;
                Ok((from, sum))
            }),
        };
        let (from, sum) = match copy {
            Ok(copy) => copy,
            Err(why) => return step(self, give_fold::StopStep::Copy, why.to_string()),
        };
        let stopped = json!({ "kind": "stopped", "app": app, "over": k.act, "stop": stop.act, "card": card.version, "from": from, "sum": sum });
        if let Err(why) = self.record.write(group, stopped) {
            return wait(
                self,
                format!("it is stopped and copied, and the group could not be told: {why}"),
            );
        }
        tracing::debug!(app, from, sum, "keep: stopped with a copy, and said");
        if let Err(why) = write_held(&self.held_at(app), group, &k.act, true, None).and_then(|()| remove(&at)) {
            eprintln!("give: {why}");
        }
        println!("Stopped {app} for the group; its last copy is kept in the group's folder.");
    }

    /// A step of the stop `stop` of `app` that failed: tried again after
    /// [`RETRY`], the app neither started nor lent again, and said in the
    /// record once for each failure that differs from the last.
    #[expect(
        clippy::too_many_arguments,
        reason = "a stop's failure names its keeping, its stop, its step and why"
    )]
    fn stop_failed(
        &mut self,
        group: &str,
        app: &str,
        k: &Keeping,
        stop: &str,
        step: give_fold::StopStep,
        why: String,
        now: u64,
    ) {
        let step = step.as_str();
        tracing::debug!(
            app,
            stop,
            step,
            why,
            "keep: a step of the stop failed; it is tried again, the app not started"
        );
        eprintln!("give: {app} was not stopped with a copy: {step} failed: {why}");
        self.failed.insert(app.into(), (stop.into(), now));
        let said = format!("{step} {why}");
        if self.said_stop.get(stop) == Some(&said) {
            return tracing::debug!(app, stop, step, "keep: that failure is said already");
        }
        let failed =
            json!({ "kind": "stop_failed", "app": app, "over": k.act, "stop": stop, "step": step, "why": why });
        match self.record.write(group, failed) {
            Ok(()) => drop(self.said_stop.insert(stop.into(), said)),
            Err(e) => eprintln!("give: could not tell the group {app}'s stop failed: {e}"),
        }
    }

    /// The stopped state of `app`, copied apart where nothing removes it,
    /// `<folder>/give/<app>/<me>/stopped/<time>/`, and checked whole: each
    /// file a copy is made of, its card's bytes among them. Its path in
    /// the group's folder, and its sum.
    fn last_copy(&self, me: &str, group: &str, app: &str, card: &Card) -> Result<(String, String), StartError> {
        let folder = self.folder(group)?;
        let into = folder.join("give").join(app).join(me).join("stopped");
        let dir = (App::new(&self.podman, card, self.name(app)?).snapshot_at(&into, self.stamp)?).dir;
        let files = (card.state.iter()).flat_map(|v| [format!("{v}.tar"), format!("{v}.root")]);
        for f in files.chain(["card".into(), CARD.into()]) {
            if !dir.join(&f).is_file() {
                let why = format!("the copy has no {f}");
                return Err(StartError::File { path: dir, why });
            }
        }
        let (from, sum) = self.named(group, &dir)?;
        tracing::debug!(app, from, sum, "keep: the stopped state copied apart, whole");
        Ok((from, sum))
    }

    /// Unlend `app`, stop it, copy its stopped state `as` given, so what it
    /// writes up to its stop is in the copy: each step said if it fails,
    /// and the next still taken. A copy as it had it leaves nothing held
    /// here to copy again.
    fn stop(&mut self, me: &str, app: &str, copy: Option<As>) {
        if let Err(why) = self.svrngs.unshare(app) {
            eprintln!("give: {app} could not be unlent: {why}");
        }
        if let Err(why) = self.run(app).and_then(|run| Ok(run.stop()?)) {
            eprintln!("give: {app} could not be stopped: {why}");
        }
        let copied = copy.map(|copy| self.copy(me, app, copy == As::Had));
        if let Some(Err(why)) = &copied {
            eprintln!("give: {app} was not copied to the group as it stopped: {why}");
        }
        let held = self.held_at(app);
        let wrote = match (copy, &copied, self.running.remove(app)) {
            (Some(As::Had), Some(Ok(())), _) | (None, _, _) => remove(&held),
            (Some(As::Kept), Some(Ok(())), Some(r)) => write_held(&held, &r.group, &r.act, true, Some(r.at)),
            _ => Ok(()),
        };
        if let Err(why) = wrote {
            eprintln!("give: {why}");
        }
    }

    /// Every app this computer keeps, stopped cleanly: a last copy each,
    /// of its stopped state.
    pub fn stop_all(&mut self, me: &str) {
        let apps: Vec<_> = self.running.keys().cloned().collect();
        for app in apps {
            self.stop(me, &app, Some(As::Kept));
            println!("Stopped keeping {app}, its last state copied to the group.");
        }
    }
}

/// How a stopping app is copied: as this computer keeps it, or as it had
/// it once another keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum As {
    Kept,
    Had,
}

/// The state written down at `path`: its keeping's act, which names it
/// in any group, its group, `copied` once a clean stop copied it, and the
/// port it was lent from, each on a line of its own, a line left empty
/// for one that is not. A file give-app-keep's program wrote holds the act
/// alone; one from before ports were written down, no port.
fn read_held(path: &Path) -> Option<Held> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let (act, group) = (lines.next()?.to_string(), lines.next().unwrap_or_default().to_string());
    Some(Held {
        group,
        act,
        copied: lines.next() == Some("copied"),
        at: lines.next().and_then(|at| at.parse().ok()),
    })
}

fn write_held(path: &Path, group: &str, act: &str, copied: bool, at: Option<u16>) -> Result<(), StartError> {
    let (copied, at) = (if copied { "copied" } else { "" }, at.map(|at| at.to_string()));
    write(path, &format!("{act}\n{group}\n{copied}\n{}\n", at.unwrap_or_default()))
}

/// Where a started app's door listens on this computer's loopback: `held`,
/// the port it was lent from, if it is free still, so svrngs's lend from
/// it stands as it was; else a free one.
pub fn port(transport: Transport, held: Option<u16>) -> std::io::Result<u16> {
    let held = held.filter(|p| free(transport, *p));
    held.map_or_else(|| crate::check::free_port(transport), Ok)
}

/// Whether nothing holds `port` on this computer's loopback for
/// `transport`, so nothing answers a lend made from it.
pub fn free(transport: Transport, port: u16) -> bool {
    match transport {
        Transport::Tcp => std::net::TcpListener::bind(("127.0.0.1", port)).is_ok(),
        Transport::Udp => std::net::UdpSocket::bind(("127.0.0.1", port)).is_ok(),
    }
}

/// A stop written down at `path`: its act, and the copy taken of it once
/// there is one, its path and sum.
fn read_stopping(path: &Path) -> Option<(String, Option<(String, String)>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines().map(String::from);
    let act = lines.next()?;
    Some((act, lines.next().zip(lines.next())))
}

/// The card the copy at `copy` keeps, read by the card's rules and the
/// version `card` names, before it is restored (docs/APP_ACCESS_AND_STOP.md
/// B5). A copy from before copies kept their card has none to check.
fn pinned(copy: &Path, app: &str, card: &str) -> Result<(), StartError> {
    let at = copy.join(CARD);
    let text = match std::fs::read_to_string(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(app, copy = %copy.display(), "keep: a copy from before copies kept their card");
            return Ok(());
        }
        read => read.map_err(|e| file(&at, e))?,
    };
    let refused = |why: String| {
        tracing::debug!(app, copy = %copy.display(), why, "keep: refused: the copy's card");
        StartError::CopyCard { app: app.into(), why }
    };
    let kept = Card::parse(&text).map_err(|e| refused(e.to_string()))?;
    if kept.version != card {
        return Err(refused(format!(
            "it is version {}, and the act names {card}",
            kept.version
        )));
    }
    Ok(())
}

fn remove(path: &Path) -> Result<(), StartError> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(file(path, e).into()),
        _ => Ok(()),
    }
}

/// The snapshots under `dir` past the newest `keep`, removed. A snapshot's
/// name is when it was taken, in milliseconds (runtime.rs `snapshot`).
fn prune(dir: &Path, keep: usize) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut taken: Vec<(u128, PathBuf)> = read
        .flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.parse().ok()?, e.path())))
        .collect();
    taken.sort();
    let old = taken.len().saturating_sub(keep);
    for (_, path) in taken.into_iter().take(old) {
        let removed = std::fs::remove_dir_all(&path);
        tracing::debug!(path = %path.display(), ?removed, "keep: an older copy removed");
    }
}

fn write(path: &Path, text: &str) -> Result<(), StartError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| file(dir, e))?;
    }
    Ok(std::fs::write(path, text).map_err(|e| file(path, e))?)
}
