// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor: a program is a launch agent of its person's, its plist
//! in `~/Library/LaunchAgents` under the label Keeper gives it (job.rs
//! `label`, the one reader of a test's labels). Read with `launchctl print`
//! and `print-disabled`, as job/mac.rs reads a lend's; changed with
//! `launchctl`, by its one absolute path. A person's stop is launchd's own
//! `disable`, which holds across logins until a start enables it again; a
//! program only its layer starts (`Boot::WhenAsked`) is disabled again
//! after each start, so no login loads it.
//! A program of images is an agent too, its program `podman run` attached
//! (render.rs `images_agent`), its container in Podman's machine, which a
//! person starts: where Podman doesn't answer, every program of images
//! waits, said why ([`super::os::podman_runs`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use svrngs_keeper::machine::{needs_rosetta, rosetta_off};
use svrngs_keeper::podman::Podman;
use svrngs_keeper::runtime::{rootless, App};

use super::os::{podman_runs, read, tail, write_whole, Os, NO_PODMAN, NO_ROSETTA};
use super::{Agents, Effect, Host, Intent, Invocation, Name, Observed, Seen, Source, State, Unit};

pub struct Launchd {
    agents: Agents,
    folder: PathBuf,
    domain: String,
    /// The `podman` on this person's `PATH`, or where Podman's installers
    /// put it; none where it isn't installed.
    podman: Option<String>,
}

impl Launchd {
    /// This process's person's agents, written for their home and `PATH`.
    pub fn here() -> Result<Launchd, String> {
        let home = std::env::var("HOME")
            .map_err(|_| "no HOME, so no folder of this person's to keep agents in")?;
        let places = svrngs_keeper::kept::Places::here().map_err(|e| e.to_string())?;
        let uid = crate::uid::mine()?;
        let path = svrngs_keeper::systemd::captured_path();
        let installed = ["/opt/podman/bin", "/opt/homebrew/bin", "/usr/local/bin"];
        let podman = (path.split(':').chain(installed))
            .map(|dir| Path::new(dir).join("podman"))
            .find(|p| p.is_absolute() && p.is_file())
            .map(|p| p.to_string_lossy().into_owned());
        tracing::debug!(target: "keep", ?podman, "keep: the podman a program of images runs by");
        Ok(Launchd {
            agents: Agents {
                path,
                labels: crate::job::label("svrngs-keeper-"),
                logs: places.data.to_string_lossy().into_owned(),
                home: home.clone(),
                podman: Err(NO_PODMAN.into()),
                arch: std::env::consts::ARCH.into(),
                rosetta: Err(NO_ROSETTA.into()),
            },
            folder: PathBuf::from(home).join("Library/LaunchAgents"),
            domain: format!("gui/{uid}"),
            podman,
        })
    }

    /// The `podman` an agent of images runs, where Podman answers here;
    /// or why none runs ([`podman_runs`]).
    fn containers(&self) -> Result<String, String> {
        let podman = self.podman()?;
        let said = |e: svrngs_keeper::podman::PodmanError| e.to_string();
        let answered = podman.run(&["info", "--format", "{{.Host.Arch}}"]);
        let listed = || {
            podman
                .run(&["machine", "list", "--format", "json"])
                .map_err(said)
        };
        podman_runs(answered.map(drop).map_err(said), listed)?;
        // Its machine as root runs nothing (svrngs-keeper's `rootless`).
        rootless(&podman).map_err(|e| e.to_string())?;
        Ok(self.podman.clone().unwrap_or_default())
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

    /// Out of launchd now, one it does not hold having nothing to stop;
    /// and, an agent of images (its file names its container's label,
    /// render.rs `images_agent`), its container gone from Podman's machine
    /// too, stopped as its card gives it time to (`--stop-timeout`). Its
    /// `podman run` is a client of the machine's: booted out, it ends and
    /// leaves the container running there, holding the app's volumes and
    /// port (keep/launchd/tests.rs, "stopped, no container of it is left").
    fn out(&self, name: &Name) -> Result<(), String> {
        if self.launchctl(&["print", &self.target(name)]).is_ok() {
            self.launchctl(&["bootout", &self.target(name)])?;
        }
        let label = format!("{}={}", super::render::LABEL, name.as_str());
        let file = read(&self.plist(name))?;
        let images = file.is_some_and(|f| f.contains(&format!("--label={label}")));
        tracing::debug!(target: "keep", name = name.as_str(), images, "keep: out of launchd, and an agent of images's container removed");
        if images {
            let rm = [
                "rm",
                "--force",
                "--ignore",
                "--filter",
                &format!("label={label}"),
            ];
            (self.podman()?).run(&rm).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Running in launchd, enabled first, as launchd refuses a disabled
    /// agent its bootstrap; then disabled again where it is not to start at
    /// login ([`super::Boot::at_login`]): launchd loads every enabled
    /// agent's plist at login, and runs it, its `KeepAlive` being true.
    fn up(&self, name: &Name, at_login: bool) -> Result<(), String> {
        self.launchctl(&["enable", &self.target(name)])?;
        match self.launchctl(&["print", &self.target(name)]) {
            Ok(_) => self.launchctl(&["kickstart", &self.target(name)]).map(drop),
            Err(_) => self.bootstrap(name),
        }?;
        match at_login {
            true => Ok(()),
            false => self.launchctl(&["disable", &self.target(name)]).map(drop),
        }
    }

    fn bootstrap(&self, name: &Name) -> Result<(), String> {
        let plist = self.plist(name);
        self.launchctl(&["bootstrap", &self.domain, &plist.to_string_lossy()])
            .map(drop)
    }
}

impl Os for Launchd {
    /// Podman, by the program found; or why there is none.
    fn podman(&self) -> Result<Podman, String> {
        let podman = self.podman.as_deref().ok_or(NO_PODMAN)?;
        Ok(Podman::at(podman))
    }

    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let images = intent
            .values()
            .any(|p| matches!(p.source, Source::Images { .. }));
        let containers = match images {
            true => self.containers(),
            false => Err("no program of images is asked for here, so Podman was not asked".into()),
        };
        let intel = intent.values().any(|p| match &p.source {
            Source::Images { images, .. } => {
                needs_rosetta(images.card(), "macos", &self.agents.arch)
            }
            Source::Native(_) => false,
        });
        // Give's reader of the machine's Rosetta, asked where it matters.
        let rosetta = match (intel, &containers) {
            (false, _) => {
                Err("no program here runs an Intel build, so Rosetta was not asked".into())
            }
            (true, Err(why)) => Err(why.clone()),
            (true, Ok(_)) => match rosetta_off(&self.podman()?) {
                Ok(false) => Ok(()),
                Ok(true) => Err(NO_ROSETTA.into()),
                Err(e) => Err(e.to_string()),
            },
        };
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
            let image = match intent.get(name).map(|p| &p.source) {
                Some(Source::Images { images, .. }) if containers.is_ok() => {
                    let image = images.card().services[0].image.as_str();
                    let podman = self.podman()?;
                    let here = podman.answers(&["image", "exists", image]);
                    Some(here.map_err(|e| e.to_string())?)
                }
                _ => None,
            };
            tracing::debug!(target: "keep", name = name.as_str(), ?unit, off, ?image, "keep: observed");
            programs.insert(name.clone(), Seen { file, unit, image });
        }
        tracing::debug!(target: "keep", ?containers, ?rosetta, "keep: whether a program of images runs here now, and one of an Intel build");
        let agents = Agents {
            podman: containers,
            rosetta,
            ..self.agents.clone()
        };
        Ok(Observed {
            host: Host::Launchd(agents),
            programs,
        })
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        tracing::info!(target: "keep", ?effect, "keep: doing");
        match effect {
            Effect::Render { name, text, .. } => write_whole(&self.plist(name), text),
            Effect::Start { name, at_login, .. } => self.up(name, *at_login),
            Effect::Stop { name, .. } => {
                self.out(name)?;
                self.launchctl(&["disable", &self.target(name)]).map(drop)
            }
            // launchd reads a plist only when it is bootstrapped.
            Effect::Restart { name, at_login, .. } => {
                self.out(name).and_then(|_| self.up(name, *at_login))
            }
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
            Effect::Pull { image, .. } => (self.podman()?)
                .run(&["pull", image])
                .map(drop)
                .map_err(|e| e.to_string()),
            Effect::Snapshot { name, card, into } => {
                let podman = self.podman()?;
                let app = App::new(&podman, card, name.clone());
                app.snapshot_at(&into.path, svrngs_keeper::runtime::stamp)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            Effect::Restore { name, card, from } => {
                let podman = self.podman()?;
                let app = App::new(&podman, card, name.clone());
                app.restore(&from.path).map_err(|e| e.to_string())
            }
        }
    }

    // No `retire`: Keeper kept no program of images on a Mac (v1.18.0
    // native_run.rs refuses a card there) and sealed no agent (kept.rs
    // `sealed`, with a unit only), so adopt.rs retires none here.

    /// Keeper's stop on a Mac (v1.18.0 launchd.rs `stop`) booted the agent
    /// out and renamed its plist `<label>.stopped`, which no login loads.
    /// Here a stop is launchd's `disable` of the plist where it is: so the
    /// agent is disabled first, then its plist given its name back, Keeper's
    /// bytes, which an approval reads (job/mac.rs `now`). Stopped across a
    /// login at every step. Beside a plist, which a login does load, the
    /// parked file is Keeper's leftover, and goes.
    fn unpark(&self, name: &Name) -> Result<(), String> {
        let parked = self.folder.join(format!("{}.stopped", self.label(name)));
        let plist = read(&self.plist(name))?.is_some();
        let at = read(&parked)?.is_some();
        tracing::debug!(target: "keep", name = name.as_str(), plist, parked = at, "keep: Keeper's parked agent of a stopped program, taken as this controller's stop");
        let moved = |e: std::io::Error| format!("{}: {e}", parked.display());
        match (at, plist) {
            (false, _) => Ok(()),
            (true, true) => std::fs::remove_file(&parked).map_err(moved),
            (true, false) => {
                self.launchctl(&["disable", &self.target(name)])?;
                std::fs::rename(&parked, self.plist(name)).map_err(moved)
            }
        }
    }

    /// Give's agent (`sh.svrnme.give`, `install.sh --give`'s): booted out,
    /// which returns before launchd lets go (web/install.sh `stop`), so
    /// waited for while Give copies each app it keeps (`ExitTimeOut` 0),
    /// said as it goes; then its file gone.
    fn retire_give(&self) -> Result<bool, String> {
        let label = crate::job::label("sh.svrnme.give");
        let (plist, target) = (
            self.folder.join(format!("{label}.plist")),
            format!("{}/{label}", self.domain),
        );
        let here = plist.symlink_metadata().is_ok();
        tracing::debug!(target: "keep", here, "keep: whether Give's own program from a release before is kept at login here");
        if !here {
            return Ok(false);
        }
        tracing::info!(target: "keep", "Stopping Give's program from before this release: it copies each app it keeps to the group first, then svrngs keeps them.");
        if self.launchctl(&["print", &target]).is_ok() {
            self.launchctl(&["bootout", &target])?;
        }
        for looked in 1.. {
            if self.launchctl(&["print", &target]).is_err() {
                break;
            }
            if looked % 20 == 0 {
                tracing::info!(target: "keep", "Still waiting for Give's program from before to finish copying the apps it kept.");
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        match std::fs::remove_file(&plist) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove {}: {e}", plist.display()))
            }
            _ => Ok(true),
        }
    }

    /// Keeper's witness on a Mac (host/mac.rs `owns`): every process
    /// holding `port` descends from the agent's own. A container's port is
    /// held by Podman's forwarder, gvproxy, for every container alike: so
    /// for a program of images, every holder is gvproxy and the container
    /// with its label runs.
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
        let forwarded = || -> Result<bool, String> {
            let holders = svrngs_keeper::host::listeners(port)?;
            let pids = holders.iter().flat_map(|l| l.pids.iter());
            let all = pids
                .map(|pid| svrngs_keeper::host::program(*pid))
                .collect::<Result<Vec<_>, _>>()?;
            let label = format!("label={}={}", super::render::LABEL, name.as_str());
            let filter = [
                "ps",
                "--quiet",
                "--filter",
                &label,
                "--filter",
                "status=running",
            ];
            let runs = (self.podman()?).run(&filter).map_err(|e| e.to_string())?;
            Ok(!all.is_empty() && all.iter().all(|p| p == "gvproxy") && !runs.trim().is_empty())
        };
        let forwarded = !owned && pid.is_some() && forwarded()?;
        tracing::debug!(target: "keep", name = name.as_str(), port, ?pid, owned, forwarded, "keep: whether its agent alone answers on its port");
        Ok(owned || forwarded)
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

#[cfg(test)]
#[path = "launchd/tests.rs"]
mod tests;
