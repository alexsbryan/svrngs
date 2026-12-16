// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's Group rules entries, as the record admits them, read for a lend: what the door then lets through.
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::num::NonZeroU16;

use canon_core::{Act, ActKind, Scope};
use std::path::Path;

use eudoxia_community::group::{read_entries, Active, Amount, Asked, Learned, KEYED, SETTING};
use serde_json::{json, Value};
use svrngs_core::{AdmittedOp, Person, RailGap, Span};

use super::*;
use crate::lend::{LendName, Program, Source};

const T0: i64 = 1_800_000_000;
const GROUP: &str = "home";
/// The scope a group's limits are decided in where it agreed a room for them, and every member's say.
const ROOT: &str = "house";

/// The id a lend named `name` was minted, in these tests.
fn thing(name: &str) -> ThingId {
    ThingId(format!("{name}-thing"))
}

/// The film server, five at once, guests welcome.
fn server() -> Lend {
    let terms =
        serde_json::from_value(json!({ "groups": [GROUP], "limit": 5, "thing": "films-thing" }));
    Lend {
        name: LendName::parse("films").unwrap(),
        source: Source::Port(NonZeroU16::new(8096).unwrap()),
        kind: Program::parse("jellyfin").unwrap(),
        terms: terms.unwrap(),
    }
}

/// Books, lent beside it, which no films rule names.
fn books() -> Lend {
    let mut books = Lend {
        name: LendName::parse("books").unwrap(),
        ..server()
    };
    books.terms.thing = Some(thing("books"));
    books
}

/// What a use comes to, as these tests read the door's decision: its verdict, and the lend as the person may use it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Permitted,
    Refused(Reason),
    Unknown(Reason),
    /// The owner's own use, which no group narrows.
    Inapplicable,
}

/// The lend as one person may use it: the fewer of the owner's and the group's numbers, guests, and who.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offered {
    limit: Option<NonZeroU16>,
    guests: bool,
    members: Option<BTreeSet<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Answer {
    verdict: Verdict,
    offer: Option<Offered>,
    recheck: Option<i64>,
}

/// The group's decision as an [`Answer`], `owner` asking or not.
fn answer_of(d: Decision, owner: bool, recheck: Option<i64>) -> Answer {
    let (verdict, offer) = match d {
        Decision::Permit { .. } if owner => (Verdict::Inapplicable, None),
        Decision::Permit { layers, .. } => {
            let (o, g) = (layers.owner, layers.group);
            let limit = [o.at_once, g.at_once].into_iter().flatten().min();
            let offered = Offered {
                limit,
                guests: o.guests && !g.no_guests,
                members: g.members,
            };
            (Verdict::Permitted, Some(offered))
        }
        Decision::Refused { reason, .. } => (Verdict::Refused(reason), None),
        Decision::Unknown { reason } => (Verdict::Unknown(reason), None),
    };
    Answer {
        verdict,
        offer,
        recheck,
    }
}

/// A use of `lend` by `who`, nothing asked of it.
fn use_of(lend: &Lend, who: Who) -> Use {
    let thing = offer(lend).thing;
    Use {
        who,
        thing,
        jobs: Vec::new(),
        op: None,
    }
}

/// A rule's value as a page before settings wrote it, re-encoded field for field as the one setting it says; one no
/// setting holds reads unreadable.
fn setting(value: &Value) -> String {
    let mut v = value.as_object().unwrap().clone();
    if let Some(lend) = v.remove("lend") {
        let named = lend.as_str().map_or(lend.clone(), |n| json!(thing(n).0));
        v.insert("thing".into(), named);
    }
    let value = if let Some(office) = v.remove("office") {
        let takes = match office.get("takes_up").and_then(Value::as_str) {
            Some("holding") => "held",
            _ => "named",
        };
        let starts = office
            .get("takes_effect")
            .cloned()
            .unwrap_or(json!("on_decision"));
        let job = json!({ "thing": v.get("thing"), "name": office["role"], "may": office["operations"], "starts": starts, "takes": takes });
        json!({ "job": job })
    } else if let Some(a) = v.remove("appoint") {
        json!({ "seat": { "job": a["under"], "member": a["member"] } })
    } else {
        if let Some(c) = v.remove("ceiling") {
            v.insert(
                "most".into(),
                json!({ c["operation"].as_str().unwrap(): c["most"] }),
            );
        }
        match v.remove("guests") {
            Some(Value::Bool(false)) => drop(v.insert("no_guests".into(), json!(true))),
            Some(Value::Bool(true)) | None => {}
            Some(other) => drop(v.insert("guests".into(), other)),
        }
        json!({ "limit": v })
    };
    format!("{SETTING}{}", json!({ "scope": ROOT, "value": value }))
}

/// A group of Mira, Sam and Kim from the start, its Group rules entries written in order, an hour apart.
struct Home {
    spans: RefCell<Vec<Span>>,
    ops: RefCell<Vec<AdmittedOp>>,
    gaps: RefCell<Vec<RailGap>>,
    clock: Cell<i64>,
    /// How much a hole holds: strict here, light where a test says.
    caution: Cell<Caution>,
}

impl Home {
    fn new() -> Self {
        let span = |p: &str| Span {
            person: Person::parse(p).unwrap(),
            joined: None,
            left: None,
            person_key: format!("{p}-key"),
        };
        let home = Self {
            spans: RefCell::new(["Mira", "Sam", "Kim"].map(span).to_vec()),
            ops: RefCell::new(Vec::new()),
            gaps: RefCell::new(Vec::new()),
            clock: Cell::new(T0),
            caution: Cell::new(Caution::Strict),
        };
        // How the group decides, as the page writes it: in no room, most of you.
        home.write("Mira", json!({ "op": "ratification", "text": "Most of you agree.", "rule": { "rule": "majority" } }));
        home
    }
    fn tick(&self) -> i64 {
        self.clock.set(self.clock.get() + 3_600);
        self.clock.get()
    }
    /// An entry `by` writes, as the record holds it: `payload` under the Group rules app's own kind.
    fn entry(&self, by: &str, payload: Value, at: i64) -> String {
        let n = self.ops.borrow().len();
        let id = format!("{n:064x}");
        let op = json!({ "id": id, "actor": format!("{by}-key"), "person": by, "person_key": format!("{by}-key"), "seq": n, "ts_unix": at, "voided": false, "payload": payload });
        self.ops
            .borrow_mut()
            .push(serde_json::from_value(op).expect("an admitted op"));
        id
    }
    /// A canon act `by` writes through the Group rules page; its canon id.
    fn write(&self, by: &str, act: Value) -> String {
        let at = self.tick();
        self.write_at(by, act, at)
    }
    fn write_at(&self, by: &str, act: Value, at: i64) -> String {
        self.entry(
            by,
            json!({ "kind": "House-rules/act", "app": "canon", "act": act.clone(), "refs": KEYED }),
            at,
        );
        let kind: ActKind = serde_json::from_value(act).unwrap();
        Act::new(kind, at, human(&format!("{by}-key")))
            .id
            .to_string()
    }
    /// `by` proposes the room lend rules are kept in, decided by most of the group.
    fn room(&self, by: &str) -> String {
        let room = json!({ "op": "ratification", "text": "Lend rules, by most of us.", "rule": { "rule": "majority" }, "scope": ROOT, "governs": "all" });
        self.write(by, room)
    }
    /// `by` proposes a lend rule in the room: one act carrying its setting.
    fn propose(&self, by: &str, value: Value) -> String {
        self.write(by, json!({ "op": "assert", "text": setting(&value) }))
    }
    /// `by` proposes `value` in place of rule `old`.
    fn supersede(&self, by: &str, old: &str, value: Value) -> String {
        let text = setting(&value);
        self.write(
            by,
            json!({ "op": "supersede", "text": text, "old": [old], "rationale": "" }),
        )
    }
    fn yes(&self, by: &str, about: &str) {
        self.write(by, yes(about));
    }
    /// `act` by `by`, first key `key`: as the page writes it when `keyed` (`refs: 2`), else as a page before keys did.
    fn by(&self, (by, key): (&str, &str), act: Value, at: i64, keyed: bool) {
        let mut payload = json!({ "kind": "House-rules/act", "app": "canon", "act": act });
        if keyed {
            payload["refs"] = json!(KEYED);
        }
        self.entry(by, payload, at);
        self.ops.borrow_mut().last_mut().unwrap().person_key = Some(key.into());
    }
    /// What the door answers `who` asking for films now, and whose record it waits on.
    fn answer(&self, who: Who) -> (Answer, Whose) {
        self.decided(&server(), who)
    }
    /// The record as the door hands it to eudoxia.
    fn record(&self) -> Record {
        let (ops, gaps) = (self.ops.borrow(), self.gaps.borrow());
        record(GROUP, (&ops[..], &self.spans.borrow()[..], &gaps[..])).unwrap()
    }
    /// The group's state now, nothing learned before.
    fn state(&self) -> GroupState {
        let learned = Learned::default();
        group::fold(
            &self.record(),
            self.clock.get(),
            &learned,
            self.caution.get(),
        )
        .0
    }
    /// What the group decides of `who` using `lend` now, nothing learned before.
    fn decided(&self, lend: &Lend, who: Who) -> (Answer, Whose) {
        let state = self.state();
        let owner = who == Who::Owner;
        let d = group::check(&state, &offer(lend), &use_of(lend, who));
        (answer_of(d, owner, state.recheck), state.whose)
    }
    /// The record as eudoxia reads it.
    fn reading(&self) -> eudoxia_community::group::Read {
        read_entries(&self.record(), &Scope::new(ROOT).unwrap())
    }
    /// The lend as the group lets `who` use it, or why it shuts them.
    fn ask(&self, who: Who) -> Result<Offered, Shut> {
        let (a, whose) = self.answer(who);
        match a.verdict {
            Verdict::Permitted => Ok(a.offer.expect("a permitted use's offer")),
            Verdict::Refused(r) | Verdict::Unknown(r) => Err(Shut(r, whose)),
            Verdict::Inapplicable => panic!("only the owner's own use is inapplicable"),
        }
    }
    /// The lend as the group lets Mira use it.
    fn read(&self) -> Result<Offered, Shut> {
        self.ask(member("Mira-key"))
    }
    fn lend(&self) -> Offered {
        self.read().expect("the group reads")
    }
    /// Opted in by Mira and Sam.
    fn opted_in() -> Self {
        let home = Self::new();
        let room = home.room("Mira");
        home.yes("Sam", &room);
        home
    }
}

/// canon's actor for the person whose first key (or, before keys, name) is `key`.
fn human(key: &str) -> String {
    format!("human:{key}")
}

/// canon's id for `act` at `at` by `human(who)`: a first key now, a name before keys.
fn id(who: &str, act: Value, at: i64) -> String {
    let kind: ActKind = serde_json::from_value(act).unwrap();
    Act::new(kind, at, human(who)).id.to_string()
}

/// A yes to act `about`, and a no with no reason given.
fn yes(about: &str) -> Value {
    json!({ "op": "position", "about": about, "pull": "toward", "because": "" })
}

fn no(about: &str) -> Value {
    json!({ "op": "position", "about": about, "pull": "against", "because": "" })
}

fn member(key: &str) -> Who {
    Who::Member(key.into())
}

/// The lend as lent: what a use asks under a group that narrowed nothing.
fn lent() -> Offered {
    let o = offer(&server());
    Offered {
        limit: o.at_once,
        guests: o.guests,
        members: None,
    }
}

#[test]
fn a_house_that_never_agreed_a_room_lets_the_lend_through_as_lent() {
    let home = Home::new();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    home.yes("Sam", &rule);
    assert_eq!(home.lend(), lent());
}

#[test]
fn a_rule_most_of_the_house_agreed_in_its_room_narrows_the_lend() {
    let home = Home::opted_in();
    let rule = home.propose(
        "Kim",
        json!({ "at_once": 2, "members": ["Mira-key", "Kim-key"], "guests": false }),
    );
    assert_eq!(home.lend(), lent(), "Kim alone is not most of three");
    home.yes("Sam", &rule);
    let o = home.lend();
    assert_eq!(o.limit, NonZeroU16::new(2));
    assert!(!o.guests);
    assert_eq!(
        o.members.unwrap().into_iter().collect::<Vec<_>>(),
        ["Kim-key", "Mira-key"]
    );
}

#[test]
fn someone_who_joined_later_has_a_say_from_the_day_they_joined() {
    let home = Home::opted_in();
    let at = home.tick();
    let leo = Span {
        person: Person::parse("Leo").unwrap(),
        joined: Some(at),
        left: None,
        person_key: "Leo-key".into(),
    };
    home.spans.borrow_mut().push(leo);
    for s in home.spans.borrow_mut().iter_mut() {
        if s.person.name().as_str() == "Sam" {
            s.left = Some(at);
        }
    }
    // Mira, Kim and Leo since Sam left: Mira's rule and Leo's yes are most of them.
    let rule = home.propose("Mira", json!({ "at_once": 1 }));
    home.yes("Leo", &rule);
    assert_eq!(home.lend().limit, NonZeroU16::new(1));
}

#[test]
fn what_the_page_never_counts_the_door_never_counts() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    // Kim's yes written as Sam's; a yes from another app's entry; a say given in the house by a person.
    let yes = json!({ "op": "position", "about": rule, "pull": "toward", "because": "", "actor": "human:Sam" });
    home.write("Kim", yes);
    let at = home.tick();
    let other = json!({ "kind": "Notes/act", "app": "notes", "act": { "op": "position", "about": rule, "pull": "toward", "because": "" } });
    home.entry("Sam", other, at);
    home.write(
        "Mira",
        json!({ "op": "grant", "holder": "human:Mira", "scope": ROOT }),
    );
    assert_eq!(home.lend(), lent());
    home.yes("Kim", &rule);
    assert_eq!(home.lend().limit, NonZeroU16::new(2));
}

#[test]
fn a_rule_as_todays_page_writes_it_neither_counts_nor_closes_the_house() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    home.yes("Sam", &rule);
    let words = home.write("Kim", json!({ "op": "assert", "text": "Nobody but Kim." }));
    home.yes("Mira", &words);
    assert_eq!(home.lend().limit, NonZeroU16::new(2));
}

/// A rule in force this computer can't read shuts the lend it names, or every lend when it names none; never another's.
#[test]
fn an_unreadable_value_in_force_shuts_the_lend_it_names() {
    for (value, shut) in [
        (json!({ "at_once": 2, "colour": "blue" }), true),
        (json!({ "lend": "films", "at_once": "2" }), true),
        (json!({ "lend": 7, "at_once": 2 }), true),
        (json!({ "lend": "books", "at_once": "2" }), false),
    ] {
        let home = Home::opted_in();
        let rule = home.propose("Mira", value.clone());
        home.yes("Sam", &rule);
        let read = home.read();
        assert_eq!(
            read,
            if shut {
                Err(Shut(Reason::Unreadable, Whose::Nobody))
            } else {
                Ok(lent())
            },
            "{value}"
        );
    }
}

/// Kim's say taken by an act, agreed by Mira and Sam; then Kim's rule, with Sam's yes, is most of the house only if
/// Kim still has a say.
fn kim_kept_her_say(take: impl Fn(&Home) -> String) {
    let home = Home::opted_in();
    let taken = take(&home);
    home.yes("Sam", &taken);
    let rule = home.propose("Kim", json!({ "at_once": 2 }));
    home.yes("Sam", &rule);
    assert_eq!(home.lend().limit, NonZeroU16::new(2));
}

#[test]
fn only_joining_or_leaving_gives_or_takes_a_say_in_the_house() {
    kim_kept_her_say(|h| {
        h.write(
            "Mira",
            json!({ "op": "withdraw", "holder": "human:Kim-key", "scope": ROOT }),
        )
    });
    kim_kept_her_say(|h| {
        let members = h.reading().slice.members;
        let grant = json!({ "op": "grant", "holder": human("Kim-key"), "scope": ROOT });
        let kim = (members.iter())
            .find(|a| serde_json::to_value(&a.kind).unwrap() == grant)
            .unwrap();
        h.write("Mira", json!({ "op": "revert", "targets": [kim.id] }))
    });
}

#[test]
fn a_house_shuts_out_guests_it_closed_to_and_members_it_did_not_name() {
    let home = Home::opted_in();
    let rule = home.propose(
        "Kim",
        json!({ "members": ["Mira-key", "Kim-key"], "guests": false }),
    );
    home.yes("Sam", &rule);
    let shut = |who| home.ask(who).err();
    assert_eq!(shut(member("Kim-key")), None);
    assert_eq!(
        shut(member("Sam-key")),
        Some(Shut(Reason::Members, Whose::Nobody))
    );
    assert_eq!(shut(Who::Guest), Some(Shut(Reason::Guests, Whose::Nobody)));
    // As lent: every member, and guests.
    let open = Home::opted_in();
    assert_eq!(open.ask(member("Sam-key")), Ok(lent()));
    assert_eq!(open.ask(Who::Guest), Ok(lent()));
}

/// A record written by a page before keys names acts by ids made from names; each still names its act.
#[test]
fn an_entry_naming_an_act_by_the_id_a_page_before_keys_gave_it_still_names_that_act() {
    let home = Home::new();
    // `act` as `by` writes it, and the id a page before keys gave it.
    let before = |by: &str, act: Value| {
        let at = home.tick();
        home.by((by, &format!("{by}-key")), act.clone(), at, false);
        id(by, act, at)
    };
    let room = json!({ "op": "ratification", "text": "Lend rules", "rule": { "rule": "majority" }, "scope": ROOT, "governs": "all" });
    let room = before("Mira", room);
    before("Sam", yes(&room));
    let text = setting(&json!({ "at_once": 2 }));
    let rule = before("Mira", json!({ "op": "assert", "text": text }));
    before("Sam", yes(&rule));
    assert_eq!(home.lend().limit, NonZeroU16::new(2));
}

/// Compatibility only (admission hands on no entry signed for another): one would speak for that name's one joined person.
#[test]
fn an_entry_for_a_name_two_have_held_speaks_for_whoever_held_it_then() {
    let first = Span {
        left: Some(T0 + 10),
        ..Home::new().spans.borrow()[0].clone()
    };
    let second = Span {
        joined: Some(T0 + 20),
        person_key: "second-Mira-key".into(),
        ..first.clone()
    };
    let spans = [
        first,
        Span {
            left: None,
            ..second
        },
    ];
    let home = Home::new();
    // Whom one entry speaks for, as eudoxia reads it beside the house's first.
    let speaker = |op: AdmittedOp| {
        let own = home.ops.borrow()[0].clone();
        let read = record(GROUP, (&[own, op], &spans, &[])).unwrap();
        let read = read_entries(&read, &Scope::new(ROOT).unwrap()).entries;
        let key = |i: usize| read[i].key.clone();
        (key(0), key(1))
    };
    let for_mira = |at: i64| {
        home.entry(
            "Kim",
            json!({ "kind": "House-rules/act", "app": "canon", "act": {} }),
            at,
        );
        let mut op = home.ops.borrow().last().unwrap().clone();
        op.on_behalf_of = Some("Mira".into());
        op
    };
    let (own, then) = speaker(for_mira(T0 + 5));
    assert_eq!(then.as_deref(), Some("Mira-key"));
    assert_eq!(own.as_deref(), Some("Mira-key"), "its writer's own");
    let (_, later) = speaker(for_mira(T0 + 30));
    assert_eq!(later, None, "both had joined by then");
}

/// Her home page reads the house's own most at once, a looser one too. Planted: her five kept, so the house's 8 read 5.
#[test]
fn the_lenders_page_reads_the_houses_own_most_at_once_even_above_hers() {
    let home = Home::opted_in();
    // The group's own layer, as her home page reads it (house.rs `shown`).
    let own = |home: &Home| {
        let layers = group::layers(&home.state(), &offer(&server()));
        layers.group.at_once.map(NonZeroU16::get)
    };
    assert_eq!(own(&home), None, "no number agreed");
    let looser = home.propose("Mira", json!({ "at_once": 8 }));
    home.yes("Sam", &looser);
    assert_eq!(own(&home), Some(8), "the house's 8, above her 5");
    assert_eq!(home.lend().limit, lent().limit, "her 5 as lent");
    let tighter = home.propose("Mira", json!({ "at_once": 2 }));
    home.yes("Sam", &tighter);
    assert_eq!(own(&home), Some(2));
}

/// One record decided either side of when the second Sam's yes counts: as lent before, the rule from then. Planted:
/// judged at the newest entry.
#[test]
fn one_record_is_decided_by_the_clock_either_side_of_when_an_answer_comes_into_force() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "at_once": 2 }));
    let at = home.clock.get() + 3_600;
    let yes = json!({ "op": "position", "about": rule, "pull": "toward", "because": "" });
    home.write_at("Sam", yes, at);
    let record = serde_json::to_string(&*home.ops.borrow()).unwrap();
    let decided_at = |t: i64| {
        home.clock.set(t);
        home.answer(member("Mira-key")).0
    };
    let limit = |a: &Answer| a.offer.as_ref().and_then(|o| o.limit).map(NonZeroU16::get);
    let before = decided_at(at - 1);
    assert_eq!(limit(&before), Some(5), "{before:?}");
    assert_eq!(before.recheck, Some(at), "{before:?}");
    let after = decided_at(at);
    assert_eq!(limit(&after), Some(2), "{after:?}");
    assert_eq!(
        serde_json::to_string(&*home.ops.borrow()).unwrap(),
        record,
        "one record"
    );
    assert_eq!(
        decided_at(at - 1),
        before,
        "the same record and second, the same answer"
    );
    assert_eq!(decided_at(at), after);
}

/// A group's state as its owner holds it across turns, read from `dir`: `held` kept between calls, as one owner does.
fn owned(home: &Home, dir: &Path, held: &mut Option<Kept>) -> Answer {
    let state = read(dir, held, &home.record(), home.clock.get());
    let d = group::check(
        &state,
        &offer(&server()),
        &use_of(&server(), member("Mira-key")),
    );
    answer_of(d, false, state.recheck)
}

/// Complete, a hole, complete again, the newest entries the same: each read anew, its evidence every entry. Planted:
/// the evidence of entries alone.
#[test]
fn the_owner_reads_again_whenever_its_evidence_moves_though_the_newest_entries_stay() {
    let home = Home::opted_in();
    home.caution.set(Caution::Light);
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
    home.yes("Kim", &rule);
    let (dir, mut held) = (tempfile::tempdir().unwrap(), None);
    let two = NonZeroU16::new(2);
    let limit = |a: Answer| a.offer.and_then(|o| o.limit);
    assert_eq!(limit(owned(&home, dir.path(), &mut held)), two, "complete");
    assert_eq!(limit(owned(&home, dir.path(), &mut held)), two, "as read");
    let hole = RailGap::SequenceHole {
        actor: "Sam-key".into(),
        from: 1,
        to: 1,
    };
    home.gaps.borrow_mut().push(hole);
    let holed = owned(&home, dir.path(), &mut held).verdict;
    assert_eq!(
        holed,
        Verdict::Unknown(Reason::Incomplete),
        "a hole, the same tips"
    );
    home.gaps.borrow_mut().clear();
    assert_eq!(
        limit(owned(&home, dir.path(), &mut held)),
        two,
        "complete again"
    );
}

/// A failed write of what was learned is told unread and nothing of it kept, until a write holds. Planted: the state
/// published before its write.
#[test]
fn a_failed_write_of_what_was_learned_is_unread_and_never_kept() {
    let home = Home::opted_in();
    home.caution.set(Caution::Light);
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 2 }));
    home.yes("Kim", &rule);
    let (dir, mut held) = (tempfile::tempdir().unwrap(), None);
    std::fs::write(dir.path().join("house"), "").unwrap();
    for turn in 0..2 {
        let a = owned(&home, dir.path(), &mut held);
        assert_eq!(a.verdict, Verdict::Unknown(Reason::Unread), "turn {turn}");
        assert!(held.is_none(), "nothing kept after a failed write");
    }
    std::fs::remove_file(dir.path().join("house")).unwrap();
    let a = owned(&home, dir.path(), &mut held);
    assert_eq!(
        a.offer.and_then(|o| o.limit),
        NonZeroU16::new(2),
        "kept, then told"
    );
    assert!(held.is_some());
}

/// A most agreed in days reads nothing once the app declares hours, until the group agrees again. Planted: a most
/// compared across units.
#[test]
fn a_most_agreed_in_one_unit_shuts_the_operation_once_the_app_declares_another() {
    let home = Home::opted_in();
    let office =
        json!({ "lend": "films", "office": { "role": "curator", "operations": ["feature"] } });
    let office = home.propose("Mira", office);
    home.yes("Sam", &office);
    let seat = json!({ "appoint": { "member": "Kim-key", "under": office } });
    let seat = home.propose("Mira", seat);
    home.yes("Sam", &seat);
    let most = json!({ "value": 2, "unit": "days" });
    let ceiling = json!({ "lend": "films", "ceiling": { "operation": "feature", "most": most } });
    let ceiling = home.propose("Mira", ceiling);
    home.yes("Sam", &ceiling);
    let in_unit = |unit: &str, value: i64| {
        let mut lend = server();
        let governed = json!({ "v": 1, "ops": [{ "verb": "feature",
            "key": { "name": unit, "unit": unit, "min": 1, "max": 72, "step": 1, "may_lower": false } }] });
        lend.terms.governed = Some(serde_json::from_value(governed).unwrap());
        let asked = Asked {
            op: "feature".into(),
            amount: Some(Amount {
                value,
                unit: unit.into(),
            }),
        };
        let jobs = vec![Active {
            job: "curator".into(),
            seat: None,
            accepted: None,
        }];
        let use_ = Use {
            jobs,
            op: Some(asked),
            ..use_of(&lend, member("Kim-key"))
        };
        group::check(&home.state(), &offer(&lend), &use_)
    };
    assert!(matches!(in_unit("days", 2), Decision::Permit { .. }));
    let over = Decision::Refused {
        reason: Reason::OverGroup,
        instead: Some(Amount {
            value: 2,
            unit: "days".into(),
        }),
    };
    assert_eq!(in_unit("days", 3), over);
    let unreadable = Decision::Refused {
        reason: Reason::Unreadable,
        instead: None,
    };
    for hours in [2, 48] {
        assert_eq!(in_unit("hours", hours), unreadable, "{hours} hours");
    }
}

/// A lend lent again under its name is a new thing: no limit agreed for the first reaches it. Planted: a setting
/// matched by the lend's name.
#[test]
fn a_lend_lent_again_under_its_name_inherits_no_setting() {
    let home = Home::opted_in();
    let rule = home.propose("Mira", json!({ "lend": "films", "at_once": 1 }));
    home.yes("Sam", &rule);
    assert_eq!(home.lend().limit, NonZeroU16::new(1));
    let mut again = server();
    again.terms.thing = Some(ThingId("films-lent-again".into()));
    let (a, _) = home.decided(&again, member("Mira-key"));
    assert_eq!(a.offer, Some(lent()), "as lent: no setting names it");
}

#[path = "house_stories_tests.rs"]
mod stories;

#[path = "house_refs_tests.rs"]
mod refs;

#[path = "house_vectors_tests.rs"]
mod vectors;

#[path = "house_gaps_tests.rs"]
mod gaps;

#[path = "house_continuity_tests.rs"]
mod continuity;

#[path = "house_carried_tests.rs"]
mod carried;
