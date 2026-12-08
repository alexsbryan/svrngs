// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs check <port>`: a service here asked as a lend's door asks it, held to the guide's "Make your service
//! explain itself" in four verdicts.

use std::fmt;
use std::io::Write as _;
use std::num::NonZeroU16;

use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use svrngs_node::described::{self, Answer, By, Found, Links, Rel, READ_WITHIN};
use svrngs_node::door::LendPath;

mod mcp;
mod openapi;
mod td;

/// A line's verdict, and the whole check's, the worst line's: each its own exit code (can-041eae758a77).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Passed,
    NeverRan,
    CouldNotJudge,
    Failed,
}

impl Verdict {
    pub fn exit_code(self) -> u8 {
        match self {
            Verdict::Passed => 0,
            Verdict::Failed => 1,
            Verdict::CouldNotJudge => 3,
            Verdict::NeverRan => 4,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Verdict::Passed => "passed",
            Verdict::Failed => "failed",
            Verdict::CouldNotJudge => "could-not-judge",
            Verdict::NeverRan => "never-ran",
        }
    }
}

/// What a line of the check judges, in the order it is judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Answers,
    Linked,
    Parses,
    Other(Rel),
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Line::Answers => "answers at /",
            Line::Linked => "linked",
            Line::Parses => "parses",
            Line::Other(rel) => rel.as_str(),
        })
    }
}

/// The check of the service at `port`: each line's verdict and its words, what, why and the fix.
#[derive(Debug)]
pub struct Report {
    port: NonZeroU16,
    pub lines: Vec<(Verdict, Line, String)>,
}

impl Report {
    /// The worst line's verdict; never-ran counts only for "parses", as no docs or status link is no fault.
    pub fn verdict(&self) -> Verdict {
        let counts =
            |(v, l, _): &&(Verdict, Line, String)| *v != Verdict::NeverRan || *l == Line::Parses;
        self.lines
            .iter()
            .filter(counts)
            .map(|(v, ..)| *v)
            .max()
            .unwrap_or(Verdict::Passed)
    }

    fn say(&mut self, verdict: Verdict, line: Line, words: String) {
        tracing::debug!(target: "check", port = self.port, verdict = verdict.word(), %line, words, "check: a line judged");
        self.lines.push((verdict, line, words));
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "checked the service on port {}, asked as a lend's door asks it:",
            self.port
        )?;
        for (verdict, line, words) in &self.lines {
            writeln!(f, "{:<16} {line}: {words}", verdict.word())?;
        }
        Ok(())
    }
}

/// What `svrngs share` says of a lend's `links`, read at its yes, in a line; it never refuses on them.
pub fn summary(links: Option<&Links>, port: NonZeroU16) -> String {
    let Some(links) = links else {
        return format!("It didn't answer GET / just now, so svrngs read no links of it: `svrngs check {port}` says what it links.");
    };
    let paths: Vec<String> = links
        .paths
        .iter()
        .map(|(r, p)| format!("{} {}", r.as_str(), p.as_str()))
        .collect();
    match links.by {
        _ if paths.is_empty() => format!("It links no description of itself, so programs can only guess how it's used: `svrngs check {port}` says how to add one."),
        By::Service => format!("It links {}, listed with it: `svrngs check {port}` checks them.", paths.join(", ")),
        By::Svrngs => format!("It links nothing itself; svrngs lists where its kind describes itself, {}: `svrngs check {port}` says more.", paths.join(", ")),
    }
}

/// The description formats svrngs reads, a set closed: each an adapter in its own file, chosen here alone. No line
/// names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    OpenApi,
    Td,
    Mcp,
}

impl Format {
    const ALL: [Format; 3] = [Format::OpenApi, Format::Td, Format::Mcp];

    fn adapter(self) -> &'static dyn Adapter {
        match self {
            Format::OpenApi => &openapi::OpenApi,
            Format::Td => &td::Td,
            Format::Mcp => &mcp::Mcp,
        }
    }
}

/// A protocol asked whether it describes itself: none if it isn't spoken there; where it is, its description or why
/// not.
type Asking = Pin<Box<dyn Future<Output = Option<(LendPath, Result<Value, String>)>> + Send>>;

/// What a format gives the check: its documents read into [`Op`]s, which every line reads alone.
trait Adapter: Sync {
    /// Whether `doc`, found by a `service-desc` link, is of this format.
    fn recognises(&self, doc: &Value) -> bool;
    /// The format and its version, as a line says it: `OpenAPI 3.1.0`.
    fn name(&self, doc: &Value) -> String;
    fn title<'d>(&self, doc: &'d Value) -> &'d str;
    /// Where an operation says what it does, for the advice.
    fn summary(&self) -> &'static str;
    /// What `doc` lacks of the structure a program reads: each fails "parses".
    fn lacks(&self, doc: &Value) -> Vec<String>;
    /// What its words leave out, apart from each operation's summary: advice, never a failure.
    fn advice(&self, doc: &Value) -> Vec<String>;
    /// Each operation `doc` describes.
    fn operations(&self, doc: &Value) -> Vec<Op>;
    /// The asking, for a protocol that describes itself, never linked.
    fn asked(&self, _port: NonZeroU16) -> Option<Asking> {
        None
    }
}

/// An operation as any format describes it.
struct Op {
    /// How a line names it: `GET /count`, `property state`, `tool draw`.
    named: String,
    summary: Option<String>,
}

/// Where the description is: a `service-desc` link, or a protocol that answered for itself.
enum Source {
    Link(LendPath),
    Asked(Format, LendPath, Value),
}

/// Where frameworks serve a description unasked, asked only when `/` links none, to say the header to add.
const KNOWN: [&str; 5] = [
    "/openapi.json",
    "/v3/api-docs",
    "/api/schema/",
    "/swagger/v1/swagger.json",
    "/.well-known/wot",
];

/// Formats outside the set, each by the key naming it, said with its fix and never judged.
const OUTSIDE: [(&str, &str); 3] = [
    ("openapi", "is an OpenAPI svrngs doesn't read: write 3.1"),
    ("swagger", "is Swagger 2.0, which svrngs doesn't judge: convert it to OpenAPI 3.1"),
    ("asyncapi", "is AsyncAPI, which svrngs doesn't judge: describe its HTTP side in OpenAPI 3.2, which also describes Server-Sent Events"),
];

/// The service at `port` checked: `GET /`, its links and its description, never a write.
pub async fn check(port: NonZeroU16) -> Report {
    let mut said = Report {
        port,
        lines: Vec::new(),
    };
    let Some((at, root)) = described::root(|| described::dialled(port), port).await else {
        let why = format!("nothing answered on port {port} within 5 seconds: start your service, then check again");
        said.say(Verdict::CouldNotJudge, Line::Answers, why);
        return said;
    };
    let moved = (at.as_str() != "/").then(|| format!(", at {} after a redirect", at.as_str()));
    let type_ = root.media().unwrap_or_else(|| "no type".into());
    said.say(
        Verdict::Passed,
        Line::Answers,
        format!("{} {type_}{}", root.status, moved.unwrap_or_default()),
    );
    let found = described::found(
        root.links.iter().map(String::as_str),
        root.page().as_deref(),
        &at,
        port,
    );
    let source = linked(&mut said, &root, &found).await;
    parses(&mut said, source).await;
    for rel in [Rel::ServiceDoc, Rel::Status] {
        other(&mut said, rel, found.kept.get(&rel)).await;
    }
    said
}

/// One `GET path` of the service at `port`; none when nothing answers in time.
async fn ask(port: NonZeroU16, path: &LendPath) -> Option<Answer> {
    described::get(described::dialled(port).await?, port, path).await
}

/// Says `asks` before any is sent: a GET's side effects are its owner's, who runs this (RFC 9110 §9.2.1).
fn listed(what: &str, asks: &[String]) {
    println!("{what}, once each: {}", asks.join(", "));
    let _ = std::io::stdout().flush();
}

/// The "linked" line: each link off the service, or its links; else a protocol describing itself, or a description
/// where frameworks serve one.
async fn linked(said: &mut Report, root: &Answer, found: &Found) -> Option<Source> {
    for d in &found.dropped {
        let why = format!(
            "{} <{}> {}: link a path on your service itself, as </openapi.json>",
            d.rel.as_str(),
            d.target,
            d.why
        );
        said.say(Verdict::Failed, Line::Linked, why);
    }
    let kept: Vec<String> = found
        .kept
        .iter()
        .map(|(r, p)| format!("{} {}", r.as_str(), p.as_str()))
        .collect();
    if !kept.is_empty() {
        let verdict = if found.dropped.is_empty() {
            Verdict::Passed
        } else {
            Verdict::Failed
        };
        said.say(verdict, Line::Linked, kept.join(", "));
        if let Some(desc) = found.kept.get(&Rel::ServiceDesc) {
            return Some(Source::Link(desc.clone()));
        }
    }
    if root.status >= 500 || root.body.is_none() {
        let why = match root.body {
            None => format!(
                "/ answered more than {} MiB, more than svrngs reads for its links",
                READ_WITHIN >> 20
            ),
            Some(_) => format!(
                "/ answered {}, so its links can't be told from an error's",
                root.status
            ),
        };
        said.say(Verdict::CouldNotJudge, Line::Linked, why);
        return None;
    }
    if !found.dropped.is_empty() {
        return None;
    }
    for format in Format::ALL {
        let Some(asking) = format.adapter().asked(said.port) else {
            continue;
        };
        let Some((at, doc)) = asking.await else {
            continue;
        };
        let p = at.as_str();
        return match doc {
            Ok(doc) => {
                let name = format.adapter().name(&doc);
                let says = format!("{p} describes itself, as {name}, so it needs no link");
                said.say(Verdict::Passed, Line::Linked, says);
                Some(Source::Asked(format, at, doc))
            }
            Err(why) => {
                said.say(Verdict::Failed, Line::Linked, format!("{p} {why}"));
                None
            }
        };
    }
    if !kept.is_empty() {
        return None;
    }
    listed(
        "/ links no description; asking where frameworks serve one",
        &KNOWN.map(|p| format!("GET {p}")),
    );
    for path in KNOWN {
        let answer = ask(said.port, &LendPath::own(path).expect("a path")).await;
        let body = answer
            .filter(|a| (200..300).contains(&a.status))
            .and_then(|a| a.body);
        if body.is_some_and(|b| format_of(&b, None).is_ok()) {
            let fix = format!("{path} serves a description that / doesn't link, so programs won't find it: add `Link: <{path}>; rel=\"service-desc\"` to your answer to GET /");
            said.say(Verdict::Failed, Line::Linked, fix);
            return None;
        }
    }
    let fix = "/ links no description, so a program can only guess how your service is used: serve one, and add `Link: </openapi.json>; rel=\"service-desc\"` to your answer to GET /";
    said.say(Verdict::NeverRan, Line::Linked, fix.into());
    None
}

/// `body` as a description of the set, or the verdict and why not, a format outside it said with its fix, never judged.
fn format_of(body: &[u8], media: Option<&str>) -> Result<(Value, Format), (Verdict, &'static str)> {
    let Ok(doc) = serde_json::from_slice::<Value>(body) else {
        let text = String::from_utf8_lossy(&body[..body.len().min(64)])
            .trim_start()
            .to_string();
        let yaml = OUTSIDE
            .iter()
            .any(|(k, _)| text.starts_with(&format!("{k}:")));
        return Err(match media {
            _ if yaml || media.is_some_and(|m| m.contains("yaml")) => (Verdict::CouldNotJudge, "is YAML, which svrngs doesn't read: serve it as JSON too, and link that"),
            Some("text/html") => (Verdict::Failed, "is a page, not a description: link your description as service-desc, and the page as service-doc"),
            _ => (Verdict::Failed, "is not JSON: serve your description as JSON"),
        });
    };
    if let Some(format) = Format::ALL
        .into_iter()
        .find(|f| f.adapter().recognises(&doc))
    {
        return Ok((doc, format));
    }
    let outside = OUTSIDE.iter().find(|(key, _)| doc[key].is_string());
    Err((Verdict::Failed, outside.map_or("is JSON, but of no format svrngs reads: write OpenAPI 3.1, or a Thing Description for a device", |(_, why)| why)))
}

/// The "parses" line: the description read and held to the structure a program reads.
async fn parses(said: &mut Report, source: Option<Source>) {
    let (format, doc, at) = match source {
        None => {
            let why = "no description to read: no service-desc link, and nothing describes itself";
            said.say(Verdict::NeverRan, Line::Parses, why.into());
            return;
        }
        Some(Source::Asked(format, at, doc)) => (format, doc, at),
        Some(Source::Link(path)) => match fetched(said.port, &path).await {
            Ok((doc, format)) => (format, doc, path),
            Err((verdict, why)) => {
                said.say(verdict, Line::Parses, format!("{} {why}", path.as_str()));
                return;
            }
        },
    };
    held(said, format, &doc, at);
}

/// The description a `service-desc` link names, read and of the set; or the verdict and why not.
async fn fetched(port: NonZeroU16, path: &LendPath) -> Result<(Value, Format), (Verdict, String)> {
    match ask(port, path).await {
        None => Err((
            Verdict::CouldNotJudge,
            "didn't answer within 5 seconds".into(),
        )),
        Some(Answer { body: None, .. }) => Err((
            Verdict::CouldNotJudge,
            format!("is over {} MiB, more than svrngs reads", READ_WITHIN >> 20),
        )),
        Some(a) if !(200..300).contains(&a.status) => Err((
            Verdict::Failed,
            format!(
                "answered {}: serve your description there, or link where it is",
                a.status
            ),
        )),
        Some(a) => format_of(a.body.as_deref().unwrap_or_default(), a.media().as_deref())
            .map_err(|(verdict, why)| (verdict, why.to_string())),
    }
}

/// `doc`, of `format`, held to its structure: each lack a failed line; else a passed one, what its words leave out
/// under it.
fn held(said: &mut Report, format: Format, doc: &Value, at: LendPath) {
    let adapter = format.adapter();
    let (ops, lacks, p) = (adapter.operations(doc), adapter.lacks(doc), at.as_str());
    for lack in &lacks {
        said.say(Verdict::Failed, Line::Parses, format!("{p}: {lack}"));
    }
    if !lacks.is_empty() {
        return;
    }
    let mut advice = adapter.advice(doc);
    let summary = adapter.summary();
    let unsaid = ops.iter().filter(|op| op.summary.is_none());
    advice.extend(
        unsaid.map(|op| format!("{} has no {summary}: say in a line what it does", op.named)),
    );
    let (name, title) = (adapter.name(doc), adapter.title(doc));
    let mut line = format!("{p}: {name}, \"{title}\", {} operations", ops.len());
    for a in advice {
        line.push_str(&format!("\n{:<17}advice: {a}", ""));
    }
    said.say(Verdict::Passed, Line::Parses, line);
}

/// `v`, a string with something in it; else none.
fn words(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// Whether `address` names a host: an absolute server address, which the lend's own address replaces.
fn absolute(address: &str) -> bool {
    address.contains("://") || address.starts_with("//")
}

/// The `service-doc` and `status` lines: each link asked once; a status answering 5xx is the service saying it is down.
async fn other(said: &mut Report, rel: Rel, path: Option<&LendPath>) {
    let (example, what) = match rel {
        Rel::Status => ("/health", "your service says whether it is up"),
        _ => ("/docs", "people read how to use it"),
    };
    let Some(path) = path else {
        let why = format!(
            "/ links none: add `<{example}>; rel=\"{}\"` to its Link header if {what} there",
            rel.as_str()
        );
        return said.say(Verdict::NeverRan, Line::Other(rel), why);
    };
    let p = path.as_str();
    let (verdict, why) = match ask(said.port, path).await.map(|a| a.status) {
        None => (
            Verdict::CouldNotJudge,
            format!("{p} didn't answer within 5 seconds"),
        ),
        Some(s @ 500..) if rel == Rel::Status => (
            Verdict::Passed,
            format!("{p} answered {s}: your service says it is down"),
        ),
        Some(s @ 500..) => (Verdict::CouldNotJudge, format!("{p} answered {s}")),
        Some(s @ 400..) => (
            Verdict::Failed,
            format!("{p} answered {s}: serve it there, or link where it is"),
        ),
        Some(s) => (Verdict::Passed, format!("{p} answered {s}")),
    };
    said.say(verdict, Line::Other(rel), why);
}

#[cfg(test)]
mod tests;
