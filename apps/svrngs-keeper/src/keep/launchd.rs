// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor: each program a launch agent in `~/Library/LaunchAgents`, run by `launchctl`; a person's stop is
//! launchd's `disable`, kept at login.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::machine::{needs_rosetta, rosetta_off};
use crate::podman::Podman;
use crate::runtime::rootless;

use crate::launchctl::{field, launchctl, overridden, print};

use super::os::{
    Answers, Holds, Job, NO_PODMAN, NO_ROSETTA, Os, gone, image_here, images, podman_runs, read, tail, write_whole,
};
use super::{Agents, Effect, Host, Intent, Invocation, Name, Observed, Seen, Source, State, Unit};

/// Keeper's label for a program's agent, its name after: `svrngs-keeper-<name>`.
pub const PREFIX: &str = "svrngs-keeper-";

/// What the program keeping these agents tells their executor: this account, how it labels agents, who answers on a port.
pub struct Mac {
    /// This account's uid: its agents' launchd domain, `gui/<uid>`.
    pub uid: u32,
    /// What each agent's label starts with ([`PREFIX`], as the caller sets it), and Give's own agent's whole label.
    pub labels: String,
    pub give: String,
    pub answers: Answers,
}

pub struct Launchd {
    agents: Agents,
    folder: PathBuf,
    domain: String,
    /// The `podman` on this person's `PATH`, or where Podman's installers
    /// put it; none where it isn't installed.
    podman: Option<String>,
    /// The folder its Podman runs in ([`Podman::at`]).
    dir: PathBuf,
    give: String,
    answers: Answers,
}

impl Launchd {
    /// This process's person's agents, written for their home and `PATH`, its Podman run in `dir`.
    pub fn here(dir: &Path, mac: Mac) -> Result<Launchd, String> {
        let home = std::env::var("HOME").map_err(|_| "no HOME, so no folder of this person's to keep agents in")?;
        let places = crate::kept::Places::here().map_err(|e| e.to_string())?;
        let folder = PathBuf::from(&home).join("Library/LaunchAgents");
        let logs = places.data.to_string_lossy().into_owned();
        Ok(Launchd::at(home, folder, logs, dir, mac))
    }

    /// Agents in `folder` for the person at `home`, each program's output under `logs`.
    pub fn at(home: String, folder: PathBuf, logs: String, dir: &Path, mac: Mac) -> Launchd {
        let path = crate::systemd::captured_path();
        let installed = ["/opt/podman/bin", "/opt/homebrew/bin", "/usr/local/bin"];
        let podman = (path.split(':').chain(installed))
            .map(|dir| Path::new(dir).join("podman"))
            .find(|p| p.is_absolute() && p.is_file())
            .map(|p| p.to_string_lossy().into_owned());
        tracing::debug!(target: "keep", ?podman, "keep: the podman a program of images runs by");
        Launchd {
            agents: Agents {
                path,
                labels: mac.labels,
                logs,
                home,
                podman: Err(NO_PODMAN.into()),
                arch: std::env::consts::ARCH.into(),
                rosetta: Err(NO_ROSETTA.into()),
            },
            folder,
            domain: format!("gui/{}", mac.uid),
            podman,
            dir: dir.to_owned(),
            give: mac.give,
            answers: mac.answers,
        }
    }

    /// The `podman` an agent of images runs, where Podman answers here;
    /// or why none runs ([`podman_runs`]).
    fn containers(&self) -> Result<String, String> {
        let podman = self.podman()?;
        let said = |e: crate::podman::PodmanError| e.to_string();
        let answered = podman.run(&["info", "--format", "{{.Host.Arch}}"]);
        let listed = || podman.run(&["machine", "list", "--format", "json"]).map_err(said);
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

    fn target(&self, name: &Name) -> String {
        format!("{}/{}", self.domain, self.label(name))
    }

    /// Out of launchd, and an images agent's container removed from Podman's machine too: a booted-out `podman run`
    /// leaves it holding volumes and port.
    fn out(&self, name: &Name) -> Result<(), String> {
        if print(&self.target(name))?.is_some() {
            launchctl(&["bootout", &self.target(name)])?;
        }
        let label = format!("{}={}", super::render::LABEL, name.as_str());
        let file = read(&self.plist(name))?;
        let images = file.is_some_and(|f| f.contains(&format!("--label={label}")));
        tracing::debug!(target: "keep", name = name.as_str(), images, "keep: out of launchd, and an agent of images's container removed");
        if images {
            let rm = ["rm", "--force", "--ignore", "--filter", &format!("label={label}")];
            (self.podman()?).run(&rm).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Running in launchd, enabled first, as launchd refuses a disabled agent; then disabled again unless `at_login`,
    /// since login runs every enabled agent.
    fn up(&self, name: &Name, at_login: bool) -> Result<(), String> {
        launchctl(&["enable", &self.target(name)])?;
        match print(&self.target(name))? {
            Some(_) => launchctl(&["kickstart", &self.target(name)]).map(drop),
            None => self.bootstrap(name),
        }?;
        match at_login {
            true => Ok(()),
            false => launchctl(&["disable", &self.target(name)]).map(drop),
        }
    }

    fn bootstrap(&self, name: &Name) -> Result<(), String> {
        let plist = self.plist(name);
        launchctl(&["bootstrap", &self.domain, &plist.to_string_lossy()]).map(drop)
    }
}

impl Os for Launchd {
    /// Podman, by the program found; or why there is none.
    fn podman(&self) -> Result<Podman, String> {
        let podman = self.podman.as_deref().ok_or(NO_PODMAN)?;
        Ok(Podman::at(podman, &self.dir))
    }

    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let images = intent.values().any(|p| matches!(p.source, Source::Images { .. }));
        let containers = match images {
            true => self.containers(),
            false => Err("no program of images is asked for here, so Podman was not asked".into()),
        };
        let intel = intent.values().any(|p| match &p.source {
            Source::Images { images, .. } => needs_rosetta(images.card(), "macos", &self.agents.arch),
            Source::Native(_) => false,
        });
        // Give's reader of the machine's Rosetta, asked where it matters.
        let rosetta = match (intel, &containers) {
            (false, _) => Err("no program here runs an Intel build, so Rosetta was not asked".into()),
            (true, Err(why)) => Err(why.clone()),
            (true, Ok(_)) => match rosetta_off(&self.podman()?) {
                Ok(false) => Ok(()),
                Ok(true) => Err(NO_ROSETTA.into()),
                Err(e) => Err(e.to_string()),
            },
        };
        let disabled = launchctl(&["print-disabled", &self.domain])?;
        let mut programs = BTreeMap::new();
        for name in names {
            let file = read(&self.plist(name))?;
            let off = overridden(&disabled, &self.label(name)).any(|v| v == "disabled");
            let run = match (print(&self.target(name))?, &file) {
                (Some(shown), _) => Some(state(&shown)),
                (None, Some(_)) => Some(State::Stopped),
                (None, None) => None,
            };
            let unit = run.map_or(Unit::Unknown, |state| Unit::Known {
                unread: false,
                at_login: !off,
                state,
            });
            let image = image_here(self, intent, name, containers.is_ok())?;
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
                launchctl(&["disable", &self.target(name)]).map(drop)
            }
            // launchd reads a plist only when it is bootstrapped.
            Effect::Restart { name, at_login, .. } => self.out(name).and_then(|_| self.up(name, *at_login)),
            Effect::Remove { name, .. } => {
                self.out(name)?;
                gone(self.plist(name))
                    .map(drop)
                    .map_err(|e| format!("remove {}: {e}", self.label(name)))
            }
            Effect::Slice | Effect::Unslice | Effect::Reload => Ok(()),
            Effect::Pull { .. } | Effect::Snapshot { .. } | Effect::Restore { .. } => images(&self.podman()?, effect),
        }
    }

    // No `retire`: Keeper kept no program of images on a Mac, nor sealed an agent, so adopt.rs retires none here.

    /// Keeper's Mac stop renamed a plist `<label>.stopped`; here it's disabled first, then given its name back, so it
    /// stays stopped across a login.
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
                launchctl(&["disable", &self.target(name)])?;
                std::fs::rename(&parked, self.plist(name)).map_err(moved)
            }
        }
    }

    /// Give's agent ([`Mac`]'s `give`), booted out and waited for while Give copies each app it keeps (bootout returns
    /// early); then its file removed.
    fn retire_give(&self) -> Result<bool, String> {
        let label = &self.give;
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
        if print(&target)?.is_some() {
            launchctl(&["bootout", &target])?;
        }
        for looked in 1.. {
            if print(&target)?.is_none() {
                break;
            }
            if looked % 20 == 0 {
                tracing::info!(target: "keep", "Still waiting for Give's program from before to finish copying the apps it kept.");
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        gone(&plist)
            .map(|_| true)
            .map_err(|e| format!("remove {}: {e}", plist.display()))
    }

    /// Every socket on `port` held below the agent, as its caller reads them ([`Answers`]); for images, by gvproxy alone,
    /// the labelled container running.
    fn answers(&self, name: &Name, port: u16) -> Result<bool, String> {
        let shown = print(&self.target(name))?.unwrap_or_default();
        let pid = match state(&shown) {
            State::Running { invocation, .. } => invocation.0.split('/').next().map(str::to_owned),
            _ => None,
        };
        let Some(pid) = pid.and_then(|p| p.parse().ok()) else {
            tracing::debug!(target: "keep", name = name.as_str(), port, "keep: its agent runs no process, so nothing of its answers");
            return Ok(false);
        };
        let holds = (self.answers)(Job::Agent(pid), port)?;
        let owned = holds == Holds::Job;
        // Podman's machine forwards a container's port by gvproxy, which no agent starts: the one branch past the job.
        let forwarded =
            || Ok::<_, String>(holds == Holds::Forwarder && !running(&self.podman()?, name)?.trim().is_empty());
        let forwarded = !owned && forwarded()?;
        tracing::debug!(target: "keep", name = name.as_str(), port, pid, owned, forwarded, "keep: whether its agent alone answers on its port");
        Ok(owned || forwarded)
    }

    /// Its last exit code, as launchd says it, and the last of its output.
    fn ended(&self, name: &Name) -> (Option<String>, Option<String>) {
        // Words for a person told why a run was not kept: an unread print says nothing of its end.
        let shown = print(&self.target(name)).ok().flatten().unwrap_or_default();
        let ended = match state(&shown) {
            State::Failed(code) => Some(format!("its last {code}").replace("exit", "exit code was")),
            _ => None,
        };
        let log = PathBuf::from(&self.agents.logs).join(name.as_str()).join("program.log");
        let said = std::fs::read_to_string(log).ok().and_then(|t| tail(&t));
        (ended, said)
    }
}

/// The ports the running container labelled `name` publishes, as `podman inspect` gives them: a line each, as
/// `2456/udp 127.0.0.1:34567`.
pub fn ports(podman: &Podman, name: &Name) -> Result<String, String> {
    let ids = running(podman, name)?;
    let each =
        "{{range $to, $on := .NetworkSettings.Ports}}{{range $on}}{{$to}} {{.HostIP}}:{{.HostPort}}\n{{end}}{{end}}";
    let mut inspect = vec!["inspect", "--format", each];
    inspect.extend(ids.split_whitespace());
    match ids.trim().is_empty() {
        true => Ok(String::new()),
        false => podman.run(&inspect).map_err(|e| e.to_string()),
    }
}

/// The pid of Podman's machine's gvproxy, from the file Podman keeps beside its API socket: its own record, not a name.
pub fn forwarder(podman: &Podman) -> Result<u32, String> {
    let format = "{{.ConnectionInfo.PodmanSocket.Path}}";
    let api = podman.run(&["machine", "inspect", "--format", format]);
    let file = Path::new(&api.map_err(|e| e.to_string())?).with_file_name("gvproxy.pid");
    let pid = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let unread = |_| format!("{} names no process", file.display());
    pid.trim().parse().map_err(unread)
}

/// The ids of the running containers labelled `name`, as `podman ps` lists them: none where none runs.
fn running(podman: &Podman, name: &Name) -> Result<String, String> {
    let label = format!("label={}={}", super::render::LABEL, name.as_str());
    let running = ["ps", "--quiet", "-f", &label, "-f", "status=running"];
    podman.run(&running).map_err(|e| e.to_string())
}

/// What `launchctl print` says of a loaded agent: running, with its process
/// and run count, which name one run apart; or how its last run ended.
fn state(shown: &str) -> State {
    let prop = |key: &str| field(shown, &format!("{key} = ")).map(str::trim);
    match (prop("state"), prop("pid"), prop("last exit code")) {
        (Some("running"), Some(pid), _) => State::Running {
            invocation: Invocation(format!("{pid}/{}", prop("runs").unwrap_or("0"))),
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
