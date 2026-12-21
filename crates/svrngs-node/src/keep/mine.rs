// SPDX-License-Identifier: AGPL-3.0-or-later
//! Keep: the person's programs as intent on the one controller, kept only once verified answering on their own port
//! (KEEPER_ENTRY_POINT.md F1).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use svrngs_keeper::given::Given;
use svrngs_keeper::rules::{Change, First, Rule, Typed, Under};

use crate::lend::Raw;

use super::control::{Control, Report};
use super::os::{Holds, Job, Os};
use super::{
    Boot, Card, Host, Images, Name, Native, Origin, Program, Rules, Seen, Source, State, Status,
    Unit, Waits, Want,
};

/// What svrngs tells Keeper's Mac executor: this account, its agents' labels (job.rs `label`), and who answers.
#[cfg(target_os = "macos")]
pub fn mac() -> Result<super::launchd::Mac, String> {
    Ok(super::launchd::Mac {
        uid: crate::uid::mine()?,
        labels: crate::job::label(super::launchd::PREFIX),
        give: crate::job::label("sh.svrnme.give"),
        answers,
    })
}

/// Who holds a port, as svrngs reads its sockets (uid.rs): the one question Keeper's executors ask of it.
pub fn answers(job: Job<'_>, port: u16) -> Result<Holds, String> {
    let held = |alone: bool| if alone { Holds::Job } else { Holds::Other };
    match job {
        Job::Unit(group) => {
            let scope = group.and_then(crate::job::subtree);
            let (read, _) = crate::uid::port(Raw::Tcp, port, None).map_err(|e| e.to_string())?;
            let alone = |s| crate::job::alone(&read, s, crate::uid::descends);
            Ok(held(scope.as_ref().is_some_and(alone)))
        }
        #[cfg(target_os = "macos")]
        Job::Agent(pid) => {
            let read =
                crate::uid::answering(Raw::Tcp, port, Some(pid)).map_err(|e| e.to_string())?;
            let scope = (read.start).map(|start| crate::job::Scope::Agent((pid, start)));
            let alone = |s| crate::job::alone(&read.read, s, crate::uid::descends);
            Ok(match scope.as_ref().is_some_and(alone) {
                true => Holds::Job,
                false if gvproxy(&read) => Holds::Forwarder,
                false => Holds::Other,
            })
        }
    }
}

/// Whether every socket in `read` is held, and only by gvproxy, by its executable's name.
#[cfg(target_os = "macos")]
fn gvproxy(read: &crate::uid::Answering) -> bool {
    let held = read.read.sockets.iter().all(|s| !s.holders.is_empty());
    let named = |(_, a): &(u64, crate::lend::Answer)| matches!(a, crate::lend::Answer::Program { program, .. } if program == "gvproxy");
    let gvproxy = held && !read.shown.is_empty() && read.shown.iter().all(named);
    tracing::debug!(target: "keep", shown = ?read.shown, gvproxy, "keep: whether only Podman's forwarder holds the port");
    gvproxy
}

/// The origin a person's own program is kept under: Keep's, not a group's.
const MINE: &str = "mine";

/// How many looks a change is waited for, a tenth of a second apart: a guard on a hang, never the claim
/// (can-831cdf60283f). A start's own wait is 30 s.
const LOOKS: u32 = 900;

/// This computer's controller, and the OS it reads a run's witness from.
pub struct Keep {
    control: Control,
    os: Arc<dyn Os>,
}

/// What a person asks Keep to run.
pub enum Asked {
    /// A program of this computer's, checked to keep ([`given::check`]).
    Command(Given),
    /// A card of one service from an image, run in rootless Podman.
    Card(Card),
}

/// A press on a program's row: a closed set.
#[derive(Debug, Clone, Copy, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start,
    Stop,
    Remove,
}

impl Keep {
    /// The controller over this computer's own service manager, its intent
    /// and record kept in `dir`.
    pub fn start(dir: &Path) -> Result<Keep, String> {
        // Its folder, where Podman runs too: never the folder svrngs was started in, where a conmon would leave `oom`.
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        #[cfg(target_os = "macos")]
        let os: Arc<dyn Os> = Arc::new(super::launchd::Launchd::here(dir, mac()?)?);
        #[cfg(not(target_os = "macos"))]
        let os: Arc<dyn Os> = Arc::new(super::systemd::Systemd::here(dir, answers)?);
        match svrngs_keeper::kept::Places::here() {
            Ok(places) => {
                let moved = super::adopt::keepers(&*os, &places, dir, boot(false), &mine());
                // The data dir its lends are in, whose `keep` this is (cli.rs).
                let data = dir
                    .parent()
                    .map(Path::to_owned)
                    .filter(|_| !moved.is_empty());
                if let Some(data) = data {
                    std::thread::spawn(move || super::adopt::carry(&data, moved, LOOKS));
                }
            }
            Err(why) => {
                tracing::warn!(target: "keep", %why, "keep: Keeper's folders are not known, so nothing it kept is adopted")
            }
        }
        Keep::over(os, dir)
    }

    /// The controller over `os`.
    pub fn over(os: Arc<dyn Os>, dir: &Path) -> Result<Keep, String> {
        let control = Control::start(os.clone(), dir, Duration::from_secs(30))?;
        Ok(Keep { control, os })
    }

    /// The controller itself, for a layer of the group's.
    pub fn control(&self) -> &Control {
        &self.control
    }

    /// The Podman its programs of images run by ([`Os::podman`]).
    pub fn podman(&self) -> Result<svrngs_keeper::podman::Podman, String> {
        self.os.podman()
    }

    /// A release's Give program retired here ([`Os::retire_give`]).
    pub fn retire_give(&self) -> Result<bool, String> {
        self.os.retire_give()
    }

    fn report(&self) -> Result<Report, String> {
        self.control
            .report()
            .ok_or_else(|| "svrngs's keep loop has stopped".into())
    }

    /// The loop's report once `name` has nothing left to change, or the
    /// last one when the guard ran out.
    fn settled(&self, name: &Name) -> Result<Report, String> {
        let mut looks = 0;
        loop {
            let report = self.report()?;
            looks += 1;
            if !report.changing.contains(name) || looks > LOOKS {
                tracing::debug!(target: "keep", name = name.as_str(), changing = report.changing.contains(name), status = ?report.programs.get(name), failed = ?report.failed.get(name), "keep: a person's change, as the loop left it");
                return Ok(report);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// `name`'s program, its person's own; or why there is none to act on.
    fn mine(report: &Report, name: &Name) -> Result<Program, String> {
        let program = report.intent.get(name).filter(|p| p.origin.0 == MINE);
        program.cloned().ok_or_else(|| {
            format!(
                "svrngs doesn't keep {} running here, so nothing was changed.",
                name.as_str()
            )
        })
    }

    fn change_mine(
        &self,
        name: &Name,
        expected: Program,
        want: Option<Want>,
    ) -> Result<(), String> {
        let named = name.clone();
        self.control.change(
            name,
            Box::new(move |was| {
                let same = was == Some(&expected);
                tracing::debug!(target: "keep", name = named.as_str(), same, "keep: whether the personal edit still names the program it read");
                if !same {
                    return Err(format!("{} changed here, so nothing was changed.", named.as_str()));
                }
                Ok(want.map(|want| Program { want, ..expected }))
            }),
        )
    }

    /// Run: `asked` kept as `name` on `port`, started now and at login (before login where `at_boot`); verified, or
    /// removed and said why.
    pub fn run(
        &self,
        name: &Name,
        port: u16,
        asked: Asked,
        at_boot: bool,
        then: &str,
    ) -> Result<String, String> {
        let n = name.as_str();
        if let Some(by) = held(port)? {
            let busy = "the copy you started: stop it, then";
            return Err(format!("Port {port} is in use by {by}, {busy} {then}."));
        }
        let (source, llama) = match asked {
            Asked::Command(given) => {
                let llama = [Path::new(&given.argv0), &given.program]
                    .iter()
                    .any(|p| p.file_name().is_some_and(|p| p == "llama-server"));
                (Source::Native(native(n, port, &given)?), llama)
            }
            Asked::Card(card) => {
                let images = Images::of(card, port, false).map_err(|e| e.to_string())?;
                let (from, when_stopped) = (None, None);
                let source = Source::Images {
                    images,
                    from,
                    when_stopped,
                };
                (source, false)
            }
        };
        let program = Program {
            source,
            rules: Rules::default(),
            boot: boot(at_boot),
            want: Want::Running { starts: 1 },
            origin: mine(),
        };
        let expected = program.clone();
        let already = format!("{n} already runs here, and svrngs never replaces it. To run another command as {n}, press Remove {n} under What you lend, then run this again.");
        self.control.change(
            name,
            Box::new(move |was| match was {
                Some(_) => Err(already),
                None => Ok(Some(program)),
            }),
        )?;
        let report = self.settled(name)?;
        let waits = match report.programs.get(name) {
            Some(Status::Waits(Waits::NotOurs | Waits::Edited)) => Some(format!("{n} already has a setup here that svrngs didn't write, so svrngs left it as it is.")),
            Some(Status::Waits(waits)) => Some(waiting(n, waits)),
            _ => report.failed.get(name).map(|why| format!("svrngs couldn't start {n}: {why}.")),
        };
        let ready =
            waits.is_none() && super::ready::wait_for_answer(port, llama, Duration::from_secs(30));
        let witness = ready.then(|| self.os.answers(name, port));
        tracing::debug!(target: "keep", name = n, port, ?waits, ready, ?witness, "keep: whether a run is verified");
        if let Some(Ok(true)) = witness {
            if at_boot {
                lingers_on();
            }
            return Ok(format!("svrngs runs {n} now. It comes back {}.", back()));
        }
        let (ended, said) = self.os.ended(name);
        self.change_mine(name, expected, None)?;
        self.settled(name)?;
        Err(waits.unwrap_or_else(|| unverified(port, ready, ended, said)))
    }

    /// A press on `name`'s row, done and said.
    pub fn act(&self, name: &Name, action: Action) -> Result<(), String> {
        let report = self.report()?;
        let program = Keep::mine(&report, name)?;
        let running = matches!(
            report.programs.get(name),
            Some(Status::Running | Status::Starting)
        );
        // A start is one more than the last the loop started it for, so it
        // is started whatever ended its run before.
        let last = report.applied.get(name).map_or(0, |a| a.started);
        let want = match (action, program.want) {
            // A start while it runs changes nothing: a crash after it is
            // still its person's to start again.
            (Action::Start, want) if running => Some(want),
            (Action::Start, Want::Running { starts }) => Some(Want::Running {
                starts: starts.max(last) + 1,
            }),
            (Action::Start, Want::Stopped) => Some(Want::Running { starts: last + 1 }),
            (Action::Stop, _) => Some(Want::Stopped),
            (Action::Remove, _) => None,
        };
        tracing::debug!(target: "keep", name = name.as_str(), ?action, ?want, running, "keep: a person's press on a program's row");
        self.change_mine(name, program, want)?;
        let report = self.settled(name)?;
        match report.failed.get(name) {
            Some(why) => Err(format!(
                "svrngs couldn't {} {}: {why}.",
                format!("{action:?}").to_lowercase(),
                name.as_str()
            )),
            None => Ok(()),
        }
    }

    /// `name`'s rules after `change`, and the line that says what the change
    /// did; or why nothing changed.
    pub fn rules(&self, name: &Name, change: &Change) -> Result<(String, String), String> {
        let n = name.as_str();
        let report = self.report()?;
        let program = report.intent.get(name).cloned().ok_or_else(|| {
            format!("svrngs doesn't keep {n} here, so it has no rules to set. Nothing was changed.")
        })?;
        let under = under(&program, report.observed.as_ref().map(|o| &o.host));
        let rules = program
            .rules
            .changed(change, n, under)
            .map_err(|e| e.to_string())?;
        if let Source::Images { images, .. } = &program.source {
            rules.fits(n, images.card()).map_err(|e| e.to_string())?;
        }
        let was = running(&report, name);
        let took = match (change.is_empty(), rules == program.rules) {
            (true, _) => Took::Read,
            (false, true) => Took::Same,
            (false, false) => {
                let edit =
                    move |was: Option<&Program>| Ok(was.cloned().map(|p| Program { rules, ..p }));
                self.control.change(name, Box::new(edit))?;
                let report = self.settled(name)?;
                if let Some(why) = report.failed.get(name) {
                    return Err(format!("svrngs couldn't set {n}'s rules: {why}."));
                }
                let lowered = rules
                    .memory
                    .filter(|m| program.rules.memory.is_none_or(|w| *m < w));
                match (was, running(&report, name)) {
                    (Some((before, _)), Some((after, _))) if before != after => match lowered {
                        Some(most) => Took::Over(most.to_string()),
                        None => Took::Restarted,
                    },
                    (Some((_, None)), Some(_)) if lowered.is_some() => {
                        Took::Unmeasured(lowered.map(|m| m.to_string()).unwrap_or_default())
                    }
                    (Some(_), Some(_)) => Took::Running,
                    _ => Took::NextStart,
                }
            }
        };
        Ok(said(n, &rules, took))
    }

    /// Each program its person keeps here, as a row of the home page's
    /// What you lend.
    pub fn rows(&self) -> Result<Vec<Row>, String> {
        let report = self.report()?;
        let mine = report.intent.iter().filter(|(_, p)| p.origin.0 == MINE);
        let observed = report.observed.as_ref();
        let rows = mine.map(|(name, program)| {
            let seen = observed.and_then(|o| o.programs.get(name));
            let under = under(program, observed.map(|o| &o.host));
            let (status, failed) = (report.programs.get(name), report.failed.get(name));
            row(name, program, status, seen, under, failed)
        });
        Ok(rows.collect())
    }
}

/// `given` as a native card for `name`, on `port` (Keeper's, native_run.rs
/// `keep`): JSON, which YAML reads, so the card's one parser reads it.
fn native(name: &str, port: u16, given: &Given) -> Result<Native, String> {
    let program = given
        .program
        .to_str()
        .ok_or("the program's path is not UTF-8")?;
    let folder = given
        .folder
        .to_str()
        .ok_or("the folder's path is not UTF-8")?;
    let command: Vec<&str> = std::iter::once(program)
        .chain(given.args.iter().map(String::as_str))
        .collect();
    let mut native = serde_json::json!({"command": command, "folder": folder});
    // Started under the word it was given as, as a shell starts it.
    if given.argv0 != program {
        native["argv0"] = given.argv0.clone().into();
    }
    let text = serde_json::json!({"x-svrngs": {
        "title": name, "about": "Run with svrngs", "door": {"port": port, "protocol": "http"},
        "state": [], "native": native
    }});
    let card = Card::parse(&text.to_string()).map_err(|e| e.to_string())?;
    Native::of(card).map_err(|e| e.to_string())
}

/// What runs `program` here, by which its rules are decided (rules.rs
/// `Under`, their one decider).
fn under(program: &Program, host: Option<&Host>) -> Under {
    match (&program.source, host) {
        (Source::Images { .. }, _) => Under::Pod,
        (Source::Native(_), Some(Host::Launchd(_))) => Under::Agent,
        (Source::Native(_), _) => Under::Unit,
    }
}

/// The run `name` is in now and what it holds, where it runs.
fn running(report: &Report, name: &Name) -> Option<(String, Option<u64>)> {
    let seen = report.observed.as_ref()?.programs.get(name)?;
    match &seen.unit {
        Unit::Known {
            state: State::Running {
                invocation, memory, ..
            },
            ..
        } => Some((invocation.0.clone(), *memory)),
        _ => None,
    }
}

/// What a terminal asks before a run where [`asks_at_boot`].
pub const AT_BOOT_ASK: &str = "Start it when this computer starts, even before you log in? That lets your account run programs while nobody is logged in.";

/// Whether to ask [`AT_BOOT_ASK`]: on Linux, where this account doesn't already start programs before login, or that's
/// unreadable. A Mac starts at login.
pub fn asks_at_boot() -> bool {
    !lingers()
}

/// When a person's program comes back: before login where they asked, or where the account already starts programs
/// then; as a run says after.
fn boot(asked: bool) -> Boot {
    match asked || lingers() {
        true => Boot::AtBoot,
        false => Boot::AtLogin,
    }
}

fn mine() -> Origin {
    Origin(MINE.into())
}

/// Whether this account's programs start before anyone logs in.
fn lingers() -> bool {
    #[cfg(target_os = "linux")]
    return svrngs_keeper::systemd::SystemdUser::system().lingers() == Ok(true);
    #[cfg(not(target_os = "linux"))]
    true
}

/// Linger turned on for this account, as its person asked (Keeper's, and
/// its words where logind refuses); read again after, by [`back`].
fn lingers_on() {
    #[cfg(target_os = "linux")]
    svrngs_keeper::systemd::SystemdUser::system().ensure_linger("svrngs", "programs it keeps");
}

/// When a program kept comes back, for the line after it: before login
/// only where the account lingers now, on Linux.
fn back() -> &'static str {
    match cfg!(target_os = "linux") && lingers() {
        true => "when this computer starts, even before you log in",
        false => "when you log in",
    }
}

/// Why nothing was kept, in the person's words (Keeper's, native_run.rs
/// `unverified`).
fn unverified(port: u16, ready: bool, ended: Option<String>, said: Option<String>) -> String {
    let what = match ready {
        true => format!("Something answered on port {port}, but not the copy svrngs started"),
        false => format!("It didn't answer on port {port} within 30 seconds"),
    };
    let ended = ended.map_or_else(String::new, |e| format!(", and {e}"));
    let said = said.map_or_else(
        || "It printed nothing svrngs could read.".into(),
        |w| format!("Its last words:\n{w}"),
    );
    format!("{what}{ended}, so nothing was kept. Check the command and folder, then start your own copy again. {said}")
}

/// What holds `port` now, as its person reads it, from the kernel's sockets; none where nothing does.
fn held(port: u16) -> Result<Option<String>, String> {
    let read = crate::uid::answering(Raw::Tcp, port, None).map_err(|e| e.to_string())?;
    let held = !read.read.sockets.is_empty() || read.read.unlisted;
    let by = read
        .shown
        .first()
        .map(|(_, a)| a.to_string().chars().filter(|c| !c.is_control()).collect());
    let by = held.then(|| by.unwrap_or_else(|| "another program".into()));
    tracing::debug!(target: "keep", port, held, ?by, "keep: whether a program holds the port before a run");
    Ok(by)
}

/// Why a program waits, in its person's words.
fn waiting(n: &str, waits: &Waits) -> String {
    match waits {
        Waits::NotOurs | Waits::Edited => format!("{n}'s setup here was changed by hand, so svrngs leaves it as it is. Remove {n} and run it again to have svrngs keep it."),
        Waits::NoContainers(why) => format!("{n} can't run here: {why}."),
        Waits::Slice => format!("{n} waits for svrngs to put your own work first on this computer. Check it from your terminal, then press Start {n}."),
        Waits::Linger => "Run by svrngs. It comes back when you log in: this account doesn't start programs before login.".into(),
        Waits::Changing => format!("svrngs is still changing {n}. Look again in a moment."),
    }
}

/// How a rule change reached the program (Keeper's, kept.rs `Took`).
enum Took {
    Read,
    Same,
    Restarted,
    Over(String),
    Running,
    Unmeasured(String),
    NextStart,
}

/// A program's rules, each in a line a person reads, defaults said as
/// defaults; then the line after them (Keeper's rules verb said it so).
fn said(n: &str, rules: &Rules, took: Took) -> (String, String) {
    let first = match rules.first {
        First::On => "on, the default. It steps back for your own work on this computer, and it is the first to stop if memory runs short.",
        First::Off => "off. It competes evenly with your own work on this computer, by your choice.",
    };
    let cores = match rules.cores {
        None => "none, the default. It may use every core nothing else is using.".into(),
        Some(cores) => format!("{cores}. It may use that many cores at most."),
    };
    let memory = match rules.memory {
        None => "none, the default. It may use what memory is free.".into(),
        Some(memory) => format!("{memory}. It is stopped if it takes more, and it uses no swap."),
    };
    let after = match took {
        Took::Read => format!("Change one with: svrngs rules {n} --first on|off --cores <n>|none --memory <size>|none"),
        Took::Same => format!("These were the rules for {n} already. Nothing was changed or restarted."),
        Took::Restarted => format!("{n} was restarted to take them."),
        Took::Over(most) => format!("{n} was using more than {most} of memory, so it was started again under that size."),
        Took::Running => format!("{n} was not restarted: it took them as it runs."),
        Took::Unmeasured(most) => format!("{n} was not restarted. How much memory it is using could not be read: if that is more than {most}, the size holds only from its next start. To be sure now, press Stop {n}, then Start {n}."),
        Took::NextStart => format!("{n} is not running, so nothing was restarted: it takes them when it starts."),
    };
    let said = format!("Rules for {n}:\n  first: {first}\n  cores: {cores}\n  memory: {memory}");
    (said, after)
}

/// A program svrngs runs, as a row of the page's What you lend (running-here.js `Run`): its words, its presses with
/// button words, and its rules.
#[derive(Debug, Serialize)]
pub struct Row {
    name: String,
    port: u16,
    text: String,
    button: String,
    presses: [(Action, String); 2],
    rules: Typed,
    can: &'static [Rule],
}

const FOR_MEMORY: &str = "oom-kill";

/// `name`'s row: whether it runs and whether memory stopped it, then its rules; a crash stop says so whatever the
/// manager's result (K-CRASH-02).
fn row(
    name: &Name,
    program: &Program,
    status: Option<&Status>,
    seen: Option<&Seen>,
    under: Under,
    failed: Option<&String>,
) -> Row {
    use Action::{Start, Stop};
    let n = name.as_str();
    let rules = &program.rules;
    let off = rules.first == First::Off;
    let since = match seen.map(|s| &s.unit) {
        Some(Unit::Known {
            state: State::Running { since, .. },
            ..
        }) => since.clone(),
        _ => None,
    };
    let (text, action) = match status {
        Some(Status::Running) => match since {
            Some(at) => (format!("Run by svrngs, since {at}."), Stop),
            None => ("Run by svrngs.".into(), Stop),
        },
        Some(Status::Starting) => ("Starting…".into(), Stop),
        Some(Status::Stopped) | Some(Status::Ended(None)) | None => ("Stopped.".into(), Start),
        Some(Status::Ended(Some(why))) if why == FOR_MEMORY => match (rules.memory, off) {
            (Some(most), _) => (format!("{n} kept needing more than the {most} of memory you gave it, so it was left stopped. Allow it more under Rules, then press Start {n}."), Start),
            (None, false) => (format!("This computer ran short of memory, and what you keep for others goes first, so {n} was left stopped. Press Start {n} when there is room."), Start),
            (None, true) => (format!("This computer ran short of memory, so {n} was left stopped. Press Start {n} when there is room."), Start),
        },
        Some(Status::Ended(Some(_))) => (format!("{n} keeps stopping, so it was left stopped. Check it from your terminal, then press Start {n}."), Start),
        Some(Status::Waits(Waits::Linger)) => (waiting(n, &Waits::Linger), Stop),
        Some(Status::Waits(waits)) => (waiting(n, waits), Start),
    };
    let failed = failed.map(|why| format!(" svrngs couldn't change it: {why}."));
    let first = off.then(|| " It does not step back for your own work.".to_string());
    let cores = rules.cores.map(|c| {
        let c = c.to_string();
        format!(" At most {c} core{}.", if c == "1" { "" } else { "s" })
    });
    let most = rules.memory.map(|m| format!(" At most {m} of memory."));
    let text: String = [Some(text), failed, first, cores, most]
        .into_iter()
        .flatten()
        .collect();
    tracing::debug!(target: "keep", name = n, ?status, text, "keep: a program svrngs runs, as its row says it");
    let port = match &program.source {
        Source::Native(native) => native.card().door.port,
        Source::Images { images, .. } => images.at(),
    };
    let button = format!("{action:?} {n}");
    Row {
        name: n.into(),
        port,
        presses: [
            (action, button.clone()),
            (Action::Remove, format!("Remove {n}")),
        ],
        button,
        text,
        rules: rules.typed(),
        can: under.can(),
    }
}

/// The rules a page or the command sends for a program, each in its
/// word, as a change.
pub fn change(rules: &crate::plan::Rules) -> Result<Change, String> {
    use crate::plan::Rule;
    let word = |rule| rules.get(&rule).map(String::as_str);
    Change::parse(word(Rule::First), word(Rule::Cores), word(Rule::Memory))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "mine/tests.rs"]
mod tests;
