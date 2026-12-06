// SPDX-License-Identifier: AGPL-3.0-or-later
//! The plan's laws, over a model of a service manager: a table of cases,
//! and every combination of what a person asked, what the OS holds and what
//! was applied, each settled by planning and doing until nothing is left.

use std::collections::BTreeMap;

use svrngs_keeper::rules::{Cores, First};

use super::*;

const IMAGE: &str = "docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776";

pub(super) fn name(n: &str) -> Name {
    Name::new(n).unwrap()
}

pub(super) fn native_card(command: &str) -> Card {
    Card::parse(&format!(
        "x-svrngs:\n  title: a\n  about: Run with svrngs\n  door: {{ port: 8080, protocol: http }}\n  state: []\n  native: {{ command: [{command}], folder: /srv }}\n"
    ))
    .unwrap()
}

pub(super) fn images_card() -> Card {
    Card::parse(&format!(
        "services:\n  web:\n    image: {IMAGE}\n    ports: [80:80/tcp]\nx-svrngs:\n  title: a\n  about: A page\n  door: {{ port: 80, protocol: http }}\n  state: []\n"
    ))
    .unwrap()
}

pub(super) fn native(want: Want) -> Program {
    Program {
        source: Source::Native(Native::of(native_card("/usr/bin/python3, standin.py")).unwrap()),
        rules: Rules::default(),
        boot: Boot::AtLogin,
        want,
        origin: Origin("a test".into()),
    }
}

pub(super) fn images(want: Want) -> Program {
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

pub(super) const RUN: Want = Want::Running { starts: 1 };

/// One program as a model manager holds it.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    pub(super) file: Option<String>,
    /// The text the manager last read of it.
    pub(super) read: Option<String>,
    pub(super) enabled: bool,
    pub(super) run: Option<u32>,
    pub(super) failed: bool,
    pub(super) image: bool,
}

/// A service manager, modeled: what each effect does to it, and what an
/// observation of it says. Programs it is told `crash` fail on each start.
#[derive(Debug, Clone)]
pub(super) struct Model {
    mac: bool,
    /// A Mac's Podman machine: running, or why not; its processor; and
    /// whether the machine runs an Intel build, or why not.
    machine: Result<(), String>,
    arch: &'static str,
    rosetta: Result<(), String>,
    pub(super) slice: Option<String>,
    pub(super) slice_read: bool,
    pub(super) programs: BTreeMap<Name, Held>,
    crash: bool,
    runs: u32,
    pub(super) done: Vec<Effect>,
}

impl Model {
    pub(super) fn systemd() -> Model {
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

    fn mac() -> Model {
        Model {
            mac: true,
            ..Model::systemd()
        }
    }

    pub(super) fn observe(&self, intent: &Intent, applied: &BTreeMap<Name, Applied>) -> Observed {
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

    pub(super) fn apply(&mut self, effect: &Effect) {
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
                name,
                kind,
                at_login,
                ..
            }
            | Effect::Restart {
                name,
                kind,
                at_login,
                ..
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
            Effect::Pull { name, .. } => {
                self.programs.entry(name.clone()).or_default().image = true
            }
            Effect::Snapshot { .. } | Effect::Restore { .. } => {}
        }
    }

    /// The computer down and its person logged in again: what runs is what
    /// its manager starts at login, an enabled unit or agent, or a
    /// container its generator wants by its `[Install]`.
    fn logs_in(&mut self) {
        for held in self.programs.values_mut() {
            held.run = None;
            // A unit's [Install] is read by `enable`; a container's by the
            // generator, at every login.
            let generated =
                |f: &str| f.contains("[Container]") && f.contains("WantedBy=default.target");
            let wanted = held.file.as_deref().is_some_and(generated);
            if held.enabled || wanted {
                self.runs += 1;
                held.run = Some(self.runs);
            }
        }
    }

    /// Plans and does until nothing is left, at most `rounds` times; the
    /// rounds it took, and the record.
    pub(super) fn settle(
        &mut self,
        intent: &Intent,
        applied: &mut BTreeMap<Name, Applied>,
        rounds: usize,
    ) -> usize {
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

fn one(n: &str, program: Program) -> Intent {
    BTreeMap::from([(name(n), program)])
}

pub(super) fn starts(done: &[Effect]) -> usize {
    done.iter()
        .filter(|e| matches!(e, Effect::Start { .. } | Effect::Restart { .. }))
        .count()
}

#[test]
fn a_program_asked_for_is_written_read_and_started_once() {
    let mut os = Model::systemd();
    let mut applied = BTreeMap::new();
    let intent = one("a", native(RUN));
    let first = plan(&intent, &os.observe(&intent, &applied), &applied);
    assert!(
        matches!(
            &first[..],
            [
                Effect::Slice,
                Effect::Render {
                    kind: Kind::Unit,
                    stale: None,
                    ..
                },
                Effect::Reload
            ]
        ),
        "the slice first, nothing started before it weighs: {first:?}"
    );
    assert_eq!(os.settle(&intent, &mut applied, 4), 2);
    assert_eq!(starts(&os.done), 1, "{:?}", os.done);
    assert!(os.programs[&name("a")].run.is_some() && os.programs[&name("a")].enabled);
    assert_eq!(
        status(&intent, &os.observe(&intent, &applied), &applied)[&name("a")],
        Status::Running
    );
}

#[test]
fn a_person_s_stop_is_kept_and_never_undone() {
    let mut os = Model::systemd();
    let mut applied = BTreeMap::new();
    os.settle(&one("a", native(RUN)), &mut applied, 4);
    let stopped = one("a", native(Want::Stopped));
    os.done.clear();
    os.settle(&stopped, &mut applied, 4);
    assert!(
        matches!(&os.done[..], [Effect::Stop { .. }]),
        "{:?}",
        os.done
    );
    assert!(os.programs[&name("a")].run.is_none() && !os.programs[&name("a")].enabled);
    // However often it is planned again, and whatever the record says of
    // its starts, nothing here starts it.
    for started in [0, 1, 9] {
        applied.get_mut(&name("a")).unwrap().started = started;
        assert_eq!(
            plan(&stopped, &os.observe(&stopped, &applied), &applied),
            []
        );
    }
    assert_eq!(
        status(&stopped, &os.observe(&stopped, &applied), &applied)[&name("a")],
        Status::Stopped
    );
}

#[test]
fn a_crash_loop_is_said_and_not_restarted_until_its_person_starts_it() {
    let mut os = Model {
        crash: true,
        ..Model::systemd()
    };
    let mut applied = BTreeMap::new();
    let intent = one("a", native(RUN));
    os.settle(&intent, &mut applied, 4);
    assert_eq!(
        starts(&os.done),
        1,
        "started once, for its person's one start: {:?}",
        os.done
    );
    let seen = os.observe(&intent, &applied);
    assert_eq!(
        status(&intent, &seen, &applied)[&name("a")],
        Status::Ended(Some("exit-code".into()))
    );
    assert_eq!(plan(&intent, &seen, &applied), []);
    let again = one("a", native(Want::Running { starts: 2 }));
    assert!(matches!(
        &plan(&again, &seen, &applied)[..],
        [Effect::Start { starts: 2, .. }]
    ));
}

#[test]
fn a_file_another_hand_wrote_or_changed_is_left_as_it_is() {
    let intent = one("a", native(RUN));
    let mut os = Model::systemd();
    os.slice = Some(render::SLICE.into());
    os.slice_read = true;
    os.programs.insert(
        name("a"),
        Held {
            file: Some("[Service]\nExecStart=/bin/theirs\n".into()),
            ..Held::default()
        },
    );
    let none = BTreeMap::new();
    assert_eq!(plan(&intent, &os.observe(&intent, &none), &none), []);
    assert_eq!(
        status(&intent, &os.observe(&intent, &none), &none)[&name("a")],
        Status::Waits(Waits::NotOurs)
    );
    // Written here once, then changed by another hand: not written again,
    // and not removed when no one wants it; the slice, with nothing kept
    // and nothing in it, goes.
    let ours = BTreeMap::from([(
        name("a"),
        Applied {
            text: hash("what was written"),
            ..Applied::default()
        },
    )]);
    assert_eq!(plan(&intent, &os.observe(&intent, &ours), &ours), []);
    assert_eq!(
        status(&intent, &os.observe(&intent, &ours), &ours)[&name("a")],
        Status::Waits(Waits::Edited)
    );
    assert_eq!(
        plan(&Intent::new(), &os.observe(&Intent::new(), &ours), &ours),
        [Effect::Unslice, Effect::Reload]
    );
}

#[test]
fn a_unit_keeper_wrote_is_taken_on_as_it_runs() {
    let intent = one("a", native(RUN));
    let host = Model::systemd().observe(&intent, &BTreeMap::new()).host;
    let keepers = render::text(&name("a"), &intent[&name("a")], &host);
    let mut os = Model::systemd();
    (os.slice, os.slice_read) = (Some(render::SLICE.into()), true);
    let held = Held {
        file: Some(keepers.clone()),
        read: Some(keepers),
        enabled: true,
        run: Some(7),
        ..Held::default()
    };
    os.programs.insert(name("a"), held);
    let mut applied = BTreeMap::new();
    os.settle(&intent, &mut applied, 3);
    assert_eq!(
        starts(&os.done),
        0,
        "nothing started, stopped or restarted: {:?}",
        os.done
    );
    assert_eq!(os.programs[&name("a")].run, Some(7));
    assert!(
        applied.contains_key(&name("a")),
        "and recorded as this controller's"
    );
}

#[test]
fn most_cores_reach_a_running_unit_by_a_reload_and_a_new_command_by_a_restart() {
    let mut os = Model::systemd();
    let mut applied = BTreeMap::new();
    os.settle(&one("a", native(RUN)), &mut applied, 4);
    let run = os.programs[&name("a")].run;
    let mut ruled = native(RUN);
    ruled.rules.cores = Some(Cores::parse("1.5").unwrap());
    let ruled = one("a", ruled);
    let effects = plan(&ruled, &os.observe(&ruled, &applied), &applied);
    assert!(
        matches!(
            &effects[..],
            [Effect::Render { stale: None, .. }, Effect::Reload]
        ),
        "{effects:?}"
    );
    os.settle(&ruled, &mut applied, 3);
    assert_eq!(os.programs[&name("a")].run, run, "the same run");

    let mut other = native(RUN);
    other.source = Source::Native(Native::of(native_card("/usr/bin/python3, other.py")).unwrap());
    let other = one("a", other);
    let effects = plan(&other, &os.observe(&other, &applied), &applied);
    assert!(
        matches!(
            &effects[..],
            [
                Effect::Render { stale: Some(_), .. },
                Effect::Reload,
                Effect::Restart { .. }
            ]
        ),
        "{effects:?}"
    );
    // Interrupted after the write: the record says the live run is stale,
    // so the next round finishes the restart.
    let mut cut = os.clone();
    let mut record_only = applied.clone();
    for effect in &effects[..2] {
        cut.apply(effect);
        if let Record::Now(a) = record(record_only.get(&name("a")), effect) {
            record_only.insert(name("a"), a);
        }
    }
    let next = plan(&other, &cut.observe(&other, &record_only), &record_only);
    assert!(matches!(&next[..], [Effect::Restart { .. }]), "{next:?}");
    cut.settle(&other, &mut record_only, 3);
    assert_ne!(cut.programs[&name("a")].run, run);
}

#[test]
fn a_program_no_one_wants_is_removed_with_its_record() {
    let mut os = Model::systemd();
    let mut applied = BTreeMap::new();
    os.settle(&one("a", native(RUN)), &mut applied, 4);
    os.settle(&Intent::new(), &mut applied, 3);
    assert!(
        applied.is_empty() && os.programs.is_empty(),
        "{applied:?} {:?}",
        os.programs
    );
}

/// The slice is the controller's: its file goes with the last program
/// kept here and the last thing running in it, a program being removed or
/// a pod Give made in it; while any program is kept, first or not, it
/// stays; a Mac has none. Planted, each watched failing: the rule asking
/// no empty intent (the slice went under a program not first); asking
/// nothing of what runs (it went while a program still ran in it).
#[test]
fn the_slice_goes_with_the_last_program_and_the_last_thing_in_it() {
    let mut os = Model::systemd();
    (os.slice, os.slice_read) = (Some(render::SLICE.into()), true);
    let none = BTreeMap::new();
    let observed = os.observe(&Intent::new(), &none);
    assert_eq!(
        plan(&Intent::new(), &observed, &none),
        [Effect::Unslice, Effect::Reload]
    );

    let not_first = Program {
        rules: Rules {
            first: First::Off,
            ..Rules::default()
        },
        ..native(RUN)
    };
    let intent = one("a", not_first);
    let mut applied = BTreeMap::new();
    os.settle(&intent, &mut applied, 3);
    assert!(os.slice.is_some(), "kept while a program is: {:?}", os.done);

    // Its person removes it: stopped and removed first, then the slice.
    os.done.clear();
    os.settle(&Intent::new(), &mut applied, 3);
    let at = |e: fn(&Effect) -> bool| os.done.iter().position(e);
    let (removed, unsliced) = (
        at(|e| matches!(e, Effect::Remove { .. })),
        at(|e| matches!(e, Effect::Unslice)),
    );
    assert!(removed.is_some() && removed < unsliced, "{:?}", os.done);
    assert_eq!(os.slice, None);

    let mut mac = Model::mac();
    mac.slice = Some(render::SLICE.into());
    let observed = mac.observe(&Intent::new(), &none);
    assert_eq!(plan(&Intent::new(), &observed, &none), []);
}

#[test]
fn a_person_s_own_work_comes_first_in_every_file_written() {
    let host = Model::systemd()
        .observe(&Intent::new(), &BTreeMap::new())
        .host;
    for program in [native(RUN), images(RUN), images(Want::Stopped)] {
        let text = render::text(&name("a"), &program, &host);
        for line in [
            "Slice=kept.slice",
            "OOMScoreAdjust=1000",
            "OOMPolicy=kill",
            "Nice=10",
        ] {
            assert!(text.lines().any(|l| l == line), "{line} in\n{text}");
        }
    }
    let mut off = native(RUN);
    off.rules.first = First::Off;
    assert!(!render::text(&name("a"), &off, &host).contains("Slice="));
}

#[test]
fn a_container_starts_at_login_only_while_its_person_wants_it() {
    let host = Model::systemd()
        .observe(&Intent::new(), &BTreeMap::new())
        .host;
    assert!(render::text(&name("a"), &images(RUN), &host)
        .contains("\n[Install]\nWantedBy=default.target\n"));
    assert!(!render::text(&name("a"), &images(Want::Stopped), &host).contains("[Install]"));
    let mut os = Model::systemd();
    let mut applied = BTreeMap::new();
    os.settle(&one("a", images(RUN)), &mut applied, 4);
    assert!(
        os.done.iter().any(|e| matches!(e, Effect::Pull { .. })),
        "its image fetched first: {:?}",
        os.done
    );
    os.done.clear();
    os.settle(&one("a", images(Want::Stopped)), &mut applied, 4);
    assert!(
        matches!(
            &os.done[..],
            [
                Effect::Render { .. },
                Effect::Reload,
                Effect::Stop {
                    kind: Kind::Container,
                    ..
                }
            ]
        ),
        "{:?}",
        os.done
    );
}

/// A program its layer starts (custody's, Boot::WhenAsked) runs after a
/// power cut only once asked again, under either manager, while one its
/// person keeps comes back at login; and it settles, its manager's word
/// that it doesn't start at login taken as written. Planted, watched
/// failing: `[Install]` written whatever the boot (a container came back
/// at login), and the at-login branch back to `!at_login` (a Mac's agent
/// started again every round).
#[test]
fn a_program_its_layer_starts_comes_back_only_when_asked() {
    let asked = |p: Program| Program {
        boot: Boot::WhenAsked,
        ..p
    };
    let host = Model::systemd()
        .observe(&Intent::new(), &BTreeMap::new())
        .host;
    assert!(!render::text(&name("a"), &asked(images(RUN)), &host).contains("[Install]"));
    for (mut os, program) in [
        (Model::systemd(), images(RUN)),
        (Model::systemd(), native(RUN)),
        (Model::mac(), images(RUN)),
        (Model::mac(), native(RUN)),
    ] {
        let intent = BTreeMap::from([(name("a"), asked(program.clone())), (name("b"), program)]);
        let mut applied = BTreeMap::new();
        os.settle(&intent, &mut applied, 4);
        let starts = (os.done.iter()).filter(|e| matches!(e, Effect::Start { .. }));
        assert_eq!(starts.count(), 2, "{:?}", os.done);
        os.logs_in();
        os.done.clear();
        os.settle(&intent, &mut applied, 4);
        let observed = os.observe(&intent, &applied);
        let is = status(&intent, &observed, &applied);
        assert_eq!(is[&name("a")], Status::Ended(None), "{:?}", os.done);
        assert_eq!(is[&name("b")], Status::Running, "{:?}", os.done);
        // Its layer asks again: a start more.
        let mut again = intent.clone();
        again.get_mut(&name("a")).unwrap().want = Want::Running { starts: 2 };
        os.settle(&again, &mut applied, 4);
        let observed = os.observe(&again, &applied);
        assert_eq!(
            status(&again, &observed, &applied)[&name("a")],
            Status::Running
        );
    }
}

#[test]
fn a_card_that_cannot_run_here_is_refused_in_words() {
    let two = images_card().text.replace("x-svrngs:", "  db:\n    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776\nx-svrngs:");
    let two = Card::parse(&two).unwrap();
    assert!(matches!(
        Images::of(two, 9000, true),
        Err(Refused::NotOneService(_))
    ));
    assert!(matches!(
        Native::of(images_card()),
        Err(Refused::NotNative(_))
    ));
}

/// A program of images on a Mac is an agent running `podman run`, its
/// container in Podman's machine: written, its image fetched, started, and
/// stopped as a native agent is. With no machine running it waits, said
/// why, and nothing is done. Planted, watched failing: a Mac refusing
/// images as before (it waited, ImagesOnMac); asking nothing of the
/// machine (it planned a start with the machine stopped).
#[test]
fn a_program_of_images_on_a_mac_runs_in_podman_s_machine() {
    let mut mac = Model::mac();
    let intent = one("a", images(RUN));
    let mut applied = BTreeMap::new();
    mac.settle(&intent, &mut applied, 3);
    let starts = |done: &[Effect]| {
        let kinds = done.iter().filter_map(|e| match e {
            Effect::Render { kind, .. } | Effect::Start { kind, .. } => Some(*kind),
            _ => None,
        });
        kinds.collect::<Vec<_>>()
    };
    assert_eq!(
        starts(&mac.done),
        [Kind::Agent, Kind::Agent],
        "{:?}",
        mac.done
    );
    assert!(mac.done.iter().any(|e| matches!(e, Effect::Pull { .. })));
    let observed = mac.observe(&intent, &applied);
    assert_eq!(
        status(&intent, &observed, &applied)[&name("a")],
        Status::Running
    );

    mac.done.clear();
    mac.settle(&one("a", images(Want::Stopped)), &mut applied, 3);
    assert!(
        matches!(
            mac.done[..],
            [
                Effect::Stop {
                    kind: Kind::Agent,
                    ..
                },
                ..
            ]
        ),
        "{:?}",
        mac.done
    );

    let stopped = "Podman's machine m is stopped";
    let mut mac = Model::mac();
    mac.machine = Err(stopped.into());
    let none = BTreeMap::new();
    let observed = mac.observe(&intent, &none);
    assert_eq!(plan(&intent, &observed, &none), []);
    assert_eq!(
        status(&intent, &observed, &none)[&name("a")],
        Status::Waits(Waits::NoContainers(stopped.into()))
    );
}

/// An image's Intel build runs on a Mac with Apple silicon only where
/// Podman's machine has Rosetta on (Give's machine.rs `ensure`): otherwise
/// it waits, said why; one built for the Mac's own processor, or any on an
/// Intel Mac, asks nothing of Rosetta. Planted, watched failing: the
/// machine's Rosetta not asked (an Intel build was started with it off).
#[test]
fn an_intel_build_on_apple_silicon_waits_for_rosetta() {
    let intel = |want| {
        let card = images_card()
            .text
            .replace("    ports:", "    platform: linux/amd64\n    ports:");
        let images = Images::of(Card::parse(&card).unwrap(), 9000, false).unwrap();
        Program {
            source: Source::Images {
                images,
                from: None,
                when_stopped: None,
            },
            ..native(want)
        }
    };
    let off = "Podman's machine has Rosetta off";
    let mut mac = Model::mac();
    mac.rosetta = Err(off.into());
    let none = BTreeMap::new();
    let asked = one("a", intel(RUN));
    let observed = mac.observe(&asked, &none);
    assert_eq!(plan(&asked, &observed, &none), []);
    assert_eq!(
        status(&asked, &observed, &none)[&name("a")],
        Status::Waits(Waits::NoContainers(off.into()))
    );
    let own = one("a", images(RUN));
    assert_ne!(plan(&own, &mac.observe(&own, &none), &none), []);
    mac.arch = "x86_64";
    assert_ne!(plan(&asked, &mac.observe(&asked, &none), &none), []);
}

/// What `podman machine list` says, as whether a program of images can
/// run: the default machine, else the first, running; or why not, with
/// the fix. Planted, watched failing: the first machine read in place of
/// the default (a stopped default was said running).
#[test]
fn podman_s_machine_is_read_as_its_person_is_told() {
    let row = |name: &str, default: bool, running: bool| {
        format!(
            r#"{{"Name":"{name}","Default":{default},"Running":{running},"Memory":"2147483648"}}"#
        )
    };
    assert_eq!(os::machine_runs("[]"), Err(os::NO_MACHINE.into()));
    let listed = format!("[{},{}]", row("other", false, true), row("m", true, false));
    let said = os::machine_runs(&listed).unwrap_err();
    assert!(said.starts_with("Podman's machine m is stopped"), "{said}");
    assert!(said.contains("`podman machine start`"), "{said}");
    assert_eq!(
        os::machine_runs(&format!("[{}]", row("m", true, true))),
        Ok(())
    );
    assert!(os::machine_runs("not json").is_err());
}

/// Whether a program of images runs here is Podman's own answer, by the
/// connection it resolves: one that answers runs it, whatever machines
/// this HOME lists (a test's computer, its HOME its own, Podman reached by
/// CONTAINER_HOST); one that doesn't is said why, its machines read only
/// to word it, never asked where Podman answered. Planted, watched failing:
/// the machine list read first (a computer whose HOME lists no machine
/// was said to have none, Podman answering).
#[test]
fn podman_s_own_answer_says_whether_images_run_here() {
    let unasked = || -> Result<String, String> { panic!("its machines asked, Podman answering") };
    assert_eq!(os::podman_runs(Ok(()), unasked), Ok(()));
    let down = || Err::<(), _>("Cannot connect to Podman".to_string());
    assert_eq!(
        os::podman_runs(down(), || Ok("[]".into())),
        Err(os::NO_MACHINE.into())
    );
    let row = r#"[{"Name":"m","Default":true,"Running":true,"Memory":"2147483648"}]"#;
    let said = os::podman_runs(down(), || Ok(row.into())).unwrap_err();
    let words = "Podman's machine runs, but Podman doesn't answer (Cannot connect to Podman)";
    assert!(said.starts_with(words), "{said}");
    assert!(said.contains("`podman machine start`"), "{said}");
}

/// Every combination of what is asked, what the OS holds and what was
/// applied, on both managers: each settles within three rounds, then
/// plans nothing (idempotence); names only what it was asked or wrote;
/// starts a program its person stopped never; and runs what it was asked.
#[test]
fn every_combination_settles_and_keeps_its_laws() {
    let wants = [
        None,
        Some(RUN),
        Some(Want::Stopped),
        Some(Want::Running { starts: 0 }),
    ];
    let sources: [fn(Want) -> Program; 2] = [native, images];
    let mut cases = 0;
    for mac in [false, true] {
        for want in wants {
            for source in sources {
                for (written, running, enabled, recorded, crash) in combinations() {
                    let intent: Intent = want.map(|w| (name("a"), source(w))).into_iter().collect();
                    let mut os = if mac { Model::mac() } else { Model::systemd() };
                    os.crash = crash;
                    let host = os.observe(&intent, &BTreeMap::new()).host;
                    let text = intent
                        .get(&name("a"))
                        .filter(|p| super::kind(p, &host).is_ok())
                        .map(|p| render::text(&name("a"), p, &host));
                    let file = match written {
                        0 => None,
                        1 => text.clone(),
                        _ => Some("[Service]\nExecStart=/bin/theirs\n".into()),
                    };
                    let held = Held {
                        read: file.clone(),
                        file: file.clone(),
                        enabled,
                        run: running.then_some(100),
                        ..Held::default()
                    };
                    os.programs.insert(name("a"), held);
                    let mut applied = BTreeMap::new();
                    if let Some(f) = file.as_ref().filter(|_| recorded) {
                        applied.insert(
                            name("a"),
                            Applied {
                                text: hash(f),
                                started: 1,
                                ..Applied::default()
                            },
                        );
                    }
                    let before = os.clone();
                    let rounds = os.settle(&intent, &mut applied, 5);
                    let label = format!("mac {mac}, want {want:?}, file {written}, running {running}, enabled {enabled}, recorded {recorded}, crash {crash}");
                    assert!(
                        rounds <= 3,
                        "{label}: settled in {rounds} rounds: {:?}",
                        os.done
                    );
                    assert_eq!(
                        plan(&intent, &os.observe(&intent, &applied), &applied),
                        [],
                        "{label}: idempotent"
                    );
                    let theirs = written == 2 && !recorded;
                    if theirs || want.is_none() && !recorded {
                        assert!(
                            os.done.iter().all(|e| e.name().is_none()),
                            "{label}: not this controller's, untouched: {:?}",
                            os.done
                        );
                        assert_eq!(
                            os.programs.get(&name("a")).map(|h| h.file.clone()),
                            before.programs.get(&name("a")).map(|h| h.file.clone()),
                            "{label}"
                        );
                    }
                    if want == Some(Want::Stopped) {
                        assert_eq!(
                            starts(&os.done),
                            0,
                            "{label}: a person's stop: {:?}",
                            os.done
                        );
                        // Unless the file is another hand's, or it can't run here.
                        if text.is_some() && !theirs && !(written == 2 && recorded) {
                            let held = os.programs.get(&name("a")).cloned().unwrap_or_default();
                            assert!(
                                held.run.is_none()
                                    && !(held.enabled
                                        && !mac
                                        && held
                                            .file
                                            .as_deref()
                                            .is_some_and(|f| !f.contains("[Container]"))),
                                "{label}: {held:?}"
                            );
                        }
                    }
                    // A program recorded started for this start and found
                    // stopped ended by itself: said, not started again.
                    let ended = recorded && written == 1 && !running;
                    if want == Some(RUN)
                        && text.is_some()
                        && !theirs
                        && written != 2
                        && !crash
                        && !ended
                    {
                        assert!(
                            os.programs[&name("a")].run.is_some(),
                            "{label}: runs: {:?}",
                            os.done
                        );
                    }
                    if want == Some(RUN) && ended {
                        assert_eq!(starts(&os.done), 0, "{label}: {:?}", os.done);
                    }
                    if crash {
                        assert!(
                            starts(&os.done) <= 1,
                            "{label}: a crash loop is not restarted: {:?}",
                            os.done
                        );
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 2 * 4 * 2 * 3 * 2 * 2 * 2 * 2);
}

/// (written: none, ours, theirs; running; enabled; recorded; crashes)
fn combinations() -> impl Iterator<Item = (u8, bool, bool, bool, bool)> {
    let b = [false, true];
    (0..3u8).flat_map(move |w| {
        b.into_iter().flat_map(move |r| {
            b.into_iter().flat_map(move |e| {
                b.into_iter()
                    .flat_map(move |c| b.into_iter().map(move |x| (w, r, e, c, x)))
            })
        })
    })
}
