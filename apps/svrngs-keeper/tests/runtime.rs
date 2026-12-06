#![allow(clippy::disallowed_methods, reason = "a test dials what it runs, and waits on it")]
//! A card's app is snapshotted, restored and removed: its state the same
//! across a restore, and an app left paused unpaused and removed. The
//! runtime's decisions are judged over tests/fake's podman, so they run
//! anywhere.
//!
//! One test needs podman, the contained test of give's seam with it
//! (docs/CHECKS.md, seam D): that real podman answers the commands the
//! runtime runs as tests/fake answers them. Where podman does not answer,
//! it is never-ran with its reason, a failure of the gate and never a
//! pass. Every container, pod and volume it makes is named
//! `svrngs-test-*` and removed by it.

mod fake;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use svrngs_keeper::card::{Card, HealthTest};
use svrngs_keeper::podman::Podman;
use svrngs_keeper::runtime::{App, Health, Name};

const STANDIN: &str = include_str!("../../give/tests/standin/compose.yaml");

fn podman_here() -> Podman {
    let podman = Podman::default();
    if let Err(why) = podman.run(&["info", "--format", "{{.Host.Security.Rootless}}"]) {
        panic!("never-ran: podman does not answer on this computer, so no card can run here ({why})");
    }
    podman
}

fn scratch(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("give-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn name(test: &str) -> Name {
    Name::new(&format!("svrngs-test-{test}-{}", std::process::id())).unwrap()
}

/// Removes what a test made, however it ends.
struct Removed<'a>(&'a App<'a>);

impl Drop for Removed<'_> {
    fn drop(&mut self) {
        self.0.remove().expect("the test's pod and volumes removed");
    }
}

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET {path} HTTP/1.0\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out.split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default()
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The stand-in run as svrngs's controller runs a card of images: a
/// container of its own, `<name>-<service>`, its door on 127.0.0.1, its
/// state the volume `<name>-<volume>`, its healthcheck the card's, the
/// flags a Mac's launch agent gives `podman run` (svrngs-node
/// keep/render.rs `images_agent`; a Quadlet file names the same on Linux).
fn run_kept(podman: &Podman, card: &Card, name: &Name, at: u16) {
    let (n, s) = (name.as_str(), &card.services[0]);
    let mut args = vec![
        "run".to_string(),
        "--detach".into(),
        format!("--name={n}-{}", s.name),
        format!("--publish=127.0.0.1:{at}:{}/tcp", card.door.port),
        format!("--add-host={}:127.0.0.1", s.name),
    ];
    for m in &s.mounts {
        let v = m.volume.as_ref().map(|v| format!("{n}-{v}:")).unwrap_or_default();
        args.push(format!("--volume={v}{}", m.target.as_str()));
    }
    args.extend(s.user.iter().map(|u| format!("--user={u}")));
    if let Some(h) = &s.health {
        let test = match &h.test {
            HealthTest::Exec(words) => serde_json::to_string(words).unwrap(),
            HealthTest::Shell(line) => line.clone(),
        };
        args.extend([
            format!("--health-cmd={test}"),
            format!("--health-interval={}ms", h.interval.as_millis()),
            format!("--health-retries={}", h.retries),
        ]);
    }
    args.extend(["--".into(), s.image.as_str().into()]);
    args.extend(s.command.iter().flatten().cloned());
    podman
        .run(&args.iter().map(String::as_str).collect::<Vec<_>>())
        .unwrap();
}

/// The stand-in as Keeper and Give ran one before the controller: a pod
/// of its name, its door published there, its service a container in it
/// with its state mounted. One a computer may still hold, so a snapshot
/// pauses it and a removal unpauses it (runtime.rs `unpause`).
fn run_in_pod(podman: &Podman, card: &Card, name: &Name, at: u16) {
    let (n, s) = (name.as_str(), &card.services[0]);
    let publish = format!("127.0.0.1:{at}:{}/tcp", card.door.port);
    podman
        .run(&["pod", "create", "--name", n, "--publish", &publish])
        .unwrap();
    let container = format!("{n}-{}", s.name);
    let mut args = vec!["run", "--detach", "--pod", n, "--name", &container];
    let mounts: Vec<String> = (s.mounts.iter())
        .filter_map(|m| Some((m.volume.as_ref()?, m.target.as_str())))
        .map(|(v, at)| format!("type=volume,source={n}-{v},destination={at}"))
        .collect();
    for m in &mounts {
        args.extend(["--mount", m]);
    }
    args.extend(s.user.iter().flat_map(|u| ["--user", u.as_str()]));
    args.extend(["--", s.image.as_str()]);
    args.extend(s.command.iter().flatten().map(String::as_str));
    podman.run(&args).unwrap();
}

/// Until every service is healthy, asked each second, for as long as
/// compose would wait: its `start_period` and then `retries` intervals.
fn healthy(app: &App, card: &Card) {
    let patience = (card.services.iter())
        .filter_map(|s| s.health.as_ref())
        .map(|h| h.start_period + h.interval * h.retries)
        .max()
        .unwrap_or_default();
    let began = Instant::now();
    loop {
        match app.health().unwrap() {
            Health::Healthy => return,
            Health::Exited { service, code } => panic!("{service} stopped, exit {code}"),
            Health::Starting { service } if began.elapsed() >= patience => {
                panic!("{service} was not healthy within {patience:?}")
            }
            Health::Starting { .. } => std::thread::sleep(Duration::from_secs(1)),
        }
    }
}

/// Real podman keeps the stand-in as the runtime asks and as tests/fake
/// answers: run as the controller runs it and healthy, snapshotted whole
/// (its card version named), stopped and gone, restored the same, run
/// again from the state it had, its own folder still its user's. Run in a
/// pod as Keeper and Give ran one, a snapshot pauses it and leaves it
/// running; left paused by a keeper killed in a snapshot's pause, whole
/// (the pod "Paused") or half, killed inside `pod pause` itself (the pod
/// "Degraded"), podman's `pod rm` refuses it ("cannot remove container …
/// as it is paused", podman 6.0.1), and the runtime still removes it.
#[test]
fn the_stand_in_keeps_its_state_across_a_restore() {
    let podman = podman_here();
    let card = Card::parse(STANDIN).unwrap();
    let app = App::new(&podman, &card, name("keep"));
    let _removed = Removed(&app);
    let (dir, at) = (scratch("keep"), free_port());
    let web = format!("{}-web", name("keep").as_str());
    podman.run(&["pull", card.services[0].image.as_str()]).unwrap();
    run_kept(&podman, &card, &name("keep"), at);
    healthy(&app, &card);
    let first = get(at, "/starts");
    assert_eq!(first.lines().count(), 1, "{first}");

    let snapshot = app.snapshot_at(&dir, svrngs_keeper::runtime::stamp).unwrap();
    assert!(snapshot.dir.join("data.tar").is_file());
    let named = std::fs::read_to_string(snapshot.dir.join("card")).unwrap();
    assert_eq!(named, card.version, "the snapshot names the card version that wrote it");
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 1, "only the whole snapshot, no partial one: {left:?}");
    println!("snapshot: {:?}, paused {:?}", snapshot.copies, snapshot.paused);

    // Stopped as its unit stops it: the container goes with the stop.
    podman.run(&["stop", "--time", "10", &web]).unwrap();
    podman.run(&["rm", &web]).unwrap();
    assert!(
        !podman.answers(&["container", "exists", &web]).unwrap(),
        "stopped is gone"
    );
    app.restore(&snapshot.dir).unwrap();
    run_kept(&podman, &card, &name("keep"), at);
    healthy(&app, &card);
    let again = get(at, "/starts");
    assert_eq!(
        again.lines().count(),
        2,
        "the first start's line kept, the second's added, by its own user: {again}"
    );
    assert!(again.starts_with(&first), "{first} then {again}");
    app.remove().unwrap();

    let pod = name("keep");
    for pause in ["pod", "web"] {
        run_in_pod(&podman, &card, &pod, free_port());
        if pause == "pod" {
            app.snapshot_at(&dir, svrngs_keeper::runtime::stamp).unwrap();
            let state = podman.run(&["pod", "inspect", "--format", "{{.State}}", pod.as_str()]);
            assert_eq!(state.unwrap(), "Running", "a snapshot's pause is undone");
            podman.run(&["pod", "pause", pod.as_str()]).unwrap();
        } else {
            podman.run(&["pause", &web]).unwrap();
        }
        let refused = podman.run(&["pod", "rm", pod.as_str()]);
        let state = podman.run(&["pod", "inspect", "--format", "{{.State}}", pod.as_str()]);
        let paused = if pause == "pod" { "Paused" } else { "Degraded" };
        assert_eq!(state.unwrap(), paused, "the plant: paused by {pause}");
        assert!(
            refused.is_err(),
            "podman refuses the app paused by {pause}, as tests/fake does"
        );
        (app.remove()).unwrap_or_else(|e| panic!("an app paused by {pause} is removed: {e}"));
        gone(&podman, &pod);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn gone(podman: &Podman, name: &Name) {
    assert!(
        !podman.answers(&["pod", "exists", name.as_str()]).unwrap(),
        "{} left a pod",
        name.as_str()
    );
    let volumes = podman
        .run(&[
            "volume",
            "ls",
            "--quiet",
            "--filter",
            &format!("name={}", name.as_str()),
        ])
        .unwrap();
    assert_eq!(volumes, "", "{} left volumes", name.as_str());
}

/// The stand-in, run in a pod over a podman that answers as podman does,
/// and its snapshot.
fn kept<'a>(podman: &'a Podman, card: &'a Card, test: &str) -> (App<'a>, svrngs_keeper::runtime::Snapshot, PathBuf) {
    let app = App::new(podman, card, name(test));
    let dir = scratch(test);
    run_in_pod(podman, card, &name(test), 40000);
    healthy(&app, card);
    let snapshot = app.snapshot_at(&dir, fake::stamp).unwrap();
    (app, snapshot, dir)
}

/// A copy is started only by the card version that wrote it (GIVE.md §4):
/// a snapshot naming another version is refused before podman is asked
/// anything, so the state the app has stays as it is.
#[test]
fn a_copy_another_card_version_wrote_is_refused() {
    let (fake, card) = (Arc::new(fake::Podman::default()), Card::parse(STANDIN).unwrap());
    let podman = Podman::by(fake.clone());
    let (app, snapshot, dir) = kept(&podman, &card, "version-fake");
    let named = std::fs::read_to_string(snapshot.dir.join("card")).unwrap();
    assert_eq!(named, card.version, "the snapshot names the card version that wrote it");
    std::fs::write(snapshot.dir.join("card"), "another").unwrap();
    let asked = fake.said();
    let refused = app.restore(&snapshot.dir).unwrap_err().to_string();
    assert!(
        refused.contains("another version of its card wrote it") && refused.contains(&card.version),
        "{refused}"
    );
    assert_eq!(fake.said(), asked, "podman asked nothing, so the state is untouched");
    app.remove().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// An app a keeper left paused, whole (killed in a snapshot's pause) or
/// half (killed inside `pod pause`, the pod "Degraded"), is unpaused, then
/// removed: podman's `pod rm` refuses a pod with a paused container
/// (tests/fake answers so, and
/// `the_stand_in_keeps_its_state_across_a_restore` holds podman to it).
#[test]
fn a_paused_app_is_unpaused_then_removed() {
    let (fake, card) = (Arc::new(fake::Podman::default()), Card::parse(STANDIN).unwrap());
    let podman = Podman::by(fake.clone());
    let app = App::new(&podman, &card, name("paused-fake"));
    let pod = name("paused-fake").as_str().to_string();
    let web = format!("{pod}-web");
    for pause in ["pod", "web"] {
        run_in_pod(&podman, &card, &name("paused-fake"), 40000);
        match pause {
            "pod" => podman.run(&["pod", "pause", &pod]).unwrap(),
            _ => podman.run(&["pause", &web]).unwrap(),
        };
        let state = podman.run(&["pod", "inspect", "--format", "{{.State}}", &pod]).unwrap();
        assert_eq!(state, if pause == "pod" { "Paused" } else { "Degraded" });
        let asked = fake.said().len();
        (app.remove()).unwrap_or_else(|e| panic!("an app paused by {pause} is removed: {e}"));
        let said = &fake.said()[asked..];
        assert!(said.contains(&format!("unpause {web}\n")), "unpaused first: {said}");
        assert!(!podman.answers(&["pod", "exists", &pod]).unwrap(), "removed: {said}");
    }
    assert_eq!(fake.pods(), Vec::<String>::new());
    assert_eq!(fake.volumes(), Vec::<String>::new());
}
