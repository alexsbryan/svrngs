// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a `schema.sql` may make (APP_STATE.md §4; MAGNETS_BUILD S5): one decider for `svrngs check` and `Db::open`; no
//! schema expression runs on a copy.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc;

use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OptionalExtension as _};

use crate::form::{Table, quoted};
use crate::sync::rows;
use crate::{Open, Refused, fault, internal, parse, schema_rule, tables_of};

/// Why a `schema.sql` makes no database, a closed set (AGENTS 9): what stopped it, why, and the fix
/// (`magnets-spikes/README.md`, S5).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unmade {
    #[error(
        "The table {0} has no primary key, or its key can be NULL, and each computer in your group finds a row by its key. To fix it, give {0} a key that can't be NULL, such as `id TEXT PRIMARY KEY NOT NULL`: `INTEGER PRIMARY KEY` needs NOT NULL too."
    )]
    NoKey(String),
    #[error(
        "Part of the primary key of {0} can be NULL, and each computer in your group finds a row by its whole key. To fix it, make each column of the key NOT NULL."
    )]
    PartKey(String),
    #[error(
        "The table {0} has a UNIQUE column or index besides its primary key, and two computers writing apart can't keep a value unique between them. To fix it, drop the UNIQUE, or make that column the key."
    )]
    Unique(String),
    #[error(
        "The table {0} has a foreign key (REFERENCES), and a row can reach a computer before the row it points to. To fix it, keep the column but drop its REFERENCES, and have your page check that the row is there as it reads."
    )]
    Foreign(String),
    #[error(
        "The table {0} has a NOT NULL column with no DEFAULT, and a computer on an earlier version of your app makes rows without that column. To fix it, give the column a DEFAULT, or let it be NULL."
    )]
    NoDefault(String),
    #[error(
        "The table {0} has the word autoincrement in it, in a name or a comment, and cr-sqlite refuses a table with that word. To fix it, rename the column, or take the word out of the comment."
    )]
    Word(String),
    #[error(
        "The table {0} can't be kept in your group's database, and svrngs has no words for why yet. cr-sqlite says: {1}"
    )]
    Shape(String, String),
    #[error(
        "schema.sql says AUTOINCREMENT, and two computers would give two rows the same number. To fix it, key a row by what it is, or by an ID your page makes, such as `crypto.randomUUID()`."
    )]
    Autoincrement,
    #[error(
        "schema.sql asks SQLite for {0}, and schema.sql may only make tables and indexes, in names that don't begin with sqlite_, crsql or svrngs_. To fix it, take that statement out, and do its work in your page."
    )]
    Statement(String),
    #[error(
        "The primary key of {0} compares text as {1}, so 'Cat' written on one computer and 'cat' on another land in one row on each, with different values, and the computers never agree. To fix it, drop COLLATE from the key, and keep the text in the case you compare it in, such as lower case."
    )]
    Folded(String, String),
    #[error(
        "In {0}, person_key {1}. A table whose key begins with person_key keeps each row its own person's, and svrngs reads whose a row is by that column's exact text. To fix it, make it `person_key TEXT NOT NULL`, first in the PRIMARY KEY of a STRICT table."
    )]
    PersonKey(String, &'static str),
    #[error(
        "schema.sql drops or changes {0}, which the version it follows has, and a schema only grows: every computer of your group keeps what it holds of {0}. To fix it, keep {0} as it was, in its place, and add a new column after the table's last one for what changed."
    )]
    Changed(String),
    #[error(
        "schema.sql adds {0} as NOT NULL, with a DEFAULT, or in the key, and a page on the version it follows still writes rows without it. To fix it, add {0} as a plain column that can be NULL, with no DEFAULT, outside the key."
    )]
    Added(String),
    #[error(
        "{0}, and every computer of your group would work it out for each row it writes or takes, so schema.sql only declares. To fix it, {1}."
    )]
    Runs(String, &'static str),
    #[error(
        "In {0}, {1}, and svrngs keeps only tables with a rowid, of columns a write fills, so every later version of your app reads each row alike. To fix it, take out WITHOUT ROWID and GENERATED: the primary key still finds each row, and your page can work out a value as it writes."
    )]
    Unplain(String, String),
    #[error(
        "SQLite says {0}: a table or an index has at most {n} columns, so each row of it fits one read of your page. To fix it, split the table, and keep the rest in a second table keyed by the same id.",
        n = crate::COLUMNS_MOST
    )]
    Wide(String),
    #[error("In {0}, {1} names a file and holds its name as text. To fix it, declare it `{1} TEXT`, or rename it.")]
    File(String, String),
    #[error("The schema.sql it follows makes no database either: {0}")]
    Follows(String),
}

/// A refusal of the table it is given.
type Said = fn(String) -> Unmade;

/// cr-sqlite's six table refusals by their text (`tableinfo.rs:1044-1106`); AUTOINCREMENT never reaches it, refused
/// first via `sqlite_sequence`.
const SHAPES: [(&str, Said); 6] = [
    ("no primary key or primary key is nullable", Unmade::NoKey),
    ("composite primary key part of which is nullable", Unmade::PartKey),
    ("unique indices besides", Unmade::Unique),
    ("checked foreign key", Unmade::Foreign),
    ("NOT NULL column without a DEFAULT", Unmade::NoDefault),
    ("auto-increment", Unmade::Word),
];

/// `schema` made on a fresh cr-sqlite `conn`: applied under its authorizer, tables made CRRs, limits held. A refusal
/// may end the caller's transaction.
pub(crate) fn made(conn: &mut Connection, schema: &str) -> Result<BTreeMap<String, Table>, Refused> {
    let (said, heard) = mpsc::channel();
    let ruled = move |ctx: AuthContext<'_>| {
        let ruled = schema_rule(ctx);
        let unmade = match ctx.action {
            AuthAction::CreateTable {
                table_name: "sqlite_sequence",
            } => Unmade::Autoincrement,
            AuthAction::Function { function_name } => Unmade::Runs(
                format!("schema.sql calls {function_name}"),
                "write a plain value, and work out anything else in your page",
            ),
            other => Unmade::Statement(format!("{other:?}")),
        };
        let _ = (ruled == Authorization::Deny).then(|| said.send(unmade));
        ruled
    };
    conn.authorizer(Some(ruled)).map_err(fault)?;
    let applied = conn.execute_batch(schema);
    conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .map_err(fault)?;
    let unrun = |e: rusqlite::Error| match e.to_string() {
        wide if wide.starts_with("too many columns") => Refused::Schema(Unmade::Wide(wide)),
        e => Refused::Malformed(format!("schema.sql: {e}")),
    };
    applied.map_err(|e| heard.try_iter().next().map_or_else(|| unrun(e), Refused::Schema))?;
    let tables = tables_of(conn)?;
    for t in tables.keys() {
        let Err(e) = conn.query_row("SELECT crsql_as_crr(?1)", [t], |_| Ok(())) else {
            continue;
        };
        let (text, t) = (e.to_string(), t.clone());
        let shape = SHAPES.iter().find(|(said, _)| text.contains(said));
        tracing::debug!(target: "state", table = t, text, known = shape.is_some(), "state: a table of schema.sql refused by cr-sqlite, in words of svrngs's where it knows the text");
        return Err(Refused::Schema(
            shape.map_or(Unmade::Shape(t.clone(), text), |(_, s)| s(t)),
        ));
    }
    tables.keys().try_for_each(|t| limits(conn, t))?;
    Ok(tables)
}

/// svrngs's own limits on table `t` (MAGNETS_BUILD S5; APP_STATE §4): BINARY key, typed `person_key`, rowid, no CHECK
/// or expression, literal DEFAULTs.
fn limits(conn: &Connection, t: &str) -> Result<(), Refused> {
    let plain = "SELECT CASE WHEN l.wr THEN 'the table is WITHOUT ROWID' ELSE \
        (SELECT c.name || ' is GENERATED' FROM pragma_table_xinfo(?1) c WHERE c.hidden > 1) END FROM pragma_table_list(?1) l";
    let unplain: Option<String> = conn.query_row(plain, [t], |r| r.get(0)).map_err(fault)?;
    let folded = "SELECT x.coll FROM pragma_index_list(?1) l, pragma_index_xinfo(l.name) x \
        WHERE l.origin = 'pk' AND x.key AND x.coll NOT LIKE 'binary'";
    let folded: Option<String> = conn.query_row(folded, [t], |r| r.get(0)).optional().map_err(fault)?;
    let keyed = "SELECT c.pk, c.type LIKE 'text', l.strict FROM pragma_table_xinfo(?1) c, pragma_table_list(?1) l \
        WHERE lower(c.name) = 'person_key'";
    let keyed = conn.query_row(keyed, [t], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?)));
    let off = match keyed.optional().map_err(fault)? {
        Some((pk, ..)) if pk != 1 => Some("isn't first in its primary key"),
        Some((_, false, _)) => Some("isn't TEXT"),
        Some((.., false)) => Some("is in a table that isn't STRICT"),
        _ => None,
    };
    let insert = format!("EXPLAIN INSERT INTO \"{}\" DEFAULT VALUES", t.replace('"', "\"\""));
    let halts = rows(conn, &insert, [], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(2)?)));
    let check = ("Halt".into(), i64::from(rusqlite::ffi::SQLITE_CONSTRAINT_CHECK));
    let checked = halts.map_err(fault)?.contains(&check);
    let checked = checked.then(|| format!("The table {t} has a CHECK"));
    let index = "SELECT 'The index ' || l.name || iif(l.partial, ' has a WHERE', ' orders an expression') \
        FROM pragma_index_list(?1) l \
        WHERE l.partial OR EXISTS (SELECT 1 FROM pragma_index_xinfo(l.name) x WHERE x.key AND x.cid < 0)";
    let index: Option<String> = conn.query_row(index, [t], |r| r.get(0)).optional().map_err(fault)?;
    let each = "SELECT name, type, dflt_value FROM pragma_table_xinfo(?1)";
    let each: Vec<Declared> = rows(conn, each, [t], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(fault)?;
    let unvalued = (each.iter()).find(|(.., d)| d.as_ref().is_some_and(|d| !literal(d) || d.len() > crate::VALUE_MOST));
    let unvalued = unvalued.map(|(c, ..)| format!("In {t}, the DEFAULT of {c} isn't one short value"));
    let unfiled = (each.iter()).find(|(c, kind, _)| parse::names_a_file(c) && !kind.eq_ignore_ascii_case("text"));
    tracing::debug!(target: "state", table = t, ?unplain, ?folded, off, ?checked, ?index, ?unvalued, ?unfiled, "state: a table held to svrngs's limits, a rowid table of plain columns with no CHECK and each DEFAULT one value, its key compared as BINARY, its person_key TEXT first in the key of a STRICT table, each file column TEXT, and each index of columns with no WHERE");
    let runs = [
        (checked, "take the CHECK out, and check the value in your page"),
        (index, "index columns, keeping a worked-out value in its own column"),
        (unvalued, "write a number, a 'string', x'…' bytes or NULL"),
    ];
    let runs = (runs.into_iter()).find_map(|(what, fix)| what.map(|w| Unmade::Runs(w, fix)));
    let unmade = (unplain.map(|u| Unmade::Unplain(t.into(), u)))
        .or(folded.map(|c| Unmade::Folded(t.into(), c)))
        .or(off.map(|o| Unmade::PersonKey(t.into(), o)))
        .or(unfiled.map(|(c, ..)| Unmade::File(t.into(), c.clone())))
        .or(runs);
    unmade.map_or(Ok(()), |u| Err(Refused::Schema(u)))
}

/// A column as SQLite keeps its declaration: its name, type and DEFAULT.
type Declared = (String, String, Option<String>);

/// Whether a DEFAULT's words (`dflt_value`) are one value as written: a number, a 'string', x'…' bytes or NULL.
/// Anything else is an expression.
fn literal(words: &str) -> bool {
    let quoted = |w: &str| {
        let inside = w.strip_prefix('\'').and_then(|w| w.strip_suffix('\''));
        inside.is_some_and(|i| !i.replace("''", "").contains('\''))
    };
    let number = words.strip_prefix(['-', '+']).unwrap_or(words);
    let number = number.starts_with(|c: char| c.is_ascii_digit() || c == '.') && number.parse::<f64>().is_ok();
    number || quoted(words) || words.strip_prefix(['x', 'X']).is_some_and(quoted) || words.eq_ignore_ascii_case("null")
}

/// Each app column (`table.column`) and each table's key order, as the pragmas give them: what a later version must
/// keep, read by [`follows`].
type Columns = BTreeMap<String, (String, bool)>;

fn columns(conn: &Connection) -> Result<Columns, Refused> {
    let each = "SELECT t.name, t.name || '.' || c.name, \
        json_array(lower(c.type), c.\"notnull\", c.pk, c.cid, c.dflt_value, c.hidden, l.strict, l.wr), \
        c.\"notnull\" OR c.dflt_value IS NOT NULL OR c.pk > 0 \
        FROM sqlite_master AS t, pragma_table_xinfo(t.name) AS c, pragma_table_list(t.name) AS l WHERE t.type = 'table' \
        UNION ALL SELECT t.name, 'the primary key of ' || t.name, (SELECT json_group_array(json_array(l.origin, x.name, x.desc, x.coll)) \
        FROM pragma_index_list(t.name) AS l, pragma_index_xinfo(l.name) AS x WHERE l.origin <> 'c' AND x.key), 0 \
        FROM sqlite_master AS t WHERE t.type = 'table'";
    let read = rows(conn, each, [], |r| {
        Ok((r.get::<_, String>(0)?, (r.get(1)?, (r.get(2)?, r.get(3)?))))
    });
    Ok(read
        .map_err(fault)?
        .into_iter()
        .filter(|(t, _)| !internal(t))
        .map(|(_, c)| c)
        .collect())
}

/// `schema` as `svrngs check` reads it: each table, whether owned, its file columns, made on a scratch database;
/// refused unless it only adds to `was`.
pub fn check(schema: &str, was: Option<&str>) -> Result<Vec<(String, bool, Vec<String>)>, Refused> {
    let (_, now, tables) = scratch(schema)?;
    let earlier = |r: Refused| Refused::Schema(Unmade::Follows(r.to_string()));
    was.map(|was| follows(&scratch(was).map_err(earlier)?.1, &now))
        .transpose()?;
    let each = |(t, table): (&String, &Table)| (t.clone(), table.owned(), table.files());
    Ok(tables.iter().map(each).collect())
}

/// Whether `now` only adds to `was` (APP_STATE §4 "It only adds"): nullable, default-free, non-key columns only; per
/// Corrosion's `schema.rs:433-558`.
fn follows((was, held): &Shape, (now, texts): &Shape) -> Result<(), Refused> {
    let tables: BTreeSet<_> = was.keys().filter_map(|c| c.split_once('.').map(|(t, _)| t)).collect();
    let in_was = |c: &String| c.split_once('.').is_some_and(|(t, _)| tables.contains(t));
    let changed = was
        .iter()
        .find(|(c, (kept, _))| now.get(*c).is_none_or(|(n, _)| n != kept));
    let index = (held.iter()).find(|(n, t)| t.0 == "index" && texts.get(*n).is_some_and(|m| m != *t));
    let added = now
        .iter()
        .find(|(c, (_, held))| *held && in_was(c) && !was.contains_key(*c));
    tracing::debug!(target: "state", changed = ?changed.map(|c| c.0), index = ?index.map(|i| i.0), added = ?added.map(|c| c.0), "state: a schema.sql held to only adding to the version it follows");
    let unmade = (added.map(|(c, _)| Unmade::Added(c.clone())))
        .or((changed.map(|(c, _)| c).or(index.map(|(n, _)| n))).map(|c| Unmade::Changed(c.clone())));
    unmade.map_or(Ok(()), |u| Err(Refused::Schema(u)))
}

/// The text of each of the app's tables and indexes, by name, as
/// `sqlite_master` keeps it, with its kind and, for an index, its key
/// columns' collations.
type Texts = BTreeMap<String, (String, String, Option<String>)>;

/// What [`follows`] compares of a schema.
type Shape = (Columns, Texts);

fn texts(conn: &Connection) -> Result<Texts, Refused> {
    let each = "SELECT m.name, m.type, m.tbl_name, m.sql, (SELECT group_concat(x.coll) FROM pragma_index_xinfo(m.name) x WHERE x.key) \
        FROM sqlite_master m WHERE m.type IN ('table', 'index') AND m.sql NOT NULL";
    let read = rows(conn, each, [], |r| {
        Ok((r.get(0)?, r.get(2)?, (r.get(1)?, r.get(3)?, r.get(4)?)))
    });
    let read: Vec<(String, String, _)> = read.map_err(fault)?;
    let app = read.into_iter().filter(|(n, t, _)| !internal(n) && !internal(t));
    Ok(app.map(|(n, _, text)| (n, text)).collect())
}

/// `schema` made on a scratch database, with its shape and tables; closed
/// as it drops, cr-sqlite's statements finalized first.
fn scratch(schema: &str) -> Result<(Open, Shape, BTreeMap<String, Table>), Refused> {
    let mut open = Open(Some(Connection::open_in_memory().map_err(fault)?));
    crate::narrow(&open)?;
    let tables = made(&mut open, schema)?;
    let shape = (columns(&open)?, texts(&open)?);
    Ok((open, shape, tables))
}

/// Whether `schema` adds to what `conn` holds, by [`follows`] either way; an older version adding nothing passes. Else
/// refused, as `svrngs check` does.
pub(crate) fn adds(conn: &Connection, schema: &str) -> Result<bool, Refused> {
    let (wider, had) = (scratch(schema)?.1, (columns(conn)?, texts(conn)?));
    let more = (wider.0.keys()).any(|c| !had.0.contains_key(c)) || wider.1.keys().any(|n| !had.1.contains_key(n));
    tracing::debug!(target: "state", more, "state: a version's schema held against a database's, adding to it or one it adds to");
    match more {
        true => follows(&had, &wider),
        false => follows(&wider, &had),
    }
    .map(|()| more)
}

/// Widens a restored copy to `schema` where it only adds, so it matches a fresh copy; text written under
/// `writable_schema`, as ADD COLUMN's text differs.
pub(crate) fn widen(conn: &Connection, schema: &str) -> Result<(), Refused> {
    let (scratch, wider, _) = scratch(schema)?;
    let ours = (columns(conn)?, texts(conn)?);
    follows(&ours, &wider)?;
    let ((had, held), (now, texts)) = (&ours, &wider);
    let run = |sql: &str| conn.execute_batch(sql).map_err(fault);
    let crsql = |f: &str, t: &str| conn.query_row(&format!("SELECT crsql_{f}"), [t], |_| Ok(()));
    let tables = texts
        .iter()
        .filter(|(n, (kind, ..))| kind == "table" && held.contains_key(*n));
    for (name, (_, sql, _)) in tables {
        let each = "SELECT name FROM pragma_table_xinfo(?1) ORDER BY cid";
        let each = rows(&scratch, each, [name], |r| r.get::<_, String>(0)).map_err(fault)?;
        let added: Vec<_> = each
            .into_iter()
            .filter(|c| !had.contains_key(&format!("{name}.{c}")))
            .collect();
        if added.is_empty() {
            continue;
        }
        crsql("begin_alter(?1)", name).map_err(fault)?;
        for c in added {
            run(&format!("ALTER TABLE {} ADD COLUMN {}", quoted(name), quoted(&c)))?;
        }
        run("PRAGMA writable_schema = ON")?;
        let text = "UPDATE sqlite_master SET sql = ?1 WHERE type = 'table' AND name = ?2";
        conn.execute(text, [sql, name]).map_err(fault)?;
        run("PRAGMA writable_schema = RESET")?;
        crsql("commit_alter('main', ?1, 1)", name).map_err(fault)?;
    }
    let mut made: Vec<_> = texts.iter().filter(|(n, _)| !held.contains_key(*n)).collect();
    made.sort_by_key(|(_, (kind, ..))| kind != "table");
    for (name, (kind, sql, _)) in made {
        run(sql)?;
        (kind == "table")
            .then(|| crsql("as_crr(?1)", name))
            .transpose()
            .map_err(fault)?;
    }
    let (held, cols) = (self::texts(conn)?, columns(conn)?);
    let same = texts.iter().all(|(n, t)| held.get(n) == Some(t)) && now.iter().all(|(c, d)| cols.get(c) == Some(d));
    tracing::debug!(target: "state", same, "state: a restored copy made wider, held to the wider schema's text and columns");
    same.then_some(())
        .ok_or_else(|| fault("a copy made wider isn't its schema's"))?;
    conn.execute("UPDATE svrngs_db SET schema = ?1", [svrngs_core::set::schema(schema)])
        .map_err(fault)?;
    run("ANALYZE")
}
