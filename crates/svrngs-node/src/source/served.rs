// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lender's route on the members' protocol, never through a service's port; and `/v1/source`, which asks it.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use tokio::sync::Semaphore;

use super::disk::{self, Unread};
use super::{Held, Listed, Read, Refused, SourcePath, Why, Yes};
use crate::door::{self, Door, LendRefusal};
use crate::iroh::Dialer;
use crate::lend::{Lend, LendName};

/// Where a member's computer asks for a lend's code: its list, or with `?path=`, one file.
pub const ROUTE: &str = "/source/{lend}";

/// Where a program or the home page asks, as this computer's person, for a lend's code in a group.
pub const API_ROUTE: &str = "/v1/source";

/// The reads of shown code answered at once; the rest wait their turn.
static AT_ONCE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(super::AT_ONCE)));

/// What the lender's route is asked beside the lend: the file, none for the list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Asked {
    path: Option<String>,
}

/// What a lender's computer answers of a lend's code.
pub(super) enum Answer {
    List(Listed),
    File(Read),
}

impl IntoResponse for Answer {
    fn into_response(self) -> Response {
        let mut answered = match self {
            Answer::List(listed) => Json(listed).into_response(),
            Answer::File(read) => Json(read).into_response(),
        };
        let sniff = HeaderValue::from_static("nosniff");
        answered
            .headers_mut()
            .insert(header::X_CONTENT_TYPE_OPTIONS, sniff);
        answered
    }
}

/// `GET /source/{lend}`: a lend's code, to a member of a group it reaches now, asked as the door asks at each use.
pub(crate) async fn lender(
    State(door): State<Door>,
    dialer: Option<Extension<Dialer>>,
    axum::extract::Path(raw): axum::extract::Path<String>,
    Query(asked): Query<Asked>,
) -> Result<Response, Response> {
    let dialer = door::dialed(
        dialer,
        "you can read this only from a computer in its group",
    )?;
    let actor = dialer.actor();
    let lend = match door::find(&door, &raw) {
        Ok(Some(lend)) => lend,
        Ok(None) => {
            tracing::debug!(target: "source", actor, lend = raw, "source: refused — nothing lent here by that name");
            return Err(
                LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here by that name")
            );
        }
        Err(e) => {
            tracing::warn!(target: "source", lend = raw, error = %e, "source: refused — the lend's file can't be read");
            return Err(LendRefusal::fault(
                "the computer you reached can't read what it lends",
            ));
        }
    };
    let by = door::lender_of(&door).map_or("the person who lends it".into(), |p| p.to_string());
    let name = &lend.name;
    let member = door::member_for(&door.rail, &lend, &actor);
    tracing::debug!(target: "source", actor, lend = %name, member = ?member.as_ref().map(|(g, _)| g), "source: a member of a group the lend reaches now, or none: a visit key or a pass holder never is");
    let Some((group, _)) = member else {
        let words =
            format!("You're not in a group {by} lends {name} to, so its code isn't open to you.");
        return Err(LendRefusal::closed(words));
    };
    let yes = yes_of(&door.data_dir, &lend, &by)?;
    let reached = |g: &str| door::reached(&door.rail, &lend, g) && yes.groups.contains(g);
    let covered = door.rail.standing_in(&actor, reached);
    tracing::debug!(target: "source", actor, lend = %name, covered = ?covered.as_ref().map(|(g, _)| g), "source: a member of a group the yes was given for, or none: a group added since waits for a yes");
    if covered.is_none() {
        let named = |names: String, none: &str| match names.is_empty() {
            true => none.to_string(),
            false => names,
        };
        let shown = named(
            crate::group::names(&door.data_dir, &yes.groups),
            "other groups",
        );
        let yours = named(crate::group::names(&door.data_dir, [&group]), "your group");
        let words = format!("{name}'s code is shown to {shown} only: {by} can share it again at a terminal to show it to {yours} too.");
        return Err(LendRefusal::closed(words));
    }
    let path = parsed(asked.path.as_deref())?;
    // A list walks the folder, so it counts as a read too.
    let wait = door.using.code_read(name, &actor).await;
    tracing::debug!(target: "source", actor, lend = %name, ?wait, file = path.is_some(), "source: a read held to its rate a minute");
    if wait.is_some() {
        let words = format!(
            "You've read a lot of {name}'s code in the last minute. Wait a moment, then try again."
        );
        return Err(LendRefusal::Limit.say(StatusCode::TOO_MANY_REQUESTS, words));
    }
    Ok(answer(&lend.name, yes, path, &by).await?.into_response())
}

/// The yes kept for `lend`, or a refusal in the words of `by`, its lender, where its code isn't shown now.
fn yes_of(data_dir: &Path, lend: &Lend, by: &str) -> Result<Yes, Response> {
    let yes = disk::kept(data_dir, &lend.name, lend.terms.source.is_some());
    yes.ok_or_else(|| {
        let words = format!("{by} doesn't show {}'s code now.", lend.name);
        LendRefusal::Path.say(StatusCode::NOT_FOUND, words)
    })
}

/// `work` on a blocking thread once one of `gate`'s turns is free, the turn held until `work` ends, a request
/// dropped or not.
pub(super) async fn at_once<T: Send + 'static>(
    gate: &Arc<Semaphore>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let turn = gate.clone().acquire_owned().await.ok()?;
    let done = tokio::task::spawn_blocking(move || {
        let done = work();
        drop(turn);
        done
    });
    done.await.ok()
}

/// `raw` as a path in a shown folder, refused as `path` before any lookup.
fn parsed(raw: Option<&str>) -> Result<Option<SourcePath>, Response> {
    let path = raw.map(SourcePath::parse).transpose();
    path.map_err(|why| LendRefusal::bad_path(format!("that isn't a file svrngs could show: {why}")))
}

/// Lend `name`'s code under `yes` as its lender's computer reads it now: the list, or the file at `path`; refused in the
/// words of `by`, its lender.
async fn answer(
    name: &LendName,
    yes: Yes,
    path: Option<SourcePath>,
    by: &str,
) -> Result<Answer, Response> {
    let named = name.clone();
    let read = at_once(&AT_ONCE, move || match path {
        None => {
            let folder = disk::root(&yes.folder, Some((yes.dev, yes.ino)));
            let walked = folder.and_then(|(root, _)| disk::walk(&yes.folder, &root, None));
            let walked = walked.map_err(|why| (Unread::Folder(why), None))?;
            let (files, waiting) = super::listed(&yes, &walked);
            let read_at = door::unix_now().unwrap_or_default();
            Ok(Answer::List(Listed {
                name: named,
                read_at,
                files,
                waiting,
            }))
        }
        Some(path) => disk::read(&yes, &path)
            .map(Answer::File)
            .map_err(|why| (why, Some(path))),
    });
    let (why, path) = match read.await.unwrap_or(Err((Unread::Unreadable, None))) {
        Ok(answer) => return Ok(answer),
        Err(refused) => refused,
    };
    tracing::debug!(target: "source", lend = %name, ?why, "source: refused — the code not read now");
    let file = path.map_or("That file".into(), |p| p.to_string());
    Err(match why {
        Unread::NotListed => LendRefusal::Path.say(StatusCode::NOT_FOUND, format!("{file} isn't one of the files {by} shows. The list is what {by} shows.")),
        Unread::Held(held) => LendRefusal::Path.say(StatusCode::FORBIDDEN, format!("{file} isn't shown: {}.", unshown(held, by))),
        Unread::Folder(Refused::Elsewhere) => LendRefusal::fault(format!("{by}'s computer can't show code: showing it isn't available on Windows yet.")),
        Unread::Folder(_) | Unread::Unreadable => LendRefusal::fault(format!("{by}'s computer can't read {name}'s code now: its folder may have moved. {by} can show it again by sharing {name} again at a terminal.")),
    })
}

/// Why a listed file isn't shown, as its borrower reads it.
fn unshown(held: Held, by: &str) -> String {
    match held.why() {
        Some(Why::Binary) => "it's a picture or other binary file".into(),
        Some(Why::TooBig) => "it's too big to show".into(),
        Some(Why::Link) => "it's a link, which svrngs doesn't follow".into(),
        Some(Why::OtherName) => format!("it has another name on {by}'s computer"),
        None => "it isn't one of the files shown".into(),
    }
}

/// What `/v1/source` is asked: the group, the lender's key, the lend's name, and the file, none for the list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ask {
    namespace: String,
    key: String,
    name: String,
    path: Option<String>,
}

/// The route of lend `name`'s code, lent by `key` in group `namespace`; with `path`, one file's.
pub fn route(namespace: &str, key: &str, name: &LendName, path: Option<&SourcePath>) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("namespace", namespace)
        .append_pair("key", key)
        .append_pair("name", name.as_str());
    if let Some(path) = path {
        query.append_pair("path", path.as_str());
    }
    format!("{API_ROUTE}?{}", query.finish())
}

/// `GET /v1/source`: a lend's code in a group this computer stands in, read now from its lender's computer; each file of
/// a list with its own route.
pub(crate) async fn borrower(
    State(at): State<crate::node::Asking>,
    Query(q): Query<Ask>,
) -> Result<Response, Response> {
    let (groups, _) = crate::surface::held_in(&at, &q.namespace)?;
    let Some(person) = groups[0].1.get(&q.key).map(|m| m.person.to_string()) else {
        tracing::debug!(target: "source", key = q.key, "source: refused — the key stands in no group asked");
        return Err(LendRefusal::closed(
            "nobody in this group lends from that computer",
        ));
    };
    let name = LendName::parse(&q.name).map_err(|e| LendRefusal::bad_path(e.to_string()))?;
    let path = parsed(q.path.as_deref())?;
    let own = q.key == at.host.actor;
    tracing::debug!(target: "source", key = q.key, lend = %name, own, file = path.is_some(), "source: a lend's code asked, read here when it is this computer's own, else from its lender's computer");
    let listed = if own {
        let lend = crate::lend::read(&at.door.data_dir, &name).ok().flatten();
        let lend = lend.ok_or_else(|| {
            LendRefusal::Unlent.say(StatusCode::NOT_FOUND, "nothing is lent here by that name")
        })?;
        let yes = yes_of(&at.door.data_dir, &lend, &person)?;
        match answer(&name, yes, path, &person).await? {
            Answer::List(listed) => listed,
            file => return Ok(file.into_response()),
        }
    } else {
        let away = || {
            let words = format!("{person}'s computer didn't answer, so it may be off. The code is read from that computer while it's on: try again then.");
            LendRefusal::Away.say(StatusCode::BAD_GATEWAY, words)
        };
        let contact = at.host.contact(&q.key).ok_or_else(away)?;
        let mut asked = format!("/source/{name}");
        if let Some(path) = &path {
            let query = form_urlencoded::Serializer::new(String::new())
                .append_pair("path", path.as_str())
                .finish();
            asked = format!("{asked}?{query}");
        }
        let request = axum::http::Request::get(asked)
            .body(Default::default())
            .expect("a route and no header");
        let answered = at.host.transport.fetch(&contact, request).await;
        tracing::debug!(target: "source", key = q.key, lend = %name, status = ?answered.as_ref().map(|r| r.status().as_u16()), "source: its lender's computer asked, or it didn't answer");
        let answered = answered.map_err(|_| away())?;
        match relayed(answered.status(), answered.body(), path.is_some(), &person)? {
            Answer::List(listed) => listed,
            file => return Ok(file.into_response()),
        }
    };
    let mut told = serde_json::to_value(&listed).expect("a list serializes");
    told["person"] = person.into();
    for (shown, entry) in told["files"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .zip(&listed.files)
    {
        if entry.shown {
            shown["read"] = route(&q.namespace, &q.key, &name, Some(&entry.path)).into();
        }
    }
    Ok(Answer::List(listed)
        .into_response()
        .map(|_| axum::body::Body::from(told.to_string())))
}

/// A lender's answer parsed whole, its routes dropped, or its refusal re-said: never its headers or bytes passed on.
pub(super) fn relayed(
    status: StatusCode,
    body: &[u8],
    file: bool,
    person: &str,
) -> Result<Answer, Response> {
    let unrouted = |mut listed: Listed| {
        listed.files.iter_mut().for_each(|f| f.read = None);
        Answer::List(listed)
    };
    let read = match (status.is_success(), file) {
        (true, false) => serde_json::from_slice(body).map(unrouted).ok(),
        (true, true) => serde_json::from_slice(body).map(Answer::File).ok(),
        (false, _) => None,
    };
    let refused = serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .filter(|_| read.is_none());
    let said = refused.as_ref().and_then(|r| {
        Some((
            r["error"].as_str()?,
            LendRefusal::read(r["kind"].as_str()?.as_bytes())?,
        ))
    });
    tracing::debug!(target: "source", status = status.as_u16(), file, read = read.is_some(), refused = said.is_some(), "source: a lender's answer parsed as a list, a file or a refusal, else a fault");
    if let Some(read) = read {
        return Ok(read);
    }
    let Some((words, kind)) = said.filter(|_| status.is_client_error() || status.is_server_error())
    else {
        return Err(LendRefusal::fault(format!("{person}'s computer answered in a way svrngs can't read: it may run another version of svrngs. Try again later.")));
    };
    Err(kind.say(status_of(kind), words))
}

/// The status `/v1/source` answers a lender's refusal with, by its kind alone: never a status the lender chose.
fn status_of(kind: LendRefusal) -> StatusCode {
    match kind {
        LendRefusal::Closed
        | LendRefusal::Pass
        | LendRefusal::Unvouched
        | LendRefusal::Unasked
        | LendRefusal::Stopped
        | LendRefusal::Removed
        | LendRefusal::Ended
        | LendRefusal::Using => StatusCode::FORBIDDEN,
        LendRefusal::Unlent | LendRefusal::Path => StatusCode::NOT_FOUND,
        LendRefusal::Limit | LendRefusal::Share => StatusCode::TOO_MANY_REQUESTS,
        LendRefusal::Full => StatusCode::SERVICE_UNAVAILABLE,
        LendRefusal::Away => StatusCode::BAD_GATEWAY,
        LendRefusal::Fault => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
