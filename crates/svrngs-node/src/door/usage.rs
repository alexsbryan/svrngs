// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP body bytes and requests observed at this computer's lend door.
//! One thread owns the local SQLite file; a failed write makes reads unreadable,
//! never a success-shaped zero. The service still answers when counting fails.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;

use rusqlite::{params, Connection};
use serde::Serialize;
use tokio::sync::oneshot;

#[derive(Clone)]
pub(super) struct Usage(mpsc::Sender<Ask>);

enum Ask {
    Fault(&'static str),
    Start(String, i64),
    In(String, u64),
    End(String, u64, bool),
    Read(oneshot::Sender<Result<Snapshot, String>>),
}

#[derive(Serialize)]
pub(crate) struct Snapshot {
    pub since: i64,
    pub lends: BTreeMap<String, Totals>,
}

#[derive(Serialize)]
pub(crate) struct Totals {
    pub requests: u64,
    pub errors: u64,
    pub in_bytes: u64,
    pub out_bytes: u64,
    pub last_at: i64,
}

impl Usage {
    pub(super) fn spawn(path: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let opened = path.map_or_else(Connection::open_in_memory, Connection::open);
            let mut db = opened.and_then(|db| {
                db.execute_batch("CREATE TABLE IF NOT EXISTS usage_meta (since INTEGER NOT NULL);
                    INSERT INTO usage_meta SELECT unixepoch() WHERE NOT EXISTS (SELECT 1 FROM usage_meta);
                    CREATE TABLE IF NOT EXISTS usage (
                        lend TEXT PRIMARY KEY, requests INTEGER NOT NULL DEFAULT 0, errors INTEGER NOT NULL DEFAULT 0,
                        in_bytes INTEGER NOT NULL DEFAULT 0, out_bytes INTEGER NOT NULL DEFAULT 0, last_at INTEGER NOT NULL DEFAULT 0
                    );")?;
                Ok(db)
            }).map_err(|e| e.to_string());
            while let Ok(ask) = rx.recv() {
                if let Ask::Fault(why) = ask {
                    tracing::warn!(target: "usage", why, "usage: the local count cannot be trusted");
                    db = Err(why.into());
                    continue;
                }
                if let Ask::Read(reply) = ask {
                    let _ = reply.send(db.as_ref().map_err(Clone::clone).and_then(snapshot));
                    continue;
                }
                let Ok(conn) = &mut db else { continue };
                let write = match ask {
                    Ask::Start(lend, at) => conn.execute(
                        "INSERT INTO usage (lend, requests, last_at) VALUES (?1, 1, ?2)
                        ON CONFLICT(lend) DO UPDATE SET requests=requests+1, last_at=?2",
                        params![lend, at],
                    ),
                    Ask::In(lend, bytes) => conn.execute(
                        "UPDATE usage SET in_bytes=in_bytes+?2 WHERE lend=?1",
                        params![lend, bytes],
                    ),
                    Ask::End(lend, bytes, error) => conn.execute(
                        "UPDATE usage SET out_bytes=out_bytes+?2, errors=errors+?3 WHERE lend=?1",
                        params![lend, bytes, error],
                    ),
                    Ask::Read(_) | Ask::Fault(_) => unreachable!(),
                };
                if let Err(e) = write {
                    tracing::warn!(target: "usage", error = %e, "usage: the local count failed; usage is unreadable until this computer restarts");
                    db = Err(e.to_string());
                }
            }
        });
        Self(tx)
    }

    pub(super) fn start(&self, lend: &str) {
        let Some(at) = super::unix_now() else {
            let _ = self.0.send(Ask::Fault("clock before 1970"));
            return;
        };
        let _ = self.0.send(Ask::Start(lend.into(), at));
    }

    pub(super) fn incoming(&self, lend: String, bytes: u64) {
        let _ = self.0.send(Ask::In(lend, bytes));
    }

    pub(super) fn end(&self, lend: String, bytes: u64, error: bool) {
        let _ = self.0.send(Ask::End(lend, bytes, error));
    }

    pub(super) async fn read(&self) -> Result<Snapshot, String> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Read(reply)).map_err(|e| e.to_string())?;
        read.await.map_err(|e| e.to_string())?
    }
}

fn snapshot(db: &Connection) -> Result<Snapshot, String> {
    let since = db
        .query_row("SELECT since FROM usage_meta", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let mut statement = db
        .prepare("SELECT lend, requests, errors, in_bytes, out_bytes, last_at FROM usage")
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Totals {
                    requests: r.get(1)?,
                    errors: r.get(2)?,
                    in_bytes: r.get(3)?,
                    out_bytes: r.get(4)?,
                    last_at: r.get(5)?,
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    let lends = rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(Snapshot { since, lends })
}
