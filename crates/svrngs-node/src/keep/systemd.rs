// SPDX-License-Identifier: AGPL-3.0-or-later
//! Linux's executor: a program is a systemd user unit of its person's
//! manager, written where Keeper writes one (`svrngs-keeper-<name>.service`
//! in `~/.config/systemd/user`), or, for a program of images, a Quadlet
//! container beside its person's own (`~/.config/containers/systemd`),
//! which Podman's generator makes the same unit of. Read with `systemctl
//! --user show` and Podman's own answers; changed with `systemctl --user`,
//! by its one absolute path (never `PATH`, as job.rs), and Keeper's Podman.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use svrngs_keeper::podman::Podman;
use svrngs_keeper::runtime::{rootless, App};

use super::os::{read, tail, write_whole, Os};
use super::{Effect, Host, Intent, Invocation, Kind, Name, Observed, Seen, Source, State, Unit};

/// Give's own unit, in a release before svrngs kept Give's apps.
const GIVE: &str = "give.service";

/// `said`, a unit its manager no longer knows having nothing to stop.
fn loaded(said: Result<String, String>) -> Result<String, String> {
    said.or_else(
        |e| match e.contains("not loaded") || e.contains("does not exist") {
            true => Ok(String::new()),
            false => Err(e),
        },
    )
}

/// The slice every kept program runs in (Keeper's unit.rs `SLICE`).
const SLICE: &str = svrngs_keeper::unit::SLICE;

/// What `systemctl show` is asked of each unit, and of the slice.
const ASKED: &str = "Id,LoadState,ActiveState,Result,InvocationID,MemoryCurrent,NeedDaemonReload,UnitFileState,CPUWeight,ActiveEnterTimestamp,TasksCurrent";

pub struct Systemd {
    /// What reaches the person's own manager: their `HOME`, `PATH`,
    /// `XDG_RUNTIME_DIR` and bus, as their login gave this process, or a
    /// test's computer.
    env: Vec<(OsString, OsString)>,
    units: PathBuf,
    containers: PathBuf,
    podman: Podman,
}

impl Systemd {
    /// This process's person's manager, at the folders Keeper writes to
    /// (`$XDG_CONFIG_HOME`, else `~/.config`).
    pub fn here() -> Result<Systemd, String> {
        let home = std::env::var_os("HOME")
            .ok_or("no HOME, so no folder of this person's to keep units in")?;
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map_or_else(|| Path::new(&home).join(".config"), PathBuf::from);
        Ok(Systemd::at(&config, std::env::vars_os().collect()))
    }

    /// The manager `env` reaches, its person's files under `config`.
    pub fn at(config: &Path, env: Vec<(OsString, OsString)>) -> Systemd {
        let mut podman = Podman::local();
        for (key, value) in &env {
            podman = podman.with(&key.to_string_lossy(), value.clone());
        }
        Systemd {
            units: config.join("systemd/user"),
            containers: config.join("containers/systemd"),
            env,
            podman,
        }
    }

    /// The unit `name` runs as, Keeper's name for it.
    fn unit(name: &Name) -> String {
        svrngs_keeper::unit::unit_name(name)
    }

    /// Where `name`'s file of `kind` is.
    fn file(&self, name: &Name, kind: Kind) -> PathBuf {
        match kind {
            Kind::Container => self
                .containers
                .join(Systemd::unit(name).replace(".service", ".container")),
            Kind::Unit | Kind::Agent => self.units.join(Systemd::unit(name)),
        }
    }

    fn systemctl(&self, args: &[&str]) -> Result<String, String> {
        let out = std::process::Command::new("/usr/bin/systemctl")
            .arg("--user")
            .args(args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("systemctl --user {}: {e}", args.join(" ")))?;
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        tracing::debug!(target: "keep", ?args, code = out.status.code(), "keep: asked the user manager");
        match out.status.success() {
            true => Ok(said),
            false => Err(format!(
                "systemctl --user {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        }
    }

    fn app<'a>(&'a self, name: &Name, card: &'a super::Card) -> App<'a> {
        App::new(&self.podman, card, name.clone())
    }
}

impl Os for Systemd {
    fn podman(&self) -> Result<Podman, String> {
        Ok(self.podman.clone())
    }

    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let units: Vec<String> = names.iter().map(Systemd::unit).collect();
        let mut asked = vec!["show", "-p", ASKED, "--", SLICE];
        asked.extend(units.iter().map(String::as_str));
        let shown = shown(&self.systemctl(&asked)?);
        let images = intent
            .values()
            .any(|p| matches!(p.source, Source::Images { .. }));
        let containers = match images {
            true => rootless(&self.podman).map(drop).map_err(|e| e.to_string()),
            false => Err("no program of images is asked for here, so Podman was not asked".into()),
        };
        let slice = shown.get(SLICE);
        let host = Host::Systemd {
            weighted: slice.and_then(|s| s.get("CPUWeight")).map(String::as_str)
                == Some(svrngs_keeper::unit::SLICE_WEIGHT),
            // A slice stays active with nothing in it: what runs there is
            // its tasks, a pod's included; unknown, it is held occupied.
            occupied: slice
                .and_then(|s| s.get("TasksCurrent")?.parse::<u64>().ok())
                .is_none_or(|tasks| tasks > 0),
            slice: read(&self.units.join(SLICE))?,
            containers: containers.clone(),
            // Account-wide, so asked only where a program asks to come back
            // before login: Keeper's probe (`loginctl show-user`).
            lingers: match intent.values().any(|p| p.boot == super::Boot::AtBoot) {
                true => svrngs_keeper::systemd::SystemdUser::system().lingers().ok(),
                false => None,
            },
        };
        let mut programs = BTreeMap::new();
        for (name, unit) in names.iter().zip(&units) {
            let file = match read(&self.file(name, Kind::Unit))? {
                Some(text) => Some(text),
                None => read(&self.file(name, Kind::Container))?,
            };
            let image = match intent.get(name).map(|p| &p.source) {
                Some(Source::Images { images, .. }) if containers.is_ok() => {
                    let image = images.card().services[0].image.as_str();
                    Some(
                        self.podman
                            .answers(&["image", "exists", image])
                            .map_err(|e| e.to_string())?,
                    )
                }
                _ => None,
            };
            let seen = Seen {
                file,
                unit: known(shown.get(unit.as_str())),
                image,
            };
            tracing::debug!(target: "keep", name = name.as_str(), ?seen.unit, has_file = seen.file.is_some(), ?seen.image, "keep: observed");
            programs.insert(name.clone(), seen);
        }
        Ok(Observed { host, programs })
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        tracing::info!(target: "keep", ?effect, "keep: doing");
        let unit = |name: &Name| Systemd::unit(name);
        match effect {
            Effect::Slice => write_whole(&self.units.join(SLICE), super::render::SLICE),
            // Stopped, so its manager forgets it once the file is gone.
            Effect::Unslice => match (
                self.systemctl(&["stop", SLICE]),
                std::fs::remove_file(self.units.join(SLICE)),
            ) {
                (_, Err(e)) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("remove {SLICE}: {e}"))
                }
                (stopped, _) => stopped.map(drop),
            },
            Effect::Render {
                name, kind, text, ..
            } => write_whole(&self.file(name, *kind), text),
            Effect::Reload => self.systemctl(&["daemon-reload"]).map(drop),
            Effect::Start {
                name,
                kind,
                at_login,
                ..
            } => {
                // A failure of the manager's is cleared first, or a start
                // after its start limit is refused (Keeper's `start`).
                let _ = self.systemctl(&["reset-failed", &unit(name)]);
                match (kind, at_login) {
                    (Kind::Container, _) => self.systemctl(&["start", &unit(name)]),
                    (_, true) => self.systemctl(&["enable", "--now", &unit(name)]),
                    (_, false) => (self.systemctl(&["disable", &unit(name)]))
                        .and_then(|_| self.systemctl(&["start", &unit(name)])),
                }
                .map(drop)
            }
            Effect::Stop { name, kind } => match kind {
                Kind::Container => self.systemctl(&["stop", &unit(name)]),
                _ => self.systemctl(&["disable", "--now", &unit(name)]),
            }
            .map(drop),
            Effect::Restart { name, .. } => self.systemctl(&["restart", &unit(name)]).map(drop),
            Effect::Remove { name, kind } => {
                let stop = match kind {
                    Kind::Container => self.systemctl(&["stop", &unit(name)]),
                    _ => self.systemctl(&["disable", "--now", &unit(name)]),
                };
                loaded(stop)?;
                let _ = self.systemctl(&["reset-failed", &unit(name)]);
                match std::fs::remove_file(self.file(name, *kind)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        Err(format!("remove {}: {e}", unit(name)))
                    }
                    _ => Ok(()),
                }
            }
            Effect::Pull { image, .. } => self
                .podman
                .run(&["pull", image])
                .map(drop)
                .map_err(|e| e.to_string()),
            Effect::Snapshot { name, card, into } => self
                .app(name, card)
                .snapshot_at(&into.path, svrngs_keeper::runtime::stamp)
                .map(drop)
                .map_err(|e| e.to_string()),
            Effect::Restore { name, card, from } => self
                .app(name, card)
                .restore(&from.path)
                .map_err(|e| e.to_string()),
        }
    }

    /// Give's unit (`give.service`): the file `install.sh --give` wrote,
    /// or the link `systemctl --user enable give` made to Arch's, which
    /// its package's update took away. Its stop waits for Give's own
    /// (`TimeoutStopSec=infinity`), each app it keeps copied first.
    fn retire_give(&self) -> Result<bool, String> {
        let files = [
            self.units.join(GIVE),
            self.units.join("default.target.wants").join(GIVE),
        ];
        let here = files.iter().any(|f| f.symlink_metadata().is_ok());
        tracing::debug!(target: "keep", here, "keep: whether Give's own program from a release before is kept at login here");
        if !here {
            return Ok(false);
        }
        tracing::info!(target: "keep", "Stopping Give's program from before this release: it copies each app it keeps to the group first, then svrngs keeps them.");
        loaded(self.systemctl(&["stop", GIVE]))?;
        // Its file gone already (Arch's), `disable` can't read it: the link goes below.
        let disabled = self.systemctl(&["disable", GIVE]);
        let _ = self.systemctl(&["reset-failed", GIVE]);
        for file in files {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("remove {}: {e}", file.display()))
                }
                _ => {}
            }
        }
        tracing::debug!(target: "keep", ?disabled, "keep: Give's own program stopped, and taken off what runs at login");
        self.apply(&Effect::Reload).map(|()| true)
    }

    fn retire(&self, name: &Name) -> Result<(), String> {
        // Keeper's unit removed as this controller removes its own, which
        // stops the pod while Keeper's program is here; then the pod, where
        // that program is gone and its stop left it.
        let kind = Kind::Unit;
        self.apply(&Effect::Remove {
            name: name.clone(),
            kind,
        })?;
        let pod = (self.podman).run(&["pod", "rm", "--force", "--ignore", name.as_str()]);
        tracing::debug!(target: "keep", name = name.as_str(), ?pod, "keep: Keeper's unit retired, and its pod");
        pod.map_err(|e| format!("remove the pod {}: {e}", name.as_str()))?;
        self.apply(&Effect::Reload)
    }

    /// Keeper's witness (native_run.rs `install`): the unit active, and
    /// every socket listening on `port` in its cgroup, as the kernel says
    /// it to `ss`.
    fn answers(&self, name: &Name, port: u16) -> Result<bool, String> {
        let unit = Systemd::unit(name);
        let shown = self.systemctl(&["show", "-p", "ActiveState,ControlGroup", "--", &unit])?;
        let field = |key: &str| {
            shown
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        };
        let group = (field("ControlGroup").map(Path::new))
            .filter(|g| g.is_absolute() && *g != Path::new("/"));
        let listeners = listeners(port)?;
        let within = |cgroup: &Option<String>| {
            (cgroup.as_deref())
                .is_some_and(|at| group.is_some_and(|g| Path::new(at).starts_with(g)))
        };
        let owned = field("ActiveState") == Some("active")
            && !listeners.is_empty()
            && listeners.iter().all(within);
        tracing::debug!(target: "keep", name = name.as_str(), port, ?group, ?listeners, owned, "keep: whether its unit alone answers on its port");
        Ok(owned)
    }

    /// Its main process's end, from systemd, and the last five lines its
    /// journal holds.
    fn ended(&self, name: &Name) -> (Option<String>, Option<String>) {
        let unit = Systemd::unit(name);
        let shown = self.systemctl(&["show", "-p", "ExecMainCode,ExecMainStatus", "--", &unit]);
        let shown = shown.unwrap_or_default();
        let field = |key: &str| {
            shown
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        };
        let ended = match (field("ExecMainCode"), field("ExecMainStatus")) {
            (Some("1"), Some(status)) => Some(format!("it stopped with exit status {status}")),
            (Some("2" | "3"), Some(signal)) => Some(format!("it was stopped by signal {signal}")),
            _ => None,
        };
        let journal = std::process::Command::new("/usr/bin/journalctl")
            .args([
                "--user",
                "--unit",
                &unit,
                "--lines",
                "5",
                "--output",
                "cat",
                "--no-pager",
            ])
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(std::process::Stdio::null())
            .output();
        let said = (journal.ok().filter(|out| out.status.success()))
            .and_then(|out| tail(&String::from_utf8_lossy(&out.stdout)));
        tracing::debug!(target: "keep", name = name.as_str(), ?ended, said = said.is_some(), "keep: how its last run ended");
        (ended, said)
    }
}

/// The cgroup of each socket listening on `port`, as `ss` says it.
#[cfg(target_os = "linux")]
fn listeners(port: u16) -> Result<Vec<Option<String>>, String> {
    let listening = svrngs_keeper::host::ss(port)?;
    Ok(listening.into_iter().map(|l| l.cgroup).collect())
}
#[cfg(not(target_os = "linux"))]
fn listeners(_: u16) -> Result<Vec<Option<String>>, String> {
    Err("which cgroup a socket is in is read only on Linux".into())
}

/// `systemctl show`'s blocks, each unit's properties by its `Id`.
fn shown(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    text.split("\n\n")
        .map(|block| {
            block
                .lines()
                .filter_map(|l| l.split_once('='))
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect::<BTreeMap<_, _>>()
        })
        .filter_map(|props| Some((props.get("Id")?.clone(), props)))
        .collect()
}

/// What the manager knows of a unit, from its properties.
fn known(props: Option<&BTreeMap<String, String>>) -> Unit {
    let Some(props) = props else {
        return Unit::Unknown;
    };
    let field = |key: &str| props.get(key).map(String::as_str).unwrap_or_default();
    if field("LoadState") == "not-found" || field("LoadState").is_empty() {
        return Unit::Unknown;
    }
    let state = match field("ActiveState") {
        "active" | "reloading" => match field("InvocationID") {
            "" => State::Starting,
            id => State::Running {
                invocation: Invocation(id.into()),
                memory: field("MemoryCurrent").parse().ok(),
                // `Sun 2026-11-22 09:14:03 PST`: its time, to the minute.
                since: (field("ActiveEnterTimestamp").split_whitespace().nth(2))
                    .and_then(|t| t.get(..5))
                    .map(str::to_string),
            },
        },
        "activating" | "deactivating" => State::Starting,
        "failed" => State::Failed(field("Result").into()),
        _ => State::Stopped,
    };
    Unit::Known {
        unread: field("NeedDaemonReload") == "yes",
        // A Quadlet unit is `generated`: its file, not `enable`, says when.
        at_login: field("UnitFileState") == "enabled",
        state,
    }
}

#[cfg(test)]
#[path = "systemd/tests.rs"]
mod tests;
