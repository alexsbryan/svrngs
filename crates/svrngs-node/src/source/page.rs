// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's code on its lender's page: what stands, a folder's list, each press by the token of the list seen; the yes
//! is disk.rs `said_yes`.

use std::path::Path;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::disk::{self, Standing};
use super::{held, listed, token, Refused, Walked};
use crate::door::{refuse, refuse_at, refuse_with, Kind};
use crate::lend::{self, Lend, LendName};
use crate::node::Asking;

/// Where the lender's page reads a lend's code and presses on it.
pub const ROUTE: &str = "/code";

/// The lend a read is of.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Of {
    lend: LendName,
}

/// A press on a lend's code, each yes by the token of what its lender saw, so a list changed since shows nothing.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Press {
    /// The list of the folder typed.
    Look(String),
    /// Show the folder's list, as seen by its token.
    Yes {
        folder: String,
        token: String,
    },
    /// Show the files added since, as seen by their token.
    Files(String),
    /// Show it to the groups added since, as seen by their token.
    Groups(String),
    Stop,
    /// Drop what an agent's share proposed.
    NotNow,
}

/// What the lender's page sends: the lend, and the press.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pressed {
    lend: LendName,
    to: Press,
}

/// `work` on a blocking thread, as a walk of a folder is.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Response> + Send + 'static,
) -> Result<T, Response> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(refuse(Kind::Fault, "svrngs couldn't read the folder")))
}

/// Lend `name`, if its code is asked about at all (`askable`); else the refusal.
fn askable(data_dir: &Path, name: &LendName) -> Result<Lend, Response> {
    let lend = lend::read(data_dir, name).ok().flatten();
    lend.filter(super::askable).ok_or_else(|| {
        tracing::debug!(target: "source", lend = %name, "source: refused — no lend here whose code is asked about");
        let words = format!("{name} isn't a program lent from a port here, so it has no code of yours to show.");
        refuse(Kind::Unlent, words)
    })
}

/// `GET /code?lend=`: what stands of a lend's code, shown or not; where not, the folder suggested, if one passes; `null`
/// where it is never asked about.
pub(crate) async fn stands(
    State(at): State<Asking>,
    Query(Of { lend }): Query<Of>,
) -> Result<Response, Response> {
    let (dir, home) = (at.door.data_dir.clone(), crate::folder::home());
    // A lend whose code is never asked about has no part on its page.
    let Ok(lend) = askable(&dir, &lend) else {
        return Ok(Json(Value::Null).into_response());
    };
    if lend.terms.source.is_some() {
        let said = blocking(move || {
            Ok(shown(
                &dir,
                home.as_deref(),
                &lend,
                disk::standing(&dir, &lend),
            ))
        })
        .await?;
        return Ok(Json(json!({ "shown": said })).into_response());
    }
    let port = lend.port().map_or(0, |p| p.get());
    let read = at.host.transport.answering(lend.raw(), port, None).await;
    let answers: Vec<_> = read
        .map(|a| a.shown.into_iter().map(|(_, s)| s).collect())
        .unwrap_or_default();
    // A folder refused at the yes is never suggested, as at the terminal.
    let suggested = blocking(move || {
        let folder = disk::suggested(&answers, home.as_deref());
        let passes = folder.filter(|f| disk::looked(&dir, f, home.as_deref(), &lend.name).is_ok());
        Ok(passes.map(|f| disk::shown(&f, home.as_deref())))
    });
    let suggested = suggested.await?;
    tracing::debug!(target: "source", ?suggested, "source: a lend's code not shown, a folder suggested where one passes");
    Ok(Json(json!({ "suggested": suggested })).into_response())
}

/// What stands of `lend`'s code, shown, as its page says it: whose, from where, the files, what waits, and each token.
fn shown(dir: &Path, home: Option<&Path>, lend: &Lend, stood: Standing) -> Value {
    let Standing {
        yes,
        walked,
        waiting,
        unoffered,
        unasked,
    } = stood;
    let name = &lend.name;
    let folder = yes
        .as_ref()
        .map_or("its folder".into(), |y| disk::shown(&y.folder, home));
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let (files, held) = match (&yes, &walked) {
        (Some(yes), Ok(walked)) => (listed(yes, walked).0, said(walked).1),
        _ => Default::default(),
    };
    let refused = walked.err().map(|why| match why {
        Refused::Replaced => why.said(&folder, name),
        _ => format!("svrngs can't read {folder} now, so nobody can read {name}'s code: it may have moved. Stop showing it, then show it from where it is now."),
    });
    let (at, id) = yes
        .as_ref()
        .map_or((Path::new(""), (0, 0)), |y| (&y.folder, (y.dev, y.ino)));
    let tokens = [
        token(at, id, &waiting.iter().collect::<Vec<_>>(), &[]),
        token(at, id, &[], &unasked.iter().collect::<Vec<_>>()),
    ];
    json!({
        "folder": folder,
        "groups": crate::group::names(dir, ids.iter().filter(|id| !unasked.contains(id))),
        "files": files.into_iter().filter(|f| f.shown).collect::<Vec<_>>(),
        "held": held,
        "waiting": waiting,
        "unoffered": unoffered.map(|why| why.said(&folder, name)),
        "unasked": crate::group::names(dir, &unasked),
        "tokens": tokens,
        "refused": refused,
    })
}

/// What `walked` would show, each file with its size and when it changed, and what it holds back, with why.
fn said(walked: &Walked) -> (Value, Vec<(String, String)>) {
    let files = walked.shown().0.into_iter();
    let files = files.map(|f| json!({ "path": f.path, "bytes": f.bytes, "changed": f.changed }));
    let held = held(walked)
        .into_iter()
        .map(|(n, h)| (n, h.said()))
        .collect();
    (files.collect(), held)
}

/// `POST /code`: a press on a lend's code; a list, or done with no content, or refused in words.
pub(crate) async fn press(
    State(at): State<Asking>,
    Json(Pressed { lend, to }): Json<Pressed>,
) -> Result<Response, Response> {
    let (dir, home) = (at.door.data_dir.clone(), crate::folder::home());
    let lend = askable(&dir, &lend)?;
    tracing::debug!(target: "source", lend = %lend.name, ?to, "source: its lender pressed on its code");
    blocking(move || pressed(&dir, home.as_deref(), &lend, to)).await
}

/// The press `to` on `lend`'s code, its walks and writes on this blocking thread.
fn pressed(dir: &Path, home: Option<&Path>, lend: &Lend, to: Press) -> Result<Response, Response> {
    let name = &lend.name;
    let done = match to {
        Press::Look(typed) => return Ok(Json(list(dir, home, lend, &typed)?.1).into_response()),
        Press::Yes { folder, token } => {
            let ((at, id, walked), seen) = list(dir, home, lend, &folder)?;
            if seen["token"] != token {
                return Err(changed(seen));
            }
            disk::said_yes(dir, lend, (at, id), &walked)
        }
        Press::Files(token) => widened(dir, lend, &token, true)?,
        Press::Groups(token) => widened(dir, lend, &token, false)?,
        Press::Stop => disk::stop(dir, name),
        // Nothing proposed is already what Not now asks for.
        Press::NotNow => disk::unpropose(dir, name).map(|_| true),
    };
    tracing::debug!(target: "source", lend = %name, done = ?done.as_ref().ok(), "source: a press on its code kept, or not");
    match done {
        Ok(true) => Ok(StatusCode::NO_CONTENT.into_response()),
        Ok(false) => Err(refuse(Kind::Unlent, "you lend nothing by that name")),
        Err(e) => {
            tracing::warn!(target: "source", lend = %name, error = %e, "source: refused — a press on its code not kept");
            Err(refuse(
                Kind::Fault,
                format!("svrngs couldn't keep that: {e}"),
            ))
        }
    }
}

/// A folder looked through: itself whole, which one it is, and its walk.
type Looked = (std::path::PathBuf, (u64, u64), Walked);

/// The folder `typed` looked through for `lend`, as at the terminal, and its list as the page shows it, with its token.
fn list(
    dir: &Path,
    home: Option<&Path>,
    lend: &Lend,
    typed: &str,
) -> Result<(Looked, Value), Response> {
    let asked = disk::expanded(typed.trim(), home);
    let (folder, id, walked) = disk::looked(dir, &asked, home, &lend.name).map_err(|why| {
        refuse_at(
            Kind::Closed,
            StatusCode::BAD_REQUEST,
            why.said(&disk::shown(&asked, home), &lend.name),
        )
    })?;
    let (files, held) = said(&walked);
    let shown: Vec<_> = walked.shown().0.into_iter().map(|f| &f.path).collect();
    let ids = lend.terms.audience.ids().unwrap_or_default();
    let token = token(&folder, id, &shown, &ids.iter().collect::<Vec<_>>());
    let seen = json!({ "folder": disk::shown(&folder, home), "files": files, "held": held, "token": token });
    Ok(((folder, id, walked), seen))
}

/// A list changed while its lender read it: nothing shown, and the list now in its place.
fn changed(list: Value) -> Response {
    tracing::debug!(target: "source", "source: refused — the list changed while its lender read it");
    let words = "The folder changed while you read the list. Here it is again.";
    let mut said = refuse_with(Kind::Closed, json!({ "error": words, "list": list }));
    *said.status_mut() = StatusCode::CONFLICT;
    said
}

/// `lend`'s yes widened to the files added since (`files`), or the groups, as seen by `token`; refused where they
/// changed since.
fn widened(
    dir: &Path,
    lend: &Lend,
    seen: &str,
    files: bool,
) -> Result<Result<bool, lend::LendError>, Response> {
    let stood = disk::standing(dir, lend);
    let (Some(mut yes), Some(code)) = (stood.yes, lend.terms.source) else {
        return Err(refuse_at(
            Kind::Path,
            StatusCode::NOT_FOUND,
            format!("{}'s code isn't shown now.", lend.name),
        ));
    };
    let (waiting, unasked) = match files {
        true => (stood.waiting, Vec::new()),
        false => (Vec::new(), stood.unasked),
    };
    let named = (
        waiting.iter().collect::<Vec<_>>(),
        unasked.iter().collect::<Vec<_>>(),
    );
    if token(&yes.folder, (yes.dev, yes.ino), &named.0, &named.1) != seen {
        tracing::debug!(target: "source", lend = %lend.name, files, "source: refused — what waits changed while its lender read it");
        let words = "What waits changed while you read it. Here it is again.";
        return Err(refuse_at(Kind::Closed, StatusCode::CONFLICT, words));
    }
    yes.files.extend(waiting);
    yes.groups.extend(unasked);
    Ok(disk::keep(dir, &lend.name, &yes, code.since))
}
