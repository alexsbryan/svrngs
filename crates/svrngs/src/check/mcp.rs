// SPDX-License-Identifier: AGPL-3.0-or-later
//! MCP over Streamable HTTP for `svrngs check`: a tool server answers `tools/list` at `/mcp`, unlinked, asked as
//! Pantry asks.

use std::num::NonZeroU16;

use serde_json::{json, Value};
use svrngs_node::described::{self, Answer};
use svrngs_node::door::LendPath;

use super::{listed, words, Adapter, Asking, Op};

pub(super) struct Mcp;

/// Where Pantry asks a tool server, and the revisions it asks as: 2026-07-28 first, with no `initialize`.
const AT: &str = "/mcp";
const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-06-18";

/// Codes only a 2026-07-28 server answers (HeaderMismatch, MissingRequiredClientCapability, UnsupportedProtocolVersion).
const MODERN_ERRORS: [i64; 3] = [-32020, -32021, -32022];

impl Adapter for Mcp {
    /// Never by a link: MCP describes itself when asked.
    fn recognises(&self, _: &Value) -> bool {
        false
    }

    fn name(&self, doc: &Value) -> String {
        format!(
            "MCP {}",
            doc["protocolVersion"].as_str().unwrap_or_default()
        )
    }

    fn title<'d>(&self, doc: &'d Value) -> &'d str {
        let info = &doc["serverInfo"];
        info["title"]
            .as_str()
            .or(info["name"].as_str())
            .unwrap_or_default()
    }

    fn summary(&self) -> &'static str {
        "description"
    }

    fn lacks(&self, doc: &Value) -> Vec<String> {
        let tools = doc["tools"].as_array().into_iter().flatten();
        let name = |t: &Value| words(&t["name"]);
        let lacking = tools.flat_map(|t| {
            let unnamed = name(t)
                .is_none()
                .then(|| "an entry in tools/list has no name: name each one".to_string());
            let named = name(t).unwrap_or_else(|| "with no name".into());
            let unshaped = (!t["inputSchema"].is_object())
                .then(|| format!("tools/call {named} has no inputSchema: say what it takes"));
            unnamed.into_iter().chain(unshaped)
        });
        lacking.collect()
    }

    fn advice(&self, _: &Value) -> Vec<String> {
        Vec::new()
    }

    fn operations(&self, doc: &Value) -> Vec<Op> {
        let tools = doc["tools"].as_array().into_iter().flatten();
        let each = tools.map(|entry| Op {
            named: format!(
                "tools/call {}",
                words(&entry["name"]).unwrap_or_else(|| "with no name".into())
            ),
            summary: words(&entry["description"]),
        });
        each.collect()
    }

    fn asked(&self, port: NonZeroU16) -> Option<Asking> {
        Some(Box::pin(asked(port)))
    }
}

/// `tools/list` as 2026-07-28, then after `initialize`: apps/pantry/mcp.mjs `toolsAt` (4bd3ae8fa) in Rust. None: no MCP.
async fn asked(port: NonZeroU16) -> Option<(LendPath, Result<Value, String>)> {
    let at = LendPath::own(AT).expect("a path");
    // A GET first, so a service that isn't MCP gets no POST. One without `Accept: text/event-stream` opens no stream.
    listed("Asking whether it speaks MCP", &[format!("GET {AT}")]);
    let there = super::ask(port, &at).await.map(|a| a.status);
    tracing::debug!(target: "check", port, ?there, "check: GET /mcp, where MCP answers; 404 or nothing is none, asked no more");
    if there.is_none_or(|s| s == 404) {
        return None;
    }
    let asks = [
        format!("POST {AT} tools/list, as MCP {MODERN}"),
        "then initialize and tools/list, for an older MCP".into(),
    ];
    listed("Asking whether it describes itself", &asks);
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientInfo": {"name": "svrngs check", "version": "0"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let list =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": meta}});
    let heads = [
        ("mcp-protocol-version", MODERN),
        ("mcp-method", "tools/list"),
    ];
    let (modern, reply) = post(port, list, &heads).await?;
    let error = &reply["error"];
    let code = error["code"].as_i64();
    tracing::debug!(target: "check", port, status = modern.status, ?code, "check: MCP's tools/list asked as 2026-07-28, answered or refused");
    if (200..300).contains(&modern.status) && error.is_null() && reply.is_object() {
        return Some((at, tools(&reply, MODERN, Value::Null)));
    }
    if code.is_some_and(|c| MODERN_ERRORS.contains(&c)) {
        let why = format!("speaks MCP {MODERN} or later, and refused tools/list: {error}");
        return Some((at, Err(why)));
    }
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": LEGACY, "capabilities": {}, "clientInfo": {"name": "svrngs check", "version": "0"}}});
    let (init, reply) = post(port, hello, &[]).await?;
    let spoken = (200..300).contains(&init.status) && reply["result"].is_object();
    tracing::debug!(target: "check", port, status = init.status, spoken, "check: MCP's initialize asked, for a server before 2026-07-28");
    if !spoken {
        return None;
    }
    let version = reply["result"]["protocolVersion"]
        .as_str()
        .unwrap_or(LEGACY)
        .to_string();
    let mut heads = vec![("mcp-protocol-version", version.as_str())];
    heads.extend(init.session.as_deref().map(|s| ("mcp-session-id", s)));
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let listed = match post(port, initialized, &heads).await {
        Some((done, _)) if (200..300).contains(&done.status) => {
            let list = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}});
            post(port, list, &heads).await
        }
        _ => None,
    };
    let Some((answer, list)) = listed.filter(|(a, _)| (200..300).contains(&a.status)) else {
        return Some((at, Err("answered initialize, then not tools/list".into())));
    };
    tracing::debug!(target: "check", port, status = answer.status, version, "check: MCP's tools/list asked after initialize");
    Some((
        at,
        tools(&list, &version, reply["result"]["serverInfo"].clone()),
    ))
}

/// The description an MCP reply gives: its tools, with the revision it was asked as and who answered; or why none.
fn tools(reply: &Value, version: &str, server: Value) -> Result<Value, String> {
    if !reply["error"].is_null() {
        return Err(format!("refused tools/list: {}", reply["error"]));
    }
    let tools = &reply["result"]["tools"];
    if !tools.is_array() {
        return Err("answered tools/list with no tools".into());
    }
    Ok(json!({"protocolVersion": version, "serverInfo": server, "tools": tools}))
}

/// `message` sent to `/mcp` on a connection of its own, with `heads`: the answer, and its JSON-RPC reply, if any.
async fn post(port: NonZeroU16, message: Value, heads: &[(&str, &str)]) -> Option<(Answer, Value)> {
    let mut asked = http::Request::post(AT)
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json");
    for (name, value) in heads {
        asked = asked.header(*name, *value);
    }
    let to = described::dialled(port).await?;
    let answer = described::sent(to, port, asked, message.to_string()).await?;
    let body = answer.body.as_deref().unwrap_or_default();
    let reply = match answer.media().as_deref() {
        Some("text/event-stream") => evented(&String::from_utf8_lossy(body)),
        _ => serde_json::from_slice(body).ok(),
    };
    Some((answer, reply.unwrap_or_default()))
}

/// The reply among a Streamable HTTP answer's events: the first whose data is JSON with an `id`.
fn evented(text: &str) -> Option<Value> {
    let text = text.replace("\r\n", "\n");
    text.split("\n\n").find_map(|event| {
        let data: Vec<&str> = event
            .lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .map(str::trim)
            .collect();
        let value: Value = serde_json::from_str(&data.join("\n")).ok()?;
        (!value["id"].is_null()).then_some(value)
    })
}
