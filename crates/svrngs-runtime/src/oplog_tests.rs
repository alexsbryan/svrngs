// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai oplog/src/lib.rs@e1a43bcd2
use super::*;
// Only the tests derive with these.
use serde::{Deserialize, Serialize};
use svrngs_core::tests_support::Prefixed;

// The log's test-only methods, out of oplog.rs so the budget counts no test code.
impl<K: Journaled> Oplog<K> {
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Append one op: [`Self::append_all`] of one, so a test writes a line
    /// as the journal does.
    pub fn append(&self, op: &Op<K>) -> Result<()> {
        self.append_all(std::slice::from_ref(op))
    }

    /// Every op in append order. A missing file is an empty log, not an error.
    ///
    /// Drops the skip list from [`Self::read_all_with_skips`]. That is the
    /// right call for a tenant deriving a *summary* it can restate later
    /// (governance, reconciliation, the meta-atlas bridge all re-run from the
    /// whole log). It is the WRONG call for a tenant whose answer is a number
    /// a person acts on — see the ring ledger, which reads the skips and
    /// reports them as gaps rather than confidently totalling a subset.
    pub fn read_all(&self) -> Result<Vec<Op<K>>> {
        self.read_all_with_skips().map(|(ops, _)| ops)
    }

    /// Another file with exactly `ops` renamed over the log, as a restore
    /// from a backup would. (svrngs: upstream's product method, which its
    /// compaction called; it went with compaction in arch-seal, and only the
    /// tests of a file replaced from outside still call it.)
    pub fn replace_all(&self, ops: &[Op<K>]) -> Result<()> {
        let tmp = self.path.with_extension("replacing");
        fs::write(&tmp, Self::lines(ops)?).map_err(OplogError::Io)?;
        fs::rename(&tmp, &self.path).map_err(OplogError::Io)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Probe {
    Touch { what: String },
}

impl Journaled for Probe {
    const FILE: &'static str = "probe_oplog.jsonl";
    const LABEL: &'static str = "probe_oplog";
}

impl Prefixed for Probe {
    const ID_PREFIX: &'static str = "probe";
}

fn touch(what: &str) -> Probe {
    Probe::Touch { what: what.into() }
}

#[test]
fn id_is_derived_from_the_act_not_from_position() {
    let a = Op::new(touch("x"), 100, "human:alex");
    let b = Op::new(touch("x"), 100, "human:alex");
    let c = Op::new(touch("y"), 100, "human:alex");
    assert_eq!(a.id, b.id, "same act, same second, same actor => same id");
    assert_ne!(a.id, c.id, "a different act must not reuse the id");
    // svrngs (U2): the whole hash, 64 hex, where upstream wore the
    // prefix and kept 64 bits.
    assert_eq!(a.id.to_string().len(), 64);
}

/// THE WIRE TEST. `OpId` is content-addressed and **gossiped** — a peer
/// reads ids minted by a build it does not have, and a `Revert` targets one
/// by value. So the derivation is a wire format, and this pins it to a
/// literal rather than to a re-computation, which would agree with any
/// change it was asked to check.
///
/// If this fails, you changed the id derivation. That is a mesh-wide
/// breaking change and it needs a `Journaled::VERSION` bump and a fleet
/// rollout, not a new expected value here. (svrngs, U2: re-pinned when
/// `OpId` became the whole hash, before any journal outside tests
/// existed.)
#[test]
fn the_id_derivation_is_pinned_to_the_wire() {
    let op = Op::new(touch("x"), 100, "human:alex");
    assert_eq!(
        op.id.to_string(),
        "97c56dfd0781629dd3907ff711e43ba356dd2ea3efa1bcd5b308902c85826c9f",
        "the id derivation is <prefix>|<ts>|<actor>|<body-json> hashed with \
         ContentHash, whole — see the note on this test before touching any \
         of those five"
    );
}

#[test]
fn the_prefix_is_hashed_so_two_tenants_cannot_collide() {
    // Same ts, same actor, same JSON body, different tenant prefix.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "op", rename_all = "snake_case")]
    enum Other {
        Touch { what: String },
    }
    impl Journaled for Other {
        const FILE: &'static str = "other_oplog.jsonl";
        const LABEL: &'static str = "other_oplog";
    }
    impl Prefixed for Other {
        const ID_PREFIX: &'static str = "other";
    }
    let a = Op::new(touch("x"), 100, "ingest");
    let b = Op::new(Other::Touch { what: "x".to_string() }, 100, "ingest");
    assert_ne!(
        a.id, b.id,
        "the hashed input must include the prefix, not only the body"
    );
}

#[test]
fn round_trips_through_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path().join("atlas"));
    let op = Op::new(touch("x"), 7, "human:alex");
    log.append(&op).unwrap();
    let back = log.read_all().unwrap();
    assert_eq!(back, vec![op]);
    assert!(log.path().ends_with("probe_oplog.jsonl"));
}

#[test]
fn the_line_is_one_flat_object_with_the_kind_inlined() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    log.append(&Op::new(touch("x"), 7, "ingest")).unwrap();
    let raw = fs::read_to_string(log.path()).unwrap();
    let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap();
    for key in ["id", "v", "ts_unix", "actor", "op", "what"] {
        assert!(v.get(key).is_some(), "line is missing {key}: {raw}");
    }
}

#[test]
fn a_missing_log_reads_as_empty_not_as_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path().join("nope"));
    assert!(log.read_all().unwrap().is_empty());
}

/// The §18.3 property: a reader that skipped lines can SAY so. Before
/// `read_all_with_skips` a corrupt log and a clean one were indistinguishable
/// from the return value.
#[test]
fn the_skipped_lines_are_returned_not_only_logged() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    log.append(&Op::new(touch("y"), 8, "ingest")).unwrap();
    let newer = r#"{"id":"probe-0000000000000000","v":2,"ts_unix":7,"actor":"ingest","kind":{"op":"never_seen"}}"#;
    assert_eq!(Probe::VERSION + 1, 2, "that line's `v` is one past this build's");
    let held = fs::read_to_string(log.path()).unwrap();
    fs::write(log.path(), format!("{newer}\n{}\nnot json at all\n", held.trim())).unwrap();

    let (ops, skipped) = log.read_all_with_skips().unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(skipped.len(), 2, "both classes of skip must be reported");
    assert!(matches!(
        skipped[0],
        SkippedLine::NewerVersion { line: 1, v } if v == Probe::VERSION + 1
    ));
    assert!(matches!(skipped[1], SkippedLine::Malformed { line: 3, .. }));
    // A clean log reports nothing, so a non-empty list is real signal.
    let clean: Oplog<Probe> = Oplog::new(dir.path().join("clean"));
    clean.append(&Op::new(touch("z"), 9, "ingest")).unwrap();
    assert!(clean.read_all_with_skips().unwrap().1.is_empty());
}

/// `O_APPEND` guarantees one `write(2)` lands whole. Two calls per logical
/// line did not have that guarantee, so a concurrent writer could split a
/// line across another's. Pinning the shape, not the race: every byte of a
/// line — newline included — comes from one buffer.
#[test]
fn a_logical_line_including_its_newline_is_written_once() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    log.append_all(&[Op::new(touch("a"), 1, "ingest"), Op::new(touch("b"), 2, "ingest")])
        .unwrap();
    let raw = fs::read_to_string(log.path()).unwrap();
    assert!(raw.ends_with('\n'), "every line is newline-terminated");
    assert_eq!(raw.lines().count(), 2);
    assert_eq!(log.read_all().unwrap().len(), 2);
}

/// Leg 5 of `ra-membership-is-order-free`, at the envelope level: a line
/// this build cannot parse, declaring a version it does not understand, is
/// skipped as `NewerVersion` — never as `MalformedLine`, never as an
/// admitted op. These are the lines that matter most: an act whose KIND a
/// build has never seen fails serde, and the version bump exists to name
/// it.
#[test]
fn a_newer_version_line_this_build_cannot_parse_is_named_newer() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    fs::write(
        log.path(),
        format!(
            r#"{{"id":"probe-0000000000000000","v":{},"ts_unix":7,"actor":"ingest","kind":{{"op":"an_act_this_build_has_never_seen"}}}}
"#,
            Probe::VERSION + 1
        ),
    )
    .unwrap();
    let (ops, skipped) = log.read_all_with_skips().unwrap();
    assert!(ops.is_empty(), "nothing admitted");
    assert!(
        matches!(skipped.as_slice(), [SkippedLine::NewerVersion { v, .. }] if *v == Probe::VERSION + 1),
        "the version gate names it — never a Malformed misread of the unknown kind: {skipped:?}"
    );
}

/// A line this build parses is read whatever version it states: `v` names
/// an absence for a line that does not parse, and decides nothing else. What
/// a tenant's lines sign judges them afterwards, and the act is written
/// again at the version it derives.
#[test]
fn a_line_this_build_parses_is_read_whatever_version_it_states() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    let future = Op::new(touch("x"), 7, "ingest");
    let mut line = serde_json::to_value(&future).unwrap();
    line["v"] = (Probe::VERSION + 1).into();
    fs::write(log.path(), format!("{line}\n")).unwrap();
    log.append(&Op::new(touch("y"), 8, "ingest")).unwrap();
    let (back, skipped) = log.read_all_with_skips().unwrap();
    assert_eq!(back.len(), 2, "both lines parse, so both are read");
    assert_eq!(back[0], future, "the act its line states, whatever its `v`");
    assert!(skipped.is_empty(), "{skipped:?}");
    let again = serde_json::to_value(&back[0]).unwrap();
    assert_eq!(again["v"], Probe::VERSION, "written at the version it derives");
}

#[test]
fn a_malformed_line_is_skipped_and_the_rest_survive() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    log.append(&Op::new(touch("x"), 7, "ingest")).unwrap();
    fs::write(
        log.path(),
        format!("{}\nnot json at all\n", fs::read_to_string(log.path()).unwrap().trim()),
    )
    .unwrap();
    assert_eq!(log.read_all().unwrap().len(), 1);
}

#[test]
fn append_all_writes_every_op_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    let ops = vec![Op::new(touch("a"), 1, "ingest"), Op::new(touch("b"), 2, "ingest")];
    log.append_all(&ops).unwrap();
    assert_eq!(log.read_all().unwrap(), ops);
    // Empty batch must not create the file.
    let empty: Oplog<Probe> = Oplog::new(dir.path().join("empty"));
    empty.append_all(&[]).unwrap();
    assert!(!empty.path().exists());
}

/// A cursor reads only what was appended after it, leaves a half-written
/// line for the next read, and starts over when a replace renames a new
/// file over the log.
#[test]
fn read_since_reads_the_tail_and_restarts_on_a_replace() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    let first = log.read_since(Cursor::default()).unwrap();
    assert!(first.ops.is_empty() && !first.restarted);

    let a = Op::new(touch("a"), 1, "ingest");
    let b = Op::new(touch("b"), 2, "ingest");
    log.append_all(&[a.clone(), b.clone()]).unwrap();
    let both = log.read_since(first.cursor).unwrap();
    assert_eq!(both.ops, vec![a.clone(), b.clone()]);
    assert!(both.restarted, "the file did not exist at the first cursor");

    let c = Op::new(touch("c"), 3, "ingest");
    log.append(&c).unwrap();
    let mut f = OpenOptions::new().append(true).open(log.path()).unwrap();
    f.write_all(b"{\"id\":\"half").unwrap();
    let tail = log.read_since(both.cursor).unwrap();
    assert_eq!(tail.ops, vec![c.clone()], "only the line after the cursor");
    assert!(!tail.restarted);
    let len = std::fs::metadata(log.path()).unwrap().len();
    assert_eq!(
        tail.cursor.end,
        len - b"{\"id\":\"half".len() as u64,
        "a half-written line is not judged yet: the cursor stops before it"
    );

    log.replace_all(&[c.clone()]).unwrap();
    let again = log.read_since(tail.cursor).unwrap();
    assert!(again.restarted, "a replaced file voids the cursor");
    assert_eq!(again.ops, vec![c]);
}

/// relay fallbacks, the soft path (the operator, 2026-11-02): a build of
/// V1.4, which reads up to the holders' line version, names the keeper's
/// `Meets` a newer line and reads every other act as it did, so it keeps
/// meeting its group at the relay its group's file keeps. Planted: `Meets`
/// shipped at `APPROVAL_LINE_VERSION`, and V1.4 read it as Malformed.
/// `BeforeMeets` stands in for that build's reader: it has no `Meets`, so
/// the line does not parse there, and its `v` names why.
#[test]
fn a_build_before_the_groups_relays_names_their_act_a_newer_line() {
    use svrngs_core::{sign_act, RailAct, SignedOp, APPROVAL_LINE_VERSION};
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(into = "SignedOp", try_from = "SignedOp")]
    struct BeforeMeets(SignedOp);
    impl From<BeforeMeets> for SignedOp {
        fn from(op: BeforeMeets) -> Self {
            op.0
        }
    }
    impl TryFrom<SignedOp> for BeforeMeets {
        type Error = &'static str;
        fn try_from(op: SignedOp) -> std::result::Result<Self, Self::Error> {
            match op.act {
                RailAct::Meets { .. } => Err("unknown variant `meets`"),
                _ => Ok(Self(op)),
            }
        }
    }
    impl Journaled for BeforeMeets {
        const FILE: &'static str = SignedOp::FILE;
        const LABEL: &'static str = SignedOp::LABEL;
        const UNDERSTANDS: u32 = APPROVAL_LINE_VERSION;
    }
    let (dir, keeper) = (
        tempfile::tempdir().unwrap(),
        svrngs_core::SigningKey::from_bytes(&[1; 32]),
    );
    let act = |seq, act| sign_act(&keeper, "house", 100, seq, None, act, None, None, None);
    let relays = ["http://10.0.0.2:3340/".to_string()].into();
    let lines = [
        act(
            0,
            RailAct::Relay {
                url: Some("http://10.0.0.2:3340/".into()),
            },
        ),
        act(1, RailAct::Meets { relays }),
    ];
    Oplog::<SignedOp>::new(dir.path()).append_all(&lines).unwrap();
    let (read, skipped) = Oplog::<BeforeMeets>::new(dir.path()).read_all_with_skips().unwrap();
    assert_eq!(
        read.iter().map(|op| &op.kind.0.act).collect::<Vec<_>>(),
        [&lines[0].kind.act]
    );
    assert!(
        matches!(skipped.as_slice(), [SkippedLine::NewerVersion { v: 14, .. }]),
        "the group's relays named a newer line, never Malformed: {skipped:?}"
    );
}

/// **A torn last line is a gap, not ended, whatever its text, until the next
/// append ends it** (svrn-docs group-scale/RECHECK_TIER1.md §4): a line
/// whose newline was lost, which parses, and a fragment, which does not,
/// both read as line 2 not ended, as the tail leaves them; once an append
/// ends the line it reads as what it is.
#[test]
fn a_torn_last_line_is_not_ended_until_the_next_append_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let log: Oplog<Probe> = Oplog::new(dir.path());
    log.append(&Op::new(touch("x"), 1, "ingest")).unwrap();
    log.append(&Op::new(touch("y"), 2, "ingest")).unwrap();
    let whole = fs::read_to_string(log.path()).unwrap();
    let not_ended = |skipped: &[SkippedLine]| matches!(skipped, [SkippedLine::Malformed { line: 2, error }] if error.starts_with("not ended"));
    let torn = [
        (whole.trim_end(), "a line whose newline was lost"),
        (&whole[..whole.len() - 9], "a fragment"),
    ];
    for (torn, what) in torn {
        fs::write(log.path(), torn).unwrap();
        let (ops, skipped) = log.read_all_with_skips().unwrap();
        assert_eq!(ops.len(), 1, "{what}: read as an act");
        assert!(not_ended(&skipped), "{what}: {skipped:?}");
    }
    fs::write(log.path(), whole.trim_end()).unwrap();
    log.append(&Op::new(touch("z"), 3, "ingest")).unwrap();
    let (ops, skipped) = log.read_all_with_skips().unwrap();
    assert_eq!((ops.len(), skipped), (3, Vec::new()), "the append ended the line");
}
