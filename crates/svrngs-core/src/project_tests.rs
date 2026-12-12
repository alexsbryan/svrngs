// SPDX-License-Identifier: AGPL-3.0-or-later
//! Projections: state folded here, handed out by `Admission`'s methods.

use crate::tests_support::*;
use crate::*;

/// An issuer who invites one key twice: the second is the newest, whatever
/// order the lines arrived in, and another issuer's invite is not theirs.
#[test]
fn the_newest_invite_is_the_last_in_the_records_order() {
    let link = actor_of(&key(9));
    let invite = || RailAct::Invite {
        key: link.clone(),
        until: 1_000,
        device_of: None,
    };
    let first = signed(&key(1), 100, 0, invite());
    let second = after(&key(1), &first, 101, invite());
    let theirs = signed(&key(2), 102, 0, invite());
    let a = admitted(&[theirs, second.clone(), first]);
    let newest = |of: &str| {
        a.newest_invite(&actor_of(&key(1)), of)
            .map(|(id, _)| id.clone())
    };
    assert_eq!(newest(&link), Some(second.id));
    assert_eq!(newest(&actor_of(&key(8))), None);
}

#[test]
fn current_invite_is_per_issuer_not_per_old_link_or_arrival_order() {
    let first = signed(
        &key(1),
        100,
        0,
        RailAct::Invite {
            key: actor_of(&key(9)),
            until: 1_000,
            device_of: None,
        },
    );
    let newer = after(
        &key(1),
        &first,
        101,
        RailAct::Invite {
            key: actor_of(&key(8)),
            until: 102,
            device_of: Some(actor_of(&key(1))),
        },
    );
    let theirs = signed(
        &key(2),
        103,
        0,
        RailAct::Invite {
            key: actor_of(&key(7)),
            until: 2_000,
            device_of: None,
        },
    );
    let a = admitted(&[theirs.clone(), newer.clone(), first.clone()]);
    assert_eq!(a.current_invite(&actor_of(&key(1))).unwrap().0, newer.id);
    assert_eq!(a.current_invite(&actor_of(&key(2))).unwrap().0, theirs.id);
    assert_eq!(a.current_invite(&actor_of(&key(3))), None);
    assert_eq!(
        a.newest_invite(&actor_of(&key(1)), &actor_of(&key(9)))
            .map(|(id, _)| id),
        Some(&first.id)
    );
}

#[test]
fn app_wire_keeps_voided_entries_and_their_corrections_in_record_order() {
    let author = key(1);
    let make = |kind| Payload::new(serde_json::json!({ "kind": kind, "data": [1, 2] })).unwrap();
    let first = signed(
        &author,
        100,
        0,
        RailAct::Record {
            payload: make("Money/due/today"),
        },
    );
    let other = after(
        &author,
        &first,
        101,
        RailAct::Record {
            payload: make("Moneybox/paid"),
        },
    );
    let correction = after(
        &author,
        &other,
        102,
        RailAct::Correct {
            corrects: first.id.clone(),
            replacement: None,
        },
    );
    let read = admitted(&[correction.clone(), other, first.clone()]);
    assert_eq!(read.charged_app(&first.kind.act), Some("Money"));
    assert_eq!(read.charged_app(&correction.kind.act), Some("Money"));
    assert_eq!(
        read.charged_app(&RailAct::Correct {
            corrects: absent_parent(),
            replacement: None
        }),
        None
    );
    // A proposed replacement has its own charge. Whether it may replace the target is authority's decision.
    let replace = RailAct::Correct {
        corrects: first.id,
        replacement: Some(make("Moneybox/changed")),
    };
    let request = serde_json::to_value(&replace).unwrap();
    assert_eq!(read.write_app(&request), Some("Money"));
    assert_eq!(read.charged_app(&replace), Some("Moneybox"));
    let record = serde_json::to_value(&first.kind.act).unwrap();
    assert_eq!(read.write_app(&record), Some("Money"));
    assert_eq!(
        read.write_app(&serde_json::json!({"corrects": null, "payload": record["payload"]})),
        None
    );
    let whole = serde_json::to_value(read.wire()).unwrap();
    let ops = whole.as_array().unwrap();
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[0]["voided"], true);
    let mut expected = vec![ops[0].clone(), ops[2].clone()];
    expected[0]["payload"]["kind"] = "due/today".into();

    assert_eq!(read.app_wire("Money").unwrap(), expected);
    assert!(read.app_wire("Missing").unwrap().is_empty());
}
