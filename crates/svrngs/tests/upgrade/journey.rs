//! A first group and its first lend survive the normal home-page update.
//! Each journey runs in both engines (harness.rs `in_both_engines!`): a
//! computer's home page is Chromium's or, on a Mac, Safari's, so WebKit's
//! is opened as Desktop Safari (web/tests/page.mjs `launch`'s `device`).
use super::{as_main, host, repo, sha256, site, tarball, ORIGIN_FILE, RELEASE_FILE};
use crate::harness::Engine;
use std::path::PathBuf;
use std::time::Duration;

in_both_engines!(friends_keep_using_their_first_group_across_a_home_update);
async fn friends_keep_using_their_first_group_across_a_home_update(engine: Engine) {
    let previous =
        PathBuf::from(std::env::var_os("SVRNGS_TEST_PREVIOUS").expect("run upgrade/gate.sh"));
    journey(previous, "update", engine).await;
}

in_chromium!(
    /// **The last release's own `svrngs update`, typed in a Terminal,
    /// restarts svrngs by its login entry onto this build, and the group,
    /// its files and Bo's bookmark to Sam's lend work after**: Sam's
    /// svrngs, the last release's, kept by
    /// a login entry written as that release's login.rs `keep` wrote it,
    /// launchctl and systemctl stubbed as the login service
    /// (web/tests/upgrade-journey.mjs `cli`); its `svrngs update` puts this
    /// build in place and execs this build's `svrngs restart`, which asks
    /// the login service, once, to restart svrngs, and says it runs. The
    /// update is the command's, not the page's, so one engine says it.
    /// Plant: cli.rs `restart` with `keeps` false, so an entry over this
    /// data dir is passed over and svrngs is started by hand: the login
    /// service is never asked to restart it.
    the_last_release_s_own_svrngs_update_restarts_it_by_its_login_entry
);
async fn the_last_release_s_own_svrngs_update_restarts_it_by_its_login_entry(engine: Engine) {
    journey(previous(), "cli", engine).await;
}

in_chromium!(
    /// **A program lent on the last release, started again right after the
    /// update and before any request reaches it, stays open**: as in the
    /// home-page journey, but the menu Sam lent and approved on the last
    /// release stops before Try again and starts again, the same program
    /// on the same port, once the page is home (web/tests/upgrade-journey.mjs
    /// `restarted`); Bo's bookmark opens it with the same identity. The
    /// approval the last release wrote names no program to follow
    /// (lend.rs `Follows`, recorded only at a first request or list,
    /// door/bound.rs `followed`), so this is the seamless case. Not yet
    /// run: by door/bound.rs `judged`, such a lend held for another
    /// program is re-approved only where it `follows`, which it does not
    /// yet, so today's code may hold it, which this says. The door's
    /// decision is the engine's alike, so one engine says it.
    a_lent_program_started_again_right_after_the_update_stays_open
);
async fn a_lent_program_started_again_right_after_the_update_stays_open(engine: Engine) {
    journey(previous(), "restarted", engine).await;
}

in_both_engines!(this_build_can_make_join_and_use_a_first_group);
async fn this_build_can_make_join_and_use_a_first_group(engine: Engine) {
    journey(std::env::current_exe().unwrap(), "fresh", engine).await;
}

in_chromium!(
    /// **A svrngs started by hand, which nothing starts again, becomes the
    /// one its home page's Update puts in its place** (svrngs-node update.rs
    /// `replaced`, cli.rs `again`): Sam's svrngs on this build, started by
    /// `svrngs restart` with no login entry (cli.rs `BY_HAND`), takes the
    /// signed release from the home page's Update; the same process, by
    /// exec, holds the data dir again, and the group, its files and Bo's bookmark to Sam's lend work after, as in
    /// the journey (web/tests/upgrade-journey.mjs `by-hand`). Planted,
    /// watched failing: `again` returning without its exec, which left no
    /// svrngs running.
    a_svrngs_started_by_hand_becomes_the_one_its_update_puts_in_place
);
async fn a_svrngs_started_by_hand_becomes_the_one_its_update_puts_in_place(engine: Engine) {
    journey(std::env::current_exe().unwrap(), "by-hand", engine).await;
}

/// `mode`: `fresh` is first use alone; `update` and `by-hand` then take
/// the home page's Update, Sam's svrngs started by a supervisor that
/// starts it again on exit 75, or by `svrngs restart`, which nothing does;
/// `cli` takes `svrngs update` in a Terminal, Sam's svrngs kept by its
/// login entry; `restarted` is `update` with Sam's lent menu stopped
/// across it and started again after.
async fn journey(previous: PathBuf, mode: &str, engine: Engine) {
    let world = tempfile::tempdir().unwrap();
    let update = mode != "fresh";
    let page = if update {
        site(world.path())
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
        .arg(mode)
        .arg(engine.as_str())
        .current_dir(repo())
        .kill_on_drop(true);
    let ran = tokio::time::timeout(Duration::from_secs(210), browser.output())
        .await
        .expect("the first-run update journey did not finish within 210 s")
        .expect("Node starts the first-run update journey");
    assert!(
        ran.status.success(),
        "first-run journey in {engine:?} with {}: {}\n{}",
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
    // The previous release's updater put the release's svrngs-keeper beside
    // svrngs (packaging/svrngs-keeper); this build's start removes it.
    let keeper = world.path().join("sam/.local/bin/svrngs-keeper");
    assert!(
        !keeper.exists(),
        "{} is left beside svrngs",
        keeper.display()
    );
    assert_eq!(
        installed("bo"),
        sha256(&std::fs::read(previous).unwrap()),
        "the friend's computer is still on the previous release"
    );
}

in_both_engines!(
    /// **A friend joins by the group's line, and both their home pages show
    /// the group and its lend with no reload by hand** (web/tests/
    /// upgrade-joined.mjs): the one the line opens, and the one left open from
    /// before, after svrngs is stopped, put in place again, the link joined
    /// and svrngs started, as install.sh does, and the person's window comes
    /// back in front of the Terminal they pasted it in. Red before
    /// ui/view.js `onBack`: the page left open said "You're in no group yet"
    /// until a reload, as it read again only on `visibilitychange`.
    a_friend_joins_by_the_line_and_the_page_left_open_shows_it
);
async fn a_friend_joins_by_the_line_and_the_page_left_open_shows_it(engine: Engine) {
    let ours = std::env::current_exe().unwrap();
    joined("line", &ours, &["opened", "left"], engine).await;
}

in_both_engines!(
    /// The same line taken from the last release: the page it opens shows the
    /// group and its lend. The page left open runs the last release's script,
    /// which no build after it changes, so it is recorded, not asserted.
    a_friend_on_the_last_release_joins_by_the_line_with_no_reload
);
async fn a_friend_on_the_last_release_joins_by_the_line_with_no_reload(engine: Engine) {
    joined("line", &previous(), &["opened"], engine).await;
}

in_both_engines!(
    /// **A friend who joined on the last release, from their home page, sees
    /// the group there once their svrngs restarts on this build**, the page
    /// left open across the restart, with no reload by hand.
    a_friend_who_joined_on_the_last_release_sees_it_after_the_update
);
async fn a_friend_who_joined_on_the_last_release_sees_it_after_the_update(engine: Engine) {
    joined("form", &previous(), &["joined", "left"], engine).await;
}

in_both_engines!(
    /// **A home page left open across this build's `svrngs update` shows the
    /// group again by itself** (INTERFACE §9 item 1, the browser half): Bo, on
    /// this build, joins from the page, which shows the group; Bo takes `svrngs
    /// update` in a Terminal from the page the world serves (upgrade/main.rs
    /// `site`, signed by the tests' key), which puts the release in place and
    /// execs its `svrngs restart`, stopping the svrngs running and starting
    /// the new one apart from the terminal; the page left open, its window
    /// back in front, lists the group and Sam's menu with no reload by hand,
    /// and `release` keeps the page's tarball's hash.
    a_home_page_left_open_comes_back_after_svrngs_update
);
async fn a_home_page_left_open_comes_back_after_svrngs_update(engine: Engine) {
    let ours = std::env::current_exe().unwrap();
    let world = joined("update", &ours, &["joined", "left"], engine).await;
    let page = world.path().join("site/get").join(tarball());
    let release = std::fs::read_to_string(world.path().join("bo/.svrngs").join(RELEASE_FILE));
    let want = sha256(&std::fs::read(page).unwrap());
    assert_eq!(
        release.unwrap().lines().next(),
        Some(want.as_str()),
        "the release put in place is kept"
    );
}

fn previous() -> PathBuf {
    PathBuf::from(std::env::var_os("SVRNGS_TEST_PREVIOUS").expect("run upgrade/gate.sh"))
}

/// Sam on this build makes a group and lends; Bo, on `bo`, joins by
/// `order`, ending on this build; each page in `pages` shows both, in
/// `engine`. The world, whose page serves this build's release where
/// `order` updates.
async fn joined(
    order: &str,
    bo: &std::path::Path,
    pages: &[&str],
    engine: Engine,
) -> tempfile::TempDir {
    let world = tempfile::tempdir().unwrap();
    let page = match order {
        "update" => site(world.path()),
        _ => world.path().join("site"),
    };
    std::fs::create_dir_all(page.join("get")).unwrap();
    let port = host(page).await;
    let origin = format!("http://127.0.0.1:{port}/");
    let relay = as_main::build_relay();
    let ours = std::env::current_exe().unwrap();
    for (name, exe) in [("sam", ours.as_path()), ("bo", bo)] {
        let home = world.path().join(name);
        let bin = home.join(".local/bin");
        let data = home.join(".svrngs");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::copy(exe, bin.join("svrngs")).unwrap();
        let launcher = home.join("launcher");
        std::fs::create_dir(&launcher).unwrap();
        as_main::installed_from(&launcher, &bin.join("svrngs"), relay);
        std::fs::write(data.join(ORIGIN_FILE), &origin).unwrap();
        std::fs::write(data.join(RELEASE_FILE), format!("{}\n", "0".repeat(64))).unwrap();
    }
    let ran = tokio::process::Command::new("node")
        .arg("web/tests/upgrade-joined.mjs")
        .arg(world.path())
        .arg(&ours)
        .arg(order)
        .arg(engine.as_str())
        .current_dir(repo())
        .kill_on_drop(true)
        .output();
    let ran = tokio::time::timeout(Duration::from_secs(240), ran)
        .await
        .expect("the joined journey finishes within 240 s")
        .expect("Node starts the joined journey");
    let said = String::from_utf8_lossy(&ran.stdout);
    eprintln!("{said}\n{}", String::from_utf8_lossy(&ran.stderr));
    let seen: serde_json::Value = serde_json::from_str(said.trim()).expect("one JSON line");
    for page in pages {
        assert!(
            seen[page]["listed"].is_number() && seen[page]["lent"].is_number(),
            "the {page} page in {engine:?} shows the group and its lend with no reload: {seen:#}"
        );
    }
    world
}
