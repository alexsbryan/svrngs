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
        using: Default::default(),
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

    /// `act`, written for `whose` on `writer`'s computer: its entry tied to no key of `whose`.
    fn act_for(&mut self, (writer, whose): (&str, &str), act: serde_json::Value) {
        self.act(writer, act);
        self.entries.last_mut().unwrap()["on_behalf_of"] = whose.into();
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

/// `person`'s command, let in as `comes` through `group`, the only one of its people using the thing.
fn through(person: &str, comes: group::door::Comes, group: &str) -> super::house::Sender {
    super::house::Sender {
        person: keyed(&format!("{person}-key")),
        comes,
        through: Some(group.into()),
        using: [(group.into(), 1)].into(),
    }
}

/// On Ana's lend through the group its door and turns bind, a shrink only on her yes; how many at once by the door's
/// count of the group's own people.
#[test]
fn a_groups_door_and_turns_bind_and_a_shrink_binds_only_on_the_lenders_yes() {
    // Planted: the lender's yes ignored; a shrink bound without it; the group's count said as 0.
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
    // Each: its name, the record, how Cy comes, how many of g use it with Cy, and whether it permits and says a part
    // unbound.
    let cases = [
        (
            "at once by Bo, Cy's yes: not Ana's",
            history("bo", at_once(1), &[]),
            member,
            1,
            (true, true),
        ),
        (
            "at once, Ana says no",
            history("bo", at_once(1), &[("ana", false)]),
            member,
            1,
            (true, true),
        ),
        (
            "at once, Ana says yes, Cy alone",
            history("bo", at_once(1), &[("ana", true)]),
            member,
            1,
            (true, false),
        ),
        (
            "at once, Ana says yes, Bo using it too",
            history("bo", at_once(1), &[("ana", true)]),
            member,
            2,
            (false, false),
        ),
        (
            "at once put by Ana, Cy alone",
            history("ana", at_once(1), &[]),
            member,
            1,
            (true, false),
        ),
        (
            "at once put by Ana, Bo using it too",
            history("ana", at_once(1), &[]),
            member,
            2,
            (false, false),
        ),
        (
            "at once for a guest: the door, Cy alone",
            history("bo", at_once(1), &[]),
            guest,
            1,
            (true, false),
        ),
        (
            "at once for a guest: the door, Bo using it too",
            history("bo", at_once(1), &[]),
            guest,
            2,
            (false, false),
        ),
        (
            "no guests, a guest",
            history("bo", no_guests.clone(), &[]),
            guest,
            1,
            (false, false),
        ),
        (
            "no guests, a member: bound, not theirs",
            history("bo", no_guests, &[]),
            member,
            1,
            (true, false),
        ),
        (
            "only Bo, Cy asks",
            history("bo", only_bo.clone(), &[]),
            member,
            1,
            (true, true),
        ),
        (
            "only Bo, Ana's yes",
            history("bo", only_bo, &[("ana", true)]),
            member,
            1,
            (false, false),
        ),
    ];
    let mut unlike = Vec::new();
    for (name, record, comes, using, (permit, unbound)) in cases {
        let governed = lent("films", ("use", None), &[]);
        let records = [("g".to_string(), record)].into();
        let sender = super::house::Sender {
            using: [("g".into(), using)].into(),
            ..through("cy", comes, "g")
        };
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
        // Full is said as full, never as a rule this computer can't read.
        let words = super::house::said("g", &decided.kept.answers["g"]).unwrap_or_default();
        if using == 2 && !words.contains("use it at once, and that many are") {
            unlike.push(format!("{name}: said {words:?}"));
        }
    }
    assert!(
        unlike.is_empty(),
        "{} unlike:\n{}",
        unlike.len(),
        unlike.join("\n")
    );
}

/// A members-only or at-once setting without the lender's yes: listed with why, and let through; with her yes it binds, unlisted.
#[test]
fn a_setting_the_lender_hasnt_agreed_is_listed_with_why_and_not_enforced() {
    // Planted: the list left empty.
    use group::door::Comes;
    let (ana, bo) = (keyed("ana-key"), keyed("bo-key"));
    let films = || group::Limit {
        thing: Some(group::ThingId("films".into())),
        ..Default::default()
    };
    let only_bo = group::Limit {
        members: Some([bo.clone()].into()),
        ..films()
    };
    let at_once = group::Limit {
        at_once: std::num::NonZeroU16::new(1),
        ..films()
    };
    let people = [(bo, "bo".to_string())].into();
    let listed = [
        serde_json::json!({ "group": "g", "part": "members", "why": "not_given", "at_once": null, "members": ["bo"] }),
        serde_json::json!({ "group": "g", "part": "at_once", "why": "not_given", "at_once": 1, "members": [] }),
    ];
    let governed = lent("films", ("use", None), &[]);
    let mut unlike = Vec::new();
    for (limit, listed) in [only_bo, at_once].into_iter().zip(listed) {
        for agreed in [false, true] {
            let mut rules = Rules::new();
            let id = rules.limit("bo", limit.clone());
            rules.yes("cy", &id);
            if agreed {
                rules.yes("ana", &id);
            }
            let record = rules.record("g");
            let said =
                super::house::unbound(&ana, &governed, ("g", record.clone()), &people, 9_000);
            // Cy asks through g while one more of its people uses it: past at most 1 at once, and not Bo.
            let sender = super::house::Sender {
                using: [("g".into(), 2)].into(),
                ..through("cy", Comes::Member, "g")
            };
            let records = [("g".to_string(), record)].into();
            let asked = (&governed.commands[0], None);
            let decided =
                super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap();
            let permitted = decided.kept.decision.decision == eudoxia::Decision::Permitted;
            let want = match agreed {
                false => (vec![listed.clone()], true),
                true => (Vec::new(), false),
            };
            if (said.clone().unwrap(), permitted) != want {
                unlike.push(format!(
                    "{listed} agreed {agreed}: said {said:?}, permitted {permitted}"
                ));
            }
        }
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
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

/// P's step controller's one command: a registered work step, by number, its only key.
fn steps() -> Governed {
    serde_json::from_value(serde_json::json!({ "v": 1, "resource": "printer", "requires": ["g"],
        "commands": [{ "verb": "run_step", "key": { "name": "step", "unit": "step", "min": 1, "max": 1000000,
        "step": 1, "may_lower": false } }] }))
    .unwrap()
}

/// The group's approval of Cy's `run_step` of exactly `step`, adopted; its id as the door names it, from Ana's key.
fn approve_step(rules: &mut Rules, step: i64) -> String {
    approve_step_via(rules, step, "bo")
}

/// [`approve_step`], Bo's yes written on `via`'s computer.
fn approve_step_via(rules: &mut Rules, step: i64, via: &str) -> String {
    use group::{Command, Key};
    let approval = Command {
        key: Some(Key {
            min: step,
            max: step,
            name: "step".into(),
            unit: "step".into(),
        }),
        lender: keyed("ana-key"),
        names: Vec::new(),
        people: [keyed("cy-key")].into(),
        resource: "printer".into(),
        v: 1,
        verb: "run_step".into(),
    };
    let (assert, at) = (
        serde_json::json!({ "op": "assert", "text": approval.text() }),
        rules.at,
    );
    let id = rules.act("ana", assert.clone());
    rules.act(
        "ana",
        serde_json::json!({ "op": "scoped", "commitment": id, "scope": "house.commands" }),
    );
    match via {
        "bo" => drop(rules.yes("bo", &id)),
        _ => rules.act_for(
            (via, "bo"),
            serde_json::json!({ "op": "position", "about": id, "pull": "toward", "because": "" }),
        ),
    }
    let kind: canon_core::ActKind = serde_json::from_value(assert).unwrap();
    let actor = format!("human:{}", keyed("ana-key"));
    canon_core::Act::new(kind, at, actor).id.to_string()
}

/// A group's warrant of these approvals alone, no seat.
fn on(by: &[&String]) -> super::house::Warrant {
    let by = by.iter().map(|id| (*id).clone()).collect();
    super::house::Warrant {
        by,
        seats: Vec::new(),
    }
}

/// `id` withdrawn by the group: Ana's retraction, Bo's yes.
fn withdraw(rules: &mut Rules, id: &str) {
    let out = rules.act(
        "ana",
        serde_json::json!({ "op": "retract", "target": id, "rationale": "cancelled" }),
    );
    rules.yes("bo", &out);
}

/// Only J's 17 approved: 17 let in on it, 18 never; a second approval of 17 never stands in for it. Planted: any yes kept.
#[test]
fn a_step_is_let_in_only_on_its_own_approval_and_held_to_it() {
    use group::door::Comes;
    let (ana, governed) = (keyed("ana-key"), steps());
    let mut rules = Rules::new();
    let room = serde_json::json!({ "op": "ratification", "text": "Most of us, for commands.",
        "rule": { "rule": "majority" }, "scope": "house.commands" });
    let room = rules.act("ana", room);
    rules.yes("bo", &room);
    let ask = |rules: &Rules, step| {
        let records = [("g".to_string(), rules.record("g"))].into();
        let sender = through("cy", Comes::Member, "g");
        let asked = (&governed.commands[0], Some(step));
        super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap()
    };
    let permitted =
        |d: &group::replay::Decided| d.kept.decision.decision == eudoxia::Decision::Permitted;
    for body in [
        r#"{}"#,
        r#"{"step":17,"celsius":240}"#,
        r#"{"celsius":240}"#,
    ] {
        let refused = command(&governed, "/ops/v1/run_step", body.as_bytes()).is_err();
        assert!(refused, "no step, or not alone: {body}");
    }
    let j = approve_step(&mut rules, 17);
    let admitted = ask(&rules, 17);
    assert!(
        permitted(&admitted),
        "J's step: {:?}",
        admitted.kept.answers
    );
    let pins = super::house::pinned(&admitted);
    assert_eq!(
        pins,
        [("g".to_string(), on(&[&j]))].into(),
        "let in on J's approval"
    );
    assert!(super::house::unheld(&pins, &admitted).is_empty());
    let k = ask(&rules, 18);
    assert!(!permitted(&k), "K's step, never approved");
    let none = Some("g hasn’t approved this for you yet".to_string());
    assert_eq!(super::house::said("g", &k.kept.answers["g"]), none);

    // Another approval of 17, then J's withdrawn: 17 is let in now, but not on the approval it was admitted on.
    let again = approve_step(&mut rules, 17);
    withdraw(&mut rules, &j);
    let later = ask(&rules, 17);
    assert!(
        permitted(&later),
        "on the second approval: {:?}",
        later.kept.answers
    );
    assert_eq!(
        super::house::pinned(&later),
        [("g".to_string(), on(&[&again]))].into()
    );
    assert_eq!(
        super::house::unheld(&pins, &later),
        vec!["g"],
        "J's own approval no longer stands"
    );

    // K approved, 17's approvals withdrawn: K's never lets 17 in; 18 is in on K's own.
    let k = approve_step(&mut rules, 18);
    withdraw(&mut rules, &again);
    assert!(!permitted(&ask(&rules, 17)), "K's approval is not J's");
    let on_k = ask(&rules, 18);
    assert!(permitted(&on_k));
    assert_eq!(
        super::house::pinned(&on_k),
        [("g".to_string(), on(&[&k]))].into()
    );
}

/// 17 approved twice: held to both, as its yes cites them, never one the door picks; either withdrawn, it isn't
/// held. Planted: the least alone.
#[test]
fn a_step_let_in_on_two_approvals_is_held_to_each_its_yes_cites() {
    let (ana, governed) = (keyed("ana-key"), steps());
    let mut rules = Rules::new();
    let room = serde_json::json!({ "op": "ratification", "text": "Most of us, for commands.",
        "rule": { "rule": "majority" }, "scope": "house.commands" });
    let room = rules.act("ana", room);
    rules.yes("bo", &room);
    let ask = |rules: &Rules| {
        let records = [("g".to_string(), rules.record("g"))].into();
        let sender = through("cy", group::door::Comes::Member, "g");
        let asked = (&governed.commands[0], Some(17));
        super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap()
    };
    let (j, again) = (approve_step(&mut rules, 17), approve_step(&mut rules, 17));
    let admitted = ask(&rules);
    let Some(group::door::Answer::Yes { by, .. }) = admitted.kept.answers.get("g") else {
        panic!("let in: {:?}", admitted.kept.answers);
    };
    let mut both = vec![j.clone(), again.clone()];
    both.sort();
    assert_eq!(*by, both, "its yes cites both approvals");
    let pins = super::house::pinned(&admitted);
    assert_eq!(
        pins,
        [("g".to_string(), on(&both.iter().collect::<Vec<_>>()))].into(),
        "held to each it cites"
    );
    assert!(super::house::unheld(&pins, &admitted).is_empty());
    // Whichever of the two is withdrawn, the other still lets 17 in, but not on all it was admitted on.
    for (out, stays) in [(&j, &again), (&again, &j)] {
        let mut rules = Rules {
            entries: rules.entries.clone(),
            at: rules.at,
        };
        withdraw(&mut rules, out);
        let later = ask(&rules);
        assert_eq!(
            super::house::pinned(&later),
            [("g".to_string(), on(&[stays]))].into()
        );
        assert_eq!(
            super::house::unheld(&pins, &later),
            vec!["g"],
            "{out} withdrawn"
        );
    }
}

/// Cy's seat in `job`, put by Ana and agreed by Bo: its id as the door names it, and as the record's answers do.
fn seat(rules: &mut Rules, job: &str) -> (String, String) {
    let seat = group::Seat {
        job: job.into(),
        member: keyed("cy-key"),
    };
    let text = group::Setting {
        scope: None,
        value: group::Value::Seat(seat),
    }
    .text();
    let assert = serde_json::json!({ "op": "assert", "text": text });
    let at = rules.at;
    let id = rules.act("ana", assert.clone());
    rules.yes("bo", &id);
    let kind: canon_core::ActKind = serde_json::from_value(assert).unwrap();
    let named = canon_core::Act::new(kind, at, format!("human:{}", keyed("ana-key"))).id;
    (named.to_string(), id)
}

/// 17 in on g's approval and Cy's crew seat: that seat replaced in the same job or removed, the old request isn't held.
/// Planted: seats not held to.
#[test]
fn a_step_is_held_to_the_seat_it_was_let_in_on() {
    let ana = keyed("ana-key");
    let governed: Governed = serde_json::from_value(serde_json::json!({ "v": 1, "resource": "printer",
        "requires": ["g", "crew"], "commands": [{ "verb": "run_step", "key": { "name": "step", "unit": "step",
        "min": 1, "max": 1000000, "step": 1, "may_lower": false } }] }))
    .unwrap();
    let mut g = Rules::new();
    let room = serde_json::json!({ "op": "ratification", "text": "Most of us, for commands.",
        "rule": { "rule": "majority" }, "scope": "house.commands" });
    let room = g.act("ana", room);
    g.yes("bo", &room);
    approve_step(&mut g, 17);
    // Crew's one job: who may run a step on the printer, held by one seat, from when crew agrees it.
    let mut crew = Rules::new();
    let job = group::Job {
        thing: Some(group::ThingId("printer".into())),
        name: "operators".into(),
        may: ["run_step".to_string()].into(),
        starts: group::Starts::OnDecision,
        takes: group::Takes::Held,
    };
    let text = group::Setting {
        scope: None,
        value: group::Value::Job(job),
    }
    .text();
    let assert = serde_json::json!({ "op": "assert", "text": text });
    let at = crew.at;
    let id = crew.act("ana", assert.clone());
    crew.yes("bo", &id);
    let kind: canon_core::ActKind = serde_json::from_value(assert).unwrap();
    let job = canon_core::Act::new(kind, at, format!("human:{ana}"))
        .id
        .to_string();
    let (first, first_id) = seat(&mut crew, &job);
    let ask = |crew: &Rules| {
        let records = [
            ("g".to_string(), g.record("g")),
            ("crew".to_string(), crew.record("crew")),
        ]
        .into();
        let sender = through("cy", group::door::Comes::Member, "g");
        let asked = (&governed.commands[0], Some(17));
        super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap()
    };
    let permitted =
        |d: &group::replay::Decided| d.kept.decision.decision == eudoxia::Decision::Permitted;
    let admitted = ask(&crew);
    assert!(permitted(&admitted), "{:?}", admitted.kept.answers);
    let Some(group::door::Answer::Yes { seats, .. }) = admitted.kept.answers.get("crew") else {
        panic!("crew lets it in: {:?}", admitted.kept.answers);
    };
    assert_eq!(
        seats.iter().map(|s| &s.seat).collect::<Vec<_>>(),
        vec![&first],
        "on Cy's seat"
    );
    let pins = super::house::pinned(&admitted);
    assert!(super::house::unheld(&pins, &admitted).is_empty());

    // Crew takes Cy's seat back and seats Cy again in the same job: 17 is let in, on the new seat, never the old.
    let mut replaced = Rules {
        entries: crew.entries.clone(),
        at: crew.at,
    };
    withdraw(&mut replaced, &first_id);
    let (second, _) = seat(&mut replaced, &job);
    let later = ask(&replaced);
    assert!(
        permitted(&later),
        "on the new seat: {:?}",
        later.kept.answers
    );
    let Some(group::door::Answer::Yes { seats, .. }) = later.kept.answers.get("crew") else {
        panic!("crew lets it in: {:?}", later.kept.answers);
    };
    assert_eq!(
        seats.iter().map(|s| &s.seat).collect::<Vec<_>>(),
        vec![&second]
    );
    assert_eq!(
        super::house::unheld(&pins, &later),
        vec!["crew"],
        "the old seat no longer stands"
    );

    // Only Cy's seat taken back: nothing lets it in at crew.
    let mut removed = Rules {
        entries: crew.entries.clone(),
        at: crew.at,
    };
    withdraw(&mut removed, &first_id);
    let gone = ask(&removed);
    assert!(!permitted(&gone), "no seat: {:?}", gone.kept.answers);
    assert_eq!(super::house::unheld(&pins, &gone), vec!["crew"]);
}

/// Bo’s yes to J written on Cy’s computer: refused, naming it and that Bo clears it up; then J lets 17 in.
/// Planted: the refusal without its entry.
#[test]
fn a_record_that_reads_two_ways_says_what_and_whose_word_clears_it_up() {
    let (ana, governed) = (keyed("ana-key"), steps());
    let mut rules = Rules::new();
    let room = serde_json::json!({ "op": "ratification", "text": "Most of us, for commands.",
        "rule": { "rule": "majority" }, "scope": "house.commands" });
    let room = rules.act("ana", room);
    rules.yes("bo", &room);
    let ask = |rules: &Rules| {
        let records = [("g".to_string(), rules.record("g"))].into();
        let sender = through("cy", group::door::Comes::Member, "g");
        let asked = (&governed.commands[0], Some(17));
        let decided =
            super::house::decide(&ana, (&governed, asked), &sender, &records, 9_000).unwrap();
        let no = super::house::refusal(&decided, &records, 9_000);
        (decided, no)
    };
    let j = approve_step_via(&mut rules, 17, "cy");
    let yes = rules.entries.len() - 1;
    let (unsure, no) = ask(&rules);
    let said = format!(
        "g can’t be asked right now: its record reads two ways, and they differ here: entry e{yes} was written by \
         cy for bo, so it may or may not be bo’s; bo clears it up by answering again from their own computer"
    );
    assert_eq!(no, Some(said), "{:?}", unsure.kept.answers);
    // The same approval put forward again waits while the first is open in a reading, so it clears up nothing.
    let mut again = Rules {
        entries: rules.entries.clone(),
        at: rules.at,
    };
    approve_step(&mut again, 17);
    assert_eq!(ask(&again).1, no, "a fresh approval of the same words");
    let about = rules.entries[yes]["payload"]["act"]["about"].clone();
    rules.yes("bo", about.as_str().unwrap());
    let (admitted, no) = ask(&rules);
    assert_eq!(no, None, "{:?}", admitted.kept.answers);
    assert_eq!(
        super::house::pinned(&admitted),
        [("g".to_string(), on(&[&j]))].into(),
        "let in on J"
    );
}

/// A record is judged at its newest time up to AHEAD_SECS past the clock, else the clock. Planted: the clock alone
/// (house.rs `held_at`).
#[test]
fn a_record_is_judged_at_the_newest_time_it_holds_within_reach() {
    let mut rules = Rules::new();
    let at = |rules: &Rules, now| super::house::held_at([&rules.record("g")], now);
    assert_eq!(at(&rules, 5_000), 5_000, "every line before the clock");
    assert_eq!(at(&rules, 1_001), 1_002, "a line past the clock, counted");
    rules.at = 1_002 + octavia::group::AHEAD_SECS + 1;
    rules.yes("bo", "can-0");
    assert_eq!(at(&rules, 1_002), 1_002, "a line past reach, not followed");
}
