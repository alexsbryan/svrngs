// SPDX-License-Identifier: AGPL-3.0-or-later
use std::path::{Path, PathBuf};

use svrngs_keeper::runtime;

use super::{name, take_copy, waits_on_machine, Unstarted};

/// A test's computers name each app's program apart, by the labels it
/// gives each (job.rs `label`), so two on one Mac never run one container
/// or share its volumes; with none, the program is `give-<app>`. Each
/// labelled name is read in a process of its own, started with the labels
/// set as a computer's svrngs is, so no other test reads them. Planted,
/// watched failing: `name` without `job::label`.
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

/// A start from a copy restores the bytes it summed and checked, taken
/// out of the group's folder first, so a change there after the check
/// reaches nothing restored. Planted, watched failing: `take_copy`
/// answering the folder's own path, as a start restored before.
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

/// A copy an act names by anything but names inside the group's folder,
/// a root, `..` or nothing, is refused before it is read, and the group
/// told so its people can choose again. Planted, watched failing: the
/// check of `from`'s parts removed.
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

/// An app kept here whose program waits for Podman, its machine stopped,
/// has the machine started for it, as Give's program started it; one that
/// runs, or that its person stopped, or that waits on anything else, never
/// starts it. Planted, watched failing: `waits_on_machine` without its
/// status (a running app's round started the machine again).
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
