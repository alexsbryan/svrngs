// SPDX-License-Identifier: AGPL-3.0-or-later
//! A line is read by what its signature covers, and by nothing else.
//!
//! A record line's `v` is in neither the id (`svrngs-core/src/sig.rs`
//! `act_id`) nor the body the id hashes (`admit.rs` `body_json`), and the
//! signature is over the id. So `v` decides nothing about a line this build
//! parses and verifies: the line's version is the one its content derives
//! (`SignedOp::line_version`). `v` only names an absence, for a line this
//! build cannot parse (`svrngs-runtime/src/oplog.rs` `read_lines`).
//!
//! Held here end to end, through the real journal (`RingRail`, a temp dir),
//! on a computer that already holds every line before the true line T: for
//! an ordinary act (a member's `Record`) and one that changes who stands
//! (the keeper's `Remove`), a copy X of T with only `v` changed, lowered
//! below the kind's own version or raised above `SignedOp::UNDERSTANDS`,
//! arriving as text before T, after it, in one batch with it, or alone, is
//! the act: counted, with no gap, the same after a restart, and the same on
//! a third computer fed from this one.
//!
//! And the copy keeps and sends the act at the version its author stamped,
//! whatever `v` X stated (`Op`, svrngs-core/src/op.rs): a build that reads
//! `v`, as v1.17.1 does, skips a line above what it understands (at the
//! tag, crates/svrngs-runtime/src/oplog.rs:308) and counts none below its
//! kind's (crates/svrngs-core/src/authority/evidence.rs:157, Eudoxia's
//! `SourceFault::Version`), so a copy that relayed X as it came would have
//! that build read the act otherwise than it does.
//!
//! Run: `cargo test -p svrngs-runtime --test line_version_free`

use std::sync::Arc;

use serde_json::Value;
use svrngs_core::tests_support::{after, key, p, read_stating, record, ring, signed, stating, wire_ops, NS};
use svrngs_runtime::{
    act_id, actor_of, admit, body_json, derive_id, sign_ring_op, ActSet, Admission, Append, Digest, Ed25519Verifier,
    Journaled, Op, RailAct, RailGap, Removal, RingRail, RingVerifier, SignedOp, NO_BUDGET,
};

/// Which true line the scene is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// alex's second `Record`: an ordinary act an app's reducer sees.
    Ordinary,
    /// alex, the keeper, removes cy: `Remove`, which changes who stands.
    Removal,
}

const KINDS: [Kind; 2] = [Kind::Ordinary, Kind::Removal];

/// How X's `v` differs from the true line's.
#[derive(Clone, Copy, Debug)]
enum Altered {
    /// One below the kind's own version: 0 for a `Record` (version 1), 6
    /// for a `Remove` (version 7).
    Lowered,
    /// One above what this build understands.
    Raised,
}

/// How X and the true line reach the computer.
#[derive(Clone, Copy, Debug)]
enum Arrives {
    XThenTrue,
    TrueThenX,
    OneBatchXFirst,
    OneBatchTrueFirst,
    XAlone,
}

/// The lines every copy holds first, and the true line that follows them,
/// written on its author's own computer by `commit`, as the product writes.
struct Scene {
    kind: Kind,
    before: Vec<Op<SignedOp>>,
    truth: Op<SignedOp>,
}

/// The `v` `op`'s line is written with, as its text spells it.
fn stated(op: &Op<SignedOp>) -> u64 {
    text(op)["v"].as_u64().unwrap()
}

/// `op` as the text a line carries.
fn text(op: &Op<SignedOp>) -> Value {
    serde_json::to_value(op).unwrap()
}

/// Every line `rail` holds and can read.
fn all(rail: &RingRail) -> Vec<Op<SignedOp>> {
    rail.ops_missing_from_within(NS, &Digest::default(), NO_BUDGET)
        .unwrap()
        .0
}

fn scene(kind: Kind) -> Scene {
    let dir = tempfile::tempdir().unwrap();
    let author = RingRail::new(dir.path(), Arc::new(key(1)));
    author.set_seed(NS, &ring()).unwrap();
    let theirs = [
        signed(&key(2), 100, 0, record("bo's")),
        signed(&key(3), 101, 0, record("cy's")),
    ];
    assert_eq!(author.ingest_all(NS, &theirs).unwrap(), 2);
    let first = Append {
        act: record("alex's first"),
    };
    assert!(author.commit(NS, &first).unwrap().is_ok());
    let before = all(&author);
    assert_eq!(before.len(), 3, "the lines before the true one");
    let lines = match kind {
        Kind::Ordinary => {
            let act = record("the act");
            let done = author.commit(NS, &Append { act }).unwrap();
            done.expect("alex's record is written").lines().to_vec()
        }
        Kind::Removal => {
            let removal = Removal {
                person: p("cy"),
                joined: None,
            };
            let done = author.commit(NS, &removal).unwrap();
            done.expect("the keeper's cut is written").lines().to_vec()
        }
    };
    assert_eq!(lines.len(), 1, "one true line: {lines:?}");
    let truth = lines[0].clone();
    assert_eq!(
        matches!(truth.kind.act, RailAct::Remove { .. }),
        kind == Kind::Removal,
        "the true line is the kind the scene names"
    );
    assert_eq!(
        stated(&truth),
        u64::from(truth.kind.line_version()),
        "its author stamped its kind's version"
    );
    Scene { kind, before, truth }
}

impl Scene {
    /// X: the true line's text, only `v` changed. Its id and its signature
    /// are the true line's, since neither covers `v`.
    fn altered(&self, how: Altered) -> Value {
        let v = match how {
            Altered::Lowered => self.truth.kind.line_version() - 1,
            Altered::Raised => SignedOp::UNDERSTANDS + 1,
        };
        let x = stating(&self.truth, v);
        assert_ne!(x, text(&self.truth), "the control: X is another line");
        let read: Op<SignedOp> = serde_json::from_value(x.clone()).unwrap();
        let (id, true_id) = (derive_id(&read, NS), derive_id(&self.truth, NS));
        assert_eq!(id, true_id, "`v` is not in the id");
        assert!(
            Ed25519Verifier.verify(&read.actor, &id, &read.kind.sig),
            "X's signature is valid, since it is over the id"
        );
        x
    }

    /// A fresh copy of the group on another computer (bo's), holding every
    /// line before the true one.
    fn copy(&self) -> Computer {
        let dir = tempfile::tempdir().unwrap();
        let rail = RingRail::new(dir.path(), Arc::new(key(2)));
        rail.set_seed(NS, &ring()).unwrap();
        assert_eq!(rail.ingest_all(NS, &self.before).unwrap(), self.before.len());
        Computer { dir, rail }
    }

    /// What `rail` makes of the true line's act.
    fn reading(&self, rail: &RingRail) -> Reading {
        let a: Admission = rail.admission(NS).unwrap();
        let (id, m) = (derive_id(&self.truth, NS), a.membership());
        let cy = actor_of(&key(3));
        let effect = match self.kind {
            Kind::Ordinary => wire_ops(&a).iter().any(|o| o.id == id && o.applies()),
            Kind::Removal => {
                let register = rail.register(NS).unwrap();
                assert_eq!(
                    register.members.contains_key(&cy),
                    m.standing.contains(&cy),
                    "the register and the fold agree on cy"
                );
                !m.standing.contains(&cy)
            }
        };
        Reading {
            counted: m.counted.contains(&id),
            effect,
            gaps: a.gaps().to_vec(),
            complete: a.is_complete(),
        }
    }
}

/// What a computer's fold says of the true line's act.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reading {
    /// The interpreter counts the act (`Membership::counted`).
    counted: bool,
    /// It did what it says: an app sees the record; cy no longer stands.
    effect: bool,
    /// Everything the fold could not account for.
    gaps: Vec<RailGap>,
    complete: bool,
}

impl Reading {
    /// The act counted, did what it says, and nothing is left unaccounted.
    fn whole(&self) -> bool {
        self.counted && self.effect && self.complete && self.gaps.is_empty()
    }
}

struct Computer {
    dir: tempfile::TempDir,
    rail: RingRail,
}

impl Computer {
    fn path(&self) -> std::path::PathBuf {
        self.rail.group_dir(NS).unwrap().join("ring_oplog.jsonl")
    }

    /// The `v` of each line on disk whose `id` field is the true line's, in
    /// the file's order: read as text, so a line no build parses is seen.
    fn on_disk(&self, s: &Scene) -> Vec<u64> {
        let id = s.truth.id.to_string();
        (std::fs::read_to_string(self.path()).unwrap().lines())
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
            .filter(|l| l["id"] == id.as_str())
            .map(|l| l["v"].as_u64().unwrap())
            .collect()
    }

    /// The same directory opened again by a new runtime: a restart, every
    /// kept fold gone, the journal read from disk.
    fn reread(&self, s: &Scene) -> Reading {
        s.reading(&RingRail::new(self.dir.path(), Arc::new(key(2))))
    }

    /// `lines`, read as a round's body is read, ingested in one batch.
    fn take(&self, lines: &[&Value]) -> usize {
        let ops: Vec<Op<SignedOp>> = (lines.iter())
            .map(|l| serde_json::from_value((*l).clone()).unwrap())
            .collect();
        self.rail.ingest_all(NS, &ops).unwrap()
    }

    /// A line as text, appended to the journal file as another build's
    /// writer would leave it.
    fn append_raw(&self, line: &serde_json::Value) {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(self.path()).unwrap();
        writeln!(f, "{line}").unwrap();
    }
}

/// **The control.** A copy holding the lines before, given the true line
/// alone, stores it and counts it, live and reread, with no gap. Without
/// this every "counted" below could be a fixture that counts anything.
#[test]
fn control_the_true_line_alone_is_stored_and_counted() {
    for kind in KINDS {
        let s = scene(kind);
        let c = s.copy();
        let before = s.reading(&c.rail);
        assert!(
            !before.counted && !before.effect,
            "{kind:?}: not counted before it arrives"
        );
        assert!(before.gaps.is_empty(), "{kind:?}: no gap before it: {before:?}");
        assert_eq!(c.take(&[&text(&s.truth)]), 1);
        let r = s.reading(&c.rail);
        assert!(r.whole(), "{kind:?}: {r:?}");
        assert_eq!(c.reread(&s), r, "{kind:?}: reread from disk");
    }
}

/// The rule, for one kind of act, one alteration and one arrival. `Err`
/// says each part of it that does not hold.
fn held(kind: Kind, how: Altered, arrives: Arrives) -> Result<(), String> {
    let s = scene(kind);
    let (c, x, t) = (s.copy(), s.altered(how), &text(&s.truth));
    let stamped = stated(&s.truth);
    let stored = match arrives {
        Arrives::XThenTrue => c.take(&[&x]) + c.take(&[t]),
        Arrives::TrueThenX => c.take(&[t]) + c.take(&[&x]),
        Arrives::OneBatchXFirst => c.take(&[&x, t]),
        Arrives::OneBatchTrueFirst => c.take(&[t, &x]),
        Arrives::XAlone => c.take(&[&x]),
    };
    let (r, disk) = (s.reading(&c.rail), c.on_disk(&s));
    let mut wrong = Vec::new();
    let mut hold = |ok: bool, what: String| {
        if !ok {
            wrong.push(what);
        }
    };
    hold(stored == 1, format!("one line of the act is stored, not {stored}"));
    hold(
        disk == [stamped],
        format!("one line of the act is on disk, at v {stamped}, not v={disk:?}"),
    );
    hold(r.counted && r.effect, format!("the act is counted: {r:?}"));
    hold(
        r.complete && r.gaps.is_empty(),
        format!("the copy is complete, no gap left: {:?}", r.gaps),
    );
    let reread = c.reread(&s);
    hold(
        reread == r,
        format!("a reread from disk is the live reading: {reread:?}"),
    );

    // An honest copy, holding the true line, and this one are in step.
    let honest = s.copy();
    assert_eq!(honest.take(&[t]), 1);
    let (mine, theirs) = (c.rail.digest(NS).unwrap(), honest.rail.digest(NS).unwrap());
    hold(mine == theirs, "its digest is an honest copy's".into());

    // A third computer, lacking the act, fed from this one.
    let third = s.copy();
    let asks = third.rail.digest(NS).unwrap();
    let (given, more) = c.rail.ops_missing_from_within(NS, &asks, NO_BUDGET).unwrap();
    hold(
        given.len() == 1 && !more,
        format!("it offers a third copy the act's one line, not {}", given.len()),
    );
    let sent: Vec<Value> = given.iter().map(text).collect();
    let said: Vec<u64> = sent.iter().map(|l| l["v"].as_u64().unwrap()).collect();
    hold(
        said.iter().all(|v| *v == stamped),
        format!("it sends the act at v {stamped}, as its author stamped it, not v={said:?}"),
    );
    third.take(&sent.iter().collect::<Vec<_>>());
    let fed = s.reading(&third.rail);
    hold(fed.whole(), format!("a third copy fed from it counts the act: {fed:?}"));
    let fed_again = third.reread(&s);
    hold(
        fed_again == fed,
        format!("and the same after its restart: {fed_again:?}"),
    );

    match wrong.is_empty() {
        true => Ok(()),
        false => Err(format!("{kind:?}, v {how:?}, {arrives:?}: {}", wrong.join("; "))),
    }
}

/// Both kinds of act, held to the rule; every case that does not hold said.
fn rule(how: Altered, arrives: Arrives) {
    let wrong: Vec<String> = (KINDS.iter())
        .filter_map(|kind| held(*kind, how, arrives).err())
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// **A copy with `v` lowered, then the true line: the act is counted.**
#[test]
fn a_lowered_v_then_the_true_line_is_the_act() {
    rule(Altered::Lowered, Arrives::XThenTrue);
}

/// **The true line, then a copy with `v` lowered: the act stays counted.**
#[test]
fn the_true_line_then_a_lowered_v_is_the_act() {
    rule(Altered::Lowered, Arrives::TrueThenX);
}

/// **One batch holding both, either first, `v` lowered: the act is
/// counted.**
#[test]
fn a_lowered_v_and_the_true_line_in_one_batch_are_the_act() {
    rule(Altered::Lowered, Arrives::OneBatchXFirst);
    rule(Altered::Lowered, Arrives::OneBatchTrueFirst);
}

/// **A copy with `v` raised above what this build understands, then the
/// true line: the act is counted, and the copy leaves no gap.**
#[test]
fn a_raised_v_then_the_true_line_is_the_act() {
    rule(Altered::Raised, Arrives::XThenTrue);
}

/// **The true line, then a copy with `v` raised: the act stays counted.**
#[test]
fn the_true_line_then_a_raised_v_is_the_act() {
    rule(Altered::Raised, Arrives::TrueThenX);
}

/// **One batch holding both, either first, `v` raised: the act is
/// counted.**
#[test]
fn a_raised_v_and_the_true_line_in_one_batch_are_the_act() {
    rule(Altered::Raised, Arrives::OneBatchXFirst);
    rule(Altered::Raised, Arrives::OneBatchTrueFirst);
}

/// **A copy with `v` altered, the true line never arriving, is the act**:
/// what it says is what its author signed.
#[test]
fn an_altered_v_alone_is_the_act() {
    rule(Altered::Lowered, Arrives::XAlone);
    rule(Altered::Raised, Arrives::XAlone);
}

/// **A line already on disk stating another `v` is sent at its author's.**
/// A copy that kept X as it came holds it in its journal file: v1.17.1
/// keeps a lowered `v` it parses, and this build kept whatever `v` a line
/// arrived with until `Op` held none. Read here, X is the act, and a peer
/// that lacks it is sent its line at the version its author stamped, the
/// one v1.17.1 counts: neither above what it understands nor below its
/// kind's.
#[test]
fn an_altered_line_already_on_disk_is_sent_at_its_authors_version() {
    let mut wrong = Vec::new();
    for kind in KINDS {
        for how in [Altered::Lowered, Altered::Raised] {
            let s = scene(kind);
            let c = s.copy();
            c.append_raw(&s.altered(how));
            let r = s.reading(&c.rail);
            if !r.whole() {
                wrong.push(format!("{kind:?}, v {how:?}: the act is not counted: {r:?}"));
            }
            let lacks = s.copy().rail.digest(NS).unwrap();
            let (given, _) = c.rail.ops_missing_from_within(NS, &lacks, NO_BUDGET).unwrap();
            let (sent, stamped) = (given.iter().map(stated).collect::<Vec<_>>(), stated(&s.truth));
            if sent != [stamped] {
                wrong.push(format!(
                    "{kind:?}, v {how:?}: sent at v={sent:?}, its author's {stamped}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// **Whatever `v` a line states, the fold reads the act its signature
/// covers** (`svrngs-core/src/authority/evidence.rs` `statement`): over
/// lines signed at fixed times, for every `v` from 0 to past what this
/// build understands, the keeper's cut counts when its line alone is held
/// and when the true line is held beside it, whichever of the two the fold
/// keeps for the id (`admit.rs`, one line an id).
#[test]
fn the_fold_counts_an_act_whatever_v_its_line_states() {
    let bo = signed(&key(2), 100, 0, record("bo's"));
    let cy = signed(&key(3), 101, 0, record("cy's"));
    let first = signed(&key(1), 102, 0, record("alex's first"));
    let cut = RailAct::Remove {
        key: actor_of(&key(3)),
        through: vec![cy.id.clone()],
    };
    let truth = after(&key(1), &first, 103, cut);
    let before = [bo, cy, first];
    let counts = |lines: &[&Op<SignedOp>]| {
        let held = ActSet::of(before.iter().chain(lines.iter().copied()));
        let a = admit(&held, &[], &ring(), NS, &Ed25519Verifier);
        let cut_counts = a.membership().counted.contains(&truth.id);
        assert_eq!(cut_counts, !a.membership().standing.contains(&actor_of(&key(3))));
        cut_counts && a.gaps().is_empty()
    };
    assert!(counts(&[&truth]), "the control: the true cut alone counts");
    assert!(!counts(&[]), "the control: no cut held, none counts");
    let mut wrong = Vec::new();
    for v in 0..=SignedOp::UNDERSTANDS + 3 {
        let x = read_stating(&truth, v);
        if !counts(&[&x]) {
            wrong.push(format!("v {v} alone"));
        }
        if !counts(&[&x, &truth]) {
            wrong.push(format!("v {v} beside the true line"));
        }
    }
    assert!(wrong.is_empty(), "the cut does not count for: {wrong:?}");
}

/// **The control: `v` still names an absence honestly.** A line of a kind
/// this build does not have, at a version above what it understands, in a
/// journal file, is one `NewerVersionLine` skip and every other line is
/// read: the true line after it is counted. The same unknown kind at a
/// version this build understands is one `MalformedLine`.
#[test]
fn control_a_line_of_an_unknown_kind_is_one_skip_named_by_its_v() {
    for (v, newer) in [(SignedOp::UNDERSTANDS + 1, true), (SignedOp::UNDERSTANDS, false)] {
        let s = scene(Kind::Ordinary);
        let c = s.copy();
        let mut line = serde_json::to_value(&s.truth).unwrap();
        line["op"] = "a_kind_from_a_later_build".into();
        line["v"] = v.into();
        c.append_raw(&line);
        assert_eq!(c.take(&[&text(&s.truth)]), 1, "v {v}: the true line is stored after it");
        let r = s.reading(&c.rail);
        assert!(r.counted && r.effect, "v {v}: every other line is read: {r:?}");
        match (newer, r.gaps.as_slice()) {
            (true, [RailGap::NewerVersionLine { line: 4, v: said }]) => assert_eq!(*said, v),
            (false, [RailGap::MalformedLine { line: 4, .. }]) => {}
            _ => panic!("v {v}: one skip, named by its `v`: {:?}", r.gaps),
        }
        assert!(!r.complete, "v {v}: and the answer says it covers a subset");
        assert_eq!(c.reread(&s), r, "v {v}: reread from disk");
    }
}

/// **A line this build parses only by dropping what it does not know
/// counts nowhere.** A later build's line of a kind this build has, signed
/// over a field this build has not: read here, the field is gone, so the id
/// its content derives is not the one its author signed and its signature
/// does not verify. It is held as a gap, never as an act, whatever `v` it
/// states; the signature decides it, as for any line.
#[test]
fn a_line_signed_over_a_field_this_build_does_not_know_counts_nowhere() {
    let s = scene(Kind::Ordinary);
    let t = &s.truth;
    let k = &t.kind;
    let known = body_json(&k.act, k.on_behalf_of.as_deref(), k.view.as_ref(), k.grant.as_ref());
    let body = format!(r#"{},"said_by_a_later_build":1}}"#, known.strip_suffix('}').unwrap());
    let id = act_id(NS, &t.actor, t.kind.seq, t.kind.prev.as_ref(), t.ts_unix, &body);
    for v in [u64::from(SignedOp::UNDERSTANDS) + 1, stated(t)] {
        let c = s.copy();
        let mut line = serde_json::to_value(t).unwrap();
        line["said_by_a_later_build"] = 1.into();
        line["id"] = serde_json::to_value(&id).unwrap();
        line["sig"] = sign_ring_op(&key(1), &id).into();
        line["v"] = v.into();
        c.append_raw(&line);
        let r = s.reading(&c.rail);
        assert!(!r.counted && !r.effect, "v {v}: not an act: {r:?}");
        assert!(!r.complete && !r.gaps.is_empty(), "v {v}: a gap, said: {r:?}");
        println!("a later build's field, v {v}: {:?}", r.gaps);
        assert_eq!(c.reread(&s), r, "v {v}: reread from disk");
    }
}
