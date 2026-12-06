//! cr-sqlite on every connection from the first open, however many threads race (e-build-2026-11-22/), via
//! `SQLITE_EXTRA_AUTOEXT`. Plant: EXTRA_INIT.

// Linked for its object, which holds cr-sqlite and the shim SQLite calls.
extern crate svrngs_db;

use std::sync::{Arc, Barrier};

use rusqlite::Connection;

const CHILD: &str = "SVRNGS_DB_FIRST_OPEN_CHILD";

#[test]
fn every_connection_has_cr_sqlite_from_the_first_open_on() {
    if std::env::var_os(CHILD).is_some() {
        let start = Arc::new(Barrier::new(32));
        let threads = (0..32).map(|_| {
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                let conn = Connection::open_in_memory().unwrap();
                let site = conn.query_row("SELECT crsql_site_id()", [], |r| r.get::<_, Vec<u8>>(0));
                site.map(|s| s.len()).map_err(|e| e.to_string())
            })
        });
        let opened: Vec<_> = threads
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        let without = opened.iter().filter(|o| o.is_err()).count();
        assert_eq!(without, 0, "connections without cr-sqlite: {opened:?}");
        return;
    }
    let me = std::env::current_exe().unwrap();
    let mut failed = Vec::new();
    for run in 0..100 {
        let child = std::process::Command::new(&me)
            .args([
                "--exact",
                "every_connection_has_cr_sqlite_from_the_first_open_on",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        if !child.status.success() {
            failed.push((
                run,
                String::from_utf8_lossy(&child.stderr)
                    .lines()
                    .find(|l| l.contains("without"))
                    .map(str::to_owned),
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of 100 processes opened a connection without cr-sqlite: {:?}",
        failed.len(),
        failed.first()
    );
}
