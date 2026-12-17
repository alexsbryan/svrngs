// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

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
