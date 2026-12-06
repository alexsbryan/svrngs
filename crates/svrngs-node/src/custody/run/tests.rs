// SPDX-License-Identifier: AGPL-3.0-or-later
use super::name;

/// A test's computers name each app's program apart, by the labels it
/// gives each (job.rs `label`), so two on one Mac never run one container
/// or share its volumes; with none, the program is `give-<app>`. Each
/// labelled name is read in a process of its own, started with the labels
/// set as a computer's svrngs is, so no other test reads them. Planted,
/// watched failing: `name` without `job::label`.
#[test]
fn a_test_s_computers_name_an_app_s_program_apart() {
    const LABELS: &str = "SVRNGS_TEST_LABELS";
    if let Ok(labels) = std::env::var(LABELS) {
        let named = name("standin").unwrap();
        return assert_eq!(named.as_str(), format!("{labels}give-standin"));
    }
    assert_eq!(name("standin").unwrap().as_str(), "give-standin");
    for labels in ["ada-", "bo-"] {
        let test = "custody::run::tests::a_test_s_computers_name_an_app_s_program_apart";
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(LABELS, labels)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        let err = String::from_utf8_lossy(&ran.stderr);
        assert!(
            ran.status.success() && said.contains("1 passed"),
            "labelled {labels}: {said}{err}"
        );
    }
}
