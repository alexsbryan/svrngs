// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs check <port>`: a service here asked as a lend's door asks it, in four verdicts: whether it links a
//! description and names entries svrngs reads.

use std::fmt;
use std::io::Write as _;
use std::num::NonZeroU16;

use svrngs_node::described::{self, Answer, By, Found, Links, Rel, READ_WITHIN};
use svrngs_node::door::LendPath;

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
    Appends,
    Going,
    Other(Rel),
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Line::Answers => "answers at /",
            Line::Linked => "linked",
            Line::Appends => "x-svrngs-append",
            Line::Going => "going",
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
    /// The worst line's verdict; never-ran counts only for "linked", no description, as no docs or status link is no
    /// fault.
    pub fn verdict(&self) -> Verdict {
        let counts =
            |(v, l, _): &&(Verdict, Line, String)| *v != Verdict::NeverRan || *l == Line::Linked;
        self.lines
            .iter()
            .filter(counts)
            .map(|(v, ..)| *v)
            .max()
            .unwrap_or(Verdict::Passed)
    }

    /// The "linked" line, its service having answered, as a lend of it shows its code, `code` saying so: linked by a
    /// description, by code, or both.
    pub fn shown(&mut self, code: &str) {
        let linked = self.lines.iter().position(|(_, l, _)| *l == Line::Linked);
        let unlinked = self
            .lines
            .iter_mut()
            .find(|(v, l, _)| *l == Line::Linked && *v == Verdict::NeverRan);
        tracing::debug!(target: "check", port = self.port, answered = linked.is_some(), described = unlinked.is_none(), "check: a lend of it shows its code, so it is linked by its code too");
        if let Some((verdict, _, words)) = unlinked {
            let advice = "a description made from the code helps programs that don't read code: serve one, and add `Link: </openapi.json>; rel=\"service-desc\"` to your answer to GET /";
            (*verdict, *words) = (Verdict::Passed, format!("{code}, so programs that read code learn how it is used from there\n{:<17}advice: {advice}", ""));
        } else if linked.is_some() {
            self.say(
                Verdict::Passed,
                Line::Linked,
                format!("{code}, beside what it links"),
            );
        }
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
            "checked the service on port {}, asked as a lend's door asks it for Ana, a made-up person:",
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

/// Where frameworks serve a description unasked, asked only when `/` links none, to say the header to add.
const KNOWN: [&str; 5] = [
    "/openapi.json",
    "/v3/api-docs",
    "/api/schema/",
    "/swagger/v1/swagger.json",
    "/.well-known/wot",
];

/// The service at `port` checked: `GET /`, its links and its description, never a write.
pub async fn check(port: NonZeroU16) -> Report {
    let mut said = Report {
        port,
        lines: Vec::new(),
    };
    let told = described::told();
    let Some((at, root)) = described::root(|| described::dialled(port), port, &told).await else {
        let why = format!("nothing answered on port {port} within 5 seconds: start your service, then check again");
        said.say(Verdict::CouldNotJudge, Line::Answers, why);
        return said;
    };
    if root.status == 503 {
        let why = "503, so not ready, as svrngs reads it: a person is told it is starting until / answers anything else; check again once it does";
        said.say(Verdict::CouldNotJudge, Line::Answers, why.into());
        return said;
    }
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
    appends(&mut said, at.as_str(), Some(&root));
    linked(&mut said, &root, &found).await;
    for rel in Rel::ALL {
        other(&mut said, rel, found.kept.get(&rel)).await;
    }
    if !said.lines.iter().any(|(_, l, _)| *l == Line::Appends) {
        let why = "no answer named entries to write as the person asking; svrngs check sends no write, so svrngs reads a write's when a person asks";
        said.say(Verdict::NeverRan, Line::Appends, why.into());
    }
    said
}

/// The "x-svrngs-append" line of `answer` at `at`, where it names entries: a JSON list svrngs can read, or none is
/// written.
fn appends(said: &mut Report, at: &str, answer: Option<&Answer>) {
    let Some(named) = answer.and_then(|a| a.append.as_ref()) else {
        return;
    };
    let (verdict, why) = match described::entries(named) {
        Some(n) => (Verdict::Passed, format!("{at} names {n} entries svrngs can read")),
        None => (Verdict::Failed, format!("{at} names entries svrngs can't read, so it writes none and refuses the page `closed`: send a JSON list, [{{\"group\": …, \"op\": {{\"kind\": …}}}}]")),
    };
    said.say(verdict, Line::Appends, why);
}

/// A "going" line for each piece the contract marks going that the answer at `at` names, with how to move off it: a
/// warning, so passed.
fn going(said: &mut Report, at: &str, answer: Option<&Answer>) {
    let text = String::from_utf8_lossy(answer.and_then(|a| a.body.as_deref()).unwrap_or_default());
    for (piece, _, migration) in svrngs_node::going::DEPRECATED {
        if text.contains(piece.rsplit(' ').next().unwrap_or(piece)) {
            let why = format!("warning: {at} names {piece}, which is going. {migration}");
            said.say(Verdict::Passed, Line::Going, why);
        }
    }
}

/// One `GET path` of the service at `port`; none when nothing answers in time.
async fn ask(port: NonZeroU16, path: &LendPath) -> Option<Answer> {
    let told = described::told();
    described::get(described::dialled(port).await?, port, path, &told).await
}

/// Says `asks` before any is sent: a GET's side effects are its owner's, who runs this (RFC 9110 §9.2.1).
fn listed(what: &str, asks: &[String]) {
    println!("{what}, once each: {}", asks.join(", "));
    let _ = std::io::stdout().flush();
}

/// The "linked" line: each link off the service, or its links; with no `service-desc`, whether a description sits
/// where frameworks serve one.
async fn linked(said: &mut Report, root: &Answer, found: &Found) {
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
    }
    if found.kept.contains_key(&Rel::ServiceDesc) || !found.dropped.is_empty() {
        return;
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
        return said.say(Verdict::CouldNotJudge, Line::Linked, why);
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
        // A JSON object, not any 2xx: a page app answers its own HTML at every path.
        let object = |b: Vec<u8>| serde_json::from_slice::<serde_json::Map<_, _>>(&b).is_ok();
        if body.is_some_and(object) {
            let fix = format!("{path} serves a description that / doesn't link, so programs won't find it: add `Link: <{path}>; rel=\"service-desc\"` to your answer to GET /");
            return said.say(Verdict::Failed, Line::Linked, fix);
        }
    }
    let fix = "/ links no description, so a program can only guess how your service is used: serve one, and add `Link: </openapi.json>; rel=\"service-desc\"` to your answer to GET /";
    said.say(Verdict::NeverRan, Line::Linked, fix.into());
}

/// Each link's line, asked once; a status answering 5xx is the service saying it is down. No description is "linked"'s.
async fn other(said: &mut Report, rel: Rel, path: Option<&LendPath>) {
    let (example, what) = match rel {
        Rel::ServiceDesc if path.is_none() => return,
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
    let answer = ask(said.port, path).await;
    appends(said, p, answer.as_ref());
    going(said, p, answer.as_ref());
    let (verdict, why) = match answer.map(|a| a.status) {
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
