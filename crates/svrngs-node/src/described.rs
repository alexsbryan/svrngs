// SPDX-License-Identifier: AGPL-3.0-or-later
//! How a lent service says it is used: RFC 8631 links on `GET /`, each kept only as a path on its lend. svrngs points;
//! it keeps no description.

use std::collections::BTreeMap;
use std::future::Future;
use std::num::NonZeroU16;
use std::path::Path;
use std::time::Duration;

use axum::http::{header, HeaderName, HeaderValue};
use serde::{Deserialize, Deserializer, Serialize};
use svrngs_contract::header::{CONTRACT as VERSION, DEVICE, KEY, LABEL, PERSON, USER};
use svrngs_core::grant::entry;

use crate::door::LendPath;
use crate::iroh::Duplex;
use crate::lend::{Lend, Program, Source};

/// The relations read, a set closed: a description for programs, docs for people, and the service's state (RFC 8631
/// §4.1, §4.2, §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rel {
    ServiceDesc,
    ServiceDoc,
    Status,
}

impl Rel {
    pub const ALL: [Rel; 3] = [Rel::ServiceDesc, Rel::ServiceDoc, Rel::Status];

    pub fn as_str(self) -> &'static str {
        match self {
            Rel::ServiceDesc => "service-desc",
            Rel::ServiceDoc => "service-doc",
            Rel::Status => "status",
        }
    }

    /// The relation `word` names, case aside (RFC 8288 §2.1.1); none for one svrngs doesn't read.
    fn of(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|r| r.as_str().eq_ignore_ascii_case(word))
    }
}

/// Who said a lend's links: its service, on `/`; or the terms svrngs ships for its kind (`programs/<word>.txt`), read
/// only where the service links none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Service,
    Svrngs,
}

/// A lend's links as its lender's svrngs read them at its person's yes, and when: pointers, never the description,
/// listed while its lender is away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Links {
    /// When they were read, Unix seconds.
    pub as_of: i64,
    pub by: By,
    #[serde(flatten)]
    pub paths: BTreeMap<Rel, LendPath>,
}

impl Links {
    /// `sent` as links, each path parsed again: one off the lend, or of a relation unknown here, dropped and traced,
    /// never a failed row.
    fn read(sent: serde_json::Value) -> Option<Self> {
        let as_of = sent["as_of"].as_i64()?;
        let by = serde_json::from_value(sent["by"].clone()).ok()?;
        let each = sent.as_object()?.iter().filter_map(|(word, path)| {
            let rel = Rel::of(word)?;
            let kept = path.as_str().map(LendPath::own);
            tracing::debug!(target: "described", word, ?path, ok = matches!(kept, Some(Ok(_))), "described: a link as sent, kept only as a path on the lend's own address");
            Some((rel, kept?.ok()?))
        });
        Some(Self {
            as_of,
            by,
            paths: each.collect(),
        })
    }
}

/// [`Links`] from a lend's file or another computer's answer, `null`, absent or unreadable as none: an older or newer
/// svrngs never fails a list by them.
pub fn lenient<'de, D: Deserializer<'de>>(sent: D) -> Result<Option<Links>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(sent)?.and_then(Links::read))
}

/// A link a service sent that isn't kept, and why: what `svrngs check` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub rel: Rel,
    pub target: String,
    pub why: &'static str,
}

/// The links in an answer: kept, each relation's first; and dropped, each with why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub kept: BTreeMap<Rel, LendPath>,
    pub dropped: Vec<Dropped>,
}

/// The links in an answer's `Link` headers, `heads`, then its page's `<link>`s; each a path on the lend at `port`,
/// read from `at`, where found.
pub fn found<'a>(
    heads: impl IntoIterator<Item = &'a str>,
    page: Option<&str>,
    at: &LendPath,
    port: NonZeroU16,
) -> Found {
    let mut found = Found::default();
    let links = heads
        .into_iter()
        .flat_map(in_header)
        .chain(page.map(in_page).unwrap_or_default());
    for (target, rels, anchored) in links {
        for rel in rels.split_ascii_whitespace().filter_map(Rel::of) {
            let anchor = "names an anchor, so it speaks for another address (RFC 8288 §5)";
            let path = if anchored {
                Err(anchor)
            } else {
                resolved(&target, at, port)
            };
            tracing::debug!(target: "described", rel = rel.as_str(), target, ?path, "described: a link read, kept as a path on the lend's own address or dropped");
            match path {
                Ok(path) => {
                    found.kept.entry(rel).or_insert(path);
                }
                Err(why) => found.dropped.push(Dropped {
                    rel,
                    target: target.clone(),
                    why,
                }),
            }
        }
    }
    found
}

/// `target` as a path on the lend at `port`, a relative one read from `at`'s folder (RFC 3986 §5.2, no dot segments);
/// else why not.
pub fn resolved(target: &str, at: &LendPath, port: NonZeroU16) -> Result<LendPath, &'static str> {
    let scheme = target.split_once(':').is_some_and(|(s, _)| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if scheme || target.starts_with("//") {
        return LendPath::parse(target, port, None);
    }
    if target.starts_with('/') {
        return LendPath::own(target);
    }
    let base = at.as_str().split(['?', '#']).next().unwrap_or("/");
    LendPath::own(&format!(
        "{}{target}",
        &base[..base.rfind('/').map_or(0, |i| i + 1)]
    ))
}

/// Each link in a `Link` header's `value` (RFC 8288 §3): its target, its `rel`'s first value, and whether it names an
/// `anchor`.
fn in_header(value: &str) -> Vec<(String, String, bool)> {
    let mut links = Vec::new();
    let mut rest = value;
    while let Some((target, after)) = rest
        .trim_start_matches([' ', '\t', ','])
        .strip_prefix('<')
        .and_then(|r| r.split_once('>'))
    {
        let (mut rel, mut anchored) = (None, false);
        rest = after;
        while let Some(param) = rest.trim_start().strip_prefix(';') {
            let param = param.trim_start();
            let name_ends = param.find(['=', ';', ',']).unwrap_or(param.len());
            let (value, after) = value_of(param[name_ends..].trim_start());
            match param[..name_ends].trim().to_ascii_lowercase().as_str() {
                "rel" => rel = rel.or(Some(value)),
                "anchor" => anchored = true,
                _ => {}
            }
            rest = after;
        }
        links.push((target.trim().to_string(), rel.unwrap_or_default(), anchored));
    }
    links
}

/// A parameter's value after its name, `=` then a token or a quoted string, `\` escaping one character; and what
/// follows it.
fn value_of(after_name: &str) -> (String, &str) {
    let Some(value) = after_name.strip_prefix('=').map(str::trim_start) else {
        return (String::new(), after_name);
    };
    let Some(quoted) = value.strip_prefix('"') else {
        let ends = value.find([';', ',']).unwrap_or(value.len());
        return (value[..ends].trim().to_string(), &value[ends..]);
    };
    let (mut said, mut chars) = (String::new(), quoted.char_indices());
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => said.extend(chars.next().map(|(_, c)| c)),
            '"' => return (said, &quoted[i + 1..]),
            c => said.push(c),
        }
    }
    (said, "")
}

/// Each `<link>` in `page`: its `href`, its `rel`, and no anchor, which a page's link has none of.
fn in_page(page: &str) -> Vec<(String, String, bool)> {
    let low = page.to_ascii_lowercase();
    let tags = low
        .match_indices("<link")
        .map(|(s, _)| &page[s..low[s..].find('>').map_or(low.len(), |e| s + e)]);
    let attr = crate::folder::carried::attr;
    tags.filter_map(|tag| {
        Some((
            attr(tag, "href")?.to_string(),
            attr(tag, "rel")?.to_string(),
            false,
        ))
    })
    .collect()
}

/// How long one ask of a service has, its answer's body read whole.
pub const ASK_WITHIN: Duration = Duration::from_secs(5);

/// The most of an answer read: past Jellyfin's 1.9 MB description (svrn-docs plan-9 report 8), short of filling
/// memory. Past it, its head alone.
pub const READ_WITHIN: usize = 4 << 20;

/// A service's answer to one ask: its status, `Link` headers, type, `Location` and `x-svrngs-append`, and its body,
/// none past [`READ_WITHIN`].
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub status: u16,
    pub links: Vec<String>,
    pub kind: Option<String>,
    pub location: Option<String>,
    pub append: Option<String>,
    pub body: Option<Vec<u8>>,
}

impl Answer {
    /// Its type alone, lower case, its parameters cut: `application/json`.
    pub fn media(&self) -> Option<String> {
        let kind = self.kind.as_deref()?.split(';').next()?.trim();
        Some(kind.to_ascii_lowercase())
    }

    /// Its body as a page's text, where it says it is HTML.
    pub fn page(&self) -> Option<String> {
        let html = self
            .media()
            .is_some_and(|m| m == "text/html" || m == "application/xhtml+xml");
        let body = self.body.as_deref().filter(|_| html)?;
        Some(String::from_utf8_lossy(body).into_owned())
    }
}

/// What a lend's door tells a service of who asks, sent with each ask: none with svrngs's own.
pub type Told = [(HeaderName, HeaderValue)];

/// A lend's door's headers for a person asking (door.rs `person_headers`), for `svrngs check`: a made-up Ana, keyed by
/// sevens.
pub fn told() -> Vec<(HeaderName, HeaderValue)> {
    let (key, device) = ("7".repeat(64), "8".repeat(64));
    let user = crate::door::user_name(&crate::Person::parse("Ana").expect("a name"), &key);
    let label = svrngs_core::pass::Label::of(&[7; 32], "check");
    let version = svrngs_contract::CONTRACT;
    let values: [&str; 6] = ["Ana", &key, &device, &user, label.as_str(), version];
    let names = [PERSON, KEY, DEVICE, USER, LABEL, VERSION].map(HeaderName::from_static);
    let values = values.map(|v| HeaderValue::from_str(v).expect("ASCII"));
    names.into_iter().zip(values).collect()
}

/// How many entries a service's `x-svrngs-append` lists, each read as the door reads one (origin.rs `appended`); none if
/// one isn't.
pub fn entries(named: &str) -> Option<usize> {
    let acts: Vec<serde_json::Value> = serde_json::from_str(named).ok()?;
    let read = acts
        .iter()
        .all(|a| a["group"].is_string() && entry("check", a).is_some());
    read.then_some(acts.len())
}

/// `GET path` on `to`, the service at `port`, with the door's `Host` and `told`; none past [`ASK_WITHIN`]. Not
/// `http::client`: it rides the lend's check.
pub async fn get(
    to: impl Duplex + 'static,
    port: NonZeroU16,
    path: &LendPath,
    told: &Told,
) -> Option<Answer> {
    let path = path.as_str();
    let asked = async {
        let mut on = crate::share::http_on(to).await?;
        let mut request = axum::http::Request::get(path)
            .header(header::HOST, crate::door::own_address(port))
            .body(String::new())
            .ok()?;
        request.headers_mut().extend(told.iter().cloned());
        let answer = on.send_request(request).await.ok()?;
        let said = |name: &str| {
            answer
                .headers()
                .get_all(name)
                .iter()
                .filter_map(|v| v.to_str().ok().map(str::to_string))
                .collect::<Vec<_>>()
        };
        let mut read = Answer {
            status: answer.status().as_u16(),
            links: said("link"),
            kind: said("content-type").into_iter().next(),
            location: said("location").into_iter().next(),
            append: said(svrngs_contract::header::APPEND).into_iter().next(),
            body: None,
        };
        let body = http_body_util::Limited::new(answer.into_body(), READ_WITHIN);
        read.body = http_body_util::BodyExt::collect(body)
            .await
            .ok()
            .map(|b| b.to_bytes().to_vec());
        Some(read)
    };
    let answered = tokio::time::timeout(ASK_WITHIN, asked).await.ok().flatten();
    tracing::debug!(target: "described", port, path, status = answered.as_ref().map(|a| a.status), whole = answered.as_ref().map(|a| a.body.is_some()), "described: a service asked once, or it didn't answer in time");
    answered
}

/// The answer to `GET /` and where it was found, a redirect on the lend followed at most three times, each connection
/// `open`'s, each ask with `told`.
pub async fn root<F, C>(open: F, port: NonZeroU16, told: &Told) -> Option<(LendPath, Answer)>
where
    F: Fn() -> C,
    C: Future<Output = Option<Box<dyn Duplex>>>,
{
    let mut at = LendPath::own("/").expect("/ is a path");
    for turn in 0..=3 {
        let answer = get(open().await?, port, &at, told).await?;
        let next = answer
            .location
            .as_deref()
            .filter(|_| turn < 3 && (300..400).contains(&answer.status));
        let next = next
            .filter(|_| answer.links.is_empty())
            .map(|l| resolved(l, &at, port));
        tracing::debug!(target: "described", port, at = at.as_str(), status = answer.status, ?next, "described: / answered; a redirect on its own address followed, else its links read here");
        match next {
            Some(Ok(path)) => at = path,
            _ => return Some((at, answer)),
        }
    }
    None
}

/// The `svrngs` of `port`'s service's `service-desc`, for its lender's review: none if absent, an error if unreadable.
pub async fn says_itself(port: NonZeroU16) -> Result<Option<crate::lend::SaysItself>, String> {
    let Some((at, answer)) = root(|| dialled(port), port, &[]).await else {
        return Ok(None);
    };
    let links = answer.links.iter().map(String::as_str);
    let found = found(links, answer.page().as_deref(), &at, port);
    let Some(desc) = found.kept.get(&Rel::ServiceDesc) else {
        return Ok(None);
    };
    let doc = match dialled(port).await {
        Some(to) => get(to, port, desc, &[]).await.and_then(|a| a.body),
        None => None,
    };
    let doc: Option<serde_json::Value> = doc.and_then(|d| serde_json::from_slice(&d).ok());
    let Some(says) = doc.as_ref().and_then(|d| d.get("svrngs")) else {
        return Ok(None);
    };
    let says = serde_json::from_value(says.clone());
    tracing::debug!(target: "described", port, desc = desc.as_str(), read = says.is_ok(), "described: what a service says of itself for its lender's review");
    says.map(Some)
        .map_err(|e| format!("What it says of itself can't be read, so it isn't lent: {e}"))
}

/// A connection to this computer's `port` for `svrngs check`: its person asks their own service, as any program of
/// theirs may.
#[expect(
    clippy::disallowed_methods,
    reason = "dial: svrngs check, its person's own service"
)]
pub async fn dialled(port: NonZeroU16) -> Option<Box<dyn Duplex>> {
    let at = (std::net::Ipv4Addr::LOCALHOST, port.get());
    let taken = tokio::time::timeout(ASK_WITHIN, tokio::net::TcpStream::connect(at)).await;
    let stream = taken.ok().and_then(Result::ok);
    tracing::debug!(target: "described", port, taken = stream.is_some(), "described: svrngs check's connection to the service, or none took it");
    Some(Box::new(stream?))
}

/// `lend`'s links as its service's `GET /` answers them, through its check, at `now`; else the shipped terms' for its
/// kind.
async fn read(dir: &Path, lend: &Lend, now: i64) -> Option<Links> {
    let port = lend
        .port()
        .filter(|_| matches!(lend.source, Source::Port(_)))?;
    let open = || async { Some(crate::door::bound::here(dir, lend).await.ok()?.stream()) };
    let (at, answer) = root(open, port, &[]).await?;
    let found = found(
        answer.links.iter().map(String::as_str),
        answer.page().as_deref(),
        &at,
        port,
    );
    let shipped = shipped(&lend.kind);
    let (by, paths) = match found.kept {
        kept if kept.is_empty() && !shipped.is_empty() => (By::Svrngs, shipped),
        kept => (By::Service, kept),
    };
    tracing::debug!(target: "described", lend = %lend.name, ?by, paths = paths.len(), dropped = found.dropped.len(), "described: a lend's links read at its person's yes, its service's own, else the shipped terms'");
    Some(Links {
        as_of: now,
        by,
        paths,
    })
}

/// `lend`'s links read now and kept in its file, for its rows while its lender is away; its file's as they were where
/// its service doesn't answer.
pub async fn keep(dir: &Path, lend: &Lend) -> Option<Links> {
    let Some(links) = read(dir, lend, crate::door::unix_now()?).await else {
        return lend.terms.links.clone();
    };
    let kept = crate::lend::mutate(dir, &lend.name, |l| l.terms.links = Some(links.clone()));
    tracing::debug!(target: "described", lend = %lend.name, ?kept, "described: a lend's links kept in its file, dated");
    Some(links)
}

/// The links svrngs ships for `kind` (`programs/<word>.txt`'s `service-desc:`, `service-doc:` and `status:` rows):
/// advice, each a path.
pub fn shipped(kind: &Program) -> BTreeMap<Rel, LendPath> {
    let each = Rel::ALL.into_iter().filter_map(|rel| {
        let path = crate::share::advice(kind, rel.as_str())?;
        Some((rel, LendPath::own(path).ok()?))
    });
    each.collect()
}

#[cfg(test)]
mod tests;
