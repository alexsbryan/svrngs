// SPDX-License-Identifier: AGPL-3.0-or-later
//! launchd as a Mac's executor and svrngs's login check ask it: `/bin/launchctl` by absolute path, and what it prints.

/// What `launchctl` prints asked `args`, or what it said failing.
#[cfg(target_os = "macos")]
pub fn launchctl(args: &[&str]) -> Result<String, String> {
    ask(args).and_then(|out| crate::keep::os::answer("launchctl", args, out))
}

#[cfg(target_os = "macos")]
fn ask(args: &[&str]) -> Result<std::process::Output, String> {
    let out = std::process::Command::new("/bin/launchctl")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output();
    tracing::debug!(target: "job", ?args, code = out.as_ref().ok().and_then(|o| o.status.code()), "job: asked launchd");
    out.map_err(|e| format!("launchctl {}: {e}", args.join(" ")))
}

/// What launchd prints of service `target`; none where it knows no such service (exit 113). Any other failure is an
/// error, never an absence.
#[cfg(target_os = "macos")]
pub fn print(target: &str) -> Result<Option<String>, String> {
    let out = ask(&["print", target])?;
    let absent = out.status.code() == Some(113);
    tracing::debug!(target: "job", service = target, absent, "job: whether launchd knows a service");
    match absent {
        true => Ok(None),
        false => crate::keep::os::answer("launchctl", &["print", target], out).map(Some),
    }
}

/// Each override `launchctl print-disabled` lists for `label`: `enabled` or `disabled`.
#[cfg(target_os = "macos")]
pub fn overridden<'a>(overrides: &'a str, label: &str) -> impl Iterator<Item = &'a str> {
    let key = format!("\"{label}\" => ");
    overrides.lines().filter_map(move |l| l.trim().strip_prefix(&key))
}

/// A top-level property `launchctl print` shows, one tab in: `key` is its name and ` = `.
pub fn field<'a>(show: &'a str, key: &str) -> Option<&'a str> {
    show.lines().find_map(|l| l.strip_prefix('\t')?.strip_prefix(key))
}
