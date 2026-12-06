//! Where podman's command line runs: a program that says its working folder stands in for podman.

use svrngs_keeper::podman::Podman;

/// Each call runs in its Podman's folder, never the caller's, where a conmon leaves `oom`. Plant: `Program::run` without
/// `current_dir`.
#[test]
fn each_call_runs_in_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    let said = Podman::at("pwd", dir.path()).run(&[]).unwrap();
    let here = std::fs::canonicalize(&said).unwrap();
    assert_eq!(here, std::fs::canonicalize(dir.path()).unwrap(), "pwd said {said}");
}
