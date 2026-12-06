// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from superfly/corrosion crates/corro-agent/src/agent/handlers.rs@e7295ff0
//! Keeps a database's file near the size of what it keeps (APP_STATE.md §4 "What is kept"), forked from Corrosion's
//! vacuum and WAL checkpoint, trimmed.

use rusqlite::Connection;

use crate::{Db, Refused, fault};

/// From this many free pages they are given back: Corrosion's
/// `MAX_DB_FREE_PAGES` (handlers.rs:622).
const FREE_MOST: u64 = 10_000;

/// Pages each step of the vacuum gives back: Corrosion's
/// `incremental_vacuum(1000)` (handlers.rs:575).
const STEP: &str = "PRAGMA incremental_vacuum(1000)";

/// A WAL longer than this is truncated: Corrosion's default
/// `wal_threshold_mb`, 5 GiB (corro-types `config.rs:45-48`).
const WAL_MOST: u64 = 5 << 30;

/// How long a truncation waits for the database, in ms: Corrosion's base busy timeout (handlers.rs `calc_busy_timeout`,
/// :678-700).
const BUSY_MS: u64 = 30_000;

impl Db {
    /// Gives back free pages stepwise while [`FREE_MOST`] or more are free, and truncates the WAL past [`WAL_MOST`];
    /// returns pages freed and if truncated.
    pub fn tidy(&self) -> Result<(u64, bool), Refused> {
        self.tidied(&self.conn()).map_err(fault)
    }

    /// [`Self::tidy`] on this database's connection: Corrosion's `vacuum_db`,
    /// then its `wal_checkpoint_over_threshold`.
    fn tidied(&self, conn: &Connection) -> rusqlite::Result<(u64, bool)> {
        let count = |p: &str| conn.pragma_query_value(None, p, |r| r.get::<_, u64>(0));
        let (incremental, before) = (count("auto_vacuum")? == 2, count("freelist_count")?);
        let mut free = before;
        while incremental && free >= FREE_MOST {
            conn.prepare(STEP)?.query_map([], |_| Ok(()))?.count();
            free = count("freelist_count")?;
        }
        let wal = conn.path().and_then(|p| std::fs::metadata(format!("{p}-wal")).ok());
        let wal = wal.map_or(0, |m| m.len());
        tracing::debug!(target: "state", group = self.group, app = self.app, incremental, before, free, wal, "state: a database's free pages given back past its bound, where it was made to, and its WAL truncated past its own");
        Ok((before - free, wal > WAL_MOST && self.truncate(conn)?))
    }

    /// Corrosion's `wal_checkpoint`: the WAL folded in and truncated under [`BUSY_MS`], the connection's timeout
    /// restored; false if busy past it.
    fn truncate(&self, conn: &Connection) -> rusqlite::Result<bool> {
        let busy: u64 = conn.pragma_query_value(None, "busy_timeout", |r| r.get(0))?;
        conn.pragma_update(None, "busy_timeout", BUSY_MS)?;
        let held: bool = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        conn.pragma_update(None, "busy_timeout", busy)?;
        if held {
            tracing::warn!(target: "state", group = self.group, app = self.app, "state: a database's WAL couldn't be truncated, as it was busy past the timeout");
        }
        Ok(!held)
    }
}
