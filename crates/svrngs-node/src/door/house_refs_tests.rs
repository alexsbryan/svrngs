// SPDX-License-Identifier: AGPL-3.0-or-later
//! Older references, read at the door as the page reads them (apps/canon/laws.test.mjs, the same cases).
use super::*;

const AT: i64 = T0 + 10;

impl Home {
    /// Ada (first key A), someone called A (key B) and Cathy (C): name A's old id is Ada's id now, same act and second.
    fn twins() -> Self {
        let span = |(p, k): (&str, &str)| Span {
            person: Person::parse(p).unwrap(),
            joined: None,
            left: None,
            person_key: k.into(),
        };
        let home = Self {
            spans: RefCell::new(
                [("Ada", "A"), ("A", "B"), ("Cathy", "C")]
                    .map(span)
                    .to_vec(),
            ),
            ops: RefCell::new(Vec::new()),
            gaps: RefCell::new(Vec::new()),
            clock: Cell::new(T0),
            caution: Cell::new(Caution::Strict),
        };
        let most = json!({ "op": "ratification", "text": "Most of you agree.", "rule": { "rule": "majority" } });
        home.by(("Ada", "A"), most, T0 + 1, true);
        home
    }
    /// Each counted entry's act as canon reads it, and each unsure entry's act under every reading.
    fn lines(&self) -> (Vec<Value>, Vec<Vec<Value>>) {
        let slice = self.reading().slice;
        let kind = |a: &Act| serde_json::to_value(&a.kind).unwrap();
        let unsure = slice.unsure.iter().map(|r| r.iter().map(kind).collect());
        (slice.acts.iter().map(kind).collect(), unsure.collect())
    }
    /// What each counted act of `op` names by `field`.
    fn named(&self, op: &str, field: &str) -> Vec<Value> {
        let (kinds, _) = self.lines();
        kinds
            .into_iter()
            .filter(|k| k["op"] == op)
            .map(|k| k[field].clone())
            .collect()
    }
}

fn same() -> Value {
    json!({ "op": "assert", "text": "The same rule" })
}

#[test]
fn the_reviewers_collision_an_older_reference_two_acts_could_be_is_judged_under_both() {
    let ada = id("A", same(), AT);
    let write = |h: &Home, k: usize| match k {
        0 => h.by(("Ada", "A"), same(), AT, false),
        1 => h.by(("A", "B"), same(), AT, false),
        _ => h.by(("Cathy", "C"), yes(&ada), AT + 10, false),
    };
    let alone = Home::twins();
    [0, 2].into_iter().for_each(|k| write(&alone, k));
    assert_eq!(
        alone.named("position", "about"),
        [json!(ada)],
        "Ada's alone"
    );
    for order in [[0, 1, 2], [1, 0, 2], [1, 2, 0], [2, 0, 1]] {
        let home = Home::twins();
        order.into_iter().for_each(|k| write(&home, k));
        let (_, unsure) = home.lines();
        let about: BTreeSet<_> = unsure
            .iter()
            .flatten()
            .map(|k| k["about"].to_string())
            .collect();
        let both = [json!(ada), json!(id("B", same(), AT))].map(|v| v.to_string());
        assert!(
            both.iter().all(|v| about.contains(v)),
            "{order:?}: {about:?}"
        );
        assert!(
            home.named("position", "about").is_empty(),
            "never moved onto A's rule: {order:?}"
        );
        // Neither rule is a lend rule, so films reads alike under both: answered, never shut for it.
        assert_eq!(home.read(), Ok(lent()));
    }
    // By Ada's name, the id a page before keys gave hers; and as the page writes now, canon's id: Ada's rule either way.
    for (about, keyed) in [(id("Ada", same(), AT), false), (ada.clone(), true)] {
        let home = Home::twins();
        [0, 1].into_iter().for_each(|k| write(&home, k));
        home.by(("Cathy", "C"), yes(&about), AT + 10, keyed);
        assert_eq!(home.named("position", "about"), [json!(ada)]);
    }
    let home = Home::twins();
    write(&home, 0);
    let from = id("Ada", same(), AT);
    let note = json!({ "op": "example/note", "from": from, "text": "A quotation" });
    home.by(("Cathy", "C"), note, AT + 20, false);
    assert_eq!(
        home.named("example/note", "from"),
        [json!(from)],
        "an annotation's own text"
    );
}

#[test]
fn the_same_act_recorded_twice_in_one_second_is_one_thing_an_older_reference_names() {
    let home = Home::twins();
    home.by(("Ada", "A"), same(), AT, false);
    home.by(("Ada", "A"), same(), AT, false);
    home.by(("Cathy", "C"), yes(&id("Ada", same(), AT)), AT + 10, false);
    assert_eq!(
        home.named("position", "about"),
        [json!(id("A", same(), AT))]
    );
}

#[test]
fn an_older_reference_to_a_voided_act_stays_on_it_never_moved_to_what_corrected_it() {
    let home = Home::twins();
    home.by(("Ada", "A"), same(), AT, false);
    home.ops.borrow_mut().last_mut().unwrap().voided = true;
    let right = json!({ "op": "assert", "text": "The right rule" });
    home.by(("Ada", "A"), right, AT + 5, true);
    let was = id("Ada", same(), AT);
    home.by(("Cathy", "C"), yes(&was), AT + 10, false);
    assert_eq!(
        home.named("position", "about"),
        [json!(id("A", same(), AT))],
        "the voided act, still on the record"
    );
}

#[test]
fn older_newer_and_mixed_references_in_one_list_each_name_their_act() {
    let rule = |text: &str| json!({ "op": "assert", "text": text });
    let ids = |who: &str| [id(who, rule("One"), AT), id(who, rule("Two"), AT + 1)];
    let (now, then) = (ids("A"), ids("Ada"));
    let mixed = [then[0].clone(), now[1].clone()];
    let replaced = |old: &[String], keyed: bool| {
        let home = Home::twins();
        home.by(("Ada", "A"), rule("One"), AT, false);
        home.by(("Ada", "A"), rule("Two"), AT + 1, false);
        let both = json!({ "op": "supersede", "text": "Both", "old": old });
        home.by(("Ada", "A"), both, AT + 10, keyed);
        home.named("supersede", "old")
    };
    for (old, keyed) in [(&then, false), (&now, false), (&mixed, false), (&now, true)] {
        assert_eq!(replaced(old, keyed), [json!(now)], "{old:?} {keyed}");
    }
    assert_eq!(
        replaced(&then, true),
        [json!(then)],
        "the page's, never read as older"
    );
}
