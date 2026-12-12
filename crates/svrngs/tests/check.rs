//! `svrngs check <folder> [<earlier>]` as a developer runs it: an app's `schema.sql` held to svrngs-db's rule
//! (`schema.rs`), beside its page's findings.

use std::path::Path;
use std::process::Command;

/// An app's folder under `root`, named `name`, with an `index.html` and,
/// given one, a `schema.sql`.
fn app(root: &Path, name: &str, schema: Option<&str>) -> std::path::PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("index.html"),
        "<!doctype html><title>Board</title>\n",
    )
    .unwrap();
    if let Some(schema) = schema {
        std::fs::write(dir.join("schema.sql"), schema).unwrap();
    }
    dir
}

/// `svrngs check` with `args`: whether it passed, and what it said.
fn checked(args: &[&Path]) -> (bool, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_svrngs"))
        .arg("check")
        .args(args)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout) + String::from_utf8_lossy(&ran.stderr);
    println!("MEASURE svrngs check {args:?}: {said}");
    (ran.status.success(), said.into_owned())
}

/// `svrngs check` reads schema.sql by svrngs-db's rule: names each table, refuses what the rule refuses with its fix.
/// Plant: schema.sql not read.
#[test]
fn svrngs_check_reads_schema_sql_by_svrngs_db_s_rule() {
    let root = tempfile::tempdir().unwrap();
    let cards = "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, title TEXT);\n";
    let votes = "CREATE TABLE votes (person_key TEXT NOT NULL, card TEXT NOT NULL, yes INTEGER, PRIMARY KEY (person_key, card)) STRICT;\n";
    let board = app(root.path(), "board", Some(&format!("{cards}{votes}")));
    let (passed, said) = checked(&[&board]);
    assert!(passed, "{said}");
    assert!(said.contains("Its database's tables: cards, any member's to change. votes, each row its person's own."), "{said}");
    let photos =
        "CREATE TABLE photos (id TEXT PRIMARY KEY NOT NULL, photo_file TEXT, poster_file TEXT);\n";
    let (passed, said) = checked(&[&app(root.path(), "photos", Some(photos))]);
    assert!(passed && said.contains("photos, any member's to change. photo_file names a file. poster_file names a file."), "{said}");

    let tags = app(
        root.path(),
        "tags",
        Some("CREATE TABLE tags (name TEXT PRIMARY KEY NOT NULL COLLATE NOCASE);\n"),
    );
    let (passed, said) = checked(&[&tags]);
    assert!(!passed, "{said}");
    assert!(
        said.contains("schema.sql: The primary key of tags compares text as NOCASE"),
        "{said}"
    );
    let seeded = app(
        root.path(),
        "seeded",
        Some("CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL);\nINSERT INTO cards VALUES ('c1');\n"),
    );
    let (passed, said) = checked(&[&seeded]);
    assert!(!passed, "{said}");
    assert!(
        said.contains("schema.sql: schema.sql asks SQLite for Insert"),
        "{said}"
    );

    let wide = (1..33).map(|i| format!(", c{i} TEXT")).collect::<String>();
    for (name, schema, words) in [
        (
            "checked",
            "CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL, n INTEGER CHECK (n > 0));\n".into(),
            "The table cards has a CHECK",
        ),
        (
            "sorted",
            format!("{cards}CREATE INDEX cards_t ON cards (title || id);\n"),
            "The index cards_t orders an expression",
        ),
        (
            "wide",
            format!("CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL{wide});\n"),
            "has at most 32 columns",
        ),
    ] {
        let (passed, said) = checked(&[&app(root.path(), name, Some(&schema))]);
        assert!(
            !passed && said.contains(words) && said.contains("To fix it"),
            "{said}"
        );
    }

    let dropped = app(
        root.path(),
        "dropped",
        Some("CREATE TABLE cards (id TEXT PRIMARY KEY NOT NULL);\n"),
    );
    let (passed, said) = checked(&[&dropped, &board]);
    assert!(!passed, "{said}");
    assert!(
        said.contains("schema.sql drops or changes cards.title, which the version it follows has"),
        "{said}"
    );
    assert!(
        checked(&[&board, &dropped]).0,
        "adding title back to the version that lacks it grows"
    );

    let (passed, said) = checked(&[&board, &root.path().join("nowhere")]);
    assert!(
        !passed && said.contains("nowhere holds no index.html"),
        "{said}"
    );
    assert!(
        checked(&[&board, &app(root.path(), "plain", None)]).0,
        "a database where there was none grows"
    );
}

/// `svrngs check <port>`'s report is on stdout whatever it finds (INTERFACE §15.7 row 14). Plant: a report that did not
/// pass on stderr.
#[test]
fn a_port_s_report_is_on_stdout_whatever_it_finds() {
    let here = tempfile::tempdir().unwrap();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port().to_string();
    drop(free);
    let ran = Command::new(env!("CARGO_BIN_EXE_svrngs"))
        .args(["check", &port])
        .current_dir(here.path())
        .env("SVRNGS_DIR", here.path().join("data"))
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert_eq!(ran.status.code(), Some(3), "stdout: {out}; stderr: {err}");
    let nothing = format!("nothing answered on port {port}");
    assert!(out.contains(&nothing), "stdout: {out}; stderr: {err}");
    assert!(!err.contains(&nothing), "stderr: {err}");
}
