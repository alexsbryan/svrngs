// SPDX-License-Identifier: AGPL-3.0-or-later
//! Houses as people run them, read as the door reads them: each story says whether that is what the house would want
//! (HOLDS) or not (BREAKS).
use super::*;

const DAY: i64 = 86_400;

impl Home {
    /// `people` from the start, deciding by `way` (as the page's first question writes it), all in no room.
    fn of(people: &[&str], way: Value) -> Self {
        let span = |p: &&str| Span {
            person: Person::parse(p).unwrap(),
            joined: None,
            left: None,
            person_key: format!("{p}-key"),
        };
        let home = Self {
            spans: RefCell::new(people.iter().map(span).collect()),
            ops: RefCell::new(Vec::new()),
            gaps: RefCell::new(Vec::new()),
            clock: Cell::new(T0),
            caution: Cell::new(Caution::Strict),
        };
        let first = people[0];
        home.write(
            first,
            json!({ "op": "ratification", "text": "How we decide.", "rule": way }),
        );
        home
    }
    fn wait(&self, secs: i64) {
        self.clock.set(self.clock.get() + secs);
    }
    fn room_by(&self, by: &str, way: Value) -> String {
        let room = json!({ "op": "ratification", "text": "Lend rules.", "rule": way, "scope": ROOT, "governs": "all" });
        self.write(by, room)
    }
    fn joins(&self, who: &str, key: &str) {
        let at = self.tick();
        self.spans.borrow_mut().push(Span {
            person: Person::parse(who).unwrap(),
            joined: Some(at),
            left: None,
            person_key: key.into(),
        });
    }
    /// Whether the group agreed its room for limits: a procedure in force for that scope.
    fn opted(&self) -> bool {
        let procedures = self.state().procedures;
        procedures
            .iter()
            .any(|(scope, _)| scope.as_deref() == Some(ROOT))
    }
}

fn story(name: &str, verdict: &str, what: &str) {
    println!("STORY {verdict:<6} {name}: {what}");
}

fn consent() -> Value {
    json!({ "rule": "consent", "days": 2 })
}

// ── nobody answers ──

#[test]
fn a_house_where_nobody_answers_but_one_still_decides_by_consent() {
    // Five people, consent by two days' silence: Mira does everything, nobody else opens the page.
    let home = Home::of(&["Mira", "Sam", "Kim", "Leo", "Ana"], consent());
    home.room_by("Mira", consent());
    home.wait(DAY);
    let early = home.opted();
    home.wait(DAY + 3_600);
    let opted = home.opted();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    home.wait(2 * DAY + 3_600);
    let _ = rule;
    let limit = home.lend().limit;
    assert!(!early && opted, "opted in only after two quiet days");
    assert_eq!(limit, NonZeroU16::new(2));
    story(
        "silent consent house",
        "HOLDS",
        "one active person opts in and sets a limit after two quiet days each; anyone could have objected",
    );
}

#[test]
fn a_majority_house_where_most_never_answer_never_opts_in() {
    let home = Home::of(
        &["Mira", "Sam", "Kim", "Leo", "Ana"],
        json!({ "rule": "majority" }),
    );
    let room = home.room_by("Mira", json!({ "rule": "majority" }));
    home.yes("Sam", &room);
    home.wait(30 * DAY);
    assert!(!home.opted());
    story(
        "majority, 2 of 5 active",
        "STUCK",
        "a month later the house has still not opted in: 2 yes of 5 is not most; nothing says who is missing",
    );
}

// ── someone vanishes ──

#[test]
fn a_member_whose_computer_vanished_holds_an_everyone_agrees_house_forever() {
    // Kim's laptop died and Kim stopped using svrngs; nobody removed Kim, so svrngs still says Kim stands.
    let home = Home::of(&["Mira", "Sam", "Kim"], json!({ "rule": "unanimous" }));
    let room = home.room_by("Mira", json!({ "rule": "majority" }));
    home.yes("Sam", &room);
    home.wait(365 * DAY);
    assert!(!home.opted());
    story(
        "ghost in everyone-agrees",
        "STUCK",
        "a year on, one vanished member blocks the opt-in; removal is the keeper's, and nothing points the house at it",
    );
}

#[test]
fn a_limit_adopted_before_someone_vanished_can_never_be_lifted_in_an_everyone_agrees_room() {
    let home = Home::of(&["Mira", "Sam", "Kim"], json!({ "rule": "majority" }));
    let room = home.room_by("Mira", json!({ "rule": "unanimous" }));
    home.yes("Sam", &room);
    let rule = home.propose("Mira", json!({ "at_once": 1 }));
    home.yes("Sam", &rule);
    home.yes("Kim", &rule);
    // Kim vanishes. Mira and Sam want the limit gone.
    let lift = home.write(
        "Mira",
        json!({ "op": "retract", "target": rule, "rationale": "too tight" }),
    );
    home.yes("Sam", &lift);
    home.wait(90 * DAY);
    assert_eq!(home.lend().limit, NonZeroU16::new(1));
    story(
        "ghost holds a limit",
        "STUCK",
        "a limit stays one-at-a-time for months; the lender's own un-lend is the only way out",
    );
}

// ── people arrive ──

#[test]
fn newcomers_who_never_vote_raise_the_bar_for_everything_proposed_after_they_join() {
    let home = Home::of(&["Mira", "Sam", "Kim"], json!({ "rule": "majority" }));
    let room = home.room_by("Mira", json!({ "rule": "majority" }));
    home.yes("Sam", &room);
    for (who, key) in [("Leo", "Leo-key"), ("Ana", "Ana-key"), ("Ivy", "Ivy-key")] {
        home.joins(who, key);
    }
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    home.yes("Sam", &rule);
    home.yes("Kim", &rule);
    assert_eq!(home.lend(), lent());
    story(
        "three quiet newcomers",
        "STUCK",
        "all three original members agree and it doesn't pass: 3 of 6 is not most",
    );
}

// ── rules typed the lazy way ──

#[test]
fn adopting_a_looser_rule_beside_a_tighter_one_does_not_loosen() {
    let home = Home::opted_in();
    let two = home.propose("Mira", json!({ "at_once": 2 }));
    home.yes("Sam", &two);
    // "Let's make it four" — proposed as a new rule, not as a change of the old one.
    let four = home.propose("Kim", json!({ "at_once": 4 }));
    home.yes("Sam", &four);
    assert_eq!(home.lend().limit, NonZeroU16::new(2));
    story(
        "raise by a new rule",
        "SURPRISE",
        "the house agreed 'four at once' and it is still two: the narrower holds until the old rule is replaced",
    );
}

#[test]
fn a_members_list_written_with_names_shuts_out_everyone_it_meant_to_let_in() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "members": ["Mira", "Kim"] }));
    home.yes("Sam", &rule);
    for key in ["Mira-key", "Kim-key"] {
        assert_eq!(
            home.ask(member(key)),
            Err(Shut(Reason::Members, Whose::Nobody))
        );
    }
    story(
        "names, not keys",
        "BREAKS",
        "a hand-written members list of names shuts out every member, the named ones too",
    );
}

#[test]
fn a_mistyped_value_is_agreed_and_shuts_the_lend_saying_why() {
    for (typed, value) in [
        ("a typo'd field", json!({ "atonce": 2 })),
        ("a number as text", json!({ "at_once": "2" })),
        ("zero", json!({ "at_once": 0 })),
    ] {
        let home = Home::opted_in();
        let rule = home.propose("Mira", value);
        home.yes("Sam", &rule);
        assert_eq!(
            home.read(),
            Err(Shut(Reason::Unreadable, Whose::Nobody)),
            "{typed}"
        );
    }
    story(
        "mistyped value",
        "HOLDS",
        "the house agrees a limit the door can't read: the lend shuts, and its words say the house's rule can't be read",
    );
}

#[test]
fn a_lend_its_lender_renamed_slips_out_from_under_its_rule() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "lend": "movies", "at_once": 1 }));
    home.yes("Sam", &rule);
    // The house wrote the rule about "movies"; Ada renamed the lend "films" last week.
    assert_eq!(home.lend(), lent());
    story(
        "renamed lend",
        "BREAKS",
        "a rule names a lend by its name, so a rename quietly ends the rule",
    );
}

// ── who is who ──

#[test]
fn a_newcomer_who_takes_a_leavers_name_never_answers_in_the_leavers_place() {
    // Two standing people never share a name (register.rs NameTaken), but a name frees when its person leaves.
    let home = Home::of(
        &["Mira", "Sam", "Kim", "Leo", "Ana"],
        json!({ "rule": "majority" }),
    );
    let room = home.room_by("Mira", json!({ "rule": "majority" }));
    home.yes("Sam", &room);
    for s in home
        .spans
        .borrow_mut()
        .iter_mut()
        .filter(|s| s.person.name().as_str() == "Sam")
    {
        s.left = Some(home.clock.get() + 1);
    }
    home.wait(DAY);
    home.joins("Sam", "second-Sam-key");
    // The second Sam objects; by name it was the first Sam's yes he took back.
    let no =
        json!({ "op": "position", "about": room, "pull": "against", "because": "I wasn't here." });
    home.write("Sam", no);
    home.ops.borrow_mut().last_mut().unwrap().person_key = Some("second-Sam-key".into());
    home.yes("Kim", &room);
    assert!(
        home.opted(),
        "Mira, the first Sam (his own yes, given while he stood) and Kim: 3 of 5"
    );
    // Compatibility (none admitted, DESIGN §3): written for "Sam" while the first Sam stood, his, and still his later.
    let them = Home::of(&["Mira", "Sam", "Kim"], json!({ "rule": "majority" }));
    let room = them.room_by("Mira", json!({ "rule": "majority" }));
    them.write("Kim", yes(&room));
    them.ops.borrow_mut().last_mut().unwrap().on_behalf_of = Some("Sam".into());
    assert!(them.opted(), "one Sam: the yes is his");
    them.spans.borrow_mut()[1].left = Some(them.clock.get() + 1);
    them.wait(DAY);
    them.joins("Sam", "second-Sam-key");
    assert!(them.opted(), "a later namesake never changes whose it was");
    story(
        "a second Sam",
        "HOLDS",
        "the first Sam's yes stays his and the second Sam's answer is his own; an older yes for 'Sam' (compatibility) too",
    );
}

#[test]
fn someone_who_left_and_came_back_with_a_new_phone_is_shut_out_by_a_members_list() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "members": ["Mira-key", "Kim-key"] }));
    home.yes("Sam", &rule);
    // Kim lost her phone, left, and was invited back: a new first key.
    for s in home
        .spans
        .borrow_mut()
        .iter_mut()
        .filter(|s| s.person.name().as_str() == "Kim")
    {
        s.left = Some(home.clock.get());
    }
    home.joins("Kim", "Kim-new-key");
    assert_eq!(
        home.ask(member("Kim-new-key")),
        Err(Shut(Reason::Members, Whose::Nobody))
    );
    story(
        "Kim's new phone",
        "BREAKS",
        "a member back with a new key is no longer the member the house named",
    );
}

// ── clocks ──

#[test]
fn a_yes_from_a_computer_whose_clock_is_behind_counts_for_nothing() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    // Sam's laptop is a day behind: his yes is dated before the rule was written.
    let at = home.clock.get() - DAY;
    home.write_at("Sam", yes(&rule), at);
    let counted = home.lend().limit == NonZeroU16::new(2);
    story(
        "Sam's slow clock",
        if counted { "HOLDS" } else { "BREAKS" },
        if counted {
            "his yes counts"
        } else {
            "his yes, dated before the rule, is not counted, and nothing tells him"
        },
    );
}

#[test]
fn a_computer_whose_clock_runs_days_ahead_ends_a_consent_wait_at_once() {
    // Mira's laptop runs a week fast: she opens a room, proposes, and touches the page again, all within the hour.
    let home = Home::of(&["Mira", "Sam", "Kim", "Leo", "Ana"], consent());
    let real = home.clock.get();
    let at = |days: i64| real + 7 * DAY + days * DAY;
    let room = json!({ "op": "ratification", "text": "Lend rules.", "rule": consent(), "scope": ROOT, "governs": "all" });
    home.write_at("Mira", room, at(0));
    let rule = json!({ "at_once": 1 });
    let assert = json!({ "op": "assert", "text": setting(&rule) });
    home.write_at("Mira", assert, at(3));
    home.write_at(
        "Mira",
        json!({ "op": "assert", "text": "hello", "source": "" }),
        at(6),
    );
    home.clock.set(real + 3_600);
    // Read at the door's own clock, what Mira dated next week is not yet: the lend stays as lent.
    assert_eq!(home.lend(), lent());
    let said =
        "an hour after Mira wrote it all, by everyone else's clock, the lend is still as lent";
    story("fast clock", "HOLDS", said);
}

#[test]
fn a_rule_written_before_its_room_was_agreed_never_counts() {
    // Mira proposes a limit while the room still waits on Sam: his yes to the room comes that second, or the next.
    for later in [0, 1] {
        let home = Home::new();
        let room = home.room("Mira");
        let rule = home.propose("Mira", json!({ "at_once": 2 }));
        let at = home.clock.get();
        for (about, after) in [(&room, later), (&rule, 2)] {
            home.write_at("Sam", yes(about), at + after);
        }
        home.wait(DAY);
        assert_eq!(home.lend(), lent(), "room agreed {later}s after the rule");
    }
    story(
        "rule before its room",
        "BREAKS",
        "a rule proposed before or in the second its room was agreed stays out though most agree it; nothing says so",
    );
}
