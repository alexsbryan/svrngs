//! The reference model: the state admissible change sets merge to in any order, a join written apart from svrngs-db
//! from APP_STATE §4 and Fly's fork.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::change::{Change, ChangeSet, RowKey, SENTINEL, SetId, State, Val};
use crate::replica::Table;
use crate::rule::Rule;

/// The join of every change taken so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Join {
    rows: BTreeMap<RowKey, Line>,
}

/// One row's part of the join: its causal length, and each non-key column's
/// winning change at that length.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    cl: i64,
    cells: BTreeMap<String, Change>,
}

impl Line {
    fn of(c: &Change) -> Line {
        let mut cells = BTreeMap::new();
        if c.cid != SENTINEL && c.cl % 2 == 1 {
            cells.insert(c.cid.clone(), c.clone());
        }
        Line { cl: c.cl, cells }
    }

    /// This line joined with another: the longer causal length's columns, or
    /// at one length each column's higher change.
    fn join(&mut self, other: &Line) {
        match other.cl.cmp(&self.cl) {
            Ordering::Less => {}
            Ordering::Greater => *self = other.clone(),
            Ordering::Equal => {
                for (cid, c) in &other.cells {
                    match self.cells.get(cid) {
                        Some(held) if !outranks(c, held) => {}
                        _ => {
                            self.cells.insert(cid.clone(), c.clone());
                        }
                    }
                }
            }
        }
    }
}

/// Whether `a` beats `b` for one column at one causal length: the most
/// edits, then the larger value, then the larger site.
fn outranks(a: &Change, b: &Change) -> bool {
    a.col_version
        .cmp(&b.col_version)
        .then_with(|| a.val.cmp_crsql(&b.val))
        .then_with(|| a.site.cmp(&b.site))
        == Ordering::Greater
}

impl Join {
    /// The join of these sets' changes.
    pub fn of<'a>(sets: impl IntoIterator<Item = &'a ChangeSet>) -> Join {
        let mut join = Join::default();
        for set in sets {
            join.add(set);
        }
        join
    }

    /// This join, having also taken `set`.
    pub fn add(&mut self, set: &ChangeSet) {
        for c in set.changes() {
            let line = Line::of(c);
            match self.rows.get_mut(&(c.table.clone(), c.pk.clone())) {
                Some(held) => held.join(&line),
                None => {
                    self.rows.insert((c.table.clone(), c.pk.clone()), line);
                }
            }
        }
    }

    /// This join joined with another.
    pub fn join(mut self, other: &Join) -> Join {
        for (key, line) in &other.rows {
            match self.rows.get_mut(key) {
                Some(held) => held.join(line),
                None => {
                    self.rows.insert(key.clone(), line.clone());
                }
            }
        }
        self
    }

    /// The table state: rows at an odd causal length with their winning values, each column no change reaches at its
    /// default, less the NULLs.
    pub fn state(&self, tables: &[Table]) -> State {
        self.rows
            .iter()
            .filter(|(_, line)| line.cl % 2 == 1)
            .map(|(key, line)| {
                let mut values = Table::named(tables, &key.0).fresh();
                values.extend(line.cells.iter().map(|(cid, c)| (cid.clone(), c.val.clone())));
                values.retain(|_, v| *v != Val::Null);
                (key.clone(), values)
            })
            .collect()
    }
}

/// The reference model: the state these admissible sets merge to in these
/// tables, in any order.
pub fn state<'a>(tables: &[Table], sets: impl IntoIterator<Item = &'a ChangeSet>) -> State {
    Join::of(sets).state(tables)
}

/// The state the admissible sets merge to under `rule`: the join of all (today's, N), of H's fixpoint, or of each
/// device's sets below its first gap (P).
pub fn under<'a>(rule: Rule, tables: &[Table], sets: impl IntoIterator<Item = &'a ChangeSet>) -> State {
    let sets: Vec<&ChangeSet> = sets.into_iter().collect();
    match rule {
        Rule::Today | Rule::NewLifeEmpty => state(tables, sets),
        Rule::WaitForLife => state(tables, given_life(&sets)),
        Rule::Contiguous => state(tables, contiguous(&sets)),
    }
}

/// H's fixpoint: a set is admitted once each column change past length 1 meets its row's row-level change at that
/// length or longer. Order-independent.
fn given_life<'a>(sets: &[&'a ChangeSet]) -> Vec<&'a ChangeSet> {
    let mut lives: BTreeMap<RowKey, i64> = BTreeMap::new();
    let (mut admitted, mut rest) = (Vec::new(), sets.to_vec());
    loop {
        let (now, later): (Vec<&ChangeSet>, Vec<&ChangeSet>) = rest.into_iter().partition(|s| has_life(s, &lives));
        if now.is_empty() {
            return admitted;
        }
        for c in now.iter().flat_map(|s| s.changes()).filter(|c| c.cid == SENTINEL) {
            let longest = lives.entry((c.table.clone(), c.pk.clone())).or_default();
            *longest = (*longest).max(c.cl);
        }
        admitted.extend(now);
        rest = later;
    }
}

/// Whether each of the set's column changes past length 1 has its row's
/// life, given the longest row-level change of each row admitted.
fn has_life(set: &ChangeSet, lives: &BTreeMap<RowKey, i64>) -> bool {
    let own = |c: &Change| {
        set.changes()
            .iter()
            .any(|o| o.cid == SENTINEL && o.table == c.table && o.pk == c.pk && o.cl >= c.cl)
    };
    set.changes().iter().all(|c| {
        let admitted = lives.get(&(c.table.clone(), c.pk.clone())).copied().unwrap_or(0);
        c.cid == SENTINEL || c.cl <= 1 || admitted >= c.cl || own(c)
    })
}

/// P's sets: each device's sets whose every earlier set is admissible too. A device numbers its sets 1, 2, 3 with no
/// gap (`ModelCopy::write`).
fn contiguous<'a>(sets: &[&'a ChangeSet]) -> Vec<&'a ChangeSet> {
    let have: BTreeSet<SetId> = sets.iter().map(|s| s.id()).collect();
    let whole = |s: &ChangeSet| (1..s.id().1).all(|v| have.contains(&(s.id().0, v)));
    sets.iter().copied().filter(|s| whole(s)).collect()
}
