// SPDX-License-Identifier: AGPL-3.0-or-later
//! The loop over the plan's model manager: what it is asked is done, from
//! one message, with no tick to wait on.

#![allow(
    clippy::disallowed_types,
    reason = "a test's model is shared by the loop and its workers"
)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::tests::{name, native, Model, RUN};
use super::super::{Applied, Effect, Intent, Name, Observed, Status, Want};
use super::*;

struct Modeled(Mutex<Model>);

impl Os for Modeled {
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let named = names
            .iter()
            .map(|n| (n.clone(), Applied::default()))
            .collect();
        Ok(self.0.lock().unwrap().observe(intent, &named))
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        self.0.lock().unwrap().apply(effect);
        Ok(())
    }
}

/// The loop's report, asked until `done` holds of it: a guard on a hang,
/// never the claim.
fn until(control: &Control, done: impl Fn(&Report) -> bool) -> Report {
    for _ in 0..1200 {
        let report = control.report().unwrap();
        if done(&report) {
            return report;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("not within the hang guard: {:?}", control.report());
}

/// A program asked for where the slice is not yet written: the slice and
/// its unit written and read in one round, and started in the round that
/// follows it, from the one intent; then stopped by its person, and kept so.
#[test]
fn one_intent_brings_a_program_up_through_the_slice_and_a_stop_holds() {
    let dir = tempfile::tempdir().unwrap();
    let os = Arc::new(Modeled(Mutex::new(Model::systemd())));
    // No tick within the test: every round is one a message made.
    let control = Control::start(os.clone(), dir.path(), Duration::from_secs(3600)).unwrap();
    let a = name("a");
    let ask = |want| Box::new(move |_: Option<&_>| Ok(Some(native(want)))) as Edit;
    control.change(&a, ask(RUN)).unwrap();
    let report = until(&control, |r| r.programs.get(&a) == Some(&Status::Running));
    assert!(report.failed.is_empty(), "{report:?}");
    control.change(&a, ask(Want::Stopped)).unwrap();
    until(&control, |r| r.programs.get(&a) == Some(&Status::Stopped));
    let record: Applied =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("applied/a.json")).unwrap())
            .unwrap();
    assert_eq!(record.started, 1, "{record:?}");
    // Read again at a start, the intent is its person's stop, and nothing
    // more is done.
    drop(control);
    let again = Control::start(os, dir.path(), Duration::from_secs(3600)).unwrap();
    let report = until(&again, |r| r.programs.get(&a) == Some(&Status::Stopped));
    assert_eq!(report.intent.get(&a), Some(&native(Want::Stopped)));
}
