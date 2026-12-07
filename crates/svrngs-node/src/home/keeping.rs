// SPDX-License-Identifier: AGPL-3.0-or-later
//! Keep's routes for the home page and the `svrngs` command; each edits the person's intent via one controller
//! ([`crate::keep::mine`]) off the runtime.

use std::num::NonZeroU16;
use std::path::PathBuf;

use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use svrngs_keeper::given;

use crate::door::LendRefusal;
use crate::keep::mine::{Action, Asked, Keep};
use crate::lend::LendName;
use crate::node::Asking;
use crate::plan::{self, KeepAsk, KeepRuns as Runs};

/// The home page's routes (`page`), or the command's.
pub(crate) fn router(page: bool) -> Router<Asking> {
    match page {
        true => Router::new()
            .route("/run", get(rows).post(run_page))
            .route("/run/action", post(act))
            .route("/run/rules", post(rules_page))
            .route("/run/lending", post(lending)),
        false => Router::new()
            .route(plan::KEEP_ROUTE, post(run_asked))
            .route(plan::RULES_ROUTE, post(rules_asked)),
    }
}

/// `f` done with this computer's Keep, off the async runtime; or why
/// there is none to do it with.
async fn with_keep<T: Send + 'static>(
    at: &Asking,
    f: impl FnOnce(&Keep) -> Result<T, String> + Send + 'static,
) -> Result<Json<T>, Response> {
    let keep = at.keep.clone();
    let done = tokio::task::spawn_blocking(move || match &*keep {
        Ok(keep) => f(keep),
        Err(why) => {
            tracing::debug!(target: "keep", why, "keep: refused — no controller here");
            Err(plan::RUN_NOT_HERE.into())
        }
    });
    let done = done.await.unwrap_or_else(|e| Err(e.to_string()));
    done.map(Json).map_err(LendRefusal::closed)
}

/// A name as Keep names a program, or why it can't be one.
fn named(name: &str) -> Result<crate::keep::Name, String> {
    crate::keep::Name::new(name).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToRun {
    name: LendName,
    port: NonZeroU16,
    folder: String,
    command: String,
    /// The person's yes to starting it before anyone logs in (Linux).
    #[serde(default)]
    boot: bool,
}

async fn run_page(
    State(at): State<Asking>,
    Json(ask): Json<ToRun>,
) -> Result<Json<String>, Response> {
    let asked = KeepAsk {
        name: ask.name.to_string(),
        port: ask.port,
        runs: Runs::Line {
            command: ask.command,
            folder: ask.folder,
        },
        at_boot: ask.boot,
    };
    run(&at, asked, "press Start").await
}

async fn run_asked(
    State(at): State<Asking>,
    Json(asked): Json<KeepAsk>,
) -> Result<Json<String>, Response> {
    run(&at, asked, "run this again").await
}

/// Run: what was asked read into what Keep runs, checked ([`given::check`]: no shell, nothing in a synced folder, its
/// person's own), kept, verified.
async fn run(at: &Asking, asked: KeepAsk, then: &'static str) -> Result<Json<String>, Response> {
    let synced = crate::folder::synced(&at.door.data_dir).map_err(LendRefusal::closed)?;
    with_keep(at, move |keep| {
        let name = named(&asked.name)?;
        let port = asked.port.get();
        let check = |words, folder: PathBuf| {
            let synced: Vec<PathBuf> = synced.iter().map(PathBuf::from).collect();
            let path = svrngs_keeper::systemd::captured_path();
            let account = given::Account::read().map_err(|e| e.to_string())?;
            given::check(words, &folder, &synced, &path, &account).map_err(|e| e.to_string())
        };
        let runs = match asked.runs {
            Runs::Line { command, folder } => {
                let home =
                    std::env::var_os("HOME").ok_or("HOME is not set, so ~ means no folder")?;
                let (words, folder) = given::from_line(&command, &folder, home.as_ref(), port)
                    .map_err(|e| e.to_string())?;
                Asked::Command(check(words, folder)?)
            }
            Runs::Words {
                argv,
                folder,
                argv0,
            } => {
                let mut given = check(argv, folder)?;
                given.argv0 = argv0.unwrap_or(given.argv0);
                Asked::Command(given)
            }
            Runs::Card { text } => {
                Asked::Card(crate::keep::Card::parse(&text).map_err(|e| e.to_string())?)
            }
        };
        keep.run(&name, port, runs, asked.at_boot, then)
    })
    .await
}

async fn act(
    State(at): State<Asking>,
    Json((name, action)): Json<(LendName, Action)>,
) -> Result<Json<()>, Response> {
    with_keep(&at, move |keep| keep.act(&named(name.as_str())?, action)).await
}

/// `[name, rules]`: rules for a program svrngs runs, in the person's words, read by one parser (svrngs-keeper rules.rs
/// `Change`); refusals reach the page
async fn rules(
    at: &Asking,
    (name, rules): (String, plan::Rules),
) -> Result<Json<(String, String)>, Response> {
    with_keep(at, move |keep| {
        let change = crate::keep::mine::change(&rules)?;
        keep.rules(&named(&name)?, &change)
    })
    .await
}

async fn rules_page(
    State(at): State<Asking>,
    Json(asked): Json<(String, plan::Rules)>,
) -> Result<Json<String>, Response> {
    rules(&at, asked).await.map(|Json((_, after))| Json(after))
}

async fn rules_asked(
    State(at): State<Asking>,
    Json(asked): Json<(String, plan::Rules)>,
) -> Result<Json<(String, String)>, Response> {
    rules(&at, asked).await
}

/// What svrngs keeps running here, and whether its person lends from this
/// computer, so the page draws the switch as it is.
async fn rows(State(at): State<Asking>) -> Result<Json<serde_json::Value>, Response> {
    let rows = with_keep(&at, |keep| keep.rows()).await?;
    let lending = crate::custody::run::lending(&at.door.data_dir);
    Ok(Json(
        serde_json::json!({ "rows": rows.0, "lending": lending }),
    ))
}

/// The home page's box for groups' apps turned on or off, the intent custody reads; refused, the page says why
/// and what to do.
async fn lending(State(at): State<Asking>, Json(on): Json<bool>) -> Result<Json<()>, Response> {
    let done = crate::custody::run::lend_from_here(&at.door.data_dir, on);
    done.map(Json).map_err(|why| {
        LendRefusal::fault(format!(
            "Lending from this computer was not turned {}: svrngs could not write {why}. Check that svrngs can write to its own folder, then try again.",
            if on { "on" } else { "off" }
        ))
    })
}
