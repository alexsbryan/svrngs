// SPDX-License-Identifier: AGPL-3.0-or-later
//! Keep's words and presses, over the plan's model manager.

#![allow(
    clippy::disallowed_types,
    reason = "a test's model is shared by the loop and its workers"
)]

use std::collections::BTreeSet;
use std::sync::Mutex;

use super::super::tests::{name, native, Model, RUN};
use super::super::{Applied, Effect, Intent, Observed};
use super::*;

struct Modeled(Mutex<Model>);

impl Os for Modeled {
    fn observe(&self, intent: &Intent, names: &BTreeSet<Name>) -> Result<Observed, String> {
        let named = (names.iter())
            .map(|n| (n.clone(), Applied::default()))
            .collect();
        Ok(self.0.lock().unwrap().observe(intent, &named))
    }

    fn apply(&self, effect: &Effect) -> Result<(), String> {
        self.0.lock().unwrap().apply(effect);
        Ok(())
    }
}

fn mine(want: Want) -> Program {
    Program {
        origin: Origin(MINE.into()),
        ..native(want)
    }
}

/// A row for `status`, its words and its button.
fn said(status: Status, rules: Rules) -> (String, String) {
    let program = Program { rules, ..mine(RUN) };
    let row = row(
        &name("pad"),
        &program,
        Some(&status),
        None,
        Under::Unit,
        None,
    );
    (row.text, row.button)
}

/// A program its manager left stopped after crashing says so, whatever
/// result the manager gave, on Linux as on a Mac (K-CRASH-02, K-RUN-07):
/// only a stop for memory is told apart.
#[test]
fn a_program_left_stopped_says_why_in_one_set_of_words() {
    let crashing = "pad keeps stopping, so it was left stopped. Check it from your terminal, then press Start pad.";
    for result in ["exit-code", "start-limit-hit", "signal", "exit 3"] {
        let row = said(Status::Ended(Some(result.into())), Rules::default());
        assert_eq!(row, (crashing.into(), "Start pad".into()), "{result}");
    }
    let memory = said(Status::Ended(Some("oom-kill".into())), Rules::default());
    assert!(
        memory.0.starts_with("This computer ran short of memory"),
        "{memory:?}"
    );
    assert_eq!(said(Status::Stopped, Rules::default()).0, "Stopped.");
    assert_eq!(
        said(Status::Running, Rules::default()),
        ("Run by svrngs.".into(), "Stop pad".into())
    );
}

/// Start, Stop and Remove are its person's intent, done by the loop: a
/// stop holds, a start after it starts it again, and a remove leaves no
/// row; a name svrngs doesn't keep is refused by its name, nothing done.
#[test]
fn a_press_is_intent_and_a_name_not_kept_is_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let os = Arc::new(Modeled(Mutex::new(Model::systemd())));
    let keep = Keep::over(os, dir.path()).unwrap();
    let pad = name("pad");
    let ask = Box::new(|_: Option<&Program>| Ok(Some(mine(RUN))));
    keep.control.change(&pad, ask).unwrap();
    let status = |keep: &Keep| keep.settled(&pad).unwrap().programs.get(&pad).cloned();
    assert_eq!(status(&keep), Some(Status::Running));
    keep.act(&pad, Action::Stop).unwrap();
    assert_eq!(status(&keep), Some(Status::Stopped));
    keep.act(&pad, Action::Start).unwrap();
    assert_eq!(status(&keep), Some(Status::Running));
    let ghost = keep.act(&name("ghost"), Action::Start).unwrap_err();
    assert!(
        ghost.contains("ghost") && !ghost.contains("verify"),
        "{ghost}"
    );
    keep.act(&pad, Action::Remove).unwrap();
    assert!(keep.rows().unwrap().is_empty());
    assert!(keep.settled(&pad).unwrap().applied.is_empty());
}
