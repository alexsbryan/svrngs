// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A computer whose data dir has no `join-resolver` file publishes to
/// svrngs's own, as a page needs no host of ours set (DESIGN §3, the
/// short-invitation publication); one that names another uses it as
/// named; and a file that is there but cannot be read is said, never
/// passed over for ours.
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
