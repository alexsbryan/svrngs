// SPDX-License-Identifier: AGPL-3.0-or-later
//! The loop over the plan's model manager: what it is asked is done, from
//! one message, with no tick to wait on.

#![allow(
    clippy::disallowed_types,
    reason = "a test's model is shared by the loop and its workers"
)]

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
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

/// Started over a program that runs and a slice nobody wrote, as an update
/// from a release whose Keeper kept it leaves them (K-UP-01, from v1.18.0):
/// the first report already says it runs, the slice written and read,
/// with no message and no tick before it.
#[test]
fn a_start_brings_what_it_finds_to_its_intent_before_its_first_report() {
    let dir = tempfile::tempdir().unwrap();
    let os = Arc::new(Modeled(Mutex::new(Model::systemd())));
    let control = Control::start(os.clone(), dir.path(), Duration::from_secs(3600)).unwrap();
    let a = name("a");
    let ask = Box::new(move |_: Option<&_>| Ok(Some(native(RUN)))) as Edit;
    control.change(&a, ask).unwrap();
    until(&control, |r| r.programs.get(&a) == Some(&Status::Running));
    drop(control);
    {
        let mut model = os.0.lock().unwrap();
        (model.slice, model.slice_read) = (None, false);
    }
    let again = Control::start(os.clone(), dir.path(), Duration::from_secs(3600)).unwrap();
    let report = again.report().unwrap();
    assert_eq!(
        report.programs.get(&a),
        Some(&Status::Running),
        "{report:?}"
    );
    assert!(
        os.0.lock().unwrap().slice_read,
        "the slice written and read"
    );
}

/// The model, refusing every unit file it is asked to write while its flag
/// holds, as a settings folder nobody can write refuses it.
struct Refusing(Modeled, AtomicBool);

impl Os for Refusing {
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        self.0.observe(intent, names)
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        match effect {
            Effect::Render { .. } if self.1.load(SeqCst) => Err("Permission denied".into()),
            effect => self.0.apply(effect),
        }
    }
}

/// An effect that failed is tried again at the next tick though the loop
/// is asked for its report more often than it ticks, as custody asks it
/// each round: the tick is the clock's, never a quiet inbox's.
#[test]
fn a_failed_effect_is_tried_again_at_the_tick_however_often_it_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let modeled = Modeled(Mutex::new(Model::systemd()));
    let os = Arc::new(Refusing(modeled, AtomicBool::new(true)));
    let control = Control::start(os.clone(), dir.path(), Duration::from_millis(300)).unwrap();
    let a = name("a");
    control
        .change(&a, Box::new(|_| Ok(Some(native(RUN)))))
        .unwrap();
    until(&control, |r| r.failed.contains_key(&a));
    os.1.store(false, SeqCst);
    // `until` asks every 50 ms, six times a tick.
    let report = until(&control, |r| r.programs.get(&a) == Some(&Status::Running));
    assert!(report.failed.is_empty(), "{report:?}");
}
