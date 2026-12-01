//! An app's database on one computer, asked as a page asks it, at the
//! database itself, with no node or route: the spike's tests of its local
//! half (svrn-docs `rings/current/app-state-spike/`, `tests/app_state.rs`),
//! and the write form's (APP_STATE §4, "The write form"). Each names the
//! plant it was watched failing on.

#![allow(clippy::disallowed_methods, reason = "a query's time, as the page waits it")]

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};

#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;
use svrngs_db::{Db, Refused, SigningKey, States};

const SCHEMA: &str = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, col TEXT DEFAULT 'todo');\n\
    CREATE TABLE seats (row INTEGER NOT NULL, seat INTEGER NOT NULL, who TEXT, PRIMARY KEY (seat, row));\n";

/// This computer's databases under `dir`, its key Ana's.
fn states(dir: &Path) -> States {
    States::new(dir, SigningKey::from_bytes(&[1; 32]))
}

/// The board's database, `cards(id, title, col)` and `seats`, a key of two
/// columns, in a directory of its own.
fn board() -> (tempfile::TempDir, Arc<Db>) {
    let dir = tempfile::tempdir().unwrap();
    let db = states(dir.path()).open("g", "board", Some(SCHEMA));
    // Plant: a build without the shim, `LIBSQLITE3_FLAGS= cargo test -p
    // svrngs-db --test db`: every test here fails at this line, refused
    // `Unbuilt` in its words, and none is served a database.
    let db = db.unwrap_or_else(|r| panic!("refused {r:?}: {r}"));
    (dir, db)
}

/// `ops` written: the rows changed, or why not.
fn write(db: &Db, ops: Value) -> Result<Value, Refused> {
    let everyone = (0..=255).map(|n| svrngs_core::actor_of(&SigningKey::from_bytes(&[n; 32])));
    db.write(
        &ops,
        &svrngs_db::Binds::new(everyone.map(|k| (k.clone(), k, false)), 4 << 20),
    )
    .map(|(answer, _)| answer)
}

/// Every row of `cards`, by id.
fn cards(db: &Db) -> Value {
    db.read("SELECT id, title, col FROM cards ORDER BY id", &[]).unwrap()["rows"].clone()
}

/// **A database opens only where cr-sqlite is loaded**: its tables are
/// cr-sqlite's, each write kept in their clocks.
#[test]
fn a_database_opens_with_its_tables_made_crdts() {
    let (dir, db) = board();
    write(
        &db,
        json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]),
    )
    .unwrap();
    let plain = rusqlite::Connection::open(dir.path().join("state/g/board.db")).unwrap();
    let mut kept = plain
        .prepare("SELECT col_name FROM cards__crsql_clock ORDER BY col_name")
        .unwrap();
    let kept: Vec<String> = kept.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    // Every column of the insert, the one it left NULL too (cr-sqlite
    // `core/src/local_writes/mod.rs`), as no plain SQLite keeps.
    assert_eq!(kept, ["col", "title"], "the insert, in cr-sqlite's clock");
}

/// **Every query ends** (APP_STATE §7, 5): a recursive query that never
/// stops is stopped at the limit, and the page told so. Plant: no progress
/// handler (the one `Db::open` installs taken out): the query answers
/// never, which the hang guard ends.
#[test]
fn a_query_that_never_ends_is_stopped() {
    let (_dir, db) = board();
    let forever = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c";
    // The plant's run never answers, so the database is asked on a thread
    // of its own, and waited on.
    let (tx, rx) = std::sync::mpsc::channel();
    let began = Instant::now();
    std::thread::spawn(move || tx.send(db.read(forever, &[])).ok());
    // A hang guard: the plant's query answers never. How soon it is
    // stopped is a reading (common/timing.rs), QUERY_MOST at the least, so
    // no line: a query stopped at its limit is always just past it.
    let answered = rx.recv_timeout(timing::HANG_GUARD);
    let took = began.elapsed();
    assert!(matches!(answered, Ok(Err(Refused::TooLong))), "{answered:?}");
    timing::timing("query-stopped", took, None);
}

/// **An app reaches only its own tables** (APP_STATE §7, 4): the
/// authorizer refuses ATTACH, PRAGMA, CREATE TABLE, load_extension, the
/// JSON aggregates, and cr-sqlite's own tables. Plants: an authorizer that
/// allows `ATTACH`: it runs, and its file is made; one that allows
/// `json_group_array`: it answers 200.
#[test]
fn the_authorizer_refuses_all_but_the_app_s_own_tables() {
    let (dir, db) = board();
    let attached = dir.path().join("attached.db");
    let refused = [
        format!("ATTACH DATABASE '{}' AS other", attached.display()),
        "PRAGMA journal_mode = DELETE".into(),
        "PRAGMA table_info(cards)".into(),
        "CREATE TABLE more (id INTEGER PRIMARY KEY)".into(),
        "SELECT load_extension('/tmp/nothing')".into(),
        "SELECT json_group_array(id) FROM cards".into(),
        "SELECT json_group_object(id, id) FROM cards".into(),
        "SELECT jsonb_group_array(id) FROM cards".into(),
        "SELECT * FROM crsql_master".into(),
        "SELECT * FROM crsql_changes".into(),
        "SELECT * FROM cards__crsql_clock".into(),
        "INSERT INTO crsql_changes (\"table\", pk, cid, val, col_version, db_version, site_id, cl, seq, ts) VALUES ('cards', x'01', 'title', 'x', 1, 1, x'00', 1, 0, '0')".into(),
        "DROP TABLE cards".into(),
        "SELECT crsql_site_id()".into(),
        "BEGIN".into(),
    ];
    let mut said = Vec::new();
    for q in &refused {
        let answer = db.read(q, &[]);
        let status = answer.as_ref().map_or_else(|r| r.said().0, |_| 200);
        said.push(format!(
            "{status} {q} -> {}",
            answer.map_or_else(|r| r.to_string(), |a| a.to_string())
        ));
        // cr-sqlite's own statement is refused under the authorizer before
        // the page's is, and said as SQLite's error.
        assert!(
            status == 403 || q.contains("crsql_changes") && status == 400,
            "{}",
            said.last().unwrap()
        );
    }
    let own = db.read("SELECT count(*) AS n FROM cards", &[]);
    assert_eq!(own.unwrap()["rows"], json!([{ "n": 0 }]), "its own table is read");
    assert!(!Path::new(&attached).exists(), "the ATTACH made no file");
    println!("MEASURE authorizer: {said:#?}");
}

/// **A write sent as SQL is refused, its words naming the write form**
/// (APP_STATE, "The pitch", 3), and nothing of it kept: SQLite says what a
/// statement does, so a write behind a WITH or before a RETURNING is
/// refused as one that begins INSERT is. Plant: the read's check of
/// `readonly` taken out: the first INSERT runs, and the row is kept.
#[test]
fn a_write_sent_as_sql_is_refused_naming_the_form() {
    let (_dir, db) = board();
    for sql in [
        "INSERT INTO cards (id, title) VALUES ('c1', 'milk')",
        "UPDATE cards SET title = 'eggs'",
        "INSERT INTO cards (id) VALUES ('c2') RETURNING id",
        "WITH new (id) AS (VALUES ('c3')) INSERT INTO cards (id) SELECT id FROM new",
        "DELETE FROM cards",
    ] {
        let refused = db.read(sql, &[]).expect_err(sql);
        assert_eq!(refused, Refused::NotARead, "{sql}");
        assert_eq!(refused.said(), (400, "not-a-read"));
        assert!(refused.to_string().contains("{write: [op, ...]}"), "{refused}");
    }
    assert_eq!(cards(&db), json!([]), "nothing of them kept");
}

/// **A write names its rows by key** (APP_STATE §4, "The write form"): an
/// insert makes its row, NULL in each column it doesn't name, a DEFAULT
/// too, and on a key that has a row sets only the columns it names; an
/// update sets one or more columns of a row named by every key column; a
/// delete takes a row so named; a BLOB goes as base64 both ways; and a
/// list is one transaction, the rows changed counted. Plant: an insert of
/// the named columns alone, as plain SQL writes one: `col` takes its
/// DEFAULT, 'todo'.
#[test]
fn a_write_names_its_rows_by_key() {
    let (_dir, db) = board();
    let made = write(
        &db,
        json!([
            { "insert": "cards", "row": { "id": "c1", "title": "milk" } },
            { "insert": "cards", "row": { "id": "c2", "title": "eggs", "col": "doing" } },
            { "insert": "seats", "row": { "row": 1, "seat": 2, "who": { "base64": "AP8=" } } },
        ]),
    );
    assert_eq!(made, Ok(json!({ "count": 3 })));
    assert_eq!(
        cards(&db),
        json!([{ "id": "c1", "title": "milk", "col": null }, { "id": "c2", "title": "eggs", "col": "doing" }]),
        "each column the insert names, and NULL in the rest"
    );
    let seat = db.read(
        "SELECT who FROM seats WHERE row = ? AND seat = ?",
        &[json!(1), json!(2)],
    );
    assert_eq!(
        seat.unwrap()["rows"],
        json!([{ "who": { "base64": "AP8=" } }]),
        "the BLOB, as it went"
    );
    let changed = write(
        &db,
        json!([
            { "insert": "cards", "row": { "id": "c2", "title": "bread" } },
            { "update": "cards", "key": { "id": "c1" }, "set": { "col": "done" } },
            { "delete": "seats", "key": { "seat": 2, "row": 1 } },
            { "update": "cards", "key": { "id": "c9" }, "set": { "col": "done" } },
        ]),
    );
    assert_eq!(
        changed,
        Ok(json!({ "count": 3 })),
        "the row no key names changes nothing"
    );
    assert_eq!(
        cards(&db),
        json!([{ "id": "c1", "title": "milk", "col": "done" }, { "id": "c2", "title": "bread", "col": "doing" }]),
        "an insert on a key with a row sets only the columns it names"
    );
    let seats = db.read("SELECT count(*) AS n FROM seats", &[]).unwrap();
    assert_eq!(
        seats["rows"],
        json!([{ "n": 0 }]),
        "the seat, deleted by its two key columns"
    );
}

/// **What the form doesn't take is refused in words that say what to
/// change**, and nothing of the list kept: a name the table lacks never
/// reaches SQLite (app-fit, N2's plant). Plants: the columns named taken
/// as the page spells them, unchecked: the unknown column is SQLite's
/// error, `sql`, not the form's; a key checked by its count alone: the key
/// naming `title` updates a row by it.
#[test]
fn what_the_form_doesn_t_take_is_refused_saying_what_to_change() {
    let (_dir, db) = board();
    let good = json!({ "insert": "cards", "row": { "id": "c1", "title": "milk" } });
    for (op, said) in [
        (
            json!({ "insert": "card", "row": { "id": "c1" } }),
            "names the table \"card\", but there is no such table; the tables are cards, seats.",
        ),
        (
            json!({ "insert": "cards", "row": { "id": "c1", "colour": "red" } }),
            "names \"colour\", but cards has no such column; its columns are id, title, col.",
        ),
        (
            json!({ "insert": "cards", "row": { "title": "milk" } }),
            "row leaves out id: an insert names every key column of cards, id.",
        ),
        (
            json!({ "insert": "seats", "row": { "row": 1, "who": "ana" } }),
            "row leaves out seat: an insert names every key column of seats, seat, row.",
        ),
        (
            json!({ "update": "cards", "key": { "title": "milk" }, "set": { "col": "done" } }),
            "key names title: a key of cards names every key column, id, and no other.",
        ),
        (
            json!({ "delete": "seats", "key": { "row": 1 } }),
            "key names row: a key of seats names every key column, seat, row, and no other.",
        ),
        (
            json!({ "update": "cards", "key": { "id": "c1" }, "set": { "id": "c2" } }),
            "set changes id, a key column of cards: to give a row another key, delete it and insert it.",
        ),
        (
            json!({ "update": "cards", "key": { "id": "c1" }, "set": {} }),
            "set names no column: an update sets one or more of the other columns of cards.",
        ),
        (
            json!({ "insert": "cards", "row": { "id": "c1", "title": [1] } }),
            "row's title is [1]: a value is null, a number, a string, or {base64: \"...\"} for a BLOB.",
        ),
        (
            json!({ "insert": "cards", "row": { "id": "c1" }, "set": {} }),
            "is {\"insert\":\"cards\",\"row\":{\"id\":\"c1\"},\"set\":{}}. A write goes as {write: [op, ...]}",
        ),
        (
            json!({ "upsert": "cards" }),
            "is {\"upsert\":\"cards\"}. A write goes as {write: [op, ...]}",
        ),
    ] {
        let refused = write(&db, json!([good, op])).expect_err(&op.to_string());
        assert_eq!(refused.said(), (400, "form"), "{op}: {refused}");
        assert!(refused.to_string().starts_with("write[1]"), "{refused}");
        assert!(refused.to_string().contains(said), "{op}: {refused}");
    }
    for empty in [json!([]), json!({ "insert": "cards" })] {
        let refused = write(&db, empty).unwrap_err();
        assert!(
            refused.to_string().starts_with("write takes a list of one or more ops"),
            "{refused}"
        );
    }
    assert_eq!(
        cards(&db),
        json!([]),
        "nothing of a refused list kept, its good op neither"
    );
    // SQLite's own refusal of a list ends it whole, too.
    let unnamed = json!({ "insert": "seats", "row": { "row": null, "seat": 1 } });
    let refused = write(&db, json!([good, unnamed])).unwrap_err();
    assert_eq!(refused.said(), (400, "sql"), "{refused}");
    assert_eq!(cards(&db), json!([]), "nothing of a list SQLite refused kept");
}

/// **A POST asks one read or one write**, in the two shapes the route
/// takes, and anything else is refused naming both.
#[test]
fn a_post_asks_one_read_or_one_write() {
    let read = json!({ "sql": "SELECT 1", "params": [1] });
    assert!(matches!(
        svrngs_db::asked(&read),
        Ok(svrngs_db::Asked::Read("SELECT 1", [_]))
    ));
    let alone = json!({ "sql": "SELECT 1" });
    assert!(matches!(svrngs_db::asked(&alone), Ok(svrngs_db::Asked::Read(_, []))));
    let write = json!({ "write": [] });
    assert!(matches!(svrngs_db::asked(&write), Ok(svrngs_db::Asked::Write(_))));
    for other in [
        json!({ "sql": "SELECT 1", "write": [] }),
        json!({ "sql": 1 }),
        json!({ "sql": "x", "params": 1 }),
        json!([]),
    ] {
        let refused = svrngs_db::asked(&other)
            .err()
            .unwrap_or_else(|| panic!("{other} taken"));
        assert!(
            refused
                .to_string()
                .starts_with("svrngs/sql takes {sql, params}, one read"),
            "{refused}"
        );
    }
}

/// **No app's trigger sees a merge**: `schema.sql` makes tables and indexes
/// and nothing else (APP_STATE §4, "Its schema"; `schema_rule`), so a
/// trigger is refused and the database not opened, on any open, the table
/// before it not kept (`refused_twice`). cr-sqlite's merge
/// deletes and inserts an app's rows under its sync bit, which only its own
/// triggers heed: since the fork's patch, a column change that brings back
/// a row standing in an earlier life deletes it and makes it again
/// (`vendor/cr-sqlite/core/rs/core/src/changes_vtab_write.rs:621-625`,
/// `:744-803`). Plant: `schema_rule` allowing `CreateTrigger`: the schema is
/// applied, its tables made cr-sqlite's, and the database opened.
#[test]
fn a_schema_s_trigger_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let schema = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\n\
        CREATE TABLE seen (n INTEGER PRIMARY KEY NOT NULL);\n\
        CREATE TRIGGER gone AFTER DELETE ON cards BEGIN INSERT INTO seen VALUES (1); END;\n";
    let refused = refused_twice(dir.path(), "board", schema);
    println!("MEASURE a schema's trigger: {refused}");
    assert!(matches!(refused, Refused::Schema(_)), "{refused:?}");
    assert!(
        refused.to_string().contains("asks SQLite for CreateTrigger"),
        "{refused}"
    );
}

/// **`schema.sql` neither begins nor ends a transaction**: svrngs applies
/// it, and makes its tables cr-sqlite's, in one of its own, begun and ended
/// with no authorizer, so a COMMIT in it would keep the tables before it
/// whatever came after. `schema_rule` refuses it, as it refuses all but
/// tables and indexes. Plant: `schema_rule` allowing `Transaction`: the
/// COMMIT ends svrngs's transaction, so the first open is refused as this
/// computer's fault, "cannot commit - no transaction is active", and the
/// second opens, `cards` kept.
#[test]
fn a_schema_s_transaction_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let schema = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\nCOMMIT;\n";
    let refused = refused_twice(dir.path(), "board", schema);
    println!("MEASURE a schema's COMMIT: {refused}");
    assert!(refused.to_string().contains("asks SQLite for Transaction"), "{refused}");
}

/// `schema` refused as svrngs opens its database, and refused again, in the
/// same words, as svrngs opens it again, with nothing of it kept in the
/// file: no table, index or trigger but cr-sqlite's own, which it makes in
/// every database it loads on. Plant: `Db::open` with no transaction of its
/// own, so SQLite keeps each statement of the schema as it runs, and each
/// table made a CRR: the tables made before the refusal stay, so the second
/// open takes the file for a database made, and opens it.
fn refused_twice(dir: &Path, app: &str, schema: &str) -> Refused {
    let first = states(dir)
        .open("g", app, Some(schema))
        .err()
        .expect("the schema is refused");
    let again = states(dir).open("g", app, Some(schema)).err();
    assert_eq!(again.as_ref(), Some(&first), "refused again, in the same words");
    let plain = rusqlite::Connection::open(dir.join(format!("state/g/{app}.db"))).unwrap();
    let mut stmt = plain
        .prepare("SELECT type, name FROM sqlite_master ORDER BY name")
        .unwrap();
    let each = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    let each: Vec<(String, String)> = each.map(Result::unwrap).collect();
    drop(stmt);
    svrngs_db::close(plain).unwrap();
    println!("MEASURE {app}'s file, refused twice: {each:?}");
    let kept: Vec<_> = (each.iter())
        .filter(|(_, name)| !name.starts_with("crsql_") && !name.starts_with("sqlite_autoindex_crsql_"))
        .collect();
    assert_eq!(kept, Vec::<&(String, String)>::new(), "nothing of {app}'s schema kept");
    first
}

/// **A database closes as it drops**, and so does one refused at open:
/// cr-sqlite's statements finalized, SQLite closes the connection and its
/// file, and the last connection to a database in WAL mode checkpoints it
/// and removes its log as it closes (libsqlite3-sys 0.39.1
/// `sqlite3/sqlite3.c:69474-69500`, `sqlite3WalClose`). A table with no key
/// is refused by `crsql_as_crr`, after `schema.sql` made it, and cr-sqlite
/// rolls back the open's transaction as it refuses. Plants: `close`
/// without `crsql_finalize`: SQLite refuses to close each connection, and
/// each log stays, as does its database's file handle; `Db::open` rolling
/// back on any refusal, still open or not: the table with no key is refused
/// as this computer's fault, "cannot rollback - no transaction is active".
#[test]
fn a_database_closes_as_it_drops() {
    let (dir, db) = board();
    write(
        &db,
        json!([{ "insert": "cards", "row": { "id": "c1", "title": "milk" } }]),
    )
    .unwrap();
    let log = dir.path().join("state/g/board.db-wal");
    assert!(log.exists(), "open, the database keeps its log");
    drop(db);
    assert!(!log.exists(), "dropped, the database closed and left no log");
    let refused = refused_twice(dir.path(), "notes", "CREATE TABLE notes (body TEXT);\n");
    println!("MEASURE a table with no key: {refused}");
    assert!(matches!(refused, Refused::Schema(_)), "{refused:?}");
    let log = dir.path().join("state/g/notes.db-wal");
    assert!(!log.exists(), "refused at open, the database closed and left no log");
}

/// **A database gives back what pruning frees, past Corrosion's bound**
/// (APP_STATE §4, "What is kept"; `tidy.rs`): it is made with
/// `auto_vacuum=INCREMENTAL`, though cr-sqlite's own tables come first. Ana
/// writes 450 cards of `VALUE_MOST`, 128 KiB, each, five to a write, within
/// her share of the app's database (`SIZE_MOST`), then writes each again
/// with one word,
/// so every first set is pruned and the pages its text held are freed: over
/// 12,000 of them. `tidy` gives them back until 10,000 or fewer are
/// free, and asked again gives back nothing. A WAL past 5 GiB, Corrosion's
/// bound for a truncation, isn't made here. Plant, watched failing: a new
/// database made without `VACUUM` after its `auto_vacuum` (none given back).
#[test]
fn a_database_gives_back_what_pruning_frees() {
    let (dir, db) = board();
    let side = rusqlite::Connection::open(dir.path().join("state/g/board.db")).unwrap();
    let count = |p: &str| side.pragma_query_value(None, p, |r| r.get::<_, u64>(0)).unwrap();
    assert_eq!(count("auto_vacuum"), 2, "made to give pages back");
    let long = "x".repeat(svrngs_db::VALUE_MOST);
    // Ana's key alone bound, so her share is the whole of `SIZE_MOST`.
    let alone = |db: &Db, title: &str, n: usize| {
        let five = (0..5).map(|k| json!({ "insert": "cards", "row": { "id": format!("c{n}-{k}"), "title": title } }));
        db.write(&json!(five.collect::<Vec<_>>()), &svrngs_db::Binds::new([], 0))
            .unwrap();
    };
    (0..90).for_each(|n| alone(&db, &long, n));
    (0..90).for_each(|n| alone(&db, "short", n));
    let free = count("freelist_count");
    assert!(
        free > 12_000,
        "pruned sets and overwritten text free their pages: {free}"
    );
    let (gave, truncated) = db.tidy().unwrap();
    let left = count("freelist_count");
    assert!(
        left <= 10_000 && gave >= free - 10_000,
        "gave {gave} of {free}, {left} free"
    );
    assert!(!truncated, "no WAL near 5 GiB");
    assert_eq!(db.tidy().unwrap(), (0, false), "nothing more to give");
    let all = db.read("SELECT count(*) AS n FROM cards", &[]).unwrap();
    assert_eq!(all["rows"][0]["n"], 450);
    svrngs_db::close(side).unwrap();
}

/// **A read answers at most `ANSWER_MOST` bytes, saying there were more**
/// (APP_STATE §4, "What SQL may do", bytes per answer; §7, invariant 9):
/// 70 cards of 64 KiB, 4.4 MiB, under the row bound, are read as fewer, and
/// `more`. Plant, watched failing: the bytes left uncounted (all 70, and no
/// more).
#[test]
fn a_read_answers_at_most_its_bytes_saying_there_were_more() {
    let (_dir, db) = board();
    let long = "x".repeat(64 << 10);
    for n in 0..70 {
        let card = json!([{ "insert": "cards", "row": { "id": format!("c{n:02}"), "title": long } }]);
        db.write(&card, &svrngs_db::Binds::new([], 0)).unwrap();
    }
    let read = db.read("SELECT * FROM cards ORDER BY id", &[]).unwrap();
    let rows = read["rows"].as_array().unwrap().len();
    assert!(
        rows * (64 << 10) <= svrngs_db::ANSWER_MOST + (64 << 10) && rows < 70,
        "{rows} rows"
    );
    assert_eq!(read["more"], true);
}

/// **A value and an answer are bounded by SQLite's own limit** (the
/// review's P3; APP_STATE §4, "What SQL may do"): a value past
/// `ANSWER_MOST` is refused as SQLite refuses it, before it is made, in a
/// read, as `randomblob`, `printf` and two `zeroblob`s would make it; one a
/// write would keep is refused in words, as every copy's parse refuses it
/// (`tests/parse.rs`); and an answer stops at the cell that passes
/// `ANSWER_MOST`, the row it is in, after the first, left out whole and
/// `more` said. Plants,
/// watched failing: `Db::read` without the limit (each value made); `rows`
/// counting bytes only between rows (two rows, 6 MiB).
#[test]
fn a_value_and_an_answer_are_bounded_by_sqlite_s_own_limit() {
    let (_dir, db) = board();
    let big = 5 << 20;
    for sql in [
        format!("SELECT length(randomblob({big})) AS n"),
        format!("SELECT printf('%.*c', {big}, 'x') AS big"),
        format!("SELECT zeroblob({big}) AS a, zeroblob({big}) AS b"),
    ] {
        let read = db.read(&sql, &[]);
        assert!(
            matches!(&read, Err(Refused::Malformed(w)) if w.contains("too big")),
            "{sql}: {read:?}"
        );
    }
    let long = json!([{ "insert": "cards", "row": { "id": "c9", "title": "x".repeat(big) } }]);
    let refused = write(&db, long).expect_err("a 5 MiB value kept");
    assert_eq!(refused.said(), (422, "unkept"), "{refused}");
    for n in 0..3 {
        write(&db, json!([{ "insert": "cards", "row": { "id": format!("c{n}") } }])).unwrap();
    }
    let read = db
        .read("SELECT id, zeroblob(3 << 20) AS big FROM cards ORDER BY id", &[])
        .unwrap();
    assert_eq!(read["rows"].as_array().unwrap().len(), 1);
    assert_eq!(read["more"], true);
}

/// **Every row a copy holds fits one answer, sorted or not** (the delta
/// review's D3 and D4; the operator's bound on a row, 2026-11-23): a table
/// has at most `COLUMNS_MOST` columns and a value at most `VALUE_MOST`
/// bytes, so a row of the most columns, each at the most, fits
/// `ANSWER_MOST`. Such a row reads whole and sorted, by its key, by a
/// column of it and in a group, a page pages past it, and a phone's
/// prepare of an update of it reads it as it stood. A value past
/// `VALUE_MOST` is refused at the write, a table of more columns at the
/// check, and a page's read of more columns before it runs; an answer's
/// first row is always answered whole. Plant, watched failing: the code
/// before this commit (a value of `VALUE_MOST + 1` kept, a table of
/// `COLUMNS_MOST + 1` columns taken, a read of 2,000 columns run, and a
/// first row past `ANSWER_MOST` left out, `more: true`).
#[test]
fn every_row_a_copy_holds_fits_one_answer_sorted_or_not() {
    use svrngs_db::{ANSWER_MOST, COLUMNS_MOST, VALUE_MOST};
    let columns = |n: usize| (1..n).map(|i| format!(", c{i} TEXT")).collect::<String>();
    let schema = format!(
        "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL{});",
        columns(COLUMNS_MOST)
    );
    let dir = tempfile::tempdir().unwrap();
    let db = states(dir.path()).open("g", "t", Some(&schema)).unwrap();
    let ana = svrngs_core::actor_of(&SigningKey::from_bytes(&[1; 32]));
    let alone = svrngs_db::Binds::new([(ana.clone(), ana, false)], 4 << 20);
    let write = |ops: Value| db.write(&ops, &alone).map(drop);
    let row = |id: &str, each: usize| {
        let mut row = json!({ "id": id });
        (1..COLUMNS_MOST).for_each(|i| row[format!("c{i}")] = json!(format!("{id}{}", "x".repeat(each))));
        json!([{ "insert": "t", "row": row }])
    };
    for (id, each) in [("p1", 1), ("p2", VALUE_MOST - 2), ("p3", 1)] {
        write(row(id, each)).unwrap();
    }
    let long = write(row("p4", VALUE_MOST - 1)).expect_err("a value past VALUE_MOST kept");
    assert_eq!(long.said(), (422, "unkept"), "{long}");
    let ids = |sql: &str| {
        let read = db.read(sql, &[]).unwrap_or_else(|r| panic!("{sql}: {r}"));
        let ids = read["rows"].as_array().unwrap().iter().map(|r| r["id"].clone());
        (ids.collect::<Vec<_>>(), read["more"].clone())
    };
    for sql in [
        "SELECT * FROM t ORDER BY id",
        "SELECT * FROM t ORDER BY c1",
        "SELECT * FROM t ORDER BY c31 DESC, c1",
        "SELECT * FROM t ORDER BY length(c2), id",
        "SELECT * FROM t GROUP BY c1 ORDER BY id",
        "SELECT DISTINCT * FROM t ORDER BY id",
        "SELECT * FROM t",
    ] {
        let (mut ids, more) = ids(sql);
        ids.sort_by_key(|id| id.to_string());
        let wanted = vec![json!("p1"), json!("p2"), json!("p3")];
        assert_eq!((ids, more), (wanted, json!(false)), "{sql}");
    }
    assert_eq!(
        ids("SELECT * FROM t WHERE id > 'p1' ORDER BY id").0,
        [json!("p2"), json!("p3")]
    );
    // An answer's first row whole: two computed values past ANSWER_MOST between them.
    let half = ANSWER_MOST / 2 + 1;
    let first = db
        .read(&format!("SELECT zeroblob({half}) AS a, zeroblob({half}) AS b"), &[])
        .unwrap();
    assert_eq!(
        (first["rows"].as_array().unwrap().len(), &first["more"]),
        (1, &json!(false))
    );
    let update = json!([{ "update": "t", "key": { "id": "p2" }, "set": { "c1": "short now" } }]);
    let phone = svrngs_core::actor_of(&SigningKey::from_bytes(&[9; 32]));
    let binds = svrngs_db::Binds::new([(phone.clone(), phone.clone(), false)], 4 << 20);
    let prepared = db.prepare(&update, (&phone, &binds)).unwrap();
    let text: Value = serde_json::from_str(prepared["prepared"].as_str().unwrap()).unwrap();
    assert_eq!(text["stands"][0]["id"], "p2", "the row as it stood");
    let wide = format!(
        "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL{});",
        columns(COLUMNS_MOST + 1)
    );
    let words = svrngs_db::check(&wide, None).unwrap_err().to_string();
    assert!(
        words.contains("at most 32 columns") && words.contains("To fix it"),
        "{words}"
    );
    let read = (0..2000)
        .map(|i| format!("printf('%.*c', {}, 'x') AS c{i}", ANSWER_MOST - i))
        .collect::<Vec<_>>();
    let read = db.read(&format!("SELECT {}", read.join(", ")), &[]);
    assert!(
        matches!(&read, Err(Refused::Malformed(w)) if w.contains("too many columns")),
        "{read:?}"
    );
}

/// **A file is opened once however many ask for it at once** (the delta
/// review's D5): 16 threads at a barrier each open one of two new boards,
/// eight to a board, ten times over. Every thread of a board is given the
/// one database, made once, and none is refused; the map of databases is
/// held only to find a board's place, so one board's open, or the remake
/// of a copied file, holds no other's. Plant, watched failing: each open
/// made outside the map's lock with no hold on its own file (two threads
/// making one board, the second refused "table cards already exists").
#[test]
fn a_file_is_opened_once_however_many_ask_at_once() {
    for _ in 0..10 {
        let dir = tempfile::tempdir().unwrap();
        let states = states(dir.path());
        let start = std::sync::Barrier::new(16);
        let opened: Vec<_> = std::thread::scope(|s| {
            let each = (0..16).map(|i| {
                let (states, start) = (&states, &start);
                s.spawn(move || {
                    start.wait();
                    states.open("g", ["board", "votes"][i % 2], Some(SCHEMA))
                })
            });
            each.collect::<Vec<_>>()
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect()
        });
        let opened: Vec<Arc<Db>> = opened
            .into_iter()
            .map(|o| o.unwrap_or_else(|r| panic!("{r}")))
            .collect();
        for (i, db) in opened.iter().enumerate() {
            assert!(Arc::ptr_eq(db, &opened[i % 2]), "one database for each board");
        }
    }
}
