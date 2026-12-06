// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Mac's executor against its real launchd and Podman's machine: a
//! program of images kept, answering, stopped and removed through the plan,
//! as the loop does it. Run by name by check.sh's `mac images`, never in
//! the tests step: it makes a launch agent of its own label and a container.
//! Beside it, run in the tests step, what a stand-in `podman` that runs as
//! root leaves running: nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::*;
use crate::keep::{
    plan, record, Applied, Boot, Images, Kind, Origin, Program, Record, Rules, Want,
};

/// busybox, by the digest this Mac's Podman pulled (`podman image
/// inspect`, 2026-12-04), its httpd answering on the door.
const CARD: &str = "services:\n  web:\n    image: docker.io/library/busybox@sha256:365a051f12e05767b598e643676f14a450fb678a75ccf2beb0052c95d5c73b83\n    ports: [80:80/tcp]\n    command: [httpd, -f, -p, '80']\nx-svrngs:\n  title: web\n  about: A page\n  door: { port: 80, protocol: http }\n  state: []\n";

/// What the guard leaves of the test's agent: nothing, whatever failed.
struct Gone<'a>(&'a Launchd, Name);
impl Drop for Gone<'_> {
    fn drop(&mut self) {
        let kind = Kind::Agent;
        let _ = (self.0).apply(&Effect::Remove {
            name: self.1.clone(),
            kind,
        });
    }
}

/// Plans and does until nothing is left, as the loop does.
fn settle(os: &Launchd, intent: &Intent, applied: &mut BTreeMap<Name, Applied>) {
    for _ in 0..6 {
        let names: BTreeSet<Name> = intent.keys().chain(applied.keys()).cloned().collect();
        let observed = os
            .observe(intent, &names)
            .expect("launchd and Podman are read");
        let effects = plan(intent, &observed, applied);
        if effects.is_empty() {
            return;
        }
        for effect in &effects {
            os.apply(effect)
                .unwrap_or_else(|why| panic!("{effect:?}: {why}"));
            let Some(name) = effect.name() else { continue };
            match record(applied.get(name), effect) {
                Record::Now(now) => drop(applied.insert(name.clone(), now)),
                Record::Gone => drop(applied.remove(name)),
                Record::Same => {}
            }
        }
    }
    panic!("not settled in six rounds");
}

/// Waits, a hang guard only, until `done`: two minutes of looks.
fn until(what: &str, done: impl Fn() -> bool) {
    let looked = (0..480).find(|_| {
        std::thread::sleep(Duration::from_millis(250));
        done()
    });
    assert!(looked.is_some(), "{what}: not within the hang guard");
}

/// **A program of images on a Mac is kept by its agent, in Podman's
/// machine** (keep.rs `kind`): written, its image pulled, started; it alone
/// answers on its port, through gvproxy ([`Launchd::answers`]); stopped,
/// no container of it is left in the machine, so none holds its volumes,
/// and its port is free; removed, its agent and its container are gone.
/// Planted, watched failing: `out` booting the agent out alone (its
/// container still up once stopped). For the seat to plant and watch
/// failing: `--rm` dropped from the agent's run (render.rs
/// `images_agent`), which leaves the container behind.
#[test]
#[ignore = "run by name by scripts/check.sh: mac images, on a Mac with Podman's machine running; it makes a launch agent"]
fn a_program_of_images_is_kept_by_its_agent_in_podman_s_machine() {
    let dir = tempfile::tempdir().unwrap();
    let mut os = Launchd::here().unwrap();
    os.folder = dir.path().join("LaunchAgents");
    os.agents.labels = format!("test.svrngs-keep-{}.", std::process::id());
    os.agents.logs = dir.path().join("logs").to_string_lossy().into_owned();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let name = Name::new("web").unwrap();
    let card = crate::keep::Card::parse(CARD).unwrap();
    let program = |want| Program {
        source: Source::Images {
            images: Images::of(card.clone(), port, false).unwrap(),
            from: None,
            when_stopped: None,
        },
        rules: Rules::default(),
        boot: Boot::AtLogin,
        want,
        origin: Origin("test".into()),
    };
    let _gone = Gone(&os, name.clone());
    let mut applied = BTreeMap::new();

    settle(
        &os,
        &Intent::from([(name.clone(), program(Want::Running { starts: 1 }))]),
        &mut applied,
    );
    until("web answers, its agent's alone", || {
        os.answers(&name, port) == Ok(true)
    });

    let label = format!("label={}={}", crate::keep::render::LABEL, name.as_str());
    let left = || {
        let podman = os.podman().unwrap();
        podman
            .run(&["ps", "--all", "--quiet", "--filter", &label])
            .unwrap()
    };
    settle(
        &os,
        &Intent::from([(name.clone(), program(Want::Stopped))]),
        &mut applied,
    );
    assert_eq!(left().trim(), "", "stopped, no container of it is left");
    until("web's port is free", || {
        svrngs_keeper::host::listeners(port).is_ok_and(|l| l.is_empty())
    });

    settle(&os, &Intent::new(), &mut applied);
    assert!(!os.plist(&name).exists(), "its agent's file is gone");
    assert_eq!(left().trim(), "", "its container is gone");
}

/// **Podman's machine as root runs no program of images**: a stand-in
/// `podman` that answers, its machine remote and not rootless (`true
/// false`), leaves every program of images waiting, saying how to make it
/// rootless (svrngs-keeper's `runtime::rootless`); rootless (`true true`),
/// they run. Planted, watched failing: `containers` not asking
/// `rootless` (the rootful machine taken).
#[test]
fn podman_s_machine_as_root_runs_no_program_of_images() {
    let dir = tempfile::tempdir().unwrap();
    let mut os = Launchd::here().unwrap();
    for (rootless, runs) in [("false", false), ("true", true)] {
        let podman = dir.path().join(format!("podman-{rootless}"));
        let answers = format!("#!/bin/sh\ncase \"$*\" in\n  *Rootless*) echo 'true {rootless}' ;;\n  *) echo arm64 ;;\nesac\n");
        std::fs::write(&podman, answers).unwrap();
        let made = std::process::Command::new("chmod")
            .arg("755")
            .arg(&podman)
            .status();
        assert!(made.unwrap().success());
        os.podman = Some(podman.to_string_lossy().into_owned());
        let said = os.containers();
        assert_eq!(said.is_ok(), runs, "{rootless}: {said:?}");
        if !runs {
            let words = "podman machine set --rootful=false";
            assert!(said.unwrap_err().contains(words), "{rootless}");
        }
    }
}

/// A Mac's launch agents as the last release's Keeper left them, made by
/// that Keeper itself: `KEEPER_TEST_PREVIOUS` names it, as
/// `crates/svrngs/tests/scenes/last-release.sh v1.18.0 keeper` prints it.
/// Its labels are its own (`svrngs-keeper-<name>`, v1.18.0 launchd.rs
/// `label`, which reads no test's prefix), so the programs' names are this
/// run's alone, and its folders a scratch home's.
struct Release {
    keeper: std::path::PathBuf,
    home: tempfile::TempDir,
    names: Vec<Name>,
}

impl Release {
    fn keeper(&self, args: &[&str]) -> String {
        let out = std::process::Command::new(&self.keeper)
            .args(args)
            .env("HOME", self.home.path())
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "svrngs-keeper {args:?}: {said}");
        said
    }

    fn agents(&self) -> PathBuf {
        self.home.path().join("Library/LaunchAgents")
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        let uid = crate::uid::mine().unwrap();
        for name in &self.names {
            let target = format!("gui/{uid}/svrngs-keeper-{}", name.as_str());
            let _ = std::process::Command::new("/bin/launchctl")
                .args(["bootout", &target])
                .output();
        }
    }
}

/// `launchctl print` of `label` in this person's domain, where loaded.
fn shown(label: &str) -> Option<String> {
    let target = format!("gui/{}/{label}", crate::uid::mine().unwrap());
    let out = std::process::Command::new("/bin/launchctl")
        .args(["print", &target])
        .output()
        .unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pid_of(label: &str) -> Option<u32> {
    shown(label)?
        .lines()
        .find_map(|l| l.trim().strip_prefix("pid = ")?.parse().ok())
}

fn disabled(label: &str) -> bool {
    let domain = format!("gui/{}", crate::uid::mine().unwrap());
    let out = std::process::Command::new("/bin/launchctl")
        .args(["print-disabled", &domain])
        .output()
        .unwrap();
    let line = format!("\"{label}\" => disabled");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|l| l.trim() == line)
}

/// **What the last release's Keeper kept on a Mac carries through the
/// update** (adopt.rs, [`Launchd::unpark`]): v1.18.0's Keeper runs three
/// programs and its person stops one, which it parks as
/// `svrngs-keeper-<name>.stopped`, and a third ends with an error after.
/// This build adopts them and its loop settles. The running one runs on as
/// the same process from the same plist, byte for byte, enabled: what a
/// lend's approval of it reads (job/mac.rs `now`). The stopped one stays
/// stopped and disabled, so no login starts it, its plist Keeper's own
/// bytes and no `.stopped` left; Start runs it. The failed one is left to
/// launchd as Keeper left it, wanted running and not disabled. A second
/// adoption and loop change nothing. Keeper's cards are gone. Planted,
/// watched failing: `keepers` not unparking (the `.stopped` left); `unpark`
/// renaming without disabling (stopped enabled once adopted, so a login
/// before the loop's first round would start it).
#[test]
#[ignore = "run by name by scripts/check.sh: mac upgrade, on a Mac, with KEEPER_TEST_PREVIOUS naming v1.18.0's svrngs-keeper; it makes launch agents"]
fn what_the_last_release_s_keeper_kept_on_a_mac_carries() {
    let keeper = std::env::var_os("KEEPER_TEST_PREVIOUS").expect(
        "never ran: KEEPER_TEST_PREVIOUS names no Keeper; crates/svrngs/tests/scenes/last-release.sh v1.18.0 keeper prints it",
    );
    let pid = std::process::id();
    let [runs, stopped, failed] =
        ["runs", "stopped", "failed"].map(|n| Name::new(&format!("kup-{pid}-{n}")).unwrap());
    let release = Release {
        keeper: keeper.into(),
        home: tempfile::tempdir().unwrap(),
        names: vec![runs.clone(), stopped.clone(), failed.clone()],
    };
    let home = release.home.path();
    // Serves its folder until a file named broken is there; then ends, 3.
    let serve = "import http.server, os, sys\nif os.path.exists('broken'): sys.exit(3)\nhttp.server.ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1])), http.server.SimpleHTTPRequestHandler).serve_forever()\n";
    let label = |n: &Name| format!("svrngs-keeper-{}", n.as_str());
    let mut ports = BTreeMap::new();
    for name in &release.names {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let folder = home.join("programs").join(name.as_str());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("serve.py"), serve).unwrap();
        let line = format!("python3 serve.py {port}");
        let (p, f) = (port.to_string(), folder.to_string_lossy().into_owned());
        let n = name.as_str();
        release.keeper(&[
            "run",
            n,
            "--port",
            &p,
            "--folder",
            &f,
            "--command",
            &line,
            "--json",
        ]);
        ports.insert(name.clone(), port);
    }
    release.keeper(&["stop", stopped.as_str()]);
    let parked = release
        .agents()
        .join(format!("{}.stopped", label(&stopped)));
    assert!(parked.is_file(), "the release parks a stopped agent");
    let keepers = std::fs::read(&parked).unwrap();
    std::fs::write(
        home.join("programs").join(failed.as_str()).join("broken"),
        "",
    )
    .unwrap();
    let ended = std::process::Command::new("/bin/kill")
        .arg(pid_of(&label(&failed)).unwrap().to_string())
        .status();
    assert!(ended.unwrap().success());
    until("failed ends with its error", || {
        shown(&label(&failed)).is_some_and(|s| s.contains("last exit code = 3"))
    });
    let was = pid_of(&label(&runs)).expect("runs runs on the release");
    let plist = release.agents().join(format!("{}.plist", label(&runs)));
    let runs_plist = std::fs::read(&plist).unwrap();

    let mut os = Launchd::here().unwrap();
    os.folder = release.agents();
    os.agents.labels = "svrngs-keeper-".into();
    os.agents.home = home.to_string_lossy().into_owned();
    let places = svrngs_keeper::kept::Places::of(home, None, None);
    os.agents.logs = places.data.to_string_lossy().into_owned();
    let os: std::sync::Arc<dyn super::Os> = std::sync::Arc::new(os);
    let dir = tempfile::tempdir().unwrap();
    let origin = Origin("mine".into());
    let updated = |n: u32| {
        crate::keep::adopt::keepers(&*os, &places, dir.path(), Boot::AtLogin, &origin);
        // Before the loop's first round: no login between starts stopped.
        assert!(
            disabled(&label(&stopped)),
            "start {n}: adopted, stopped is disabled"
        );
        let keep = crate::keep::mine::Keep::over(os.clone(), dir.path()).unwrap();
        let mut looks = 0;
        let report = loop {
            let report = keep.control().report().unwrap();
            looks += 1;
            if report.changing.is_empty() && report.observed.is_some() || looks > 300 {
                break report;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(
            report.changing.is_empty(),
            "start {n}: settled: {:?}",
            report.changing
        );
        assert!(report.failed.is_empty(), "start {n}: {:?}", report.failed);
        let want = |name: &Name| report.intent.get(name).map(|p| p.want);
        assert_eq!(want(&runs), Some(Want::Running { starts: 1 }), "start {n}");
        assert_eq!(want(&stopped), Some(Want::Stopped), "start {n}");
        assert_eq!(
            want(&failed),
            Some(Want::Running { starts: 1 }),
            "start {n}"
        );

        assert_eq!(
            pid_of(&label(&runs)),
            Some(was),
            "start {n}: runs is the same run"
        );
        assert_eq!(
            std::fs::read(&plist).unwrap(),
            runs_plist,
            "start {n}: runs's plist is Keeper's"
        );
        assert!(!disabled(&label(&runs)), "start {n}: runs starts at login");

        assert!(!parked.exists(), "start {n}: no .stopped is left");
        let now = release.agents().join(format!("{}.plist", label(&stopped)));
        assert_eq!(
            std::fs::read(&now).ok(),
            Some(keepers.clone()),
            "start {n}: stopped's plist is Keeper's"
        );
        assert!(
            disabled(&label(&stopped)),
            "start {n}: no login starts stopped"
        );
        assert_eq!(
            pid_of(&label(&stopped)),
            None,
            "start {n}: stopped is stopped"
        );
        assert!(svrngs_keeper::host::listeners(ports[&stopped]).is_ok_and(|l| l.is_empty()));

        assert!(
            shown(&label(&failed)).is_some(),
            "start {n}: failed is launchd's still"
        );
        assert!(
            !disabled(&label(&failed)),
            "start {n}: failed starts at login"
        );
        for name in &release.names {
            assert!(
                !places.card_path(name).exists(),
                "start {n}: Keeper's card of {}",
                name.as_str()
            );
        }
        keep
    };
    drop(updated(1));
    let keep = updated(2);
    keep.act(&stopped, crate::keep::mine::Action::Start)
        .unwrap();
    until("stopped answers once started", || {
        os.answers(&stopped, ports[&stopped]) == Ok(true)
    });
    assert!(!disabled(&label(&stopped)), "started, it starts at login");
}
