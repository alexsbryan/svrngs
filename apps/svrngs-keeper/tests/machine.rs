//! On a Mac, podman's machine is made and started with nothing typed, sized for the cards; a recording podman
//! (tests/fake) stands in for the real one.

mod fake;

use std::sync::Arc;

use svrngs_keeper::card::Card;
use svrngs_keeper::machine::{Machine, PODMANS_OWN, Plan, ensure_machine, needs_rosetta, plan, read};
use svrngs_keeper::podman::Podman;

const GB: u64 = 1 << 30;

fn machine(running: bool, memory: u64) -> Machine {
    Machine {
        name: "podman-machine-default".into(),
        default: true,
        running,
        memory,
    }
}

#[test]
fn the_plan_follows_what_podman_has() {
    let name = "podman-machine-default".to_string();
    assert_eq!(plan(&[], 0), Plan::Init { memory: PODMANS_OWN });
    assert_eq!(
        plan(&[], 3 * GB),
        Plan::Init {
            memory: PODMANS_OWN + 3 * GB
        }
    );
    assert_eq!(plan(&[machine(true, 24 * GB)], 3 * GB), Plan::Ready);
    assert_eq!(
        plan(&[machine(false, 24 * GB)], 3 * GB),
        Plan::Start { name: name.clone() }
    );
    assert_eq!(
        plan(&[machine(false, 2 * GB)], 3 * GB),
        Plan::Grow {
            name,
            memory: PODMANS_OWN + 3 * GB
        }
    );
    // Growing a running machine would stop what runs in it: the person's.
    assert_eq!(
        plan(&[machine(true, 2 * GB)], 3 * GB),
        Plan::TooSmall {
            has: 2 * GB,
            needs: PODMANS_OWN + 3 * GB
        }
    );
    let other = Machine {
        name: "other".into(),
        default: false,
        running: false,
        memory: GB,
    };
    assert_eq!(
        plan(&[other, machine(true, 8 * GB)], 0),
        Plan::Ready,
        "the default machine is the one podman uses"
    );
}

#[test]
fn podmans_list_is_read_as_it_prints_it() {
    // `podman machine list --format json`, podman 6.0.1 on this Mac, trimmed.
    let json = r#"[{"Name": "podman-machine-default", "Default": true, "Running": true, "VMType": "applehv",
        "CPUs": 8, "Memory": "25769803776", "DiskSize": "128849018880"}]"#;
    assert_eq!(read(json).unwrap(), [machine(true, 24 * GB)]);
    assert!(read("{}").is_err());
}

/// A podman answering `machine list` with `list`, `machine inspect` with `inspect`, recording each command and what
/// `CONTAINERS_CONF_OVERRIDE` gives.
fn recording(list: &str, inspect: &str) -> (Podman, Arc<fake::Podman>) {
    let fake = Arc::new(fake::Podman::machines(list, inspect));
    (Podman::by(fake.clone()), fake)
}

/// The machine give makes has Rosetta on, which podman 5.6+ leaves off: `init` reads it after the person's
/// containers.conf. Plant: `init` run without it.
#[test]
fn an_absent_machine_is_made_and_started_sized_for_the_card_with_rosetta_on() {
    let (podman, log) = recording("[]", "[]");
    ensure_machine(&podman, 3 * GB, true).unwrap();
    assert_eq!(
        log.said(),
        "machine list --format json\nmachine init --memory 5120 --now\n[machine]\nrosetta = true\n"
    );
}

/// A card needing Rosetta on a machine give did not make, with it off, is refused before anything starts, in words a
/// person can act on. Plant: no check.
#[test]
fn a_card_that_needs_rosetta_is_refused_where_the_machine_has_it_off() {
    let list = r#"[{"Name": "podman-machine-default", "Default": true, "Running": false, "Memory": "25769803776"}]"#;
    let (podman, log) = recording(list, r#"[{"Name": "podman-machine-default", "Rosetta": false}]"#);
    let why = ensure_machine(&podman, GB, true).unwrap_err().to_string();
    assert_eq!(
        log.said(),
        "machine list --format json\nmachine inspect podman-machine-default\n"
    );
    assert!(why.contains("Turn on Rosetta in Podman Desktop’s settings"), "{why}");

    let (podman, log) = recording(list, r#"[{"Name": "podman-machine-default", "Rosetta": true}]"#);
    ensure_machine(&podman, GB, true).unwrap();
    assert_eq!(
        log.said(),
        "machine list --format json\nmachine inspect podman-machine-default\nmachine start podman-machine-default\n"
    );

    // A card that does not need it never asks.
    let (podman, log) = recording(list, "not read");
    ensure_machine(&podman, GB, false).unwrap();
    assert_eq!(
        log.said(),
        "machine list --format json\nmachine start podman-machine-default\n"
    );
}

/// Which card needs Rosetta where: Factorio's, which names the amd64 build,
/// on a Mac with Apple silicon alone; Minecraft's, which names none, nowhere.
#[test]
fn only_an_amd64_card_on_apple_silicon_needs_rosetta() {
    let card = |kind: &str| {
        let at = format!("{}/../give/cards/{kind}/compose.yaml", env!("CARGO_MANIFEST_DIR"));
        Card::parse(&std::fs::read_to_string(at).unwrap()).unwrap()
    };
    let (factorio, minecraft) = (card("factorio"), card("minecraft"));
    assert!(needs_rosetta(&factorio, "macos", "aarch64"));
    assert!(!needs_rosetta(&factorio, "macos", "x86_64"));
    assert!(!needs_rosetta(&factorio, "linux", "aarch64"), "no machine there");
    assert!(!needs_rosetta(&minecraft, "macos", "aarch64"));
}

#[test]
fn a_stopped_small_machine_is_grown_then_started() {
    let list = r#"[{"Name": "podman-machine-default", "Default": true, "Running": false, "Memory": "2147483648"}]"#;
    let (podman, log) = recording(list, "[]");
    ensure_machine(&podman, GB, false).unwrap();
    assert_eq!(
        log.said(),
        "machine list --format json\nmachine set --memory 3072 podman-machine-default\nmachine start podman-machine-default\n"
    );
}

#[test]
fn a_running_small_machine_is_left_running_and_the_person_told() {
    let list = r#"[{"Name": "podman-machine-default", "Default": true, "Running": true, "Memory": "2147483648"}]"#;
    let (podman, log) = recording(list, "[]");
    let why = ensure_machine(&podman, GB, false).unwrap_err().to_string();
    assert_eq!(log.said(), "machine list --format json\n", "{why}");
    assert!(
        why.contains("gives Podman 2.0 GB, and keeping this needs 3.0 GB"),
        "{why}"
    );
}
