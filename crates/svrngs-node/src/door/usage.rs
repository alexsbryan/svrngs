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

use super::feed::{Event, Outcome, State};

#[derive(Clone)]
pub(super) struct Usage(mpsc::Sender<Ask>);

enum Ask {
    Fault(&'static str),
    Began(String, i64),
    Ended(String, u64, u64, bool),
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
                    Ask::Began(lend, at) => conn.execute(
                        "INSERT INTO usage (lend, requests, last_at) VALUES (?1, 1, ?2)
                        ON CONFLICT(lend) DO UPDATE SET requests=requests+1, last_at=?2",
                        params![lend, at],
                    ),
                    Ask::Ended(lend, received, out, error) => conn.execute(
                        "UPDATE usage SET in_bytes=in_bytes+?2, out_bytes=out_bytes+?3, errors=errors+?4 WHERE lend=?1",
                        params![lend, received, out, error],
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

    /// The totals' one feed, an ask's [`Event`]: a request counted at its
    /// time as it begins; as it ends, its bodies' bytes, and an error
    /// unless it was answered under 400.
    pub(super) fn said(&self, event: &Event) {
        let lend = event.lend.clone();
        let ask = match event.state {
            State::Began => match super::unix_secs(event.at) {
                Some(at) => Ask::Began(lend, at),
                None => Ask::Fault("clock before 1970"),
            },
            State::Ended {
                outcome,
                received,
                out,
                ..
            } => {
                let answered = matches!(outcome, Outcome::Answered { status } if status < 400);
                Ask::Ended(lend, received, out, !answered)
            }
        };
        let _ = self.0.send(ask);
    }

    pub(super) async fn read(&self) -> Result<Snapshot, String> {
        let (reply, read) = oneshot::channel();
        self.0.send(Ask::Read(reply)).map_err(|e| e.to_string())?;
        read.await.map_err(|e| e.to_string())?
    }
}

fn snapshot(db: &Connection) -> Result<Snapshot, String> {
    let read = || {
        let since = db.query_row("SELECT since FROM usage_meta", [], |r| r.get(0))?;
        let mut statement =
            db.prepare("SELECT lend, requests, errors, in_bytes, out_bytes, last_at FROM usage")?;
        let rows = statement.query_map([], |r| {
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
        })?;
        let lends = rows.collect::<Result<_, _>>()?;
        Ok(Snapshot { since, lends })
    };
    read().map_err(|e: rusqlite::Error| e.to_string())
}
