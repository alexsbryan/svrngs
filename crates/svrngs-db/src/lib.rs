// SPDX-License-Identifier: AGPL-3.0-or-later
// `journal_size_limit`: ported from superfly/corrosion crates/corro-types/src/sqlite.rs@e7295ff0 (`setup_conn`)
//! An app's database in a group: SQLite beside the record, a copy on every member's computer, merged by cr-sqlite
//! (APP_STATE.md §4); nothing `unsafe`.

#![deny(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, ErrorCode, TransactionBehavior::Immediate};
use serde_json::{Value, json};
pub use svrngs_contract::{SqlWord, SqlWritten};
use tokio::sync::watch;

mod form;
mod owned;
mod parse;
mod schema;
mod sync;
#[cfg(test)]
mod tests;
mod tidy;
mod wire;
pub use form::FORM;
use form::Table;
pub use parse::Unfit;
pub use schema::{Unmade, check};
pub use svrngs_core::SigningKey;
pub use sync::{Ask, Binds, Call, Device, Head, Held, Hex, Place, ROW_MOST, SIZE_MOST, Seq, Set, Sig, Took};

/// The app's schema, beside its `index.html`.
pub const SCHEMA: &str = "schema.sql";
/// The longest a page's statement runs before it is stopped.
pub const QUERY_MOST: Duration = Duration::from_millis(250);
/// The most rows a page is given at once.
pub const ROWS_MOST: usize = 1000;
/// Most bytes of text and blobs one read answers before it stops, saying there were more. Provisional: the ask's room,
/// [`ROWS_MOST`] rows of 4 KiB.
pub const ANSWER_MOST: usize = 4 << 20;
/// Most columns a table, index or answer has, by SQLite's limit on every connection ([`narrow`]); with [`VALUE_MOST`],
/// any row fits one answer whole.
pub const COLUMNS_MOST: usize = 32;
/// Most bytes of one value or row key a copy keeps: [`ANSWER_MOST`] over [`COLUMNS_MOST`], held by one parse wherever a
/// value is taken.
pub const VALUE_MOST: usize = ANSWER_MOST / COLUMNS_MOST;

/// A page's read as the app contract says it, `{rows, more}`; `syncing` is the node's to say (carried.rs `read`).
pub type Read = svrngs_contract::SqlRead<Vec<Value>, bool, bool>;

/// Why a page's ask was not run, said to the page in its words: what
/// stopped it, why, and what to do.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// A statement sent as SQL that writes.
    #[error(
        "svrngs/sql takes SQL only to read, and this statement writes: a write names its rows by key, the same on every device. {FORM}"
    )]
    NotARead,
    /// A body or an op the form doesn't take: what to change.
    #[error("{0}")]
    Form(String),
    /// The authorizer refused it: what it tried, as SQLite says.
    #[error("An app's SQL reads only the app's own tables, so SQLite refused it: {0}.")]
    NotAllowed(String),
    /// It ran past [`QUERY_MOST`] and was stopped.
    #[error("The query ran past {} ms and was stopped. Ask for less, or for it in parts.", QUERY_MOST.as_millis())]
    TooLong,
    /// SQLite could not run it: its words.
    #[error("SQLite couldn't run it: {0}.")]
    Malformed(String),
    /// This svrngs was built without cr-sqlite, so it opens no database.
    #[error(
        "This computer's svrngs was built without cr-sqlite, so it keeps no app's database. Build it again from its checkout, as its README says."
    )]
    Unbuilt,
    /// This computer could not: its words.
    #[error("This computer couldn't: {0}.")]
    Fault(String),
    /// This computer keeps no such database.
    #[error("This computer keeps no database of this app in this group.")]
    NotHere,
    /// A `schema.sql` that makes no database: what stopped it, why, and the
    /// fix.
    #[error("{0}")]
    Schema(schema::Unmade),
    /// A write that changes an owned row of the table named, not its
    /// person's (`owned.rs`).
    #[error(
        "This write changes a row of {0} whose person_key isn't yours, and only that person's own devices change it. To fix it, give the row your own you_key, from svrngs/acts, as its person_key."
    )]
    NotYours(String),
    /// A write that deletes another person's owned row of the table named
    /// before the office has cut every key of theirs (`owned.rs`).
    #[error(
        "This write deletes a row of {0} that is another person's, and only their own devices change it until your group's keeper removes them. To fix it, delete only your own rows: theirs can go once they're removed."
    )]
    NotYetGone(String),
    /// A write whose set no other computer would take: why, and what to do.
    #[error("This write isn't kept, since no other computer would take it: {0}.")]
    Unkept(Unfit),
    /// A write past this computer's share of the app's database, of the
    /// MiB named (`sync.rs`, `SIZE_MOST`).
    #[error(
        "This computer's writes fill its share of the {0} MB your group keeps of this app, so this write isn't kept. Delete rows you no longer need, then write again."
    )]
    Full(u64),
}

impl Refused {
    /// Its word, the route's `refused`, whose `Kind` has its status (contract/svrngs.yaml `SqlWord`).
    pub fn said(&self) -> SqlWord {
        match self {
            Self::NotARead => SqlWord::NotARead,
            Self::Form(_) => SqlWord::Form,
            Self::NotAllowed(_) => SqlWord::NotAllowed,
            Self::TooLong => SqlWord::TooLong,
            Self::Malformed(_) => SqlWord::Sql,
            Self::Unbuilt => SqlWord::Unbuilt,
            Self::Fault(_) => SqlWord::Fault,
            Self::NotHere => SqlWord::NotHere,
            Self::Unkept(_) => SqlWord::Unkept,
            Self::Schema(_) => SqlWord::Schema,
            Self::NotYours(_) | Self::NotYetGone(_) => SqlWord::NotYours,
            Self::Full(_) => SqlWord::Full,
        }
    }
}

/// What a page's POST asks: one read, `{sql, params}`, or a write in the
/// form, `{write: [op, ...]}`; or what a phone's worker asks.
pub enum Asked<'a> {
    Read(&'a str, &'a [Value]),
    Write(&'a Value),
    /// A phone's write, `{prepare: [op, ...]}`, for its signer ([`Db::prepare`]).
    Prepare(&'a Value),
    /// A set a phone signed, `{carry}`, postcard's bytes in base64 ([`Db::carry`]).
    Carry(Set),
}

/// The POST `body` as what it asks; refused naming both, for anything else.
pub fn asked(body: &Value) -> Result<Asked<'_>, Refused> {
    let fields = body
        .as_object()
        .map(|o| o.keys().map(String::as_str).collect::<Vec<_>>());
    let params = body
        .get("params")
        .map_or(Some(&[][..]), |p| p.as_array().map(Vec::as_slice));
    match (fields.as_deref(), body["sql"].as_str(), params) {
        (Some(["write"]), ..) => Ok(Asked::Write(&body["write"])),
        (Some(["prepare"]), ..) => Ok(Asked::Prepare(&body["prepare"])),
        (Some(["carry"]), ..) => {
            let bytes = body["carry"].as_str().and_then(|b| STANDARD.decode(b).ok());
            let set = bytes.and_then(|b| postcard::from_bytes(&b).ok());
            set.map(Asked::Carry).ok_or_else(|| {
                Refused::Form("{carry} is a set, postcard's bytes in base64, as a phone's signer makes one.".into())
            })
        }
        (Some(["sql"] | ["params", "sql"]), Some(sql), Some(params)) => Ok(Asked::Read(sql, params)),
        _ => Err(Refused::Form(format!(
            "svrngs/sql takes {{sql, params}}, one read, its params a list of values, or {{write: [op, ...]}}, not {body}. {FORM}"
        ))),
    }
}

/// A database's name: one part of a path as `SyncPath::parse` reads it, no `/`, so a database opens under its group's
/// directory only. Parsed at entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Name(String);

impl Name {
    /// `text` as a name, if it is a plain one.
    pub fn parse(text: &str) -> Option<Self> {
        let part = !text.contains('/') && svrngs_core::SyncPath::parse(text).is_ok();
        part.then(|| Self(text.into()))
    }
}

svrngs_core::text_newtype!(Name);

impl TryFrom<String> for Name {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text).ok_or_else(|| "not a plain name".into())
    }
}

/// This computer's app databases, by group and app, and the key that signs
/// their sets.
pub struct States {
    dir: PathBuf,
    key: SigningKey,
    #[expect(clippy::disallowed_types, reason = "each database's place, found once")]
    dbs: std::sync::Mutex<BTreeMap<(String, String), Opened>>,
}

/// A database's place in [`States`]: opened once by the first to ask while others wait; refused, the place is let go so
/// the next open retries.
type Opened = Arc<std::sync::OnceLock<Result<Arc<Db>, Refused>>>;

impl States {
    pub fn new(data_dir: &Path, key: SigningKey) -> Self {
        Self {
            dir: data_dir.join("state"),
            key,
            dbs: Default::default(),
        }
    }

    /// `app`'s database in `group`, made with `schema` the first time, or with none only one already on disk; refused,
    /// nothing is kept and next open retries.
    pub fn open(&self, group: &str, app: &str, schema: Option<&str>) -> Result<Arc<Db>, Refused> {
        self.made(group, app, (schema, false))
    }

    /// `app`'s database made from `schema` synced from the start, by the computer carrying its schema: the root every
    /// copy syncs from (APP_STATE §7, inv. 8).
    pub fn carry(&self, group: &str, app: &str, schema: &str) -> Result<Arc<Db>, Refused> {
        self.made(group, app, (Some(schema), true))
    }

    /// [`Self::open`] and [`Self::carry`]: a new one made `root` or not, remade where copied, in its [`Opened`] place.
    fn made(&self, group: &str, app: &str, (schema, root): (Option<&str>, bool)) -> Result<Arc<Db>, Refused> {
        let names = Name::parse(group).zip(Name::parse(app));
        tracing::debug!(target: "state", group, app, plain = names.is_some(), "state: an app's database asked by its group's and app's names, opened only by plain ones");
        let path = names
            .map(|(g, a)| self.dir.join(g.as_str()).join(format!("{a}.db")))
            .ok_or(Refused::NotHere)?;
        let named = (group.to_owned(), app.to_owned());
        let mut dbs = self.dbs.lock().expect("the databases' lock");
        let place = dbs.entry(named.clone()).or_default().clone();
        drop(dbs);
        let opened = place.get_or_init(|| {
            tracing::debug!(target: "state", group, app, made = schema.is_some(), on_disk = path.exists(), "state: an app's database asked, made from its schema if new, or only one on disk");
            if schema.is_none() && !path.exists() {
                return Err(Refused::NotHere);
            }
            std::fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(fault)?;
            let db = Arc::new(Db::open(&path, (group, app), (schema, root), self.key.clone())?);
            db.copied().then(|| self.remake(&db)).transpose()?;
            tracing::debug!(target: "state", group, app, "state: an app's database opened, its schema applied and its tables made CRRs");
            Ok(db)
        });
        let mut dbs = self.dbs.lock().expect("the databases' lock");
        let gone = opened.is_err() && dbs.get(&named).is_some_and(|p| Arc::ptr_eq(p, &place));
        gone.then(|| dbs.remove(&named));
        opened.clone()
    }

    /// `db`, found copied ([`Db::copied`]), remade with a fresh nonce and so a site of its own
    /// (sync-simplify-2026-11-22/, change 5), restored whole.
    pub fn remake(&self, db: &Db) -> Result<(), Refused> {
        tracing::warn!(target: "state", group = db.group, app = db.app, "state: a database found copied from another computer's is made again with a fresh nonce");
        let (old, nonce) = (db.conn().file.site, drawn()?);
        let new = svrngs_core::set::site(&db.group, &db.app, db.device.as_str(), &nonce);
        self.restored(db, |conn| {
            let tables = tables_of(conn)?;
            let tx = conn.unchecked_transaction().map_err(fault)?;
            let next = "SELECT max(ordinal) + 1 FROM crsql_site_id";
            let next: i64 = tx.query_row(next, [], |r| r.get(0)).map_err(fault)?;
            let run = |sql: &str, p: &[&dyn rusqlite::ToSql]| tx.execute(sql, p).map(drop).map_err(fault);
            run("UPDATE crsql_site_id SET site_id = ?1 WHERE ordinal = 0", &[&new])?;
            run(
                "INSERT INTO crsql_site_id (site_id, ordinal) VALUES (?1, ?2)",
                &[&old, &next],
            )?;
            for t in tables.keys().map(|t| t.replace('"', "\"\"")) {
                run(
                    &format!("UPDATE \"{t}__crsql_clock\" SET site_id = ?1 WHERE site_id = 0"),
                    &[&next],
                )?;
            }
            run(
                "UPDATE svrngs_db SET nonce = ?1, copied = 0, retired = ?2",
                &[&nonce, &old],
            )?;
            tx.commit().map_err(fault)
        })
    }

    /// `db` widened by a member's `schema` where it only adds, refused where it does more; each verdict is kept per
    /// file so no version is redone every ask.
    pub fn widen(&self, db: &Db, schema: &str) -> Result<(), Refused> {
        let hash = svrngs_core::set::schema(schema);
        let conn = db.conn();
        if let Some(judged) = conn.judged.get(&hash) {
            return judged.clone();
        }
        let adds = schema::adds(&conn, schema);
        drop(conn);
        tracing::debug!(target: "state", group = db.group, app = db.app, ?adds, "state: a version's schema judged against a database's file for the first time, made wider where it adds to it");
        let judged = match adds {
            Ok(true) => self.restored(db, |conn| schema::widen(conn, schema)),
            adds => adds.map(drop),
        };
        db.conn().judged.insert(hash, judged.clone());
        judged
    }

    /// `db`'s file copied whole, changed, and swapped in under `db`'s one lock (e-build-2026-11-22/); on failure the
    /// old file stays open as it was.
    fn restored(&self, db: &Db, change: impl FnOnce(&Connection) -> Result<(), Refused>) -> Result<(), Refused> {
        let mut live = db.conn();
        let (names, path) = (
            (db.group.as_str(), db.app.as_str()),
            self.dir.join(&db.group).join(format!("{}.db", db.app)),
        );
        let copy = path.with_extension("db.new");
        let _ = std::fs::remove_file(&copy);
        let made = (|| {
            live.execute("VACUUM INTO ?1", [copy.to_string_lossy()])
                .map_err(fault)?;
            let restored = Open(Some(Connection::open(&copy).map_err(fault)?));
            narrow(&restored)?;
            change(&restored)?;
            // The copy's own identity, taken as it is first opened (`Db::open`).
            let own = restored.execute_batch("UPDATE svrngs_db SET file = NULL");
            own.map_err(fault)?;
            drop(restored);
            drop(Db::open(&copy, names, (None, false), self.key.clone())?);
            let closed = !copy.with_extension("new-wal").exists();
            closed
                .then_some(())
                .ok_or_else(|| fault("the restored copy's WAL stayed open"))
        })();
        // Swapped in only once it opens in the live file's place, the live file kept under a second name meanwhile, so
        // `live` always holds a working connection.
        let old = path.with_extension("db.old");
        let moved = made.and_then(|()| {
            live.execute_batch("PRAGMA journal_mode=DELETE").map_err(fault)?;
            let _ = std::fs::remove_file(&old);
            #[cfg(windows)]
            live.open.shut();
            let mut moves = moves(&path, &copy, &old).into_iter();
            // Each refusal names its move: Windows denies one (issue #6).
            moves.try_for_each(|(step, from, to)| {
                step(from, to).map_err(|e| fault(format!("{} to {}: {e}", from.display(), to.display())))
            })
        });
        let swapped = moved
            .clone()
            .and_then(|()| Db::open(&path, names, (None, false), self.key.clone()));
        tracing::debug!(target: "state", group = db.group, app = db.app, refused = ?swapped.as_ref().err(), "state: a database restored whole into a copy, changed there and opened as this computer's in its place, then swapped in under its lock; or left as it was, open, the copy refused");
        let new = swapped.inspect_err(|_| {
            if moved.is_ok() {
                // What the copy's failed open left of its WAL, then the old file back.
                let _ = ["db-wal", "db-shm"].map(|g| std::fs::remove_file(path.with_extension(g)));
                let _ = std::fs::rename(&old, &path);
            }
            let _ = std::fs::remove_file(&copy);
            #[cfg(windows)]
            if live.open.0.is_none() {
                match Db::open(&path, names, (None, false), self.key.clone()) {
                    Ok(again) => *live = again.live.into_inner().expect("a lock just made"),
                    Err(e) => tracing::error!(target: "state", %e, "state: a database's old file did not open again after its restore failed, so its next statement stops svrngs"),
                }
            }
        })?;
        let _ = std::fs::remove_file(&old);
        (db.synced).store(new.synced.load(Relaxed), Relaxed);
        db.copied.store(new.copied(), Relaxed);
        *live = new.live.into_inner().expect("a lock just made");
        drop(live);
        db.changed.send_modify(|n| *n += 1);
        Ok(())
    }

    /// Closes each open database of `group`, leaving files on disk readable but not live (removal.rs `leave`); returns
    /// how many it let go.
    pub fn close(&self, group: &str) -> usize {
        let mut dbs = self.dbs.lock().expect("the databases' lock");
        let open = dbs.len();
        dbs.retain(|(g, _), _| g != group);
        let closed = open - dbs.len();
        tracing::debug!(target: "state", group, closed, "state: a group's databases closed, as this computer stands in it no more, their files kept");
        closed
    }

    /// Every database this computer keeps in `group`, opened if not yet; one that won't open is left out, said at warn.
    pub fn held(&self, group: &str) -> Vec<Arc<Db>> {
        let dir = Name::parse(group).map(|g| self.dir.join(g.as_str()));
        let files = dir
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten();
        let apps = files.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".db")?.to_owned()));
        let opened = apps.map(|app| (self.open(group, &app, None), app));
        let said = |(db, app): (Result<_, _>, String)| {
            db.inspect_err(|e| tracing::warn!(target: "state", group, app, %e, "state: a database on this disk won't open, so it isn't synced")).ok()
        };
        opened.filter_map(said).collect()
    }
}

/// One step of a restore on disk, from one name to another.
type Move = fn(&Path, &Path) -> std::io::Result<()>;

/// A restore's moves in order: live `path` linked to `old`, then `copy` renamed onto `path` atomically, so `path`
/// always names a whole database.
fn moves<'a>(path: &'a Path, copy: &'a Path, old: &'a Path) -> [(Move, &'a Path, &'a Path); 2] {
    [
        (|p, o| std::fs::hard_link(p, o), path, old),
        (|c, p| std::fs::rename(c, p), copy, path),
    ]
}

/// One app's database in one group on this computer: device, signing key, nonce and site, and the hash of its schema.
pub struct Db {
    pub group: String,
    pub app: String,
    device: Device,
    key: SigningKey,
    /// Its file under the one lock every statement takes, so a remade or widened file swaps in whole
    /// (invariants-2026-11-22/ §2.2).
    #[expect(clippy::disallowed_types, reason = "one connection, one statement at a time")]
    live: std::sync::Mutex<Live>,
    changed: watch::Sender<u64>,
    /// Whether it has synced in full once, and whether a set was deferred since.
    synced: AtomicBool,
    faulted: AtomicBool,
    /// Whether a set sealed by another file of its nonce and key reached it:
    /// it was copied, and is to be made again (`States::remake`).
    copied: AtomicBool,
    /// Each bound key's share of the ask's rows, and of the database, as
    /// the record gave them at this copy's last call (`sync.rs`, `room`).
    shares: [AtomicU64; 2],
}

/// A connection cr-sqlite is loaded on, closed as it drops ([`close`]),
/// whether its database opened or was refused.
struct Open(Option<Connection>);

/// A `Db`'s file: its connection, the query gate its handlers read, what the file names, and each schema version's
/// verdict (`States::widen`).
pub(crate) struct Live {
    open: Open,
    gate: Arc<Gate>,
    pub(crate) file: File,
    judged: BTreeMap<[u8; 32], Result<(), Refused>>,
}

/// What a database's file names: the nonce it was made with, its site, its
/// schema's hash, and its tables.
#[derive(Clone)]
pub(crate) struct File {
    pub(crate) nonce: svrngs_core::set::Nonce,
    pub(crate) site: svrngs_core::set::Site,
    pub(crate) schema: [u8; 32],
    pub(crate) tables: BTreeMap<String, Table>,
}

impl std::ops::Deref for Live {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.open
    }
}

impl std::ops::DerefMut for Live {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.open
    }
}

impl std::ops::Deref for Open {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.0.as_ref().expect("a connection is open until it drops")
    }
}

/// Mutably, so a transaction or savepoint borrows it as a guard that rolls
/// back as it drops, on every path that doesn't commit it.
impl std::ops::DerefMut for Open {
    fn deref_mut(&mut self) -> &mut Connection {
        self.0.as_mut().expect("a connection is open until it drops")
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.shut();
    }
}

impl Open {
    /// Closes its connection now; dropped bare it never closes, as cr-sqlite's statements hold it, and Windows then
    /// blocks a restore's rename (issue #6).
    pub(crate) fn shut(&mut self) {
        let Some(conn) = self.0.take() else { return };
        let path = conn.path().unwrap_or_default().to_owned();
        let closed = close(conn);
        tracing::debug!(target: "state", path, closed = closed.is_ok(), "state: a database's connection closed as it dropped, cr-sqlite's statements finalized first, or SQLite refused");
        if let Err(e) = closed {
            tracing::error!(target: "state", path, %e, "state: a database's connection did not close, so it and its file stay open until svrngs exits");
        }
    }
}

/// Closes `conn`, cr-sqlite's statements finalized first, else `sqlite3_close` refuses and rusqlite leaves the file
/// open silently (crsqlite.c:31-36).
pub fn close(conn: Connection) -> Result<(), rusqlite::Error> {
    conn.query_row("SELECT crsql_finalize()", [], |_| Ok(()))?;
    conn.close().map_err(|(_, e)| e)
}

/// What the once-installed authorizer and progress handler read of the statement at hand: whether the page's rule
/// applies, and its deadline in µs.
struct Gate {
    page: AtomicBool,
    until: AtomicU64,
    since: Instant,
}

impl Gate {
    /// µs past `since`, now.
    #[expect(clippy::disallowed_methods, reason = "a page's query is timed where SQLite runs it")]
    fn now(&self) -> u64 {
        u64::try_from(Instant::now().duration_since(self.since).as_micros()).unwrap_or(u64::MAX)
    }
}

/// Holds `conn` to [`COLUMNS_MOST`] columns per table, index and answer by SQLite's own limit, refused at prepare, so
/// no read makes a wider row.
fn narrow(conn: &Connection) -> Result<(), Refused> {
    let columns = rusqlite::limits::Limit::SQLITE_LIMIT_COLUMN;
    conn.set_limit(columns, COLUMNS_MOST as i32).map(drop).map_err(fault)
}

fn fault(e: impl std::fmt::Display) -> Refused {
    Refused::Fault(e.to_string())
}

/// The internal tables, which the authorizer never lets a page name.
fn internal(table: &str) -> bool {
    let t = table.to_ascii_lowercase();
    t.starts_with("crsql")
        || t.starts_with("__crsql")
        || t.starts_with("sqlite_")
        || t.starts_with("svrngs_")
        || t.contains("__crsql_")
}

/// What `schema.sql` may do: declare tables and indexes in `main`, write no other row and call no function (`schema.rs`
/// `limits`; [`schema::Unmade`]).
fn schema_rule(ctx: AuthContext<'_>) -> Authorization {
    let main = ctx.database_name.is_none_or(|d| d == "main");
    let own = |t: &str| t == "sqlite_master" || t == "sqlite_schema";
    let allowed = main
        && match ctx.action {
            AuthAction::CreateTable { table_name } | AuthAction::CreateIndex { table_name, .. } => {
                !internal(table_name)
            }
            AuthAction::Reindex { index_name } => !internal(index_name),
            AuthAction::Insert { table_name } | AuthAction::Update { table_name, .. } => own(table_name),
            AuthAction::Read { table_name, .. } => own(table_name) || !internal(table_name),
            _ => false,
        };
    tracing::debug!(target: "state", action = ?ctx.action, allowed, "state: schema.sql's statement, allowed or refused by the authorizer");
    if allowed {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

/// What a page's SQL may do (APP_STATE §4): read and write the app's tables, call functions but `load_extension` and
/// cr-sqlite's; no schema or PRAGMA.
fn page_rule(
    tables: BTreeSet<String>,
    gate: Arc<Gate>,
) -> impl for<'r> FnMut(AuthContext<'r>) -> Authorization + Send + 'static {
    move |ctx: AuthContext<'_>| {
        if !gate.page.load(Relaxed) {
            return Authorization::Allow;
        }
        let own = |t: &str| tables.contains(t);
        // A trigger cr-sqlite made on one of the app's tables.
        let by_crsql = (ctx.accessor).is_some_and(|a| tables.iter().any(|t| a.starts_with(&format!("{t}__crsql_"))));
        let main = ctx.database_name.is_none_or(|d| d == "main");
        let allowed = by_crsql
            || main
                && match ctx.action {
                    AuthAction::Select | AuthAction::Recursive => true,
                    // A read with no database names a WITH's table, never a stored one.
                    AuthAction::Read { table_name, .. } => ctx.database_name.is_none() || own(table_name),
                    AuthAction::Insert { table_name }
                    | AuthAction::Delete { table_name }
                    | AuthAction::Update { table_name, .. } => own(table_name),
                    AuthAction::Function { function_name } => {
                        let f = function_name.to_ascii_lowercase();
                        // json(b)_group_array and _object grow with no length check, so only the deadline
                        // would stop one; a page builds that JSON from the rows it reads.
                        f != "load_extension"
                            && !f.starts_with("crsql")
                            && f != "fts3_tokenizer"
                            && !f.contains("_group_")
                    }
                    _ => false,
                };
        if allowed {
            tracing::trace!(target: "state", action = ?ctx.action, accessor = ?ctx.accessor, "state: a page's SQL, allowed by the authorizer");
            Authorization::Allow
        } else {
            tracing::debug!(target: "state", action = ?ctx.action, accessor = ?ctx.accessor, db = ?ctx.database_name, "state: a page's SQL, refused by the authorizer");
            Authorization::Deny
        }
    }
}

impl Db {
    fn open(
        path: &Path,
        names: (&str, &str),
        (schema, root): (Option<&str>, bool),
        key: SigningKey,
    ) -> Result<Self, Refused> {
        let (group, app) = names;
        let conn = Connection::open(path).map_err(fault)?;
        // cr-sqlite is loaded on each connection by SQLite (shim.c); a build without the shim would merge nothing, so
        // it opens none.
        let loaded = conn.query_row("SELECT crsql_site_id()", [], |_| Ok(()));
        tracing::debug!(target: "state", group, app, loaded = loaded.is_ok(), "state: a database opened only where cr-sqlite is loaded");
        if let Err(e) = loaded {
            tracing::error!(target: "state", group, app, %e, "state: this svrngs was built without cr-sqlite, so no database opens");
            return Err(Refused::Unbuilt);
        }
        // Closed as it drops from here: cr-sqlite prepared statements on load (`ext-data.c:24-29`), which only
        // [`close`] finalizes.
        let mut open = Open(Some(conn));
        narrow(&open)?;
        let conn = open.0.as_mut().expect("just opened");
        // Corrosion's: a folded WAL is cut back to 1 GiB (`tidy.rs`); 1 GiB in 4 KiB pages is the fixed ceiling, above
        // every share of `SIZE_MOST`.
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=1073741824; PRAGMA max_page_count=262144;")
            .map_err(fault)?;
        // A database without svrngs's tables is new: schema, CRRs and svrngs's tables made in one transaction with no
        // authorizer; refused, nothing is kept.
        let device = svrngs_core::actor_of(&key);
        let new = "SELECT count(*) = 0 FROM sqlite_master WHERE name = 'svrngs_db'";
        let fresh: bool = conn.query_row(new, [], |r| r.get(0)).map_err(fault)?;
        tracing::debug!(target: "state", group, app, fresh, "state: a database opened; its schema applied only when new");
        if fresh {
            let schema = schema.ok_or(Refused::NotHere)?;
            // Freed pages are pruned (`tidy.rs`); set before the first table as Corrosion does (`setup.rs:89-91`), but
            // cr-sqlite made its own, so VACUUM remakes it.
            conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM;")
                .map_err(fault)?;
            conn.execute_batch("BEGIN IMMEDIATE").map_err(fault)?;
            let made = new_tables(conn, (schema, root), (group, app, &device));
            // `crsql_as_crr` rolls back the whole transaction itself on refusal (`core/rs/core/src/lib.rs:783`), so
            // only one still open is rolled back here.
            let still_open = !conn.is_autocommit();
            let ended = match &made {
                Ok(_) => conn.execute_batch("COMMIT"),
                Err(_) if still_open => conn.execute_batch("ROLLBACK"),
                Err(_) => Ok(()),
            };
            tracing::debug!(target: "state", group, app, refused = ?made.as_ref().err(), still_open, ?ended, "state: a new database's schema applied and its tables made CRRs in one transaction, committed; or refused and rolled back whole, here if still open, else by cr-sqlite as it refused");
            // A COMMIT or ROLLBACK that fails is this computer's fault.
            ended.map_err(fault)?;
            made?;
            // cr-sqlite reads its site as a connection opens (`bootstrap.rs:101-120`), so the new database is reopened
            // with its own.
            drop(open);
            return Self::open(path, names, (None, false), key);
        }
        let tables = tables_of(conn)?;
        let own = "SELECT nonce, schema, synced, crsql_site_id(), copied FROM svrngs_db";
        let own = conn.query_row(own, [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Vec<u8>>(3)?, r.get(4)?))
        });
        let (nonce, hash, synced, site, copied): ([u8; 16], [u8; 32], bool, _, bool) = own.map_err(fault)?;
        // A file whose identity differs from the recorded one was copied, restored or moved, and is remade before
        // serving (invariants-2026-11-22/ §2.4).
        let same = "UPDATE svrngs_db SET file = coalesce(file, ?1) RETURNING file = ?1";
        let same: bool = conn.query_row(same, [identity(path)?], |r| r.get(0)).map_err(fault)?;
        let copied = copied || !same;
        let derived = svrngs_core::set::site(group, app, &device, &nonce);
        tracing::debug!(target: "state", group, app, own = site == derived, "state: a database's site is its own, derived from this computer's key and the nonce it was made with, or it was made under another key");
        if site != derived {
            return Err(Refused::Fault(
                "this app's database here was made under another key".into(),
            ));
        }
        // Equal values tie on site (APP_STATE §4, "How it merges").
        conn.query_row("SELECT crsql_config_set('merge-equal-values', 1)", [], |_| Ok(()))
            .map_err(fault)?;
        conn.execute_batch(&sync::recorded(&tables)).map_err(fault)?;
        let (page, until) = (AtomicBool::new(false), AtomicU64::new(u64::MAX));
        #[expect(clippy::disallowed_methods, reason = "a page's query is timed where SQLite runs it")]
        let gate = Arc::new(Gate {
            page,
            until,
            since: Instant::now(),
        });
        conn.authorizer(Some(page_rule(tables.keys().cloned().collect(), gate.clone())))
            .map_err(fault)?;
        let timed = gate.clone();
        conn.progress_handler(1000, Some(move || timed.now() > timed.until.load(Relaxed)))
            .map_err(fault)?;
        Ok(Self {
            group: group.into(),
            app: app.into(),
            device: Device::parse(&device).expect("a key is written in lower-case hex"),
            key,
            live: Live {
                open,
                gate,
                file: File {
                    nonce,
                    site: derived,
                    schema: hash,
                    tables,
                },
                // The schema it was made from, judged as it was made.
                judged: BTreeMap::from([(hash, Ok(()))]),
            }
            .into(),
            changed: watch::Sender::new(0),
            synced: synced.into(),
            faulted: false.into(),
            copied: copied.into(),
            shares: [AtomicU64::new(u64::MAX), AtomicU64::new(u64::MAX)],
        })
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Live> {
        self.live.lock().expect("the database's lock")
    }

    /// Whether this file was found copied, and is to be made again.
    pub fn copied(&self) -> bool {
        self.copied.load(Relaxed)
    }

    /// Whether this copy is still to be said syncing: it has never synced in
    /// full with a member, or an exchange left changes it couldn't apply.
    pub fn syncing(&self) -> bool {
        !self.synced.load(Relaxed) || self.faulted.load(Relaxed)
    }

    /// Told each time this database changes, by a write here.
    pub fn watch(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// The page's read-only `sql` with `params`: `{rows, more}`. A statement that writes is refused before it runs, in
    /// words naming the write form.
    pub fn read(&self, sql: &str, params: &[Value]) -> Result<Read, Refused> {
        let params = (params.iter().enumerate()).map(|(i, v)| form::value(v, &format!("params[{i}]")));
        let params = params.collect::<Result<Vec<_>, _>>()?;
        let conn = self.conn();
        let gate = conn.gate.clone();
        gate.page.store(true, Relaxed);
        let prepared = conn.prepare(sql);
        gate.page.store(false, Relaxed);
        let mut stmt = prepared.map_err(said)?;
        tracing::debug!(target: "state", group = self.group, app = self.app, readonly = stmt.readonly(), "state: a page's statement prepared under the authorizer; it runs only if it only reads");
        if !stmt.readonly() {
            return Err(Refused::NotARead);
        }
        // Each value capped at `ANSWER_MOST` (`SQLITE_TOOBIG`), as no copy keeps larger; svrngs's own statements run
        // under SQLite's. Both limits reset at once.
        let length = rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH;
        let was = conn.set_limit(length, ANSWER_MOST as i32).map_err(fault)?;
        gate.until
            .store(gate.now().saturating_add(QUERY_MOST.as_micros() as u64), Relaxed);
        let ran = rows(&mut stmt, &params);
        gate.until.store(u64::MAX, Relaxed);
        let _ = conn.set_limit(length, was);
        tracing::debug!(target: "state", group = self.group, app = self.app, refused = ?ran.as_ref().err(), "state: a page's read answered, or stopped");
        let ((rows, more), syncing) = (ran?, None);
        Ok(Read { rows, more, syncing })
    }

    /// The page's write-form `ops` as one transaction: `{count}` and the sealed set's seq, none if unchanged; refused
    /// if it changes an owned row not ours.
    pub fn write(&self, ops: &Value, binds: &Binds) -> Result<(SqlWritten<usize>, Option<Seq>), Refused> {
        let (sealed, count) = self.run(ops, false, |tx, file, count, _| {
            // Its set sealed in its own transaction (APP_STATE §4): refused,
            // the write is rolled back with it.
            let sealed = self.seal((&tx, file), binds)?;
            tx.commit().map_err(fault)?;
            Ok((sealed, count))
        })?;
        if count > 0 {
            self.changed.send_modify(|n| *n += 1);
        }
        Ok((SqlWritten { count }, sealed))
    }

    /// A phone's write prepared and signed by this computer, rolled back whole so clocks stay (APP_STATE §4 "Phones");
    /// refused as a write is for owned rows.
    pub fn prepare(&self, ops: &Value, (phone, binds): (&str, &Binds)) -> Result<Value, Refused> {
        let (made, stands, count, file) = self.run(ops, true, |tx, file, count, stands| {
            let seq = tx.query_row("SELECT crsql_peek_next_db_version()", [], |r| r.get(0));
            let made = self.changes(&tx, seq.map_err(fault)?).map_err(fault)?;
            Ok((made, stands, count, file.clone()))
        })?;
        tracing::debug!(target: "state", group = self.group, app = self.app, rows = made.len(), count, "state: a phone's write prepared and rolled back whole, its rows for its signer, none where it changes nothing");
        let made = parse::fit(made, &file.tables).map_err(Refused::Unkept)?;
        // Its owned rows judged as every copy judges the phone's set again.
        let device = Device::parse(phone).ok_or_else(|| fault("a phone's key is lower-case hex"))?;
        owned::mine(&made, &file.tables, binds, &device)?;
        let keys: BTreeMap<_, _> = file.tables.iter().map(|(t, table)| (t, &table.key)).collect();
        let changes = STANDARD.encode(postcard::to_allocvec(&made.0).expect("changes are written in memory"));
        let schema = STANDARD.encode(file.schema);
        let text =
            json!({ "ops": ops, "changes": changes, "schema": schema, "keys": keys, "count": count, "stands": stands });
        let text = text.to_string();
        let sig = svrngs_core::sign_message(&self.key, &svrngs_core::set::prepared(&self.group, &self.app, &text));
        Ok(json!({ "prepared": text, "by": self.device, "sig": sig }))
    }

    /// Runs `ops` whole in one transaction handed to `then` to commit or drop; rolled back on drop, refusal or failed
    /// COMMIT, so none stays open.
    fn run<T>(
        &self,
        ops: &Value,
        stands: bool,
        then: impl FnOnce(rusqlite::Transaction<'_>, &File, usize, Vec<Option<Value>>) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        let listed = ops.as_array().filter(|o| !o.is_empty());
        let listed =
            listed.ok_or_else(|| Refused::Form(format!("write takes a list of one or more ops, not {ops}. {FORM}")))?;
        let mut conn = self.conn();
        let file = conn.file.clone();
        let made = |(i, op)| form::statement(op, &file.tables, i);
        let statements = listed.iter().enumerate().map(made).collect::<Result<Vec<_>, _>>();
        tracing::debug!(target: "state", group = self.group, app = self.app, ops = listed.len(), refused = ?statements.as_ref().err(), "state: a write's ops made statements by key, or refused");
        let statements = statements?;
        let tx = conn.transaction_with_behavior(Immediate).map_err(fault)?;
        let stood = statements.iter().filter(|_| stands).map(|(_, (sql, key))| {
            let mut row = tx.prepare(sql).map_err(said)?;
            Ok(rows(&mut row, key)?.0.into_iter().next())
        });
        let stood = stood.collect::<Result<Vec<_>, Refused>>()?;
        let ran = (statements.iter()).map(|((sql, values), _)| tx.execute(sql, rusqlite::params_from_iter(values)));
        let ran = ran.sum::<Result<usize, _>>();
        tracing::debug!(target: "state", group = self.group, app = self.app, ?ran, "state: a write run whole, or rolled back whole as SQLite refused it");
        let count = ran.map_err(said)?;
        then(tx, &file, count, stood)
    }
}

/// svrngs's own tables in each database: nonce, schema hash, sync state, kept sets by site/seq/signature, marks and
/// devices (APP_STATE §4, `sync.rs`).
const OWN: &str = "CREATE TABLE svrngs_db (nonce BLOB NOT NULL, schema BLOB NOT NULL, synced INTEGER NOT NULL,
      copied INTEGER NOT NULL DEFAULT 0, retired BLOB, file TEXT);
    CREATE TABLE svrngs_sets (site BLOB NOT NULL, seq INTEGER NOT NULL, sig TEXT NOT NULL, kept INTEGER NOT NULL,
      bytes BLOB, PRIMARY KEY (site, seq, sig));
    CREATE TABLE svrngs_marks (site BLOB PRIMARY KEY, mark INTEGER NOT NULL);
    CREATE TABLE svrngs_above (site BLOB NOT NULL, seq INTEGER NOT NULL, PRIMARY KEY (site, seq));
    CREATE TABLE svrngs_sites (site BLOB PRIMARY KEY, device TEXT NOT NULL, home TEXT NOT NULL);";

/// A new database's tables: `schema` as `svrngs check` makes it, and [`OWN`] with a fresh nonce and site, synced from
/// start if `root`; or the refusal.
fn new_tables(conn: &mut Connection, (schema, root): (&str, bool), names: (&str, &str, &str)) -> Result<(), Refused> {
    let (group, app, device) = names;
    schema::made(conn, schema)?;
    let nonce = drawn()?;
    let site = svrngs_core::set::site(group, app, device, &nonce);
    conn.execute_batch(OWN).map_err(fault)?;
    let own = "INSERT INTO svrngs_db (nonce, schema, synced) VALUES (?1, ?2, ?3)";
    conn.execute(own, rusqlite::params![nonce, svrngs_core::set::schema(schema), root])
        .map_err(fault)?;
    conn.execute("UPDATE crsql_site_id SET site_id = ?1 WHERE ordinal = 0", [site])
        .map_err(fault)
        .map(drop)
}

/// The file's identity, inode plus birth time, so a copy, restore or move is a new file; an in-place overwrite or
/// snapshot is caught by its writes.
fn identity(path: &Path) -> Result<String, Refused> {
    let meta = std::fs::metadata(path).map_err(fault)?;
    let born = meta.created().map(|t| t.duration_since(UNIX_EPOCH).unwrap_or_default());
    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(&meta).to_string();
    #[cfg(windows)]
    let inode = winapi_util::file::information(&std::fs::File::open(path).map_err(fault)?)
        .map(|f| format!("{}-{}", f.volume_serial_number(), f.file_index()))
        .map_err(fault)?;
    Ok(format!("{inode}:{}", born.unwrap_or_default().as_nanos()))
}

/// A nonce for a database made, or made again, drawn where it is made.
fn drawn() -> Result<svrngs_core::set::Nonce, Refused> {
    let mut nonce = [0; 16];
    #[expect(clippy::disallowed_methods, reason = "a database's nonce is drawn where it is made")]
    let drawn = getrandom::fill(&mut nonce);
    drawn.map(|()| nonce).map_err(fault)
}

/// Each app table in `conn`: columns and key as the write form names them, NOT NULL columns and each column's kind as
/// the parse reads them.
fn tables_of(conn: &Connection) -> Result<BTreeMap<String, Table>, Refused> {
    let each = "SELECT t.name, c.name, c.pk, c.\"notnull\", c.type, l.strict FROM sqlite_master AS t, \
        pragma_table_info(t.name) AS c, pragma_table_list(t.name) AS l \
        WHERE t.type = 'table' AND l.schema = 'main' ORDER BY t.name, c.pk = 0, c.pk, c.cid";
    let mut stmt = conn.prepare(each).map_err(fault)?;
    let columns = stmt.query_map([], |r| {
        Ok(((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?), (r.get(4)?, r.get(5)?)))
    });
    let mut tables = BTreeMap::<String, Table>::new();
    for column in columns.map_err(fault)? {
        let ((name, column, pk, not_null), (declared, strict)): ((String, String, i64, bool), (String, bool)) =
            column.map_err(fault)?;
        let table = tables.entry(name).or_default();
        (pk > 0).then(|| table.key.push(column.clone()));
        not_null.then(|| table.not_null.push(column.clone()));
        table.kinds.insert(column.clone(), parse::Kind::of(&declared, strict));
        table.strict = strict;
        table.columns.push(column);
    }
    tables.retain(|name, _| !internal(name));
    Ok(tables)
}

/// A SQLite error as the page is told it.
fn said(e: rusqlite::Error) -> Refused {
    match e.sqlite_error_code() {
        Some(ErrorCode::AuthorizationForStatementDenied) => Refused::NotAllowed(e.to_string()),
        // A function the authorizer refused is said as a plain error.
        _ if e.to_string().contains("not authorized") => Refused::NotAllowed(e.to_string()),
        Some(ErrorCode::OperationInterrupted) => Refused::TooLong,
        _ => Refused::Malformed(e.to_string()),
    }
}

/// The statement's rows up to [`ROWS_MOST`] and [`ANSWER_MOST`] bytes, and whether there were more; whole rows only,
/// but the first row always answered.
fn rows(stmt: &mut rusqlite::Statement<'_>, params: &[Sql]) -> Result<(Vec<Value>, bool), Refused> {
    let names: Vec<String> = stmt.column_names().map(String::from).collect();
    let mut found = stmt.query(rusqlite::params_from_iter(params)).map_err(said)?;
    let (mut out, mut size) = (Vec::new(), 0);
    while let Some(row) = found.next().map_err(said)? {
        let mut cells = serde_json::Map::new();
        for (i, name) in names.iter().enumerate() {
            let cell = row.get_ref(i).map_err(said)?;
            size += cell.as_bytes().map_or(8, <[u8]>::len);
            if out.len() == ROWS_MOST || size > ANSWER_MOST && !out.is_empty() {
                return Ok((out, true));
            }
            let cell = match cell {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(i) => json!(i),
                ValueRef::Real(r) => json!(r),
                ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                ValueRef::Blob(b) => json!({ "base64": STANDARD.encode(b) }),
            };
            cells.insert(name.clone(), cell);
        }
        out.push(Value::Object(cells));
    }
    Ok((out, false))
}
