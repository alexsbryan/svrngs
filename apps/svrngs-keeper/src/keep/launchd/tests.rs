// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor's own reads, with no agent made; svrngs-node's keep/launchd_tests.rs runs it against real launchd.

use super::*;

/// Podman's machine as root runs no program of images; they wait, saying how to go rootless. Planted: `containers` not
/// asking `rootless`.
#[test]
fn podman_s_machine_as_root_runs_no_program_of_images() {
    let dir = tempfile::tempdir().unwrap();
    let mac = Mac {
        uid: 0,
        labels: PREFIX.into(),
        give: "test.give".into(),
        answers: |_, _| Err("this test reads no socket".into()),
    };
    let mut os = Launchd::here(std::env::temp_dir().as_path(), mac).unwrap();
    for (rootless, runs) in [("false", false), ("true", true)] {
        let podman = dir.path().join(format!("podman-{rootless}"));
        let answers =
            format!("#!/bin/sh\ncase \"$*\" in\n  *Rootless*) echo 'true {rootless}' ;;\n  *) echo arm64 ;;\nesac\n");
        std::fs::write(&podman, answers).unwrap();
        let made = std::process::Command::new("chmod").arg("755").arg(&podman).status();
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
