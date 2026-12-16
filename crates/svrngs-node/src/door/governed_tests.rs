// SPDX-License-Identifier: AGPL-3.0-or-later
//! A governed request read exactly, its candidate when over the range, and what a device took up this session.
use super::*;
use crate::lend::governed::Governed;

fn declared() -> Governed {
    let g = serde_json::json!({ "v": 1, "ops": [{ "verb": "feature",
        "key": { "name": "days", "unit": "days", "min": 1, "max": 3, "step": 1, "may_lower": false } },
        { "verb": "list" }, { "verb": "heat",
        "key": { "name": "celsius", "unit": "celsius", "min": 100, "max": 260, "step": 20, "may_lower": true } }] });
    serde_json::from_value(g).unwrap()
}

fn json() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h
}

fn asked(
    method: Method,
    path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
    body: &str,
) -> Result<Checked, Unread> {
    let g = declared();
    exact(
        |v| g.op(v).cloned(),
        (&method, path, query, headers),
        body.as_bytes(),
    )
}

fn post(path: &str, body: &str) -> Result<Checked, Unread> {
    asked(Method::POST, path, None, &json(), body)
}

/// The one exact spelling is read and rebuilt; each refusal APP_CONTRACT lists is its own. Planted: a map's last of two
/// keys read.
#[test]
fn only_the_declared_request_is_read_and_every_other_spelling_is_refused() {
    let read = post("/ops/v1/feature", r#"{"days":2}"#).unwrap();
    assert_eq!(read.sent(), r#"POST /ops/v1/feature {"days":2}"#);
    assert_eq!(post("/ops/v1/list", "{}").unwrap().body(), "{}");
    let mut upgrade = json();
    upgrade.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
    upgrade.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    let mut gzip = json();
    gzip.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    let cases = [
        (
            post("/ops/v1/unfeature", r#"{"days":2}"#),
            Unread::Undeclared,
        ),
        (post("/ops/v1/Feature", r#"{"days":2}"#), Unread::Undeclared),
        (post("/ops/v2/feature", r#"{"days":2}"#), Unread::Undeclared),
        (
            post("/ops/v1/feature/", r#"{"days":2}"#),
            Unread::Undeclared,
        ),
        (
            asked(
                Method::PUT,
                "/ops/v1/feature",
                None,
                &json(),
                r#"{"days":2}"#,
            ),
            Unread::NotPost,
        ),
        (
            asked(
                Method::POST,
                "/ops/v1/feature",
                Some("days=3"),
                &json(),
                r#"{"days":2}"#,
            ),
            Unread::Query,
        ),
        (
            asked(
                Method::POST,
                "/ops/v1/feature",
                Some(""),
                &json(),
                r#"{"days":2}"#,
            ),
            Unread::Query,
        ),
        (
            asked(
                Method::POST,
                "/ops/v1/feature",
                None,
                &upgrade,
                r#"{"days":2}"#,
            ),
            Unread::Upgrade,
        ),
        (
            asked(
                Method::POST,
                "/ops/v1/feature",
                None,
                &gzip,
                r#"{"days":2}"#,
            ),
            Unread::Encoding,
        ),
        (
            asked(
                Method::POST,
                "/ops/v1/feature",
                None,
                &HeaderMap::new(),
                r#"{"days":2}"#,
            ),
            Unread::Encoding,
        ),
        (post("/ops/v1/feature", "[2]"), Unread::NotAnObject),
        (post("/ops/v1/feature", "days=2"), Unread::NotAnObject),
        (post("/ops/v1/feature", "{}"), Unread::Keys),
        (post("/ops/v1/feature", r#"{"day":2}"#), Unread::Keys),
        (
            post("/ops/v1/feature", r#"{"days":1,"days":2}"#),
            Unread::Keys,
        ),
        (
            post("/ops/v1/feature", r#"{"days":2,"role":"curator"}"#),
            Unread::Keys,
        ),
        (post("/ops/v1/list", r#"{"days":2}"#), Unread::Keys),
        (post("/ops/v1/feature", r#"{"days":2.0}"#), Unread::NotWhole),
        (post("/ops/v1/feature", r#"{"days":"2"}"#), Unread::NotWhole),
        (
            post("/ops/v1/feature", r#"{"days":null}"#),
            Unread::NotWhole,
        ),
        (
            post("/ops/v1/feature", r#"{"days":1e400}"#),
            Unread::NotAnObject,
        ),
        (
            post("/ops/v1/feature", r#"{"days":99999999999999999999}"#),
            Unread::NotWhole,
        ),
        (post("/ops/v1/feature", r#"{"days":0}"#), Unread::Below),
        (post("/ops/v1/heat", r#"{"celsius":250}"#), Unread::OffStep),
    ];
    for (n, (read, why)) in cases.into_iter().enumerate() {
        assert_eq!(read, Err(why), "case {n}");
    }
}

/// The value offered is the highest step at or under decide's most: 270 → 260; none under the range. Planted: off its step.
#[test]
fn the_value_offered_is_the_highest_declared_step_at_or_under_the_most_permitted() {
    let heat = post("/ops/v1/heat", r#"{"celsius":300}"#).unwrap();
    assert_eq!(heat.fitted(270), Some(260));
    assert_eq!(heat.fitted(260), Some(260));
    assert_eq!(heat.fitted(99), None, "under the range, nothing is offered");
    let feature = post("/ops/v1/feature", r#"{"days":4}"#).unwrap();
    assert_eq!(feature.fitted(3), Some(3));
    assert_eq!(post("/ops/v1/list", "{}").unwrap().fitted(3), None);
}

/// The role a change names is read as written or refused, never trimmed into another. Planted: an empty name read as one.
#[test]
fn the_role_a_change_names_is_read_exactly_or_refused() {
    let named = |v: &[u8]| {
        let mut h = HeaderMap::new();
        h.insert(
            super::super::ROLE_HEADER,
            HeaderValue::from_bytes(v).unwrap(),
        );
        role_named(&h).map_err(|r| r.status())
    };
    assert_eq!(role_named(&HeaderMap::new()).unwrap(), None, "none named");
    assert_eq!(named(b"curator").unwrap(), Some("curator".into()));
    let long = "c".repeat(ROLE_MOST + 1);
    for bad in [
        &b""[..],
        b" curator",
        b"curator ",
        long.as_bytes(),
        "conservat\u{e9}e".as_bytes(),
    ] {
        assert_eq!(
            named(bad),
            Err(axum::http::StatusCode::BAD_REQUEST),
            "{bad:?}"
        );
    }
}

/// A ceiling's refusal names its most only when the group gave one; without it, it is worded as the group's shut.
/// Planted: the most filled in as empty.
#[test]
fn a_ceiling_refused_without_its_most_is_worded_as_any_refusal() {
    let heat = post("/ops/v1/heat", r#"{"celsius":300}"#).unwrap();
    let said = refused_words((Reason::OverGroup, None, None), ("films", &heat), None);
    assert!(said.ends_with("Nothing was sent."), "{said}");
    assert!(!said.contains("at most"), "{said}");
    let said = refused_words(
        (Reason::OverGroup, Some(260), None),
        ("films", &heat),
        Some(260),
    );
    assert!(said.contains("at most 260 celsius of films"), "{said}");
}
