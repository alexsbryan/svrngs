// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai shared/crates/host-kit/src/service.rs@8ed8d99b0
//! A person's own systemd user manager, as svrngs and Give ask it: a
//! `systemctl --user` verb or `show`, and whether the account lingers
//! (FIVE_PROGRAMS §2c). Its unit-writing verbs went with Keeper's program;
//! svrngs's controller writes and drives units itself (svrngs-node
//! keep/systemd.rs).
//!
//! A user unit lives inside `user@<uid>.service`, and systemd stops that
//! manager when the user's last session ends. So `WantedBy=default.target`
//! means "at login", not "at boot": without lingering the program dies at
//! logout and does not come back until someone logs in again.
//! `loginctl enable-linger <user>` is what makes the user manager start at
//! boot and outlive every session; it is also the only part of an install
//! that a distro's polkit may refuse, so it is a warning and never a fatal
//! error. Nothing here turns it back off: lingering is a property of the
//! USER, and another of their units may be living on it.
//!
//! The argv deciders and output parses are pure and compiled on every
//! platform, so a string is checkable from whatever host the suite runs on.

use std::path::PathBuf;

/// The two programs a user-unit install drives. [`Self::system`] is the
/// host's; a test points each at a stand-in.
#[derive(Debug, Clone)]
pub struct SystemdUser {
    systemctl: PathBuf,
    loginctl: PathBuf,
}

impl SystemdUser {
    /// The host's `systemctl` and `loginctl`, resolved on `PATH`.
    pub fn system() -> Self {
        Self::at("systemctl", "loginctl")
    }

    /// Named programs, for a test's stand-ins.
    pub fn at(systemctl: impl Into<PathBuf>, loginctl: impl Into<PathBuf>) -> Self {
        Self {
            systemctl: systemctl.into(),
            loginctl: loginctl.into(),
        }
    }

    fn systemctl(&self, args: &[&str]) -> Result<std::process::Output, String> {
        std::process::Command::new(&self.systemctl)
            .args(args)
            .output()
            .map_err(|e| format!("systemctl {}: {e}", args.join(" ")))
    }

    /// `systemctl --user <verb> <name>`, and what it said if it failed:
    /// `start`, `restart`, and `enable --now` or `disable --now`, which make
    /// a start or a stop last past the next boot.
    pub fn ctl(&self, args: &[&str]) -> Result<(), String> {
        let out = self.systemctl(args)?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("systemctl {} failed: {}", args.join(" "), stderr.trim()))
    }

    /// `systemctl --user show <name> -p <property>,…`: its `KEY=value`
    /// lines, as it printed them.
    pub fn show(&self, name: &str, properties: &[&str]) -> Result<String, String> {
        let properties = properties.join(",");
        let out = self.systemctl(&["--user", "show", name, "-p", &properties])?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!("systemctl --user show {name} failed: {}", stderr.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Whether this user's manager outlives their sessions, so what it
    /// enables starts at boot: `loginctl show-user`'s `Linger`, or why it
    /// could not be read.
    pub fn lingers(&self) -> Result<bool, String> {
        let user = current_username().ok_or("cannot resolve the current username")?;
        let out = std::process::Command::new(&self.loginctl)
            .args(linger_probe_argv(&user))
            .output()
            .map_err(|e| format!("spawn loginctl: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!("loginctl show-user {user} failed: {}", stderr.trim()));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        if linger_is_enabled(&stdout) {
            Ok(true)
        } else if stdout.lines().any(|line| line.trim() == "Linger=no") {
            Ok(false)
        } else {
            Err(format!("loginctl gave no Linger state for {user}"))
        }
    }

    /// Make this user's systemd manager outlive their sessions, so the unit
    /// stays up across logout and comes back at boot. The probe runs first
    /// and an already-lingering user is left alone (a repeat polkit prompt
    /// on a desktop host is not harmless).
    pub fn ensure_linger(&self, prefix: &str, what: &str) {
        let Some(user) = current_username() else {
            eprintln!(
                "{}",
                linger_refusal_warning(
                    prefix,
                    what,
                    "$USER",
                    "cannot resolve the current username"
                )
            );
            return;
        };
        if let Ok(out) = std::process::Command::new(&self.loginctl)
            .args(linger_probe_argv(&user))
            .output()
        {
            if out.status.success() && linger_is_enabled(&String::from_utf8_lossy(&out.stdout)) {
                return;
            }
        }
        match std::process::Command::new(&self.loginctl)
            .args(linger_enable_argv(&user))
            .output()
        {
            Ok(out) if out.status.success() => eprintln!(
                "{prefix}: enabled lingering for {user} — the {what} now survives \
                 logout and starts at boot without a login"
            ),
            Ok(out) => eprintln!(
                "{}",
                linger_refusal_warning(prefix, what, &user, &String::from_utf8_lossy(&out.stderr))
            ),
            Err(e) => eprintln!(
                "{}",
                linger_refusal_warning(prefix, what, &user, &format!("spawn loginctl: {e}"))
            ),
        }
    }
}

/// `%` is a systemd unit-file specifier; escape it so a value containing one
/// survives the round-trip.
pub fn escape_specifiers(value: &str) -> String {
    value.replace('%', "%%")
}

/// PATH as seen by the shell that ran the install — the one environment
/// where the operator's toolchain is known to resolve. Service managers start
/// programs with a minimal PATH, which silently severed svrn's SCIP exporters
/// (live incident 2026-08-06). Capturing at install time generalizes across
/// toolchain managers instead of enumerating their directories.
pub fn captured_path() -> String {
    std::env::var("PATH")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".to_string())
}

/// Argv that asks logind "does this user's manager survive logout?".
///
/// `show-user --property=Linger` answers for a user with no active session
/// too, which is the state an install run from a remote shell is in.
pub fn linger_probe_argv(user: &str) -> Vec<String> {
    vec!["show-user".into(), user.into(), "--property=Linger".into()]
}

/// Argv that turns lingering on for one user. No `--now`, no elevation:
/// enabling it for ONESELF is what default polkit rules permit.
pub fn linger_enable_argv(user: &str) -> Vec<String> {
    vec!["enable-linger".into(), user.into()]
}

/// Is lingering already on, per `loginctl show-user` output?
///
/// Whole-line equality rather than `contains`: the block this parses also
/// carries the word in its negative form, so a laxer `contains("Linger")`
/// reads `Linger=no` as a yes and the install then skips the only step
/// that was the point.
pub fn linger_is_enabled(show_user_output: &str) -> bool {
    show_user_output
        .lines()
        .any(|line| line.trim() == "Linger=yes")
}

/// What the operator is told when lingering could not be turned on: the
/// absence in the words of its consequence, not in logind's (ARCH principle
/// 6). The manager's own stderr is kept, but the sentence that matters is
/// what the user loses and the one command that fixes it.
pub fn linger_refusal_warning(prefix: &str, what: &str, user: &str, detail: &str) -> String {
    let detail = detail.trim();
    let because = if detail.is_empty() {
        String::new()
    } else {
        format!(" ({detail})")
    };
    format!(
        "{prefix}: WARNING — could not enable lingering for {user}{because}.\n\
         {prefix}:   The {what} will STOP AT LOGOUT: systemd tears down your user\n\
         {prefix}:   manager when your last session ends, and it does not come back\n\
         {prefix}:   until you log in again, and nothing can reach it for that\n\
         {prefix}:   whole window.\n\
         {prefix}:   Fix it with:  loginctl enable-linger {user}\n\
         {prefix}:   (some distros' polkit rules require an administrator to run it)."
    )
}

/// Whose manager we are asking logind to keep alive. `$USER` is set by every
/// interactive shell; `id -un` covers the install run from something that is
/// not one.
fn current_username() -> Option<String> {
    for key in ["USER", "LOGNAME"] {
        if let Ok(name) = std::env::var(key) {
            let name = name.trim().to_string();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    let out = std::process::Command::new("id").arg("-un").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
#[path = "systemd/tests.rs"]
mod tests;
