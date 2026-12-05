// SPDX-License-Identifier: AGPL-3.0-or-later
//! When a unit runs again, as its manager says it (run.rs `returns`).

use super::*;

fn said(state: &str, wanted: &str) -> job::Said {
    let pairs = [("UnitFileState", state), ("WantedBy", wanted)];
    pairs.map(|(k, v)| (k.to_string(), v.to_string())).into()
}

/// **A unit enabled or generated, wanted at sign-in, runs again then;
/// any other is unknown**: a Quadlet unit, `generated`, with
/// `WantedBy=default.target`, returns at sign-in as an enabled unit
/// does, so a lend of a program svrngs keeps is kept through its
/// restarts (G-CRASH-01, SH-12).
#[test]
fn a_unit_enabled_or_generated_and_wanted_at_sign_in_returns_then() {
    for state in ["enabled", "generated"] {
        assert_eq!(
            returns(&said(state, "default.target")),
            Return::SignIn,
            "{state}"
        );
        assert_eq!(returns(&said(state, "")), Return::Unknown, "{state}");
    }
    for state in ["disabled", "static", "transient", "linked", ""] {
        assert_eq!(
            returns(&said(state, "default.target")),
            Return::Unknown,
            "{state}"
        );
    }
}
