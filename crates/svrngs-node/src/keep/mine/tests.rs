// SPDX-License-Identifier: AGPL-3.0-or-later
//! Keep's words and presses, over the plan's model manager.

#![allow(
    clippy::disallowed_types,
    reason = "a test's model is shared by the loop and its workers"
)]

use std::collections::BTreeSet;
use std::sync::Mutex;

use super::super::{Applied, Effect, Intent, Observed};
use super::*;
use svrngs_keeper::keep::model::{name, native, Model, RUN};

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

/// A program left stopped after crashing says so whatever result the manager gave, Linux or Mac (K-CRASH-02, K-RUN-07);
/// only a memory stop is told apart.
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

/// Start, Stop and Remove are intent done by the loop: a stop holds, a start restarts, a remove leaves no row; an
/// unkept name is refused by name.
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

#[test]
fn an_earlier_personal_edit_cannot_change_a_give_program_that_claimed_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let os = Arc::new(Modeled(Mutex::new(Model::systemd())));
    let keep = Keep::over(os, dir.path()).unwrap();
    let pad = name("give-pad");
    keep.control
        .change(&pad, Box::new(|_| Ok(Some(mine(RUN)))))
        .unwrap();
    let expected = Keep::mine(&keep.report().unwrap(), &pad).unwrap();

    keep.act(&pad, Action::Remove).unwrap();
    let give = Program {
        origin: Origin(crate::custody::run::ORIGIN.into()),
        ..native(Want::Stopped)
    };
    let claimed = give.clone();
    keep.control
        .change(&pad, Box::new(move |_| Ok(Some(claimed))))
        .unwrap();

    for want in [None, Some(Want::Stopped), Some(RUN)] {
        let refused = keep.change_mine(&pad, expected.clone(), want).unwrap_err();
        assert!(refused.contains("changed here"), "{refused}");
        assert_eq!(keep.report().unwrap().intent.get(&pad), Some(&give));
    }
}
