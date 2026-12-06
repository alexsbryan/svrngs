//! The one way a test starts podman (test_lean_check.py `Podman`): in a folder of its own, not the checkout, where a
//! conmon leaves `oom`.

/// `podman`, run in a folder under the temp dir.
pub fn podman() -> std::process::Command {
    let dir = std::env::temp_dir().join("svrngs-test-podman");
    std::fs::create_dir_all(&dir).expect("a folder for podman under the temp dir");
    let mut podman = std::process::Command::new("podman");
    podman.current_dir(dir);
    podman
}
