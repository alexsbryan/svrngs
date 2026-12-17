// SPDX-License-Identifier: AGPL-3.0-or-later
//! A governed lend's one wire format (APP_CONTRACT "Exact commands"): each request rebuilt from its declaration or
//! refused; no app code runs.

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, HeaderValue, Method};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};

use crate::lend::{Command, Governed};

pub(crate) mod compose;
pub(crate) mod house;

/// The most a command's body may be: a verb's one key and its number, with room for spacing.
const MOST: usize = 1024;

/// Each key of a JSON object in order, a duplicate refused before any map could drop one.
struct Fields(Vec<(String, serde_json::Value)>);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(read: D) -> Result<Self, D::Error> {
        struct Each;
        impl<'de> Visitor<'de> for Each {
            type Value = Fields;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Fields, M::Error> {
                let mut fields: Vec<(String, serde_json::Value)> = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, serde_json::Value>()? {
                    if fields.iter().any(|(k, _)| *k == key) {
                        return Err(serde::de::Error::custom(format!("{key} twice")));
                    }
                    fields.push((key, value));
                }
                Ok(Fields(fields))
            }
        }
        read.deserialize_map(Each)
    }
}

/// One command asked: its declaration and the value of its one key, if it takes one.
pub(crate) type Asked<'a> = (&'a Command, Option<i64>);

/// The body `path` asks of `governed`, rebuilt from its declaration: `{}` or its one key, or why it is refused.
fn command<'a>(
    governed: &'a Governed,
    path: &str,
    body: &[u8],
) -> Result<(serde_json::Value, Asked<'a>), String> {
    let verb = path
        .strip_prefix("/ops/v1/")
        .ok_or("a governed lend answers its commands and reads alone")?;
    let Some(asked) = governed.commands.iter().find(|c| c.verb.as_str() == verb) else {
        return Err(format!("{verb} is not one of its commands"));
    };
    let Fields(fields) = serde_json::from_slice(body)
        .map_err(|e| format!("its body is not one JSON object: {e}"))?;
    match (&asked.key, fields.as_slice()) {
        (None, []) => Ok((serde_json::json!({}), (asked, None))),
        (Some(key), [(name, value)]) if name == key.name.as_str() => {
            let n = value
                .as_i64()
                .filter(|_| !value.is_f64())
                .ok_or(format!("{name} is a whole number"))?;
            let (low, high) = (key.min, key.max);
            if !(low..=high).contains(&n) || n.abs_diff(low) % key.step.get() != 0 {
                let (step, unit) = (key.step, &key.unit);
                return Err(format!(
                    "{name} may be {low} to {high} {unit} in steps of {step}; {n} is sent nowhere"
                ));
            }
            Ok((serde_json::json!({ name: n }), (asked, Some(n))))
        }
        (None, _) => Err(format!("{verb} takes no input")),
        (Some(key), _) => Err(format!("{verb} takes {} alone", key.name)),
    }
}

/// `req` rebuilt as the exact request `governed` allows at `path`, with the command asked (none for a read), or why
/// not.
pub(crate) async fn rebuilt<'a>(
    governed: &'a Governed,
    path: &str,
    req: Request,
) -> Result<(Request, Option<Asked<'a>>), String> {
    let (parts, body) = req.into_parts();
    let carried = parts.uri.query().is_none() && crate::door::upgrade_of(&parts.headers).is_none();
    if !carried || parts.headers.contains_key(header::CONTENT_ENCODING) {
        return Err("a governed lend takes no query, upgrade or encoding".into());
    }
    let body = axum::body::to_bytes(body, MOST)
        .await
        .map_err(|_| "a body past what a command can be")?;
    let read = parts.method == Method::GET
        && body.is_empty()
        && governed.reads.iter().any(|r| r.as_str() == path);
    let json = parts.headers.get(header::CONTENT_TYPE)
        == Some(&HeaderValue::from_static("application/json"));
    let (sent, asked) = match (read, parts.method == Method::POST && json) {
        (true, _) => (Bytes::new(), None),
        (false, true) => {
            let (sent, asked) = command(governed, path, &body)?;
            (Bytes::from(sent.to_string()), Some(asked))
        }
        (false, false) => {
            return Err(
                "a governed lend takes its commands as JSON POSTs, its reads as GETs".into(),
            )
        }
    };
    let mut exact = Request::builder().method(parts.method.clone()).uri(path);
    if !read {
        exact = exact.header(header::CONTENT_TYPE, "application/json");
    }
    let exact = exact.body(Body::from(sent)).map_err(|e| e.to_string())?;
    Ok((exact, asked))
}

#[cfg(test)]
mod tests;
