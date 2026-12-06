// SPDX-License-Identifier: AGPL-3.0-or-later
//! **An existing install reaches a complete new one by its usual path,
//! with no step more** (DESIGN §7, "A computer updates only from a signed
//! release"): a computer running the last release, [`LAST`], its own test
//! binary as its `main` (common/as_main.rs `installed_from`, as the mixed
//! scene runs it), in a folder of its own as `install.sh` leaves svrngs,
//! with `release` the hash of what it installed. Its own updater, `svrngs
//! update`, reads a page on 127.0.0.1 whose signed release is this build:
//! this test binary as `svrngs`, the one program a release holds
//! (update.rs `PROGRAM`), signed by the tests' key, which both builds
//! trust in place of the release key, as a fork pins its own (gate.sh).
//! [`LAST`]'s updater puts svrngs in place, as it does on people's
//! computers. Then svrngs starts, as the login service starts it, and with
//! no step from the person svrngs answers and runs on, with nothing put
//! beside it: svrngs keeps programs running itself, so svrngs alone is the
//! whole release. Planted, watched failing: this build's start writing
//! `svrngs-keeper` beside the svrngs it runs (update.rs `complete`), as
//! the start of a release that held Keeper put it there.
//!
//! Run by name in scripts/check.sh's "upgrade" step, through gate.sh,
//! which makes the last release's binary and builds this one trusting the
//! tests' key; anything gate.sh makes that is missing fails here, naming
//! it.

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
#[path = "../common/release.rs"]
mod release;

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

/// The page's release of this build: its tarball of this test binary as
/// `svrngs`, the sums naming it, and their signature by the tests' key,
/// made now, after both builds' commits.
fn site(dir: &Path) -> PathBuf {
    release::signed(dir, &std::env::current_exe().unwrap(), SEED)
}

/// svrngs as the login service started it, stopped when the test ends.
struct Started(tokio::process::Child);
impl Drop for Started {
    fn drop(&mut self) {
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

/// **This build's `svrngs update` puts a signed release in place and runs
/// it** (INTERFACE §9 item 1; svrn-docs CONTRACT_COVERAGE_CLI_2026-11-29.md,
/// `cli.update.restarts-onto-new`): this build's shipped binary in a folder
/// of its own, as install.sh puts it, trusting the tests' key alone
/// (gate.sh), updates from a page on 127.0.0.1 whose release, signed by
/// that key, holds a `svrngs` that writes down how it was run. The
/// download is checked against the signed sums, svrngs is put in place
/// and nothing beside it, `release` keeps the tarball's hash and the
/// signature's time, and the new svrngs runs as `svrngs restart` over the
/// same data dir, in the update's own process (the exit is the new one's).
/// What a refused release and a silent page do: tests/updating.rs.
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
    let mut started = Started(started);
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
