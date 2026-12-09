//! `cargo xtask dev --mine [off]`: your login svrngs runs this checkout's build, or the installed one again (on a Mac).

// One svrngs holds your data, so your real groups see a change only through the login service.

// Over ~/.svrngs, a build newer than your release may write data that release can't read.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The login service's launchd label, as web/install.sh and svrngs-node job.rs `LOGIN_AGENT` spell it.
const LABEL: &str = "sh.svrnme.svrngs";

/// `cmd`'s standard output once it exits 0; else what it said.
fn output(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{cmd:?}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `cmd` run with this terminal's output; an error unless it exits 0.
pub fn status(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{cmd:?}: {status}"))
}

/// The cargo that runs this task (cargo sets `CARGO`), else the one on `PATH`.
pub fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// `$HOME`, or why there is none.
fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set, so no LaunchAgents folder is known".into())
}

/// `on`: login runs a build copied to target/dev, which a test build in target/debug never swaps; else
/// ~/.local/bin/svrngs.
pub fn mine(root: &Path, on: bool) -> Result<bool, String> {
    if !cfg!(target_os = "macos") {
        return Err("--mine runs on a Mac: it points launchd's login svrngs at a build".into());
    }
    let home = home()?;
    let plist = home.join(format!("Library/LaunchAgents/{LABEL}.plist"));
    let bin = match on {
        true => {
            status(cargo().args(["build", "-p", "svrngs"]).current_dir(root))?;
            let dev = root.join("target/dev");
            std::fs::create_dir_all(&dev).map_err(|e| format!("{}: {e}", dev.display()))?;
            // A new file each time: macOS kills a signed binary rewritten in place.
            let fresh = dev.join(".svrngs");
            std::fs::copy(root.join("target/debug/svrngs"), &fresh).map_err(|e| format!("{}: {e}", fresh.display()))?;
            std::fs::rename(&fresh, dev.join("svrngs")).map_err(|e| format!("{}: {e}", dev.display()))?;
            dev.join("svrngs")
        }
        false => home.join(".local/bin/svrngs"),
    };
    // The program is the entry's last argument: its only one as install.sh wrote it, and after `/bin/sh -c <line>` as
    // svrngs writes it (login.rs `keep`).
    let buddy = "/usr/libexec/PlistBuddy";
    let printed = output(Command::new(buddy).args(["-c", "Print :ProgramArguments"]).arg(&plist))?;
    let last = printed.lines().count().saturating_sub(3);
    let set = format!("Set :ProgramArguments:{last} {}", bin.display());
    status(Command::new(buddy).args(["-c", &set]).arg(&plist))?;
    let uid = output(Command::new("id").arg("-u"))?.trim().to_string();
    let (domain, target) = (format!("gui/{uid}"), format!("gui/{uid}/{LABEL}"));
    let quiet = || Stdio::null();
    let _ = Command::new("launchctl")
        .args(["bootout", &target])
        .stderr(quiet())
        .status();
    // bootout returns before the job is gone, and bootstrap fails (5) until it is.
    for _ in 0..50 {
        let mut boot = Command::new("launchctl");
        let booted = boot.args(["bootstrap", &domain]).arg(&plist).stderr(quiet()).status();
        if booted.is_ok_and(|s| s.success()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let printed = Command::new("launchctl")
        .args(["print", &target])
        .stdout(quiet())
        .status();
    let running = printed.is_ok_and(|s| s.success());
    match running {
        true => println!("Your login svrngs now runs {}.", bin.display()),
        false => eprintln!(
            "xtask: launchd does not know {target} after loading {}",
            plist.display()
        ),
    }
    Ok(running)
}
