//! What a start tells Podman, read from a stand-in that records each call
//! and answers as Podman does: no Podman is run, and no user manager asked
//! (`true` stands in for `systemctl`). Unix's: no slice's file is written
//! elsewhere.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use super::{Agreed, App, Name, OWNER, Outside};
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

/// Sends each call's words on, and answers its cgroup manager as told and
/// an object's id for what is made. A pod's words end with whether the
/// slice's file was as Keeper writes it when the pod was made.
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
            ("info", Ok(said)) => (0, format!("{said}\n"), String::new()),
            ("info", Err(why)) => (125, String::new(), why.into()),
            _ => (0, "ab".repeat(32), String::new()),
        })
    }
}

const ASKED: &str = "info --format {{.Host.CgroupManager}}";
const POD: &str = "pod create --name recipes --publish 127.0.0.1:8101:80/tcp --add-host web:127.0.0.1";
const IN_SLICE: &str = " --cgroup-parent kept.slice";
const WRITTEN: &str = ", its slice's file written";

/// What a start asks of Podman's cgroup manager, and the pod it makes, on
/// a computer whose units are in `units`.
fn started(manager: Manager, units: &Path, start: impl FnOnce(&App)) -> Vec<String> {
    let (calls, called) = mpsc::channel();
    let podman = Podman::by(Arc::new(Recorded(calls, manager, units.join("kept.slice"))));
    let card = Card::parse(RECIPES).unwrap();
    let places = Places {
        data: units.join("data"),
        units: units.into(),
    };
    let app = App::new(&podman, &card, Name::new("recipes").unwrap());
    start(&app.in_account(SystemdUser::at("true", "true"), places));
    let about = |c: &String| c.starts_with("info ") || c.starts_with("pod create ");
    called.try_iter().filter(about).collect()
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
/// file put right first, so its containers step back for their person's
/// own work. Under another manager, or with Podman unasked, it is made as
/// it always was, no file is written, and the start is not failed.
#[test]
fn every_pod_is_made_in_the_slice_where_systemd_makes_its_cgroup() {
    let owned = format!("{POD} --label {OWNER}=its-owner");
    let dir = tempfile::tempdir().unwrap();
    for (who, start, pod) in [("given", given as fn(&App), POD), ("kept", kept, &owned)] {
        for (case, manager) in [("cgroupfs", Ok("cgroupfs")), ("unasked", Err("no runtime"))] {
            let units = dir.path().join(who).join(case);
            assert_eq!(started(manager, &units, start), [ASKED, pod], "{who}, {case}");
            assert!(
                !units.exists(),
                "{who}, {case}: a slice's file, and no pod in the slice"
            );
        }
        let units = dir.path().join(who).join("systemd");
        let in_slice = [ASKED.to_string(), format!("{pod}{IN_SLICE}{WRITTEN}")];
        assert_eq!(started(Ok("systemd"), &units, start), in_slice, "{who}, the file gone");
        std::fs::write(units.join("kept.slice"), "[Slice]\nCPUWeight=100\n").unwrap();
        assert_eq!(
            started(Ok("systemd"), &units, start),
            in_slice,
            "{who}, the file changed"
        );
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
            let units = dir.path().join(who).join(format!("{manager:?}"));
            let podman = Podman::by(Arc::new(Recorded(calls, manager, units.join("kept.slice"))));
            let card = Card::parse(RECIPES).unwrap();
            let places = Places {
                data: units.join("data"),
                units: units.clone(),
            };
            let app = App::new(&podman, &card, Name::new("recipes").unwrap());
            start(&app.in_account(SystemdUser::at("true", "true"), places));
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
    let units = dir.path().join("a-file");
    std::fs::write(&units, "not a folder").unwrap();
    assert_eq!(started(Ok("systemd"), &units, given), [ASKED, POD]);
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
    ] {
        assert_eq!(outside.said("recipes"), format!("recipes: {why}{after}"));
    }
}
