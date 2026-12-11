// SPDX-License-Identifier: AGPL-3.0-or-later
//! An install reaches a complete new release by `svrngs update` alone, nothing beside svrngs (DESIGN §7). Planted:
//! `svrngs-keeper` written beside it.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

#[path = "../common/as_main.rs"]
mod as_main;
// The browser tests' engines and `in_both_engines!`, which each journey
// runs by: before `journey`, whose tests the macro names.
#[path = "../../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
mod journey;
// Relays across versions: computers of both builds through each build's `svrngs relay`.
mod relays;
#[path = "../common/release.rs"]
mod release;
#[path = "../../../svrngs-node/tests/common/timing.rs"]
mod timing;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use release::{host, sha256, signing, tarball};
use svrngs_node::invite::ORIGIN_FILE;
use svrngs_node::update::{signed::RELEASE_KEYS, RELEASE_FILE};

/// svrngs itself, as each svrngs this test installs runs it.
#[test]
#[ignore = "a process of its own: the svrngs this test installs runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

/// The last release, whose updater puts svrngs alone in place.
const LAST: &str = "v1.13.3";
/// The seed of the tests' release key, whose point is release-key.
const SEED: u8 = 7;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The page's release of this build: this test binary as `svrngs` in a tarball, its sums and their signature by the
/// tests' key.
fn site(dir: &Path) -> PathBuf {
    release::signed(dir, &std::env::current_exe().unwrap(), SEED)
}

/// svrngs as the login service started it, stopped at the end with any by-hand svrngs over its data dir (asked to stop).
struct Started(tokio::process::Child, std::process::Command);
impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.1.output();
        let _ = self.0.start_kill();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_release_updates_to_this_one_whole_with_no_step_more() {
    let last = repo().join(format!("target/last-release/svrngs-{LAST}-test-key"));
    assert!(
        last.is_file(),
        "{LAST}'s svrngs isn't at {}: `sh crates/svrngs/tests/upgrade/gate.sh` makes it, and runs this",
        last.display()
    );
    legacy_upgrade(last).await;
}

/// `svrngs update` checks the download against the signed sums, puts svrngs alone in place and runs it over the same
/// data dir (INTERFACE §9 item 1).
#[tokio::test(flavor = "multi_thread")]
async fn this_build_s_update_puts_the_release_in_place_and_runs_it() {
    let point = signing::point(&signing::test_key(SEED));
    assert_eq!(
        RELEASE_KEYS,
        [point],
        "this build trusts the tests' key alone, as gate.sh builds it"
    );
    let world = tempfile::tempdir().unwrap();
    let (home, data, bin, made) = (
        world.path().join("home"),
        world.path().join("data"),
        world.path().join("bin"),
        world.path().join("made"),
    );
    for dir in [&home, &data, &bin, &made] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let exe = bin.join("svrngs");
    std::fs::copy(env!("CARGO_BIN_EXE_svrngs"), &exe).unwrap();
    // The release's svrngs: how it was run, beside itself, as `$0.ran`.
    let new = made.join("svrngs");
    std::fs::write(
        &new,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" \"$SVRNGS_DIR\" >\"$0.ran\"\n",
    )
    .unwrap();
    let port = host(release::signed(world.path(), &new, SEED)).await;
    std::fs::write(data.join(ORIGIN_FILE), format!("http://127.0.0.1:{port}/")).unwrap();
    std::fs::write(data.join(RELEASE_FILE), format!("{}\n", "0".repeat(64))).unwrap();

    let updated = tokio::process::Command::new(&exe)
        .arg("update")
        .env_clear()
        .env("HOME", &home)
        .env("SVRNGS_DIR", &data)
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .output()
        .await
        .unwrap();
    assert!(updated.status.success(), "{updated:?}");
    let ran = std::fs::read_to_string(bin.join("svrngs.ran"));
    let ran = ran.unwrap_or_else(|e| panic!("the new svrngs never ran ({e}): {updated:?}"));
    assert_eq!(
        ran,
        format!("restart\n{}\n", data.display()),
        "run as `svrngs restart` over the data dir"
    );
    assert_eq!(
        std::fs::read(&exe).unwrap(),
        std::fs::read(&new).unwrap(),
        "{} is the release's",
        exe.display()
    );
    // The `.ran` the new svrngs wrote is the one other file there.
    let mut beside: Vec<_> = std::fs::read_dir(&bin)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    beside.sort();
    assert_eq!(
        beside,
        ["svrngs", "svrngs.ran"],
        "svrngs alone is put in place"
    );
    let sums = std::fs::read_to_string(world.path().join("site/get/SHA256SUMS")).unwrap();
    let kept = std::fs::read_to_string(data.join(RELEASE_FILE)).unwrap();
    let kept: Vec<&str> = kept.lines().collect();
    assert_eq!(
        kept.first().copied(),
        sums.split_whitespace().next(),
        "the release kept is the tarball's hash"
    );
    assert!(
        kept.get(1).is_some_and(|t| t.parse::<u32>().is_ok()),
        "and the signature's time: {kept:?}"
    );
}

async fn legacy_upgrade(last: PathBuf) {
    let key =
        std::fs::read_to_string(repo().join("crates/svrngs/tests/upgrade/release-key")).unwrap();
    let point = signing::point(&signing::test_key(SEED));
    assert_eq!(
        hex::encode(point),
        key.trim(),
        "release-key is the point of the seed this test signs with"
    );
    assert_eq!(
        RELEASE_KEYS,
        [point],
        "this build trusts the tests' key alone, as gate.sh builds it"
    );

    // The computer as the last release left it: svrngs in a folder of its
    // own, nothing beside it, the page it came from and what it installed
    // kept.
    let world = tempfile::tempdir().unwrap();
    let (home, data, bin) = (
        world.path().join("home"),
        world.path().join("data"),
        world.path().join("bin"),
    );
    for dir in [&home, &data, &bin] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::copy(&last, bin.join("svrngs")).unwrap();
    let svrngs = as_main::installed_from(world.path(), &bin.join("svrngs"), as_main::build_relay());
    let port = host(site(world.path())).await;
    std::fs::write(data.join(ORIGIN_FILE), format!("http://127.0.0.1:{port}/")).unwrap();
    std::fs::write(data.join(RELEASE_FILE), format!("{}\n", "0".repeat(64))).unwrap();
    let log = world.path().join("svrngs.log");
    let run = |args: &[&str]| {
        let mut c = tokio::process::Command::new(&svrngs);
        c.args(args)
            .env_clear()
            .env("HOME", &home)
            .env("SVRNGS_DIR", &data)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("RUST_LOG", "update=debug,cli=debug")
            .stdin(Stdio::null());
        c
    };

    // The person updates the usual way, with the last release's updater.
    let updated = run(&["update"]).output().await.unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&updated.stdout),
        String::from_utf8_lossy(&updated.stderr)
    );
    assert!(
        updated.status.success() && said.contains("Updated."),
        "{LAST}'s `svrngs update`: {said}"
    );
    let ours = sha256(&std::fs::read(std::env::current_exe().unwrap()).unwrap());
    assert_eq!(
        sha256(&std::fs::read(bin.join("svrngs")).unwrap()),
        ours,
        "this build is in place"
    );
    // What releases after LAST put beside svrngs, and their svrngs at its
    // start; this build puts nothing there.
    let keeper_at = bin.join("svrngs-keeper");
    assert!(
        !keeper_at.exists(),
        "{LAST}'s updater puts svrngs alone in place"
    );
    let release = std::fs::read_to_string(data.join(RELEASE_FILE)).unwrap();

    // svrngs starts, as the login service starts it, and nothing more.
    let out = std::fs::File::create(&log).unwrap();
    let started = run(&[])
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .unwrap();
    let stop = run(&["ask", svrngs_node::surface::STOP_ROUTE, "{}"]).into_std();
    let mut started = Started(started, stop);
    let logged = || std::fs::read_to_string(&log).unwrap_or_default();

    // The svrngs running answers: asked until it does, for up to a minute,
    // as it is still starting when spawned.
    let began = Instant::now();
    let asked = loop {
        let asked = run(&["ask", "/v1/groups"]).output().await.unwrap();
        if asked.status.success() || began.elapsed() > Duration::from_secs(60) {
            break asked;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(
        asked.status.success(),
        "the svrngs running answers: {asked:?}\nits log:\n{}",
        logged()
    );
    assert!(
        started.0.try_wait().unwrap().is_none(),
        "svrngs runs on, not restarted; its log:\n{}",
        logged()
    );
    assert!(
        !keeper_at.exists(),
        "svrngs puts nothing beside itself at its start; its log:\n{}",
        logged()
    );
    assert_eq!(
        std::fs::read_to_string(data.join(RELEASE_FILE)).unwrap(),
        release,
        "the release kept is the one it runs"
    );
    assert!(
        started.0.try_wait().unwrap().is_none(),
        "svrngs still runs; its log:\n{}",
        logged()
    );
}
