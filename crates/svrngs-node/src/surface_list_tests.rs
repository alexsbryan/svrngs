// SPDX-License-Identifier: AGPL-3.0-or-later
//! Holds contract/svrngs.yaml, the one document of what an app asks of svrngs (svrn-docs INTERFACE.md §15.1), to the
//! code and the guide, each way.

use std::collections::BTreeSet;

use serde_yaml::Value;
use svrngs_core::pass::Label;

use crate::door::limit::READS_A_MINUTE;
use crate::door::Kind;
use crate::folder::carried::{ACTS, READS_AN_HOUR, SQL, SUBSCRIPTIONS_MOST, WRITES_AN_HOUR};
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

/// Each word of `schema` with what its row maps it to, `<word> <to>`: a refusal word's one status, a finer word's word.
fn mapped(doc: &Value, schema: &str, to: &str) -> BTreeSet<String> {
    let rows = doc["components"]["schemas"][schema]["x-svrngs-words"].as_mapping();
    let row = |(w, r): (&Value, &Value)| {
        let to = &r[to];
        let to = to.as_u64().map_or_else(
            || to.as_str().unwrap_or_default().to_string(),
            |s| s.to_string(),
        );
        format!("{} {to}", w.as_str().unwrap_or_default())
    };
    rows.expect("each word has a row").iter().map(row).collect()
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

/// Every refusal's word, as the code reads it ([`Kind`], made from the document; `cargo xtask contract --check` holds
/// it made again).
fn words() -> BTreeSet<String> {
    Kind::ALL.iter().map(|k| k.as_str().to_string()).collect()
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
        format!(
            "sql-reads {READS_AN_HOUR} | {},{:03} reads at once, then one a second",
            READS_AN_HOUR / 1000,
            READS_AN_HOUR % 1000
        ),
        format!("subscriptions {SUBSCRIPTIONS_MOST} | {SUBSCRIPTIONS_MOST} open at once; a ninth ends the oldest"),
        format!(
            "room {} | {} MiB, shared evenly by the group's keys",
            svrngs_db::SIZE_MOST,
            svrngs_db::SIZE_MOST >> 20
        ),
    ]
    .into_iter()
    .collect()
}

/// The cells of `columns` of each row of the guide's reference's tables whose header's first cell is `header`, apart by
/// spaces.
fn reference(header: &str, columns: &[usize]) -> BTreeSet<String> {
    table("\n## The reference\n", header, columns)
}

/// [`reference`] in the guide's part under `heading`, to its next heading of that depth or above.
fn table(heading: &str, header: &str, columns: &[usize]) -> BTreeSet<String> {
    let section = GUIDE.split(heading).nth(1).expect("the guide has the part");
    let section = section.split("\n## ").next().unwrap_or_default();
    let section = section.split("\n### ").next().unwrap_or_default();
    let head = format!("\n| {header} |");
    let tables = section.split(&head).skip(1);
    let rows = tables.flat_map(|t| t.lines().skip(2).take_while(|l| l.starts_with('|')));
    let cells = |r: &str| {
        let cells: Vec<_> = r.split('|').map(str::trim).collect();
        let picked = columns.iter().map(|c| cells.get(c + 1).copied());
        Some(picked.collect::<Option<Vec<_>>>()?.join(" "))
    };
    rows.filter_map(cells).collect()
}

/// The document is the code's, and the code's the document (INTERFACE §15.1). Planted: a word not in `Kind`;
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
    let schemas = doc["components"]["schemas"]
        .as_mapping()
        .expect("the document has schemas");
    for (name, schema) in schemas
        .iter()
        .filter(|(_, s)| s["x-svrngs-words"].is_mapping())
    {
        let rows = schema["x-svrngs-words"].as_mapping().into_iter().flatten();
        let rows: BTreeSet<_> = rows
            .map(|(w, _)| w.as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(
            strings(&schema["x-extensible-enum"]),
            rows,
            "{name:?}'s list, then the rows it is made from"
        );
    }
}

/// The headers the document tells a lent service (`lentRequest`), by name.
fn lent_request(doc: &Value) -> BTreeSet<String> {
    let params = doc["webhooks"]["lentRequest"]["post"]["parameters"].as_sequence();
    let named = params.into_iter().flatten().map(|p| {
        let name = p["$ref"].as_str().expect("a parameter's $ref");
        let param = &doc["components"]["parameters"][name.rsplit('/').next().unwrap_or_default()];
        param["name"].as_str().expect("a header's name").to_string()
    });
    named.collect()
}

/// Every path svrngs answers at an app's origin is under one prefix the document reserves: the folder calls, a lend
/// page's open and capability paths, and sign-in. Planted: `/svrngs-` taken out of the list.
#[test]
fn each_path_svrngs_answers_at_an_app_s_origin_is_reserved() {
    let doc = document();
    let mut tags = doc["tags"].as_sequence().into_iter().flatten();
    let folder = tags
        .find(|t| t["name"] == "folder")
        .expect("the folder tag");
    let reserved = strings(&folder["x-svrngs-reserved"]);
    let ours = [
        crate::session::OPEN_PATH,
        crate::session::AS_PATH,
        crate::oidc::AUTHORIZE_PATH,
    ];
    for path in calls(&doc).into_iter().chain(ours.map(String::from)) {
        let under = reserved.iter().filter(|r| path.starts_with(r.as_str()));
        assert_eq!(under.count(), 1, "{path} is under one of {reserved:?}");
    }
}

/// Each header name the document uses is in its list, `HeaderName`: those told a service, a program's own, and those on
/// an answer. The door's are held to it in door/tests.rs. Planted: `x-svrngs-ask` out of the list.
#[test]
fn each_header_the_document_names_is_in_its_list() {
    let doc = document();
    let list = strings(&doc["components"]["schemas"]["HeaderName"]["x-extensible-enum"]);
    let on = |headers: &Value| {
        let keys = headers.as_mapping().into_iter().flatten();
        keys.map(|(name, _)| name.as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    };
    let answered = &doc["webhooks"]["lentRequest"]["post"]["responses"]["default"]["headers"];
    let refused = &doc["components"]["responses"]["Refused"]["headers"];
    let program = &doc["components"]["parameters"]["AppendAccepted"]["name"];
    let mut named = lent_request(&doc);
    named.extend(on(answered).into_iter().chain(on(refused)));
    named.extend(program.as_str().map(str::to_string));
    let ours = named.iter().filter(|n| n.starts_with("x-svrngs-"));
    let unlisted: Vec<_> = ours.filter(|n| !list.contains(*n)).collect();
    assert!(
        unlisted.is_empty(),
        "named in the document, and not in HeaderName: {unlisted:?}"
    );
}

/// The guide's reference is the document's, each way: calls, limits, words and statuses, the database's words, and the
/// headers a service is told. Planted: a word only in the guide; `kept` at 404 there; `not-here` said as `closed`;
/// `x-svrngs-app` out of the guide's headers.
#[test]
fn the_guide_s_reference_is_the_document_and_the_document_is_the_reference_s() {
    let doc = document();
    let told = reference("Call", &[0]).into_iter().filter_map(|c| {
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
        reference("Limit", &[1]),
        "the document's limits, then the guide's"
    );
    assert_eq!(
        named,
        reference("Limit", &[0]),
        "the document's limits' names, then the guide's"
    );
    let said = reference("Word", &[0, 1])
        .into_iter()
        .map(|w| w.replace('`', ""));
    assert_eq!(
        mapped(&doc, "Kind", "status"),
        said.collect(),
        "the document's words and their statuses, then the guide's"
    );
    let headers = table("\n### What your server gets\n", "Header", &[0]);
    let headers = headers
        .iter()
        .flat_map(|c| c.split(", "))
        .map(|h| h.replace('`', ""));
    assert_eq!(
        lent_request(&doc),
        headers.collect(),
        "the headers the document tells a lent service, then the guide's"
    );
    let finer = reference("Refused", &[0, 1])
        .into_iter()
        .map(|w| w.replace('`', ""));
    assert_eq!(
        mapped(&doc, "SqlWord", "kind"),
        finer.collect(),
        "the document's database words and the word each is said with, then the guide's"
    );
}
