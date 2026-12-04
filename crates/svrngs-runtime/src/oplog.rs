// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai oplog/src/lib.rs@e1a43bcd2
//! [`Op`] and [`Oplog`] — one append-only journal, three tenants.
//!
//! # Why this module exists
//!
//! Measured 2026-08-20: corpus-engine held **three** append-only-JSONL logs
//! with the same envelope, the same file IO and the same reader, written three
//! times in three sibling directories. The code said so itself —
//! `enrichment/governance.rs` carried the section header
//! `// ── Persistence (mirrors reconciliation/oplog.rs conventions) ─`, and
//! `meta_atlas/bridge/edges.rs` opened with "The oplog mirrors the *discipline*
//! of `crate::enrichment::reconciliation::oplog`". Mirroring a discipline by
//! retyping it is how a discipline drifts.
//!
//! | was | entry | store | had id? | had actor? | had version gate? |
//! |---|---|---|---|---|---|
//! | governance | `GovernanceOp` | `GovernanceOplog` | yes | yes | yes |
//! | reconciliation | `OplogEntry` | `OplogWriter` + `OplogReader` | **no** | **no** | **no** |
//! | meta-atlas bridge | `BridgeOp` | `BridgeOplog` | **no** | **no** | **no** |
//!
//! The asymmetry was maturity, not concept: governance is the complete
//! version and the two younger logs are the same envelope with the identity
//! and attribution half never built. That absence was not cosmetic —
//! `reconciliation::OpKind::Split` documented itself as reversible by "walking
//! backwards finding the matching `Merge`", which is unimplementable without
//! an id to match on. Governance already had the answer
//! (`GovernanceOpKind::Revert { targets: Vec<OpId> }`).
//!
//! Seven types collapse to two here, and the two younger logs inherit the id,
//! the attribution and the version gate they were each missing.
//!
//! # What an `Op` is, and what it deliberately is not
//!
//! The envelope carries **provenance only**: what this act is identified as,
//! when it happened, who did it, and which line format it was written in. The
//! act itself — and its rationale, its evidence, its subjects — belongs to the
//! tenant's `K`. That cut is why governance can keep `rationale` required on
//! `AcceptTension` and optional elsewhere while the other two tenants carry
//! one envelope-level rationale: the envelope does not have an opinion.
//!
//! `K` is `#[serde(flatten)]`ed, so a line reads as one flat object and the
//! two tenants whose lines already looked like that keep their wire form:
//!
//! ```json
//! {"id":"gov-2f1c…","v":1,"ts_unix":1787,"actor":"human:alex","op":"supersede","new_rule":"…"}
//! ```
//!
//! # Identity is a content hash, and there is one derivation
//!
//! [`OpId`] is `<prefix>-<16 hex>` where the hex is the truncated BLAKE3 of
//! `<prefix>|<ts>|<actor>|<body-json>` — so the id a `Revert` targets is
//! reproducible from the log bytes alone, with no positional or external
//! counter to drift (ARCH §7.5: identity from essence, never a counter or an
//! address). Before this module that derivation existed once, privately, in
//! `governance.rs`; the other two logs had no ids at all. It is now the one
//! decider (ARCH §10.6) and every tenant reaches it.
//!
//! # Why this is a crate and not a module
//!
//! It was `corpus-engine/src/oplog.rs` until 2026-09-04. `commonwealth-knowledge`'s
//! ring rail names five of these types and, to reach a 547-line journal, took a
//! dependency on `corpus-engine` and inherited its **578-crate closure**. The
//! rail's entire coupling to the knowledge layer was seven references to
//! [`Op`], [`OpId`] and [`SkippedLine`] — a journal is not knowledge-layer
//! machinery, and the closure was the proof.
//!
//! So this is a Tier-0 leaf whose only in-repo dependency is `kernel-types`.
//! That budget is the contract, not an accident: [`OpId`] is content-addressed
//! **and gossiped**, so a second derivation of it is a wire break with nothing
//! red anywhere (ARCH §10.6). The hash comes from the crate that owns exactly
//! one implementation of it, and [`the pinned wire test`](tests) fails if the
//! derivation ever moves.
//!
//! `corpus-engine` re-exports this crate as `corpus_engine::oplog`, so its
//! twenty-odd consumers did not change when it moved.
//!
//! # Naming — why `Op` and not `Record`
//!
//! Work order `nc-5-corpus` proposed minting `Record` ("an immutable fact with
//! provenance, id = ContentHash") as the register noun for this shape. The
//! order's own not-worth-continuing-if clause fired against it: a census of the
//! 48 first-party `*Record` definitions splits 21 append-only facts against 21
//! store/wire row DTOs, and `id = ContentHash` is true of about three of the
//! forty-eight. Naming this `Record` would have annexed forty-five types that
//! do not share the property. `Op`/`Oplog` is the word the three call sites
//! already used, so this converges the tree's own vocabulary rather than
//! introducing a fourth (ARCH §19).

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::marker::PhantomData;
use std::path::PathBuf;

pub use svrngs_core::{Journaled, Op, SkippedLine};

/// What can go wrong writing or reading a journal.
///
/// Minted with the crate. It carries exactly the two failures the journal
/// actually produces, and `corpus-engine`'s `From` bridge maps them back onto
/// the `Error::Io` / `Error::Extraction` variants — with the same `Display`
/// text — that these call sites raised before the move, so no consumer can
/// observe the extraction (ARCH §18.3: the substitution would have to be
/// named, so there isn't one).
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

/// Append-only JSONL journal at `<dir>/<K::FILE>`. One [`Op`] per line; the
/// file is the bytes-level record of every decision, and re-reading it is how
/// current state is derived rather than stored.
///
/// Reader and writer are one type. They were split for the reconciliation log
/// and joined for the other two, which bought nothing but a second name — an
/// `Oplog` holds a path and no handle, so it is as cheap to build as either
/// half was.
pub struct Oplog<K> {
    path: PathBuf,
    _kind: PhantomData<fn() -> K>,
}

impl<K: Journaled> Oplog<K> {
    /// Point at the log inside `dir`. Does not touch the filesystem — the
    /// directory is created lazily on first append, so a caller may build one
    /// for a corpus whose atlas dir does not exist yet.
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
        // A torn last line — power lost mid-write, a full disk — is ended
        // first, so this batch starts a line of its own and is read whole;
        // the fragment stays the malformed line it is (#191). An empty
        // file's last byte would be before its start, which `seek` refuses.
        let mut last = [b'\n'];
        if f.seek(SeekFrom::End(-1)).is_ok() {
            f.read_exact(&mut last).map_err(OplogError::Io)?;
        }
        if last[0] != b'\n' {
            tracing::warn!(log = K::LABEL, path = %self.path.display(), "oplog: the last line is torn; ended before this append");
            buf.insert(0, '\n');
        }
        // ONE write for the whole batch, so `O_APPEND`'s atomicity covers it.
        // Two calls (the body, then the newline) left a window in which a
        // second writer could interleave and split a line in half.
        f.write_all(buf.as_bytes()).map_err(OplogError::Io)?;
        // Durability is the point of a journal. Without this a lid-slam or a
        // power cut loses the last ops that the caller was already told
        // succeeded — silently, which is the §18.3 shape.
        f.sync_data().map_err(OplogError::Io)?;
        tracing::debug!(
            log = K::LABEL,
            ops = ops.len(),
            path = %self.path.display(),
            "oplog: append_all"
        );
        Ok(())
    }

    /// Every op in append order, **plus the lines this build could not use**.
    ///
    /// Two classes of line are skipped rather than defaulted (ARCH §18.3 —
    /// absence is reported, never defaulted): a line this build cannot parse,
    /// and a line declaring a `v` newer than `K::VERSION`. The second is the
    /// forward-compat gate: an older reader must not crash on a newer log, and
    /// must not silently misread it either.
    ///
    /// Both still warn. The warning was all a caller ever got, which means a
    /// caller could not *tell* — a log with a corrupt line and a log with none
    /// returned the identical value. Returning the skips is the difference
    /// between "here is the total" and "here is the total, and I could not
    /// read two lines."
    ///
    /// A last line the file does not end is skipped too ([`Self::torn`]),
    /// as [`Self::read_since`] leaves it, so no reader holds an act another
    /// does not.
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

    /// `rest`, what follows the file's last newline, when it is a line
    /// (power lost mid-append, a full disk): a gap, line `lines + 1` "not
    /// ended", whatever its text reads as, until the next append ends it
    /// ([`Self::append_all`]) and it is read as the line it then is. A
    /// fragment that parses is an act only its writer may have meant whole,
    /// and a copy says complete over no damaged file.
    fn torn(&self, rest: &str, lines: u64) -> Option<SkippedLine> {
        let line = lines + 1;
        let torn = !rest.trim().is_empty();
        tracing::debug!(log = K::LABEL, path = %self.path.display(), line, torn, "oplog: the last line read as not ended when the file does not end it");
        let error = "not ended: the file stops partway through it".to_string();
        torn.then_some(SkippedLine::Malformed { line, error })
    }

    /// Each line of `text`, judged by [`read_lines`] and numbered after the
    /// file's first `before`: the ops, and the lines this build could not
    /// use, each said at warn with the file it is in. The one reading of
    /// lines both [`Self::read_all_with_skips`] and [`Self::read_since`] make.
    fn judged(&self, text: &str, before: u64) -> (Vec<Op<K>>, Vec<SkippedLine>) {
        let read = read_lines(text.lines(), before);
        for skip in &read.1 {
            tracing::warn!(log = K::LABEL, path = %self.path.display(), ?skip, "oplog: a line this build cannot use, skipped");
        }
        read
    }

    /// The ops appended since `cursor`, and the cursor after them.
    ///
    /// For a tenant that keeps a fold of the log in memory and must not pay a
    /// whole read per write (the ring journal's next-seq and held-id index).
    /// Reads from the cursor's byte offset to the end of the last whole line,
    /// so a line another process is still writing is left for the next call.
    /// When the file is not the one the cursor was taken on (another file
    /// renamed over it, as a restore would) or is shorter than the
    /// offset, the read starts again from the top and the returned
    /// [`Tail::restarted`] says the caller's fold is void. Lines are judged by
    /// the same rules as [`Self::read_all_with_skips`] and numbered as it
    /// numbers them, the cursor counting the lines before it; skipped ones
    /// are returned, and a last line not ended ([`Self::torn`]).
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

/// Each of `lines` that is not blank, judged, and numbered after the first
/// `before`: the ops, and each line that is not one, with the reason. The
/// one place a line's text is decided to be an act or an absence, whoever
/// reads it; it reads no file and says nothing, so each reader says its own
/// skips.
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
        // The body is read first, and a line that parses is an op whatever
        // `v` it states: a tenant's `v` may be outside what its lines sign
        // (the ring's is outside the id and the signature), so it decides
        // nothing about a line this build reads; the tenant's own checks
        // judge the op afterwards. `v` speaks only for a line that does not
        // parse: an act whose KIND this build has never seen fails serde,
        // and above `UNDERSTANDS` that is NewerVersion, the honest answer,
        // never Malformed (leg 5 of `ra-membership-is-order-free`).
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

/// Where a [`Oplog::read_since`] stopped: which file it read, the byte
/// after the last whole line, and how many lines came before it, blank ones
/// included, so a line past it is numbered as the whole read numbers it.
/// The default is "nothing read yet".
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

/// The file's (device, inode), so a rename over the path is seen; on
/// Windows its volume's serial and its index there, the same pair, as
/// svrngs-db's `identity` reads it (std keeps them unstable). Where the
/// platform has no such pair every read restarts, which is a whole read: the
/// cost this cursor exists to avoid, never a wrong answer, and every fold
/// rebuilt (tests/scale.rs on Windows, run 46458319055).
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
