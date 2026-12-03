//! What a start tells Podman, read from a stand-in that records each call
//! and answers as Podman does: no Podman is run.

use std::ffi::OsString;
use std::sync::{Arc, mpsc};

use super::{Agreed, App, Name, OWNER};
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

/// Sends each call's words on, and answers an object's id for what is made.
#[derive(Debug)]
struct Recorded(mpsc::Sender<String>);

impl Runs for Recorded {
    fn run(&self, args: &[&str], _: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
        self.0.send(args.join(" ")).map_err(|e| e.to_string())?;
        Ok((0, "ab".repeat(32), String::new()))
    }
}

/// The words of the `pod create` a start makes.
fn pod_made_by(start: impl FnOnce(&App)) -> String {
    let (calls, called) = mpsc::channel();
    let (podman, card) = (Podman::by(Arc::new(Recorded(calls))), Card::parse(RECIPES).unwrap());
    start(&App::new(&podman, &card, Name::new("recipes").unwrap()));
    let pod = called.try_iter().find(|c| c.starts_with("pod create "));
    pod.expect("a pod is made")
}

/// A kept card's pod is made in the slice its unit runs in, so its
/// containers step back with it; Give's pod and the author's check's are
/// made as they were, where no Keeper wrote that slice's weight.
#[test]
fn a_kept_card_s_pod_is_made_in_the_slice_its_unit_runs_in() {
    let made = "pod create --name recipes --publish 127.0.0.1:8101:80/tcp --add-host web:127.0.0.1";
    assert_eq!(
        pod_made_by(|app| drop(app.start_owned(8101, "its-owner").unwrap())),
        format!("{made} --label {OWNER}=its-owner --cgroup-parent kept.slice")
    );
    assert_eq!(pod_made_by(|app| app.start(8101, &Agreed::to(&[])).unwrap()), made);
}
