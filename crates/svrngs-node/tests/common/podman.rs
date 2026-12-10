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

/// Why Podman cannot run an app on this computer, or none when it answers.
#[allow(dead_code, reason = "only Give and HolyArrs need the preflight")]
pub fn unavailable() -> Option<String> {
    let ready = podman()
        .args(["info", "--format", "{{.Host.Security.Rootless}}"])
        .output();
    match ready {
        Ok(o) if o.status.success() => None,
        Ok(o) => Some(format!(
            "podman does not answer here: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Some(format!(
            "podman is not installed here ({e}), so no app can be kept"
        )),
    }
}
