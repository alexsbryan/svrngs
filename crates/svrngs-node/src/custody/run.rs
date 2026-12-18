// SPDX-License-Identifier: AGPL-3.0-or-later
//! Custody at its edge: each round folds Give's acts, plans, and acts through the controller, record and lends. Every
//! step is level across rounds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use give_fold::{Keeping, StopStep};
use serde_json::{json, Value};
use svrngs_keeper::card::Protocol;
use svrngs_keeper::podman::Podman;
use svrngs_keeper::runtime::{self, App, Health};
use tokio::runtime::Handle;

use super::{cards, plan, readiness, resay, Held, Running, Step, APP, EVERY, KEEP};
use crate::keep::control::{Control, Edit, Report};
use crate::keep::{
    Boot, Card, Copy, Images, Name, Origin, Program, Rules, Source, Status, Waits, Want,
};
use crate::node::Asking;

/// How long a round waits for the next: Give's keeper program's.
const ROUND: Duration = Duration::from_secs(2);

/// The origin a kept app's program is kept under.
pub const ORIGIN: &str = "give";

/// What the layer remembers from one round to the next; lost with svrngs,
/// and read again from the controller, the record and its files.
#[derive(Default)]
struct Memo {
    /// Each app's last start, move or stop that failed: its act, and when.
    failed: BTreeMap<String, (String, u64)>,
    /// When each kept app was last copied, and when it started.
    snapshot: BTreeMap<String, u64>,
    began: BTreeMap<String, u64>,
    /// The refusals and waits already said, so a round says each once.
    told: BTreeSet<String>,
    /// The failure last said of each stop, by its act.
    said_stop: BTreeMap<String, String>,
    folders: BTreeMap<String, PathBuf>,
    /// Whether what Give's own program left here was taken up this run.
    taken_up: bool,
}

/// The layer, its rounds run beside the node's: nothing is done until a
/// controller runs here and its person lends from this computer.
pub(crate) fn spawn(at: Asking) -> n0_future::task::AbortOnDropHandle<()> {
    let run = async move {
        let mut memo = Memo::default();
        loop {
            tokio::time::sleep(ROUND).await;
            let (at, handle) = (at.clone(), Handle::current());
            let ran = tokio::task::spawn_blocking(move || {
                round(&at, &handle, &mut memo);
                memo
            });
            memo = ran.await.unwrap_or_else(|e| {
                tracing::error!(target: "custody", error = %e, "custody: a round ended in a panic, so what it remembered is read again");
                Memo::default()
            });
        }
    };
    n0_future::task::AbortOnDropHandle::new(tokio::spawn(run))
}

/// The custody folder in the data dir `data_dir`.
pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("custody")
}

/// Whether this computer's person lends from it: "Allow your groups to run apps on this computer".
pub fn lending(data_dir: &Path) -> bool {
    dir(data_dir).join("lending").is_file()
}

/// "Allow your groups to run apps on this computer" turned `on` or off, as its person asked on
/// their home page; why where it could not be written.
pub fn lend_from_here(data_dir: &Path, on: bool) -> Result<(), String> {
    let at = dir(data_dir).join("lending");
    let done = match on {
        true => std::fs::create_dir_all(dir(data_dir)).and_then(|()| std::fs::write(&at, "")),
        false => crate::declared::gone(&at).map(drop),
    };
    tracing::debug!(target: "custody", on, error = ?done.as_ref().err(), "custody: lending from this computer turned on or off by its person");
    done.map_err(|e| format!("{}: {e}", at.display()))
}

/// The program a kept app runs as: `give-<app>`, with a test's labels, so a test's computers sharing one Mac's launchd
/// and Podman name theirs apart.
pub fn name(app: &str) -> Option<Name> {
    Name::new(&crate::job::label(&format!("give-{app}"))).ok()
}

/// One round's reach: the node, the controller, this computer's key, its
/// Podman and the time.
struct Here<'a> {
    at: &'a Asking,
    handle: &'a Handle,
    control: &'a Control,
    report: Report,
    me: String,
    /// The Podman the controller runs programs of images by here
    /// (svrngs-keeper keep/os.rs `Os::podman`), or why there is none.
    podman: Result<Podman, String>,
    now: u64,
}

fn round(at: &Asking, handle: &Handle, memo: &mut Memo) {
    let data_dir = &at.door.data_dir;
    let Ok(keep) = &*at.keep else {
        return tracing::trace!(target: "custody", "custody: no controller runs here, so nothing is kept for a group");
    };
    // Nothing for a group while Give's own program may run: starting an app it keeps would remove the volumes that
    // program runs it from.
    memo.taken_up = memo.taken_up || take_up(keep, data_dir, &mut memo.told);
    if !memo.taken_up {
        return tracing::debug!(target: "custody", "custody: Give's program from before this release may still run, so nothing is kept for a group yet");
    }
    let lends = lending(data_dir);
    let Some(report) = keep.control().report() else {
        return tracing::warn!(target: "custody", "custody: the controller has stopped, so nothing is kept for a group");
    };
    let now = crate::door::unix_now().and_then(|t| u64::try_from(t).ok());
    let here = Here {
        at,
        handle,
        control: keep.control(),
        report,
        me: at.host.actor.to_string(),
        podman: keep.podman(),
        now: now.unwrap_or_default(),
    };
    here.tidy_copies();
    if !lends {
        tracing::trace!(target: "custody", "custody: its person does not lend from this computer, so what it keeps is put to rest");
        return here.rest(memo);
    }
    // Heard before the acts: a round that ends between the two only adds
    // to them, so acts read as heard from are never older than that.
    let rounds = *at.door.ring.rounds.borrow();
    let heard = super::heard(rounds.ended, rounds.answered);
    let groups = match at.host.rail.namespaces() {
        Ok(groups) => groups,
        Err(e) => {
            return tracing::warn!(target: "custody", error = %e, "custody: the groups held here can't be read, so nothing is done this round")
        }
    };
    let (mut folds, mut cannot) = (Vec::new(), BTreeMap::new());
    for group in groups {
        let Some(acts) = acts(at, &group) else {
            continue;
        };
        let kept = give_fold::fold(&acts);
        let folder = crate::folder::dirs_of(data_dir, &group).ok();
        if let Some(folder) = folder.and_then(|f| f.into_iter().next()) {
            memo.folders.insert(group.clone(), folder);
        }
        let shelf = memo.folders.get(&group).map(|f| f.join(cards::SHELF));
        let shelf = shelf.and_then(|f| std::fs::read(f).ok());
        let cannot = cannot
            .entry(group.clone())
            .or_insert(here.cannot(shelf.as_deref()));
        if kept.can_keep.contains_key(&here.me) && resay(&acts, &here.me, cannot) {
            tracing::debug!(target: "custody", group, %cannot, "custody: what this computer can't run changed, so said again");
            here.say(&group, readiness(cannot.clone()));
        }
        for r in kept
            .refused
            .iter()
            .filter(|r| memo.told.insert(r.act.clone()))
        {
            tracing::debug!(target: "custody", group, act = r.act, refusal = r.code(), why = %r, "custody: the fold refused an act");
        }
        folds.push((group, heard, kept));
    }
    let held = here.held();
    let running = here.running(&held, memo);
    here.machine(&running);
    let failed = &memo.failed;
    let steps = plan(&here.me, &folds, &running, &held, failed, here.now, every());
    tracing::debug!(target: "custody", groups = folds.len(), held = held.len(), steps = steps.len(), "custody: what this computer does for its groups' apps now");
    // An app a step starts or stops is lent at a later round: this round's report predates the step and would relend
    // what it just unlent (G-HAD-02).
    let changed: BTreeSet<String> = (steps.iter())
        .filter_map(Step::changes)
        .map(str::to_owned)
        .collect();
    for step in steps {
        tracing::debug!(target: "custody", ?step, "custody: a step");
        here.step(step, &cannot, memo);
    }
    let running = (running.into_iter())
        .filter(|(app, _)| !changed.contains(app))
        .collect();
    tracing::debug!(target: "custody", ?changed, "custody: apps a step changed this round, lent at a later one");
    here.lend_kept(&running, memo);
}

/// Takes up Give's own program's leftovers first ([`super::adopt`]): retired, its pods removed, volumes kept. Whether
/// taken; a failed retire said once.
fn take_up(keep: &crate::keep::mine::Keep, data_dir: &Path, told: &mut BTreeSet<String>) -> bool {
    let retired = keep.retire_give();
    match &retired {
        Err(why) if told.insert("give retire".into()) => {
            tracing::warn!(target: "custody", "Give's program from before this release could not be stopped, so svrngs keeps no group's app until it is: {why}")
        }
        _ => {}
    }
    let give = std::env::var_os("HOME").map(|h| super::adopt::dir(Path::new(&h)));
    let Some(taken) = super::adopt::take_up(data_dir, give.as_deref(), retired) else {
        return false;
    };
    for app in taken {
        let (Some(name), Ok(podman)) = (name(&app), keep.podman()) else {
            continue;
        };
        let pod = podman.run(&["pod", "rm", "--force", "--ignore", name.as_str()]);
        tracing::debug!(target: "custody", app, ?pod, "custody: the pod Give's own program ran it in removed, its volumes kept");
    }
    true
}

/// How often a kept app is copied: [`EVERY`], or a test's
/// `GIVE_TEST_EVERY`, as Give's keeper program read it.
fn every() -> Duration {
    let set = std::env::var("GIVE_TEST_EVERY")
        .ok()
        .and_then(|s| s.parse().ok());
    set.map_or(EVERY, Duration::from_secs)
}

/// Give's acts in `group`, kinds without the prefix, as its carried page reads them; none where the record can't be
/// read.
fn acts(at: &Asking, group: &str) -> Option<Vec<Value>> {
    let admission = at.host.rail.admission(group).ok()?;
    admission.app_wire(APP).ok()
}

/// Why a start was not made this round.
enum Unstarted {
    /// It waits on something, said once by its key.
    Waits(String, String),
    /// It failed and why; and whether the group is told so its people can choose again: a copy that won't start, or a
    /// card this computer can't run.
    Failed(String, bool),
}

impl From<String> for Unstarted {
    fn from(why: String) -> Unstarted {
        Unstarted::Failed(why, false)
    }
}

fn give_owner(name: &Name, was: Option<&Program>) -> Result<(), String> {
    if was.is_some_and(|p| p.origin.0 != ORIGIN) {
        tracing::debug!(target: "custody", name = name.as_str(), "custody: refused another owner's program");
        return Err("another program is already kept under this name".into());
    }
    Ok(())
}

fn give_edit(control: &Control, name: &Name, edit: Edit) -> Result<(), String> {
    let owned = name.clone();
    control.change(
        name,
        Box::new(move |was| give_owner(&owned, was).and_then(|()| edit(was))),
    )
}

impl Here<'_> {
    /// A keeper writes only a record in Give's part. Keep its typed result until the caller reports it.
    fn said(&self, group: &str, payload: Value) -> Result<(), String> {
        let entry =
            svrngs_core::grant::entry(APP, &json!({"op": payload})).ok_or("it names no kind")?;
        let act = svrngs_core::RailAct::from_json(entry).map_err(|e| e.to_string())?;
        let command = svrngs_core::Append { act };
        let done = self.at.host.rail.commit_said(group, &command);
        tracing::debug!(target: "custody", group, kind = %payload["kind"], accepted = matches!(done, Ok(Ok(_))), "custody: Give's entry in the group's record");
        done.map_err(|e| e.to_string())?
            .map(|_| ())
            .map_err(|why| format!("the record refused it ({why:?})"))
    }

    fn say(&self, group: &str, payload: Value) {
        if let Err(why) = self.said(group, payload) {
            tracing::warn!(target: "custody", "Could not say so in {group}: {why}");
        }
    }

    fn held_at(&self, app: &str) -> PathBuf {
        dir(&self.at.door.data_dir).join("held").join(app)
    }

    fn copy_at(&self, app: &str) -> PathBuf {
        dir(&self.at.door.data_dir).join("copy").join(app)
    }

    /// Removes each copy under `copy/` no restore waits on. Read before this round's steps, so one a start just took
    /// waits for the next.
    fn tidy_copies(&self) {
        let Ok(read) = std::fs::read_dir(dir(&self.at.door.data_dir).join("copy")) else {
            return;
        };
        for e in read.flatten() {
            let app = e.file_name().to_string_lossy().into_owned();
            let waits = self.program(&app).is_some_and(|(name, p)| match &p.source {
                Source::Images { from: Some(c), .. } => {
                    let applied = self.report.applied.get(&name);
                    applied.and_then(|a| a.restored.as_deref()) != Some(c.id.as_str())
                }
                _ => false,
            });
            tracing::debug!(target: "custody", app, waits, "custody: a copy taken for a start, kept while its restore waits");
            if !waits {
                let removed = std::fs::remove_dir_all(e.path());
                tracing::debug!(target: "custody", app, ?removed, "custody: a copy taken for a start, removed");
            }
        }
    }

    /// The state each app's volumes hold here ([`Held`]).
    fn held(&self) -> BTreeMap<String, Held> {
        let Ok(read) = std::fs::read_dir(dir(&self.at.door.data_dir).join("held")) else {
            return BTreeMap::new();
        };
        let held =
            |e: std::fs::DirEntry| Some((e.file_name().into_string().ok()?, read_held(&e.path())?));
        read.flatten().filter_map(held).collect()
    }

    /// `app`'s program in the controller's intent, where it is one of ours.
    fn program(&self, app: &str) -> Option<(Name, &Program)> {
        let name = name(app)?;
        let program = self.report.intent.get(&name)?;
        (program.origin.0 == ORIGIN).then_some((name, program))
    }

    /// The card `app`'s program runs, where one does.
    fn card_of(&self, app: &str) -> Option<&Card> {
        self.kept(app).map(|(_, _, card)| card)
    }

    /// `app`'s program and the card it runs, where it runs one.
    fn kept(&self, app: &str) -> Option<(Name, &Program, &Card)> {
        let (name, program) = self.program(app)?;
        Some((name, program, images_of(program)?.card()))
    }

    /// What this computer keeps now: each app whose volumes hold an uncopied keeping, its program wanted running, or
    /// stopping and copied but not yet said.
    fn running(&self, held: &BTreeMap<String, Held>, memo: &mut Memo) -> BTreeMap<String, Running> {
        let mut running = BTreeMap::new();
        for (app, h) in held.iter().filter(|(_, h)| !h.copied) {
            let Some((_, program)) = self.program(app) else {
                continue;
            };
            let Source::Images {
                images,
                from,
                when_stopped,
            } = &program.source
            else {
                continue;
            };
            if program.want == Want::Stopped && when_stopped.is_none() {
                continue;
            }
            // Ended cleanly but not started by this svrngs: it ran until the computer went down (Boot::WhenAsked). Not
            // kept now, so a round restarts or copies it.
            let name = name(app);
            let status = name.as_ref().and_then(|n| self.report.programs.get(n));
            if matches!(status, Some(Status::Ended(None))) && !memo.began.contains_key(app) {
                tracing::debug!(target: "custody", app, "custody: ended before this svrngs came up, so not kept now until a round starts it");
                continue;
            }
            let r = Running {
                group: h.group.clone(),
                act: h.act.clone(),
                at: images.at(),
                snapshot: *memo.snapshot.entry(app.clone()).or_insert(self.now),
                began: memo.began.get(app).copied().unwrap_or_default(),
                from: from.as_ref().map(|c| c.id.clone()),
            };
            running.insert(app.clone(), r);
        }
        tracing::debug!(target: "custody", running = ?running.keys().collect::<Vec<_>>(), "custody: what this computer keeps now");
        running
    }

    /// Podman's machine started for each kept app that waits on it ([`waits_on_machine`]), as Give's program did: a
    /// Mac's machine stops with the Mac.
    fn machine(&self, running: &BTreeMap<String, Running>) {
        for app in running.keys() {
            let Some((name, program)) = self.program(app) else {
                continue;
            };
            let card = waits_on_machine(program, self.report.programs.get(&name));
            let (Some(card), Ok(podman)) = (card, self.podman()) else {
                continue;
            };
            let made = svrngs_keeper::machine::ensure(podman, card);
            tracing::debug!(target: "custody", app, ?made, "custody: Podman's machine made ready for an app kept here that waits on it");
        }
    }

    fn step(&self, step: Step, cannot: &BTreeMap<String, Value>, memo: &mut Memo) {
        match step {
            Step::Ready { group } => match self.ready() {
                Ok(()) => {
                    let cannot = cannot.get(&group).cloned().unwrap_or_else(|| json!({}));
                    if self.said(&group, readiness(cannot)).is_ok() {
                        tracing::info!(target: "custody", "This computer can keep apps for {group} now.");
                    }
                }
                Err(why) => {
                    tracing::debug!(target: "custody", group, why, "custody: not ready, so not said")
                }
            },
            Step::Refuse { group, app, why } => {
                tracing::debug!(target: "custody", group, app, why, "custody: refused")
            }
            Step::Wait { group, app, act } => {
                tracing::debug!(target: "custody", group, app, act, "custody: not started yet: svrngs has not heard from the group since it came up, so its record here may be an older one");
                if memo.told.insert(format!("{act}#heard")) {
                    tracing::info!(target: "custody", "Waiting to hear from the group before starting {app}.");
                }
            }
            Step::Start {
                group,
                app,
                keeping,
            } => self.start(&group, &app, &keeping, memo),
            Step::Snapshot { app } => self.copy_live(&app, memo),
            Step::Check { app } => self.check(&app, memo),
            Step::Move { app, keeping } => self.hand(&app, &keeping, memo),
            Step::Halt {
                group,
                app,
                keeping,
            } => self.halt(&group, &app, &keeping, memo),
            Step::Stop { app, why, copy } => {
                tracing::debug!(target: "custody", app, why, copy, "custody: stopping");
                match self.held().remove(&app) {
                    Some(h) if copy => self.had(&h.group, &app, &h.act, memo),
                    _ => {
                        self.unlent(&app);
                        self.stop(&app);
                        remove(&self.held_at(&app));
                    }
                }
                tracing::info!(target: "custody", "Stopped keeping {app}: {why}.");
            }
            Step::Had { group, app, act } => self.had(&group, &app, &act, memo),
        }
    }

    /// Shelf cards this computer can't run now, with why (Rosetta off in Podman's machine; give-install (c)); said with
    /// `ready`. An unreadable one is traced.
    fn cannot(&self, shelf: Option<&[u8]>) -> Value {
        use svrngs_keeper::machine::{needs_rosetta, rosetta_off};
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        let cards = shelf.map(cards::all).unwrap_or_default().into_iter();
        let needs = cards.filter(|(_, card)| needs_rosetta(card, os, arch));
        let needs: serde_json::Map<_, _> =
            needs.map(|(kind, _)| (kind, json!("rosetta"))).collect();
        let off = if needs.is_empty() {
            Ok(false)
        } else {
            (self.podman()).and_then(|p| rosetta_off(p).map_err(|e| e.to_string()))
        };
        match off {
            Ok(true) => Value::Object(needs),
            Ok(false) => json!({}),
            Err(why) => {
                tracing::debug!(target: "custody", %why, "custody: whether Podman's machine has Rosetta on can't be read, so nothing is said of it");
                json!({})
            }
        }
    }

    /// Whether this computer can keep: Podman answers here, rootless
    /// (svrngs-keeper's `runtime::rootless`, the one judge of it).
    fn ready(&self) -> Result<(), String> {
        let rootless = runtime::rootless(self.podman()?);
        rootless.map(drop).map_err(|e| e.to_string())
    }

    fn podman(&self) -> Result<&Podman, String> {
        self.podman.as_ref().map_err(Clone::clone)
    }

    /// How `name`, running `card`, stands as Podman says it.
    fn health(&self, card: &Card, name: Name) -> Result<Health, String> {
        let app = App::new(self.podman()?, card, name);
        app.health().map_err(|e| e.to_string())
    }

    fn folder(&self, group: &str, memo: &Memo) -> Result<PathBuf, String> {
        let none = || {
            format!("this computer keeps no folder of {group}, so it has nowhere to keep copies of the app")
        };
        memo.folders.get(group).cloned().ok_or_else(none)
    }

    fn start(&self, group: &str, app: &str, k: &Keeping, memo: &mut Memo) {
        match self.started(group, app, k, memo) {
            Ok(at) => {
                if !write_held(&self.held_at(app), group, &k.act, false) {
                    tracing::warn!(target: "custody", group, app, act = k.act, "Keeper accepted the start, but its keeping could not be recorded.");
                    return;
                }
                memo.failed.remove(app);
                memo.began.insert(app.into(), self.now);
                memo.snapshot.insert(app.into(), self.now);
                tracing::info!(target: "custody", "Keeping {app} for {group}, on 127.0.0.1:{at}.");
            }
            Err(Unstarted::Waits(key, words)) => {
                tracing::debug!(target: "custody", group, app, act = k.act, words, "custody: the start waits");
                if memo.told.insert(key) {
                    tracing::info!(target: "custody", "{words}");
                }
            }
            Err(Unstarted::Failed(why, tell)) => {
                let from = k.from.as_ref().map_or("", |_| " from its copy");
                tracing::warn!(target: "custody", "{app} did not start here{from}: {why}");
                memo.failed.insert(app.into(), (k.act.clone(), self.now));
                if tell {
                    self.say_failed(group, app, &k.act);
                }
            }
        }
    }

    /// Starts `app` for keeping `k` on its port: from `k`'s copy, else its volumes' state, else from none; or why not.
    /// Lent once healthy (`lend_kept`).
    fn started(&self, group: &str, app: &str, k: &Keeping, memo: &Memo) -> Result<u16, Unstarted> {
        let name = name(app).ok_or_else(|| format!("{app} is not a program's name"))?;
        give_owner(&name, self.report.intent.get(&name))?;
        let card = self.card(group, app, k, memo)?;
        if !card.asks.is_empty() && !k.agreed {
            return Err(format!(
                "whoever keeps {app} has not said yes to what its makers ask of whoever runs it"
            )
            .into());
        }
        let folder = self.folder(group, memo)?;
        let holds = read_held(&self.held_at(app)).is_some_and(|h| h.act == k.act);
        // What ran before, another keeping's, is stopped and copied first
        // (plan's `Stop` and `Had`): until its program has settled, wait.
        let was = self.program(app);
        let other = was
            .as_ref()
            .is_some_and(|(_, p)| matches!(p.want, Want::Running { .. }) && !holds);
        if self.report.changing.contains(&name) || other {
            let words = format!("{app} waits for what ran before it here to stop.");
            return Err(Unstarted::Waits(format!("{}#busy", k.act), words));
        }
        // Taken once nothing it waits on is left, so a wait never takes it
        // again each round.
        let from = match (&k.from, &k.sum, holds) {
            (Some(from), Some(sum), false) => {
                let copy = (folder.as_path(), from.as_str());
                let checks = (sum.as_str(), k.card.as_str());
                let path = take_copy(app, copy, &self.copy_at(app), checks, &k.act)?;
                Some(Copy {
                    id: k.act.clone(),
                    path,
                })
            }
            _ => None,
        };
        // Podman's machine made ready on a Mac, as Give's program made it.
        let machine = svrngs_keeper::machine::ensure(self.podman()?, &card);
        tracing::debug!(target: "custody", app, ?machine, "custody: Podman's machine made ready for a start, on a Mac");
        machine.map_err(|e| e.to_string())?;
        // Podman as root starts nothing, and touches no pod or volume.
        self.ready()?;
        let clean = (!holds && from.is_none()).then(|| card.clone());
        // A program here keeps its port across starts, as its lend does.
        let at = match was.and_then(|(_, p)| images_of(p)).map(Images::at) {
            Some(at) => at,
            None => svrngs_keeper::runtime::free_port(card.door.protocol.transport())
                .map_err(|e| format!("no port is free on this computer: {e}"))?,
        };
        let started = self.report.applied.get(&name).map_or(0, |a| a.started);
        let images = Images::of(card, at, true).map_err(|why| why.to_string())?;
        let program = Program {
            source: Source::Images {
                images,
                from,
                when_stopped: None,
            },
            rules: Rules::default(),
            // Never at login on its own: a round starts it once svrngs has
            // heard from the group (G-HAD-02).
            boot: Boot::WhenAsked,
            want: Want::Running {
                starts: started + 1,
            },
            origin: Origin(ORIGIN.into()),
        };
        if let Some(card) = clean {
            // Claim the name before resetting volumes. A personal start cannot take a name Keeper already owns.
            let stopped = Program {
                want: Want::Stopped,
                ..program.clone()
            };
            give_edit(self.control, &name, Box::new(move |_| Ok(Some(stopped))))?;
            let wiped = App::new(self.podman()?, &card, name.clone()).remove();
            wiped.map_err(|why| format!("its old state could not be removed: {why}"))?;
        }
        give_edit(self.control, &name, Box::new(move |_| Ok(Some(program))))?;
        Ok(at)
    }

    /// The card of `app` the keeping names, from the shelf this computer's
    /// person runs ([`cards`]), or why none.
    fn card(&self, group: &str, app: &str, k: &Keeping, memo: &Memo) -> Result<Card, Unstarted> {
        let now = memo
            .folders
            .get(group)
            .and_then(|f| std::fs::read(f.join(cards::SHELF)).ok());
        let folders = &self.at.door.folders;
        let runs = (self.handle).block_on(folders.yes_at(group, APP, cards::SHELF, &self.me));
        let runs = runs.unwrap_or_else(|(_, why)| {
            tracing::debug!(target: "custody", group, why, "custody: the shelf its person runs can't be read");
            None
        });
        let wanted = &k.card;
        let known = known(memo.folders.get(group).map(PathBuf::as_path), app);
        // A card new here waits for its person's yes (can-e71d529ac3eb); one this computer can't run is told to the
        // group (G-START-06), never left as starting.
        let told = |why: String| Unstarted::Failed(why, true);
        let decided = match cards::card(runs.as_deref(), now.as_deref(), app, wanted, &known) {
            Err(cards::Missing::Unsaid) if self.carried(app, k) => {
                cards::card(now.as_deref(), now.as_deref(), app, wanted, &known)
            }
            decided => decided,
        };
        decided.map_err(|missing| match missing {
            cards::Missing::Unsaid => Unstarted::Waits(
                format!("{}#yes", k.act),
                format!("{app} waits for you to say yes to Give's cards in {group}, on your home page."),
            ),
            cards::Missing::Other { here: Some(here) } => told(format!(
                "it was started with version {wanted} of its card, and this computer has version {here}. Start it with the card this computer has, or on another computer"
            )),
            cards::Missing::Other { here: None } => told(format!(
                "the group's shelf has no card for {app} at version {wanted}. Start it again from Give's page once the shelf has it"
            )),
            cards::Missing::Unread(why) => told(format!(
                "its card on the group's shelf can't be read ({why}). Put a card that reads on the shelf, then start it again"
            )),
        })
    }

    /// Whether keeping `k` is one Give's own program ran on its person's yes: the act `yes/<app>` names (custody/adopt.rs).
    fn carried(&self, app: &str, k: &Keeping) -> bool {
        let ran = std::fs::read_to_string(dir(&self.at.door.data_dir).join("yes").join(app));
        let yes = ran.as_deref().is_ok_and(|ran| ran.trim_end() == k.act);
        tracing::debug!(target: "custody", app, act = k.act, ran = ?ran.as_ref().ok(), yes, "custody: a card its person hasn't said yes to here, run where Give's program ran it on their yes");
        yes
    }

    /// Say in `group` that `app`, started by `act`, did not start here.
    fn say_failed(&self, group: &str, app: &str, act: &str) {
        match self.said(group, json!({ "kind": "failed", "app": app, "over": act })) {
            Ok(()) => {
                tracing::info!(target: "custody", "Told the group {app} didn't start here, so its people can choose again.")
            }
            Err(why) => {
                tracing::warn!(target: "custody", "Could not tell the group {app} didn't start here: {why}")
            }
        }
    }

    /// An app that gave up, exited or failed health within [`give_fold::plan::EARLY`] did not start: unlent, stopped,
    /// and, if from a copy, the record told.
    fn check(&self, app: &str, memo: &mut Memo) {
        let (Some(r), Some((name, program, card))) = (self.held().remove(app), self.kept(app))
        else {
            return;
        };
        let health = self.health(card, name.clone());
        let since = self
            .now
            .saturating_sub(memo.began.get(app).copied().unwrap_or(self.now));
        let given = card.services.iter().filter_map(|s| s.health.as_ref());
        let given = given.map(|h| h.start_period + h.interval * h.retries).max();
        let late = given.is_some_and(|g| since > g.as_secs());
        let status = self.report.programs.get(&name);
        tracing::debug!(target: "custody", app, act = r.act, ?status, ?health, since, late, "custody: still running, within a minute of its start?");
        let why = match (status, health) {
            (Some(Status::Ended(Some(why))), _) => format!("its manager gave up on it ({why})"),
            (_, Ok(Health::Exited { service, code })) => {
                format!("{service} exited with code {code}")
            }
            (_, Ok(Health::Starting { service })) if late => {
                format!("{service} did not become healthy in the time its card gives it")
            }
            _ => return,
        };
        tracing::warn!(target: "custody", "{app} did not start here: {why}");
        self.unlent(app);
        self.stop(app);
        remove(&self.held_at(app));
        memo.failed.insert(app.into(), (r.act.clone(), self.now));
        if matches!(&program.source, Source::Images { from: Some(_), .. }) {
            self.say_failed(&r.group, app, &r.act);
        }
    }

    /// A copy of a running `app` into its group's folder, said in the
    /// record; this computer's older own past [`KEEP`] then removed.
    fn copy_live(&self, app: &str, memo: &mut Memo) {
        memo.snapshot.insert(app.into(), self.now);
        let (Some(h), Some((name, _, card))) = (self.held().remove(app), self.kept(app)) else {
            return;
        };
        // A copy is a folder change and a record: skipped while this computer is paced there, the next one taken.
        let paced = self.at.host.rail.paced(&h.group);
        tracing::debug!(target: "custody", app, group = h.group, ?paced, "custody: a copy's turn, and whether this computer is paced in its group");
        if let Ok(Some(wait)) = paced {
            tracing::info!(target: "custody", "{app} was not copied to the group this time: this computer is writing a lot there and can write again in {wait} seconds. The next copy tries again.");
            return;
        }
        let copied = self.folder(&h.group, memo).and_then(|folder| {
            let into = folder.join("give").join(app).join(&self.me);
            let made = App::new(self.podman()?, card, name).snapshot_at(&into, runtime::stamp);
            let dir = made.map_err(|e| e.to_string())?.dir;
            self.say_copy(&h.group, app, &h.act, &card.version, last(&folder, &dir)?)?;
            prune(&into, KEEP);
            Ok(())
        });
        if let Err(why) = copied {
            tracing::warn!(target: "custody", "{app} was not copied to the group: {why}");
        }
    }

    /// Say a copy of `app` as `over` kept it, at `from` with its sum.
    fn say_copy(
        &self,
        group: &str,
        app: &str,
        over: &str,
        card: &str,
        (from, sum): (String, String),
    ) -> Result<(), String> {
        let copied = json!({ "kind": "copied", "app": app, "card": card, "over": over, "from": from, "sum": sum });
        self.said(group, copied)
    }

    /// `app`'s program wanted stopped, as it is otherwise.
    fn stop(&self, app: &str) {
        let Some((name, _)) = self.program(app) else {
            return;
        };
        let stopped = |p: Option<&Program>| {
            Ok(p.cloned().map(|p| Program {
                want: Want::Stopped,
                ..p
            }))
        };
        if let Err(why) = give_edit(self.control, &name, Box::new(stopped)) {
            tracing::warn!(target: "custody", "{app} could not be stopped: {why}");
        }
    }

    /// Stops `app` then copies its state under `into`, as one controller sequence for `act`: true once copied, false
    /// while under way, else why it failed.
    fn stopped_into(&self, app: &str, act: &str, into: &Path) -> Result<bool, String> {
        let (name, program) = self
            .program(app)
            .ok_or_else(|| format!("svrngs keeps no {app} here"))?;
        let asked = match &program.source {
            Source::Images {
                when_stopped: Some(c),
                ..
            } if c.path == into && c.id.starts_with(act) => Some(c.id.as_str()),
            _ => None,
        };
        let copied = self
            .report
            .applied
            .get(&name)
            .and_then(|a| a.copied.as_deref());
        let changing = self.report.changing.contains(&name);
        tracing::debug!(target: "custody", app, act, ?asked, ?copied, changing, "custody: stopped, then copied, by the controller, or under way");
        match asked {
            Some(id) if copied == Some(id) && !changing => Ok(true),
            Some(_) => self
                .report
                .failed
                .get(&name)
                .map_or(Ok(false), |why| Err(why.clone())),
            None => {
                let copy = Copy {
                    id: format!("{act}@{}", self.now),
                    path: into.into(),
                };
                let edit = move |p: Option<&Program>| {
                    let mut p = p.cloned().ok_or("it is kept here no more")?;
                    let Source::Images { when_stopped, .. } = &mut p.source else {
                        return Err("it is not a program of images".into());
                    };
                    *when_stopped = Some(copy);
                    p.want = Want::Stopped;
                    Ok(Some(p))
                };
                give_edit(self.control, &name, Box::new(edit)).map(|()| false)
            }
        }
    }

    /// Unlend `app`, where this computer lends it; why where it could not.
    fn unlend(&self, app: &str) -> Result<(), String> {
        let Ok(name) = crate::lend::LendName::parse(app) else {
            return Ok(());
        };
        let (dir, room) = (&self.at.door.data_dir, &self.at.room);
        let off = async |key, name| crate::room::owner::off(room, key, name).await;
        let taken = (self.handle).block_on(crate::room::withdraw(dir, &self.me, &name, off));
        tracing::debug!(target: "custody", app, ?taken, "custody: unlent");
        taken.map(drop).map_err(|e| e.to_string())
    }

    fn unlent(&self, app: &str) {
        if let Err(why) = self.unlend(app) {
            tracing::warn!(target: "custody", "{app} could not be unlent: {why}");
        }
    }

    /// Lends `port` as `app` to its one keeping `group`, as `svrngs share` does: a page for HTTP, a raw port for
    /// TCP/UDP, under the group's terms.
    fn lend(&self, app: &str, port: u16, protocol: Protocol, group: &str) -> Result<(), String> {
        use crate::plan::{self, run, Availability};
        let said = |e: &dyn std::fmt::Display| e.to_string();
        let name = crate::lend::LendName::parse(app).map_err(|e| said(&e))?;
        let kind = crate::lend::Program::parse(app).map_err(|e| said(&e))?;
        let terms = (self.handle).block_on(self.at.door.folders.agreed(&[group.into()], &kind));
        let (theirs, _) = terms?;
        let asked = crate::share::Share {
            port: std::num::NonZeroU16::new(port).ok_or("its port is 0")?,
            name: Some(name),
            kind: Some(kind),
            limit: None,
            refused: Vec::new(),
            upload: None,
            reads: Vec::new(),
            declares: Default::default(),
            asks: None,
            sign_in: false,
            readers: false,
            raw: protocol.raw(),
            audience: crate::lend::Audience::Selected(vec![group.into()]),
            pid: None,
            replace: false,
            tells_origin: false,
        };
        let lend = crate::share::lend_of(&asked, None, &theirs).map_err(|e| said(&e))?;
        let held = crate::group::groups(&self.at.door.data_dir);
        let named = held
            .iter()
            .find(|s| s.id() == group)
            .map(|s| s.name().to_string());
        let named = named.unwrap_or_else(|| group.into());
        let door = run::door_return(Some(std::process::id()));
        let intent = run::Share {
            dir: &self.at.door.data_dir,
            lend: &lend,
            terms: plan::Terms {
                groups: [(group.to_string(), named)].into(),
                limit: None,
                // Kept to its unit through restarts, as a home-page lend is: a one-run lend is refused once its unit
                // restarts it (G-CRASH-01); Keep it running offered.
                availability: Availability::Keep,
            },
            pid: None,
            replace: false,
            door,
            // Back when svrngs is, as a round starts it then; read from
            // the controller's intent, which says so (`started`).
            app: (self.program(app))
                .filter(|(_, p)| p.boot == Boot::WhenAsked)
                .map(|_| door),
            contract: &theirs,
            pauses: false,
        };
        let raw = asked.raw.unwrap_or(crate::lend::Raw::Tcp);
        let read =
            |pid: Option<crate::share::Pid>| crate::uid::answering(raw, port, pid.map(|p| p.pid));
        let (observed, witness) = intent.observe(read).map_err(|e| said(&e))?;
        let reviewed = plan::plan(&observed).ok_or("it names no group")?;
        let secret = crate::lend::Credentials::Replace(None);
        let done = run::confirm(&reviewed.token, &observed, |ready| {
            intent.execute(ready, &witness, secret)
        });
        let done = done.ok_or("what answers on its port changed while it was lent")?;
        tracing::debug!(target: "custody", app, port, group, ?done, "custody: lent, or why not");
        match done {
            plan::Done::Published { .. } => Ok(()),
            done => Err(reviewed.report_words(&done)),
        }
    }

    /// Lends each healthy kept app not yet lent to its group; nothing else is ever lent. One not healthy yet waits a
    /// round, so no start holds back another.
    fn lend_kept(&self, running: &BTreeMap<String, Running>, memo: &mut Memo) {
        for (app, r) in running {
            let Some((name, program, card)) = self.kept(app) else {
                continue;
            };
            // A stop written down here is never lent again, though its lend ended with the run that made it
            // (G-STOP-03).
            let stopping = dir(&self.at.door.data_dir).join("stopping").join(app);
            let lent = lent(&self.at.door.data_dir, app, r.at, &r.group);
            #[cfg(target_os = "macos")]
            if let Some(lend) = lent.as_ref().filter(|l| l.raw() == crate::lend::Raw::Udp) {
                self.forwarded(lend, &name, r.at);
            }
            if program.want == Want::Stopped || stopping.exists() || lent.is_some() {
                tracing::debug!(target: "custody", app, stopping = stopping.exists(), "custody: not lent: stopped, stopping, or lent already");
                continue;
            }
            let health = self.health(card, name);
            tracing::debug!(target: "custody", app, ?health, "custody: an app kept here not lent yet, lent once healthy");
            if !matches!(health, Ok(Health::Healthy)) {
                continue;
            }
            match self.lend(app, r.at, card.door.protocol, &r.group) {
                Ok(()) => {
                    tracing::info!(target: "custody", "{app} lent to {} from 127.0.0.1:{}.", r.group, r.at)
                }
                Err(why) if memo.told.insert(format!("{}#lend#{why}", r.act)) => {
                    tracing::warn!(target: "custody", "{app} could not be lent: {why}")
                }
                Err(_) => {}
            }
        }
    }

    /// A Mac's held UDP `lend` of an app kept here approved again where gvproxy alone holds its port for custody's own
    /// container (ruling can-fbff7f52417d).
    #[cfg(target_os = "macos")]
    fn forwarded(&self, lend: &crate::lend::Lend, name: &Name, port: u16) {
        use crate::{door::bound, keep::launchd, lend::Raw};
        let dir = &self.at.door.data_dir;
        if !lend.terms.approved.as_ref().is_some_and(|a| a.held) {
            return tracing::debug!(target: "custody", lend = %lend.name, port, "custody: a UDP lend of an app kept here not held, so not approved again");
        }
        let answering = crate::uid::answering(Raw::Udp, port, None);
        let gvproxy = self.podman().and_then(launchd::forwarder);
        let ports = self.podman().and_then(|p| launchd::ports(p, name));
        let ours = ports.as_deref().is_ok_and(|p| published(p, port));
        let approved = match (answering, &gvproxy) {
            (Ok(a), Ok(pid)) if ours => {
                let read = (a.read.clone(), eudoxia_community::binding::Took::Datagram);
                let vouch = bound::Vouch::Started(*pid);
                Some(bound::adopted(dir, lend, &read, Ok(a), vouch))
            }
            _ => None,
        };
        tracing::debug!(target: "custody", lend = %lend.name, port, ?gvproxy, ?ports, ?approved, "custody: a held UDP lend of an app kept here approved again, the gvproxy Podman names forwarding to its container, or why not");
    }

    /// Moves `app` on the yes to its offer: unlent, stopped, copied, said. A failed step is said, the app restarted and
    /// relent, the move retried after RETRY.
    fn hand(&self, app: &str, k: &Keeping, memo: &mut Memo) {
        let (Some(yes), Some(h)) = (k.offer.as_ref(), self.held().remove(app)) else {
            return;
        };
        match self.moved(app, k, &yes.act, &h.group, memo) {
            Ok(false) => {}
            Ok(true) => {
                self.forget(app);
                tracing::info!(target: "custody", "Moved {app} to {}’s computer, from its last copy.", yes.person);
            }
            Err(why) => {
                tracing::debug!(target: "custody", app, offer = yes.act, why, "custody: the move failed, so it waits to be tried again");
                tracing::warn!(target: "custody", "{app} did not move to {}’s computer: {why}", yes.person);
                memo.failed.insert(app.into(), (yes.act.clone(), self.now));
                self.again(app);
            }
        }
    }

    fn moved(
        &self,
        app: &str,
        k: &Keeping,
        yes: &str,
        group: &str,
        memo: &Memo,
    ) -> Result<bool, String> {
        self.unlend(app)
            .map_err(|why| format!("it could not be unlent: {why}"))?;
        let folder = self.folder(group, memo)?;
        let into = folder.join("give").join(app).join(&self.me);
        let untaken = |why: String| format!("its last copy was not taken: {why}");
        if !self.stopped_into(app, yes, &into).map_err(untaken)? {
            return Ok(false);
        }
        let (from, sum) = newest(&folder, &into).map_err(untaken)?;
        let card = self.card_of(app).map_or(&k.card, |c| &c.version);
        let moved = json!({ "kind": "moved", "app": app, "card": card, "over": k.act, "from": from, "sum": sum });
        self.said(group, moved)
            .map_err(|why| format!("the move was not written: {why}"))?;
        prune(&into, KEEP);
        Ok(true)
    }

    /// `app` started again where it was, on its own port, from its own
    /// state, after a move that failed part way.
    fn again(&self, app: &str) {
        let Some((name, _)) = self.program(app) else {
            return;
        };
        let starts = self.report.applied.get(&name).map_or(0, |a| a.started) + 1;
        let edit = move |p: Option<&Program>| {
            let mut p = p.cloned().ok_or("it is kept here no more")?;
            if let Source::Images { when_stopped, .. } = &mut p.source {
                *when_stopped = None;
            }
            p.want = Want::Running { starts };
            Ok(Some(p))
        };
        if let Err(why) = give_edit(self.control, &name, Box::new(edit)) {
            tracing::warn!(target: "custody", "{app} could not be started again here: {why}");
        }
    }

    /// `app`'s program and its record of a keeping gone from here.
    fn forget(&self, app: &str) {
        if let Some((name, _)) = self.program(app) {
            if let Err(why) = give_edit(self.control, &name, Box::new(|_| Ok(None))) {
                tracing::warn!(target: "custody", app, %why, "custody: its program could not be removed");
            }
        }
        remove(&self.held_at(app));
    }

    /// Carries out a person's stop of `app` (APP_ACCESS_AND_STOP §4): written and said first, then unlent, stopped,
    /// copied under `stopped/`. Steps repeat.
    fn halt(&self, group: &str, app: &str, k: &Keeping, memo: &mut Memo) {
        let give_fold::State::StopPending(stop) = &k.state else {
            return;
        };
        let at = dir(&self.at.door.data_dir).join("stopping").join(app);
        let kept = read_stopping(&at).filter(|(act, _)| *act == stop.act);
        tracing::debug!(target: "custody", app, stop = stop.act, begun = ?stop.begun, ?kept, "custody: a stop to carry out, as it stands");
        let wait = |memo: &mut Memo, why: String| {
            tracing::warn!(target: "custody", "{app} was not stopped yet: {why}");
            memo.failed.insert(app.into(), (stop.act.clone(), self.now));
        };
        if kept.is_none() && !write(&at, &format!("{}\n", stop.act)) {
            return wait(memo, "the stop could not be written down here".into());
        }
        if stop.begun.is_none() {
            let begun =
                json!({ "kind": "stop_begun", "app": app, "over": k.act, "stop": stop.act });
            if let Err(why) = self.said(group, begun) {
                return wait(memo, format!("the group could not be told it began: {why}"));
            }
        }
        let copy = match kept.and_then(|(_, copy)| copy) {
            Some(copy) => copy,
            None => match self.halted(app, &stop.act, group, memo) {
                Ok(None) => return,
                Ok(Some(copy)) => {
                    write(&at, &format!("{}\n{}\n{}\n", stop.act, copy.0, copy.1));
                    copy
                }
                Err((step, why)) => {
                    return self.stop_failed(group, app, (k, &stop.act), step, why, memo)
                }
            },
        };
        let card = self.card_of(app).map_or(&k.card, |c| &c.version);
        let (from, sum) = copy;
        let stopped = json!({ "kind": "stopped", "app": app, "over": k.act, "stop": stop.act, "card": card, "from": from, "sum": sum });
        if let Err(why) = self.said(group, stopped) {
            return wait(
                memo,
                format!("it is stopped and copied, and the group could not be told: {why}"),
            );
        }
        if !write_held(&self.held_at(app), group, &k.act, true) {
            tracing::warn!(target:"custody", app, group, "Stopped and copied, but the copy marker could not be saved.");
            return;
        }
        remove(&at);
        tracing::info!(target: "custody", "Stopped {app} for the group; its last copy is kept in the group's folder.");
    }

    /// `app` unlent, stopped and its stopped state copied under `stopped/`
    /// for the stop `stop`: the copy, once taken; or the step that failed.
    fn halted(
        &self,
        app: &str,
        stop: &str,
        group: &str,
        memo: &Memo,
    ) -> Result<Option<(String, String)>, (StopStep, String)> {
        self.unlend(app).map_err(|why| (StopStep::Unlend, why))?;
        let folder = self
            .folder(group, memo)
            .map_err(|why| (StopStep::Copy, why))?;
        let into = folder.join("give").join(app).join(&self.me).join("stopped");
        // As Podman says, never the controller's report, which reads a stop-asked program as Stopped while it runs
        // (`Want::Stopped`; G-STOP-03).
        let running = self.program(app).is_some_and(|(name, program)| {
            let card = images_of(program).map(Images::card);
            let health = card.map(|card| self.health(card, name));
            tracing::debug!(target: "custody", app, ?health, "custody: whether it still runs, as the stop's failed step is named by");
            matches!(health, Some(Ok(Health::Healthy | Health::Starting { .. })))
        });
        let step = if running {
            StopStep::Stop
        } else {
            StopStep::Copy
        };
        match self
            .stopped_into(app, stop, &into)
            .map_err(|why| (step, why))?
        {
            false => Ok(None),
            true => newest(&folder, &into)
                .map(Some)
                .map_err(|why| (StopStep::Copy, why)),
        }
    }

    /// A step of the stop `stop` of `app`, kept by `k`, failed: said here,
    /// and in the record once for each step and why.
    fn stop_failed(
        &self,
        group: &str,
        app: &str,
        (k, stop): (&Keeping, &str),
        step: StopStep,
        why: String,
        memo: &mut Memo,
    ) {
        let step = step.as_str();
        tracing::warn!(target: "custody", "{app} was not stopped with a copy: {step} failed: {why}");
        memo.failed.insert(app.into(), (stop.into(), self.now));
        let said = format!("{step} {why}");
        if memo.said_stop.get(stop) == Some(&said) {
            return tracing::debug!(target: "custody", app, stop, step, "custody: that failure is said already");
        }
        let failed = json!({ "kind": "stop_failed", "app": app, "over": k.act, "stop": stop, "step": step, "why": why });
        match self.said(group, failed) {
            Ok(()) => drop(memo.said_stop.insert(stop.into(), said)),
            Err(e) => {
                tracing::warn!(target: "custody", "Could not tell the group {app}'s stop failed: {e}")
            }
        }
    }

    /// Its person lends from here no more: each kept app unlent, stopped, its state copied to the group and said, level
    /// across rounds; relent, it restarts.
    fn rest(&self, memo: &mut Memo) {
        for (app, r) in self.running(&self.held(), memo) {
            let copied = (self.unlend(&app))
                .map_err(|why| format!("it could not be unlent: {why}"))
                .and_then(|()| self.folder(&r.group, memo))
                .and_then(|folder| {
                    let into = folder.join("give").join(&app).join(&self.me);
                    if !self.stopped_into(&app, &r.act, &into)? {
                        return Ok(false);
                    }
                    let card = self.card_of(&app).map(|c| c.version.clone());
                    let copy = newest(&folder, &into)?;
                    self.say_copy(&r.group, &app, &r.act, &card.unwrap_or_default(), copy)?;
                    prune(&into, KEEP);
                    Ok(true)
                });
            tracing::debug!(target: "custody", app, act = r.act, ?copied, "custody: put to rest, its state copied to the group, or under way, or why not");
            match copied {
                Ok(false) => {}
                Ok(true) => {
                    if !write_held(&self.held_at(&app), &r.group, &r.act, true) {
                        tracing::warn!(target:"custody", app, "The last copy was taken but could not be marked here.");
                        continue;
                    }
                    tracing::info!(target: "custody", "Stopped keeping {app}, its last state copied to the group.");
                }
                Err(why) if memo.told.insert(format!("{app} rest {}", r.act)) => {
                    tracing::warn!(target: "custody", "{app} was not stopped and copied to the group: {why}");
                }
                Err(_) => {}
            }
        }
    }

    /// The state held here for `app` under `act`, which another computer keeps now: unlent, stopped, copied under
    /// `had/`, and said.
    fn had(&self, group: &str, app: &str, act: &str, memo: &mut Memo) {
        let copied = (self
            .unlend(app)
            .map_err(|why| format!("it could not be unlent: {why}")))
        .and_then(|()| self.folder(group, memo))
        .and_then(|folder| {
            let into = folder.join("give").join(app).join(&self.me).join("had");
            if !self.stopped_into(app, act, &into)? {
                return Ok(false);
            }
            let card = self
                .card_of(app)
                .map(|c| c.version.clone())
                .unwrap_or_default();
            self.say_copy(group, app, act, &card, newest(&folder, &into)?)?;
            Ok(true)
        });
        match copied {
            Ok(false) => {}
            Ok(true) => {
                self.forget(app);
                tracing::info!(target: "custody", "Copied {app} to the group as this computer had it; another computer keeps it now.");
            }
            Err(why) => {
                tracing::warn!(target: "custody", "{app}, as this computer had it, was not copied to the group: {why}");
                memo.failed.insert(app.into(), (act.into(), self.now));
            }
        }
    }
}

/// `app`'s card texts held apart from a shelf ([`cards::card`]'s `known`): Give's own as shipped, and each copy's in
/// the group's folder.
fn known(folder: Option<&Path>, app: &str) -> Vec<String> {
    let own = crate::folder::carried::shipped("give", "cards.json").unwrap_or("[]");
    let own: Value = serde_json::from_str(own).unwrap_or_default();
    let own = (own.as_array().into_iter().flatten()).filter(|e| e["kind"] == app);
    let mut known: Vec<String> = own
        .filter_map(|e| e["text"].as_str().map(String::from))
        .collect();
    let mut dirs: Vec<PathBuf> = folder
        .map(|f| f.join("give").join(app))
        .into_iter()
        .collect();
    while let Some(at) = dirs.pop() {
        for e in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(e.path()),
                _ if e.file_name() == runtime::CARD => {
                    known.extend(std::fs::read_to_string(e.path()))
                }
                _ => {}
            }
        }
    }
    tracing::debug!(target: "custody", app, known = known.len(), "custody: the texts of an app's cards held here apart from the shelf's");
    known
}

/// The card whose machine `program` waits on: one of images wanted
/// running, which its controller can't run while Podman doesn't answer.
pub(crate) fn waits_on_machine<'a>(
    program: &'a Program,
    status: Option<&Status>,
) -> Option<&'a Card> {
    let waits = matches!(status, Some(Status::Waits(Waits::NoContainers(_))));
    let wanted = matches!(program.want, Want::Running { .. });
    images_of(program)
        .filter(|_| waits && wanted)
        .map(Images::card)
}

/// A program's images, where it runs a card of them.
fn images_of(program: &Program) -> Option<&Images> {
    match &program.source {
        Source::Images { images, .. } => Some(images),
        Source::Native(_) => None,
    }
}

/// The lend of `app` where this computer lends it from `at` to `group` alone.
fn lent(data_dir: &Path, app: &str, at: u16, group: &str) -> Option<crate::lend::Lend> {
    let name = crate::lend::LendName::parse(app).ok()?;
    let lend = crate::lend::read(data_dir, &name).ok().flatten();
    let only = crate::lend::Audience::Selected(vec![group.into()]);
    lend.filter(|l| l.port().map(|p| p.get()) == Some(at) && l.terms.audience == only)
}

/// The state written down at `path`: its keeping's act, its group, and
/// `copied` once a clean stop copied it (Give's `<app>.act`).
pub(crate) fn read_held(path: &Path) -> Option<Held> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines().map(String::from);
    let (act, group) = (lines.next()?, lines.next().unwrap_or_default());
    Some(Held {
        group,
        act,
        copied: lines.next().as_deref() == Some("copied"),
    })
}

pub(crate) fn write_held(path: &Path, group: &str, act: &str, copied: bool) -> bool {
    let copied = if copied { "copied\n" } else { "" };
    write(path, &format!("{act}\n{group}\n{copied}"))
}

/// A stop written down at `path`: its act, and the copy taken of it once
/// there is one, its path and sum (Give's `<app>.stopping`).
pub(crate) fn read_stopping(path: &Path) -> Option<(String, Option<(String, String)>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines().map(String::from);
    let act = lines.next()?;
    Some((act, lines.next().zip(lines.next())))
}

/// Checks the card a copy keeps by the card's rules and `card`'s version before restore (APP_ACCESS_AND_STOP.md B5).
/// Older copies have none to check.
fn pinned(copy: &Path, card: &str) -> Result<(), String> {
    let at = copy.join(runtime::CARD);
    let text = match std::fs::read_to_string(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        read => read.map_err(|e| format!("{}: {e}", at.display()))?,
    };
    let kept = Card::parse(&text).map_err(|e| e.to_string())?.version;
    (kept == card)
        .then_some(())
        .ok_or_else(|| format!("it is version {kept}, and the act names {card}"))
}

/// Takes the group folder's copy into `at`, which only this computer writes, and sums and checks it there, so what is
/// restored is what was checked.
fn take_copy(
    app: &str,
    (folder, from): (&Path, &str),
    at: &Path,
    (sum, card): (&str, &str),
    act: &str,
) -> Result<PathBuf, Unstarted> {
    // Only names, so a join never leaves the group's folder.
    let mut parts = Path::new(from).components().peekable();
    if parts.peek().is_none() || !parts.all(|c| matches!(c, Component::Normal(_))) {
        tracing::debug!(target: "custody", app, from, "custody: refused: the copy it starts from is named outside the group's folder");
        let why = format!("its copy is named {from:?}, which is not a place in the group's folder, so this computer won't read it. Start it from another of its copies on Give's page");
        return Err(Unstarted::Failed(why, true));
    }
    let there = folder.join(from);
    // Taken only once the folder's copy is whole, as its sum says.
    let here = match runtime::sum(&there) {
        Ok(whole) if whole == sum => take(&there, at),
        partial => partial.map_err(|e| e.to_string()),
    };
    tracing::debug!(target: "custody", app, from, sum, ?here, "custody: the copy it starts from, as taken here");
    if here.ok().as_deref() != Some(sum) {
        let words = format!("Waiting for {app}'s copy to reach this computer.");
        return Err(Unstarted::Waits(format!("{act}#here"), words));
    }
    pinned(at, card).map_err(|why| {
        Unstarted::Failed(
            format!("{app}'s copy keeps a card it can't start by: {why}"),
            true,
        )
    })?;
    Ok(at.to_path_buf())
}

/// Copies the copy's files at `from` into `into`, clearing it first, and returns their sum: files only, as
/// [`runtime::sum`] reads them, never a link.
fn take(from: &Path, into: &Path) -> Result<String, String> {
    let io = |e: std::io::Error| e.to_string();
    match std::fs::remove_dir_all(into) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
        _ => std::fs::create_dir_all(into).map_err(io)?,
    }
    for e in std::fs::read_dir(from).map_err(io)?.flatten() {
        if e.file_type().is_ok_and(|t| t.is_file()) {
            std::fs::copy(e.path(), into.join(e.file_name())).map_err(io)?;
        }
    }
    runtime::sum(into).map_err(|e| e.to_string())
}

/// The copy at `dir` as the group's folder `folder` names it, and its sum.
fn last(folder: &Path, dir: &Path) -> Result<(String, String), String> {
    let sum = runtime::sum(dir).map_err(|e| e.to_string())?;
    let at = dir.strip_prefix(folder).unwrap_or(dir);
    Ok((at.to_string_lossy().into(), sum))
}

/// The newest copy under `into` ([`last`]).
fn newest(folder: &Path, into: &Path) -> Result<(String, String), String> {
    let dir = copies(into).pop().ok_or("no copy was taken")?;
    last(folder, &dir)
}

/// The copies under `dir`, oldest first. A copy's name is when it was
/// taken, in milliseconds (runtime.rs `snapshot`).
fn copies(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let copy =
        |e: std::fs::DirEntry| Some((e.file_name().to_str()?.parse::<u128>().ok()?, e.path()));
    let mut taken: Vec<_> = read.flatten().filter_map(copy).collect();
    taken.sort();
    taken.into_iter().map(|(_, path)| path).collect()
}

/// The copies under `dir` past the newest `keep`, removed.
fn prune(dir: &Path, keep: usize) {
    let taken = copies(dir);
    for path in &taken[..taken.len().saturating_sub(keep)] {
        let removed = std::fs::remove_dir_all(path);
        tracing::debug!(target: "custody", path = %path.display(), ?removed, "custody: an older copy removed");
    }
}

fn remove(path: &Path) {
    if let Err(e) = crate::declared::gone(path) {
        tracing::warn!(target: "custody", path = %path.display(), error = %e, "custody: a file of its own could not be removed")
    }
}

pub(super) fn write(path: &Path, text: &str) -> bool {
    let written = crate::keep::os::write_whole(path, text);
    if let Err(why) = &written {
        tracing::warn!(target: "custody", %why, "custody: a file of its own could not be written");
    }
    written.is_ok()
}

/// Whether `ports`, a line each as `launchd::ports` gives them, publish `port` over UDP at 127.0.0.1, as custody's agent
/// does (keep/render.rs).
#[cfg(target_os = "macos")]
fn published(ports: &str, port: u16) -> bool {
    let ours = format!("/udp 127.0.0.1:{port}");
    ports.lines().any(|line| line.ends_with(&ours))
}

#[cfg(test)]
#[path = "run/tests.rs"]
mod tests;
