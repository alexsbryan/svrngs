//! The demo scenes played end to end (capability-scenes; operator, 2026-10-23), each person a real svrngs in a real
//! browser, in check.sh's "scenes" step.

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
// people.rs's, as xenia's is its own.
use as_main::fresh;
// The one helper that proves a request as home/session-worker.js does,
// for what a scene writes before a person's browser arrives (people.rs).
#[path = "../../../svrngs-node/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;
// Where llama-server and the model are, for the scene that runs one.
#[path = "../../../svrngs-node/tests/common/model.rs"]
mod model;
#[path = "../../../svrngs-node/tests/common/podman.rs"]
mod podman;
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

/// A scene played once in `target/scenes/<scene>-chromium`: each person in their device's engine, computers Chromium
/// and phones WebKit as an iPhone.
macro_rules! scene {
    ($(#[$doc:meta])* $test:ident => $body:block) => {
        $(#[$doc])*
        mod $test {
            use $crate::harness::Engine;
            #[tokio::test(flavor = "multi_thread")]
            async fn chromium() $body
        }
    };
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
// Events (svrn-docs rings/demo/events.md): a dinner for two groups, each its own answers.
mod events;
// House rules (svrn-docs rings/demo/house-rules.md): a rule agreed holds after one leaves.
mod house_rules;
// Grapevine (svrn-docs rings/demo/grapevine.md): an ask carried a ring away, sealed replies.
mod grapevine;
// Grapevine's step 12 alone (redial.rs): a computer restarted while another
// keeps a connection to it, reached within a restart's bound.
mod redial;
// Doc (apps/doc): two editors converge, each line noted as its writer's.
mod doc;
// The group's life (svrn-docs rings/demo/c.md): a link, a phone, a removal, a lid shut.
mod life;
// Keeping a group handed on: a hand-on, its Accept on a home page, a leave.
mod keeping;
// Films (svrn-docs rings/demo/a.md): two people stream Sam's lent Jellyfin at once, each as themselves.
mod films;
// The model and film's shared HTTP counts, before and after their lender restarts.
mod usage;
// House access demo 1 (svrn-docs rings/current/HOUSE_ACCESS_RIGOR.md §1): a stock server lent with an allowance each.
mod media;
// House access demo 2 (svrn-docs rings/current/HOUSE_ACCESS_RIGOR.md §2): a real model lent with tokens and conditions.
mod inference;
// House access demo 3 (svrn-docs rings/current/HOUSE_ACCESS_RIGOR.md §3): a printer's commands approved by a house too.
mod airlock;
// Movie night (svrn-docs rings/demo/b.md): a newcomer from the link to the film on a TV.
mod night;
// Movie Night (apps/movie-night): a newcomer searches a friend's films.
mod movie_night;
// HolyArrs: request, approval, real download/import, discovery and the stream.
mod holyarrs;
// The pantry (apps/pantry): friends' models and tools, found by protocol.
mod pantry;
// Ports (svrn-docs rings/demo/factorio.md, svrn-docs rings/demo/minecraft.md): each presses Play, bytes cross.
mod ports;
// Give, scene 1 (apps/give): Cy starts an app for the group, Bo opens it.
mod give;
// Give, scene 3: Cy moves it to Bo's computer, its state with it.
mod give_move;
// Give, scenes 4 and 5: Bo's computer gone, Dee keeps it; Bo's back.
mod give_gone;
// Magnets (apps/magnets): a sentence in a group of one, kept across a restart.
mod magnets;
// Borrow (svrn-docs rings/demo/lending-club.md): a library lends its model to two groups by a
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
// The changelog's pictures of V1.19.0, each played only by pictures.sh.
mod pictures;

/// svrngs itself, as each person's computer runs it ([`svrngs`]).
#[test]
#[ignore = "a process of its own: each of a scene's people runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

/// The scenes' `svrngs` script at the harness's TLS relay, not as_main.rs's plain one: a phone's page over TLS reaches
/// only a TLS relay.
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

/// Where every person's svrngs meets as its build's relay, whichever build: the browser harness's relay, started once
/// on its own runtime and kept.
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
