// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor: a program is a launch agent of its person's, its plist
//! in `~/Library/LaunchAgents` under the label Keeper gives it (job.rs
//! `label`, the one reader of a test's labels). Read with `launchctl print`
//! and `print-disabled`, as job/mac.rs reads a lend's; changed with
//! `launchctl`, by its one absolute path. A person's stop is launchd's own
//! `disable`, which holds across logins until a start enables it again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::os::{read, tail, write_whole, Os};
use super::{Agents, Effect, Host, Intent, Invocation, Name, Observed, Seen, State, Unit};

pub struct Launchd {
    agents: Agents,
    folder: PathBuf,
    domain: String,
}

impl Launchd {
    /// This process's person's agents, written for their home and `PATH`.
    pub fn here() -> Result<Launchd, String> {
        let home = std::env::var("HOME")
            .map_err(|_| "no HOME, so no folder of this person's to keep agents in")?;
        let places = svrngs_keeper::kept::Places::here().map_err(|e| e.to_string())?;
        let uid = crate::uid::mine()?;
        Ok(Launchd {
            agents: Agents {
                path: svrngs_keeper::systemd::captured_path(),
                labels: crate::job::label("svrngs-keeper-"),
                logs: places.data.to_string_lossy().into_owned(),
                home: home.clone(),
            },
            folder: PathBuf::from(home).join("Library/LaunchAgents"),
            domain: format!("gui/{uid}"),
        })
    }

    fn label(&self, name: &Name) -> String {
        format!("{}{}", self.agents.labels, name.as_str())
    }

    fn plist(&self, name: &Name) -> PathBuf {
        self.folder.join(format!("{}.plist", self.label(name)))
    }

    /// `launchctl`'s answer, or why it gave none.
    fn launchctl(&self, args: &[&str]) -> Result<String, String> {
        let out = std::process::Command::new("/bin/launchctl")
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("launchctl {}: {e}", args.join(" ")))?;
        tracing::debug!(target: "keep", ?args, code = out.status.code(), "keep: asked launchd");
        match out.status.success() {
            true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
            false => Err(format!(
                "launchctl {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        }
    }

    fn target(&self, name: &Name) -> String {
        format!("{}/{}", self.domain, self.label(name))
    }

    /// Out of launchd now; one it does not hold has nothing to stop.
    fn out(&self, name: &Name) -> Result<(), String> {
        match self.launchctl(&["print", &self.target(name)]) {
            Ok(_) => self.launchctl(&["bootout", &self.target(name)]).map(drop),
            Err(_) => Ok(()),
        }
    }

    fn bootstrap(&self, name: &Name) -> Result<(), String> {
        let plist = self.plist(name);
        self.launchctl(&["bootstrap", &self.domain, &plist.to_string_lossy()])
            .map(drop)
    }
}

impl Os for Launchd {
    fn observe(&self, _: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let disabled = self.launchctl(&["print-disabled", &self.domain])?;
        let mut programs = BTreeMap::new();
        for name in names {
            let file = read(&self.plist(name))?;
            let off = disabled
                .lines()
                .any(|l| l.trim() == format!("\"{}\" => disabled", self.label(name)));
            let unit = match (self.launchctl(&["print", &self.target(name)]), &file) {
                (Ok(shown), _) => Unit::Known {
                    unread: false,
                    at_login: !off,
                    state: state(&shown),
                },
                (Err(_), Some(_)) => Unit::Known {
                    unread: false,
                    at_login: !off,
                    state: State::Stopped,
                },
                (Err(_), None) => Unit::Unknown,
            };
            tracing::debug!(target: "keep", name = name.as_str(), ?unit, off, "keep: observed");
            programs.insert(
                name.clone(),
                Seen {
                    file,
                    unit,
                    image: None,
                },
            );
        }
        Ok(Observed {
            host: Host::Launchd(self.agents.clone()),
            programs,
        })
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        tracing::info!(target: "keep", ?effect, "keep: doing");
        match effect {
            Effect::Render { name, text, .. } => write_whole(&self.plist(name), text),
            Effect::Start { name, .. } => {
                self.launchctl(&["enable", &self.target(name)])?;
                match self.launchctl(&["print", &self.target(name)]) {
                    Ok(_) => self.launchctl(&["kickstart", &self.target(name)]).map(drop),
                    Err(_) => self.bootstrap(name),
                }
            }
            Effect::Stop { name, .. } => {
                self.out(name)?;
                self.launchctl(&["disable", &self.target(name)]).map(drop)
            }
            // launchd reads a plist only when it is bootstrapped.
            Effect::Restart { name, .. } => self.out(name).and_then(|_| self.bootstrap(name)),
            Effect::Remove { name, .. } => {
                self.out(name)?;
                match std::fs::remove_file(self.plist(name)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        Err(format!("remove {}: {e}", self.label(name)))
                    }
                    _ => Ok(()),
                }
            }
            Effect::Slice | Effect::Unslice | Effect::Reload => Ok(()),
            Effect::Pull { .. } | Effect::Snapshot { .. } | Effect::Restore { .. } => {
                Err("a program of images is not kept on a Mac".into())
            }
        }
    }

    /// Keeper's witness on a Mac (host/mac.rs `owns`): every process
    /// holding `port` descends from the agent's own.
    fn answers(&self, name: &Name, port: u16) -> Result<bool, String> {
        let shown = self.launchctl(&["print", &self.target(name)])?;
        let pid = match state(&shown) {
            State::Running { invocation, .. } => invocation.0.split('/').next().map(str::to_owned),
            _ => None,
        };
        let pid = pid.and_then(|p| p.parse().ok());
        let owned = match pid {
            Some(pid) => svrngs_keeper::host::owns(port, pid)?,
            None => false,
        };
        tracing::debug!(target: "keep", name = name.as_str(), port, ?pid, owned, "keep: whether its agent alone answers on its port");
        Ok(owned)
    }

    /// Its last exit code, as launchd says it, and the last of its output.
    fn ended(&self, name: &Name) -> (Option<String>, Option<String>) {
        let shown = self
            .launchctl(&["print", &self.target(name)])
            .unwrap_or_default();
        let ended = match state(&shown) {
            State::Failed(code) => {
                Some(format!("its last {code}").replace("exit", "exit code was"))
            }
            _ => None,
        };
        let log = PathBuf::from(&self.agents.logs)
            .join(name.as_str())
            .join("program.log");
        let said = std::fs::read_to_string(log).ok().and_then(|t| tail(&t));
        (ended, said)
    }
}

/// What `launchctl print` says of a loaded agent: running, with its process
/// and run count, which name one run apart; or how its last run ended.
fn state(shown: &str) -> State {
    let field = |key: &str| {
        shown
            .lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(" = "))
            .map(str::trim)
    };
    match (field("state"), field("pid"), field("last exit code")) {
        (Some("running"), Some(pid), _) => State::Running {
            invocation: Invocation(format!("{pid}/{}", field("runs").unwrap_or("0"))),
            memory: None,
            since: None,
        },
        (Some("running" | "spawn scheduled"), ..) => State::Starting,
        (_, _, Some("0") | None) => State::Stopped,
        (_, _, Some(code)) => State::Failed(format!("exit {code}")),
    }
}
