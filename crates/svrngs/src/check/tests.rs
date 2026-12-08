// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use axum::http::header;
use axum::response::IntoResponse;
use serde_json::{json, Value};

/// A description with the guide's minimum: OpenAPI 3.1, one GET answering a counted object, one POST.
fn described() -> Value {
    let count = json!({"type": "object", "required": ["count"], "properties": {"count": {"type": "integer"}}});
    json!({
        "openapi": "3.1.0",
        "info": {"title": "Counter", "summary": "Counts, and says how many.", "version": "1"},
        "paths": {
            "/count": {"get": {"operationId": "count", "summary": "How many.",
                "responses": {"200": {"description": "The count.", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Count"}}}}}}},
            "/add": {"post": {"operationId": "add", "summary": "Add one.", "responses": {"204": {"description": "Added."}}}}
        },
        "components": {"schemas": {"Count": count}}
    })
}

/// A service on a free port of this computer: `/` with `link`, the description at `/openapi.json`, and `/count`
/// answering `count`.
async fn serve(link: &'static str, description: Value, count: Value) -> NonZeroU16 {
    let app = axum::Router::new()
        .route(
            "/",
            axum::routing::get(move || async move {
                ([(header::LINK, link)], "a counter").into_response()
            }),
        )
        .route(
            "/openapi.json",
            axum::routing::get(move || async move { axum::Json(description).into_response() }),
        )
        .route(
            "/count",
            axum::routing::get(move || async move { axum::Json(count).into_response() }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await });
    NonZeroU16::new(port).unwrap()
}

fn verdicts(report: &Report, line: Line) -> Vec<Verdict> {
    report
        .lines
        .iter()
        .filter(|(_, l, _)| *l == line)
        .map(|(v, ..)| *v)
        .collect()
}

const LINKED: &str = r#"</openapi.json>; rel="service-desc", </count>; rel="status""#;

/// A service as the guide asks passes, its description asked once.
#[tokio::test]
async fn a_service_as_the_guide_asks_passes() {
    let report = check(serve(LINKED, described(), json!({"count": 3})).await).await;
    assert_eq!(report.verdict(), Verdict::Passed, "{report}");
    assert_eq!(
        verdicts(&report, Line::Other(Rel::ServiceDesc)),
        [Verdict::Passed],
        "{report}"
    );
}

/// Plant: a link to another host fails "linked"; the description it links is never asked.
#[tokio::test]
async fn a_link_off_the_service_fails_linked() {
    let link = r#"<https://elsewhere.example/openapi.json>; rel="service-desc""#;
    let report = check(serve(link, described(), json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Linked),
        [Verdict::Failed],
        "{report}"
    );
    assert!(
        verdicts(&report, Line::Other(Rel::ServiceDesc)).is_empty(),
        "{report}"
    );
}

/// Plant: no link, but a description where frameworks serve one: "linked" fails with the header to add.
#[tokio::test]
async fn a_description_not_linked_is_found_and_the_header_said() {
    let report = check(serve("", described(), json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Linked),
        [Verdict::Failed],
        "{report}"
    );
    assert!(
        report
            .to_string()
            .contains(r#"add `Link: </openapi.json>; rel="service-desc"`"#),
        "{report}"
    );
}

/// Plant: a description link answering 404 fails its line, with the fix.
#[tokio::test]
async fn a_description_link_answering_404_fails() {
    let link = r#"</missing.json>; rel="service-desc""#;
    let report = check(serve(link, described(), json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Other(Rel::ServiceDesc)),
        [Verdict::Failed],
        "{report}"
    );
    assert_eq!(report.verdict().exit_code(), 1);
}

/// Plant: `Report::shown` doing nothing. A service linking nothing passes "linked" by its code shown, with advice.
#[tokio::test]
async fn code_shown_links_a_service_that_links_nothing() {
    let bare = check(serve("", json!(null), json!({"count": 3})).await).await;
    assert_eq!(verdicts(&bare, Line::Linked), [Verdict::NeverRan], "{bare}");
    assert_eq!(bare.verdict(), Verdict::NeverRan, "{bare}");
    let mut shown = bare;
    shown.shown("plotter's code is shown to House");
    assert_eq!(verdicts(&shown, Line::Linked), [Verdict::Passed], "{shown}");
    assert_eq!(shown.verdict(), Verdict::Passed, "{shown}");
    let said = shown.to_string();
    assert!(said.contains("plotter's code is shown to House, so programs that read code learn how it is used from there"), "{said}");
    assert!(
        said.contains(
            "advice: a description made from the code helps programs that don't read code"
        ),
        "{said}"
    );
    let mut both = check(serve(LINKED, described(), json!({"count": 3})).await).await;
    both.shown("plotter's code is shown to House");
    assert_eq!(
        verdicts(&both, Line::Linked),
        [Verdict::Passed; 2],
        "{both}"
    );
    assert!(
        both.to_string()
            .contains("plotter's code is shown to House, beside what it links"),
        "{both}"
    );
}

/// `svrngs share`'s line on a lend's links: what was read, nothing read, or advice; never a refusal.
#[test]
fn share_says_the_links_it_read_in_a_line() {
    let port = NonZeroU16::new(8080).unwrap();
    let links = |by, paths: &[(Rel, &str)]| Links {
        as_of: 1,
        by,
        paths: paths
            .iter()
            .map(|(r, p)| (*r, LendPath::own(p).unwrap()))
            .collect(),
    };
    let said = summary(
        Some(&links(By::Service, &[(Rel::ServiceDesc, "/openapi.json")])),
        port,
    );
    assert!(
        said.starts_with("It links service-desc /openapi.json"),
        "{said}"
    );
    assert!(summary(Some(&links(By::Service, &[])), port).starts_with("It links no description"));
    assert!(summary(None, port).contains("`svrngs check 8080`"));
}
