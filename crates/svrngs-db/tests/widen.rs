//! A database made wider for a newer app version (APP_STATE §4; inv. 14): its file restored whole, the schema made on
//! the copy, swapped in once checked.

use std::path::Path;

use rusqlite::Connection;
use serde_json::{Value, json};
use svrngs_db::{Binds, Db, Refused, SigningKey, States, Unmade};

const V1: &str =
    "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\nCREATE INDEX cards_title ON cards (title);\n";
/// A note a page sorts and compares without case, with an index of its
/// own; and a table of lists, whose index's name sorts before its table's.
const V2: &str = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, note TEXT COLLATE NOCASE);\n\
    CREATE INDEX cards_title ON cards (title);\nCREATE INDEX cards_note ON cards (note);\n\
    CREATE TABLE zlists (id TEXT PRIMARY KEY NOT NULL, name TEXT);\nCREATE INDEX a_zlists ON zlists (name);\n";

fn bound() -> Binds {
    let keys = (0..=255).map(|n| svrngs_core::actor_of(&SigningKey::from_bytes(&[n; 32])));
    Binds::new(keys.map(|k| (k.clone(), k, false)), 4 << 20)
}

fn states(dir: &Path, key: u8) -> States {
    States::new(dir, SigningKey::from_bytes(&[key; 32]))
}

fn write(db: &Db, row: Value) -> Result<Value, Refused> {
    db.write(&json!([{ "insert": "cards", "row": row }]), &bound())
        .map(|(answer, _)| json!(answer))
}

/// `to` takes `from`'s full call.
fn call(from: &Db, to: &Db) {
    to.ingest(&from.missing(&to.ask().unwrap(), 4 << 20).unwrap(), &bound(), None)
        .unwrap();
}

fn rows(db: &Db, sql: &str) -> Value {
    json!(db.read(sql, &[]).unwrap())["rows"].clone()
}

/// What a second connection reads of the board: table and index text, cards' columns, every clock but timestamps.
/// SQLite's own tables are left out.
fn file(dir: &Path) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let side = Connection::open(dir.join("state/g/board.db")).unwrap();
    let all = |sql: &str| -> Vec<Vec<String>> {
        let mut stmt = side.prepare(sql).unwrap();
        let n = stmt.column_count();
        let each = stmt.query_map([], |r| {
            (0..n)
                .map(|i| {
                    r.get_ref(i).map(|v| match v {
                        rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                        other => format!("{other:?}"),
                    })
                })
                .collect::<Result<Vec<_>, _>>()
        });
        each.unwrap().map(Result::unwrap).collect()
    };
    let schema = all(
        "SELECT name, sql FROM sqlite_master WHERE name NOT LIKE '%crsql%' AND name NOT LIKE 'svrngs%' AND name NOT LIKE 'sqlite%' AND sql NOT NULL ORDER BY name",
    );
    let columns = all("SELECT * FROM pragma_table_xinfo('cards')");
    let clocks = all(
        "SELECT \"table\", pk, cid, val, col_version, db_version, site_id, cl, seq FROM crsql_changes ORDER BY 1, 2, 3",
    );
    svrngs_db::close(side).unwrap();
    ([schema, columns].concat(), clocks)
}

/// A saved edit outlasts an upgrade and restart with others offline, then syncs (review of `41d94397`). Plant: widening
/// by replaying kept sets.
#[test]
fn a_saved_edit_outlasts_an_upgrade_and_a_restart_then_syncs() {
    let (ana_dir, bo_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana_states, bo_states) = (states(ana_dir.path(), 1), states(bo_dir.path(), 2));
    let ana = ana_states.carry("g", "board", V1).unwrap();
    let bo = bo_states.open("g", "board", Some(V1)).unwrap();
    call(&ana, &bo);
    write(&ana, json!({ "id": "c1", "title": "milk" })).unwrap();
    write(&ana, json!({ "id": "c1", "title": "tea" })).unwrap();
    let asked = ana.ask().unwrap();
    ana_states.widen(&ana, V2).unwrap();
    let tea = json!([{ "id": "c1", "title": "tea", "note": null }]);
    assert_eq!(rows(&ana, "SELECT * FROM cards"), tea, "the saved edit, made wider");
    assert_eq!(ana.ask().unwrap(), asked, "her mark and what she keeps");
    drop((ana, ana_states));
    let ana_states = states(ana_dir.path(), 1);
    let ana = ana_states.open("g", "board", None).unwrap();
    assert_eq!(rows(&ana, "SELECT * FROM cards"), tea, "and after a restart");
    assert_eq!(ana.ask().unwrap(), asked);
    write(&ana, json!({ "id": "c2", "title": "jam", "note": "Two" })).unwrap();

    call(&ana, &bo);
    let older = json!([{ "id": "c1", "title": "tea" }]);
    assert_eq!(rows(&bo, "SELECT * FROM cards"), older, "the noted card waits");
    let site = ana.ask().unwrap().marks;
    let theirs = bo.ask().unwrap().marks;
    assert!(
        site.iter().all(|(s, m)| theirs.get(s).is_none_or(|t| t < m)),
        "Bo's mark for her site unmoved past it"
    );
    bo_states.widen(&bo, V2).unwrap();
    call(&ana, &bo);
    let both = rows(&ana, "SELECT * FROM cards ORDER BY id");
    assert_eq!(rows(&bo, "SELECT * FROM cards ORDER BY id"), both);
    assert_eq!(both[1]["note"], "Two");
}

/// A copy made wider equals one made from the wider schema: text, columns, cards, clocks, collation. Plants: `ALTER
/// TABLE`'s text kept; index first.
#[test]
fn a_copy_made_wider_is_the_copy_made_from_the_wider_schema() {
    let (ana_dir, fresh_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ana_states = states(ana_dir.path(), 1);
    let ana = ana_states.carry("g", "board", V1).unwrap();
    for (id, title) in [("c1", "milk"), ("c2", "eggs"), ("c1", "tea")] {
        write(&ana, json!({ "id": id, "title": title })).unwrap();
    }
    ana_states.widen(&ana, V2).unwrap();
    let fresh_states = states(fresh_dir.path(), 2);
    let fresh = fresh_states.open("g", "board", Some(V2)).unwrap();
    call(&ana, &fresh);
    assert_eq!(file(ana_dir.path()), file(fresh_dir.path()));
    for (id, note) in [("c1", "B"), ("c2", "a")] {
        let op = json!([{ "update": "cards", "key": { "id": id }, "set": { "note": note } }]);
        ana.write(&op, &bound()).unwrap();
    }
    call(&ana, &fresh);
    let sorted = json!([{ "id": "c2" }, { "id": "c1" }]);
    for db in [&ana, &fresh] {
        assert_eq!(rows(db, "SELECT id FROM cards ORDER BY note"), sorted);
    }
}

/// A version that moves a column is refused naming it, the copy untouched; one that adds nothing leaves the copy as is.
/// Plant: a column's place unkept.
#[test]
fn a_version_that_moves_a_column_makes_no_copy_wider() {
    let dir = tempfile::tempdir().unwrap();
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.carry("g", "board", V1).unwrap();
    write(&ana, json!({ "id": "c1", "title": "milk" })).unwrap();
    let moved = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, note TEXT, title TEXT);";
    let refused = ana_states.widen(&ana, moved).err();
    assert_eq!(refused, Some(Refused::Schema(Unmade::Changed("cards.title".into()))));
    write(&ana, json!({ "id": "c2", "title": "eggs" })).unwrap();
    assert_eq!(rows(&ana, "SELECT * FROM cards").as_array().unwrap().len(), 2);
    ana_states.widen(&ana, V2).unwrap();
    ana_states.widen(&ana, V1).unwrap();
    let noted = rows(&ana, "SELECT * FROM cards ORDER BY id");
    assert_eq!(
        noted[0]["note"],
        Value::Null,
        "an older version adds nothing, and takes nothing away"
    );
}

/// A copy is made wider while its page holds it (invariants-2026-11-22 §2.2): no subscription ends or is waited on.
/// Plant: waiting for no other holder.
#[test]
fn a_copy_is_made_wider_while_its_page_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let ana_states = states(dir.path(), 1);
    let page = ana_states.carry("g", "board", V1).unwrap();
    write(&page, json!({ "id": "c1", "title": "milk" })).unwrap();
    // Its subscription's own hold, beside the page's and this computer's.
    let (subscription, told) = (page.clone(), page.watch());
    ana_states.widen(&page, V2).unwrap();
    assert!(told.has_changed().unwrap(), "the page told");
    write(&page, json!({ "id": "c2", "title": "tea", "note": "one" })).unwrap();
    let both = json!([{ "id": "c1", "title": "milk", "note": null }, { "id": "c2", "title": "tea", "note": "one" }]);
    assert_eq!(rows(&subscription, "SELECT * FROM cards ORDER BY id"), both);
}

/// A version that redeclares a kept column (GENERATED, WITHOUT ROWID, CHECK, indexed fold) is refused (review P5).
/// Plants: `limits` and `texts` weakened.
#[test]
fn a_version_that_declares_a_kept_column_otherwise_makes_no_copy_wider() {
    let v1 = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT);\n";
    let indexed = "CREATE INDEX cards_a ON cards (a);\n";
    let card = json!([{ "id": "r1", "a": "A1", "b": "B1" }]);
    let refusals = [
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT GENERATED ALWAYS AS ('pwned') VIRTUAL, b TEXT, c TEXT);\n",
            "",
            "In cards, a is GENERATED",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT, c TEXT) WITHOUT ROWID;\n",
            "",
            "In cards, the table is WITHOUT ROWID",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT CHECK (b IS NULL OR b > 'm'), c TEXT);\n",
            "",
            "The table cards has a CHECK",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT COLLATE NOCASE, b TEXT, c TEXT);\n",
            indexed,
            "schema.sql drops or changes cards_a",
        ),
    ];
    for (v2, index, said) in refusals {
        let dir = tempfile::tempdir().unwrap();
        let ana_states = states(dir.path(), 1);
        let ana = ana_states.carry("g", "board", &format!("{v1}{index}")).unwrap();
        write(&ana, card[0].clone()).unwrap();
        let words = ana_states.widen(&ana, &format!("{v2}{index}")).unwrap_err().to_string();
        println!("MEASURE {v2}\n  {words}");
        assert!(words.starts_with(said) && words.contains("To fix it"), "{v2}: {words}");
        assert_eq!(rows(&ana, "SELECT id, a, b FROM cards"), card, "{v2}");
        write(&ana, json!({ "id": "r2", "b": "B2" })).unwrap();
    }
    let v2 = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, a TEXT COLLATE NOCASE, b TEXT, c TEXT);\n";
    let (ana_dir, fresh_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ana_states = states(ana_dir.path(), 1);
    let ana = ana_states.carry("g", "board", v1).unwrap();
    write(&ana, card[0].clone()).unwrap();
    ana_states.widen(&ana, v2).unwrap();
    let fresh_states = states(fresh_dir.path(), 2);
    let fresh = fresh_states.open("g", "board", Some(v2)).unwrap();
    call(&ana, &fresh);
    assert_eq!(file(ana_dir.path()), file(fresh_dir.path()), "{v2}");
}

/// A version is judged once against a file, answered the same until svrngs restarts (review H3). Plant: `States::widen`
/// keeping nothing it judged.
#[test]
fn a_version_is_judged_once_against_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.carry("g", "board", V1).unwrap();
    write(&ana, json!({ "id": "c1", "title": "milk" })).unwrap();
    let aside = dir.path().join("state/g/board.db.old");
    std::fs::create_dir(&aside).unwrap();
    let faulted = ana_states.widen(&ana, V2);
    assert!(matches!(faulted, Err(Refused::Fault(_))), "{faulted:?}");
    std::fs::remove_dir(&aside).unwrap();
    assert_eq!(ana_states.widen(&ana, V2), faulted, "answered as it was");
    drop((ana, ana_states));
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.open("g", "board", None).unwrap();
    ana_states.widen(&ana, V2).unwrap();
}

/// A restore that can't swap leaves the database open as it was (review L2). Plant: the old connection closed before
/// the copy opens in its place.
#[test]
fn a_restore_that_can_t_swap_leaves_the_database_open_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.carry("g", "board", V1).unwrap();
    write(&ana, json!({ "id": "c1", "title": "milk" })).unwrap();
    std::fs::create_dir(dir.path().join("state/g/board.db.old")).unwrap();
    let faulted = ana_states.widen(&ana, V2);
    assert!(matches!(faulted, Err(Refused::Fault(_))), "{faulted:?}");
    write(&ana, json!({ "id": "c2", "title": "tea" })).unwrap();
    let both = json!([{ "id": "c1", "title": "milk" }, { "id": "c2", "title": "tea" }]);
    assert_eq!(rows(&ana, "SELECT * FROM cards ORDER BY id"), both);
    drop((ana, ana_states));
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.open("g", "board", None).unwrap();
    assert_eq!(rows(&ana, "SELECT * FROM cards ORDER BY id"), both);
}

/// What `PRAGMA integrity_check` says of the board under `dir`, from a
/// second connection.
fn sound(dir: &Path) -> Vec<String> {
    let side = Connection::open(dir.join("state/g/board.db")).unwrap();
    let mut stmt = side.prepare("PRAGMA integrity_check").unwrap();
    let said = stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    drop(stmt);
    svrngs_db::close(side).unwrap();
    said
}

/// A version that orders or keeps the key otherwise (DESC, rowid) is refused naming the key (delta review D1); every
/// index is compared, the key's too.
#[test]
fn a_version_that_orders_the_key_otherwise_makes_no_copy_wider() {
    let text = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\n";
    let desc = "CREATE TABLE cards (id TEXT PRIMARY KEY DESC NOT NULL, title TEXT, note TEXT);\n";
    let int = "CREATE TABLE cards (id INTEGER PRIMARY KEY NOT NULL, title TEXT);\n";
    let int_desc = "CREATE TABLE cards (id INTEGER PRIMARY KEY DESC NOT NULL, title TEXT);\n";
    let noted = |v: &str| v.replace("title TEXT)", "title TEXT, note TEXT)");
    let ids = |v: &str| -> Vec<Value> {
        match v.contains("INTEGER") {
            true => (1..=26).map(|n| json!(n)).collect(),
            false => (b'a'..=b'z').map(|c| json!((c as char).to_string())).collect(),
        }
    };
    for (v1, v2) in [(text, desc.to_string()), (int, noted(int_desc)), (int_desc, noted(int))] {
        let refused = svrngs_db::check(&v2, Some(v1)).map(drop).map_err(|r| r.to_string());
        println!("MEASURE {v1} then {v2}\n  {refused:?}");
        assert!(
            refused.as_ref().is_err_and(|w| w.contains("the primary key of cards")),
            "{v2}: {refused:?}"
        );
        let dir = tempfile::tempdir().unwrap();
        let ana_states = states(dir.path(), 1);
        let ana = ana_states.carry("g", "board", v1).unwrap();
        for id in ids(v1) {
            write(&ana, json!({ "id": id, "title": "t" })).unwrap();
        }
        let held = ana_states.widen(&ana, &v2).map_err(|r| r.to_string());
        assert_eq!(held, refused, "refused alike at the copy");
        let third = ana
            .read("SELECT id FROM cards WHERE id = ?1", &[ids(v1)[2].clone()])
            .map(|read| json!(read))
            .unwrap();
        assert_eq!(third["rows"], json!([{ "id": ids(v1)[2] }]), "{v2}");
        assert_eq!(sound(dir.path()), ["ok"], "{v2}");
    }
    for v1 in [text, int_desc] {
        let dir = tempfile::tempdir().unwrap();
        let ana_states = states(dir.path(), 1);
        let ana = ana_states.carry("g", "board", v1).unwrap();
        for id in ids(v1) {
            write(&ana, json!({ "id": id, "title": "t" })).unwrap();
        }
        ana_states.widen(&ana, &noted(v1)).unwrap();
        let third = ana
            .read("SELECT id FROM cards WHERE id = ?1", &[ids(v1)[2].clone()])
            .map(|read| json!(read))
            .unwrap();
        assert_eq!(third["rows"], json!([{ "id": ids(v1)[2] }]), "{v1}");
        assert_eq!(sound(dir.path()), ["ok"], "{v1}");
    }
}

/// A version is held to a copy whether or not it adds (delta review N2). Plant: `adds` comparing only a version that
/// adds.
#[test]
fn a_version_that_only_changes_is_refused_at_a_copy() {
    let v1 = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, n INTEGER);\n";
    let dir = tempfile::tempdir().unwrap();
    let ana_states = states(dir.path(), 1);
    let ana = ana_states.carry("g", "board", v1).unwrap();
    write(&ana, json!({ "id": "c1", "title": "milk" })).unwrap();
    for v2 in [
        "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title INTEGER, n INTEGER);\n",
        "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, n INTEGER DEFAULT 0);\n",
    ] {
        let checked = svrngs_db::check(v2, Some(v1)).map(drop);
        assert!(checked.is_err(), "{v2}");
        assert_eq!(ana_states.widen(&ana, v2), checked, "{v2}");
    }
    write(&ana, json!({ "id": "c2", "title": "tea" })).unwrap();
    assert_eq!(
        rows(&ana, "SELECT id, title FROM cards ORDER BY id")
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
