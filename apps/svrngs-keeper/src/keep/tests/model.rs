// SPDX-License-Identifier: AGPL-3.0-or-later
//! A service manager, modeled, and the programs the plan's laws are asked of; feature `model` lends it to svrngs-node.

use std::collections::BTreeMap;

use super::*;

const IMAGE: &str = "docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776";

pub fn name(n: &str) -> Name {
    Name::new(n).unwrap()
}

pub fn native_card(command: &str) -> Card {
    Card::parse(&format!(
        "x-svrngs:\n  title: a\n  about: Run with svrngs\n  door: {{ port: 8080, protocol: http }}\n  state: []\n  native: {{ command: [{command}], folder: /srv }}\n"
    ))
    .unwrap()
}

pub fn images_card() -> Card {
    Card::parse(&format!(
        "services:\n  web:\n    image: {IMAGE}\n    ports: [80:80/tcp]\nx-svrngs:\n  title: a\n  about: A page\n  door: {{ port: 80, protocol: http }}\n  state: []\n"
    ))
    .unwrap()
}

pub fn native(want: Want) -> Program {
    Program {
        source: Source::Native(Native::of(native_card("/usr/bin/python3, standin.py")).unwrap()),
        rules: Rules::default(),
        boot: Boot::AtLogin,
        want,
        origin: Origin("a test".into()),
    }
}

pub fn images(want: Want) -> Program {
    let images = Images::of(images_card(), 9000, false).unwrap();
    Program {
        source: Source::Images {
            images,
            from: None,
            when_stopped: None,
        },
        ..native(want)
    }
}

pub const RUN: Want = Want::Running { starts: 1 };

/// One program as a model manager holds it.
#[derive(Debug, Clone, Default)]
pub struct Held {
    pub file: Option<String>,
    /// The text the manager last read of it.
    pub read: Option<String>,
    pub enabled: bool,
    pub run: Option<u32>,
    pub failed: bool,
    pub image: bool,
}

/// A service manager, modeled: what each effect does to it, and what an
/// observation of it says. Programs it is told `crash` fail on each start.
#[derive(Debug, Clone)]
pub struct Model {
    pub mac: bool,
    /// A Mac's Podman machine: running, or why not; its processor; and
    /// whether the machine runs an Intel build, or why not.
    pub machine: Result<(), String>,
    pub arch: &'static str,
    pub rosetta: Result<(), String>,
    pub slice: Option<String>,
    pub slice_read: bool,
    pub programs: BTreeMap<Name, Held>,
    pub crash: bool,
    pub runs: u32,
    pub done: Vec<Effect>,
}

impl Model {
    pub fn systemd() -> Model {
        Model {
            mac: false,
            machine: Ok(()),
            arch: "aarch64",
            rosetta: Ok(()),
            slice: None,
            slice_read: false,
            programs: BTreeMap::new(),
            crash: false,
            runs: 0,
            done: Vec::new(),
        }
    }

    pub fn mac() -> Model {
        Model {
            mac: true,
            ..Model::systemd()
        }
    }

    pub fn observe(&self, intent: &Intent, applied: &BTreeMap<Name, Applied>) -> Observed {
        let host = match self.mac {
            true => Host::Launchd(Agents {
                home: "/Users/a".into(),
                path: "/usr/bin:/bin".into(),
                labels: "test.".into(),
                logs: "/Users/a/logs".into(),
                podman: (self.machine.clone()).map(|()| "/opt/podman/bin/podman".into()),
                arch: self.arch.into(),
                rosetta: self.rosetta.clone(),
            }),
            false => Host::Systemd {
                containers: Ok(()),
                slice: self.slice.clone(),
                weighted: self.slice_read,
                occupied: self.programs.values().any(|held| held.run.is_some()),
                lingers: Some(false),
            },
        };
        let programs = intent
            .keys()
            .chain(applied.keys())
            .map(|n| {
                let held = self.programs.get(n).cloned().unwrap_or_default();
                let unit = match (&held.read, &held.file) {
                    (None, None) => Unit::Unknown,
                    _ => Unit::Known {
                        unread: !self.mac && held.read != held.file,
                        at_login: held.enabled,
                        state: match (held.run, held.failed) {
                            (Some(run), _) => State::Running {
                                invocation: Invocation(run.to_string()),
                                memory: Some(0),
                                since: None,
                            },
                            (None, true) => State::Failed("exit-code".into()),
                            (None, false) => State::Stopped,
                        },
                    },
                };
                let image = intent
                    .get(n)
                    .and_then(|p| matches!(p.source, Source::Images { .. }).then_some(held.image));
                (
                    n.clone(),
                    Seen {
                        file: held.file.clone(),
                        unit,
                        image,
                    },
                )
            })
            .collect();
        Observed { host, programs }
    }

    pub fn apply(&mut self, effect: &Effect) {
        self.done.push(effect.clone());
        let mac = self.mac;
        let runs = &mut self.runs;
        let crash = self.crash;
        let mut start = |held: &mut Held| {
            *runs += 1;
            held.run = (!crash).then_some(*runs);
            held.failed = crash;
            if mac {
                held.read = held.file.clone();
            }
        };
        match effect {
            Effect::Slice => self.slice = Some(render::SLICE.into()),
            Effect::Unslice => (self.slice, self.slice_read) = (None, false),
            Effect::Reload => {
                self.slice_read = self.slice.as_deref() == Some(render::SLICE);
                for held in self.programs.values_mut() {
                    held.read = held.file.clone();
                }
            }
            Effect::Render { name, text, .. } => {
                self.programs.entry(name.clone()).or_default().file = Some(text.clone())
            }
            Effect::Start {
                name, kind, at_login, ..
            }
            | Effect::Restart {
                name, kind, at_login, ..
            } => {
                let held = self.programs.entry(name.clone()).or_default();
                held.enabled = *kind != Kind::Container && *at_login;
                start(held);
            }
            Effect::Stop { name, .. } => {
                let held = self.programs.entry(name.clone()).or_default();
                (held.run, held.enabled) = (None, false);
            }
            Effect::Remove { name, .. } => {
                self.programs.remove(name);
            }
            Effect::Pull { name, .. } => self.programs.entry(name.clone()).or_default().image = true,
            Effect::Snapshot { .. } | Effect::Restore { .. } => {}
        }
    }

    /// The computer down and its person logged in again: what runs is what its manager starts at login, an enabled unit
    /// or agent, or a wanted container.
    pub fn logs_in(&mut self) {
        for held in self.programs.values_mut() {
            held.run = None;
            // A unit's [Install] is read by `enable`; a container's by the
            // generator, at every login.
            let generated = |f: &str| f.contains("[Container]") && f.contains("WantedBy=default.target");
            let wanted = held.file.as_deref().is_some_and(generated);
            if held.enabled || wanted {
                self.runs += 1;
                held.run = Some(self.runs);
            }
        }
    }

    /// Plans and does until nothing is left, at most `rounds` times; the
    /// rounds it took, and the record.
    pub fn settle(&mut self, intent: &Intent, applied: &mut BTreeMap<Name, Applied>, rounds: usize) -> usize {
        for round in 0..rounds {
            let effects = plan(intent, &self.observe(intent, applied), applied);
            if effects.is_empty() {
                return round;
            }
            for effect in &effects {
                if let Some(n) = effect.name() {
                    assert!(
                        intent.contains_key(n) || applied.contains_key(n),
                        "{effect:?}: a program this controller does not name"
                    );
                }
                self.apply(effect);
                if let Some(n) = effect.name() {
                    match record(applied.get(n), effect) {
                        Record::Same => {}
                        Record::Now(a) => drop(applied.insert(n.clone(), a)),
                        Record::Gone => drop(applied.remove(n)),
                    }
                }
            }
        }
        panic!(
            "not settled in {rounds} rounds: {:?}",
            plan(intent, &self.observe(intent, applied), applied)
        );
    }
}

pub fn starts(done: &[Effect]) -> usize {
    done.iter()
        .filter(|e| matches!(e, Effect::Start { .. } | Effect::Restart { .. }))
        .count()
}
