//! The host's load, said beside a run's readings (conformance.rs `rate`),
//! and the seeks judged (`seeks_judged`): one home for the binaries that
//! include this file by path (AGENTS.md 8).

/// The clock and this host's load, `uptime`'s line after the UTC time:
/// every run that times seeks records it at its start and end (the u5
/// queue's rule; u5-4's one miss came at a load of 33.6 on 12 cores).
pub async fn load() -> String {
    let out = tokio::process::Command::new("sh")
        .args(["-c", "echo $(date -u +%FT%TZ) $(uptime)"])
        .output()
        .await
        .expect("sh runs date and uptime");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The film's seeks judged (browser/playback.rs): each played again,
/// within the wait runtime.mjs gives it, its hang guard. `Err` names each
/// that did not, which fails; how long each took is a reading (the
/// operator's ruling, 2026-11-30: no test fails on a time load can move),
/// said by the test against Demo A's 5 s, never judged here.
pub fn seeks_judged(seeks: &[serde_json::Value]) -> Result<(), String> {
    let missed: Vec<String> = seeks
        .iter()
        .filter(|s| !s["ms"].is_u64())
        .map(serde_json::Value::to_string)
        .collect();
    if missed.is_empty() {
        Ok(())
    } else {
        Err(missed.join(", "))
    }
}
