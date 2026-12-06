//! The host's load beside a run's readings, and seeks judged: one home for the binaries that include this file by path
//! (AGENTS.md 8).

/// Clock and host load (`uptime` after UTC time), recorded at start and end of every run timing seeks (u5-4's one miss
/// was at load 33.6 on 12 cores).
pub async fn load() -> String {
    let out = tokio::process::Command::new("sh")
        .args(["-c", "echo $(date -u +%FT%TZ) $(uptime)"])
        .output()
        .await
        .expect("sh runs date and uptime");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The film's seeks judged: `Err` names each not replayed within its hang guard. Durations are readings, never judged
/// (operator, 2026-11-30).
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
