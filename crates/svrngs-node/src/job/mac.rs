// SPDX-License-Identifier: AGPL-3.0-or-later
//! Read an exact login registration, never discover agents by name alone.

#[cfg(target_os = "macos")]
use super::{Keep, Read, Scope};
#[cfg(target_os = "macos")]
use crate::lend::{Approved, Lend, Raw};
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;

#[cfg(target_os = "macos")]
pub(crate) const PREFIX: &str = "svrngs-keeper-"; // keeper's launchd::label wire name

#[cfg(target_os = "macos")]
pub fn door_at_login(pid: Option<u32>) -> Option<()> {
    registered_agent(super::LOGIN_AGENT, pid).ok().map(|_| ())
}

/// The agent `base` names, registered from its plist in this account's LaunchAgents, by the label launchd knows it by
/// here ([`super::label`]).
#[cfg(target_os = "macos")]
fn registered_agent(base: &str, pid: Option<u32>) -> Result<(PathBuf, String), &'static str> {
    let label = super::label(base);
    let uid = crate::uid::mine()?;
    let domain = format!("gui/{uid}");
    let target = format!("{domain}/{label}");
    let home = std::env::var_os("HOME").ok_or("this account's home can't be read")?;
    let path = PathBuf::from(home).join(format!("Library/LaunchAgents/{label}.plist"));
    let unasked = |_| "launchd can't be asked just now";
    let shown = print(&target).map_err(unasked)?;
    let overrides = launchctl(&["print-disabled", &domain]).map_err(unasked)?;
    let verified = shown.as_ref().is_some_and(|o| registered(o, &path, pid))
        && path.symlink_metadata().is_ok_and(|m| m.is_file())
        && overridden(&overrides, &label).all(|v| v == "enabled");
    tracing::debug!(target: "job", %target, ?pid, verified, "job: launchd login registration");
    shown
        .filter(|_| verified)
        .map(|out| (path, out))
        .ok_or("it has no verified login registration")
}

/// What `launchctl` prints asked `args`, or what it said failing.
#[cfg(target_os = "macos")]
pub(crate) fn launchctl(args: &[&str]) -> Result<String, String> {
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
pub(crate) fn print(target: &str) -> Result<Option<String>, String> {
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
pub(crate) fn overridden<'a>(overrides: &'a str, label: &str) -> impl Iterator<Item = &'a str> {
    let key = format!("\"{label}\" => ");
    overrides
        .lines()
        .filter_map(move |l| l.trim().strip_prefix(&key))
}

fn registered(show: &str, path: &Path, pid: Option<u32>) -> bool {
    field(show, "path = ").is_some_and(|p| Path::new(p) == path)
        && field(show, "properties = ").is_some_and(|p| p.split(" | ").any(|v| v == "runatload"))
        && pid.is_none_or(|pid| running(show) == Some(pid))
}

/// A top-level property `launchctl print` shows, one tab in: `key` is its name and ` = `.
pub(crate) fn field<'a>(show: &'a str, key: &str) -> Option<&'a str> {
    show.lines()
        .find_map(|l| l.strip_prefix('\t')?.strip_prefix(key))
}

fn running(show: &str) -> Option<u32> {
    field(show, "pid = ")?.parse().ok()
}

/// The name is a lookup hint; the door still judges the actual listener and taker.
#[cfg(target_os = "macos")]
pub fn now(label: &str) -> super::Read {
    let name = label.strip_prefix(PREFIX).ok_or("not a keeper service")?;
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("not a keeper service name");
    }
    let (path, show) = registered_agent(label, None)?;
    let pid = running(&show).ok_or("it isn't running")?;
    let start = crate::uid::start(pid).ok_or("its process can't be read")?;
    let body = std::fs::read(path).map_err(|_| "its plist can't be read")?;
    let files = hex::encode(ring::digest::digest(&ring::digest::SHA256, &body));
    let keep = super::Keep {
        unit: label.into(),
        files: files.clone(),
    };
    Ok(super::Now {
        keep,
        whole: files,
        scope: super::Scope::Agent((pid, start)),
    })
}

/// A Mac lend's grant through restarts, the one decider: the svrngs-keeper agent, when every approved process descends
/// from its root. Else none, traced.
#[cfg(target_os = "macos")]
pub fn kept(read: fn(&str) -> Read, lend: &Lend, approved: &Approved, chose: bool) -> Option<Keep> {
    let chosen = chose && lend.raw() != Raw::Udp;
    let held = &approved.processes;
    let theirs = |scope: &Scope| super::holds(scope, None, held, crate::uid::descends);
    let keep = match chosen.then(|| read(&format!("{PREFIX}{}", lend.name))) {
        None => Err("its lender chooses again after each restart, or it is UDP"),
        Some(now) => now.and_then(|now| match now.scope {
            Scope::Agent(_) if theirs(&now.scope) => Ok(now.keep),
            Scope::Agent(_) => Err("it approves no process, or one that isn't the agent's"),
            Scope::Cgroups(_) => Err("it isn't a launch agent"),
        }),
    };
    tracing::debug!(target: "job", lend = %lend.name, chose, ?held, ?keep, "job: a Mac lend's grant, the launch agent svrngs runs it under, or why not");
    keep.ok()
}

#[cfg(test)]
mod tests;
