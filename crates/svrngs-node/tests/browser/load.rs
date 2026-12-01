//! The host's load, said beside a run's readings (conformance.rs `rate`),
//! the bar past which the scenes' timing bars are not judged
//! (crates/svrngs/tests/scenes/people.rs `late`), and the seeks judged
//! (`seeks_judged`): one home for the binaries that include this file by
//! path (AGENTS.md 8).

/// The load per core past which a scene's timing bar is not judged (chk-1;
/// operator, 2026-10-10, "Could-not-judge above a load bar"): sup-4's
/// check, sy-1's three on the branch `folders` and REVIEW-audit-sup-auto-2's
/// each failed only `on_a_phone_with_the_wildcard::chromium`'s seeks, at
/// load averages of about 40-130 on this host's 12 cores, while the code
/// they ran changed nothing near it and passed alone or at a quieter moment.
pub const BUSY: f64 = 3.0;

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

/// This host's cores, which `BUSY` is counted against.
pub fn cores() -> usize {
    std::thread::available_parallelism()
        .expect("this host's cores")
        .get()
}

/// `could-not-judge` with the load, when uptime's first average in `load`
/// (a `load()` line) is past `BUSY` times `cores`; else `None`. A load that
/// does not read is never past the bar: the miss fails, as before chk-1.
pub fn past_busy(load: &str, cores: usize) -> Option<String> {
    // `load averages: 1.5 1.2 1.0` on macOS, `load average: 1.5, 1.2, 1.0` on Linux.
    let first = load
        .split_once("average: ")
        .or_else(|| load.split_once("averages: "))
        .and_then(|(_, a)| a.split([' ', ',']).next()?.parse::<f64>().ok())?;
    (first > BUSY * cores as f64)
        .then(|| format!("could-not-judge, load {first} on {cores} cores, past {BUSY} a core"))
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
