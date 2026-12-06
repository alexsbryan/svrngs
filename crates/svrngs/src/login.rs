// SPDX-License-Identifier: AGPL-3.0-or-later
//! What keeps svrngs running at login on this computer: its LaunchAgent on
//! macOS, its systemd user unit on Linux, by the names svrngs-node's job.rs
//! keeps (`LOGIN_AGENT`, `LOGIN_UNIT`). svrngs reads it to restart itself
//! ([`entry`]), and the first time an installed svrngs is run where there
//! is none, writes it and the opener beside it ([`step`], [`keep`];
//! docs/DISTRIBUTION_SCOPE.md, "The prerequisite"), so a package and the
//! pasted line end the same way, through this code.

use std::io::Error;
use std::path::{Path, PathBuf};

use svrngs_node::{job, update};

/// How this svrngs came to be on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    /// By a package, whose marker is beside the program (`update::packaged`).
    Package,
    /// By the pasted line (web/install.sh), which keeps what it installed
    /// in the data dir (`update::RELEASE_FILE`) before it opens svrngs.
    Line,
}

impl Installed {
    /// Read once, of the program at `exe` over the data dir `root`: none
    /// for a build someone runs by hand, which keeps nothing at login.
    pub fn of(exe: &Path, root: &Path) -> Option<Self> {
        let line = root
            .join(update::RELEASE_FILE)
            .exists()
            .then_some(Self::Line);
        update::packaged(exe).map(|_| Self::Package).or(line)
    }
}

/// What keeps svrngs running at login here, against one data dir: nothing;
/// an entry that runs svrngs over that data dir, in the form [`keep`]
/// writes, or one it can't judge; a LaunchAgent over that data dir in an
/// older form, its program first and kept alive on any exit, as svrngs
/// before 1.16 and the line before it wrote it, its program there; one over
/// that data dir whose program, named by a whole path, is not there, as a
/// build deleted since leaves it, which runs nothing; or an entry that runs
/// it over another, or that can't be read, which svrngs never writes over.
///
/// launchd, asked to `kickstart` an agent whose program is not there, never
/// returns: it holds the agent as `spawn scheduled`, its last exit 78
/// (EX_CONFIG), and waits for the program to appear (seen on macOS 27.2,
/// with and without `-k`, and still after the program was put back). So a
/// [`Entry::Gone`] is never asked to start, and an [`Entry::Older`], whose
/// program going would leave it so, is written again as [`keep`] writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    None,
    Here,
    Older(PathBuf),
    Gone(PathBuf),
    Elsewhere,
}

/// What a start of svrngs does about its login entry ([`step`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Write the entry and the opener, then load the entry.
    Write,
    /// Load the entry there is, as after the pasted line stopped it.
    Load,
    /// Let go of the entry, then write and load it as [`Step::Write`]: an
    /// older one for the program it runs, one whose program is gone for
    /// this svrngs.
    Rewrite,
    /// Neither: svrngs is started by this program, as before.
    ByHand,
}

/// The step for a svrngs `installed` so, where `entry` keeps it: only an
/// installed one keeps itself, and only where nothing keeps another.
///
/// An entry whose program is there is kept for the program it runs,
/// whichever, a developer's own build too: what runs at login is the
/// person's choice; an older one is only put in today's form. One whose
/// program is gone is written again only by this install: a package's
/// svrngs, or the line's that the person's `PATH` names `svrngs`
/// (`on_path`, [`named`]). The line's record in the data dir says nothing
/// of which program runs over it, so a build run by its own path over the
/// same data dir, as a developer's checkout is, starts by hand and leaves
/// the entry to the svrngs they installed, never naming itself where a
/// deleted build was.
pub fn step(installed: Option<Installed>, on_path: bool, entry: &Entry) -> Step {
    match (installed, entry) {
        (None, _) | (_, Entry::Elsewhere) => Step::ByHand,
        (Some(_), Entry::None) => Step::Write,
        (Some(_), Entry::Here) => Step::Load,
        (Some(_), Entry::Older(_)) => Step::Rewrite,
        (Some(Installed::Line), Entry::Gone(_)) if !on_path => Step::ByHand,
        (Some(_), Entry::Gone(_)) => Step::Rewrite,
    }
}

/// `exe` as the person's `PATH` names it: the first folder of `path` whose
/// `svrngs` is this same program, if one.
pub fn named(exe: &Path, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let real = exe.canonicalize().ok();
    let same = |at: &PathBuf| at.is_absolute() && real.is_some() && at.canonicalize().ok() == real;
    let mut named = std::env::split_paths(path).map(|dir| dir.join("svrngs"));
    let found = named.find(same);
    tracing::debug!(target: "cli", exe = %exe.display(), ?found, "cli: this program as the PATH names it, if it does");
    found
}

/// `exe` as a login entry names it: as the person's `PATH` does
/// ([`named`]). A package manager keeps that name on each new version,
/// where the program's own file may be one version's and gone at the next.
/// Else `exe` itself.
pub fn stable(exe: &Path, path: &std::ffi::OsStr) -> PathBuf {
    named(exe, path).unwrap_or_else(|| exe.to_path_buf())
}

/// The entry's file under `home`, where launchd reads this account's
/// agents and systemd its units.
pub fn file(home: &Path) -> PathBuf {
    let label = job::label(job::LOGIN_AGENT);
    match cfg!(target_os = "macos") {
        true => home.join(format!("Library/LaunchAgents/{label}.plist")),
        false => home.join(".config/systemd/user").join(job::LOGIN_UNIT),
    }
}

/// The variable an entry names its data dir by, as svrngs reads it
/// (cli.rs `data_dir`).
const DIR: &str = "SVRNGS_DIR";

/// What keeps svrngs running at login, against `root`: the data dir its
/// entry names by [`DIR`], else `~/.svrngs`, as a package's unit runs it.
/// The entry is [`file`]; on Linux, with none there, the unit systemd
/// knows, which is a package's. `svrngs restart` restarts through an entry
/// only when it is [`Entry::Here`].
pub fn entry(home: &Path, root: &Path) -> Entry {
    let at = file(home);
    #[cfg(target_os = "macos")]
    let named = at.exists().then(|| {
        #[derive(serde::Deserialize)]
        struct Login {
            #[serde(rename = "EnvironmentVariables", default)]
            vars: std::collections::BTreeMap<String, plist::Value>,
            #[serde(rename = "Program")]
            program: Option<String>,
            #[serde(rename = "ProgramArguments", default)]
            args: Vec<String>,
        }
        let mut login: Login = plist::from_file(&at).map_err(Error::other)?;
        // Today's line runs the program last ([`WHILE_THERE`]); an older
        // entry runs it first.
        let today = login.args.len() == 4 && login.args[..3] == ["/bin/sh", "-c", WHILE_THERE];
        let program = match today {
            true => login.args.pop(),
            false => login.program.or_else(|| login.args.into_iter().next()),
        };
        match login.vars.remove(DIR) {
            Some(plist::Value::String(dir)) => Ok((PathBuf::from(dir), program, today)),
            None => Ok((home.join(".svrngs"), program, today)),
            _ => Err(Error::other("SVRNGS_DIR is not a plist string")),
        }
    });
    #[cfg(not(target_os = "macos"))]
    let known = || {
        let mut systemctl = std::process::Command::new("systemctl");
        let cat = systemctl.args(["--user", "cat", job::LOGIN_UNIT]).output();
        let unit = cat.ok().filter(|unit| unit.status.success())?;
        Some(String::from_utf8_lossy(&unit.stdout).into_owned())
    };
    #[cfg(not(target_os = "macos"))]
    let unit = std::fs::read_to_string(&at).ok().or_else(known);
    #[cfg(not(target_os = "macos"))]
    let named = unit.map(|unit| {
        let dir = unit.split_once(DIR);
        let dir = dir.and_then(|(_, d)| d.trim_start_matches('=').split(['<', '\n']).next());
        // ExecStart's first word, past systemd's prefixes (`-`, `@`, ...):
        // a unit's form has not changed, so each is today's.
        let start = unit.lines().find_map(|l| l.strip_prefix("ExecStart="));
        let start = start.map(|s| s.trim_start_matches(['-', '@', ':', '+', '!']));
        let program = start.and_then(|s| s.split_whitespace().next());
        let dir = dir.map_or_else(|| home.join(".svrngs"), PathBuf::from);
        Ok::<_, Error>((dir, program.map(String::from), true))
    });
    let here = |dir: &PathBuf| dir.canonicalize().ok().zip(root.canonicalize().ok());
    // A program named by a whole path that is no file is gone; one named
    // otherwise, or none, svrngs can't judge, and keeps as it is.
    let judged = |run: &Option<String>, today: bool| match run.as_deref().map(Path::new) {
        Some(run) if run.is_absolute() && !run.is_file() => Entry::Gone(run.into()),
        Some(run) if run.is_absolute() && !today => Entry::Older(run.into()),
        _ => Entry::Here,
    };
    let entry = match &named {
        None => Entry::None,
        Some(Ok((dir, run, today))) if here(dir).is_some_and(|(kept, root)| kept == root) => {
            judged(run, *today)
        }
        Some(_) => Entry::Elsewhere,
    };
    tracing::debug!(target: "cli", ?named, root = %root.display(), ?entry, "cli: the data dir svrngs is kept running over at login, against this command's, the program it runs, whether that is there and whether the entry is in today's form");
    entry
}

/// Why the svrngs its login entry runs is not running, from what launchd
/// or systemd `said` of the entry (cli.rs `restart` asks: `launchctl
/// print`, `systemctl is-active`); none while it runs or is yet to. An
/// agent runs while it has a pid, and is yet to while it never exited;
/// else it stopped, though launchd may try it again. A unit stopped once
/// it is `failed` or `inactive`, never while it starts or between its
/// restarts.
pub fn stopped(said: &str) -> Option<String> {
    let field = |key| said.lines().find_map(|line| line.trim().strip_prefix(key));
    let (state, exit) = (
        field("state = ").unwrap_or("not loaded"),
        field("last exit code = "),
    );
    match cfg!(target_os = "macos") {
        true if field("pid = ").is_some() || exit == Some("(never exited)") => None,
        true => Some(format!(
            "launchd says it is {state}, its last exit code {}",
            exit.unwrap_or("unknown")
        )),
        false if matches!(said.trim(), "failed" | "inactive") => {
            Some(format!("systemd says it is {}", said.trim()))
        }
        false => None,
    }
}

/// Where what runs at login finds Podman (its installer's place, then
/// Homebrew's) and the system's tools, after svrngs's own folder: launchd
/// and systemd give it no shell's `PATH`.
const PATHS: &str =
    "/opt/podman/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// What the LaunchAgent runs by `/bin/sh -c`, the program its last word:
/// the program, while it is there. With the program gone, as after a
/// package manager removed svrngs, it exits 0, and launchd, told to start
/// svrngs again only after an exit that is not 0 (`KeepAlive`'s
/// `SuccessfulExit`, as systemd's `Restart=on-failure`), tries no more
/// until the next login or the next `svrngs`. Seen on macOS 27.2; with
/// `[ -x "$0" ] && exec "$0"` it exits 1 and launchd tries forever.
#[cfg(target_os = "macos")]
const WHILE_THERE: &str = r#"[ -x "$0" ] || exit 0; exec "$0""#;

/// `path` as an entry spells it: a path that is not UTF-8 is refused, never
/// written as another.
fn text(path: &Path) -> Result<&str, Error> {
    let not = || Error::other(format!("{} is not UTF-8", path.display()));
    path.to_str().ok_or_else(not)
}

/// svrngs kept: the entry ([`file`]) that runs `program` over `root`
/// whenever this person logs in, started again if it fails, its words in
/// the data dir's log; and the opener, which runs `program`'s `open` over
/// `root` so the home page opens again with no terminal, an app in the
/// person's Applications on macOS and an entry in their applications menu
/// on Linux. Each is what web/install.sh wrote before svrngs did, but that
/// the menu's entry names the program by `TryExec` too, so a menu shows it
/// only while the program is there: a package manager that removes svrngs
/// takes nothing from the person's home. Where the opener is, in the
/// person's words.
pub fn keep(home: &Path, root: &Path, program: &Path) -> Result<&'static str, Error> {
    let (root, entry) = (std::path::absolute(root)?, file(home));
    let (dir, run) = (text(&root)?, text(program)?);
    let paths = format!("{}:{PATHS}", text(program.parent().unwrap_or(program))?);
    std::fs::create_dir_all(entry.parent().unwrap_or(home))?;
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let log = format!("{dir}/{}", crate::cli::LOG);
        let label = job::label(job::LOGIN_AGENT);
        let login = serde_json::json!({
            "Label": label,
            "ProgramArguments": ["/bin/sh", "-c", WHILE_THERE, run],
            "EnvironmentVariables": { "PATH": paths, DIR: dir },
            "RunAtLoad": true,
            "KeepAlive": { "SuccessfulExit": false },
            "StandardOutPath": log,
            "StandardErrorPath": log,
        });
        plist::to_file_xml(&entry, &login).map_err(Error::other)?;
        let app = home.join("Applications/svrngs.app/Contents");
        let script = app.join("MacOS/svrngs");
        std::fs::create_dir_all(app.join("MacOS"))?;
        std::fs::write(app.join("Info.plist"), "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>svrngs</string></dict></plist>\n")?;
        let named = format!(
            "run=\"{run}\" dir=\"{dir}\" entry=\"{}\" label={label}",
            text(&entry)?
        );
        std::fs::write(
            &script,
            format!("#!/bin/sh\n{named}\n{}", include_str!("opener.sh")),
        )?;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
        Ok("Applications")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::fs::write(&entry, format!("[Unit]\nDescription=svrngs\n[Service]\nExecStart={run}\nEnvironment={DIR}={dir}\nEnvironment=PATH={paths}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n"))?;
        let shared = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty());
        let menu = shared.map_or_else(|| home.join(".local/share"), PathBuf::from);
        std::fs::create_dir_all(menu.join("applications"))?;
        std::fs::write(menu.join("applications/svrngs.desktop"), format!("[Desktop Entry]\nType=Application\nName=svrngs\nTryExec={run}\nExec=env \"{DIR}={dir}\" \"{run}\" open\n"))?;
        Ok("applications menu")
    }
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
