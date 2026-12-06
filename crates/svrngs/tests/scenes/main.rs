//! The demo scenes, played (capability-scenes; the operator, 2026-10-23:
//! "Part of what keeps the platform accountable is that it keeps
//! supporting these use cases with hi fidelity"): each scene of `demo/`
//! end to end, every person a `svrngs` of this build with a `HOME` of
//! their own ([`people`]), in the scene's group, through the real door,
//! relay and record, in Playwright's Chromium and in its WebKit as an
//! iPhone. Each scene says, in its own words, what each person sees, and
//! the one invariant it relies on. `scripts/check.sh` runs this binary
//! in its "scenes" step, each scene's verdict on its own line.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "../../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
#[path = "../../../svrngs-node/tests/browser/drive.rs"]
mod drive;
mod people;
// Each person's svrngs, this binary run as `main` meeting at a relay on
// 127.0.0.1 (people.rs `program`; docs/CHECKS.md harness 8).
#[path = "../common/as_main.rs"]
mod as_main;
// The one helper that proves a request as home/session-worker.js does,
// for what a scene writes before a person's browser arrives (people.rs).
#[path = "../../../svrngs-node/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;
// Where llama-server and the model are, for the scene that runs one.
#[path = "../../../svrngs-node/tests/common/model.rs"]
mod model;
#[path = "../../../svrngs-node/tests/common/timing.rs"]
mod timing;
// A person's computer of their own, on Linux, where a scene's people keep
// a group's apps (people.rs `Scene::keeps_apps`): acceptance's.
#[cfg(target_os = "linux")]
#[path = "../acceptance/linux.rs"]
#[allow(
    dead_code,
    reason = "acceptance's whole boundary: a scene boots, keeps svrngs, cuts power and reads a pid"
)]
mod linux;
#[cfg(target_os = "linux")]
#[path = "../acceptance/os.rs"]
#[allow(
    dead_code,
    reason = "acceptance's whole boundary: a scene boots, keeps svrngs, cuts power and reads a pid"
)]
mod os;

/// A scene played once, in its place, `target/scenes/<scene>-chromium`,
/// by the name the gate's "scenes" step reads its tests by: each person in the engine their device is, a
/// computer's browser Chromium and a phone WebKit as an iPhone
/// (`Browsers::driven`, each person's engine). Until 2026-10-25 a scene was
/// played a second time with every computer in WebKit too; the operator:
/// each page in the engine it stands for, "we can't be so maximalist here".
macro_rules! scene {
    ($(#[$doc:meta])* $test:ident) => {
        $(#[$doc])*
        mod $test {
            use $crate::harness::Engine;
            #[tokio::test(flavor = "multi_thread")]
            async fn chromium() {
                super::$test(Engine::Chromium).await
            }
        }
    };
}

// Money (apps/expenses): a split, a settle, another's correction.
mod money;
// A beginner's folder app: private trial, sharing, phone write, update and removal.
mod creator;
// Events (demo/events.md): a dinner for two groups, each its own answers.
mod events;
// House rules (demo/house-rules.md): a rule agreed holds after one leaves.
mod house_rules;
// Grapevine (demo/grapevine.md): an ask carried a ring away, sealed replies.
mod grapevine;
// Grapevine's step 12 alone (redial.rs): a computer restarted while another
// keeps a connection to it, reached within a restart's bound.
mod redial;
// Doc (apps/doc): two editors converge, each line noted as its writer's.
mod doc;
// The group's life (demo/c.md): a link, a phone, a removal, a lid shut.
mod life;
// Keeping a group handed on: a hand-on, its Accept on a home page, a leave.
mod keeping;
// Films (demo/a.md): two people stream Sam's lent Jellyfin at once, each as themselves.
mod films;
// Movie night (demo/b.md): a newcomer from the link to the film on a TV.
mod night;
// Movie Night (apps/movie-night): a newcomer searches a friend's films.
mod movie_night;
// HolyArrs: request, approval, real download/import, discovery and the stream.
mod holyarrs;
// The pantry (apps/pantry): friends' models and tools, found by protocol.
mod pantry;
// Ports (demo/factorio.md, demo/minecraft.md): each presses Play, bytes cross.
mod ports;
// Give, scene 1 (apps/give): Cy starts an app for the group, Bo opens it.
mod give;
// Give, scene 3: Cy moves it to Bo's computer, its state with it.
mod give_move;
// Give, scenes 4 and 5: Bo's computer gone, Dee keeps it; Bo's back.
mod give_gone;
// Magnets (apps/magnets): a sentence in a group of one, kept across a restart.
mod magnets;
// Borrow (demo/lending-club.md): a library lends its model to two groups by a
// link each, and stops one while both use it.
mod borrow;
// I'm using it (svrn-docs LENDER_HOLD §6): Lin holds her lend; others wait,
// what was open is cut after its grace, and it is shared again by itself.
mod hold;
// Mixed (APP_STATE §11, W5): the last release and this build in one group.
mod mixed;
// Mixed record: v1.17.1 and this build agree on who stands after the cuts,
// whatever `v` a cut's line stated on its way.
mod mixed_record;
// The canonical group gate (canonical/gate.sh): this build and the last
// release read each other's lends, as computers and as pages.
#[path = "../canonical/lends.rs"]
mod canonical;
// A group of three: "not listed yet" clears by itself.
mod unheard;
// A newcomer (V1.17.0): pastes a short address, then plays on his own port.
mod newcomer;

/// svrngs itself, as each person's computer runs it ([`svrngs`]).
#[test]
#[ignore = "a process of its own: each of a scene's people runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

/// The scenes' svrngs (people.rs `program`): a program named `svrngs` that
/// runs [`svrngs_here`] at this binary's build relay, made once
/// (as_main.rs `installed_at`). A script, so the relay is named whatever
/// environment a scene clears, a computer's user manager keeps the same
/// svrngs (people.rs `Scene::keeps_apps`), and HolyArrs's driver runs it
/// off the `PATH` or by its path. Then libtest's two lines, which
/// it prints before svrngs's own.
///
/// The build relay is the browser harness's (harness.rs `relay`), on
/// 127.0.0.1 behind its TLS front, not as_main.rs's plain one: a link
/// carries its issuer's home relay first (svrngs-core relay.rs `carried`),
/// and a phone's page over TLS reaches a relay over TLS alone. At
/// as_main.rs `build_relay`, every phone that joined failed ("A TLS error
/// caused the secure connection to fail", creator.rs:155, events.rs:134),
/// as their computers' home relay had been n0's until then.
fn svrngs() -> (std::path::PathBuf, &'static [&'static str]) {
    static MADE: std::sync::OnceLock<(tempfile::TempDir, std::path::PathBuf)> =
        std::sync::OnceLock::new();
    let (_, svrngs) = MADE.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let svrngs = as_main::installed_at(dir.path(), build_relay());
        (dir, svrngs)
    });
    (svrngs.clone(), &as_main::HEADER)
}

/// Where every person's svrngs meets as its build's relay, whichever build
/// it runs ([`svrngs`]; mixed.rs's last release): the browser harness's
/// relay, started once on a runtime of its own and kept until the binary
/// ends.
fn build_relay() -> &'static str {
    static AT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    AT.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let relay = harness::relay().await;
                tx.send(harness::relay_url(&relay)).unwrap();
                std::future::pending::<()>().await;
            });
        });
        rx.recv().expect("the build's relay said where it is")
    })
}
