// SPDX-License-Identifier: AGPL-3.0-or-later
//! The list a carried page is told of what's shared with its group: only lends reaching it, the lender's most each.
use std::num::NonZeroU16;

use serde_json::json;

use super::*;
use crate::lend::{LendName, Offered, Program};
use crate::node::{Lent, Named, Unlisted as Silent};
use crate::{Device, Person};

const HOUSE: &str = "house";
const ME: &str = "aa";
const ADA: &str = "bb";
const BO: &str = "cc";

/// Mira's computer (this one), Ada's and Bo's, each its person's first key.
fn people() -> BTreeMap<String, Member> {
    let member = |name: &str, key: &str| Member {
        person: Person::parse(name).unwrap(),
        device: Device::Computer,
        person_key: format!("{key}-first"),
        joined: crate::Joined::Started,
        relay: None,
    };
    [(ME, "Mira"), (ADA, "Ada"), (BO, "Bo")]
        .map(|(k, n)| (k.to_owned(), member(n, k)))
        .into()
}

/// A feature of up to 3 days, and a list with no amount.
fn governed() -> serde_json::Value {
    json!({ "v": 1, "ops": [{ "verb": "feature",
        "key": { "name": "days", "unit": "days", "min": 1, "max": 3, "step": 1, "may_lower": false } },
        { "verb": "list" }] })
}

/// One of this computer's lends on a port, lent to `groups`, governing `governed`.
fn mine(name: &str, groups: &[&str], governed: Option<serde_json::Value>) -> Lend {
    let terms = json!({ "groups": groups, "limit": 5 });
    let mut terms: crate::lend::Terms = serde_json::from_value(terms).unwrap();
    terms.governed = governed.map(|g| serde_json::from_value(g).unwrap());
    Lend {
        name: LendName::parse(name).unwrap(),
        source: Source::Port(NonZeroU16::new(8096).unwrap()),
        kind: Program::parse("k").unwrap(),
        terms,
    }
}

/// A lend `who`'s computer answered: lent to `groups`, carried in `carried`, its operations as sent.
fn theirs(
    who: &str,
    name: &str,
    groups: &[&str],
    carried: Option<&str>,
    governed: Option<serde_json::Value>,
) -> Lent {
    let offered = json!({ "name": name, "kind": "k", "limit": null, "using": 0, "upload_bps": null, "reads": [],
        "groups": groups, "group": carried, "governed": governed });
    let offered: Offered = serde_json::from_value(offered).unwrap();
    let person = people()[who].person.clone();
    Lent {
        person,
        key: hex::encode([who.as_bytes()[0]; 32]),
        offered,
        version: crate::version::VERSION,
        address: String::new(),
    }
}

/// [`of`] for the house, with Ada's and Bo's computers keyed as [`theirs`] keys them.
fn told(own: Option<Vec<Lend>>, lent: Vec<Lent>, unlisted: Silent) -> List {
    let mut people = people();
    for k in [ADA, BO] {
        let m = people.remove(k).unwrap();
        people.insert(hex::encode([k.as_bytes()[0]; 32]), m);
    }
    of(
        HOUSE,
        &people,
        ((ME, &[7; 32]), own),
        Lends { lent, unlisted },
    )
}

/// **Only what reaches this house**, with the lender's most; nothing lent elsewhere, paused or carried. Planted: a lend
/// to another house listed.
#[test]
fn only_lends_reaching_the_house_are_said_with_the_lender_s_most() {
    let lent = vec![
        theirs(ADA, "films", &[HOUSE, "trip"], None, Some(governed())),
        theirs(ADA, "garage", &["trip"], None, None),
        theirs(ADA, "paused", &[], None, None),
        theirs(BO, "money", &[HOUSE], Some(HOUSE), None),
    ];
    let own = vec![
        mine("printer", &[HOUSE], None),
        mine("boat", &["trip"], Some(governed())),
    ];
    let list = told(Some(own), lent, Silent::default());
    let said: Vec<_> = list
        .lends
        .iter()
        .map(|l| (l.lender.as_str(), l.name.as_str()))
        .collect();
    assert_eq!(
        said,
        [("Ada", "films"), ("Mira", "printer")],
        "only lends reaching the house"
    );
    let films = &list.lends[0];
    assert_eq!(films.lender_key, "bb-first");
    assert_eq!(
        films.label,
        theirs(ADA, "films", &[HOUSE], None, None)
            .offered
            .label(&hex::encode([b'b'; 32]), crate::version::VERSION)
            .unwrap()
            .as_str()
    );
    let ops = films.governed.as_ref().unwrap();
    assert_eq!(
        (ops[0].verb.as_str(), ops[0].unit.as_deref(), ops[0].most),
        ("feature", Some("days"), Some(3)),
        "her most is her range's top"
    );
    assert_eq!(
        (ops[1].verb.as_str(), ops[1].unit.as_deref(), ops[1].most),
        ("list", None, None),
        "no amount, no most"
    );
    assert_eq!(
        list.lends[1].governed,
        Some(Vec::new()),
        "none declared is said as none"
    );
    let text = serde_json::to_string(&list).unwrap();
    assert!(
        !text.contains("trip") && !text.contains("garage") && !text.contains("boat"),
        "nothing of another house: {text}"
    );
}

/// **What can't be read is said so**: an unread `v` is `null`, never none; who didn't say is unlisted. Planted: the
/// unread read as `[]`.
#[test]
fn what_can_t_be_read_is_said_never_read_as_none() {
    let newer = json!({ "v": 2, "ops": [] });
    let unlisted = Silent {
        unanswered: vec![Named {
            person: Person::parse("Bo").unwrap(),
            person_key: "cc-first".into(),
        }],
        ..Silent::default()
    };
    let list = told(
        None,
        vec![theirs(ADA, "films", &[HOUSE], None, Some(newer))],
        unlisted,
    );
    assert_eq!(list.lends.len(), 1);
    assert_eq!(
        list.lends[0].governed, None,
        "a newer version is unread, not none"
    );
    let who: Vec<_> = list.unlisted.iter().map(|u| u.person.as_str()).collect();
    assert_eq!(
        who,
        ["Bo", "Mira"],
        "who didn't say, this computer included"
    );
}

/// A lower retained bound after a new minimum can leave no valid amount. It must stay unread locally and on peers.
#[test]
fn an_empty_range_stays_unread_on_both_paths() {
    let mut local = mine("local", &[HOUSE], Some(governed()));
    let mut peer = theirs(ADA, "films", &[HOUSE], None, Some(governed()));
    let low = json!({"feature":{"value":0,"unit":"days"}});
    local.terms.most = serde_json::from_value(low.clone()).unwrap();
    peer.offered.most = Some(low);
    let list = told(Some(vec![local]), vec![peer], Silent::default());
    assert_eq!(list.lends.len(), 2);
    assert!(list.lends.iter().all(|l| l.governed.is_none()), "{list:?}");
}

/// **Each lend is said with its id**, here and another's alike; one from before ids as `null`, never its name. Planted:
/// another's id left off.
#[test]
fn each_lend_is_said_with_the_id_its_lender_minted() {
    let mut films = theirs(ADA, "films", &[HOUSE], None, None);
    films.offered.thing = Some(ThingId("films-1".into()));
    let lent = vec![films, theirs(ADA, "older", &[HOUSE], None, None)];
    let mut printer = mine("printer", &[HOUSE], None);
    printer.terms.thing = Some(ThingId("printer-1".into()));
    let list = told(Some(vec![printer]), lent, Silent::default());
    let said: Vec<_> = (list.lends.iter())
        .map(|l| (l.name.as_str(), l.thing.as_ref().map(|t| t.0.as_str())))
        .collect();
    assert_eq!(
        said,
        [
            ("films", Some("films-1")),
            ("older", None),
            ("printer", Some("printer-1"))
        ]
    );
    let text = serde_json::to_value(&list.lends[1]).unwrap();
    assert_eq!(text["thing"], serde_json::Value::Null, "{text}");
}
