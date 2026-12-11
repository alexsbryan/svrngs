// SPDX-License-Identifier: AGPL-3.0-or-later
//! Holds contract/svrngs.yaml, the one document of what an app asks of svrngs (svrn-docs INTERFACE.md §15.1), to the
//! code and the guide, each way.

use std::collections::BTreeSet;

use serde_yaml::Value;
use svrngs_core::pass::Label;

use crate::door::limit::READS_A_MINUTE;
use crate::door::LendRefusal::{self, *};
use crate::folder::carried::{ACTS, SQL, WRITES_AN_HOUR};
use crate::origin::SEND_MAX;
use crate::surface::{AppRoute, GUIDE, LEND_PATH, READS_PATH, STOP_SUFFIX, TO_PATH};

/// The document, read whole.
fn document() -> Value {
    serde_yaml::from_str(include_str!("../../../contract/svrngs.yaml"))
        .expect("contract/svrngs.yaml is YAML")
}

/// The strings of `value`, a list.
fn strings(value: &Value) -> BTreeSet<String> {
    let list = value.as_sequence().expect("a list");
    list.iter()
        .map(|s| s.as_str().expect("a string").to_string())
        .collect()
}

/// A folder app's calls: each path with an operation tagged `folder`, `{label}` a lend's label and `{path}` any path.
fn calls(doc: &Value) -> BTreeSet<String> {
    let folder = |op: &Value| {
        op["tags"]
            .as_sequence()
            .is_some_and(|t| t.iter().any(|t| t == "folder"))
    };
    let paths = doc["paths"].as_mapping().expect("the document has paths");
    let ours = paths.iter().filter(|(_, item)| {
        item.as_mapping()
            .into_iter()
            .flatten()
            .any(|(_, op)| folder(op))
    });
    ours.map(|(path, _)| path.as_str().expect("a path").to_string())
        .collect()
}

/// The refusal words, `Kind`'s.
fn kinds(doc: &Value) -> BTreeSet<String> {
    strings(&doc["components"]["schemas"]["Kind"]["x-extensible-enum"])
}

/// The limits, `<name> <number> | <the most, as the guide says it>`, and each one's name in the guide.
fn limited(doc: &Value) -> (BTreeSet<String>, BTreeSet<String>) {
    let limits = doc["components"]["x-svrngs-limits"]
        .as_mapping()
        .expect("the document has limits");
    let said = |l: &Value| {
        l["said"]
            .as_str()
            .expect("a limit says its most")
            .to_string()
    };
    let named = |l: &Value| {
        l["description"]
            .as_str()
            .expect("a limit has its name")
            .to_string()
    };
    let number = |l: &Value| l["most"].as_u64().expect("a limit has a number");
    let each = limits
        .iter()
        .map(|(name, l)| format!("{} {} | {}", name.as_str().unwrap(), number(l), said(l)));
    (each.collect(), limits.values().map(named).collect())
}

/// How the document spells `route`, none for the app's own files. Every
/// variant is named, so a new one fails to compile here until it is spelled.
fn spelled(route: &AppRoute) -> Option<String> {
    match route {
        AppRoute::Acts => Some(ACTS.into()),
        AppRoute::Sql => Some(SQL.into()),
        AppRoute::Reads => Some(READS_PATH.into()),
        AppRoute::Stop(_) => Some(format!("{READS_PATH}/{{label}}{STOP_SUFFIX}")),
        AppRoute::To => Some(TO_PATH.into()),
        AppRoute::Lend(..) => Some(format!("{LEND_PATH}/{{label}}/{{path}}")),
        AppRoute::Own => None,
    }
}

/// Every refusal's word. Every variant is named, so a new one fails to
/// compile here until it is listed.
fn words() -> BTreeSet<String> {
    let every = [
        Away, Pass, Unvouched, Closed, Unlent, Path, Full, Fault, Unasked, Stopped, Removed, Ended,
        Limit, Share, Using,
    ];
    for r in every {
        match r {
            Away | Pass | Unvouched | Closed | Unlent | Path | Full | Fault | Unasked | Stopped
            | Removed | Ended | Limit | Share | Using => {}
        }
    }
    every
        .into_iter()
        .map(|r: LendRefusal| r.as_str().to_string())
        .collect()
}

/// The limits, `<name> <number> | <the most>`, as the code's numbers say
/// them.
fn limits() -> BTreeSet<String> {
    let (entry, writes, reads) = (
        svrngs_core::MAX_PAYLOAD_BYTES,
        WRITES_AN_HOUR,
        READS_A_MINUTE,
    );
    [
        format!("entry {entry} | {} KiB", entry / 1024),
        format!(
            "writes {writes} | {writes} entries at once, then one every {} seconds",
            3600 / writes
        ),
        format!(
            "reads {reads} | {reads} reads at once, then {} a second",
            reads / 60
        ),
        format!("send {SEND_MAX} | {} MiB", SEND_MAX >> 20),
    ]
    .into_iter()
    .collect()
}

/// The cells of `column` of each row of the guide's reference's tables
/// whose header's first cell is `header`.
fn reference(header: &str, column: usize) -> BTreeSet<String> {
    let section = GUIDE
        .split("\n## The reference\n")
        .nth(1)
        .expect("the guide has a reference");
    let section = section.split("\n## ").next().unwrap_or_default();
    let head = format!("\n| {header} |");
    let tables = section.split(&head).skip(1);
    let rows = tables.flat_map(|t| t.lines().skip(2).take_while(|l| l.starts_with('|')));
    rows.filter_map(|r| Some(r.split('|').nth(column + 1)?.trim().to_string()))
        .collect()
}

/// The document is the code's, and the code's the document (INTERFACE §15.1). Planted: a word not in `LendRefusal`;
/// `/svrngs-to` taken out.
#[test]
fn the_document_is_the_code_s_and_the_code_s_is_the_document() {
    let doc = document();
    let films = Label::of(&[2; 32], "films");
    let every = [
        AppRoute::Acts,
        AppRoute::Sql,
        AppRoute::Reads,
        AppRoute::Stop(films.clone()),
        AppRoute::To,
        AppRoute::Lend(Some(films), "/x".into()),
    ];
    let code: BTreeSet<_> = every.iter().filter_map(spelled).collect();
    assert_eq!(
        calls(&doc),
        code,
        "contract/svrngs.yaml's folder calls, then the code's"
    );
    for route in calls(&doc) {
        let asked = route.replace("{label}", &Label::of(&[2; 32], "films").to_string());
        let parsed = AppRoute::of(&asked.replace("{path}", "x"));
        assert_eq!(
            spelled(&parsed).as_ref(),
            Some(&route),
            "{route} parses as {parsed:?}"
        );
    }
    assert_eq!(
        limited(&doc).0,
        limits(),
        "contract/svrngs.yaml's limits, then the code's"
    );
    assert_eq!(
        kinds(&doc),
        words(),
        "contract/svrngs.yaml's words, then the code's"
    );
}

/// The guide's reference is the document, and the document the reference's: calls, limits, words. Planted: a word
/// only in the guide.
#[test]
fn the_guide_s_reference_is_the_document_and_the_document_is_the_reference_s() {
    let doc = document();
    let told = reference("Call", 0).into_iter().filter_map(|c| {
        let call = c
            .strip_prefix("`GET ")
            .or_else(|| c.strip_prefix("`POST "))?;
        let path = call.trim_end_matches('`').split('?').next()?;
        Some(format!(
            "/{}",
            path.replace("<label>", "{label}")
                .replace("<path>", "{path}")
        ))
    });
    assert_eq!(
        calls(&doc),
        told.collect(),
        "the document's calls, then the guide's"
    );
    let (limits, named) = limited(&doc);
    let most = limits
        .into_iter()
        .filter_map(|l| Some(l.split_once(" | ")?.1.to_string()));
    assert_eq!(
        most.collect::<BTreeSet<_>>(),
        reference("Limit", 1),
        "the document's limits, then the guide's"
    );
    assert_eq!(
        named,
        reference("Limit", 0),
        "the document's limits' names, then the guide's"
    );
    let said = reference("Word", 0)
        .into_iter()
        .map(|w| w.trim_matches('`').to_string());
    assert_eq!(
        kinds(&doc),
        said.collect(),
        "the document's words, then the guide's"
    );
}
