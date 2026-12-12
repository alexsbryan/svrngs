//! What a `schema.sql` may make, by `svrngs check` and at open (`src/schema.rs`; MAGNETS_BUILD S5): each refusal pinned
//! by its words, with its plant.

use svrngs_db::{Refused, SigningKey, States, check};

/// `schema` refused by the check: its words, or a panic naming what it took.
fn refused(schema: &str) -> String {
    match check(schema, None) {
        Err(Refused::Schema(words)) => words.to_string(),
        other => panic!("{schema}\nnot refused as a schema: {other:?}"),
    }
}

/// **cr-sqlite's six refusals, each said with its fix** (`tableinfo.rs:1044-1106`). Plant: `SHAPES` without its UNIQUE
/// row ("no words for why yet").
#[test]
fn cr_sqlite_s_six_refusals_are_each_said_with_their_fix() {
    let six = [
        (
            "CREATE TABLE notes (body TEXT);",
            "has no primary key, or its key can be NULL",
        ),
        (
            "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);",
            "`INTEGER PRIMARY KEY` needs NOT NULL too",
        ),
        (
            "CREATE TABLE seats (row INTEGER NOT NULL, seat INTEGER, PRIMARY KEY (row, seat));",
            "Part of the primary key of seats can be NULL",
        ),
        (
            "CREATE TABLE people (id TEXT PRIMARY KEY NOT NULL, email TEXT UNIQUE);",
            "people has a UNIQUE column or index",
        ),
        (
            "CREATE TABLE people (id TEXT PRIMARY KEY NOT NULL, email TEXT);\nCREATE UNIQUE INDEX people_email ON people (email);",
            "people has a UNIQUE column or index",
        ),
        (
            "CREATE TABLE lists (id TEXT PRIMARY KEY NOT NULL);\nCREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, list TEXT REFERENCES lists (id));",
            "cards has a foreign key (REFERENCES)",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL);",
            "a NOT NULL column with no DEFAULT",
        ),
        (
            "CREATE TABLE notes (id TEXT PRIMARY KEY NOT NULL, autoincrement_note TEXT);",
            "has the word autoincrement in it",
        ),
    ];
    for (schema, said) in six {
        let words = refused(schema);
        println!("MEASURE {schema}\n  {words}");
        assert!(words.contains(said), "{schema}: {words}");
        assert!(words.contains("To fix it"), "{words}");
    }
}

/// **What the schema's authorizer refuses is said, with its fix**; SQL SQLite can't run, in SQLite's words. Plant: a
/// silent authorizer (not authorized).
#[test]
fn what_the_schema_s_authorizer_refuses_is_said_with_its_fix() {
    let cards = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\n";
    let refusals = [
        (
            "CREATE TABLE log (id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, line TEXT);".into(),
            "says AUTOINCREMENT",
        ),
        (
            format!("{cards}CREATE TRIGGER gone AFTER DELETE ON cards BEGIN SELECT 1; END;"),
            "for CreateTrigger",
        ),
        (
            format!("{cards}CREATE VIEW titles AS SELECT title FROM cards;"),
            "for CreateView",
        ),
        (
            "CREATE VIRTUAL TABLE search USING fts5(body);".into(),
            "for CreateVtable",
        ),
        (
            "CREATE TABLE svrngs_sets (id TEXT PRIMARY KEY NOT NULL);".into(),
            "for CreateTable { table_name: \"svrngs_sets\" }",
        ),
        (format!("{cards}COMMIT;"), "for Transaction"),
    ];
    for (schema, said) in refusals {
        let words = refused(&schema);
        println!("MEASURE {schema}\n  {words}");
        assert!(words.contains(said), "{schema}: {words}");
        assert!(words.contains("To fix it"), "{words}");
    }
    let unrun = check("CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL,);", None).unwrap_err();
    assert!(
        unrun
            .to_string()
            .starts_with("SQLite couldn't run it: schema.sql: near \")\": syntax error"),
        "{unrun}"
    );
}

/// **An index is made**: SQLite asks for a `REINDEX` as it makes one (magnets-spikes/README.md S5). Plant:
/// `schema_rule` without its `Reindex` arm.
#[test]
fn an_index_is_made() {
    let schema = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, col TEXT);\nCREATE INDEX cards_col ON cards (col);";
    assert_eq!(check(schema, None), Ok(vec![("cards".into(), false, vec![])]));
}

/// **A key compared as anything but BINARY is refused**: NOCASE folds 'Cat' and 'cat', so copies diverge silently (S5).
/// Plant: no collation query.
#[test]
fn a_key_compared_as_anything_but_binary_is_refused() {
    for schema in [
        "CREATE TABLE tags (name TEXT PRIMARY KEY NOT NULL COLLATE NOCASE, n INTEGER);",
        "CREATE TABLE tags (name TEXT NOT NULL COLLATE NOCASE, n INTEGER, PRIMARY KEY (name)) STRICT;",
    ] {
        let words = refused(schema);
        assert!(
            words.starts_with("The primary key of tags compares text as NOCASE"),
            "{words}"
        );
    }
    let plain = "CREATE TABLE tags (name TEXT PRIMARY KEY NOT NULL, label TEXT COLLATE NOCASE);";
    assert_eq!(
        check(plain, None),
        Ok(vec![("tags".into(), false, vec![])]),
        "a column outside the key may fold"
    );
}

/// **An owned table's person_key is TEXT, BINARY, first in a STRICT key** (APP_STATE §4); elsewhere refused. Plant:
/// each person_key arm off.
#[test]
fn an_owned_table_s_person_key_is_text_first_in_a_strict_key() {
    let votes = |cols: &str, key: &str, strict: &str| {
        format!("CREATE TABLE votes ({cols}, film TEXT NOT NULL, yes INTEGER, PRIMARY KEY ({key})){strict};")
    };
    let text = "person_key TEXT NOT NULL";
    let refusals = [
        (
            votes(text, "person_key, film", ""),
            "In votes, person_key is in a table that isn't STRICT",
        ),
        (
            votes(text, "film, person_key", " STRICT"),
            "In votes, person_key isn't first in its primary key",
        ),
        (
            votes("person_key TEXT", "film", " STRICT"),
            "In votes, person_key isn't first in its primary key",
        ),
        (
            votes("person_key BLOB NOT NULL", "person_key, film", " STRICT"),
            "In votes, person_key isn't TEXT",
        ),
        (
            votes("person_key TEXT NOT NULL COLLATE NOCASE", "person_key, film", " STRICT"),
            "compares text as NOCASE",
        ),
    ];
    let missed: Vec<_> = (refusals.iter())
        .filter(|(schema, said)| !check(schema, None).is_err_and(|r| r.to_string().contains(said)))
        .collect();
    assert_eq!(missed, Vec::<&(String, &str)>::new(), "each refused in its words");
    let schema =
        votes(text, "person_key, film", " STRICT") + "\nCREATE TABLE films (id TEXT PRIMARY KEY NOT NULL, title TEXT);";
    assert_eq!(
        check(&schema, None),
        Ok(vec![("films".into(), false, vec![]), ("votes".into(), true, vec![])])
    );
}

/// **A schema that follows another only adds to it** (APP_STATE §4; invariant 14), refusals naming the column or index.
/// Plants: no `follows`; checks off.
#[test]
fn a_schema_that_follows_another_only_adds_to_it() {
    let was = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);";
    let lines = "CREATE TABLE cards (\n  id TEXT PRIMARY KEY NOT NULL,\n  title TEXT\n);\nCREATE INDEX cards_title ON cards (title);";
    let grown = "CREATE TABLE cards (\n  id TEXT PRIMARY KEY NOT NULL,\n  title text, -- its words\n  note TEXT\n);\nCREATE INDEX cards_title ON cards (title);\n\
        CREATE INDEX cards_note ON cards (note);\nCREATE TABLE lists (id TEXT PRIMARY KEY NOT NULL);";
    assert_eq!(
        check(grown, Some(lines)),
        Ok(vec![("cards".into(), false, vec![]), ("lists".into(), false, vec![])])
    );
    let refusals = [
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL);",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title INTEGER);",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL DEFAULT '');",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE cards (id TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', PRIMARY KEY (id, title));",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE board (id TEXT PRIMARY KEY NOT NULL, title TEXT);",
            "drops or changes cards.id",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, note TEXT NOT NULL DEFAULT '');",
            "adds cards.note",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT, note TEXT DEFAULT 'none');",
            "adds cards.note",
        ),
        (
            "CREATE TABLE cards (id TEXT NOT NULL, title TEXT, n INTEGER NOT NULL, PRIMARY KEY (id, n));",
            "adds cards.n",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, note TEXT, title TEXT);",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT DEFAULT 'none');",
            "drops or changes cards.title",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT) STRICT;",
            "drops or changes cards.id",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\nCREATE INDEX cards_title ON cards (title, id);",
            "drops or changes cards_title",
        ),
        (
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT COLLATE NOCASE);\nCREATE INDEX cards_title ON cards (title);",
            "drops or changes cards_title",
        ),
    ];
    for (now, said) in refusals {
        let was = if now.contains("INDEX") { lines } else { was };
        let words = match check(now, Some(was)) {
            Err(Refused::Schema(w)) => w.to_string(),
            other => panic!("{now}\nnot refused: {other:?}"),
        };
        println!("MEASURE {now}\n  {words}");
        assert!(words.contains(said), "{now}: {words}");
    }
}

/// **One decider: a database is made by the check's rule**, refused in the same words. Plant: `limits`' collation query
/// off (NOCASE key opens).
#[test]
fn a_database_is_refused_in_the_check_s_words() {
    let dir = tempfile::tempdir().unwrap();
    let states = States::new(dir.path(), SigningKey::from_bytes(&[1; 32]));
    let schema = "CREATE TABLE tags (name TEXT PRIMARY KEY NOT NULL COLLATE NOCASE, n INTEGER);";
    let opened = states.open("g", "tags", Some(schema)).err();
    assert_eq!(opened, check(schema, None).err());
    assert!(opened.is_some_and(|r| r.said() == svrngs_db::SqlWord::Schema));
}

/// **What svrngs can't keep alike is refused wherever a schema is read**: WITHOUT ROWID, GENERATED. Plant: `limits`
/// without its rowid and GENERATED arm.
#[test]
fn what_svrngs_can_t_keep_alike_is_refused_wherever_a_schema_is_read() {
    let was = "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT);";
    let unplain = [
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT) WITHOUT ROWID;",
            "In t, the table is WITHOUT ROWID",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, a TEXT GENERATED ALWAYS AS ('x') VIRTUAL, b TEXT, c TEXT);",
            "In t, a is GENERATED",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, a TEXT, b TEXT, n INTEGER GENERATED ALWAYS AS (1) STORED);",
            "In t, n is GENERATED",
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let states = States::new(dir.path(), SigningKey::from_bytes(&[1; 32]));
    for (n, (schema, said)) in unplain.into_iter().enumerate() {
        let opened = states.open("g", &format!("t{n}"), Some(schema)).err();
        let read = [check(schema, None).err(), check(schema, Some(was)).err(), opened];
        for words in read.map(|r| r.map(|r| r.to_string()).unwrap_or_default()) {
            println!("MEASURE {schema}\n  {words}");
            assert!(
                words.starts_with(said) && words.contains("To fix it"),
                "{schema}: {words}"
            );
        }
    }
}

/// An index of `v` concatenated `leaves` times, a balanced `||` tree calling no function: each entry is the row times
/// `leaves` (delta review D2).
fn concatenated(leaves: usize) -> String {
    let mut terms = vec!["v".to_string(); leaves];
    while terms.len() > 1 {
        terms = (terms.chunks(2).map(|c| c.join("||")))
            .map(|t| format!("({t})"))
            .collect();
    }
    format!("CREATE INDEX t_v ON t {};", terms[0])
}

/// **schema.sql only declares; no expression of it ever runs** (APP_STATE §4; review P7; delta D2, N1). Plants: writes
/// allowed; code before this commit.
#[test]
fn schema_sql_only_declares() {
    let t = "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT, n INTEGER);\n";
    let long = "x".repeat(svrngs_db::ANSWER_MOST);
    let refusals = [
        (
            format!(
                "{t}INSERT INTO t VALUES ('1', zeroblob(300000000), 1);\nINSERT INTO t VALUES ('2', zeroblob(300000000), 2);\n"
            ),
            "asks SQLite for Insert { table_name: \"t\" }",
        ),
        (format!("{t}UPDATE t SET v = NULL;"), "asks SQLite for Update"),
        (
            format!("{t}{}", concatenated(16384)),
            "The index t_v orders an expression",
        ),
        (
            format!("{t}CREATE INDEX t_v ON t (v || n);"),
            "The index t_v orders an expression",
        ),
        (
            format!("{t}CREATE INDEX t_v ON t (v, -n);"),
            "The index t_v orders an expression",
        ),
        (
            format!("{t}CREATE INDEX t_v ON t (datetime('now', v));"),
            "schema.sql calls datetime",
        ),
        (format!("{t}CREATE INDEX t_n ON t (abs(n));"), "schema.sql calls abs"),
        (
            format!("{t}CREATE INDEX t_v ON t (v) WHERE v IS NOT NULL;"),
            "The index t_v has a WHERE",
        ),
        (
            format!("{t}CREATE INDEX t_v ON t (v) WHERE lower(v) = v;"),
            "schema.sql calls lower",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT CHECK (0));".into(),
            "The table t has a CHECK",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, lo INTEGER, hi INTEGER, CHECK (lo <= hi));".into(),
            "The table t has a CHECK",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT CHECK (length(v) < 9));".into(),
            "schema.sql calls length",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v BLOB DEFAULT (randomblob(4000000)));".into(),
            "schema.sql calls randomblob",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT DEFAULT CURRENT_TIMESTAMP);".into(),
            "schema.sql calls CURRENT_TIMESTAMP",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, n INTEGER DEFAULT (1 + 1));".into(),
            "In t, the DEFAULT of n isn't one short value",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT DEFAULT ('a' || 'b'));".into(),
            "In t, the DEFAULT of v isn't one short value",
        ),
        (
            "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT DEFAULT -'x');".into(),
            "In t, the DEFAULT of v isn't one short value",
        ),
        (
            format!("CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT DEFAULT '{long}');"),
            "In t, the DEFAULT of v isn't one short value",
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let states = States::new(dir.path(), SigningKey::from_bytes(&[1; 32]));
    let copy = states.open("g", "t", Some(t)).unwrap();
    for (schema, said) in refusals {
        let words = refused(&schema);
        println!("MEASURE {}\n  {words}", &schema[..schema.len().min(200)]);
        assert!(words.contains(said) && words.contains("To fix it"), "{schema}: {words}");
        let held = states.widen(&copy, &schema).map_err(|r| r.to_string());
        assert_eq!(held, Err(words), "a version held against a copy, refused alike");
    }
    let declared = "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, v TEXT COLLATE NOCASE, n INTEGER NOT NULL DEFAULT -1,\n\
        c TEXT DEFAULT 'it''s', r REAL DEFAULT +1.5e3, b BLOB DEFAULT x'00ff', z DEFAULT NULL, s TEXT DEFAULT '');\n\
        CREATE INDEX t_v ON t (v DESC, n COLLATE BINARY);";
    assert_eq!(check(declared, None), Ok(vec![("t".into(), false, vec![])]));
}

/// **A file column is TEXT, and the check names each one** (APP_FILES.md §4); `profile` is not one. Plant: code before
/// this commit (photo_FILE INTEGER).
#[test]
fn a_file_column_is_text_and_the_check_names_each_one() {
    for schema in [
        "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, photo_FILE INTEGER);",
        "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, file BLOB);",
        "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, poster_file);",
    ] {
        let words = refused(schema);
        println!("MEASURE {schema}\n  {words}");
        assert!(
            words.contains("names a file") && words.contains("To fix it"),
            "{schema}: {words}"
        );
    }
    let taken = "CREATE TABLE t (id TEXT PRIMARY KEY NOT NULL, photo_file TEXT, File text, profile TEXT);";
    let files = vec!["photo_file".to_string(), "File".to_string()];
    assert_eq!(check(taken, None), Ok(vec![("t".into(), false, files)]));
}
