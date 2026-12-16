// SPDX-License-Identifier: AGPL-3.0-or-later
//! eudoxia's lean vectors at the door (apps/canon/vendor/decide/conformance/group.json): each record as the rail admits
//! it, read and answered here.
use eudoxia_community::group::{Learned, Offer};

use super::*;

const VECTORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/canon/vendor/decide/conformance/group.json"
);

/// A vector's record as the rail admits it: its entries as admitted ops stamped with the Group rules app (grant.rs
/// `entry`), its spans and gaps.
fn admitted(record: &Value) -> (Vec<AdmittedOp>, Vec<Span>, Vec<RailGap>) {
    let app = record["app"].as_str().unwrap();
    let ops = (record["entries"].as_array().unwrap().iter())
        .map(|e| {
            let mut e = e.clone();
            if e["payload"]["app"] == app {
                e["payload"]["app"] = json!(RULES);
            }
            serde_json::from_value(e).expect("an admitted op")
        })
        .collect();
    let spans = (record["spans"].as_array().unwrap().iter())
        .map(|s| Span {
            person: Person::parse(s["person"].as_str().unwrap()).unwrap(),
            joined: s["joined"].as_i64(),
            left: s["left"].as_i64(),
            person_key: s["person_key"].as_str().unwrap().into(),
        })
        .collect();
    let id = |v: &Value| serde_json::from_value(v.clone()).expect("an op id");
    let gaps = (record["gaps"].as_array().unwrap().iter())
        .map(|g| {
            let actor = g["actor"].as_str().unwrap().to_string();
            match g["gap"].as_str().unwrap() {
                "sequence_hole" => RailGap::SequenceHole {
                    actor,
                    from: g["from"].as_u64().unwrap(),
                    to: g["to"].as_u64().unwrap(),
                },
                "sequence_fork" => RailGap::SequenceFork {
                    actor,
                    seq: g["seq"].as_u64().unwrap(),
                    ids: g["ids"].as_array().unwrap().iter().map(id).collect(),
                },
                "refused" => RailGap::NotAMember {
                    id: id(&g["id"]),
                    actor,
                },
                other => panic!("a gap the vectors don't hold: {other}"),
            }
        })
        .collect();
    (ops, spans, gaps)
}

/// Each light vector answers through the door as through the engine: the same record and learning, the same answer.
/// Planted: `gap` dropping a fork.
#[test]
fn the_door_answers_each_raw_record_as_the_page_engine_does() {
    let all: Value = serde_json::from_str(&std::fs::read_to_string(VECTORS).unwrap()).unwrap();
    let (mut n, mut strict) = (0, 0);
    for v in all["vectors"].as_array().unwrap() {
        let (name, fold) = (&v["name"], &v["input"]["fold"]);
        if fold["caution"] != "light" {
            strict += 1;
            continue;
        }
        let (ops, spans, gaps) = admitted(&fold["record"]);
        let held = super::record(
            fold["record"]["group"].as_str().unwrap(),
            (&ops, &spans, &gaps),
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let learned: Learned = serde_json::from_value(fold["learned"].clone()).unwrap();
        let at = Checkpoint {
            version: 1,
            learned,
        };
        let mut kept = Some(Kept { at, read: None });
        let state = read(dir.path(), &mut kept, &held, fold["at"].as_i64().unwrap());
        let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
        let use_: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
        let answer = serde_json::to_value(group::check(&state, &offer, &use_)).unwrap();
        assert_eq!(answer, v["answer"], "{name}");
        n += 1;
    }
    assert_eq!(
        (n, strict),
        (331, 87),
        "every light vector of eudoxia's 418"
    );
}
