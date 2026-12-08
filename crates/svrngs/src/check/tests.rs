// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use axum::http::header;
use axum::response::IntoResponse;
use serde_json::json;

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

/// A service as the guide asks passes, its description read with no advice.
#[tokio::test]
async fn a_service_as_the_guide_asks_passes() {
    let report = check(serve(LINKED, described(), json!({"count": 3})).await).await;
    assert_eq!(report.verdict(), Verdict::Passed, "{report}");
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Passed],
        "{report}"
    );
    assert!(!report.to_string().contains("advice"), "{report}");
}

/// Plant: a link to another host fails "linked"; the description it links is never read.
#[tokio::test]
async fn a_link_off_the_service_fails_linked() {
    let link = r#"<https://elsewhere.example/openapi.json>; rel="service-desc""#;
    let report = check(serve(link, described(), json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Linked),
        [Verdict::Failed],
        "{report}"
    );
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::NeverRan],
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

/// Plant: a body with no schema, and an address only the lender's computer has, each fail "parses".
#[tokio::test]
async fn a_description_lacking_structure_fails_parses() {
    let mut lacking = described();
    lacking["paths"]["/count"]["get"]["responses"]["200"]["content"]["application/json"] =
        json!({});
    lacking["servers"] = json!([{"url": "http://localhost:8000"}]);
    let report = check(serve(LINKED, lacking, json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Failed; 2],
        "{report}"
    );
}

/// Plant: words left out, a purpose, an operationId and a summary, are advice under a passed line, never a failure.
#[tokio::test]
async fn words_left_out_are_advice_never_a_failure() {
    let mut terse = described();
    terse["info"].as_object_mut().unwrap().remove("summary");
    let get = terse["paths"]["/count"]["get"].as_object_mut().unwrap();
    get.remove("operationId");
    get.remove("summary");
    let report = check(serve(LINKED, terse, json!({"count": 3})).await).await;
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Passed],
        "{report}"
    );
    assert_eq!(
        report.to_string().matches("advice: ").count(),
        3,
        "{report}"
    );
    assert_eq!(report.verdict().exit_code(), 0);
}

/// Formats outside the set are said with their fix, YAML could-not-judge; a Thing Description is read.
#[test]
fn a_format_outside_the_set_is_said_never_judged() {
    let said = |body: &str, media| format_of(body.as_bytes(), media).map(|(_, f)| f);
    assert_eq!(
        said(r#"{"swagger": "2.0"}"#, None).unwrap_err().0,
        Verdict::Failed
    );
    assert_eq!(
        said(r#"{"asyncapi": "3.0.0"}"#, None).unwrap_err().0,
        Verdict::Failed
    );
    assert_eq!(
        said("openapi: 3.1.0\n", None).unwrap_err().0,
        Verdict::CouldNotJudge
    );
    assert_eq!(
        said("<!doctype html>", Some("text/html")).unwrap_err().0,
        Verdict::Failed
    );
    let td = r#"{"@context": "https://www.w3.org/2022/wot/td/v1.1", "title": "Plug"}"#;
    assert_eq!(said(td, None), Ok(Format::Td));
}

/// Each format's operations read into one shape: a Thing Description's affordances and OpenAPI's routes alike.
#[test]
fn each_format_reads_its_operations_into_one_shape() {
    let td = json!({"@context": "https://www.w3.org/2022/wot/td/v1.1", "title": "Plug", "description": "A plug.",
        "properties": {"on": {"type": "boolean", "title": "On", "forms": [{"href": "/properties/on"}]}},
        "actions": {"toggle": {"title": "Toggle", "forms": [{"href": "/actions/toggle"}]}}});
    let named = |format: Format, doc: &Value| {
        let ops = format.adapter().operations(doc);
        ops.into_iter().map(|op| op.named).collect::<Vec<_>>()
    };
    assert!(Format::Td.adapter().lacks(&td).is_empty());
    assert_eq!(named(Format::Td, &td), ["property on", "action toggle"]);
    assert_eq!(
        named(Format::OpenApi, &described()),
        ["POST /add", "GET /count"]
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

type Asked = tokio::sync::mpsc::UnboundedReceiver<String>;

/// A tool server at `/mcp`, linking nothing, telling each method asked: 2026-07-28 alone, or after `initialize`.
async fn tool_server(modern: bool, tools: Value) -> (NonZeroU16, Asked) {
    let (kept, asked) = tokio::sync::mpsc::unbounded_channel();
    let mcp = move |heads: axum::http::HeaderMap, axum::Json(message): axum::Json<Value>| {
        let (kept, tools) = (kept.clone(), tools.clone());
        async move {
            let method = message["method"].as_str().unwrap_or_default().to_string();
            let _ = kept.send(method.clone());
            let reply =
                |result: Value| json!({"jsonrpc": "2.0", "id": message["id"], "result": result});
            let versioned = heads.contains_key("mcp-protocol-version");
            match (modern, method.as_str()) {
                (true, "tools/list") if versioned => axum::Json(reply(json!({"tools": tools}))).into_response(),
                (true, _) => (
                    axum::http::StatusCode::BAD_REQUEST,
                    axum::Json(json!({"jsonrpc": "2.0", "id": message["id"], "error": {"code": -32020, "message": "Header mismatch"}})),
                )
                    .into_response(),
                (false, "initialize") => (
                    [("mcp-session-id", "s1")],
                    axum::Json(reply(json!({"protocolVersion": "2025-06-18", "serverInfo": {"name": "pens"}}))),
                )
                    .into_response(),
                (false, "notifications/initialized") => axum::http::StatusCode::ACCEPTED.into_response(),
                (false, "tools/list") if heads.contains_key("mcp-session-id") => {
                    let event = format!("event: message\ndata: {}\n\n", reply(json!({"tools": tools})));
                    ([(header::CONTENT_TYPE, "text/event-stream")], event).into_response()
                }
                (false, _) => axum::http::StatusCode::BAD_REQUEST.into_response(),
            }
        }
    };
    let app = axum::Router::new()
        .route("/", axum::routing::get(|| async { "pens" }))
        .route("/mcp", axum::routing::post(mcp));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (NonZeroU16::new(port).unwrap(), asked)
}

fn methods(mut asked: Asked) -> Vec<String> {
    std::iter::from_fn(|| asked.try_recv().ok()).collect()
}

fn pen() -> Value {
    json!([{"name": "draw", "description": "Draws a line.", "inputSchema": {"type": "object"}}])
}

/// Plant: a tool server describes itself unlinked, asked tools/list as 2026-07-28 alone; no tool is ever called.
#[tokio::test]
async fn a_tool_server_describes_itself_and_is_never_called() {
    let (port, asked) = tool_server(true, pen()).await;
    let report = check(port).await;
    assert_eq!(
        verdicts(&report, Line::Linked),
        [Verdict::Passed],
        "{report}"
    );
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Passed],
        "{report}"
    );
    assert_eq!(report.verdict(), Verdict::Passed, "{report}");
    assert_eq!(methods(asked), ["tools/list"]);
}

/// Plant: a server before 2026-07-28 is asked again after initialize, in its session, its list read from an event.
#[tokio::test]
async fn an_older_tool_server_is_asked_after_initialize() {
    let (port, asked) = tool_server(false, pen()).await;
    let report = check(port).await;
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Passed],
        "{report}"
    );
    assert!(
        report
            .to_string()
            .contains("MCP 2025-06-18, \"pens\", 1 operations"),
        "{report}"
    );
    let older = [
        "tools/list",
        "initialize",
        "notifications/initialized",
        "tools/list",
    ];
    assert_eq!(methods(asked), older);
}

/// Plant: a tool with no name and no inputSchema fails "parses" once for each; a missing description is advice.
#[tokio::test]
async fn a_tool_lacking_structure_fails_parses() {
    let (port, _) = tool_server(true, json!([{"description": "Draws."}])).await;
    let report = check(port).await;
    assert_eq!(
        verdicts(&report, Line::Parses),
        [Verdict::Failed; 2],
        "{report}"
    );
    assert_eq!(report.verdict().exit_code(), 1);
}

/// Plant: a service answering 404 at GET /mcp is no tool server, and is sent no POST.
#[tokio::test]
async fn a_service_that_is_not_mcp_gets_no_post() {
    let (kept, mut asked) = tokio::sync::mpsc::unbounded_channel();
    let app = axum::Router::new().fallback(move |method: axum::http::Method| {
        let _ = kept.send(method.to_string());
        async { axum::http::StatusCode::NOT_FOUND }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = NonZeroU16::new(listener.local_addr().unwrap().port()).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    check(port).await;
    let methods: Vec<String> = std::iter::from_fn(|| asked.try_recv().ok()).collect();
    assert!(
        !methods.is_empty() && methods.iter().all(|m| m == "GET"),
        "{methods:?}"
    );
}
