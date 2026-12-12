// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the app contract marks deprecated, told so on each use, and who still uses it, counted here and sent nowhere
//! (INTERFACE §15.3).

use std::collections::BTreeMap;
use std::path::Path;

use axum::http::{header, HeaderMap, HeaderValue};
pub use svrngs_contract::DEPRECATED;

/// Where the uses are counted, in the data directory.
const FILE: &str = "going.json";

/// The guide's "What's going", the migration each piece's `Link` names (RFC 9745 §3).
const NOTE: &str =
    "<https://github.com/alexsbryan/svrngs/blob/main/docs/guide/build.md#whats-going>; rel=\"deprecation\"";

/// Uses of each piece going, by who used it: how many, and the last, Unix seconds.
pub type Uses = BTreeMap<String, BTreeMap<String, (u64, i64)>>;

/// The mark of `piece`, as `<METHOD> <path>` or a header's name: the piece, its day and its migration; none if not going.
pub fn of(piece: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    DEPRECATED.iter().find(|(going, ..)| *going == piece)
}

/// `headers` told their piece is going, since the day `since`, and where to read how to move; `Sunset` waits for a
/// named major.
pub fn told(headers: &mut HeaderMap, since: &str) {
    let start = chrono::NaiveDateTime::parse_from_str(&format!("{since}T00:00"), "%Y-%m-%dT%H:%M");
    let at = start.map(|d| format!("@{}", d.and_utc().timestamp()));
    if let Some(at) = at.ok().and_then(|at| HeaderValue::from_str(&at).ok()) {
        headers.insert("deprecation", at);
    }
    headers.append(header::LINK, HeaderValue::from_static(NOTE));
}

/// The uses counted in `dir`, none where none are; why not where the file can't be read.
pub fn read(dir: &Path) -> Result<Uses, String> {
    Ok(crate::declared::read_json(&dir.join(FILE))?.unwrap_or_default())
}

/// Each use counted in `dir`, by piece and who, with its migration, as the home page shows it; why not if unreadable.
pub fn shown(dir: &Path) -> Result<Vec<serde_json::Value>, String> {
    let mut rows = Vec::new();
    for (piece, by) in read(dir)? {
        let migration = of(&piece).map(|(.., migration)| *migration);
        for (by, (uses, last)) in by {
            rows.push(serde_json::json!({ "piece": piece, "by": by, "uses": uses, "last": last, "migration": migration }));
        }
    }
    Ok(rows)
}

/// `piece` used by `by` at `now`, counted in `dir`; two uses at once may count as one, each writing the file whole.
pub fn count(dir: &Path, piece: &str, by: &str, now: Option<i64>) {
    let counted = read(dir).and_then(|mut uses| {
        let now = now.ok_or("this computer's clock can't be read")?;
        let of = uses.entry(piece.into()).or_default();
        let (n, last) = of.entry(by.into()).or_default();
        (*n, *last) = (*n + 1, now);
        let bytes = serde_json::to_vec(&uses).map_err(|e| e.to_string())?;
        let wrote = crate::declared::write_whole(&dir.join(FILE), &bytes);
        wrote.map_err(|(f, e)| format!("{}: {e}", f.display()))
    });
    tracing::debug!(target: "going", piece, by, ?counted, "going: a piece the contract marks deprecated was used, and counted or why not");
}

#[cfg(test)]
mod tests;
