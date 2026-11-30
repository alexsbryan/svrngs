//! A first group and its first lend survive the normal home-page update.
use super::{as_main, host, keeper, repo, sha256, site, tarball, ORIGIN_FILE, RELEASE_FILE};
use std::path::PathBuf;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn friends_keep_using_their_first_group_across_a_home_update() {
    let previous =
        PathBuf::from(std::env::var_os("SVRNGS_TEST_PREVIOUS").expect("run upgrade/gate.sh"));
    journey(previous, true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn this_build_can_make_join_and_use_a_first_group() {
    journey(std::env::current_exe().unwrap(), false).await;
}

async fn journey(previous: PathBuf, update: bool) {
    let world = tempfile::tempdir().unwrap();
    let page = if update {
        site(world.path(), &keeper())
    } else {
        let page = world.path().join("site");
        std::fs::create_dir_all(page.join("get")).unwrap();
        page
    };
    let port = host(page).await;
    let origin = format!("http://127.0.0.1:{port}/");
    let relay = as_main::build_relay();
    for name in ["sam", "bo"] {
        let home = world.path().join(name);
        let bin = home.join(".local/bin");
        let data = home.join(".svrngs");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::copy(&previous, bin.join("svrngs")).unwrap();
        if !update {
            std::fs::copy(keeper(), bin.join("svrngs-keeper")).unwrap();
        }
        let launcher = home.join("launcher");
        std::fs::create_dir(&launcher).unwrap();
        as_main::installed_from(&launcher, &bin.join("svrngs"), relay);
        std::fs::write(data.join(ORIGIN_FILE), &origin).unwrap();
        std::fs::write(data.join(RELEASE_FILE), format!("{}\n", "0".repeat(64))).unwrap();
    }

    let mut browser = tokio::process::Command::new("node");
    browser
        .args(["web/tests/upgrade-journey.mjs", &tarball()])
        .arg(world.path())
        .arg(if update { "update" } else { "fresh" })
        .current_dir(repo())
        .kill_on_drop(true);
    let ran = tokio::time::timeout(Duration::from_secs(210), browser.output())
        .await
        .expect("the first-run update journey did not finish within 210 s")
        .expect("Node starts the first-run update journey");
    assert!(
        ran.status.success(),
        "first-run journey with {}: {}\n{}",
        previous.display(),
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    eprint!("{}", String::from_utf8_lossy(&ran.stderr));
    let installed =
        |name| sha256(&std::fs::read(world.path().join(name).join(".local/bin/svrngs")).unwrap());
    assert_eq!(
        installed("sam"),
        sha256(&std::fs::read(std::env::current_exe().unwrap()).unwrap()),
        "the refreshed home page is backed by this candidate"
    );
    assert_eq!(
        installed("bo"),
        sha256(&std::fs::read(previous).unwrap()),
        "the friend's computer is still on the previous release"
    );
}
