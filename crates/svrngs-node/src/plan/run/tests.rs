// SPDX-License-Identifier: AGPL-3.0-or-later
//! What svrngs asks of the Keeper beside it as it starts.

use super::*;

/// **At start svrngs asks the Keeper beside it to `refresh`, as its own
/// build, and a Keeper it cannot ask is only said**: the program named
/// `svrngs-keeper` beside svrngs's own file is started with the build
/// this svrngs is and `refresh --json`, and what it prints is the answer.
/// The stand-in is `echo`, so the answer is the words it was given. With
/// no Keeper there the answer says it is missing: nothing panics, waits
/// or asks again. Planted, watched failing: the verb another word
/// (`"list"` where `refresh` says `"refresh"`).
#[cfg(unix)]
#[tokio::test]
async fn at_start_the_keeper_beside_svrngs_is_asked_to_refresh_and_one_missing_is_only_said() {
    let dir = tempfile::tempdir().unwrap();
    let svrngs = dir.path().join("svrngs");
    let missing = refresh(Ok(svrngs.clone())).await.unwrap_err();
    assert!(missing.starts_with("Keeper is missing. "), "{missing}");
    std::os::unix::fs::symlink("/bin/echo", dir.path().join(KEEPER)).unwrap();
    let build = option_env!("SVRNGS_COMMIT").unwrap_or("dev");
    assert_eq!(
        refresh(Ok(svrngs)).await,
        Ok(format!("--for-svrngs {build} refresh --json"))
    );
    let unread = refresh(Err(std::io::ErrorKind::NotFound.into())).await;
    assert_eq!(
        unread,
        Err(RUN_UNREAD.into()),
        "svrngs's own file not known"
    );
}
