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
use svrngs_keeper::runtime::App;

use super::os::{read, write_whole, Os};
use super::{Effect, Host, Intent, Invocation, Kind, Name, Observed, Seen, Source, State, Unit};

/// The slice every kept program runs in (Keeper's unit.rs `SLICE`).
const SLICE: &str = svrngs_keeper::unit::SLICE;

/// What `systemctl show` is asked of each unit, and of the slice.
const ASKED: &str = "Id,LoadState,ActiveState,Result,InvocationID,MemoryCurrent,NeedDaemonReload,UnitFileState,CPUWeight";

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
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let units: Vec<String> = names.iter().map(Systemd::unit).collect();
        let mut asked = vec!["show", "-p", ASKED, "--", SLICE];
        asked.extend(units.iter().map(String::as_str));
        let shown = shown(&self.systemctl(&asked)?);
        let images = intent
            .values()
            .any(|p| matches!(p.source, Source::Images { .. }));
        let containers = match images {
            true => rootless(&self.podman),
            false => Err("no program of images is asked for here, so Podman was not asked".into()),
        };
        let slice = shown.get(SLICE);
        let host = Host::Systemd {
            weighted: slice.and_then(|s| s.get("CPUWeight")).map(String::as_str) == Some("1"),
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
            Effect::Render {
                name, kind, text, ..
            } => write_whole(&self.file(name, *kind), text),
            Effect::Reload => self.systemctl(&["daemon-reload"]).map(drop),
            Effect::Start { name, kind, .. } => {
                // A failure of the manager's is cleared first, or a start
                // after its start limit is refused (Keeper's `start`).
                let _ = self.systemctl(&["reset-failed", &unit(name)]);
                match kind {
                    Kind::Container => self.systemctl(&["start", &unit(name)]),
                    _ => self.systemctl(&["enable", "--now", &unit(name)]),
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
                // A unit its manager no longer knows has nothing to stop.
                stop.or_else(|e| {
                    if e.contains("not loaded") || e.contains("does not exist") {
                        Ok(String::new())
                    } else {
                        Err(e)
                    }
                })?;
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
                .snapshot(&into.path)
                .map(drop)
                .map_err(|e| e.to_string()),
            Effect::Restore { name, card, from } => self
                .app(name, card)
                .restore(&from.path)
                .map_err(|e| e.to_string()),
        }
    }
}

/// Whether this account's Podman is rootless, as Podman says it: a program
/// of images runs only so (Keeper's `RunError::Rootful`).
fn rootless(podman: &Podman) -> Result<(), String> {
    let said = podman
        .run(&["info", "--format", "{{.Host.Security.Rootless}}"])
        .map_err(|e| e.to_string())?;
    match said.trim() {
        "true" => Ok(()),
        other => Err(format!("Podman here is not rootless ({other}), and svrngs keeps containers only in rootless Podman")),
    }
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
