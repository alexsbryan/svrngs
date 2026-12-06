// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai oplog-types/src/lib.rs@e1a43bcd2
//! The pure envelope of an append-only journal, no I/O (ROOT_CAUSE_FIXES B4), so a fold-only consumer links no
//! filesystem code; `oplog` re-exports it.

use alloc::string::String;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::hash::ContentHash;

/// What a tenant declares to get a journal: file, line format, id prefix. A trait so the three can't disagree between
/// call sites (ARCH §10.6).
pub trait Journaled: Serialize + DeserializeOwned {
    /// Basename of the JSONL file, joined onto the directory given to
    /// `Oplog::new`.
    const FILE: &'static str;
    /// Short, stable id prefix (`"gov"`, `"recon"`, `"bridge"`), hashed in, so two tenants' ids never collide even for
    /// one body, second and actor.
    const ID_PREFIX: &'static str;
    /// Line version this build writes in the base format. Bump only when readers must opt in: they name an unparseable
    /// higher `v` newer, not malformed.
    const VERSION: u32 = 1;
    /// The highest line version this build reads. A parsed line is read whatever its `v`; an unparseable higher one is
    /// NewerVersion, never Malformed.
    const UNDERSTANDS: u32 = Self::VERSION;
    /// The version this entry is written at, whatever `v` it arrived with; a kind newer than the base returns a bumped
    /// one, so old nodes say NewerVersion.
    fn line_version(&self) -> u32 {
        Self::VERSION
    }
    /// Short label for tracing and error text (`"governance_oplog"`).
    const LABEL: &'static str;
}

// ── Identity ─────────────────────────────────────────────────

/// Content-addressed op id: the whole BLAKE3 hash as 64 hex (U2; DESIGN §6), not a grindable prefix; nothing else
/// parses. See [`crate::act_id`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpId(ContentHash);

impl OpId {
    pub(crate) fn from_hash(h: ContentHash) -> Self {
        Self(h)
    }
    pub fn as_bytes(&self) -> &[u8; 32] {
        self.0.as_bytes()
    }
}

impl core::fmt::Display for OpId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0.to_hex())
    }
}

// ── The envelope ─────────────────────────────────────────────

/// One `Oplog` line: an act plus provenance. A line's `v` is unsigned, so ignored on read; each line is written at
/// [`Journaled::line_version`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(bound(deserialize = "K: DeserializeOwned"))]
pub struct Op<K> {
    /// Content-addressed op id (see [`OpId`]). Stable across replays.
    pub id: OpId,
    /// When the act happened (Unix seconds).
    pub ts_unix: i64,
    /// Who performed it: `human:<name>` for a person's adjudication, else a machine label. Tenants needing a human
    /// enforce it themselves.
    pub actor: String,
    #[serde(flatten)]
    pub kind: K,
}

/// An [`Op`] as its line spells it: `v`, the version its act derives,
/// after the id, and the act's own fields flattened after the actor.
#[derive(Serialize)]
struct Line<'a, K> {
    id: &'a OpId,
    v: u32,
    ts_unix: i64,
    actor: &'a str,
    #[serde(flatten)]
    kind: &'a K,
}

impl<K: Journaled> Serialize for Op<K> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (id, ts_unix, actor, kind) = (&self.id, self.ts_unix, &self.actor, &self.kind);
        Line {
            id,
            v: kind.line_version(),
            ts_unix,
            actor,
            kind,
        }
        .serialize(s)
    }
}

/// A journal line this build did not turn into an [`Op`]: not an error but a reportable absence, telling the caller its
/// answer comes from a subset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkippedLine {
    /// This build could not parse the line at all.
    Malformed { line: u64, error: String },
    /// This build could not parse the line, and it declares a format version
    /// newer than `K::UNDERSTANDS`: an act this build does not have yet.
    NewerVersion { line: u64, v: u32 },
}
