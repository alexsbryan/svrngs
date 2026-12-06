// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai shared/crates/host-kit/src/service.rs@8ed8d99b0
//! A person's systemd user manager as svrngs and Give ask it: `systemctl --user` and linger (FIVE_PROGRAMS §2c).
//! Without linger a unit dies at logout.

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

    /// `systemctl --user <verb> <name>`, with its output on failure: `start`, `restart`, or `enable --now`/`disable
    /// --now`, which last past the next boot.
    pub fn ctl(&self, args: &[&str]) -> Result<(), String> {
        let out = self.systemctl(args)?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("systemctl {} failed: {}", args.join(" "), stderr.trim()))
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

    /// Make this user's manager outlive sessions, so the unit survives logout and returns at boot. Probes first: a
    /// repeat polkit prompt is not harmless.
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

/// PATH from the installing shell, where the toolchain resolves: service managers give a minimal PATH, which severed
/// svrn's SCIP exporters (2026-08-06).
pub fn captured_path() -> String {
    std::env::var("PATH")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".to_string())
}

/// Argv asking logind whether this user's manager survives logout; `show-user --property=Linger` answers with no active
/// session, as in a remote install.
pub fn linger_probe_argv(user: &str) -> Vec<String> {
    vec!["show-user".into(), user.into(), "--property=Linger".into()]
}

/// Argv that turns lingering on for one user. No `--now`, no elevation:
/// enabling it for ONESELF is what default polkit rules permit.
pub fn linger_enable_argv(user: &str) -> Vec<String> {
    vec!["enable-linger".into(), user.into()]
}

/// Whether `loginctl show-user` output says lingering is on, by whole line: `contains("Linger")` reads `Linger=no` as
/// yes and skips the install's point.
pub fn linger_is_enabled(show_user_output: &str) -> bool {
    show_user_output
        .lines()
        .any(|line| line.trim() == "Linger=yes")
}

/// The warning when lingering can't be turned on: what the user loses and the one command that fixes it, logind's
/// stderr kept (ARCH principle 6).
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

/// Whose manager logind is asked to keep alive: `$USER` in an interactive shell; `id -un` for an install run from
/// something else.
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
