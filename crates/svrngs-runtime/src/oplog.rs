// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai oplog/src/lib.rs@e1a43bcd2
//! [`Op`] and [`Oplog`]: one append-only JSONL journal for three tenants, replacing three hand-copied logs (measured
//! 2026-08-20).

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::marker::PhantomData;
use std::path::PathBuf;

pub use svrngs_core::{Journaled, Op, SkippedLine};

/// What can go wrong writing or reading a journal; `corpus-engine`'s `From` bridge maps both onto its old variants and
/// text (ARCH §18.3).
#[derive(Debug, thiserror::Error)]
pub enum OplogError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Serialising an op to its JSONL line failed. `log` is [`Journaled::LABEL`].
    #[error("{log}: serialise: {source}")]
    Serialise {
        log: &'static str,
        source: serde_json::Error,
    },
}

pub type Result<T> = std::result::Result<T, OplogError>;

// ── The journal ──────────────────────────────────────────────

/// Append-only JSONL journal at `<dir>/<K::FILE>`, one [`Op`] per line: the record of every decision, from which
/// current state is derived, not stored.
pub struct Oplog<K> {
    path: PathBuf,
    _kind: PhantomData<fn() -> K>,
}

impl<K: Journaled> Oplog<K> {
    /// Points at the log inside `dir` without touching the filesystem; the directory is created on first append.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            path: dir.into().join(K::FILE),
            _kind: PhantomData,
        }
    }

    /// `ops` as the log's lines, each ending in a newline.
    fn lines(ops: &[Op<K>]) -> Result<String> {
        let mut buf = String::new();
        for op in ops {
            let line = serde_json::to_string(op).map_err(|e| OplogError::Serialise {
                log: K::LABEL,
                source: e,
            })?;
            buf.push_str(&line);
            buf.push('\n');
        }
        Ok(buf)
    }

    /// Append several ops in one open. Creates the parent directory on
    /// first write.
    pub fn append_all(&self, ops: &[Op<K>]) -> Result<()> {
        if ops.is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(OplogError::Io)?;
        }
        let mut f = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&self.path)?;
        let mut buf = Self::lines(ops)?;
        // A torn last line is ended first, so this batch starts its own line and the fragment stays malformed (#191).
        // `seek` refuses an empty file's -1.
        let mut last = [b'\n'];
        if f.seek(SeekFrom::End(-1)).is_ok() {
            f.read_exact(&mut last).map_err(OplogError::Io)?;
        }
        if last[0] != b'\n' {
            tracing::warn!(log = K::LABEL, path = %self.path.display(), "oplog: the last line is torn; ended before this append");
            buf.insert(0, '\n');
        }
        // One write for the whole batch, so `O_APPEND`'s atomicity covers it: two calls let a second writer split a
        // line.
        f.write_all(buf.as_bytes()).map_err(OplogError::Io)?;
        // Durability is the point of a journal: without it a power cut silently loses ops the caller was told succeeded
        // (§18.3).
        f.sync_data().map_err(OplogError::Io)?;
        tracing::debug!(
            log = K::LABEL,
            ops = ops.len(),
            path = %self.path.display(),
            "oplog: append_all"
        );
        Ok(())
    }

    /// Every op in append order, plus the lines skipped (unparseable, newer `v`, or torn), so a caller can tell a
    /// corrupt log from a clean one (ARCH §18.3).
    pub fn read_all_with_skips(&self) -> Result<(Vec<Op<K>>, Vec<SkippedLine>)> {
        if !self.path.exists() {
            return Ok((Vec::new(), Vec::new()));
        }
        let text = fs::read_to_string(&self.path).map_err(OplogError::Io)?;
        let whole = text.rfind('\n').map_or(0, |i| i + 1);
        let (ops, mut skipped) = self.judged(&text[..whole], 0);
        let lines = text[..whole].matches('\n').count() as u64;
        skipped.extend(self.torn(&text[whole..], lines));
        Ok((ops, skipped))
    }

    /// `rest` after the last newline, if any: a gap at line `lines + 1`, not ended, whatever it parses as, until the
    /// next append ends it.
    fn torn(&self, rest: &str, lines: u64) -> Option<SkippedLine> {
        let line = lines + 1;
        let torn = !rest.trim().is_empty();
        tracing::debug!(log = K::LABEL, path = %self.path.display(), line, torn, "oplog: the last line read as not ended when the file does not end it");
        let error = "not ended: the file stops partway through it".to_string();
        torn.then_some(SkippedLine::Malformed { line, error })
    }

    /// Each line of `text` judged by [`read_lines`], numbered after the first `before`, skips warned with the file: the
    /// one reading both readers make.
    fn judged(&self, text: &str, before: u64) -> (Vec<Op<K>>, Vec<SkippedLine>) {
        let read = read_lines(text.lines(), before);
        for skip in &read.1 {
            tracing::warn!(log = K::LABEL, path = %self.path.display(), ?skip, "oplog: a line this build cannot use, skipped");
        }
        read
    }

    /// Ops appended since `cursor`, and the next cursor; whole lines only. A replaced or shorter file restarts from the
    /// top, flagged [`Tail::restarted`].
    pub fn read_since(&self, cursor: Cursor) -> Result<Tail<K>> {
        let mut file = match fs::File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Tail {
                    ops: Vec::new(),
                    skipped: Vec::new(),
                    torn: None,
                    cursor: Cursor::default(),
                    restarted: cursor != Cursor::default(),
                });
            }
            Err(e) => return Err(OplogError::Io(e)),
        };
        let meta = file.metadata().map_err(OplogError::Io)?;
        let file_id = file_identity(&file, &meta);
        let restarted = file_id.is_none() || file_id != cursor.file || meta.len() < cursor.end;
        let start = if restarted { 0 } else { cursor.end };
        file.seek(SeekFrom::Start(start)).map_err(OplogError::Io)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(OplogError::Io)?;
        let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let text = std::str::from_utf8(&bytes[..whole])
            .map_err(|e| OplogError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
        let before = if restarted { 0 } else { cursor.lines };
        let (ops, skipped) = self.judged(text, before);
        let lines = before + text.matches('\n').count() as u64;
        let torn = self.torn(&String::from_utf8_lossy(&bytes[whole..]), lines);
        tracing::debug!(
            log = K::LABEL,
            path = %self.path.display(),
            from = start,
            bytes = whole,
            ops = ops.len(),
            skipped = skipped.len(),
            restarted,
            "oplog: read since cursor"
        );
        Ok(Tail {
            ops,
            skipped,
            torn,
            cursor: Cursor {
                file: file_id,
                end: start + whole as u64,
                lines,
            },
            restarted,
        })
    }
}

/// Each non-blank line judged and numbered after `before`: the ops, and each non-op with its reason. Reads no file and
/// logs nothing.
pub(crate) fn read_lines<'a, K: Journaled>(
    lines: impl Iterator<Item = &'a str>,
    before: u64,
) -> (Vec<Op<K>>, Vec<SkippedLine>) {
    #[derive(serde::Deserialize)]
    struct LinePeek {
        v: u32,
    }
    let (mut ops, mut skipped) = (Vec::new(), Vec::new());
    for (n, text) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let line = before + n as u64 + 1;
        // A line that parses is an op whatever its `v` (outside what it signs); `v` only names why an unparseable line
        // failed: NewerVersion, not Malformed.
        match serde_json::from_str(text) {
            Ok(op) => ops.push(op),
            Err(e) => skipped.push(match serde_json::from_str::<LinePeek>(text) {
                Ok(LinePeek { v }) if v > K::UNDERSTANDS => SkippedLine::NewerVersion { line, v },
                _ => SkippedLine::Malformed {
                    line,
                    error: e.to_string(),
                },
            }),
        }
    }
    (ops, skipped)
}

/// Where [`Oplog::read_since`] stopped: the file, the byte after the last whole line, and lines before it (blank
/// included). Default: nothing read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cursor {
    file: Option<(u64, u64)>,
    end: u64,
    lines: u64,
}

/// What [`Oplog::read_since`] found.
#[derive(Debug)]
pub struct Tail<K> {
    /// The ops past the cursor, in append order.
    pub ops: Vec<Op<K>>,
    /// The whole lines past the cursor this build could not use.
    pub skipped: Vec<SkippedLine>,
    /// The last line, when the file does not end it.
    pub torn: Option<SkippedLine>,
    /// Where the next read starts.
    pub cursor: Cursor,
    /// The read began at the top of the file, not at the cursor: whatever the
    /// caller folded from earlier reads no longer describes this file.
    pub restarted: bool,
}

/// The file's (device, inode), or Windows' (volume serial, index), so a rename over the path is seen; without one every
/// read restarts, never wrong.
#[cfg(unix)]
fn file_identity(_file: &fs::File, meta: &fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

#[cfg(windows)]
fn file_identity(file: &fs::File, _meta: &fs::Metadata) -> Option<(u64, u64)> {
    let info = winapi_util::file::information(file).ok()?;
    Some((info.volume_serial_number(), info.file_index()))
}

#[cfg(not(any(unix, windows)))]
fn file_identity(_file: &fs::File, _meta: &fs::Metadata) -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
#[path = "oplog_tests.rs"]
mod tests;
