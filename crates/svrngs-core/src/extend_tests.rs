// SPDX-License-Identifier: AGPL-3.0-or-later
//! A kept fold extended by a batch equals [`admit`] over the set with it (DESIGN §6, "The kept fold").

// Keys 1-3 are `ring`'s, 1 the keeper; key 4 is let in as dee; key 5 is nobody's.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::tests_support::*;
use crate::*;

/// xorshift64: the same draws from the same seed everywhere, so a failure names its seed.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

const PATHS: [&str; 5] = [
    "a.txt",
    "b.txt",
    "notes/c.md",
    "apps/x/index.html",
    "apps/x/app.js",
];

/// One history as written: each key's newest line and skew from the clock, whether lines may fork, the lines.
struct History {
    rng: Rng,
    tips: BTreeMap<u8, Op<SignedOp>>,
    skew: BTreeMap<u8, i64>,
    forks: bool,
    clock: i64,
    lines: Vec<Op<SignedOp>>,
    /// Corrections written of a folder change or a yes.
    folder_corrections: usize,
}

impl History {
    /// Plain: no skew and no fork.
    fn new(seed: u64, plain: bool) -> Self {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let skew = (1..=5)
            .map(|k| (k, (rng.below(61) as i64 - 30) * i64::from(!plain)))
            .collect();
        let mut history = Self {
            rng,
            tips: BTreeMap::new(),
            skew,
            forks: !plain,
            clock: 10_000,
            lines: Vec::new(),
            folder_corrections: 0,
        };
        let link = SigningKey::from_bytes(&[0xa5; 32]);
        let invite = history.write(1, invite_of(&link, i64::MAX, None));
        let admit = redeeming(&invite, "dee", &key(4), Device::Computer);
        history.write(1, admit);
        history
    }

    /// `k`'s next line, after its newest, at its own clock; now and then a fork beside its newest, or its clock set
    /// back a minute.
    fn write(&mut self, k: u8, act: RailAct) -> Op<SignedOp> {
        self.clock += self.rng.below(3) as i64;
        if self.forks && self.rng.chance(2) {
            *self.skew.get_mut(&k).unwrap() -= 60;
        }
        let ts = self.clock + self.skew[&k];
        let tip = self.tips.get(&k);
        let fork = self.forks && tip.is_some() && self.rng.chance(1);
        let (seq, prev) = match tip {
            Some(t) if fork => (t.kind.seq, t.kind.prev.clone()),
            Some(t) => (t.kind.seq + 1, Some(t.id.clone())),
            None => (0, None),
        };
        let line = sign_act(&key(k), NS, ts, seq, prev, act, None, None, None);
        if !fork {
            self.tips.insert(k, line.clone());
        }
        self.lines.push(line.clone());
        line
    }

    fn a_line(&mut self) -> Option<Op<SignedOp>> {
        let n = self.lines.len();
        (n > 0).then(|| self.lines[self.rng.below(n)].clone())
    }

    fn a_hash(&mut self) -> ContentHash {
        ContentHash::from_bytes([1 + self.rng.below(2) as u8; 32])
    }

    /// A folder act: one or two changes over `paths`, each a write or a delete, its base an entry written or none.
    fn synced(&mut self, paths: &[&str]) -> RailAct {
        let mut changes = Vec::new();
        for _ in 0..1 + self.rng.below(2) {
            let path = SyncPath::parse(paths[self.rng.below(paths.len())]).unwrap();
            let named = self.a_line().filter(|_| self.rng.chance(60));
            let base = named.map(|l| Entry {
                key: l.actor.clone(),
                seq: l.kind.seq,
                path: path.clone(),
            });
            let now = self.rng.chance(85).then(|| (self.a_hash(), 10));
            changes.push(Change { path, now, base });
        }
        RailAct::Synced {
            folder: "Shared".into(),
            changes,
        }
    }

    /// The next line by any of the five keys: mostly a record, app entry, relay, folder change or yes; rarely a cut.
    fn next(&mut self) {
        let k = 1 + self.rng.below(5) as u8;
        let act = match self.rng.below(40) {
            0 => match self.a_line().filter(|l| l.actor == actor_of(&key(k))) {
                Some(target) => RailAct::Correct {
                    corrects: target.id,
                    replacement: None,
                },
                None => record("nothing to correct"),
            },
            1 => {
                let through = self
                    .tips
                    .get(&3)
                    .map(|t| t.id.clone())
                    .into_iter()
                    .collect();
                let key = actor_of(&key(3));
                self.write(1, RailAct::Remove { key, through });
                return;
            }
            2 => RailAct::Remove {
                key: actor_of(&key(k)),
                through: Vec::new(),
            },
            3 => RailAct::Seal,
            4..=9 => RailAct::Relay {
                url: self
                    .rng
                    .chance(80)
                    .then(|| format!("https://relay{}.example/", self.rng.below(3))),
            },
            10..=15 => {
                let mut files = Files::new();
                for path in &PATHS[3..] {
                    if self.rng.chance(70) {
                        files.insert(SyncPath::parse(path).unwrap(), self.a_hash());
                    }
                }
                let app = "x".into();
                RailAct::Runs { app, files }
            }
            16..=27 => self.synced(&PATHS),
            28..=33 => entry(self.rng.below(1000)),
            34..=35 => {
                let mine = actor_of(&key(k));
                let folder = |l: &&Op<SignedOp>| {
                    let changes =
                        matches!(l.kind.act, RailAct::Synced { .. } | RailAct::Runs { .. });
                    l.actor == mine && changes
                };
                let targets: Vec<OpId> = self
                    .lines
                    .iter()
                    .filter(folder)
                    .map(|l| l.id.clone())
                    .collect();
                if targets.is_empty() {
                    return;
                }
                self.folder_corrections += 1;
                let corrects = targets[self.rng.below(targets.len())].clone();
                RailAct::Correct {
                    corrects,
                    replacement: None,
                }
            }
            _ => record(&format!("r{}", self.rng.below(1000))),
        };
        self.write(k, act);
    }
}

/// An entry of app x's own part, which its write budget counts.
fn entry(n: usize) -> RailAct {
    let payload = Payload::new(serde_json::json!({ "kind": "x/note", "n": n })).unwrap();
    RailAct::Record { payload }
}

/// Kept, extended by each batch, against a whole fold of what is held after it: equal, or extension refused. The
/// batches extended, of those delivered.
fn deliver(history: &mut History, shuffled: bool) -> (usize, usize) {
    let mut order: Vec<Op<SignedOp>> = history.lines.clone();
    if shuffled {
        for i in (1..order.len()).rev() {
            order.swap(i, history.rng.below(i + 1));
        }
    }
    let mut held: Vec<Op<SignedOp>> = Vec::new();
    let mut kept = admitted(&held);
    let (mut batches, mut extended) = (0, 0);
    while !order.is_empty() {
        let n = (1 + history.rng.below(3)).min(order.len());
        let batch: Vec<Op<SignedOp>> = order.drain(..n).collect();
        held.extend(batch.iter().cloned());
        let whole = admitted(&held);
        batches += 1;
        kept = match kept.extended(&batch, NS, &Ed25519Verifier) {
            Some(kept) => {
                extended += 1;
                assert_eq!(kept, whole, "extended by {batch:#?}");
                kept
            }
            None => whole,
        };
    }
    (batches, extended)
}

/// Invariant 6, over random histories in random batches; nine in ten plain batches extend. Plants: see the commit.
#[test]
fn the_kept_fold_extended_by_a_line_is_the_fold_of_the_set_with_it() {
    let (mut batches, mut extended, mut folder_corrections) = (0, 0, 0);
    for seed in 0..300 {
        let mut history = History::new(seed, false);
        for _ in 0..30 + history.rng.below(30) {
            history.next();
        }
        folder_corrections += history.folder_corrections;
        let shuffled = seed % 3 == 1;
        let (b, e) = deliver(&mut history, shuffled);
        batches += b;
        extended += e;
    }
    // A Correct, and a line it names that arrives after it, fold whole: one batch in ten extends, at the least.
    assert!(
        extended * 10 > batches,
        "{extended} of {batches} batches extended"
    );
    assert!(
        folder_corrections > 100,
        "{folder_corrections} folder changes or yeses corrected"
    );
    let (mut batches, mut extended) = (0, 0);
    for seed in 0..40 {
        let mut history = History::new(1_000 + seed, true);
        for _ in 0..40 {
            let k = 1 + history.rng.below(3) as u8;
            let act = match history.rng.below(3) {
                0 => record("plain"),
                1 => entry(history.rng.below(1000)),
                _ => history.synced(&PATHS[..3]),
            };
            history.write(k, act);
        }
        let (b, e) = deliver(&mut history, false);
        batches += b;
        extended += e;
    }
    assert!(
        extended * 10 >= batches * 9,
        "{extended} of {batches} plain batches extended"
    );
}

/// A folder change outside apps/ timed before the lines held extends, placed where its time sorts it.
#[test]
fn a_folder_change_that_sorts_before_lines_held_extends_at_its_place() {
    let change = History::new(7, true).synced(&PATHS[..3]);
    let early = signed(&key(2), 100, 0, change);
    let held = vec![
        signed(&key(1), 200, 0, record("later")),
        signed(&key(3), 300, 0, record("later still")),
    ];
    let mut all = held.clone();
    all.push(early.clone());
    let extended = admitted(&held).extended(&[early], NS, &Ed25519Verifier);
    let extended = extended.expect("a folder change outside apps/ extends wherever it sorts");
    assert_eq!(extended, admitted(&all));
    assert_eq!(
        extended.ops()[0].actor,
        actor_of(&key(2)),
        "placed first, as its time says"
    );
}
