// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use octavia::{canon_core, eudoxia, group};

/// The simulator's declaration (APP_CONTRACT "Exact commands"): a temperature to 260 °C in steps of 5, a file list, and
/// its status read.
fn airlock() -> Governed {
    serde_json::from_value(serde_json::json!({ "v": 1, "resource": "printer",
        "commands": [{ "verb": "set_temperature", "key": { "name": "celsius", "unit": "celsius", "min": 0, "max": 260, "step": 5, "may_lower": false } },
            { "verb": "list_files" }],
        "reads": ["/status"] })).unwrap()
}

/// Each body the door's contract refuses, refused; each it carries, rebuilt exactly. Planted: a map parse, keeping
/// the last of two keys.
#[test]
fn a_command_is_carried_only_as_its_declaration_says() {
    let set = "/ops/v1/set_temperature";
    let ok = |path, body: &str| command(&airlock(), path, body.as_bytes()).map(|(sent, _)| sent);
    assert_eq!(
        ok(set, r#"{"celsius":240}"#),
        Ok(serde_json::json!({ "celsius": 240 }))
    );
    assert_eq!(
        ok(set, r#" { "celsius" : 260 } "#),
        Ok(serde_json::json!({ "celsius": 260 })),
        "the ceiling itself"
    );
    assert_eq!(ok("/ops/v1/list_files", "{}"), Ok(serde_json::json!({})));
    for (path, body, why) in [
        (set, r#"{"celsius":300}"#, "past its ceiling: never lowered"),
        (set, r#"{"celsius":241}"#, "off its step"),
        (set, r#"{"celsius":-5}"#, "below its range"),
        (set, r#"{"celsius":240.0}"#, "not a whole number"),
        (set, r#"{"celsius":"240"}"#, "a string"),
        (set, r#"{"celsius":99999999999999999999}"#, "overflow"),
        (set, r#"{"celsius":240,"celsius":300}"#, "a key twice"),
        (set, r#"{"celsius":240,"fan":1}"#, "an unknown key"),
        (set, r#"{"temp":240}"#, "an alias"),
        (set, "{}", "its key missing"),
        (set, "[240]", "not an object"),
        (
            "/ops/v1/list_files",
            r#"{"all":true}"#,
            "a key where none is declared",
        ),
        ("/ops/v1/eject", "{}", "an undeclared verb"),
        ("/status", "{}", "a read is not a command"),
    ] {
        assert!(ok(path, body).is_err(), "{why}: {body}");
    }
}

async fn asked(
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Result<Request, String> {
    let mut req = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let path = uri.split('?').next().unwrap().to_string();
    rebuilt(
        &airlock(),
        &path,
        req.body(Body::from(body.to_string())).unwrap(),
    )
    .await
    .map(|(req, _)| req)
}

/// A rebuilt request carries no client header, query, upgrade or encoding: only its method, path and rebuilt body.
#[tokio::test]
async fn the_door_rebuilds_the_exact_request_and_refuses_any_other() {
    let json = [
        ("content-type", "application/json"),
        ("x-forwarded-for", "evil"),
        ("cookie", "c"),
    ];
    let sent = asked(
        "POST",
        "/ops/v1/set_temperature",
        &json,
        r#"{ "celsius": 240 }"#,
    )
    .await
    .unwrap();
    assert_eq!(
        sent.headers().len(),
        1,
        "only its content type: {:?}",
        sent.headers()
    );
    let body = axum::body::to_bytes(sent.into_body(), 64).await.unwrap();
    assert_eq!(&body[..], br#"{"celsius":240}"#);
    let read = asked("GET", "/status", &[], "").await.unwrap();
    assert!(read.headers().is_empty());
    for (method, uri, headers, body, why) in [
        (
            "POST",
            "/ops/v1/set_temperature?celsius=300",
            &json[..1],
            r#"{"celsius":240}"#,
            "a query override",
        ),
        (
            "POST",
            "/ops/v1/set_temperature",
            &[("content-type", "text/plain")][..],
            r#"{"celsius":240}"#,
            "not JSON",
        ),
        (
            "POST",
            "/ops/v1/set_temperature",
            &[
                ("content-type", "application/json"),
                ("content-encoding", "gzip"),
            ][..],
            "x",
            "an encoding",
        ),
        (
            "GET",
            "/ops/v1/set_temperature",
            &[][..],
            "",
            "a command as a GET",
        ),
        (
            "GET",
            "/status",
            &[("upgrade", "websocket"), ("connection", "upgrade")][..],
            "",
            "an upgrade",
        ),
        ("GET", "/files", &[][..], "", "an undeclared read"),
        (
            "POST",
            "/ops/v1/set_temperature",
            &json[..1],
            &" ".repeat(2048),
            "a body past a command's",
        ),
    ] {
        assert!(asked(method, uri, headers, body).await.is_err(), "{why}");
    }
}

/// `person`'s use of their own lend: through no group's door, so only the groups it requires judge it.
fn own(person: &str) -> super::house::Sender {
    super::house::Sender {
        person: person.into(),
        comes: group::door::Comes::Member,
        through: None,
    }
}

/// Each person of House rules' reader cases by a key the kernel can hold: their name's byte, 32 times, as a seed.
fn keyed(text: &str) -> String {
    ["ada", "ana", "bo", "cy", "dee"]
        .iter()
        .fold(text.to_string(), |t, p| {
            let seed: [u8; 32] = std::array::from_fn(|i| p.as_bytes()[i % p.len()]);
            let key = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
            t.replace(&format!("{p}-key"), &hex::encode(key.to_bytes()))
        })
}

/// `v` with each "@label" its canon id and "$approval" the file's approval, as the reader's own cases.rs resolves them.
fn resolved(v: &serde_json::Value, ids: &[(String, String)], approval: &str) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::String(s) if s == "$approval" => approval.into(),
        Value::String(s) if s.starts_with('@') => ids
            .iter()
            .find(|(l, _)| *l == s[1..])
            .unwrap()
            .1
            .clone()
            .into(),
        Value::Array(a) => a.iter().map(|x| resolved(x, ids, approval)).collect(),
        Value::Object(o) => (o.iter())
            .map(|(k, x)| (k.clone(), resolved(x, ids, approval)))
            .collect(),
        other => other.clone(),
    }
}

/// A case read: its name, its entries, and each label's canon id.
type Done = (String, Vec<serde_json::Value>, Vec<(String, String)>);

/// House rules' reader cases as svrngs admits them: name, record, moment; a key's two spans as one, since svrngs states
/// one span per first key.
fn reader_cases() -> Vec<(String, group::Record, i64)> {
    let file: serde_json::Value = serde_json::from_str(&keyed(include_str!(
        "../../../../../apps/house-rules/reader/cases.json"
    )))
    .unwrap();
    let approval = file["approval"].as_str().unwrap();
    let mut done: Vec<Done> = Vec::new();
    let mut out = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap().to_string();
        let from = case["from"]
            .as_str()
            .map(|f| done.iter().find(|d| d.0 == f).unwrap());
        let (mut entries, mut ids) = from.map(|d| (d.1.clone(), d.2.clone())).unwrap_or_default();
        for e in case["entries"].as_array().unwrap() {
            let act = resolved(&e["act"], &ids, approval);
            let (person, ts) = (
                e["person"].as_str().unwrap(),
                e["ts_unix"].as_i64().unwrap(),
            );
            if let Some(label) = e["label"].as_str() {
                let mut kind = act.clone();
                kind.as_object_mut().unwrap().remove("actor");
                let kind: canon_core::ActKind = serde_json::from_value(kind).unwrap();
                let id = canon_core::Act::new(kind, ts, format!("human:{person}")).id;
                ids.push((label.into(), id.to_string()));
            }
            let key =
                (e.get("person_key").cloned()).unwrap_or(keyed(&format!("{person}-key")).into());
            let n = entries.len();
            let mut entry = serde_json::json!({ "id": format!("e{n}"), "actor": format!("device-{person}"),
                "person": person, "person_key": key, "seq": n, "ts_unix": ts, "voided": false,
                "payload": { "kind": "act", "app": e.get("app").cloned().unwrap_or("canon".into()), "act": act } });
            if let Some(whose) = e.get("on_behalf_of") {
                entry["on_behalf_of"] = whose.clone();
            }
            entries.push(entry);
        }
        let spans = case
            .get("spans")
            .unwrap_or(&file["spans"])
            .as_array()
            .unwrap();
        let mut one: Vec<serde_json::Value> = Vec::new();
        for span in spans {
            match one
                .iter_mut()
                .find(|o| o["person_key"] == span["person_key"])
            {
                None => one.push(span.clone()),
                Some(o) => {
                    let (a, b) = (o["joined"].as_i64(), span["joined"].as_i64());
                    o["joined"] = a.zip(b).map(|(a, b)| a.min(b)).into();
                    let (a, b) = (o["left"].as_i64(), span["left"].as_i64());
                    o["left"] = a.zip(b).map(|(a, b)| a.max(b)).into();
                }
            }
        }
        let spans = serde_json::Value::from(one);
        let group = file["group"].as_str().unwrap();
        let record = house_rules_reader::record(group, entries.clone(), spans).unwrap();
        out.push((name.clone(), record, case["at"].as_i64().unwrap()));
        done.push((name, entries, ids));
    }
    out
}

/// House rules' 24 reader cases through the door: let in exactly where the page's build reads it approved. Planted: the
/// required group left out.
#[test]
fn every_reader_case_is_decided_at_the_door_as_the_reader_reads_it() {
    let file: serde_json::Value = serde_json::from_str(&keyed(include_str!(
        "../../../../../apps/house-rules/reader/cases.json"
    )))
    .unwrap();
    let governed: Governed = serde_json::from_value(serde_json::json!({ "v": 1, "resource": "printer",
        "commands": [{ "verb": "set_temperature", "key": { "name": "temperature", "unit": "celsius", "min": 0,
        "max": 260, "step": 5, "may_lower": false } }], "requires": ["makerspace"] }))
    .unwrap();
    let (cy, bo) = (keyed("cy-key"), keyed("bo-key"));
    let cases = reader_cases();
    assert_eq!(cases.len(), 24, "every case read");
    let mut unlike = Vec::new();
    for (i, (name, record, at)) in cases.into_iter().enumerate() {
        let expect = &file["cases"][i]["expect"]["approvals"];
        let approved = expect
            .as_array()
            .into_iter()
            .flatten()
            .any(|a| a["status"] == "approved");
        let records = [("makerspace".to_string(), record)].into();
        let asked = (&governed.commands[0], Some(240));
        let decided =
            super::house::decide(&cy, (&governed, asked), &own(&bo), &records, at).unwrap();
        let permitted = decided.kept.decision.decision == eudoxia::Decision::Permitted;
        if permitted != approved {
            unlike.push(format!(
                "{name}: permitted {permitted}, answers {:?}",
                decided.kept.answers
            ));
        }
    }
    assert!(
        unlike.is_empty(),
        "{} unlike:\n{}",
        unlike.len(),
        unlike.join("\n")
    );
}

/// A group's record as House rules writes it, each act its person's own, for a test's door to read.
struct Rules {
    entries: Vec<serde_json::Value>,
    at: i64,
}

/// The scope a group's settings on lends are decided in, by the procedure it adopted for it.
const SETTINGS: &str = "house.lends";

impl Rules {
    /// Founded by Ana under most of the group, with most of it adopted for [`SETTINGS`].
    fn new() -> Self {
        let mut rules = Rules {
            entries: Vec::new(),
            at: 1_000,
        };
        rules.act("ana", serde_json::json!({ "op": "ratification", "text": "Most of us.", "rule": { "rule": "majority" } }));
        let room = rules.act(
            "ana",
            serde_json::json!({ "op": "ratification", "text": "Most of us, for lends.", "rule": { "rule": "majority" },
                "scope": SETTINGS }),
        );
        rules.yes("bo", &room);
        rules
    }

    /// `act`, written by `person` from their own computer; its canon id.
    fn act(&mut self, person: &str, act: serde_json::Value) -> String {
        let kind: canon_core::ActKind = serde_json::from_value(act.clone()).unwrap();
        let id = canon_core::Act::new(kind, self.at, format!("human:{person}")).id;
        let n = self.entries.len();
        self.entries.push(serde_json::json!({ "id": format!("e{n}"), "actor": format!("device-{person}"),
            "person": person, "person_key": keyed(&format!("{person}-key")), "seq": n, "ts_unix": self.at,
            "voided": false, "payload": { "kind": "act", "app": "canon", "act": act } }));
        self.at += 1;
        id.to_string()
    }

    fn yes(&mut self, person: &str, id: &str) -> String {
        self.act(
            person,
            serde_json::json!({ "op": "position", "about": id, "pull": "toward", "because": "" }),
        )
    }

    fn no(&mut self, person: &str, id: &str) -> String {
        self.act(
            person,
            serde_json::json!({ "op": "position", "about": id, "pull": "against", "because": "" }),
        )
    }

    /// `limit` on lends, put by `person`.
    fn limit(&mut self, person: &str, limit: group::Limit) -> String {
        let setting = group::Setting {
            scope: Some(SETTINGS.into()),
            value: group::Value::Limit(limit),
        };
        self.act(
            person,
            serde_json::json!({ "op": "assert", "text": setting.text() }),
        )
    }

    fn record(&self, group: &str) -> group::Record {
        let spans = ["ana", "bo", "cy"].map(|p| {
            serde_json::json!({ "person": p, "joined": null, "left": null, "person_key": keyed(&format!("{p}-key")) })
        });
        house_rules_reader::record(group, self.entries.clone(), spans.to_vec().into()).unwrap()
    }
}

/// Ana's lend of `resource`: its one command `verb`, keyed in `unit` or not, required of `requires`.
fn lent(resource: &str, (verb, unit): (&str, Option<&str>), requires: &[&str]) -> Governed {
    let key = unit.map(|u| {
        serde_json::json!({ "name": "level", "unit": u, "min": 0, "max": 100, "step": 1,
        "may_lower": false })
    });
    let mut command = serde_json::json!({ "verb": verb });
    if let Some(key) = key {
        command["key"] = key;
    }
    serde_json::from_value(
        serde_json::json!({ "v": 1, "resource": resource, "commands": [command],
        "requires": requires }),
    )
    .unwrap()
}

/// `person`'s command, let in as `comes` through `group`.
fn through(person: &str, comes: group::door::Comes, group: &str) -> super::house::Sender {
    super::house::Sender {
        person: keyed(&format!("{person}-key")),
        comes,
        through: Some(group.into()),
    }
}

/// On Ana's lend through the group its door and turns bind, a shrink only on her yes; an unsaid count is unknown.
#[test]
fn a_groups_door_and_turns_bind_and_a_shrink_binds_only_on_the_lenders_yes() {
    // Planted: the lender's yes ignored; a shrink bound without it; an unsaid count read as none.
    use group::door::Comes;
    use group::Limit;
    let ana = keyed("ana-key");
    let at_once = |n| Limit {
        thing: Some(group::ThingId("films".into())),
        at_once: std::num::NonZeroU16::new(n),
        ..Default::default()
    };
    // The limit put by `by`, then each of `said` answers it.
    let history = |by: &str, limit: Limit, said: &[(&str, bool)]| {
        let mut rules = Rules::new();
        let id = rules.limit(by, limit);
        if by != "cy" {
            rules.yes("cy", &id);
        }
        for (who, yes) in said {
            match yes {
                true => rules.yes(who, &id),
                false => rules.no(who, &id),
            };
        }
        rules.record("g")
    };
    let only_bo = Limit {
        members: Some([keyed("bo-key")].into()),
        ..at_once(1)
    };
    let only_bo = Limit {
        at_once: None,
        ..only_bo
    };
    let no_guests = Limit {
        no_guests: true,
        ..at_once(1)
    };
    let no_guests = Limit {
        at_once: None,
        ..no_guests
    };
    let (member, guest) = (Comes::Member, Comes::Guest);
    // Each: its name, the record, how Cy comes, and whether it permits and says a part unbound.
    let cases = [
        (
            "at once by Bo, Cy's yes: not Ana's",
            history("bo", at_once(1), &[]),
            member,
            (true, true),
        ),
        (
            "at once, Ana says no",
            history("bo", at_once(1), &[("ana", false)]),
            member,
            (true, true),
        ),
        (
            "at once, Ana says yes",
            history("bo", at_once(1), &[("ana", true)]),
            member,
            (false, false),
        ),
        (
            "at once put by Ana",
            history("ana", at_once(1), &[]),
            member,
            (false, false),
        ),
        (
            "at once for a guest: the door",
            history("bo", at_once(1), &[]),
            guest,
            (false, false),
        ),
        (
            "no guests, a guest",
            history("bo", no_guests.clone(), &[]),
            guest,
            (false, false),
        ),
        (
            "no guests, a member: bound, not theirs",
            history("bo", no_guests, &[]),
            member,
            (true, false),
        ),
        (
            "only Bo, Cy asks",
            history("bo", only_bo.clone(), &[]),
            member,
            (true, true),
        ),
        (
            "only Bo, Ana's yes",
            history("bo", only_bo, &[("ana", true)]),
            member,
            (false, false),
        ),
    ];
    let mut unlike = Vec::new();
    for (name, record, comes, (permit, unbound)) in cases {
        let governed = lent("films", ("use", None), &[]);
        let records = [("g".to_string(), record)].into();
        let sender = through("cy", comes, "g");
        let asked = (&governed.commands[0], None);
        let decided =
            super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap();
        let permitted = decided.kept.decision.decision == eudoxia::Decision::Permitted;
        let said = decided.walk.said.iter().any(|u| u.group == "g");
        if (permitted, said) != (permit, unbound) {
            unlike.push(format!(
                "{name}: permitted {permitted}, said {said}, {:?}",
                decided.kept.answers
            ));
        }
    }
    assert!(
        unlike.is_empty(),
        "{} unlike:\n{}",
        unlike.len(),
        unlike.join("\n")
    );
}

/// P6: an operation and unit no code here knows (`glow_level` in glimmers, on `lux`), approved by the required group,
/// narrowed by its turns.
#[test]
fn an_operation_no_code_has_seen_is_approved_and_narrowed_by_its_group() {
    // Planted: a group's turns bound only on the lender's yes.
    use group::{door::Comes, Amount, Command, Key, Limit, ThingId};
    let (ana, cy) = (keyed("ana-key"), keyed("cy-key"));
    let mut rules = Rules::new();
    let room = serde_json::json!({ "op": "ratification", "text": "Most of us, for commands.",
        "rule": { "rule": "majority" }, "scope": "house.commands" });
    let room = rules.act("ana", room);
    rules.yes("bo", &room);
    let approval = Command {
        key: Some(Key {
            max: 100,
            min: 0,
            name: "level".into(),
            unit: "glimmers".into(),
        }),
        lender: ana.clone(),
        names: Vec::new(),
        people: [cy.clone()].into(),
        resource: "lux".into(),
        v: 1,
        verb: "glow_level".into(),
    };
    let approval = rules.act(
        "ana",
        serde_json::json!({ "op": "assert", "text": approval.text() }),
    );
    rules.act(
        "ana",
        serde_json::json!({ "op": "scoped", "commitment": approval, "scope": "house.commands" }),
    );
    rules.yes("bo", &approval);
    let most = Limit {
        thing: Some(ThingId("lux".into())),
        most: [(
            "glow_level".into(),
            Amount {
                value: 50,
                unit: "glimmers".into(),
            },
        )]
        .into(),
        ..Default::default()
    };
    let most = rules.limit("bo", most);
    rules.yes("cy", &most);
    let records = [("g".to_string(), rules.record("g"))].into();
    let governed = lent("lux", ("glow_level", Some("glimmers")), &["g"]);
    // Let in, or the words a person refused is told: what kept it out at the group.
    let ask = |who: &str, level| {
        let asked = (&governed.commands[0], Some(level));
        let sender = through(who, Comes::Member, "g");
        let decided =
            super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap();
        let said = super::house::said("g", &decided.kept.answers["g"]);
        (
            decided.kept.decision.decision == eudoxia::Decision::Permitted,
            said,
        )
    };
    assert_eq!(
        ask("cy", 40),
        (true, None),
        "approved, within the group's most"
    );
    let most = Some("g lets each person ask only so much of it, and this asks more".to_string());
    assert_eq!(
        ask("cy", 60),
        (false, most),
        "past the group's most, with no yes of Ana's to it"
    );
    let none = Some("g hasn’t approved this for you yet".to_string());
    assert_eq!(ask("bo", 40), (false, none), "nobody approved Bo");
}
