//! A native card as a systemd user unit: the text svrngs-keeper writes, and
//! the OS keeps (svrn-docs KEEP_SHARING_BUILD.md §2). The settings are the
//! spike's, proved through five no-login boots (local-hosting-spike/recipe/
//! lhspike-model.service): a crash starts it again after 2 s, at most 4 times
//! in 60 s; the SIGTERM a stop sends is a stop, not a failure; and it starts
//! with the user's manager, which linger starts at boot.
//!
//! Pure: a value in, text out. Every word of the card is quoted and escaped
//! here, so nothing in it reads as a specifier, a variable or another word.

use crate::card::{Card, Native};
use crate::rules::{First, Rules};
use crate::runtime::Name;
use crate::systemd::escape_specifiers;

/// The unit a kept card runs as: `svrngs-keeper-<name>.service`.
pub fn unit_name(name: &Name) -> String {
    format!("svrngs-keeper-{}.service", name.as_str())
}

/// The slice every kept unit runs in, directly below the user manager, so
/// that one weight ranks all that is kept below its lender's own work on
/// the processor and the disk. A weight on the unit ranks it only among
/// its siblings in `app.slice`. Measured 2026-12-03 in an idle Omarchy 4.5
/// VM (systemd 262.1, 8 cores; Hyprland in `session.slice`, its apps in
/// `app.slice`, each slice at weight 100): a kept spinner and another
/// pinned to one core for 10 s, by the kept unit's `CPUUsageNSec`, the kept
/// one got 45% of the core in `app.slice` with `CPUWeight=1` against a
/// spinner in `session.slice`, and 1% in a slice of weight 1, against a
/// spinner in `session.slice` and in `app.slice` alike. 1 is the least
/// systemd gives. Not `idle`: on Fedora the same day it left a kept
/// spinner 0% of a contended core, a hang a borrower can't tell from a
/// fault. The name has no dash: systemd reads `a-b.slice` as a child of
/// `a.slice`, one level too low.
pub const SLICE: &str = "kept.slice";

/// What a kept program is given to the kernel as when memory runs short:
/// the most there is, so it goes before anything of its person's own, and
/// (`OOMPolicy=kill`) it goes whole, never left half running. The slice's
/// weight ranks the processor and the disk and says nothing of memory.
/// Measured 2026-12-03 in an Omarchy 4.5 VM (7,921 MB of memory, swap off),
/// the person's own program holding 55% of memory and a shared one growing
/// beside it:
///
/// ```text
/// kept.slice as built today | first death after 5.9 s | shared program: active (success) | the person's own: failed (oom-kill)
/// kept.slice + OOMScoreAdjust=1000, OOMPolicy=kill | first death after 5.3 s | shared program: failed (oom-kill) | the person's own: active (success)
/// ```
///
/// One home: a unit's `OOMScoreAdjust=` and the `--oom-score-adj` of each
/// container the runtime starts (runtime.rs `run_args`).
pub const OOM_SCORE: &str = "1000";

/// The lines that put a kept unit behind its person's own work: the slice
/// for the processor and the disk, [`OOM_SCORE`] for memory, so that if
/// this computer runs short of memory this goes first, and whole. None of
/// them once its person turns that off for it ([`First::Off`]): it competes
/// evenly, as every kept unit did before there was a slice, which is also
/// how an older Keeper's unit is told (kept.rs `saved_unit`).
///
/// Settings only, no comment among them, here and in [`most`]: every line
/// Keeper adds to a unit for a rule is one of six settings, none of which
/// says what runs, so whoever approved the unit can tell a change of rule
/// from a change of program by the lines alone. svrngs does: where it
/// holds a lend to its unit's files it reads them without exactly these
/// six (svrngs-node job.rs `Added`), so a rule asks that lend's lender
/// nothing again. A seventh line written here would, for every lend, each
/// time it changed; svrngs-node's job tests render through this file and
/// fail on one.
fn first(first: First) -> String {
    match first {
        First::Off => String::new(),
        First::On => format!("Slice={SLICE}\nOOMScoreAdjust={OOM_SCORE}\nOOMPolicy=kill\n"),
    }
}

/// The most a native program may take, where its person set one
/// (`svrngs-keeper rules <name>` sets and shows them, which the unit
/// itself does not say: see [`first`]): cores as systemd's `CPUQuota=`, memory as
/// `MemoryMax=` with no swap. A container card's are its pod's
/// (runtime.rs `launch`), not its unit's: the unit holds only the wrapper
/// that waits on the pod.
///
/// A changed quota needs no restart. Fedora, 2026-12-03, a spinner in a
/// user unit, its file rewritten from 50% to 20%:
///
/// ```text
/// file rewritten to 20%, no reload yet: used 50% of a core; pid 866822; CPUQuotaPerSecUSec=500ms CPUWeight=1 IOWeight=1
/// after daemon-reload, no restart: used 20% of a core; pid 866822; CPUQuotaPerSecUSec=200ms CPUWeight=1 IOWeight=1
/// ```
///
/// `MemorySwapMax=0`, since a size with swap behind it stops nothing
/// early. Omarchy 4.5 VM, 2026-12-03, 20 GB of swap, a shared program
/// growing until something stops it, bounded with no swap and unbounded:
///
/// ```text
/// slice held to half of memory, no swap, run 1 | first death after 11.7 s | shared program: failed (oom-kill) | the person's own: active (success), longest stall 0.2 s
/// kept.slice as built today, run 1 | first death after 85.8 s | shared program: failed (oom-kill) | the person's own: active (success), longest stall 1.5 s
/// ```
fn most(rules: &Rules) -> String {
    let mut lines = String::new();
    if let Some(cores) = rules.cores {
        lines += &format!("CPUQuota={}%\n", cores.percent());
    }
    if let Some(memory) = rules.memory {
        lines += &format!("MemoryMax={}\nMemorySwapMax=0\n", memory.bytes());
    }
    lines
}

/// The weight [`SLICE`] has on the processor and the disk: 1, the least
/// systemd gives. One home: [`SLICE_FILE`] is built from it, and it is the
/// answer systemd is asked for before anything starts in the slice
/// (kept.rs `slice_read`). A macro, since `concat!` takes only literals.
macro_rules! weight {
    () => {
        "1"
    };
}

/// What systemd says of [`SLICE`] once it has read [`SLICE_FILE`]
/// (`systemctl --user show kept.slice -p CPUWeight`). The disk's weight is
/// not asked: Omarchy 4.5's user manager is delegated `cpu memory pids` and
/// no `io` (2026-12-03), so `IOWeight=` is ignored there, by design.
pub const SLICE_WEIGHT: &str = concat!("CPUWeight=", weight!());

/// [`SLICE`]'s file, beside the units. Inside it kept programs share evenly.
pub const SLICE_FILE: &str = concat!(
    "# svrngs-keeper runs every program it keeps in this slice, behind your own work.\n",
    "# svrngs-keeper writes this file again before it starts one: a change here does not last.\n",
    "[Slice]\n",
    "CPUWeight=",
    weight!(),
    "\nIOWeight=",
    weight!(),
    "\n"
);

/// The unit file for `card`, kept under `name`.
pub fn native(name: &Name, card: &Card, native: &Native, rules: &Rules) -> String {
    let name = name.as_str();
    let mut words: Vec<String> = native.command.iter().map(|w| word(w)).collect();
    // `@`: the word after the program is the first argument it is given,
    // the name it was started under (systemd.service(5), ExecStart=).
    if let Some(argv0) = &native.argv0 {
        words[0] = format!("@{}", words[0]);
        words.insert(1, word(argv0));
    }
    let exec = words.join(" ");
    let mut service = format!("WorkingDirectory={}\nExecStart={exec}\n", folder(&native.folder));
    if !native.environment.is_empty() {
        service += &format!("PassEnvironment={}\n", native.environment.join(" "));
    }
    render(name, &card.version, &(first(rules.first) + &most(rules) + &service))
}

/// The unit file for a card of images, kept under `name`: this program
/// (`program`) started as `serve-card`, which makes the card's pod and
/// waits on it. `owner` labels the pod as this setup's. Of `rules` the
/// unit holds only whether its person is first; the pod takes all three
/// from the file itself when it is made (runtime.rs `launch`).
pub fn container(name: &Name, card: &Card, program: &str, path: &str, owner: &str, rules: &Rules) -> String {
    let call = format!(
        "{} serve-card {} {} {owner} {}",
        word(program),
        name.as_str(),
        word(path),
        card.version
    );
    serving(name, card, &call, rules)
}

/// A container card's unit rendered again under `rules`, the call it makes
/// kept to the letter from `unit`, the one [`container`] wrote: this
/// program at the path it was kept from, its card's path, and the owner
/// its pod is labelled with. So a unit rendered again differs from the
/// one before only in the lines its rules decide ([`first`]), and what it
/// runs is what its person kept. None where `unit` does not make that
/// call for this name and this card ([`owner`]).
pub fn container_again(unit: &str, name: &Name, card: &Card, rules: &Rules) -> Option<String> {
    let call = unit.lines().find_map(|l| l.strip_prefix("ExecStart="))?;
    let words = shlex::split(call)?;
    let [_, _, named, _, _, version] = &words[..] else {
        return None;
    };
    let its = owner(unit).is_some() && named == name.as_str() && *version == card.version;
    its.then(|| serving(name, card, call, rules))
}

/// [`container`]'s unit, around the `call` that serves the card.
fn serving(name: &Name, card: &Card, call: &str, rules: &Rules) -> String {
    let name = name.as_str();
    // Group teardown killed Podman's infra and hung the unit (recover.py).
    // Stop before systemd signals a live wrapper: it may still be launching
    // under the card lock. If the wrapper is gone, systemd can skip ExecStop.
    // Clean up before the restart delay, since Stop can cancel the next start.
    let service =
        format!("Type=exec\nKillMode=process\nExecStart={call}\nExecStop={call} --stop\nExecStopPost={call} --stop\n");
    render(name, &card.version, &(first(rules.first) + &service))
}

/// The owner a container card's unit labels its pod with, read back from
/// the unit [`container`] wrote: the word after the card's path. A unit
/// rendered again for a rule must keep it, or its next start would find
/// the pod another setup's and leave it alone.
pub fn owner(unit: &str) -> Option<String> {
    let exec = unit.lines().find_map(|l| l.strip_prefix("ExecStart="))?;
    let words = shlex::split(exec)?;
    let [_, serve, _, _, owner, _] = &words[..] else {
        return None;
    };
    let plain = !owner.is_empty() && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    (serve == "serve-card" && plain).then(|| owner.clone())
}

fn render(name: &str, version: &str, service: &str) -> String {
    format!(
        "# svrngs-keeper keeps {name} from its card, version {version}.\n\
         # svrngs-keeper keep writes this file again: change the card, not this file.\n\
         [Unit]\n\
         Description={name}, kept by svrngs-keeper\n\
         StartLimitIntervalSec=60\n\
         StartLimitBurst=4\n\
         \n\
         [Service]\n\
         Nice=10\n\
         {service}Restart=on-failure\n\
             RestartSec=2\n\
             # A program that dies of the SIGTERM a stop sends may exit 143: a stop.\n\
             SuccessExitStatus=143\n\
             \n\
             [Install]\n\
             WantedBy=default.target\n"
    )
}

/// One word of `ExecStart=`, in double quotes: `%` doubled (a specifier),
/// `$` doubled (a variable), `\` and `"` escaped. A leading `~/` is `%h/`,
/// the home of whoever keeps it, as a shell would have read it.
fn word(w: &str) -> String {
    let (home, rest) = match w.strip_prefix("~/") {
        Some(rest) => ("%h/", rest),
        None => ("", w),
    };
    let rest = escape_specifiers(rest)
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "$$");
    format!("\"{home}{rest}\"")
}

/// `WorkingDirectory=` takes the rest of its line as one path, with
/// specifiers: `~` is systemd's own word for the home folder.
fn folder(f: &str) -> String {
    match f.strip_prefix("~/") {
        Some(rest) => format!("%h/{}", escape_specifiers(rest)),
        None => escape_specifiers(f),
    }
}
