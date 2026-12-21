// SPDX-License-Identifier: AGPL-3.0-or-later
//! cases.json, answered by the reader as the node links it; ../room.test.mjs holds the page's build to the same file.

use serde_json::{Value, json};

/// The file's cases, each its record entries (labels made canon ids), its moment, and its expected answer, ids
/// resolved.
pub fn cases() -> (Value, Vec<Case>) {
    let file: Value = serde_json::from_str(include_str!("../cases.json")).unwrap();
    let mut done: Vec<(String, Vec<Value>, Labels)> = Vec::new();
    let mut out = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap().to_owned();
        let (mut entries, mut ids) = match case["from"].as_str() {
            Some(from) => done
                .iter()
                .find(|d| d.0 == from)
                .map(|d| (d.1.clone(), d.2.clone()))
                .unwrap(),
            None => (Vec::new(), Vec::new()),
        };
        for e in case["entries"].as_array().unwrap() {
            let act = resolve(&e["act"], &ids, file["approval"].as_str().unwrap());
            let (person, ts) = (e["person"].as_str().unwrap(), e["ts_unix"].as_i64().unwrap());
            if let Some(label) = e["label"].as_str() {
                let mut kind = act.clone();
                kind.as_object_mut().unwrap().remove("actor");
                let kind: canon_core::ActKind = serde_json::from_value(kind).unwrap();
                let id = canon_core::Act::new(kind, ts, format!("human:{person}")).id;
                ids.push((label.to_owned(), id.to_string()));
            }
            let app = e.get("app").cloned().unwrap_or(json!("canon"));
            // Its signer's key, `<person>-key` unless the case gives one (null for none), and whose behalf if any.
            let key = e.get("person_key").cloned().unwrap_or(json!(format!("{person}-key")));
            let mut entry = json!({ "person": person, "person_key": key, "ts_unix": ts, "payload": { "kind": "act", "app": app, "act": act } });
            if let Some(whose) = e.get("on_behalf_of") {
                entry["on_behalf_of"] = whose.clone();
            }
            entries.push(entry);
        }
        let expect = resolve(&case["expect"], &ids, "");
        out.push((name.clone(), entries.clone(), case["at"].as_i64().unwrap(), expect));
        done.push((name, entries, ids));
    }
    (file, out)
}

/// A case: its name, record entries, moment and expected answer.
type Case = (String, Vec<Value>, i64, Value);
/// Each label with the canon id of its entry.
type Labels = Vec<(String, String)>;

/// `v` with each "@label" made its id, and "$approval" the file's approval text.
fn resolve(v: &Value, ids: &[(String, String)], approval: &str) -> Value {
    match v {
        Value::String(s) if s == "$approval" => json!(approval),
        Value::String(s) if s.starts_with('@') => json!(ids.iter().find(|(l, _)| *l == s[1..]).unwrap().1),
        Value::Array(a) => Value::Array(a.iter().map(|x| resolve(x, ids, approval)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), resolve(x, ids, approval))).collect()),
        other => other.clone(),
    }
}

#[test]
fn every_case_answered_as_the_file_expects() {
    let (file, cases) = cases();
    let group = file["group"].as_str().unwrap();
    assert!(cases.len() >= 23, "every case read");
    for (name, entries, at, expect) in cases {
        // A case's own spans, or the file's.
        let own = file["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name.as_str());
        let spans = own.and_then(|c| c.get("spans")).unwrap_or(&file["spans"]);
        let spans: Vec<house_rules_reader::Span> = serde_json::from_value(spans.clone()).unwrap();
        let got = match house_rules_reader::room(group, &entries, &spans, at) {
            Err(said) => {
                // The words people are shown: each case's `says` is in them.
                let says = own.and_then(|c| c["says"].as_str()).unwrap_or("");
                assert!(said.contains(says), "{name}: {said:?} holds {says:?}");
                json!({ "error": true })
            }
            Ok(room) => {
                let each = |(id, _, status): &house_rules_reader::Held| json!({ "id": id, "status": status });
                json!({ "adopted": room.is_some(), "approvals": room.iter().flatten().map(each).collect::<Vec<_>>() })
            }
        };
        assert_eq!(got, expect, "{name}");
        let approved = got["approvals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["status"] == "approved");
        let in_force = house_rules_reader::in_force(group, &entries, &spans, at).unwrap_or_default();
        assert_eq!(
            in_force.len(),
            approved.count(),
            "{name}: in force is exactly what the room calls approved"
        );
    }
}
