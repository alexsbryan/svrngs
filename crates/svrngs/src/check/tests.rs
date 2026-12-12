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

/// A description naming a header that's going is warned of, with how to move off it, and still passes.
#[tokio::test]
async fn a_description_naming_what_is_going_is_warned_of() {
    let mut desc = described();
    desc["paths"]["/count"]["get"]["parameters"] =
        json!([{"name": "x-svrngs-stand-in", "in": "header", "schema": {"type": "string"}}]);
    let report = check(serve(LINKED, desc, json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Going),
        [Verdict::Passed],
        "{report}"
    );
    assert!(
        report
            .to_string()
            .contains("names x-svrngs-stand-in, which is going. Nothing sends it"),
        "{report}"
    );
    assert_eq!(report.verdict(), Verdict::Passed, "{report}");
    let plain = check(serve(LINKED, described(), json!({"count": 3})).await).await;
    assert!(verdicts(&plain, Line::Going).is_empty(), "{plain}");
}

/// A service on a free port answering `/` with `status` and `heads`, and the headers each ask of it came with.
async fn answering(
    status: u16,
    heads: &'static [(&'static str, &'static str)],
) -> (
    NonZeroU16,
    tokio::sync::mpsc::UnboundedReceiver<axum::http::HeaderMap>,
) {
    let (tx, asked) = tokio::sync::mpsc::unbounded_channel();
    let root = move |told: axum::http::HeaderMap| {
        let _ = tx.send(told);
        async move {
            let status = axum::http::StatusCode::from_u16(status).unwrap();
            let mut answer = (status, "a counter").into_response();
            for (name, value) in heads {
                let value = axum::http::HeaderValue::from_static(value);
                answer.headers_mut().insert(*name, value);
            }
            answer
        }
    };
    let app = axum::Router::new().route("/", axum::routing::get(root));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (NonZeroU16::new(port).unwrap(), asked)
}

/// A service is told who asks as a lend's door tells it, for a made-up Ana, and entries it names in a list are read.
#[tokio::test]
async fn a_service_is_told_who_asks_and_entries_in_a_list_are_read() {
    let list = &[(
        "x-svrngs-append",
        r#"[{"group": "house", "op": {"kind": "coming"}}, {"group": "house", "corrects": "a1", "op": null}]"#,
    )];
    let (port, mut asked) = answering(200, list).await;
    let report = check(port).await;
    assert_eq!(
        verdicts(&report, Line::Appends),
        [Verdict::Passed],
        "{report}"
    );
    assert!(
        report
            .to_string()
            .contains("/ names 2 entries svrngs can read"),
        "{report}"
    );
    let told = asked.recv().await.unwrap();
    let said = |name: &str| told.get(name).map(|v| v.to_str().unwrap().to_string());
    let key = "7".repeat(64);
    assert_eq!(said("x-svrngs-person").as_deref(), Some("Ana"));
    assert_eq!(said("x-svrngs-key"), Some(key.clone()));
    assert_eq!(said("x-svrngs-user"), Some(format!("Ana-{}", &key[..16])));
    for name in ["x-svrngs-device", "x-svrngs-label", "x-svrngs-contract"] {
        assert!(
            said(name).is_some_and(|v| !v.is_empty()),
            "{name}: {told:?}"
        );
    }
}

/// Plant: an object in `x-svrngs-append`, not a list, fails its line with the shape to send.
#[tokio::test]
async fn an_object_in_x_svrngs_append_fails_its_line() {
    let object = &[(
        "x-svrngs-append",
        r#"{"group": "house", "op": {"kind": "coming"}}"#,
    )];
    let report = check(answering(200, object).await.0).await;
    assert_eq!(
        verdicts(&report, Line::Appends),
        [Verdict::Failed],
        "{report}"
    );
    assert_eq!(report.verdict().exit_code(), 1, "{report}");
    assert!(report.to_string().contains("send a JSON list"), "{report}");
}

/// `/` answering 503 is not ready, as svrngs reads it: could-not-judge, nothing more asked.
#[tokio::test]
async fn a_503_at_root_is_not_ready() {
    let report = check(answering(503, &[]).await.0).await;
    assert_eq!(
        verdicts(&report, Line::Answers),
        [Verdict::CouldNotJudge],
        "{report}"
    );
    assert_eq!(report.lines.len(), 1, "{report}");
    assert!(report.to_string().contains("not ready"), "{report}");
}
