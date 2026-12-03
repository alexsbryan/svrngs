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
/// for the processor and the disk, [`OOM_SCORE`] for memory.
fn first() -> String {
    format!(
        "Slice={SLICE}\n\
         # If this computer runs short of memory, this goes first, and whole.\n\
         OOMScoreAdjust={OOM_SCORE}\n\
         OOMPolicy=kill\n"
    )
}

/// A unit as Keeper wrote it before it put what it keeps behind its
/// person's own work: an older Keeper's unit, for kept.rs `saved_unit`.
pub fn before_first(unit: &str) -> String {
    unit.replace(&first(), "")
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
pub fn native(name: &Name, card: &Card, native: &Native) -> String {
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
    render(name, &card.version, &service)
}

#[cfg(target_os = "linux")]
pub fn container(name: &Name, card: &Card, program: &str, path: &str, owner: &str) -> String {
    let name = name.as_str();
    let call = format!(
        "{} serve-card {name} {} {owner} {}",
        word(program),
        word(path),
        card.version
    );
    // Group teardown killed Podman's infra and hung the unit (recover.py).
    // Stop before systemd signals a live wrapper: it may still be launching
    // under the card lock. If the wrapper is gone, systemd can skip ExecStop.
    // Clean up before the restart delay, since Stop can cancel the next start.
    let service =
        format!("Type=exec\nKillMode=process\nExecStart={call}\nExecStop={call} --stop\nExecStopPost={call} --stop\n");
    render(name, &card.version, &service)
}

fn render(name: &str, version: &str, service: &str) -> String {
    let first = first();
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
         {first}{service}Restart=on-failure\n\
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
