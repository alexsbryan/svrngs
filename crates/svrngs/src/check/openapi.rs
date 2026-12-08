// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenAPI 3.x, read for `svrngs check`: any HTTP service, found by its `service-desc` link.

use serde_json::Value;

use super::{absolute, words, Adapter, Op};

pub(super) struct OpenApi;

const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "patch", "head", "options", "trace",
];

impl Adapter for OpenApi {
    fn recognises(&self, doc: &Value) -> bool {
        doc["openapi"].as_str().is_some_and(|v| v.starts_with("3."))
    }

    fn name(&self, doc: &Value) -> String {
        format!("OpenAPI {}", doc["openapi"].as_str().unwrap_or_default())
    }

    fn title<'d>(&self, doc: &'d Value) -> &'d str {
        doc["info"]["title"].as_str().unwrap_or_default()
    }

    fn summary(&self) -> &'static str {
        "summary"
    }

    fn lacks(&self, doc: &Value) -> Vec<String> {
        let mut lacks = Vec::new();
        if !doc["paths"].is_object() {
            lacks.push("it has no paths: describe each route your service answers".to_string());
        }
        let servers = doc["servers"].as_array().into_iter().flatten();
        for named in servers
            .filter_map(|s| s["url"].as_str())
            .filter(|a| absolute(a))
        {
            lacks.push(format!("its servers names {named}, an address only your computer has: leave it out, or write a path such as /api"));
        }
        for (method, path, op) in operations(doc) {
            let bodies = [("request", deref(doc, &op["requestBody"]))].into_iter();
            let answers = op["responses"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(code, r)| (code.as_str(), deref(doc, r)));
            for (what, said) in bodies.chain(answers) {
                for (media, content) in said["content"].as_object().into_iter().flatten() {
                    if content["schema"].is_null() {
                        lacks.push(format!(
                            "{method} {path}'s {what} body ({media}) has no schema: say its shape"
                        ));
                    }
                }
            }
        }
        lacks
    }

    fn advice(&self, doc: &Value) -> Vec<String> {
        let mut advice = Vec::new();
        if words(&doc["info"]["title"]).is_none() {
            advice.push("it has no title: name your service in it".to_string());
        }
        if words(&doc["info"]["summary"])
            .or(words(&doc["info"]["description"]))
            .is_none()
        {
            advice.push(
                "it says nothing of what your service does: say it in a line, as info.summary"
                    .into(),
            );
        }
        let unnamed = operations(doc).filter(|(.., op)| words(&op["operationId"]).is_none());
        advice.extend(unnamed.map(|(method, path, _)| {
            format!("{method} {path} has no operationId: give it an id programs can call it by")
        }));
        advice
    }

    fn operations(&self, doc: &Value) -> Vec<Op> {
        let each = operations(doc).map(|(method, path, op)| Op {
            named: format!("{method} {path}"),
            summary: words(&op["summary"]),
        });
        each.collect()
    }
}

/// Each operation in `doc`'s paths: its method, upper case, its path and itself.
fn operations(doc: &Value) -> impl Iterator<Item = (String, &str, &Value)> {
    let paths = doc["paths"].as_object().into_iter().flatten();
    paths.flat_map(move |(path, item)| {
        let item = deref(doc, item);
        METHODS
            .iter()
            .filter(|m| item[**m].is_object())
            .map(move |m| (m.to_ascii_uppercase(), path.as_str(), &item[*m]))
    })
}

/// `v`, or what its local `$ref` names in `doc`.
fn deref<'d>(doc: &'d Value, v: &'d Value) -> &'d Value {
    let local = v["$ref"].as_str().and_then(|r| r.strip_prefix('#'));
    local.and_then(|pointer| doc.pointer(pointer)).unwrap_or(v)
}
