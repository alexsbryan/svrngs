// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

fn port() -> NonZeroU16 {
    NonZeroU16::new(8080).unwrap()
}

fn root() -> LendPath {
    LendPath::own("/").unwrap()
}

fn kept(found: &Found) -> Vec<(&str, &str)> {
    found
        .kept
        .iter()
        .map(|(r, p)| (r.as_str(), p.as_str()))
        .collect()
}

/// RFC 8631's example header, several links in one value, a quoted `rel` naming two: each relation's first link kept as
/// a path on the lend.
#[test]
fn a_link_header_s_links_are_kept_as_paths_on_the_lend() {
    let header = r#"</api/openapi.json>; rel="service-desc"; type="application/openapi+json", </docs>; rel=service-doc,</health>;rel="status service-desc""#;
    let found = found([header], None, &root(), port());
    assert_eq!(
        kept(&found),
        [
            ("service-desc", "/api/openapi.json"),
            ("service-doc", "/docs"),
            ("status", "/health")
        ]
    );
    assert!(found.dropped.is_empty(), "{:?}", found.dropped);
}

/// Plants: a link to another host, another port, by `//`, or with `anchor` is dropped with why; one to its own address
/// is its path.
#[test]
fn a_link_off_the_service_or_anchored_is_dropped_and_said() {
    let heads = [
        "<https://elsewhere.example/openapi.json>; rel=service-desc",
        "<http://127.0.0.1:9999/openapi.json>; rel=service-desc",
        "<//elsewhere.example/docs>; rel=service-doc",
        r#"</other/openapi.json>; rel="service-desc"; anchor="http://elsewhere.example/""#,
        "<http://localhost:8080/health>; rel=status",
    ];
    let found = found(heads, None, &root(), port());
    assert_eq!(kept(&found), [("status", "/health")]);
    let dropped: Vec<_> = found
        .dropped
        .iter()
        .map(|d| (d.rel, d.target.as_str()))
        .collect();
    assert_eq!(
        dropped,
        [
            (Rel::ServiceDesc, "https://elsewhere.example/openapi.json"),
            (Rel::ServiceDesc, "http://127.0.0.1:9999/openapi.json"),
            (Rel::ServiceDoc, "//elsewhere.example/docs"),
            (Rel::ServiceDesc, "/other/openapi.json"),
        ]
    );
    assert!(
        found.dropped[3].why.contains("anchor"),
        "{:?}",
        found.dropped[3]
    );
}

/// A static site's page links in `<link>`s; a relative one is read against where the page was found, after a redirect.
#[test]
fn a_page_s_link_tags_count_relative_to_where_it_was_found() {
    let page = r#"<!doctype html><head><LINK rel="service-desc" href="openapi.json"><link href='/health' rel=status></head>"#;
    let at = LendPath::own("/web/index.html").unwrap();
    let found = found([], Some(page), &at, port());
    assert_eq!(
        kept(&found),
        [("service-desc", "/web/openapi.json"), ("status", "/health")]
    );
}

/// A header's link wins over the page's for the same relation; a relation svrngs doesn't read is passed over.
#[test]
fn the_header_comes_first_and_other_relations_are_passed_over() {
    let page =
        r#"<link rel="service-desc" href="/page.json"><link rel="stylesheet" href="/look.css">"#;
    let found = found(
        ["</head.json>; rel=service-desc"],
        Some(page),
        &root(),
        port(),
    );
    assert_eq!(kept(&found), [("service-desc", "/head.json")]);
}

/// Plant: another computer's link to another host, and one of a relation unknown here, are dropped; unreadable links
/// are none.
#[test]
fn links_sent_by_another_computer_are_read_again_path_by_path() {
    #[derive(Deserialize)]
    struct Row {
        #[serde(default, deserialize_with = "lenient")]
        links: Option<Links>,
    }
    let sent = r#"{"links": {"as_of": 1765100000, "by": "service", "service-desc": "/openapi.json",
        "status": "//elsewhere.example/health", "terms-of-service": "/tos"}}"#;
    let row: Row = serde_json::from_str(sent).unwrap();
    let links = row.links.unwrap();
    assert_eq!((links.as_of, links.by), (1765100000, By::Service));
    let paths: Vec<_> = links.paths.iter().map(|(r, p)| (*r, p.as_str())).collect();
    assert_eq!(paths, [(Rel::ServiceDesc, "/openapi.json")]);
    let shown = serde_json::to_value(&links).unwrap();
    assert_eq!(
        shown,
        serde_json::json!({"as_of": 1765100000, "by": "service", "service-desc": "/openapi.json"})
    );
    for odd in [
        r#"{"links": {"by": "service"}}"#,
        r#"{"links": {"as_of": 1, "by": "a newer word"}}"#,
        r#"{"links": 3}"#,
        "{}",
    ] {
        let row: Row = serde_json::from_str(odd).unwrap();
        assert_eq!(row.links, None, "{odd}");
    }
}

/// The shipped advice for a kind that describes itself, none for one without; never a path its file keeps back.
#[test]
fn shipped_advice_is_read_by_kind_and_never_a_kept_path() {
    let of = |kind: &str| {
        let kind = Program::parse(kind).unwrap();
        let advised = shipped(&kind);
        let kept = crate::share::kept_of(&kind, "");
        assert!(
            advised
                .values()
                .all(|p| !kept.iter().any(|k| k.covers(p.as_str()))),
            "{kind}"
        );
        advised
            .into_iter()
            .map(|(r, p)| (r, p.as_str().to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        of("jellyfin")[0],
        (Rel::ServiceDesc, "/api-docs/openapi.json".to_string())
    );
    assert_eq!(of("kokoro"), []);
}
