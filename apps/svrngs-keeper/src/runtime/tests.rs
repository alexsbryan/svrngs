//! What a start tells Podman, read from a stand-in that records each call
//! and answers as Podman does: no Podman is run, and the user manager asked
//! is tests/systemctl.sh, linked into each test's own folder. Unix's: no
//! slice's file is written elsewhere.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use super::{Agreed, App, Name, OWNER, Outside, RunError};
use crate::card::Card;
use crate::kept::Places;
use crate::podman::{Podman, Runs};
use crate::systemd::SystemdUser;
use crate::unit::SLICE_FILE;

const RECIPES: &str = "services:
  web:
    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776
    ports: [80:80/tcp]
x-svrngs:
  title: Recipes
  about: A page of recipes
  door: { port: 80, protocol: http }
  state: []
";

/// What Podman says its cgroup manager is, or its refusal to say.
type Manager = Result<&'static str, &'static str>;

/// Sends each call's words on, and answers its cgroup manager as told,
/// that Podman runs rootless here, and an object's id for what is made. A
/// pod's words end with whether the slice's file was as Keeper writes it
/// when the pod was made.
#[derive(Debug)]
struct Recorded(mpsc::Sender<String>, Manager, PathBuf);

impl Runs for Recorded {
    fn run(&self, args: &[&str], _: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
        let mut said = args.join(" ");
        if args[..2] == ["pod", "create"] && std::fs::read_to_string(&self.2).is_ok_and(|t| t == SLICE_FILE) {
            said += WRITTEN;
        }
        self.0.send(said).map_err(|e| e.to_string())?;
        Ok(match (args[0], self.1) {
            _ if args.join(" ") == ROOTLESS => (0, "false true\n".into(), String::new()),
            ("info", Ok(said)) => (0, format!("{said}\n"), String::new()),
            ("info", Err(why)) => (125, String::new(), why.into()),
            _ => (0, "ab".repeat(32), String::new()),
        })
    }
}

const ASKED: &str = "info --format {{.Host.CgroupManager}}";
const ROOTLESS: &str = "info --format {{.Host.ServiceIsRemote}} {{.Host.Security.Rootless}}";
const POD: &str = "pod create --name recipes --publish 127.0.0.1:8101:80/tcp --add-host web:127.0.0.1";
const IN_SLICE: &str = " --cgroup-parent kept.slice";
const WRITTEN: &str = ", its slice's file written";
/// What the user manager is asked of the slice, and told when its answer
/// is not the slice's weight (kept.rs `slice_read`).
const WEIGHT: &str = "--user show kept.slice -p CPUWeight";
const RELOAD: &str = "--user daemon-reload";

/// A computer of a test's own in `home`: its units in `home/units`, and
/// its user manager the stand-in, linked beside them.
fn account(home: &Path) -> (SystemdUser, Places) {
    std::fs::create_dir_all(home).unwrap();
    let systemctl = home.join("systemctl");
    if !systemctl.exists() {
        let stand_in = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/systemctl.sh");
        std::os::unix::fs::symlink(stand_in, &systemctl).unwrap();
    }
    let places = Places {
        data: home.join("data"),
        units: home.join("units"),
    };
    (SystemdUser::at(systemctl, "true", "true"), places)
}

/// Everything a start of `card` as `recipes` tells Podman on the computer
/// in `home`, then what it asked of the user manager, and what it gave.
fn all<T>(manager: Manager, home: &Path, card: &str, start: impl FnOnce(&App) -> T) -> (Vec<String>, Vec<String>, T) {
    let (calls, called) = mpsc::channel();
    let (systemd, places) = account(home);
    let podman = Podman::by(Arc::new(Recorded(calls, manager, places.units.join("kept.slice"))));
    let card = Card::parse(card).unwrap();
    let app = App::new(&podman, &card, Name::new("recipes").unwrap());
    let gave = start(&app.in_account(systemd, places));
    let log = home.join("systemctl.log");
    let asked = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_file(log);
    (
        called.try_iter().collect(),
        asked.lines().map(str::to_string).collect(),
        gave,
    )
}

/// What a start asks of Podman's cgroup manager and the pod it makes, on
/// the computer in `home`, then what it asked of the user manager.
fn started(manager: Manager, home: &Path, start: impl FnOnce(&App)) -> (Vec<String>, Vec<String>) {
    let (podman, systemd, ()) = all(manager, home, RECIPES, start);
    let about = |c: &String| c == ASKED || c.starts_with("pod create ");
    (podman.into_iter().filter(about).collect(), systemd)
}

/// The rules set for `recipes` on the computer in `home`, as
/// `svrngs-keeper rules recipes` leaves them: beside where its card would
/// be, whether or not Keeper keeps one.
fn ruled(home: &Path, rules: &str) {
    let dir = home.join("data/recipes");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rules.json"), rules).unwrap();
}

/// Give's start and the author's check's, and a kept card's.
fn given(app: &App) {
    app.start(8101, &Agreed::to(&[])).unwrap()
}

fn kept(app: &App) {
    drop(app.start_owned(8101, "its-owner").unwrap())
}

/// Whatever starts a pod, Give for a group as much as a kept card: where
/// Podman's cgroup manager is systemd it is made in the slice, the slice's
/// file put right and its weight said by systemd first, so its containers
/// step back for their person's own work. Under another manager, or with
/// Podman unasked, it is made as it always was, no file is written, the
/// user manager is not asked, and the start is not failed.
#[test]
fn every_pod_is_made_in_the_slice_where_systemd_makes_its_cgroup() {
    let owned = format!("{POD} --label {OWNER}=its-owner");
    let dir = tempfile::tempdir().unwrap();
    for (who, start, pod) in [("given", given as fn(&App), POD), ("kept", kept, &owned)] {
        for (case, manager) in [("cgroupfs", Ok("cgroupfs")), ("unasked", Err("no runtime"))] {
            let home = dir.path().join(who).join(case);
            let (podman, systemd) = started(manager, &home, start);
            assert_eq!(podman, [ASKED, pod], "{who}, {case}");
            assert!(systemd.is_empty(), "{who}, {case}: {systemd:?}");
            assert!(
                !home.join("units").exists(),
                "{who}, {case}: a slice's file, and no pod in the slice"
            );
        }
        let home = dir.path().join(who).join("systemd");
        let in_slice = [ASKED.to_string(), format!("{pod}{IN_SLICE}{WRITTEN}")];
        let (podman, systemd) = started(Ok("systemd"), &home, start);
        assert_eq!(podman, in_slice, "{who}, the file gone");
        assert_eq!(systemd, [WEIGHT, RELOAD, WEIGHT], "{who}, the file gone");
        let (podman, systemd) = started(Ok("systemd"), &home, start);
        assert_eq!(podman, in_slice, "{who}, the file and the weight right");
        assert_eq!(systemd, [WEIGHT], "{who}, the file and the weight right");
        // Changed, and read by the manager so: put right, and read again.
        std::fs::write(home.join("units/kept.slice"), "[Slice]\nCPUWeight=100\n").unwrap();
        std::fs::write(home.join("read"), "CPUWeight=100\n").unwrap();
        let (podman, systemd) = started(Ok("systemd"), &home, start);
        assert_eq!(podman, in_slice, "{who}, the file changed");
        assert_eq!(systemd, [WEIGHT, RELOAD, WEIGHT], "{who}, the file changed");
        // Right, and never read by the manager: a file written whose
        // reload failed. The answer, not the file, has it read.
        std::fs::remove_file(home.join("read")).unwrap();
        let (podman, systemd) = started(Ok("systemd"), &home, start);
        assert_eq!(podman, in_slice, "{who}, the file right and unread");
        assert_eq!(systemd, [WEIGHT, RELOAD, WEIGHT], "{who}, the file right and unread");
    }
}

/// Every container the runtime starts is the first to go when memory runs
/// short, as a kept unit is, whoever starts it and whatever the cgroup
/// manager: the flag is the container's own, not its pod's.
#[test]
fn every_container_goes_first_when_memory_runs_short() {
    let dir = tempfile::tempdir().unwrap();
    for (who, start) in [("given", given as fn(&App)), ("kept", kept)] {
        for manager in [Ok("systemd"), Ok("cgroupfs"), Err("no runtime")] {
            let (calls, called) = mpsc::channel();
            let (systemd, places) = account(&dir.path().join(who).join(format!("{manager:?}")));
            let podman = Podman::by(Arc::new(Recorded(calls, manager, places.units.join("kept.slice"))));
            let card = Card::parse(RECIPES).unwrap();
            let app = App::new(&podman, &card, Name::new("recipes").unwrap());
            start(&app.in_account(systemd, places));
            let runs: Vec<String> = called.try_iter().filter(|c| c.starts_with("run ")).collect();
            let [run] = &runs[..] else {
                panic!("{who}, {manager:?}: one container, {runs:?}")
            };
            assert!(
                run.contains(" --oom-score-adj 1000 -- docker.io/library/nginx:1@"),
                "{who}, {manager:?}: {run}"
            );
        }
    }
}

/// A slice whose file can't be put right would be systemd's own, at a
/// weight that ranks nothing: the pod is made outside it, and started.
#[test]
fn a_slice_whose_file_cannot_be_written_holds_no_pod() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("units"), "not a folder").unwrap();
    let (podman, systemd) = started(Ok("systemd"), dir.path(), given);
    assert_eq!(podman, [ASKED, POD]);
    assert!(systemd.is_empty(), "{systemd:?}");
}

/// A slice systemd does not give its weight, asked again after a reload,
/// holds no pod either: the file is right and the slice is not, so a pod
/// in it would run at a weight nobody chose. It is made outside, started,
/// and that is said.
#[test]
fn a_slice_without_its_weight_after_a_reload_holds_no_pod() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("deaf"), "").unwrap();
    for start in [given as fn(&App), kept] {
        let (podman, systemd) = started(Ok("systemd"), dir.path(), start);
        assert_eq!(podman.len(), 2, "{podman:?}");
        assert!(!podman[1].contains("--cgroup-parent"), "{podman:?}");
        assert_eq!(systemd, [WEIGHT, RELOAD, WEIGHT]);
    }
}

/// A pod is made under the rules set for its name, whoever starts it: an
/// app Give keeps for a group, which has no card of Keeper's, as much as a
/// kept card. Its person not first, it has no slice and no score, and
/// neither Podman's cgroup manager nor the user manager is asked; the most
/// cores and memory bound the pod, memory with no swap, beside the slice.
#[test]
fn a_pod_is_made_under_the_rules_set_for_its_name_whoever_starts_it() {
    let dir = tempfile::tempdir().unwrap();
    for (who, start) in [("given", given as fn(&App)), ("kept", kept)] {
        let pod = |calls: &[String]| {
            let made: Vec<&String> = calls.iter().filter(|c| c.starts_with("pod create ")).collect();
            let runs: Vec<&String> = calls.iter().filter(|c| c.starts_with("run ")).collect();
            assert_eq!((made.len(), runs.len()), (1, 1), "{who}: {calls:?}");
            (made[0].clone(), runs[0].clone())
        };
        let home = dir.path().join(who).join("evenly");
        ruled(&home, "{\"first\":\"off\"}");
        let (podman, systemd, ()) = all(Ok("systemd"), &home, RECIPES, start);
        let (made, run) = pod(&podman);
        assert!(!made.contains("--cgroup-parent"), "{who}: {made}");
        assert!(!run.contains("--oom-score-adj"), "{who}: {run}");
        assert!(!podman.iter().any(|c| c == ASKED), "{who}: {podman:?}");
        assert!(systemd.is_empty(), "{who}: {systemd:?}");
        assert!(!home.join("units").exists(), "{who}: a slice's file");

        let home = dir.path().join(who).join("bounded");
        ruled(&home, "{\"cores\":0.5,\"memory\":2147483648}");
        let (podman, _, ()) = all(Ok("systemd"), &home, RECIPES, start);
        let (made, run) = pod(&podman);
        assert!(
            made.contains(&format!(
                "{IN_SLICE} --cpus 0.5 --memory 2147483648 --memory-swap 2147483648"
            )),
            "{who}: {made}"
        );
        assert!(run.contains(" --oom-score-adj 1000 "), "{who}: {run}");
        // Under a manager that makes no slice the bounds are the pod's all
        // the same: they are its person's word, not the slice's.
        let (podman, _, ()) = all(Ok("cgroupfs"), &home, RECIPES, start);
        let (made, _) = pod(&podman);
        assert!(
            made.contains(" --cpus 0.5 --memory 2147483648 --memory-swap 2147483648")
                && !made.contains("--cgroup-parent"),
            "{who}: {made}"
        );
    }
}

/// Rules that are there and cannot be read start nothing, and neither does
/// a card that asks for more memory than its rules give: Podman is told
/// nothing at all, and the refusal says the file, or both sizes.
#[test]
fn rules_that_cannot_be_read_or_met_start_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let asking = RECIPES.replace(
        "    ports: [80:80/tcp]\n",
        "    ports: [80:80/tcp]\n    mem_limit: 1g\n",
    );
    assert_ne!(asking, RECIPES);
    let cases = [
        ("unknown", "{\"gpu\":1}", RECIPES, "unknown field `gpu`"),
        ("not rules", "[]", RECIPES, "could not be read"),
        ("empty", "", RECIPES, "could not be read"),
        (
            "smaller",
            "{\"memory\":536870912}",
            &asking,
            "web asks for 1g of memory in its card (mem_limit), and the most memory set for all of recipes is 512m",
        ),
    ];
    for (case, rules, card, why) in cases {
        let home = dir.path().join(case);
        ruled(&home, rules);
        let (podman, systemd, refused) = all(Ok("systemd"), &home, card, |app| {
            app.start(8101, &Agreed::to(&[])).unwrap_err()
        });
        assert!(matches!(refused, RunError::Rules(_)), "{case}: {refused:?}");
        assert!(refused.to_string().contains(why), "{case}: {refused}");
        assert!(
            podman.is_empty() && systemd.is_empty(),
            "{case}: {podman:?} {systemd:?}"
        );
    }
    // The same card under rules that give it room starts.
    let home = dir.path().join("room");
    ruled(&home, "{\"memory\":1073741824}");
    let (podman, _, ()) = all(Ok("systemd"), &home, &asking, given);
    assert!(
        podman
            .iter()
            .any(|c| c.starts_with("run ") && c.contains(" --memory 1073741824 "))
    );
}

/// A pod made outside the slice is said, with why.
#[test]
fn a_pod_outside_the_slice_is_said_with_why() {
    let after = ", so its containers are not in kept.slice: \
                 they will not step back for your own work on this computer.";
    for (outside, why) in [
        (
            Outside::Manager("cgroupfs".into()),
            "Podman's cgroup manager here is cgroupfs, not systemd",
        ),
        (
            Outside::Unasked("exited 125".into()),
            "Podman could not be asked for its cgroup manager (exited 125)",
        ),
        (
            Outside::Unwritten("read-only".into()),
            "the file of kept.slice could not be put right (read-only)",
        ),
        (
            Outside::Unweighted("CPUWeight=[not set]".into()),
            "systemd has not given kept.slice its weight, CPUWeight=1: it says CPUWeight=[not set]",
        ),
    ] {
        assert_eq!(outside.said("recipes"), format!("recipes: {why}{after}"));
    }
}

/// Podman as root, here or in its machine on a Mac, starts nothing, for
/// Give and for a kept card alike: it is asked whether it runs rootless,
/// and is told nothing more, and the refusal says how to make it so.
#[test]
fn podman_as_root_starts_nothing() {
    #[derive(Debug)]
    struct Root(mpsc::Sender<String>, &'static str);
    impl Runs for Root {
        fn run(&self, args: &[&str], _: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
            self.0.send(args.join(" ")).map_err(|e| e.to_string())?;
            Ok((0, format!("{}\n", self.1), String::new()))
        }
    }
    let card = Card::parse(RECIPES).unwrap();
    for (info, words) in [
        ("false false", "Run it as your own user, not as root or with sudo."),
        ("true false", "podman machine set --rootful=false"),
    ] {
        for owned in [false, true] {
            let (calls, called) = mpsc::channel();
            let podman = Podman::by(Arc::new(Root(calls, info)));
            let app = App::new(&podman, &card, Name::new("recipes").unwrap());
            let refused = match owned {
                false => app.start(8101, &Agreed::to(&[])).unwrap_err(),
                true => app.start_owned(8101, "its-owner").unwrap_err(),
            };
            assert!(refused.to_string().contains(words), "{info}: {refused}");
            assert_eq!(called.try_iter().collect::<Vec<_>>(), [ROOTLESS], "{info}");
        }
    }
}
