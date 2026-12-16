// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the door holds unread or judges two ways (#3, #3b): a hole, a rolled-back record, a correction, a fork.
use super::*;

impl Home {
    fn last(&self) -> OpId {
        self.ops.borrow().last().unwrap().id.clone()
    }
    /// `by` corrects line `target`, saying `instead` in its place if some; the record voids the line, as admission does.
    fn correct(&self, by: &str, target: &OpId, instead: Option<Value>) {
        let at = self.tick();
        let payload = instead.map(
            |act| json!({ "kind": "House-rules/act", "app": "canon", "act": act, "refs": KEYED }),
        );
        let n = self.ops.borrow().len();
        let op = json!({ "id": format!("{n:064x}"), "actor": format!("{by}-key"), "person": by,
            "person_key": format!("{by}-key"), "seq": n, "ts_unix": at, "voided": false, "corrects": target, "payload": payload });
        let mut ops = self.ops.borrow_mut();
        (ops.iter_mut().filter(|o| &o.id == target)).for_each(|o| o.voided = true);
        ops.push(serde_json::from_value(op).unwrap());
    }
    /// `by`'s two acts at one place in their chain, `swapped` the order they arrived in, and the fork admission names.
    fn fork(&self, by: &str, (a, b): (Value, Value), swapped: bool) {
        self.fork_lines(by, (Some(a), Some(b)), swapped);
    }
    /// The same, each line a House rules act or, for none, a line of another app.
    fn fork_lines(&self, by: &str, (a, b): (Option<Value>, Option<Value>), swapped: bool) {
        let at = self.tick();
        for line in [a, b] {
            match line {
                Some(act) => drop(self.write_at(by, act, at)),
                None => drop(self.entry(by, chat(), at)),
            }
        }
        let mut ops = self.ops.borrow_mut();
        let n = ops.len();
        let seq = ops[n - 2].seq;
        ops[n - 1].seq = seq;
        if swapped {
            ops.swap(n - 2, n - 1);
        }
        let mut ids = vec![ops[n - 2].id.clone(), ops[n - 1].id.clone()];
        ids.sort();
        drop(ops);
        let actor = format!("{by}-key");
        let fork = RailGap::SequenceFork { actor, seq, ids };
        self.gaps.borrow_mut().push(fork);
    }
    fn no(&self, by: &str, about: &str) {
        self.write(by, no(about));
    }
}

/// A line of another app, which House rules never reads.
fn chat() -> Value {
    json!({ "kind": "chat/said", "text": "hi" })
}

fn hole(actor: &str) -> RailGap {
    RailGap::SequenceHole {
        actor: actor.into(),
        from: 1,
        to: 1,
    }
}

/// Opted in, and Mira's films rule of two at once, which Kim's yes would make most of the house.
fn waiting_on_kim() -> (Home, String) {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
    (home, rule)
}

fn two() -> Option<NonZeroU16> {
    NonZeroU16::new(2)
}

/// Strict caution: a hole may hide the first House rules act a house ever wrote, so a house with none seen opens nothing.
#[test]
fn a_hole_in_a_members_record_holds_the_house_even_with_no_entry_seen() {
    let quiet = Home::new();
    quiet.ops.borrow_mut().clear();
    quiet.gaps.borrow_mut().push(hole("Sam-key"));
    let missing = Shut(Reason::Incomplete, Whose::Missing("Sam".into()));
    assert_eq!(quiet.read(), Err(missing), "named by his first key");
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    home.gaps.borrow_mut().push(hole("Sam-key"));
    let missing = Shut(Reason::Incomplete, Whose::Missing("Sam".into()));
    assert_eq!(home.read(), Err(missing));
    assert_eq!(home.answer(Who::Owner).0.verdict, Verdict::Inapplicable);
    home.gaps.borrow_mut().clear();
    assert_eq!(home.lend().limit, two(), "the missing part arrived");
}

/// Lines nobody trusted, a fork of no House rules act and a correction of a line not held are no hole in anyone's record.
#[test]
fn a_gap_no_member_wrote_never_holds_the_house() {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let id = home.last();
    let actor = "Kim-key".to_string();
    let unrelated = [
        RailGap::BadSignature {
            id: id.clone(),
            actor: actor.clone(),
        },
        RailGap::UnknownSigner {
            id: id.clone(),
            actor: "stranger".into(),
        },
        RailGap::MalformedLine {
            line: 3,
            error: "torn".into(),
        },
        RailGap::TamperedId {
            claimed: id.clone(),
            derived: id.clone(),
        },
        RailGap::DanglingCorrection {
            by: id.clone(),
            missing: id.clone(),
        },
        RailGap::SequenceFork {
            actor,
            seq: 99,
            ids: vec![id],
        },
    ];
    home.gaps.borrow_mut().extend(unrelated);
    assert_eq!(home.lend().limit, two());
}

/// How `home` reads to Mira through the door, `ops` its record held and `gaps` its own, with the door's file in `dir`.
fn door(dir: &Path, home: &Home, (ops, gaps): (&[AdmittedOp], &[RailGap])) -> (Answer, Whose) {
    let held = record(GROUP, (ops, &home.spans.borrow()[..], gaps)).unwrap();
    let state = read(dir, &mut None, &held, home.clock.get());
    let asked = use_of(&server(), member("Mira-key"));
    let d = group::check(&state, &offer(&server()), &asked);
    (answer_of(d, false, state.recheck), state.whose)
}

/// A record rolled back is a gap in each writer's chain it shortened, across restarts while the folder keeps it.
#[test]
fn a_record_rolled_back_holds_the_house_until_what_it_lost_returns() {
    let dir = tempfile::tempdir().unwrap();
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let ops = home.ops.borrow().clone();
    let read = |ops: &[AdmittedOp], gaps: &[RailGap]| door(dir.path(), &home, (ops, gaps));
    let held = |(a, _): (Answer, Whose)| a.offer.and_then(|o| o.limit);
    assert_eq!(held(read(&ops, &[])), two(), "first seen");
    assert_eq!(
        held(read(&ops, &[])),
        two(),
        "a second read, as after a restart"
    );
    let kim = ops.last().unwrap();
    let before = &ops[..ops.len() - 1];
    let lost = (
        Verdict::Unknown(Reason::Incomplete),
        Whose::Missing("Kim".into()),
    );
    let said = |(a, whose): (Answer, Whose)| (a.verdict, whose);
    assert_eq!(said(read(before, &[])), lost);
    assert_eq!(said(read(before, &[])), lost, "still lost, never forgotten");
    assert_eq!(held(read(&ops, &[])), two(), "it returned");
    // Held still, though no longer counted: a cut, not a loss.
    let cut = RailGap::Removed {
        id: kim.id.clone(),
        actor: kim.actor.clone(),
    };
    assert_ne!(
        read(before, &[cut]).1,
        Whose::Missing("Kim".into()),
        "a cut is no loss"
    );
}

/// A restriction verified here holds after a restart when its entries go missing: never widened to the lender's offer.
#[test]
fn a_remembered_restriction_survives_restart_when_its_entry_goes_missing() {
    let dir = tempfile::tempdir().unwrap();
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let ops = home.ops.borrow().clone();
    let (a, ..) = door(dir.path(), &home, (&ops, &[]));
    assert_eq!(a.offer.and_then(|o| o.limit), two());
    let opted = &ops[..1];
    for _restart in 0..2 {
        let (a, whose) = door(dir.path(), &home, (opted, &[]));
        assert_eq!(a.verdict, Verdict::Unknown(Reason::Incomplete), "{whose:?}");
    }
}

/// A house seen agreeing to set limits stays one when the record that showed it is lost, here Kim's whole part with it.
#[test]
fn a_lost_opt_in_seen_before_still_pauses_under_light_caution_across_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let (home, _) = waiting_on_kim();
    let ops = home.ops.borrow().clone();
    door(dir.path(), &home, (&ops, &[]));
    assert!(!read_kept(dir.path(), GROUP).unwrap().writers.is_empty());
    // A copy with none of it, and a gap in Kim's record, who never wrote House rules: the writers' lost heads and memory.
    for _restart in 0..2 {
        let (a, _) = door(dir.path(), &home, (&[], &[hole("Kim-key")]));
        assert_eq!(a.verdict, Verdict::Unknown(Reason::Incomplete));
    }
    // Sam wrote House rules, seen once; a copy without them and a gap in his record: only the memory knows him.
    let dir = tempfile::tempdir().unwrap();
    let home = quiet(Caution::Light);
    home.entry("Sam", json!({ "kind": "House-rules/act", "app": "canon", "act": { "op": "assert", "text": "x" }, "refs": 7 }), home.tick());
    let ops = home.ops.borrow().clone();
    door(dir.path(), &home, (&ops, &[]));
    let (a, ..) = door(dir.path(), &home, (&[], &[hole("Sam-key")]));
    assert_eq!(
        a.verdict,
        Verdict::Unknown(Reason::Incomplete),
        "a House rules writer seen before"
    );
    let (home, _) = waiting_on_kim();
    let fresh = tempfile::tempdir().unwrap();
    let (a, _) = door(fresh.path(), &home, (&[], &[hole("Kim-key")]));
    assert_eq!(a.verdict, Verdict::Permitted, "never seen here");
}

/// Light's stated limit: a first copy, its House rules all in a tail not seen yet, admits a use the whole rule withholds.
#[test]
fn the_stated_limit_a_first_partial_copy_admits_what_the_whole_rule_withholds() {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let ops = home.ops.borrow().clone();
    let first = tempfile::tempdir().unwrap();
    let (a, _) = door(first.path(), &home, (&ops[..1], &[]));
    assert_eq!(
        a.offer.and_then(|o| o.limit),
        lent().limit,
        "as lent: nothing seen is missing"
    );
    let whole = tempfile::tempdir().unwrap();
    let (a, ..) = door(whole.path(), &home, (&ops, &[]));
    assert_eq!(
        a.offer.and_then(|o| o.limit),
        two(),
        "what the house agreed"
    );
}

/// A group that never wrote House rules, here or ever, stays open through a gap, read after read.
#[test]
fn a_genuinely_unaffected_group_stays_open() {
    let dir = tempfile::tempdir().unwrap();
    let home = quiet(Caution::Light);
    home.entry("Sam", chat(), home.tick());
    let ops = home.ops.borrow().clone();
    for _ in 0..2 {
        let (a, ..) = door(dir.path(), &home, (&ops, &[hole("Sam-key")]));
        assert_eq!(a.offer, Some(lent()));
    }
    let kept = read_kept(dir.path(), GROUP).unwrap();
    assert!(kept.writers.is_empty());
}

/// Continuity lost is never a first use: a failed write, an unread folder, the file deleted once kept, or corrupt.
#[test]
fn continuity_lost_is_never_a_first_use() {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let ops = home.ops.borrow().clone();
    let unread = |dir: &Path| door(dir, &home, (&ops, &[])).0.verdict;
    let file = |dir: &Path| dir.join("house").join(format!("{GROUP}.json"));
    let failing = tempfile::tempdir().unwrap();
    std::fs::write(failing.path().join("house"), "").unwrap();
    assert_eq!(
        unread(failing.path()),
        Verdict::Unknown(Reason::Unread),
        "a write that fails"
    );
    let quiet = quiet(Caution::Light);
    let none = door(failing.path(), &quiet, (&[], &[])).0;
    let unproven = "a folder unread proves no first use";
    assert_eq!(none.verdict, Verdict::Unknown(Reason::Unread), "{unproven}");
    let dir = tempfile::tempdir().unwrap();
    let none = door(dir.path(), &quiet, (&[], &[])).0;
    assert_eq!(none.verdict, Verdict::Permitted, "a group never known");
    assert_eq!(unread(dir.path()), Verdict::Permitted, "first use");
    std::fs::remove_file(file(dir.path())).unwrap();
    assert_eq!(
        unread(dir.path()),
        Verdict::Unknown(Reason::Unread),
        "deleted once kept"
    );
    assert_eq!(
        unread(dir.path()),
        Verdict::Permitted,
        "restored from its mark, the record holding all it verified"
    );
    std::fs::write(file(dir.path()), "{").unwrap();
    assert_eq!(
        unread(dir.path()),
        Verdict::Unknown(Reason::Unread),
        "corrupt"
    );
}

/// The answer of `home` with its line `back` from the last corrected by `by`, and of its twin where `by` writes canon's
/// undoing in House rules instead.
fn corrected(
    home: impl Fn() -> Home,
    by: &str,
    back: usize,
    instead: Option<Value>,
) -> [Result<Offered, Shut>; 2] {
    let fixed = home();
    let at = fixed.clock.get() + 3_600;
    let op = fixed.ops.borrow().iter().rev().nth(back).unwrap().clone();
    let act = serde_json::to_value(op.payload.as_ref().unwrap()).unwrap()["act"].clone();
    let was = Act::new(
        serde_json::from_value(act).unwrap(),
        op.ts_unix,
        human(op.person_key.as_ref().unwrap()),
    );
    fixed.correct(by, &op.id, instead.clone());
    let twin = home();
    twin.write_at(by, json!({ "op": "revert", "targets": [was.id] }), at);
    if let Some(instead) = instead {
        twin.write_at(by, instead, at);
    }
    [fixed.read(), twin.read()]
}

fn adopted() -> (Home, String) {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    (home, rule)
}

/// A correction is its writer taking it back, judged as the same undoing in House rules: after adoption it repeals nothing.
#[test]
fn a_signed_correction_after_adoption_is_judged_as_canon_judges_an_undoing() {
    assert_eq!(adopted().0.lend().limit, two(), "the clean control");
    let [fixed, twin] = corrected(|| adopted().0, "Kim", 0, None);
    assert_eq!(fixed, twin);
    assert_eq!(
        fixed.map(|o| o.limit),
        Ok(two()),
        "canon keeps a rule agreed when a yes it counted is taken back later"
    );
    let (home, _) = adopted();
    home.correct("Kim", &home.last(), None);
    let slice = home.reading().slice;
    let ops: Vec<_> = (slice.acts.iter())
        .map(|a| serde_json::to_value(&a.kind).unwrap()["op"].clone())
        .collect();
    assert_eq!(
        ops.iter().filter(|k| *k == "position").count(),
        2,
        "the corrected yes is kept: {ops:?}"
    );
    assert_eq!(ops.iter().filter(|k| *k == "revert").count(), 1, "{ops:?}");
    // Mira takes back the rule she proposed after it was agreed: what canon makes of that undoing, never an erasure.
    let [fixed, twin] = corrected(|| adopted().0, "Mira", 1, None);
    assert_eq!(fixed, twin);
}

/// Before anyone agreed it, a rule its writer corrected away is gone: the undoing does something, as canon has it.
#[test]
fn a_rule_corrected_away_before_it_was_agreed_never_comes_in() {
    let home = Home::opted_in();
    let rule = home.propose("Kim", json!({ "at_once": 2 }));
    let assert = home.last();
    home.correct("Kim", &assert, None);
    home.yes("Sam", &rule);
    assert_eq!(home.lend(), lent());
}

/// A yes taken back before agreement is judged as canon judges it written in Group rules: it counts for nothing.
#[test]
fn a_yes_taken_back_before_adoption_is_judged_as_canon_judges_it() {
    let four = || {
        let home = Home::opted_in();
        let leo = Span {
            person: Person::parse("Leo").unwrap(),
            joined: Some(home.tick()),
            left: None,
            person_key: "Leo-key".into(),
        };
        home.spans.borrow_mut().push(leo);
        let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
        home.yes("Kim", &rule);
        home
    };
    assert_eq!(four().lend(), lent(), "two of four");
    let r = four().ops.borrow().iter().rev().nth(1).unwrap().clone();
    let act = serde_json::to_value(r.payload.as_ref().unwrap()).unwrap()["act"].clone();
    let rule = Act::new(
        serde_json::from_value(act).unwrap(),
        r.ts_unix,
        human("Mira-key"),
    )
    .id
    .to_string();
    for instead in [None, Some(no(&rule))] {
        let fixed = four();
        fixed.correct("Kim", &fixed.last(), instead.clone());
        let twin = four();
        let at = twin.clock.get() + 3_600;
        let kims = twin.ops.borrow().last().unwrap().clone();
        let was = Act::new(
            serde_json::from_value(yes(&rule)).unwrap(),
            kims.ts_unix,
            human("Kim-key"),
        );
        twin.write_at("Kim", json!({ "op": "revert", "targets": [was.id] }), at);
        if let Some(i) = instead.clone() {
            twin.write_at("Kim", i, at);
        }
        let then = |h: Home| {
            h.yes("Sam", &rule);
            h.lend()
        };
        let (fixed, twin) = (then(fixed), then(twin));
        assert_eq!(fixed, twin, "{instead:?}");
        // A yes its writer took back counts for nothing, as canon-core folds it (eudoxia dual_run.rs `BY_DESIGN`).
        assert_eq!(fixed.limit, lent().limit, "two of four, the yes taken back");
    }
}

/// A correction saying something new in its place is the undoing and the new act, as canon reads the two.
#[test]
fn a_correction_with_a_new_answer_is_the_undoing_and_the_answer() {
    let rule = adopted().1;
    let [fixed, twin] = corrected(|| adopted().0, "Kim", 0, Some(no(&rule)));
    assert_eq!(fixed, twin);
    assert_eq!(
        fixed.map(|o| o.limit),
        Ok(two()),
        "agreed before Kim changed her answer"
    );
}

/// The lawful way to change an agreed rule is the house's own: a supersession agreed by most of it.
#[test]
fn a_lawful_supersession_changes_the_rule_and_a_correction_beside_it_moves_nothing_else() {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let new = home.supersede("Mira", &rule, json!({ "lend": "films", "at_once": 3 }));
    home.yes("Kim", &new);
    assert_eq!(home.lend().limit, NonZeroU16::new(3));
    home.write("Sam", json!({ "op": "assert", "text": "Tea on Sundays" }));
    home.correct("Sam", &home.last(), None);
    assert_eq!(home.lend().limit, NonZeroU16::new(3));
}

/// Kim's yes and no at one place in her chain: neither is picked by which arrived first, and both never count.
#[test]
fn a_fork_that_decides_a_rule_holds_only_that_rule_in_either_order() {
    for swapped in [false, true] {
        let (home, rule) = waiting_on_kim();
        home.fork("Kim", (yes(&rule), no(&rule)), swapped);
        let forked = Shut(Reason::Unsure, Whose::Forked("Kim".into()));
        assert_eq!(home.read(), Err(forked), "swapped {swapped}");
        let (a, _) = home.answer(member("Mira-key"));
        let b = home.decided(&books(), member("Mira-key")).0;
        assert_eq!(
            b.verdict,
            Verdict::Permitted,
            "books, which the rule never names, stays open"
        );
        assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsure));
        assert_eq!(home.answer(Who::Owner).0.verdict, Verdict::Inapplicable);
    }
}

/// The house moves on: Sam's yes makes the rule most of the house whichever Kim meant. Kim's fresh answer is evidence,
/// but settles nothing alone.
#[test]
fn a_fork_recovers_when_its_answer_no_longer_decides() {
    let (home, rule) = waiting_on_kim();
    home.fork("Kim", (yes(&rule), no(&rule)), false);
    home.yes("Sam", &rule);
    assert_eq!(home.lend().limit, two());
    let (home, rule) = waiting_on_kim();
    home.fork("Kim", (yes(&rule), no(&rule)), false);
    home.yes("Kim", &rule);
    let forked = Shut(Reason::Unsure, Whose::Forked("Kim".into()));
    assert_eq!(home.read(), Err(forked), "Kim answered again");
    let (home, rule) = waiting_on_kim();
    home.fork("Kim", (no(&rule), no(&rule)), true);
    home.no("Sam", &rule);
    assert_eq!(home.lend(), lent(), "turned down whichever");
}

/// A fork's shape, by name, and how `Home` comes to it, given the rule's id.
type Shape = (&'static str, fn(&Home, &str));

/// Each fork no two readings tell whole holds what Kim's acts from there decide; books, which none names, stays open.
#[test]
fn a_fork_no_two_readings_tell_whole_holds_what_it_could_decide() {
    let forked = Shut(Reason::Unsure, Whose::Forked("Kim".into()));
    let shapes: [Shape; 5] = [
        ("a branch with no House rules act", |h, r| {
            h.fork_lines("Kim", (Some(yes(r)), None), false)
        }),
        ("a successor on one branch", |h, r| {
            h.fork_lines("Kim", (None, None), false);
            h.yes("Kim", r);
        }),
        ("branches of unequal length", |h, r| {
            h.fork_lines("Kim", (Some(yes(r)), None), true);
            h.entry("Kim", chat(), h.tick());
        }),
        ("a correction on a branch", |h, r| {
            h.fork_lines("Kim", (Some(yes(r)), Some(no(r))), false);
            let no = h.last();
            h.correct("Kim", &no, None);
        }),
        ("a later act alone at its place", |h, r| {
            h.fork_lines("Kim", (None, None), false);
            h.entry("Kim", chat(), h.tick());
            h.yes("Kim", r);
        }),
    ];
    for (shape, make) in shapes {
        let (home, rule) = waiting_on_kim();
        make(&home, &rule);
        assert_eq!(
            home.read(),
            Err(Shut(forked.0, forked.1.clone())),
            "{shape}"
        );
        let b = home.decided(&books(), member("Mira-key")).0;
        assert_eq!(b.verdict, Verdict::Permitted, "{shape}: books");
    }
}

/// The same act twice at one place is one act, never a conflict; two that differ but decide nothing hold nothing.
#[test]
fn a_duplicate_is_told_apart_from_a_deciding_fork() {
    let (home, rule) = waiting_on_kim();
    home.fork("Kim", (yes(&rule), yes(&rule)), false);
    assert_eq!(home.lend().limit, two(), "one yes");
    let (home, rule) = waiting_on_kim();
    home.yes("Sam", &rule);
    home.fork("Kim", (yes(&rule), no(&rule)), true);
    assert_eq!(home.lend().limit, two(), "most of the house either way");
}

#[test]
fn the_words_say_whose_record_and_what_to_do() {
    let missing = Shut(Reason::Incomplete, Whose::Missing("Kim".into()));
    assert_eq!(
        missing.words("Films"),
        "We're missing part of Kim's record of Group rules, so Films stays closed until it arrives."
    );
    let forked = Shut(Reason::Unsure, Whose::Forked("Kim".into()));
    assert_eq!(
        forked.words("Films"),
        "We have two different versions of some of Kim's Group rules answers, so Films stays closed until the rest of your group's answers decide it either way."
    );
}

/// A group with no House rules entry anywhere, and a hole in Sam's record, under `caution`.
fn quiet(caution: Caution) -> Home {
    let quiet = Home::new();
    quiet.ops.borrow_mut().clear();
    quiet.gaps.borrow_mut().push(hole("Sam-key"));
    quiet.caution.set(caution);
    quiet
}

/// Light caution, the default: a group showing no sign of House rules stays as lent through a hole, and says so.
#[test]
fn light_caution_lets_a_group_with_no_house_rules_through_a_hole() {
    let light = quiet(Caution::Light);
    assert_eq!(light.lend(), lent());
    let strict = quiet(Caution::Strict).answer(member("Mira-key")).0;
    assert_eq!(strict.verdict, Verdict::Unknown(Reason::Incomplete));
    assert_eq!(
        light.answer(Who::Owner).0.verdict,
        Verdict::Inapplicable,
        "the owner's own use is never the group's"
    );
}

/// Light caution still pauses a house that agreed, or may have agreed, to set limits.
#[test]
fn light_caution_pauses_an_opted_in_house_with_a_hole() {
    let (home, _) = waiting_on_kim();
    home.caution.set(Caution::Light);
    home.gaps.borrow_mut().push(hole("Kim-key"));
    let missing = Shut(Reason::Incomplete, Whose::Missing("Kim".into()));
    assert_eq!(
        home.read(),
        Err(missing),
        "Kim wrote no House rules, but her house did"
    );
}

/// Light caution pauses on a hole in the record of someone who wrote House rules, though none of it counts yet.
#[test]
fn light_caution_pauses_on_a_hole_in_a_house_rules_writers_record() {
    let home = quiet(Caution::Light);
    let unread = json!({ "kind": "House-rules/act", "app": "canon", "act": { "op": "assert", "text": "x" }, "refs": 7 });
    home.entry("Sam", unread, home.tick());
    let missing = Shut(Reason::Incomplete, Whose::Missing("Sam".into()));
    assert_eq!(home.read(), Err(missing));
    let other = quiet(Caution::Light);
    other.entry(
        "Sam",
        json!({ "kind": "chat/said", "text": "hi" }),
        other.tick(),
    );
    assert_eq!(other.lend(), lent(), "Sam wrote no House rules");
}

/// Requests judging one group at once as its record grows: none paused or unreadable, kept writers only grow. Planted:
/// an owner per call.
#[test]
fn requests_judging_one_house_at_once_never_lose_what_it_verified() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Arc;
    const THREADS: usize = 8;
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    home.yes("Sam", &rule);
    let (ops, spans) = (home.ops.borrow().clone(), home.spans.borrow().clone());
    let (ops, spans) = (Arc::new(ops), Arc::new(spans));
    let (now, first) = (home.clock.get(), 2);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _in = rt.enter();
    for round in 0..40 {
        let dir = tempfile::tempdir().unwrap();
        let (groups, stage) = (Groups::default(), Arc::new(AtomicUsize::new(first)));
        let start = std::sync::Barrier::new(THREADS + 1);
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    start.wait();
                    let mut seen = 0;
                    loop {
                        let (all, spans, stage) = (ops.clone(), spans.clone(), stage.clone());
                        let at = dir.path().to_path_buf();
                        // The record read in the owner's turn, as house.rs `state` reads the rail's.
                        let judge = move |held: &mut Held| {
                            let n = stage.load(SeqCst);
                            let state = turned(
                                at.as_path(),
                                held,
                                (GROUP, &all[..n], &spans[..], &[]),
                                now,
                            );
                            let state = state.unwrap();
                            let asked = use_of(&server(), member("Mira-key"));
                            let d = group::check(&state, &offer(&server()), &asked);
                            // Read in the turn, as the door reads them: between turns another may be mid-write.
                            let kept = read_kept(at.as_path(), GROUP);
                            let writers = kept.expect("the house's file reads").writers.len();
                            (answer_of(d, false, None), n, writers)
                        };
                        let (a, n, writers) = rt.block_on(groups.turn(GROUP, judge)).unwrap();
                        assert_eq!(a.verdict, Verdict::Permitted, "round {round}, {n} entries");
                        assert!(
                            writers >= seen,
                            "round {round}: {writers} writers after {seen}"
                        );
                        seen = writers;
                        if n == ops.len() {
                            break;
                        }
                    }
                });
            }
            start.wait();
            for n in first + 1..=ops.len() {
                stage.store(n, SeqCst);
                std::thread::yield_now();
            }
        });
        let kept = read_kept(dir.path(), GROUP).unwrap();
        let all: BTreeSet<_> = ["Mira-key", "Sam-key", "Kim-key"].map(String::from).into();
        assert_eq!(kept.writers, all, "round {round}");
    }
}

/// One house judged while another's turn is taken: it never waits for the other. Planted: one owner for every house.
#[test]
fn two_houses_judge_at_once() {
    let rt = &tokio::runtime::Runtime::new().unwrap();
    let groups = rt.block_on(async { Groups::default() });
    let ((told, heard), (holding, held)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
    let terrace = &groups;
    std::thread::scope(|s| {
        let waited = s.spawn(move || {
            let hold = move |_: &mut Held| {
                holding.send(()).unwrap();
                heard.recv_timeout(std::time::Duration::from_secs(5))
            };
            rt.block_on(terrace.turn("terrace", hold)).unwrap()
        });
        // Once the terrace is held: this house is judged, and tells the terrace so.
        held.recv().unwrap();
        let tell = move |_: &mut Held| told.send(()).is_ok();
        rt.block_on(groups.turn(GROUP, tell)).unwrap();
        assert!(
            waited.join().unwrap().is_ok(),
            "house waited on the terrace's turn"
        );
    });
}

/// One record, two histories: where its rule was seen, its loss pauses; never seen, a partial copy is as lent. Planted:
/// the kept file read as none.
#[test]
fn one_present_record_pauses_only_where_its_restriction_was_seen_and_recovers_when_restored() {
    let (home, rule) = waiting_on_kim();
    home.yes("Kim", &rule);
    let ops = home.ops.borrow().clone();
    let (seen, fresh) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, ..) = door(seen.path(), &home, (&ops, &[]));
    assert_eq!(
        a.offer.and_then(|o| o.limit),
        two(),
        "the restriction, seen"
    );
    // Each call a restart: the file alone carries what was seen.
    let present = &ops[..1];
    let (remembered, _) = door(seen.path(), &home, (present, &[]));
    assert_eq!(
        remembered.verdict,
        Verdict::Unknown(Reason::Incomplete),
        "seen, then lost"
    );
    let (unseen, _) = door(fresh.path(), &home, (present, &[]));
    assert_eq!(
        (unseen.verdict, unseen.offer.and_then(|o| o.limit)),
        (Verdict::Permitted, lent().limit),
        "never seen here: the stated limit"
    );
    for (dir, was) in [(seen.path(), "seen"), (fresh.path(), "unseen")] {
        let (a, _) = door(dir, &home, (&ops, &[]));
        assert_eq!(a.offer.and_then(|o| o.limit), two(), "{was}, restored");
    }
}
