// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// With no `join-resolver` file a computer publishes to svrngs's own (DESIGN §3); one named is used; an unreadable file
/// is said, never passed over.
#[test]
fn a_computer_naming_no_resolver_publishes_to_svrngs_s_own() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("join-resolver");
    assert_eq!(
        resolver_at(dir.path()).unwrap().as_str(),
        "https://join.svrnme.sh/"
    );
    std::fs::write(&at, "http://127.0.0.1:9/\n").unwrap();
    assert_eq!(
        resolver_at(dir.path()).unwrap().as_str(),
        "http://127.0.0.1:9/"
    );
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    assert!(resolver_at(dir.path()).is_err());
}
