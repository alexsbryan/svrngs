// SPDX-License-Identifier: AGPL-3.0-or-later
use std::path::{Path, PathBuf};

use svrngs_keeper::runtime;

use super::{known, name, take_copy, waits_on_machine, Unstarted};

/// A test's computers name an app's program apart by their labels, else `give-<app>`; each read in its own process.
/// Plant: `name` without `job::label`.
#[test]
fn a_test_s_computers_name_an_app_s_program_apart() {
    const LABELS: &str = "SVRNGS_TEST_LABELS";
    if let Ok(labels) = std::env::var(LABELS) {
        let named = name("standin").unwrap();
        return assert_eq!(named.as_str(), format!("{labels}give-standin"));
    }
    assert_eq!(name("standin").unwrap().as_str(), "give-standin");
    for labels in ["ada-", "bo-"] {
        let test = "custody::run::tests::a_test_s_computers_name_an_app_s_program_apart";
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(LABELS, labels)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        let err = String::from_utf8_lossy(&ran.stderr);
        assert!(
            ran.status.success() && said.contains("1 passed"),
            "labelled {labels}: {said}{err}"
        );
    }
}

/// A copy of an app's state, its files `card`, `data.tar` and `data.root`,
/// at `dir`; its sum.
fn a_copy(dir: &Path, data: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let files = [
        ("card", "1.0.0"),
        ("data.tar", data),
        ("data.root", "0:0:755"),
    ];
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    runtime::sum(dir).unwrap()
}

/// `from` in `folder` taken into `at` for a start by card 1.0.0, as `sum`.
fn take_notes(folder: &Path, from: &str, at: &Path, sum: &str) -> Result<PathBuf, Unstarted> {
    take_copy("notes", (folder, from), at, (sum, "1.0.0"), "act")
}

/// A start restores the bytes it summed and checked, taken out of the group's folder first. Plant: `take_copy`
/// answering the folder's own path.
#[test]
fn a_start_restores_the_copy_it_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let (folder, at) = (tmp.path().join("group"), tmp.path().join("copy/notes"));
    let from = "give/notes/ada/1";
    let sum = a_copy(&folder.join(from), "as summed");
    let took = take_notes(&folder, from, &at, &sum);
    let Ok(path) = took else {
        panic!("not taken");
    };
    std::fs::write(folder.join(from).join("data.tar"), "changed after").unwrap();
    let restored = std::fs::read_to_string(path.join("data.tar")).unwrap();
    assert_eq!(restored, "as summed");
    assert_eq!(runtime::sum(&path).unwrap(), sum);
}

/// A missing volume and a failed destination write both leave the restore waiting.
#[test]
fn a_restore_waits_for_complete_bytes_and_a_writable_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("group");
    let at = tmp.path().join("copy");
    let from = "give/notes/ada/3";
    let source = folder.join(from);
    let older = folder.join("give/notes/ada/1");
    let older_sum = a_copy(&older, "previous completed snapshot");
    let expected = "the latest completed snapshot";
    let sum = a_copy(&source, expected);
    std::fs::remove_file(source.join("data.tar")).unwrap();

    assert!(matches!(
        take_notes(&folder, from, &at, &sum),
        Err(Unstarted::Waits(..))
    ));
    assert!(!at.exists());

    std::fs::write(source.join("data.tar"), expected).unwrap();
    std::fs::write(&at, "a file blocks the destination directory").unwrap();
    assert!(matches!(
        take_notes(&folder, from, &at, &sum),
        Err(Unstarted::Waits(..))
    ));

    std::fs::remove_file(&at).unwrap();
    assert_eq!(take_notes(&folder, from, &at, &sum).ok(), Some(at.clone()));
    assert_eq!(
        std::fs::read_to_string(at.join("data.tar")).unwrap(),
        expected
    );
    assert_eq!(runtime::sum(&at).unwrap(), sum);
    assert_eq!(runtime::sum(&older).unwrap(), older_sum);
}

/// A copy named outside the group's folder (a root, `..`, nothing) is refused before it is read, and the group told.
/// Plant: the check of `from` removed.
#[test]
fn a_copy_named_outside_the_group_s_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (folder, at) = (tmp.path().join("group"), tmp.path().join("copy/notes"));
    std::fs::create_dir_all(&folder).unwrap();
    let outside = tmp.path().join("outside/1");
    let sum = a_copy(&outside, "not the group's");
    let root = outside.to_string_lossy();
    for from in [&*root, "../outside/1", "give/../../outside/1", ""] {
        let took = take_notes(&folder, from, &at, &sum);
        let refused = matches!(took, Err(Unstarted::Failed(_, true)));
        assert!(refused, "{from:?} not refused");
        assert!(!at.exists(), "{from:?} was read");
    }
}

#[test]
fn give_cannot_replace_a_personal_program_in_keeper() {
    use crate::keep::control::Control;
    use crate::keep::model::{native, RUN};
    use crate::keep::{Applied, Effect, Intent, Name, Observed, Origin, Program, Want};
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::time::Duration;
    use svrngs_keeper::keep::model::Model;
    use svrngs_keeper::keep::os::Os;

    struct Manager;
    impl Os for Manager {
        fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
            let named = names
                .iter()
                .map(|n| (n.clone(), Applied::default()))
                .collect();
            Ok(Model::systemd().observe(intent, &named))
        }

        fn apply(&self, _: &Effect) -> Result<(), String> {
            Ok(())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let keep = Control::start(Arc::new(Manager), dir.path(), Duration::from_secs(30)).unwrap();
    let name = name("notes").unwrap();
    let personal = Program {
        origin: Origin("mine".into()),
        ..native(RUN)
    };
    let seed = personal.clone();
    keep.change(&name, Box::new(move |_| Ok(Some(seed))))
        .unwrap();
    let give = |want| Program {
        origin: Origin(super::ORIGIN.into()),
        ..native(want)
    };
    for want in [Want::Stopped, RUN] {
        let requested = give(want);
        assert!(super::give_edit(&keep, &name, Box::new(move |_| Ok(Some(requested)))).is_err());
        assert!(super::give_edit(&keep, &name, Box::new(|_| Ok(None))).is_err());
        assert_eq!(keep.report().unwrap().intent.get(&name), Some(&personal));
    }
    keep.change(&name, Box::new(|_| Ok(None))).unwrap();
    for want in [Want::Stopped, RUN] {
        let asked = give(want);
        let intent = asked.clone();
        super::give_edit(&keep, &name, Box::new(move |_| Ok(Some(intent)))).unwrap();
        assert_eq!(keep.report().unwrap().intent.get(&name), Some(&asked));
    }
}

/// A kept app waiting on Podman, its machine stopped, has it started, as Give's program did; a running, stopped or
/// otherwise waiting one never does.
#[test]
fn only_a_kept_app_waiting_on_podman_has_its_machine_started() {
    use crate::keep::{Boot, Images, Origin, Program, Rules, Source, Status, Waits, Want};
    let text = include_str!("../../../../../apps/give/cards/minecraft/compose.yaml");
    let card = crate::keep::Card::parse(text).unwrap();
    let images = Images::of(card, 25565, true).unwrap();
    let program = |want| Program {
        source: Source::Images {
            images: images.clone(),
            from: None,
            when_stopped: None,
        },
        rules: Rules::default(),
        boot: Boot::WhenAsked,
        want,
        origin: Origin("give".into()),
    };
    let running = program(Want::Running { starts: 1 });
    let stopped = program(Want::Stopped);
    let waits = Status::Waits(Waits::NoContainers("Podman's machine is stopped".into()));
    assert!(waits_on_machine(&running, Some(&waits)).is_some());
    for (p, status) in [
        (&running, Some(&Status::Running)),
        (&running, None),
        (&stopped, Some(&waits)),
    ] {
        assert!(waits_on_machine(p, status).is_none(), "{status:?}");
    }
    let linger = Status::Waits(Waits::Linger);
    assert!(waits_on_machine(&running, Some(&linger)).is_none());
}

/// An app's card texts are Give's own as shipped and each copy's in the group's folder, at any depth its keeper wrote it.
#[test]
fn an_app_s_card_texts_are_give_s_own_and_its_copies_in_the_folder() {
    let own = known(None, "minecraft");
    assert_eq!(own.len(), 1, "Give's own card");
    let folder = tempfile::tempdir().unwrap();
    let at = folder.path().join("give/standin");
    for (copy, text) in [("bo/7", "seven"), ("cy/stopped/9", "nine")] {
        std::fs::create_dir_all(at.join(copy)).unwrap();
        std::fs::write(at.join(copy).join(runtime::CARD), text).unwrap();
        std::fs::write(at.join(copy).join("data.tar"), "").unwrap();
    }
    let mut got = known(Some(folder.path()), "standin");
    got.sort();
    assert_eq!(got, ["nine", "seven"]);
}

/// Custody approves a held UDP lend again only where its container publishes that port over UDP at 127.0.0.1.
#[cfg(target_os = "macos")]
#[test]
fn custody_s_container_publishes_its_udp_port_at_127_0_0_1_alone() {
    let published = super::published;
    let ports = "2456/udp 127.0.0.1:34567\n80/tcp 127.0.0.1:8080\n";
    assert!(published(ports, 34567));
    assert!(!published(ports, 34568), "another port");
    assert!(
        !published(ports, 4567),
        "another port, the same digits after"
    );
    assert!(!published("2456/tcp 127.0.0.1:34567", 34567), "over TCP");
    assert!(
        !published("2456/udp 0.0.0.0:34567", 34567),
        "on every address"
    );
    assert!(!published("", 34567), "no container running");
}

/// Podman's gvproxy is the pid in the file Podman keeps beside its machine's API socket, never one named so.
#[cfg(target_os = "macos")]
#[test]
fn podman_s_gvproxy_is_the_pid_podman_keeps_beside_its_api_socket() {
    #[derive(Debug)]
    struct Inspect(String);
    impl svrngs_keeper::podman::Runs for Inspect {
        fn run(
            &self,
            args: &[&str],
            _: &[(OsString, OsString)],
        ) -> Result<(i32, String, String), String> {
            assert_eq!(args[..2], ["machine", "inspect"]);
            Ok((0, self.0.clone(), String::new()))
        }
    }
    use std::ffi::OsString;
    let dir = tempfile::tempdir().unwrap();
    let api = dir.path().join("podman-machine-default-api.sock");
    let podman =
        svrngs_keeper::podman::Podman::by(std::sync::Arc::new(Inspect(api.display().to_string())));
    let forwarder = crate::keep::launchd::forwarder;
    std::fs::write(dir.path().join("gvproxy.pid"), "56812\n").unwrap();
    assert_eq!(forwarder(&podman), Ok(56812));
    std::fs::remove_file(dir.path().join("gvproxy.pid")).unwrap();
    assert!(forwarder(&podman).is_err(), "no file, no forwarder");
}
