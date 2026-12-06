// SPDX-License-Identifier: AGPL-3.0-or-later
//! A set's changes parsed against this copy's tables before cr-sqlite sees them (APP_STATE.md §4); only a [`Valid`]
//! merges, so all copies refuse alike.

use std::collections::BTreeMap;

use rusqlite::types::Value as Sql;

use crate::form::Table;

#[path = "change.rs"]
mod change;
pub(crate) use change::{BOUND, Change, cell, unpack};

/// The `cid` of a row's own change, its insert or delete, as cr-sqlite
/// names it (`vendor/cr-sqlite/core/rs/core/src/c.rs:10-11`).
pub(crate) const SENTINEL: &str = "-1";

/// A set's changes, each one its table can hold, and each one's key as
/// [`change::unpack`] read it, in their order: made only by [`fit`].
pub(crate) struct Valid(pub(crate) Vec<Change>, pub(crate) Vec<Vec<Sql>>);

/// Why a set's changes aren't ones every copy takes, in the words a page is
/// told when its own write would make one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("its changes aren't a set's")]
    Unread,
    #[error("it names the table {0}, which the app doesn't have")]
    NoTable(String),
    #[error("it names {0}, which isn't one of that table's columns")]
    NoColumn(String),
    #[error(
        "a key of {0} isn't one cr-sqlite reads back on another computer, as a BLOB key 128 to 255 bytes long isn't: key it by text, or by a BLOB of another length"
    )]
    Key(String),
    #[error(
        "{0} has been changed as many times as one value can be (2^53), so no other computer would take another change to it: write it in a new row instead"
    )]
    Versions(String),
    #[error("{0} is NOT NULL, and this gives it NULL")]
    Null(String),
    #[error(
        "{0} takes only a value of its declared type, which every computer keeps as written: write it as that type, or declare the column TEXT, INTEGER, REAL or BLOB to fit what it holds"
    )]
    Kind(String),
    #[error(
        "{0} holds more than {kb} KB, the most one value holds, so every row fits one read: keep it in parts, a row each in a table keyed by (id, n), or lend a program that keeps its own files",
        kb = crate::VALUE_MOST >> 10
    )]
    Long(String),
    #[error("{0} holds a file's name, as a column named file or ending in _file does: 64 lowercase hex, or null")]
    File(String),
}

/// Whether `column` names a file (APP_FILES.md §4): `file` or a name ending `_file`, any case. This rule's one home.
pub(crate) fn names_a_file(column: &str) -> bool {
    let c = column.to_ascii_lowercase();
    c == "file" || c.ends_with("_file")
}

/// Whether `v` is a file name in its one spelling, 64 lowercase hex, or null; iroh-blobs also reads base32, which would
/// give one file two values.
fn spelled(v: &Sql) -> bool {
    let hex = |t: &String| t.len() == 64 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    matches!(v, Sql::Null) || matches!(v, Sql::Text(t) if hex(t))
}

/// How a column keeps a value: its affinity or STRICT type (sqlite.org datatype3 §3.1); only values of its kind are
/// taken ([`fit`]), so copies end alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Integer,
    Real,
    Text,
    Blob,
    Any,
}

impl Kind {
    /// The kind of a column declared `declared` (STRICT where `strict`), by SQLite's rules in order; NUMERIC (as
    /// `DATE`, `BOOLEAN`) is an integer.
    pub(crate) fn of(declared: &str, strict: bool) -> Self {
        let t = declared.to_ascii_uppercase();
        let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
        match () {
            _ if strict && t == "ANY" => Self::Any,
            _ if has(&["INT"]) => Self::Integer,
            _ if has(&["CHAR", "CLOB", "TEXT"]) => Self::Text,
            _ if strict && t == "BLOB" => Self::Blob,
            _ if t.is_empty() || has(&["BLOB"]) => Self::Any,
            _ if has(&["REAL", "FLOA", "DOUB"]) => Self::Real,
            _ => Self::Integer,
        }
    }

    /// Whether the column keeps `v` as given, unconverted (key where `key`, STRICT where `strict`); a NaN float SQLite
    /// keeps as NULL.
    fn keeps(self, v: &Sql, (key, strict): (bool, bool)) -> bool {
        match (self, v) {
            (_, Sql::Real(r)) if r.is_nan() => false,
            (_, Sql::Null) | (Self::Any, _) => true,
            (Self::Integer, Sql::Integer(_)) | (Self::Real, Sql::Real(_)) => true,
            (Self::Text, Sql::Text(_)) | (Self::Blob, Sql::Blob(_)) => true,
            (_, Sql::Blob(_)) => !strict,
            (Self::Real, Sql::Integer(i)) => !key && i.unsigned_abs() <= 1 << 53,
            _ => false,
        }
    }
}

/// `bytes`, a set's changes, as ones `tables` hold, or why not: postcard's
/// whole, with nothing after.
pub(crate) fn parse(bytes: &[u8], tables: &BTreeMap<String, Table>) -> Result<Valid, Unfit> {
    let read = postcard::take_from_bytes::<Vec<Change>>(bytes).ok();
    let changes = read.filter(|(_, rest)| rest.is_empty()).ok_or(Unfit::Unread)?.0;
    fit(changes, tables)
}

/// `changes` as `tables` hold them, or the first unfit: unknown table or column, bad key, wrong kind, bound, even
/// causal length, NULL, size.
pub(crate) fn fit(changes: Vec<Change>, tables: &BTreeMap<String, Table>) -> Result<Valid, Unfit> {
    let mut keys = Vec::with_capacity(changes.len());
    for c in &changes {
        let t = tables.get(&c.table).ok_or_else(|| Unfit::NoTable(c.table.clone()))?;
        let (named, versions) = (|| format!("{}.{}", c.table, c.cid), 1..=BOUND);
        let column = c.cid == SENTINEL || t.columns.contains(&c.cid) && !t.key.contains(&c.cid);
        let key = unpack(&c.pk).filter(|k| k.len() == t.key.len());
        let size = match &c.val {
            Sql::Text(s) => s.len(),
            Sql::Blob(b) => b.len(),
            _ => 0,
        };
        let kept = |col: &String, v: &Sql, key: bool| t.kinds.get(col).is_some_and(|k| k.keeps(v, (key, t.strict)));
        let keyed = key
            .iter()
            .flat_map(|k| t.key.iter().zip(k))
            .map(|(col, v)| (col, v, true));
        let value = (c.cid != SENTINEL).then_some((&c.cid, &c.val, false));
        let cells: Vec<_> = keyed.chain(value).collect();
        let wrong = cells.iter().find(|(col, v, key)| !kept(col, v, *key));
        let unnamed = cells.iter().find(|(col, v, _)| names_a_file(col) && !spelled(v));
        let why = match key {
            _ if !column => Unfit::NoColumn(named()),
            None => Unfit::Key(c.table.clone()),
            _ if let Some((col, ..)) = wrong => Unfit::Kind(format!("{}.{col}", c.table)),
            _ if let Some((col, ..)) = unnamed => Unfit::File(format!("{}.{col}", c.table)),
            _ if size.max(c.pk.len()) > crate::VALUE_MOST => Unfit::Long(named()),
            _ if !versions.contains(&c.col_version) || !versions.contains(&c.cl) => Unfit::Versions(named()),
            _ if c.cid != SENTINEL && c.cl % 2 == 0 => Unfit::Unread,
            _ if c.val == Sql::Null && t.not_null.contains(&c.cid) => Unfit::Null(named()),
            Some(key) => {
                keys.push(key);
                continue;
            }
        };
        tracing::debug!(target: "state", table = c.table, cid = c.cid, col_version = c.col_version, cl = c.cl, %why, "state: a change no copy takes, so its set is refused for good");
        return Err(why);
    }
    Ok(Valid(changes, keys))
}
