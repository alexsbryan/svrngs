// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's unchanging answer told by its hash (APP_FILES §13.4 a): qualified by its shape alone (B8), each person's
//! own read whole.

use axum::body::Body;
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::header::{IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, RANGE};
use axum::http::{Request, Response, StatusCode};
use axum::response::IntoResponse as _;
use http_body_util::BodyExt as _;
use n0_future::StreamExt as _;
use svrngs_core::pass::Label;

use super::limit::Verdict;
use super::mine::{self, Facing};
use super::{send_to, unix_now, Door};
use crate::folder::lent::{Found, Lending};
use crate::iroh::BLOBS_RECEIVE_WINDOW;
use crate::lend::{Lend, LendName};
use crate::network::Whereabouts;

/// On a reader's ask, that its computer takes a hash; on the door's answer, `<hash> <size> <since> <seeders>`.
pub const BLOB_HEADER: &str = "x-svrngs-blob";

/// The request a person's answer was read for: the lending, the path and query, and every header the door sent but
/// the range and conditionals.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Key {
    pub(crate) lend: LendName,
    pub(crate) since: Option<i64>,
    target: String,
    head: HeaderMap,
}

/// A reader's ask that takes a hash: what its answer is read for, the app whose rate it is held to, and this person's
/// own earlier read of it.
pub(super) struct Asked {
    key: Key,
    reading: Option<Label>,
    had: Option<(Found, Valid)>,
    group: String,
}

/// An answer's full length, and the conditional on the validator showing it unchanging, or why it is not named (B8).
pub(crate) fn shape(status: StatusCode, h: &HeaderMap, received: i64) -> Shaped {
    let text = |n: HeaderName| h.get(n).and_then(|v| v.to_str().ok());
    let size = match status {
        StatusCode::OK if text(header::ACCEPT_RANGES) == Some("bytes") => {
            text(header::CONTENT_LENGTH).and_then(|l| l.parse().ok())
        }
        StatusCode::PARTIAL_CONTENT => {
            text(header::CONTENT_RANGE).and_then(|r| r.rsplit_once('/')?.1.parse().ok())
        }
        _ => return Err("not a 200 allowing ranges, nor a 206"),
    };
    let size: u64 = size.ok_or("no full length")?;
    let varies_all = text(header::VARY).is_some_and(|v| v.contains('*'));
    if size < u64::from(BLOBS_RECEIVE_WINDOW) || varies_all || h.contains_key(header::SET_COOKIE) {
        return Err("under one part, varied by everything, or setting a cookie");
    }
    let control = text(header::CACHE_CONTROL).unwrap_or_default();
    let immutable = (control.split(',')).any(|d| d.trim().eq_ignore_ascii_case("immutable"));
    let at = |n| text(n).and_then(|d| chrono::DateTime::parse_from_rfc2822(d).ok());
    let at = |n| at(n).map(|d| d.timestamp());
    // RFC 9110 §8.8.2.2: a date a second or more before the answer's is strong.
    let dated = at(header::LAST_MODIFIED).is_some_and(|m| m < at(header::DATE).unwrap_or(received));
    let (tag, modified) = (h.get(header::ETAG), h.get(header::LAST_MODIFIED));
    let strong = tag.is_some_and(|t| !t.as_bytes().starts_with(b"W/"));
    // Immutable with neither, no conditional matches, and the same answer again is the same shape.
    let none = HeaderValue::from_static("\"svrngs-immutable\"");
    let validator = match (tag, modified) {
        (Some(tag), _) if strong || immutable => (IF_NONE_MATCH, tag.clone()),
        (_, Some(at)) if dated || immutable => (IF_MODIFIED_SINCE, at.clone()),
        _ if immutable => (IF_NONE_MATCH, none),
        _ => return Err("nothing shows it unchanging: a weak ETag alone, or a date within a second of the answer's"),
    };
    Ok((size, validator))
}

/// The conditional a person's next ask carries, on the validator their read was unchanging by.
pub(crate) type Valid = (HeaderName, HeaderValue);

/// An answer's full length and validator, or why it is not named.
pub(crate) type Shaped = Result<(u64, Valid), &'static str>;

impl Asked {
    /// `request` for a reader that takes a hash, held to `reading`'s rate: conditional on this person's own read.
    pub(super) fn of(
        door: &Door,
        lend: &Lend,
        request: &mut Request<Body>,
        (reading, group): (Option<Label>, String),
    ) -> Self {
        let target = request.uri().to_string();
        let head = unasked(request.headers().clone());
        let (lend, since) = (lend.name.clone(), lend.terms.since);
        let key = Key {
            lend,
            since,
            target,
            head,
        };
        let had = door.folders.read_before(&key);
        let valid = had.as_ref().map(|(_, v)| v.clone());
        request.headers_mut().extend(valid);
        Asked {
            key,
            reading,
            had,
            group,
        }
    }

    /// The service's `answer`: unchanged since this person's read, its hash told; else read whole beside if it may be
    /// (finding 8).
    pub(super) async fn answered(
        self,
        (door, lend, actor): (&Door, &Lend, &str),
        mut answer: Response<Body>,
    ) -> Response<Body> {
        answer.headers_mut().remove(BLOB_HEADER);
        let at = unix_now().ok_or("no clock");
        let shaped = at.and_then(|t| shape(answer.status(), answer.headers(), t));
        let same = |(f, v): &(Found, Valid)| {
            answer.status() == StatusCode::NOT_MODIFIED || shaped == Ok((f.1, v.clone()))
        };
        if let Some(((hash, size, mut head), _)) = self.had.clone().filter(same) {
            tracing::info!(target: "door", lend = %lend.name, actor, %hash, size, "door: the same answer as this person's own read, so their computer is told its hash and size");
            door.folders.told_again(&self.key);
            let since = lend.terms.since.map_or("-".into(), |s| s.to_string());
            let seeders = door.folders.seeders(hash, (actor, &self.group)).join(",");
            let said = HeaderValue::from_str(&format!("{hash} {size} {since} {seeders}"));
            head.insert(BLOB_HEADER, said.expect("a hash and digits are a header"));
            return (StatusCode::OK, head, Body::empty()).into_response();
        }
        let reads = shaped.is_ok() && door.folders.lent_reads(&lend.name);
        let rate = match (&self.reading, reads) {
            (Some(app), true) => door.using.reads(&lend.name, actor, app).await,
            _ => true,
        };
        tracing::debug!(target: "door", lend = %lend.name, status = answer.status().as_u16(), ?shaped, reads, rate, "door: an answer named by its shape alone, read whole beside once a lend at a time, its read counted as an ask of the app's rate");
        let key = self.key;
        match (shaped, reads && rate) {
            (Ok(shaped), true) => _ = tokio::spawn(read(door.clone(), lend.clone(), key, shaped)),
            (_, false) if reads => door.folders.lent_unread(&lend.name),
            _ => {}
        }
        answer
    }
}

/// Whether the door lets `actor`'s person into `lend` now, by an ask's deciders, for a part (B23): no rate counted.
pub(crate) async fn admits(door: &Door, lent: &Lending, actor: &str, at: Whereabouts) -> bool {
    let (name, since) = lent;
    let lend = crate::lend::read(&door.data_dir, name).ok().flatten();
    let lend = lend.filter(|l| l.terms.since == *since);
    let here = super::Here::now(&door.rail);
    let member = |l: &Lend| here.member_for(l, actor);
    let member = lend.as_ref().and_then(member);
    let facing = lend.as_ref().map(|l| mine::facing(door, l, || false));
    let counted = match &facing {
        Some(Facing::Counted(c) | Facing::Kept(c)) => Some(c),
        _ => None,
    };
    let (Some(facing), Some(counted), Some((g, m))) = (&facing, counted, member) else {
        tracing::debug!(target: "door", lend = %name, actor, "door: a lend's part refused — not lent so now, the asker stands in none of its groups, or its lender is using it");
        return false;
    };
    let houses = here.houses_for(counted, actor, None);
    let own = here.lenders_own(&g, &m.person_key);
    let judged = mine::judged(door, counted, houses, (&m.person_key, false, own)).await;
    let asked = mine::ask_through(
        door,
        (facing, counted),
        (&m.person_key, at),
        None,
        (judged, own),
    );
    let verdict = asked.await.ok().and_then(|(_, a)| a).map(|(v, _)| v);
    tracing::debug!(target: "door", lend = %name, actor, ?verdict, "door: a lend's part, let in as an ask would be, or refused by the limit");
    matches!(verdict, Some(Verdict::In { .. } | Verdict::Home))
}

/// The person's answer read whole from the service into the store, hashed as it streams, if it is the same shape still.
async fn read(door: Door, lend: Lend, key: Key, (size, validator): (u64, Valid)) {
    let asked = Request::get(&key.target).body(Body::empty());
    let mut asked = asked.expect("a target the door sent");
    *asked.headers_mut() = key.head.clone();
    let answer = send_to((&door, &lend), asked, None).await;
    let whole = answer.ok().map(|(a, _)| a).filter(|a| {
        let shaped = unix_now().and_then(|t| shape(a.status(), a.headers(), t).ok());
        a.status() == StatusCode::OK && shaped.as_ref() == Some(&(size, validator.clone()))
    });
    let Some(answer) = whole else {
        tracing::debug!(target: "door", lend = %lend.name, "door: not named — the whole answer did not come, or changed while read");
        return door.folders.lent_unread(&lend.name);
    };
    let (mut parts, body) = answer.into_parts();
    super::strip_hop_by_hop(&mut parts.headers);
    // svrngs's own headers stay the door's: a service's are never told again.
    parts.headers.remove(header::CONTENT_LENGTH);
    let ours = |n: &HeaderName| n.as_str().starts_with(super::IDENTITY_PREFIX);
    let head = parts.headers.iter().filter(|(n, _)| !ours(n));
    let head: HeaderMap = head.map(|(n, v)| (n.clone(), v.clone())).collect();
    let body = body.into_data_stream();
    let body = body.map(|d| d.map_err(std::io::Error::other));
    let read = (size, validator, head, lend.label(&door.key));
    door.folders.keep_read(key, read, body).await;
}

/// `head` without its range and conditionals: the whole answer, asked again.
fn unasked(mut head: HeaderMap) -> HeaderMap {
    for name in [RANGE, IF_RANGE, IF_NONE_MATCH, IF_MODIFIED_SINCE] {
        head.remove(name);
    }
    head
}
