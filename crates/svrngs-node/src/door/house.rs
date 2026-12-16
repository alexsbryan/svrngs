// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group's settings let through a lend, never more than lent: eudoxia folds the record and answers each use
//! (#9), one owner task a group.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eudoxia_community::group::{
    self, Caution, Declared, Entry, GroupState, Learned, Offer, Record, RecordGap, Standing,
    ThingId, Unknown, Use, Value, Who,
};
pub(crate) use eudoxia_community::group::{Decision, Reason, Whose};
use svrngs_core::{AdmittedOp, OpId, RailGap, Span};
use tokio::sync::{mpsc, oneshot};

use super::limit::House;
use super::{unix_now, Door};
use crate::lend::Lend;

/// The `app` a Group rules entry carries: the page's folder under apps/, by its shelf line (build.rs). Only its part of
/// the record decides.
const RULES: &str = env!("SVRNGS_HOUSE_RULES_APP");
/// The door's caution now: no group can choose its own yet.
const CAUTION: Caution = Caution::Light;

/// `group`'s record as eudoxia reads it: its ops as the page reads them (svrngs-core `Wire`), who stood when, its gaps.
#[cfg(test)]
fn record(
    group: &str,
    (ops, spans, gaps): (impl serde::Serialize, &[Span], &[RailGap]),
) -> Result<Record, String> {
    let entries = serde_json::to_value(ops).and_then(serde_json::from_value::<Vec<Entry>>);
    let entries =
        entries.map_err(|e| format!("an admitted op doesn't read as eudoxia's entry: {e}"))?;
    Ok(Record {
        group: group.into(),
        app: RULES.into(),
        entries,
        spans: spans_of(spans),
        gaps: gaps.iter().filter_map(gap).collect(),
    })
}

/// Who stood when, as eudoxia reads it.
fn spans_of(spans: &[Span]) -> Vec<group::Span> {
    let span = |s: &Span| group::Span {
        person: s.person.name().as_str().into(),
        joined: s.joined,
        left: s.left,
        person_key: s.person_key.clone(),
    };
    spans.iter().map(span).collect()
}

/// A gap that bears on a group: missing, out of order, a place used twice, or refused; no member's record lacks the rest.
fn gap(g: &RailGap) -> Option<RecordGap> {
    let id = OpId::to_string;
    Some(match g.clone() {
        RailGap::SequenceHole { actor, from, to } => RecordGap::SequenceHole { actor, from, to },
        RailGap::WrongPrevious { id: i, actor, seq } => RecordGap::WrongPrevious {
            id: id(&i),
            actor,
            seq,
        },
        RailGap::SequenceFork { actor, seq, ids } => RecordGap::SequenceFork {
            actor,
            seq,
            ids: ids.iter().map(id).collect(),
        },
        RailGap::NotAMember { id: i, actor }
        | RailGap::Removed { id: i, actor }
        | RailGap::Ungranted { id: i, actor, .. } => RecordGap::Refused { id: id(&i), actor },
        _ => return None,
    })
}

/// What `lend`'s owner offers a group, the owner's layer: its id, number away, guests, and each declared operation with
/// its unit and owner's most.
pub(crate) fn offer(lend: &Lend) -> Offer {
    let bound = (lend.terms.governed.as_ref()).map(|g| g.applied(&lend.terms.most));
    let declared = |op: &crate::lend::governed::Op| {
        let d = match &op.key {
            Some(k) => Declared::Amount {
                unit: k.unit.as_str().into(),
                most: Some(k.max),
            },
            None => Declared::NoAmount,
        };
        (op.verb.as_str().to_string(), d)
    };
    // A lend from before ids is named by no group's setting: only those for every thing reach it.
    let thing = lend.terms.thing.clone().unwrap_or(ThingId(String::new()));
    Offer {
        thing,
        at_once: lend.terms.limit,
        guests: lend.guests_own(),
        ops: bound.iter().flat_map(|g| g.ops()).map(declared).collect(),
    }
}

/// Where `group`'s learned state is kept, as `ext`: its JSON, or the mark that commits to it.
fn kept_at(dir: &Path, group: &str, ext: &str) -> PathBuf {
    dir.join("house").join(format!("{group}.{ext}"))
}

/// What a mark commits to: what was learned, as its canonical JSON, digested.
fn digest(learned: &Learned) -> String {
    canon_core::id::digest_hex(&serde_json::to_vec(learned).expect("what was learned serializes"))
}

/// A group's last good checkpoint: its version, counted from 1 by each keep, and what was learned, whole.
#[derive(Debug, Clone, Default, PartialEq)]
struct Checkpoint {
    version: u64,
    learned: Learned,
}

/// What a group's two files prove: a first use, the checkpoint both agree on, or continuity lost and why.
#[derive(Debug)]
enum Found {
    /// Neither file: nothing was ever kept for the group here.
    First,
    Whole(Checkpoint),
    /// Kept once, unreadable now: what its mark still commits to, and what its file says, each where it reads.
    Lost {
        why: String,
        mark: Option<Checkpoint>,
        file: Option<Learned>,
    },
}

/// The mark's bytes: the group, the version, what was learned and its digest, so the mark verifies alone.
fn mark_of(group: &str, at: &Checkpoint) -> Vec<u8> {
    let learned = serde_json::to_value(&at.learned).expect("what was learned serializes");
    let mark = serde_json::json!({ "group": group, "version": at.version, "digest": digest(&at.learned), "learned": learned });
    serde_json::to_vec(&mark).expect("a mark serializes")
}

/// A mark read: its checkpoint where it names `group` and its digest is its own learned's; else why not.
fn read_mark(group: &str, bytes: &[u8]) -> Result<Checkpoint, String> {
    let mark: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let learned = serde_json::from_value::<Learned>(mark["learned"].clone());
    let learned = learned.map_err(|e| format!("its learned: {e}"))?;
    let version = mark["version"].as_u64().filter(|v| *v > 0);
    let named = mark["group"].as_str() == Some(group);
    let whole = mark["digest"].as_str() == Some(digest(&learned).as_str());
    match (version, named, whole) {
        (Some(version), true, true) => Ok(Checkpoint { version, learned }),
        _ => Err(format!("a mark for {group} that doesn't verify (version {version:?}, named {named}, whole {whole})")),
    }
}

/// `group`'s files read: none is a first use; a file and the mark that commits to it are its checkpoint; else lost.
fn found(dir: &Path, group: &str) -> Found {
    let read = |ext: &str| {
        let path = kept_at(dir, group, ext);
        match std::fs::read(&path) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    };
    let (mark, file) = (read("kept"), read("json"));
    if matches!((&mark, &file), (Ok(None), Ok(None))) {
        return Found::First;
    }
    let mark = mark.and_then(|b| read_mark(group, &b.ok_or("a file kept with no mark")?));
    let file = file.and_then(|b| {
        let bytes = b.ok_or("missing once marked")?;
        serde_json::from_slice(&bytes).map_err(|e| format!("unreadable: {e}"))
    });
    let lost = |why, mark, file| Found::Lost { why, mark, file };
    match (mark, file) {
        (Err(why), file) => lost(why, None, file.ok()),
        (Ok(m), Err(why)) => lost(why, Some(m), None),
        (Ok(m), Ok(f)) if digest(&m.learned) == digest(&f) => Found::Whole(m),
        (Ok(m), Ok(f)) => {
            let why = format!("its file is not what mark {} commits to", m.version);
            lost(why, Some(m), Some(f))
        }
    }
}

/// What `group`'s files hold as learned: nothing on first use, the checkpoint where it verifies, else why not.
#[cfg(test)]
fn read_kept(dir: &Path, group: &str) -> Result<Learned, String> {
    match found(dir, group) {
        Found::First => Ok(Learned::default()),
        Found::Whole(at) => Ok(at.learned),
        Found::Lost { why, .. } => Err(why),
    }
}

/// `at` kept for good, mark first, then the file, each synced; none where no rule writer was seen, as then it decides
/// nothing (fold's `wrote`).
fn keep(at: &Checkpoint, dir: &Path, group: &str) -> Result<(), String> {
    let quiet = at.learned.writers.is_empty();
    tracing::debug!(target: "door", group, version = at.version, quiet, "door: what a group taught, kept mark first where any rule writer was seen");
    if quiet {
        return Ok(());
    }
    let (path, mark, house) = (
        kept_at(dir, group, "json"),
        kept_at(dir, group, "kept"),
        dir.join("house"),
    );
    let text = serde_json::to_vec(&at.learned).expect("what was learned serializes");
    // Made and synced until the first mark is written, so a failed sync is retried, never skipped (first-sync.sh).
    let made = (!mark.exists()).then(|| {
        std::fs::create_dir_all(&house).map_err(|e| (house.clone(), e))?;
        sync_folder(dir)
    });
    let wrote = (made.unwrap_or(Ok(())))
        .and_then(|()| synced_whole(&mark, &mark_of(group, at)))
        .and_then(|()| synced_whole(&path, &text));
    wrote.map_err(|(at, e)| {
        tracing::warn!(target: "door", group, at = %at.display(), error = %e, "door: what the group taught could not be kept");
        format!("{}: {e}", at.display())
    })
}

/// `bytes` at `path`, synced, renamed, its folder synced: a power loss keeps old or new. Only a checkpoint pays for it.
fn synced_whole(path: &Path, bytes: &[u8]) -> Result<(), (PathBuf, std::io::Error)> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let partial = path.with_file_name(format!(".{name}.partial"));
    let synced =
        |mut f: std::fs::File| std::io::Write::write_all(&mut f, bytes).and_then(|()| f.sync_all());
    (std::fs::File::create(&partial).and_then(synced)).map_err(|e| (partial.clone(), e))?;
    std::fs::rename(&partial, path).map_err(|e| (path.to_path_buf(), e))?;
    sync_folder(path.parent().unwrap_or(Path::new(".")))
}

/// `folder` synced, so a name made in it lasts; not on Windows, where a folder can't be opened (power loss untested).
fn sync_folder(folder: &Path) -> Result<(), (PathBuf, std::io::Error)> {
    #[cfg(unix)]
    std::fs::File::open(folder)
        .and_then(|d| d.sync_all())
        .map_err(|e| (folder.to_path_buf(), e))?;
    #[cfg(not(unix))]
    let _ = folder;
    Ok(())
}

/// What a group's owner holds between turns: the checkpoint as kept, and the state last read with its evidence.
pub(crate) struct Kept {
    at: Checkpoint,
    read: Option<(String, GroupState)>,
}

/// One turn of a group's owner, on what it holds ([`Held`]).
type Turn = Box<dyn FnOnce(&mut Held) + Send>;

/// Each group's owner, one task a group told by messages (RUST_ARCH §3): another group never waits.
#[derive(Debug, Clone)]
pub(crate) struct Groups(mpsc::UnboundedSender<(String, Turn)>);

impl Default for Groups {
    /// The groups' owners, found by one router task; each ends as the last handle drops.
    fn default() -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(String, Turn)>();
        tokio::spawn(async move {
            let mut groups = BTreeMap::<String, mpsc::UnboundedSender<Turn>>::new();
            while let Some((group, turn)) = rx.recv().await {
                let owner = groups.entry(group.clone()).or_insert_with(|| owner(group));
                drop(owner.send(turn));
            }
        });
        Self(tx)
    }
}

/// `group`'s owner: one task holding what it read and learned, each turn in the order sent, run where its file may
/// block.
fn owner(group: String) -> mpsc::UnboundedSender<Turn> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Turn>();
    tracing::debug!(target: "door", group, "door: a group's owner begins, its file read on its first turn");
    tokio::spawn(async move {
        let mut held = Held::default();
        while let Some(turn) = rx.recv().await {
            let turned = tokio::task::spawn_blocking(move || {
                turn(&mut held);
                held
            });
            // A turn stopped mid-way (a panic) leaves nothing held: the next reads the file, as after a restart.
            held = turned.await.unwrap_or_else(|_| {
                tracing::warn!(target: "door", group, "door: a group's turn stopped; the next reads its file");
                Held::default()
            });
        }
    });
    tx
}

impl Groups {
    /// `turn` run by `group`'s owner, after every turn sent before it.
    async fn turn<R: Send + 'static>(
        &self,
        group: &str,
        turn: impl FnOnce(&mut Held) -> R + Send + 'static,
    ) -> Result<R, String> {
        let (tx, rx) = oneshot::channel();
        let turn: Turn = Box::new(move |held| drop(tx.send(turn(held))));
        let sent = self.0.send((group.to_string(), turn));
        sent.map_err(|_| "the groups' owners stopped".to_string())?;
        rx.await
            .map_err(|_| format!("{group}'s owner stopped before it read"))
    }
}

/// What a state is read from: every entry by its id, with what the record says of it beside (its void, whose it is),
/// who stood when, and the gaps.
fn evidence(record: &Record) -> String {
    let ops: Vec<_> = (record.entries.iter())
        .map(|e| (e.id.as_str(), e.voided, &e.person, &e.person_key))
        .collect();
    let seen = (ops, &record.spans, &record.gaps);
    canon_core::id::digest_hex(&serde_json::to_vec(&seen).expect("evidence serializes"))
}

/// Whether `record` still holds each writer's newest entry `learned` saw, so nothing it verified is missing.
fn holds(record: &Record, learned: &Learned) -> bool {
    let refused = (record.gaps.iter()).filter_map(|g| match g {
        RecordGap::Refused { id, .. } => Some(id.as_str()),
        _ => None,
    });
    let ids: std::collections::BTreeSet<&str> = (record.entries.iter().map(|e| e.id.as_str()))
        .chain(refused)
        .collect();
    learned
        .heads
        .values()
        .all(|(_, id)| ids.contains(id.as_str()))
}

/// What `a`, the verified mark's, and `b` each learned, together: each writer's newer head, every writer and every fork
/// either saw.
fn merged(a: &Learned, b: Option<&Learned>) -> Learned {
    let mut both = a.clone();
    for (actor, head) in b.iter().flat_map(|b| &b.heads) {
        let ours = both
            .heads
            .entry(actor.clone())
            .or_insert_with(|| head.clone());
        if (head.0, &head.1) > (ours.0, &ours.1) {
            *ours = head.clone();
        }
    }
    both.writers
        .extend(b.iter().flat_map(|b| b.writers.iter().cloned()));
    // A head is the same with or without a branch, so `b`'s forks stay; unverified, as seen, never held (annotation.sh).
    for (actor, at) in b.iter().flat_map(|b| &b.forks) {
        for (seq, lines) in at {
            let ours = both.forks.entry(actor.clone()).or_default();
            let ours = ours.entry(*seq).or_default();
            for id in lines.keys() {
                ours.entry(id.clone()).or_insert(None);
            }
        }
    }
    both
}

/// `record` read where continuity is lost: unread. Where it holds all the mark and file verified, a checkpoint covering
/// both is kept.
fn lost(
    dir: &Path,
    record: &Record,
    now: i64,
    (why, mark, file): (String, Option<Checkpoint>, Option<Learned>),
) -> GroupState {
    let whole = mark
        .as_ref()
        .filter(|m| holds(record, &m.learned) && file.as_ref().is_none_or(|f| holds(record, f)));
    let from = match (whole, &mark) {
        (Some(m), _) => merged(&m.learned, file.as_ref()),
        (None, Some(m)) => m.learned.clone(),
        (None, None) => Learned::default(),
    };
    let (mut state, next) = group::fold(record, now, &from, CAUTION);
    state.unknown.push(Unknown {
        thing: None,
        reason: Reason::Unread,
    });
    // Never older over newer: what is kept covers the mark, the file and the record, or nothing is.
    let repaired = whole.map(|m| {
        let at = Checkpoint {
            version: m.version + 1,
            learned: next,
        };
        keep(&at, dir, &record.group).map(|()| at.version)
    });
    tracing::debug!(target: "door", group = record.group, why, marked = ?mark.as_ref().map(|m| m.version), file = file.is_some(), ?repaired,
        "door: continuity lost, unread; a checkpoint covering mark, file and record kept only where the record holds all both verified");
    state
}

/// `record` at `now` on what `held` learned: as last read while evidence and clock allow, else folded, kept, then told;
/// lost, unread.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the whole read, which the owner's carried one is tested equal to"
    )
)]
fn read(dir: &Path, held: &mut Option<Kept>, record: &Record, now: i64) -> GroupState {
    let seen = evidence(record);
    read_seen(dir, held, (record, &seen), now, &mut |learned| {
        group::fold(record, now, learned, CAUTION)
    })
}

/// [`read`], `seen` naming `record`'s evidence (the same name, the same record) and `fold` folding it on what was
/// learned, as [`group::fold`] does.
fn read_seen(
    dir: &Path,
    held: &mut Option<Kept>,
    (record, seen): (&Record, &str),
    now: i64,
    fold: &mut dyn FnMut(&Learned) -> (GroupState, Learned),
) -> GroupState {
    let was = match held.take() {
        Some(h) => h,
        None => match found(dir, &record.group) {
            Found::First => Kept {
                at: Checkpoint::default(),
                read: None,
            },
            Found::Whole(at) => Kept { at, read: None },
            Found::Lost { why, mark, file } => return lost(dir, record, now, (why, mark, file)),
        },
    };
    let key = format!("{seen} {}", was.at.version);
    let fresh = |(k, s): &(String, GroupState)| {
        *k == key && s.at <= now && s.recheck.is_none_or(|r| now < r)
    };
    let cached = was.read.as_ref().filter(|r| fresh(r));
    tracing::debug!(target: "door", group = record.group, cached = cached.is_some(), entries = record.entries.len(),
        "door: a group's state as last read, while its evidence is the same and its clock before a recheck, else folded");
    if let Some((_, state)) = cached {
        let state = state.clone();
        *held = Some(was);
        return state;
    }
    let (mut state, next) = fold(&was.at.learned);
    let at = match was.at.learned == next {
        true => Ok(was.at),
        false => {
            let at = Checkpoint {
                version: was.at.version + 1,
                learned: next,
            };
            keep(&at, dir, &record.group).map(|()| at)
        }
    };
    let writers = at.as_ref().map(|a| a.learned.writers.len()).ok();
    tracing::debug!(target: "door", group = record.group, kept = ?at.as_ref().map(|a| a.version), ?writers,
        "door: what the group taught kept across restarts before it is told, or unread");
    // A failed write is read from the files again next time, where continuity may be lost.
    let Ok(at) = at else {
        state.unknown.push(Unknown {
            thing: None,
            reason: Reason::Unread,
        });
        return state;
    };
    *held = Some(Kept {
        read: Some((format!("{seen} {}", at.version), state.clone())),
        at,
    });
    state
}

/// `group`'s state now, at this computer's clock, read in its owner's turn; or why it can't be.
pub(crate) async fn state(door: &Door, group: &str) -> Result<GroupState, String> {
    let (dir, rail, name) = (door.data_dir.clone(), door.rail.clone(), group.to_string());
    let turn = move |held: &mut Held| {
        let now = unix_now().ok_or_else(|| "this computer's clock cannot be read".to_string())?;
        let admission = rail.admission(&name).map_err(|e| e.to_string())?;
        let spans = admission.membership().spans();
        turned(
            &dir,
            held,
            (&name, admission.wire().0, &spans[..], admission.gaps()),
            now,
        )
    };
    let read = door.groups.turn(group, turn).await.and_then(|r| r);
    read.inspect_err(|why| {
        tracing::warn!(target: "door", group, why, "door: refused — the group's record could not be read, so its settings open nothing");
    })
}

/// `group`'s answer to `use_` of `lend` now, and whose record it waits on; unread where its record can't be.
pub(crate) async fn checked(
    door: &Door,
    lend: &Lend,
    group: &str,
    use_: &Use,
) -> (Decision, Option<GroupState>) {
    let state = state(door, group).await.ok();
    let decision = match &state {
        Some(s) => group::check(s, &offer(lend), use_),
        None => Decision::Unknown {
            reason: Reason::Unread,
        },
    };
    tracing::debug!(target: "door", group, lend = %lend.name, ?decision, "door: the group answered one use, on its state now");
    (decision, state)
}

/// `group`'s answer to a guest's, or the member whose first key is `person`'s, use of `lend`: its own number, or why
/// it shuts them.
pub(crate) async fn through(
    door: &Door,
    lend: &Lend,
    (group, guest): (&str, bool),
    person: &str,
) -> Result<House, Shut> {
    let who = match guest {
        true => Who::Guest,
        false => Who::Member(person.to_string()),
    };
    let use_ = Use {
        who,
        thing: offer(lend).thing,
        jobs: Vec::new(),
        op: None,
    };
    let (decision, state) = checked(door, lend, group, &use_).await;
    let whose = state.map_or(Whose::Nobody, |s| s.whose);
    tracing::debug!(target: "door", group, lend = %lend.name, guest, ?decision, "door: a use through a group, let in under its own number or shut by it");
    admits(decision)
        .map(|n| (group.to_string(), n))
        .map_err(|r| Shut(r, whose))
}

/// What the door does with a decision: let in, counted against the group's own number if it has one; or shut, and why.
pub(crate) fn admits(d: Decision) -> Result<Option<std::num::NonZeroU16>, Reason> {
    match d {
        Decision::Permit { layers, .. } => Ok(layers.group.at_once),
        Decision::Refused { reason, .. } | Decision::Unknown { reason } => Err(reason),
    }
}

/// `lend` as `group` narrows it, for its owner's home page: both layers, each job and who holds it, who is who, and
/// where its Group rules page is.
pub(crate) async fn shown(
    door: &Door,
    lend: &Lend,
    group: &str,
) -> Result<serde_json::Value, String> {
    let state = state(door, group).await?;
    let offer = offer(lend);
    let layers = group::layers(&state, &offer);
    let label = svrngs_core::pass::Label::carried(env!("SVRNGS_HOUSE_RULES_KIND"), group);
    let rules = crate::origin::origin(&label, door.folders.host.api_port);
    let spans = door.rail.admission(group).map_err(|e| e.to_string())?;
    let people: BTreeMap<_, _> = (spans.membership().spans().iter())
        .map(|s| (s.person_key.clone(), s.person.name().as_str().to_owned()))
        .collect();
    let jobs = jobs(&state, &offer.thing);
    tracing::debug!(target: "door", group, lend = %lend.name, basis = ?layers.basis, jobs = jobs.len(), "door: a group's layer of a lend, shown to its owner");
    Ok(serde_json::json!({ "layers": layers, "jobs": jobs, "people": people, "rules": rules }))
}

/// Each job in force for `thing` and who holds it now, as a page says it: `{role, holders: [{member}]}`.
fn jobs(state: &GroupState, thing: &ThingId) -> Vec<serde_json::Value> {
    let Some(view) = state.views.first() else {
        return Vec::new();
    };
    let held = |s: &&group::Held| s.standing == Standing::In;
    let values = || view.settings.iter().filter(held);
    let holders = |act: &str, job: &group::Job| {
        let seated = values().filter_map(|s| match &s.value {
            Some(Value::Seat(x)) if x.job == act => Some((x, s.accepted.is_some())),
            _ => None,
        });
        let started = |(_, accepted): &(&group::Seat, bool)| {
            job.starts == group::Starts::OnDecision || *accepted
        };
        let members = seated
            .filter(started)
            .map(|(x, _)| serde_json::json!({ "member": x.member }));
        members.collect::<Vec<_>>()
    };
    (values().filter_map(|h| match &h.value {
        Some(Value::Job(j)) if j.thing.as_ref().is_none_or(|t| t == thing) => {
            Some(serde_json::json!({ "role": j.name, "holders": holders(&h.act, j) }))
        }
        _ => None,
    }))
    .collect()
}

/// Why a group's settings shut someone out of a lend: the reason, refused or unknown, and whose record it waits on.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Shut(pub(crate) Reason, pub(crate) Whose);

impl Shut {
    /// What the person shut out of lend `name` is told, on a page or a raw port alike (door/words.txt).
    pub(crate) fn words(&self, name: &str) -> String {
        let key = super::words::key("shut", self.0);
        let (whose, who) = match (self.0, &self.1) {
            (Reason::Incomplete, Whose::Missing(who)) => (".missing", who.as_str()),
            (Reason::Unsure | Reason::Limit, Whose::Forked(who)) => (".forked", who.as_str()),
            _ => ("", ""),
        };
        super::words::say(&format!("{key}{whose}"), &[("name", name), ("who", who)])
    }
}

/// What a group's owner holds between turns: what it kept and read ([`Kept`]), and the record as last converted.
#[derive(Default)]
pub(crate) struct Held {
    kept: Option<Kept>,
    wired: Wired,
}

/// A group's record as eudoxia reads it, kept by its owner: each entry converted once, compared by op id each turn.
#[derive(Default)]
struct Wired {
    record: Option<Record>,
    ids: Vec<[u8; 32]>,
    /// Counted up whenever an entry, a span or a gap moves: the record's evidence for the owner's cache.
    turn: u64,
    /// What the last fold read: eudoxia reads other apps' new lines on from it.
    last: Option<group::Folded>,
    /// How many turns were read on so, not folded whole.
    carried: u64,
}

/// How the record moved since the owner's last turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moved {
    Same,
    /// Entries from this index on are new or moved; the rest, the spans and the gaps are as they were.
    From(usize),
    Other,
}

/// `op` as eudoxia's entry, as [`record`] reads each.
fn entry(op: &AdmittedOp) -> Result<Entry, String> {
    let value = serde_json::to_value(op).and_then(serde_json::from_value::<Entry>);
    value.map_err(|e| format!("an admitted op doesn't read as eudoxia's entry: {e}"))
}

/// Whether `e` still says what `op` says: the id binds its content (svrngs-core op.rs `OpId`); its void and whose it is
/// are checked.
fn same(e: &Entry, id: &[u8; 32], op: &AdmittedOp) -> bool {
    id == op.id.as_bytes()
        && e.voided == op.voided
        && e.actor == op.actor
        && e.seq == op.seq
        && e.ts_unix == op.ts_unix
        && e.person == op.person.name().as_str()
        && e.person_key == op.person_key
        && e.on_behalf_of == op.on_behalf_of
}

impl Wired {
    /// The record brought to `ops`, `spans` and `gaps`, and how it moved: entries reused by id, converted only where new
    /// or changed.
    fn bring(
        &mut self,
        group: &str,
        (ops, spans, gaps): (&[AdmittedOp], Vec<group::Span>, Vec<RecordGap>),
    ) -> Result<Moved, String> {
        let first = self.record.is_none();
        let record = self.record.get_or_insert_with(|| Record {
            group: group.into(),
            app: RULES.into(),
            entries: Vec::new(),
            spans: Vec::new(),
            gaps: Vec::new(),
        });
        let framed = !first && record.spans == spans && record.gaps == gaps;
        (record.spans, record.gaps) = (spans, gaps);
        let held = record.entries.len().min(ops.len());
        let differs = |i: &usize| !same(&record.entries[*i], &self.ids[*i], &ops[*i]);
        let from = (0..held).find(differs).unwrap_or(held);
        let unmoved = from == record.entries.len() && from == ops.len();
        if !unmoved {
            let tail = record.entries.split_off(from);
            let mut by_id: BTreeMap<[u8; 32], Entry> =
                self.ids.split_off(from).into_iter().zip(tail).collect();
            for op in &ops[from..] {
                let id = *op.id.as_bytes();
                let entry = match by_id.remove(&id) {
                    Some(e) if same(&e, &id, op) => e,
                    _ => entry(op)?,
                };
                record.entries.push(entry);
                self.ids.push(id);
            }
        }
        let moved = match (framed, unmoved) {
            (true, true) => Moved::Same,
            (true, false) => Moved::From(from),
            (false, _) => Moved::Other,
        };
        if moved != Moved::Same {
            self.turn += 1;
        }
        Ok(moved)
    }
}

/// `group`'s state on `ops`, `spans` and `gaps` at `now`, as [`read`] answers it, the record brought up to date and
/// folded only as moved.
fn turned(
    dir: &Path,
    held: &mut Held,
    (group, ops, spans, gaps): (&str, &[AdmittedOp], &[Span], &[RailGap]),
    now: i64,
) -> Result<GroupState, String> {
    let gaps = gaps.iter().filter_map(gap).collect();
    let moved = held.wired.bring(group, (ops, spans_of(spans), gaps))?;
    let Wired {
        record,
        turn,
        last,
        carried: on,
        ..
    } = &mut held.wired;
    let record = record.as_ref().expect("brought");
    let turn = *turn;
    tracing::debug!(target: "door", group, ?moved, turn, entries = record.entries.len(), "door: a group's record brought up to date, only what moved converted");
    let seen = format!("turn {turn}");
    let fold = &mut |learned: &Learned| carried((last, on), record, moved, learned, now);
    Ok(read_seen(dir, &mut held.kept, (record, &seen), now, fold))
}

/// `record` folded on `learned` at `now` as [`group::fold`] answers: read on from `last` ([`group::advance`]) where it
/// can, else whole.
fn carried(
    (last, carried): (&mut Option<group::Folded>, &mut u64),
    record: &Record,
    moved: Moved,
    learned: &Learned,
    now: i64,
) -> (GroupState, Learned) {
    let on = match (moved, last.as_mut()) {
        (Moved::From(from), Some(folded)) => group::advance(folded, record, (from, now), learned),
        _ => None,
    };
    tracing::debug!(target: "door", group = record.group, ?moved, read_on = on.is_some(),
        "door: a group's record read on from its last fold where only entries after a place moved, else folded whole");
    if let Some(read) = on {
        *carried += 1;
        return read;
    }
    let (state, next, folded) = group::fold_kept(record, now, learned, CAUTION);
    *last = Some(folded);
    (state, next)
}

#[cfg(test)]
#[path = "house_tests.rs"]
mod tests;
