// SPDX-License-Identifier: AGPL-3.0-or-later
//! A W3C WoT Thing Description 1.1, read for `svrngs check`: a device behind a bridge, found by its `service-desc` link.

use serde_json::Value;

use super::{absolute, words, Adapter, Op};

pub(super) struct Td;

/// Each kind of affordance, by the key its map is under.
const KINDS: [(&str, &str); 3] = [
    ("properties", "property"),
    ("actions", "action"),
    ("events", "event"),
];

impl Adapter for Td {
    fn recognises(&self, doc: &Value) -> bool {
        let td = |c: &Value| {
            c.as_str()
                .is_some_and(|c| c.starts_with("https://www.w3.org/20") && c.contains("/wot/td"))
        };
        let context = &doc["@context"];
        td(context) || context.as_array().is_some_and(|a| a.iter().any(td))
    }

    fn name(&self, _: &Value) -> String {
        "a Thing Description".into()
    }

    fn title<'d>(&self, doc: &'d Value) -> &'d str {
        doc["title"].as_str().unwrap_or_default()
    }

    fn summary(&self) -> &'static str {
        "title or description"
    }

    fn lacks(&self, doc: &Value) -> Vec<String> {
        let mut lacks = Vec::new();
        if let Some(base) = doc["base"].as_str().filter(|b| absolute(b)) {
            lacks.push(format!("its base names {base}, an address only your computer has: leave it out, or write a path such as /api"));
        }
        for (kind, name, affordance) in affordances(doc) {
            let typed = ["type", "oneOf", "enum", "const"]
                .iter()
                .any(|k| !affordance[k].is_null());
            if kind == "property" && !typed {
                lacks.push(format!("property {name} has no type: say its shape"));
            }
            let forms: Vec<&Value> = affordance["forms"]
                .as_array()
                .into_iter()
                .flatten()
                .collect();
            if !forms.iter().any(|f| f["href"].is_string()) {
                lacks.push(format!(
                    "{kind} {name} has no form with an href: say where it is asked"
                ));
            }
            for href in forms
                .iter()
                .filter_map(|f| f["href"].as_str())
                .filter(|h| absolute(h))
            {
                lacks.push(format!("{kind} {name}'s form names {href}, an address only your computer has: write a path such as /properties/{name}"));
            }
        }
        lacks
    }

    fn advice(&self, doc: &Value) -> Vec<String> {
        let mut advice = Vec::new();
        if words(&doc["title"]).is_none() {
            advice.push("it has no title: name your service in it".to_string());
        }
        if words(&doc["description"]).is_none() {
            advice.push(
                "it says nothing of what your service does: say it in a line, as its description"
                    .into(),
            );
        }
        advice
    }

    fn operations(&self, doc: &Value) -> Vec<Op> {
        let each = affordances(doc).map(|(kind, name, affordance)| Op {
            named: format!("{kind} {name}"),
            summary: words(&affordance["title"]).or(words(&affordance["description"])),
        });
        each.collect()
    }
}

/// Each affordance `doc` describes: its kind, its name and itself.
fn affordances(doc: &Value) -> impl Iterator<Item = (&'static str, &str, &Value)> {
    KINDS.into_iter().flat_map(move |(key, kind)| {
        let each = doc[key].as_object().into_iter().flatten();
        each.map(move |(name, affordance)| (kind, name.as_str(), affordance))
    })
}
