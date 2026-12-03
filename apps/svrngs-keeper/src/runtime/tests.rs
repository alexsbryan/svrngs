//! What a start tells Podman, read from a stand-in that records each call
//! and answers as Podman does: no Podman is run.

use std::ffi::OsString;
use std::sync::{Arc, mpsc};

use super::{Agreed, App, CgroupManager, Name, OWNER};
use crate::card::Card;
use crate::podman::{Podman, Runs};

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
/// an object's id for what is made.
#[derive(Debug)]
struct Recorded(mpsc::Sender<String>, Manager);

impl Runs for Recorded {
    fn run(&self, args: &[&str], _: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
        self.0.send(args.join(" ")).map_err(|e| e.to_string())?;
        Ok(match (args[0], self.1) {
            ("info", Ok(said)) => (0, format!("{said}\n"), String::new()),
            ("info", Err(why)) => (125, String::new(), why.into()),
            _ => (0, "ab".repeat(32), String::new()),
        })
    }
}

const ASKED: &str = "info --format {{.Host.CgroupManager}}";
const POD: &str = "pod create --name recipes --publish 127.0.0.1:8101:80/tcp --add-host web:127.0.0.1";

/// What a start asks of Podman's cgroup manager, and the pod it makes.
fn started(manager: Manager, start: impl FnOnce(&App)) -> Vec<String> {
    let (calls, called) = mpsc::channel();
    let podman = Podman::by(Arc::new(Recorded(calls, manager)));
    let card = Card::parse(RECIPES).unwrap();
    start(&App::new(&podman, &card, Name::new("recipes").unwrap()));
    let about = |c: &String| c.starts_with("info ") || c.starts_with("pod create ");
    called.try_iter().filter(about).collect()
}

fn kept(manager: Manager) -> Vec<String> {
    started(manager, |app| drop(app.start_owned(8101, "its-owner").unwrap()))
}

/// A kept card's pod is made in the slice its unit runs in where Podman's
/// cgroup manager is systemd, so its containers step back with it. Under
/// another, or with Podman unasked, it is made as it always was and the
/// start is not failed. Give's pod and the author's check's ask nothing.
#[test]
fn a_kept_card_s_pod_is_made_in_the_slice_where_systemd_makes_its_cgroup() {
    let owned = format!("{POD} --label {OWNER}=its-owner");
    assert_eq!(
        kept(Ok("systemd")),
        [ASKED.into(), format!("{owned} --cgroup-parent kept.slice")]
    );
    assert_eq!(kept(Ok("cgroupfs")), [ASKED, &owned], "cgroupfs refuses a slice");
    assert_eq!(kept(Err("no runtime")), [ASKED, &owned], "Podman unasked");
    let give = started(Ok("systemd"), |app| app.start(8101, &Agreed::to(&[])).unwrap());
    assert_eq!(give, [POD]);
}

/// A pod made outside the slice is said, with what Podman answered.
#[test]
fn a_pod_outside_the_slice_is_said_with_what_podman_answered() {
    let said = |manager: Manager| {
        let (calls, _called) = mpsc::channel();
        CgroupManager::of(&Podman::by(Arc::new(Recorded(calls, manager)))).outside("recipes")
    };
    let after = ", so its containers are not in kept.slice: \
                 they will not step back for your own work on this computer.";
    assert_eq!(said(Ok("systemd")), None);
    assert_eq!(
        said(Ok("cgroupfs")),
        Some(format!(
            "recipes: Podman's cgroup manager here is cgroupfs, not systemd{after}"
        ))
    );
    let unasked = said(Err("no runtime")).unwrap();
    assert!(
        unasked.starts_with("recipes: Podman could not be asked for its cgroup manager (") && unasked.ends_with(after),
        "{unasked}"
    );
    assert!(unasked.contains("no runtime"), "{unasked}");
}
