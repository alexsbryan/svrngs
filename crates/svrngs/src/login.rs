// SPDX-License-Identifier: AGPL-3.0-or-later
//! What keeps svrngs running at login on this computer: its LaunchAgent on
//! macOS, its systemd user unit on Linux, by the names svrngs-node's job.rs
//! keeps (`LOGIN_AGENT`, `LOGIN_UNIT`).

use std::path::{Path, PathBuf};

use svrngs_node::job;

/// Whether what keeps svrngs running at login runs it over `root`: the
/// `SVRNGS_DIR` its LaunchAgent or systemd unit names, else `~/.svrngs`,
/// as a package's unit runs it. On Mac only a parsed plist may default.
/// `svrngs restart` then restarts the svrngs over `root`, and no other.
pub fn kept_over(home: &Path, root: &Path) -> bool {
    let resolve = |dir: Option<&str>| {
        std::fs::canonicalize(dir.map_or_else(|| home.join(".svrngs"), PathBuf::from))
    };
    #[cfg(target_os = "macos")]
    let kept = {
        #[derive(serde::Deserialize)]
        struct Login {
            #[serde(rename = "EnvironmentVariables", default)]
            vars: std::collections::BTreeMap<String, plist::Value>,
        }
        plist::from_file::<_, Login>(
            home.join(format!("Library/LaunchAgents/{}.plist", job::LOGIN_AGENT)),
        )
        .map_err(std::io::Error::other)
        .and_then(|mut login| match login.vars.remove("SVRNGS_DIR") {
            Some(plist::Value::String(dir)) => resolve(Some(&dir)),
            None => resolve(None),
            _ => Err(std::io::Error::other("SVRNGS_DIR is not a plist string")),
        })
    };
    #[cfg(not(target_os = "macos"))]
    let kept = resolve(
        std::fs::read_to_string(home.join(".config/systemd/user").join(job::LOGIN_UNIT))
            .unwrap_or_default()
            .split_once("SVRNGS_DIR")
            .and_then(|(_, d)| d.trim_start_matches('=').split(['<', '\n']).next()),
    );
    tracing::debug!(target: "cli", ?kept, root = %root.display(), "cli: the data dir svrngs is kept running over at login, against this command's");
    kept.is_ok_and(|kept| root.canonicalize().is_ok_and(|here| here == kept))
}
