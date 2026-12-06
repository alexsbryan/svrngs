// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor against real launchd and Podman's machine; run by name by check.sh's `mac images`, never in the
//! tests step, as it makes an agent.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::*;
use crate::keep::{plan, record, Applied, Boot, Images, Origin, Program, Record, Rules, Want};

/// busybox, by the digest this Mac's Podman pulled (`podman image
/// inspect`, 2026-12-04), its httpd answering on the door.
const CARD: &str = "services:\n  web:\n    image: docker.io/library/busybox@sha256:365a051f12e05767b598e643676f14a450fb678a75ccf2beb0052c95d5c73b83\n    ports: [80:80/tcp]\n    command: [httpd, -f, -p, '80']\nx-svrngs:\n  title: web\n  about: A page\n  door: { port: 80, protocol: http }\n  state: []\n";

/// What the guard leaves of the test's agent: nothing, whatever failed.
struct Gone<'a>(&'a Launchd, Name);
impl Drop for Gone<'_> {
    fn drop(&mut self) {
        let kind = Kind::Agent;
        let _ = (self.0).apply(&Effect::Remove {
            name: self.1.clone(),
            kind,
        });
    }
}

/// Plans and does until nothing is left, as the loop does.
fn settle(os: &Launchd, intent: &Intent, applied: &mut BTreeMap<Name, Applied>) {
    for _ in 0..6 {
        let names: BTreeSet<Name> = intent.keys().chain(applied.keys()).cloned().collect();
        let observed = os
            .observe(intent, &names)
            .expect("launchd and Podman are read");
        let effects = plan(intent, &observed, applied);
        if effects.is_empty() {
            return;
        }
        for effect in &effects {
            os.apply(effect)
                .unwrap_or_else(|why| panic!("{effect:?}: {why}"));
            let Some(name) = effect.name() else { continue };
            match record(applied.get(name), effect) {
                Record::Now(now) => drop(applied.insert(name.clone(), now)),
                Record::Gone => drop(applied.remove(name)),
                Record::Same => {}
            }
        }
    }
    panic!("not settled in six rounds");
}

/// Waits, a hang guard only, until `done`: two minutes of looks.
fn until(what: &str, done: impl Fn() -> bool) {
    let looked = (0..480).find(|_| {
        std::thread::sleep(Duration::from_millis(250));
        done()
    });
    assert!(looked.is_some(), "{what}: not within the hang guard");
}

/// A program of images on a Mac is kept by its agent in Podman's machine; stopped, no container is left. Planted: `out`
/// booting the agent out alone.
#[test]
#[ignore = "run by name by scripts/check.sh: mac images, on a Mac with Podman's machine running; it makes a launch agent"]
fn a_program_of_images_is_kept_by_its_agent_in_podman_s_machine() {
    let dir = tempfile::tempdir().unwrap();
    let mut os = Launchd::here().unwrap();
    os.folder = dir.path().join("LaunchAgents");
    os.agents.labels = format!("test.svrngs-keep-{}.", std::process::id());
    os.agents.logs = dir.path().join("logs").to_string_lossy().into_owned();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let name = Name::new("web").unwrap();
    let card = crate::keep::Card::parse(CARD).unwrap();
    let program = |want| Program {
        source: Source::Images {
            images: Images::of(card.clone(), port, false).unwrap(),
            from: None,
            when_stopped: None,
        },
        rules: Rules::default(),
        boot: Boot::AtLogin,
        want,
        origin: Origin("test".into()),
    };
    let _gone = Gone(&os, name.clone());
    let mut applied = BTreeMap::new();

    settle(
        &os,
        &Intent::from([(name.clone(), program(Want::Running { starts: 1 }))]),
        &mut applied,
    );
    until("web answers, its agent's alone", || {
        os.answers(&name, port) == Ok(true)
    });

    let label = format!("label={}={}", crate::keep::render::LABEL, name.as_str());
    let left = || {
        let podman = os.podman().unwrap();
        podman
            .run(&["ps", "--all", "--quiet", "--filter", &label])
            .unwrap()
    };
    settle(
        &os,
        &Intent::from([(name.clone(), program(Want::Stopped))]),
        &mut applied,
    );
    assert_eq!(left().trim(), "", "stopped, no container of it is left");
    until("web's port is free", || {
        svrngs_keeper::host::listeners(port).is_ok_and(|l| l.is_empty())
    });

    settle(&os, &Intent::new(), &mut applied);
    assert!(!os.plist(&name).exists(), "its agent's file is gone");
    assert_eq!(left().trim(), "", "its container is gone");
}

/// Podman's machine as root runs no program of images; they wait, saying how to go rootless. Planted: `containers` not
/// asking `rootless`.
#[test]
fn podman_s_machine_as_root_runs_no_program_of_images() {
    let dir = tempfile::tempdir().unwrap();
    let mut os = Launchd::here().unwrap();
    for (rootless, runs) in [("false", false), ("true", true)] {
        let podman = dir.path().join(format!("podman-{rootless}"));
        let answers = format!("#!/bin/sh\ncase \"$*\" in\n  *Rootless*) echo 'true {rootless}' ;;\n  *) echo arm64 ;;\nesac\n");
        std::fs::write(&podman, answers).unwrap();
        let made = std::process::Command::new("chmod")
            .arg("755")
            .arg(&podman)
            .status();
        assert!(made.unwrap().success());
        os.podman = Some(podman.to_string_lossy().into_owned());
        let said = os.containers();
        assert_eq!(said.is_ok(), runs, "{rootless}: {said:?}");
        if !runs {
            let words = "podman machine set --rootful=false";
            assert!(said.unwrap_err().contains(words), "{rootless}");
        }
    }
}
