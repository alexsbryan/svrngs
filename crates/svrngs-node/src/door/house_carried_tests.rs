// SPDX-License-Identifier: AGPL-3.0-or-later
//! The owner's read (house.rs `turned`, eudoxia's `advance`) against the whole read (`read`, folded anew), turn by
//! turn.
use super::*;

/// One history read both ways, each in its own folder, the owner's held across turns as each owner holds it.
struct Both {
    home: Home,
    gaps: Vec<RailGap>,
    owner: (tempfile::TempDir, Held),
    whole: (tempfile::TempDir, Option<Kept>),
    carried: usize,
}

impl Both {
    fn new(home: Home) -> Self {
        let dir = || tempfile::tempdir().unwrap();
        Self {
            home,
            gaps: Vec::new(),
            owner: (dir(), Held::default()),
            whole: (dir(), None),
            carried: 0,
        }
    }

    /// Both reads of `ops` now: state, evidence, decisions and what was learned alike. Whether the owner's was read
    /// on.
    fn same(&mut self, ops: &[AdmittedOp], what: &str) -> bool {
        let (spans, now) = (self.home.spans.borrow().clone(), self.home.clock.get());
        let before = self.owner.1.wired.carried;
        let owned = turned(
            self.owner.0.path(),
            &mut self.owner.1,
            (GROUP, ops, &spans, &self.gaps),
            now,
        )
        .unwrap();
        let carried = self.owner.1.wired.carried != before;
        let rec = record(GROUP, (ops, &spans[..], &self.gaps[..])).unwrap();
        let whole = read(self.whole.0.path(), &mut self.whole.1, &rec, now);
        assert_eq!(owned, whole, "{what}: the state");
        assert_eq!(
            owned.evidence, whole.evidence,
            "{what}: the evidence a receipt carries"
        );
        for who in [
            member("Mira-key"),
            member("Kim-key"),
            Who::Guest,
            Who::Owner,
        ] {
            let decide = |s: &GroupState| {
                group::check(s, &offer(&server()), &use_of(&server(), who.clone()))
            };
            assert_eq!(decide(&owned), decide(&whole), "{what}: {who:?}");
        }
        let learned = |k: &Option<Kept>| k.as_ref().map(|k| k.at.learned.clone());
        assert_eq!(
            learned(&self.owner.1.kept),
            learned(&self.whole.1),
            "{what}: what was learned"
        );
        self.carried += usize::from(carried);
        carried
    }

    fn ops(&self) -> Vec<AdmittedOp> {
        self.home.ops.borrow().clone()
    }

    fn chat(&self, by: &str) {
        self.home.entry(
            by,
            json!({ "kind": "chat/said", "text": "hi" }),
            self.home.tick(),
        );
    }

    /// `by` corrects line `target`, voiding it as admission does: only the void, nothing said in its place.
    fn correct(&self, by: &str, target: &OpId) {
        self.correct_as(by, target, true);
    }

    /// The same, the target voided or, as a carrier may hand it, not.
    fn correct_as(&self, by: &str, target: &OpId, void: bool) {
        let at = self.home.tick();
        let n = self.home.ops.borrow().len();
        let op = json!({ "id": format!("{n:064x}"), "actor": format!("{by}-key"), "person": by,
            "person_key": format!("{by}-key"), "seq": n, "ts_unix": at, "voided": false, "corrects": target });
        let mut ops = self.home.ops.borrow_mut();
        (ops.iter_mut().filter(|o| &o.id == target && void)).for_each(|o| o.voided = true);
        ops.push(serde_json::from_value(op).unwrap());
    }
}

/// A house with a rule of two most of it agreed.
fn agreed_house() -> Both {
    let home = Home::opted_in();
    home.caution.set(Caution::Light);
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
    home.yes("Kim", &rule);
    Both::new(home)
}

/// Chat lines appended one by one, and one read twice: carried over, and alike in all. Planted: the evidence left as
/// the last fold's.
#[test]
fn a_chat_line_appended_is_carried_over_and_reads_as_the_whole() {
    let mut both = agreed_house();
    assert!(
        !both.same(&both.ops(), "agreed"),
        "a first read folds whole"
    );
    for n in 0..4 {
        both.chat(["Sam", "Kim", "Mira", "Sam"][n]);
        assert!(
            both.same(&both.ops(), &format!("chat {n}")),
            "chat {n}: carried over"
        );
        assert!(
            !both.same(&both.ops(), &format!("chat {n} again")),
            "unmoved: as last read"
        );
    }
    // A line of the same second sorted in before the last, as admission orders by (time, actor, place, id).
    both.chat("Kim");
    assert!(both.same(&both.ops(), "Kim's line"), "carried over");
    both.chat("Mira");
    let mut ops = both.ops();
    let n = ops.len();
    ops.swap(n - 2, n - 1);
    assert!(
        both.same(&ops, "Mira's line sorted in before Kim's"),
        "read on from where it differs"
    );
    // A quiet group, no rule ever: the same.
    let mut quiet = Both::new(Home::new());
    quiet.home.ops.borrow_mut().clear();
    quiet.chat("Sam");
    quiet.same(&quiet.ops(), "quiet");
    quiet.chat("Kim");
    assert!(quiet.same(&quiet.ops(), "quiet, chat"), "carried over");
}

/// A correction, and a correction of that correction, each folded whole and alike. Planted: a line that corrects
/// carried over.
#[test]
fn a_correction_of_a_correction_reads_as_the_whole() {
    let mut both = agreed_house();
    both.same(&both.ops(), "agreed");
    let yes = both.home.ops.borrow().last().unwrap().id.clone();
    both.correct("Kim", &yes);
    assert!(
        !both.same(&both.ops(), "the yes corrected"),
        "a correction folds whole"
    );
    let first = both.home.ops.borrow().last().unwrap().id.clone();
    both.correct("Kim", &first);
    assert!(
        !both.same(&both.ops(), "the correction corrected"),
        "and so does its correction"
    );
    both.chat("Sam");
    both.same(&both.ops(), "a chat line after");
    // A correction whose target the record still holds unvoided: the engine reads it from `corrects` alone.
    let rule = both
        .home
        .propose("Sam", json!({ "lend": "films", "at_once": 3 }));
    both.same(&both.ops(), "another rule");
    let line = both.home.ops.borrow().last().unwrap().id.clone();
    both.correct_as("Sam", &line, false);
    assert!(
        !both.same(&both.ops(), "a correction, its target unvoided"),
        "folded whole: {rule}"
    );
}

/// A fork in Kim's chain, then lines: Kim's folded whole, Sam's read on. Planted: a line of an actor a gap names read
/// on.
#[test]
fn a_fork_with_a_tail_reads_as_the_whole_and_only_an_unrelated_line_is_carried() {
    let mut both = agreed_house();
    let rule = both
        .home
        .propose("Mira", json!({ "lend": "films", "at_once": 1 }));
    let at = both.home.tick();
    both.home.write_at("Kim", yes(&rule), at);
    both.home.write_at("Kim", no(&rule), at);
    let fork = {
        let mut ops = both.home.ops.borrow_mut();
        let n = ops.len();
        let seq = ops[n - 2].seq;
        ops[n - 1].seq = seq;
        let mut ids = vec![ops[n - 2].id.clone(), ops[n - 1].id.clone()];
        ids.sort();
        RailGap::SequenceFork {
            actor: "Kim-key".into(),
            seq,
            ids,
        }
    };
    both.gaps.push(fork);
    both.same(&both.ops(), "forked");
    both.chat("Kim");
    assert!(
        !both.same(&both.ops(), "the forked writer's line after"),
        "folded whole"
    );
    both.chat("Sam");
    assert!(
        both.same(&both.ops(), "an unrelated line after"),
        "carried over"
    );
}

/// Kept, then a restart with the record rolled back, then whole again: each read alike, cold and as held.
#[test]
fn a_rollback_after_a_restart_reads_as_the_whole() {
    let mut both = agreed_house();
    both.chat("Sam");
    let ops = both.ops();
    both.same(&ops, "whole");
    both.chat("Kim");
    both.same(&both.ops(), "a chat line");
    (both.owner.1, both.whole.1) = (Held::default(), None);
    both.same(&ops[..3], "rolled back after a restart");
    both.same(&ops[..3], "rolled back, read again");
    both.same(&both.ops(), "whole again");
    both.chat("Mira");
    both.same(&both.ops(), "and a line after");
}

/// Whose an entry is, said anew, and an unread turn between folds: each as the whole. Planted: a first key read by id
/// alone.
#[test]
fn an_entry_said_anew_and_a_turn_passed_by_read_as_the_whole() {
    let mut both = agreed_house();
    both.same(&both.ops(), "agreed");
    let mut ops = both.ops();
    let yes = ops.len() - 1;
    ops[yes].person_key = Some("Sam-key".into());
    both.same(&ops, "the yes said as Sam's");
    both.same(&both.ops(), "the yes Kim's again");
    // Each held dropped (a failed write) and both files lost: a turn read unread, a rule written, then a chat line.
    (both.owner.1.kept, both.whole.1) = (None, None);
    for dir in [both.owner.0.path(), both.whole.0.path()] {
        std::fs::write(kept_at(dir, GROUP, "json"), "{").unwrap();
    }
    both.home
        .propose("Sam", json!({ "lend": "films", "at_once": 4 }));
    both.same(&both.ops(), "lost, a rule written");
    both.chat("Kim");
    both.same(&both.ops(), "a chat line after");
}
