// SPDX-License-Identifier: AGPL-3.0-or-later
//! cases.json, answered by octavia's group fold from the reader's record, as the node and the page's build read it
//! (../room.test.mjs).

use octavia::canon_core;
use octavia::group::{self, Caution, Learned, Reading};
use serde_json::{Value, json};

/// A case: its name, record entries, spans, moment, expected answer, and the words it says when withheld.
type Case = (String, Vec<Value>, Value, i64, Value, String);
/// Each label with the canon id its entry's act was written under, and the entry's own id.
type Labels = Vec<(String, (String, String))>;

/// The file's cases: entries (labels made canon ids), people as svrngs states them (one span per first key), moment,
/// expected answer.
fn cases() -> (Value, Vec<Case>) {
    let file: Value = serde_json::from_str(include_str!("../cases.json")).unwrap();
    let mut done: Vec<(String, Vec<Value>, Labels)> = Vec::new();
    let mut out = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap().to_owned();
        let from = case["from"].as_str().map(|f| done.iter().find(|d| d.0 == f).unwrap());
        let (mut entries, mut ids) = from.map(|d| (d.1.clone(), d.2.clone())).unwrap_or_default();
        for e in case["entries"].as_array().unwrap() {
            let refs: Vec<_> = ids.iter().map(|(l, (id, _))| (l.clone(), id.clone())).collect();
            let act = resolve(&e["act"], &refs, file["approval"].as_str().unwrap());
            let (person, ts) = (e["person"].as_str().unwrap(), e["ts_unix"].as_i64().unwrap());
            let n = entries.len();
            if let Some(label) = e["label"].as_str() {
                let mut kind = act.clone();
                kind.as_object_mut().unwrap().remove("actor");
                let kind: canon_core::ActKind = serde_json::from_value(kind).unwrap();
                let id = canon_core::Act::new(kind, ts, format!("human:{person}")).id;
                ids.push((label.to_owned(), (id.to_string(), format!("e{n}"))));
            }
            let app = e.get("app").cloned().unwrap_or(json!("canon"));
            // Its signer's key, `<person>-key` unless the case gives one (null for none), and whose behalf if any.
            let key = e.get("person_key").cloned().unwrap_or(json!(format!("{person}-key")));
            let mut entry = json!({ "id": format!("e{n}"), "actor": format!("device-{person}"), "person": person,
                "person_key": key, "seq": n, "ts_unix": ts, "voided": false,
                "payload": { "kind": "act", "app": app, "act": act } });
            if let Some(whose) = e.get("on_behalf_of") {
                entry["on_behalf_of"] = whose.clone();
            }
            entries.push(entry);
        }
        let entry_ids: Vec<_> = ids.iter().map(|(l, (_, e))| (l.clone(), e.clone())).collect();
        let expect = resolve(&case["expect"], &entry_ids, "");
        let spans = one_per_key(case.get("spans").unwrap_or(&file["spans"]));
        let says = case["says"].as_str().unwrap_or("").to_owned();
        out.push((
            name.clone(),
            entries.clone(),
            spans,
            case["at"].as_i64().unwrap(),
            expect,
            says,
        ));
        done.push((name, entries, ids));
    }
    (file, out)
}

/// `spans` as svrngs states them: one per first key, from its first joining to its last leaving.
fn one_per_key(spans: &Value) -> Value {
    let mut one: Vec<Value> = Vec::new();
    for span in spans.as_array().unwrap() {
        match one.iter_mut().find(|o| o["person_key"] == span["person_key"]) {
            None => one.push(span.clone()),
            Some(o) => {
                let (a, b) = (o["joined"].as_i64(), span["joined"].as_i64());
                o["joined"] = a.zip(b).map(|(a, b)| a.min(b)).into();
                let (a, b) = (o["left"].as_i64(), span["left"].as_i64());
                o["left"] = a.zip(b).map(|(a, b)| a.max(b)).into();
            }
        }
    }
    one.into()
}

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
    assert!(cases.len() >= 24, "every case read");
    let mut unlike = Vec::new();
    for (name, entries, spans, at, expect, says) in cases {
        let record = house_rules_reader::record(group, entries, spans);
        let read = record.map(|r| {
            let (state, _) = group::fold(&r, at, &Learned::default(), Caution::Light);
            let room = canon_core::Scope::new("house").unwrap();
            (group::room(&state), group::read_entries(&r, &room).entries)
        });
        let got = match read {
            Err(said) if said.contains(&says) => json!({ "error": true }),
            Err(said) => json!({ "error": said }),
            Ok((Err(reason), _)) => {
                let said = house_rules_reader::why(reason);
                json!({ "error": if said.contains(&says) { json!(true) } else { json!(said) } })
            }
            Ok((Ok(room), read)) => {
                // Each approval by the entry it was written in.
                let entry = |act: &str| {
                    let counted = |e: &&group::EntryRead| match &e.reading {
                        Reading::Counted { act: a } | Reading::Unbound { act: a } => a.id.to_string() == act,
                        _ => false,
                    };
                    read.iter().find(counted).map(|e| e.id.clone())
                };
                let each = |p: &group::Placed| json!({ "id": entry(&p.act), "status": p.status });
                json!({ "adopted": room.is_some(), "approvals": room.iter().flatten().map(each).collect::<Vec<_>>() })
            }
        };
        if got != expect {
            unlike.push(format!("{name}: {got} not {expect}"));
        }
    }
    assert!(unlike.is_empty(), "{} unlike:\n{}", unlike.len(), unlike.join("\n"));
}
