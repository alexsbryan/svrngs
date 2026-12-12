// SPDX-License-Identifier: AGPL-3.0-or-later
//! A returning computer hears from its group before it starts anything (GIVE.md §3 scene 5), as custody/run.rs plans.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::time::Duration;

use serde_json::{json, Value};

use super::{heard, plan, Heard, Held, Step};

fn op(id: &str, payload: Value) -> Value {
    json!({ "id": id, "actor": "a1", "person": "a1", "person_key": "a1", "ts_unix": 1, "voided": false, "payload": payload })
}

/// The steps a computer that kept "mine" before it went down plans, `ended` rounds and `answered` exchanges since.
fn back(ended: u64, answered: u64) -> Vec<Step> {
    let acts = [
        op("r1", json!({ "kind": "ready" })),
        op(
            "s1",
            json!({ "kind": "started", "app": "mine", "card": "v1", "agreed": true }),
        ),
    ];
    let held = Held {
        group: "g1".into(),
        act: "s1".into(),
        copied: false,
    };
    let folds = [(
        "g1".to_string(),
        heard(ended, answered),
        give_fold::fold(&acts),
    )];
    let held = BTreeMap::from([("mine".to_string(), held)]);
    let (running, failed) = (BTreeMap::new(), BTreeMap::new());
    plan(
        "a1",
        &folds,
        &running,
        &held,
        &failed,
        100,
        Duration::from_secs(30),
    )
}

/// Heard once a round has ended since svrngs came up, answered or not. Plant: `heard` saying `FromNone` for no round.
#[test]
fn svrngs_has_heard_from_its_groups_once_a_round_has_ended() {
    assert_eq!(heard(0, 0), Heard::NotYet);
    assert_eq!(
        heard(0, 3),
        Heard::NotYet,
        "answers before any round ended are not a round heard"
    );
    assert_eq!(heard(1, 2), Heard::From(NonZeroU64::new(2).unwrap()));
    assert_eq!(heard(4, 0), Heard::FromNone);
}

/// Back from a power cut, it starts nothing until heard, its record maybe stale. Plant: plan.rs `unheard` made `false`.
#[test]
fn a_returning_computer_starts_nothing_before_it_hears_from_its_group() {
    let wait = Step::Wait {
        group: "g1".into(),
        app: "mine".into(),
        act: "s1".into(),
    };
    assert_eq!(back(0, 0), [wait], "not yet heard: it waits");
    for (ended, answered) in [(1, 1), (1, 0)] {
        let steps = back(ended, answered);
        assert!(
            matches!(&steps[..], [Step::Start { app, .. }] if app == "mine"),
            "heard after {ended} rounds, {answered} answered: it starts {steps:?}"
        );
    }
}
