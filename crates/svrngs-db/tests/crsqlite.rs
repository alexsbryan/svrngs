//! cr-sqlite is loaded on every connection by the shim, no Rust calling it. Plant: `LIBSQLITE3_FLAGS= cargo test -p
//! svrngs-db --test crsqlite` fails.

// Linked for its object, which holds cr-sqlite and the shim SQLite calls.
extern crate svrngs_db;

use rusqlite::Connection;

#[test]
fn every_connection_opens_with_cr_sqlite() {
    let conn = Connection::open_in_memory().unwrap();
    let site = conn.query_row("SELECT crsql_site_id()", [], |r| r.get::<_, Vec<u8>>(0));
    assert_eq!(site.expect("cr-sqlite's functions, on a plain connection").len(), 16);
    conn.execute_batch("CREATE TABLE t (id TEXT NOT NULL PRIMARY KEY, v INTEGER)")
        .unwrap();
    conn.query_row("SELECT crsql_as_crr('t')", [], |_| Ok(())).unwrap();
    conn.execute("INSERT INTO t VALUES ('a', 1)", []).unwrap();
    let changes: i64 = conn
        .query_row("SELECT count(*) FROM crsql_changes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(changes, 1, "the insert's change, as cr-sqlite reads it");
}
