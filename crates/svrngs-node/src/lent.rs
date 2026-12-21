// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's answers by hash under `lend/<lender>/<since>/<label>/<hash>` tags, which no group arm reads (§13.4 b;
//! B22).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Range;
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use iroh_blobs::api::tags::TagInfo;
use iroh_blobs::protocol::{ChunkRanges, ChunkRangesExt, GetRequest};
use iroh_blobs::Hash;
use n0_future::{Stream, StreamExt as _};
use rand::Rng as _;
use svrngs_core::pass::Label;

use super::Folders;
use crate::door::named::{Key, BLOB_HEADER};
use crate::iroh::{Contact, BLOBS_RECEIVE_WINDOW};
use crate::lend::LendName;
use crate::register::Member;

/// How long a lend's answer is held after it was last asked of its door: "a reasonable grace period, like 12-24 hours"
/// (§13.4 b).
pub(crate) const HOLD: Duration = Duration::from_secs(24 * 60 * 60);

/// How long a list read stays good, the record's own round (`ring_sync.rs:31`); asked again a little sooner, so no
/// held part goes unserved between reads.
const LISTED_FOR: Duration = Duration::from_secs(60);
const LIST_EVERY: Duration = Duration::from_secs(50);

/// How long a path may take to go direct before it is dialled afresh, and the longest a holder then rests (§13.4 f).
const DIRECT_WITHIN: Duration = Duration::from_secs(5);
const REST_MOST: Duration = Duration::from_secs(300);

/// Every lend's tag begins so, and the first tag name past them; a group's, `ours/`, never does.
pub(super) const LEND: &str = "lend/";
pub(super) const LEND_END: &str = "lend0";

/// The tag that holds `hash` here for `lender`'s lend `lend` since `since`: the placement's lasting record.
fn tag(lender: &[u8; 32], (lend, since): (&Label, Option<i64>), hash: Hash) -> String {
    let since = since.map_or("-".into(), |s| s.to_string());
    format!("{LEND}{}/{since}/{lend}/{hash}", hex::encode(lender))
}

/// A person's own answer the door read whole: its hash, size and head, the conditional its next ask carries, its
/// tag, and when last told.
struct Read {
    found: Found,
    validator: (HeaderName, HeaderValue),
    tag: String,
    told: Instant,
}

/// What a door tells of an answer it read: its hash, size and head.
pub(crate) type Found = (Hash, u64, HeaderMap);

/// The door's reads, lends read now, hashes let go (B22), tellings by key and group, the last list
/// ask.
#[derive(Default)]
pub(crate) struct Answers {
    read: Vec<(Key, Read)>,
    reading: BTreeSet<LendName>,
    pub(super) let_go: BTreeSet<Hash>,
    told: BTreeMap<Hash, BTreeMap<String, (String, Instant)>>,
    listed_at: Option<Instant>,
}

/// A placement's lend in its lender's list as last read (g 4): it serves while listed within [`LISTED_FOR`] of the ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OnList {
    Listed {
        groups: Vec<String>,
        since: Option<i64>,
        asked_at: Instant,
    },
    /// Left out of a well-formed list: the placement ends.
    Unlisted,
    /// No list came: serving stops, the bytes stay to the day's lapse.
    NoAnswer,
}

/// That this computer holds a lend's answer, as `lender`'s door, the key dialled, told it; one lender per hash; no
/// group (B19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LendPlacement {
    pub(crate) hash: Hash,
    pub(crate) lender: [u8; 32],
    pub(crate) lend: Label,
    pub(crate) since: Option<i64>,
    pub(crate) until: Instant,
}

impl LendPlacement {
    /// `hash` placed here a day for `lender`'s `lend` since `since`.
    fn new(hash: Hash, lender: [u8; 32], (lend, since): (Label, Option<i64>)) -> Self {
        let until = now() + HOLD;
        Self {
            hash,
            lender,
            lend,
            since,
            until,
        }
    }

    /// Its lasting tag.
    fn tag(&self) -> String {
        tag(&self.lender, (&self.lend, self.since), self.hash)
    }
}

/// A lending: the lend by name, and since when it is lent so.
pub(crate) type Lending = (LendName, Option<i64>);

/// A lend as its lender's list names it: its label, since when, and the groups both stand in.
pub(crate) type ListedLend = (Label, Option<i64>, Vec<String>);

/// This computer's placements, by hash.
pub(crate) type Placements = BTreeMap<Hash, LendPlacement>;

/// The door's clock, the runtime's, so a test's paused clock holds these times too.
fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

/// Whether `ranges` ask at most one part, the last chunk besides (B16).
fn one_part(ranges: &ChunkRanges) -> bool {
    let b = ranges.boundaries();
    let closed: u64 = b.chunks_exact(2).map(|p| p[1].0 - p[0].0).sum();
    let open_at = (b.len() % 2 == 1).then(|| b[b.len() - 1].0);
    closed <= u64::from(BLOBS_RECEIVE_WINDOW) / 1024 && open_at.is_none_or(|c| c == u64::MAX)
}

/// The wait before a holder whose path never went direct is dialled afresh: 5 s, doubling to 300 s (§13.4 f).
pub(crate) fn rested(last: Option<Duration>) -> Duration {
    last.map_or(DIRECT_WITHIN, |w| (w * 2).min(REST_MOST))
}

/// The bytes `range` asks of `size`, end exclusive, and whether it named one; `None` unsatisfiable; several, the whole.
pub(crate) fn ranged(range: Option<&HeaderValue>, size: u64) -> Option<(u64, u64, bool)> {
    let asked = range.and_then(|r| r.to_str().ok()?.strip_prefix("bytes="));
    let one = asked.filter(|r| !r.contains(','));
    let Some((from, to)) = one.and_then(|r| r.split_once('-')) else {
        return Some((0, size, false));
    };
    let num = |s: &str| s.trim().parse::<u64>().ok();
    let (start, end) = match (num(from), num(to)) {
        (Some(f), t) => (f, t.map_or(size, |t| t.saturating_add(1).min(size))),
        (None, Some(n)) => (size.saturating_sub(n), size),
        (None, None) => return Some((0, size, false)),
    };
    (start < end).then_some((start, end, true))
}

impl Folders {
    /// This person's own earlier read for the same request, and the conditional on its validator.
    pub(crate) fn read_before(&self, key: &Key) -> Option<(Found, (HeaderName, HeaderValue))> {
        let answers = self.answers.borrow();
        let found = answers.read.iter().find(|(k, _)| k == key);
        found.map(|(_, r)| (r.found.clone(), r.validator.clone()))
    }

    /// Whether the door reads an answer of `lend` into the store now: one read in flight a lend (finding 8).
    pub(crate) fn lent_reads(&self, lend: &LendName) -> bool {
        (self.answers).send_if_modified(|a| a.reading.insert(lend.clone()))
    }

    /// `lend`'s read ended.
    pub(crate) fn lent_unread(&self, lend: &LendName) {
        self.answers.send_modify(|a| _ = a.reading.remove(lend));
    }

    /// `body` into the store, hashed as it streams, and kept for `key` under its lend's tag if it is `size` long.
    pub(crate) async fn keep_read(
        &self,
        key: Key,
        (size, validator, head, label): (u64, (HeaderName, HeaderValue), HeaderMap, Label),
        body: impl Stream<Item = io::Result<Bytes>> + Send + Sync + 'static,
    ) {
        // Its temp tag holds it from the sweep until its lend's tag does.
        let added = self.store.add_stream(body).await.temp_tag().await.ok();
        let hash = added.as_ref().map(|t| t.hash());
        let held = match hash {
            Some(hash) => self.size_of(hash).await,
            None => None,
        };
        let hash = hash.filter(|_| held == Some(size));
        tracing::info!(target: "door", lend = %key.lend, ?hash, size, ?held, "door: a person's own answer read into the store, kept by its hash if it was the length it said");
        let me = self.host.transport.id();
        let tagged = hash.map(|h| (tag(me.as_bytes(), (&label, key.since), h), h));
        self.answers.send_modify(|a| {
            a.reading.remove(&key.lend);
            let Some((tag, hash)) = tagged.clone() else {
                return;
            };
            a.read.retain(|(k, _)| k != &key);
            a.let_go.remove(&hash);
            let (found, told) = ((hash, size, head), now());
            a.read.push((
                key,
                Read {
                    found,
                    validator,
                    tag,
                    told,
                },
            ));
        });
        // Set after the read is kept, so a sweep that lists it keeps it ([`Self::ended`]).
        if let Some((tagged, hash)) = tagged {
            self.store.tags().set(tagged, hash).await.ok();
        }
    }

    /// Every tag under `prefix`; none when they can't be listed.
    async fn tagged(&self, prefix: &str) -> Vec<TagInfo> {
        let Ok(tags) = self.store.tags().list_prefix(prefix).await else {
            return Vec::new();
        };
        tags.filter_map(Result::ok).collect().await
    }

    /// The size `hash`'s last chunk proves in the store; `None` unproved.
    async fn size_of(&self, hash: Hash) -> Option<u64> {
        self.store.observe(hash).await.ok()?.validated_size()
    }

    /// `hash` told `actor`'s computer through `group`: the others told it through that group, computers all, its
    /// seeders (B18, B14).
    pub(crate) fn seeders(&self, hash: Hash, (actor, group): (&str, &str)) -> Vec<String> {
        let told = (actor.to_string(), (group.to_string(), now()));
        self.answers
            .send_modify(|a| _ = a.told.entry(hash).or_default().insert(told.0, told.1));
        let standing = self.host.rail.standing(group).ok();
        let member = |k: &str| standing.as_ref()?.member(k).map(|m| m.device);
        let carries = |k: &str, g: &str| {
            k != actor && g == group && member(k) == Some(svrngs_core::Device::Computer)
        };
        let answers = self.answers.borrow();
        let told = answers.told.get(&hash).into_iter().flatten();
        told.filter(|(k, (g, _))| carries(k, g))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// `key`'s read told again now, so kept a [`HOLD`] more.
    pub(crate) fn told_again(&self, key: &Key) {
        let now = now();
        self.answers.send_modify(|a| {
            for (_, r) in a.read.iter_mut().filter(|(k, _)| k == key) {
                r.told = now;
            }
        });
    }

    /// The record check (g): placed, listed within 60 s, and `dialer` a computer standing unremoved in a listed group
    /// here.
    pub(super) fn record_check(
        &self,
        hash: Hash,
        dialer: Option<&str>,
        ranges: Option<&ChunkRanges>,
    ) -> bool {
        let on_list = self.host.on_list.borrow().get(&hash).cloned();
        let placed = self.host.placements.borrow().get(&hash).map(|l| l.since);
        let Some((
            OnList::Listed {
                groups,
                since,
                asked_at,
            },
            Some(dialer),
        )) = on_list.zip(Some(dialer))
        else {
            return false;
        };
        let groups_here = self.host.rail.standings().unwrap_or_default();
        let computer = |m: &Member| m.device == svrngs_core::Device::Computer;
        let both = |m: &BTreeMap<String, Member>| {
            m.get(dialer).is_some_and(computer) && m.contains_key(&self.host.actor)
        };
        let stands = groups_here
            .iter()
            .any(|(g, m)| groups.contains(g) && both(m));
        let fresh = placed == Some(since) && now() < asked_at + LISTED_FOR;
        let removed = self.host.rail.removed_anywhere(dialer).is_some();
        let checked = fresh && stands && !removed && ranges.is_none_or(one_part);
        tracing::debug!(target: "folder", %hash, dialer, fresh, stands, removed, checked, "lent: the record check — placed, listed lately, the asker a computer standing unremoved in a group the lend is lent through");
        checked
    }

    /// The lend whose read `hash` is, for a get of one part of it (B16): the door then decides who gets it (B23).
    pub(super) fn lent_of(&self, hash: Hash, ranges: &ChunkRanges) -> Option<Lending> {
        let answers = self.answers.borrow();
        let read = answers.read.iter().find(|(_, r)| r.found.0 == hash);
        read.filter(|_| one_part(ranges))
            .map(|(k, _)| (k.lend.clone(), k.since))
    }

    /// Drops each read and placement that ended, then every lend tag none names, so the sweep takes its bytes.
    pub(super) async fn ended(&self, now: Instant) -> bool {
        // Each lender's list read on a timer while a placement is held, never on a get's path (g 4).
        let due = |a: &mut Answers| {
            let due = a.listed_at.is_none_or(|t| now >= t + LIST_EVERY);
            a.listed_at = if due { Some(now) } else { a.listed_at };
            due
        };
        if !self.host.placements.borrow().is_empty() && self.answers.send_if_modified(due) {
            let host = self.host.clone();
            tokio::spawn(async move {
                host.asked_lends(&host.rail.standings().unwrap_or_default(), None)
                    .await
            });
        }
        // Listed before what is kept is read, so a tag set since is never dropped.
        let tags = self.tagged(LEND).await;
        let lent = |k: &Key| crate::lend::read(&self.data_dir, &k.lend).ok().flatten();
        let lent = |k: &Key| lent(k).is_some_and(|l| l.terms.since == k.since);
        self.answers.send_modify(|a| {
            a.read.retain(|(k, r)| now < r.told + HOLD && lent(k));
            a.told
                .values_mut()
                .for_each(|t| t.retain(|_, (_, at)| now < *at + HOLD));
        });
        // The record read only with a placement to judge, so a sweep with none costs no admission (syp-4 canary).
        let placed = !self.host.placements.borrow().is_empty();
        let groups = placed
            .then(|| self.host.rail.standings())
            .flatten()
            .unwrap_or_default();
        let both = |l: &[u8; 32], m: &BTreeMap<String, _>| m.contains_key(&hex::encode(l));
        let both =
            |l: &[u8; 32], m: &BTreeMap<String, _>| both(l, m) && m.contains_key(&self.host.actor);
        let kept =
            |p: &LendPlacement| now < p.until && groups.iter().any(|(_, m)| both(&p.lender, m));
        (self.host.placements).send_modify(|p| p.retain(|_, l| kept(l)));
        let named = self.named();
        let named = |t: &&TagInfo| named.contains(&*String::from_utf8_lossy(&t.name.0));
        let gone: Vec<_> = tags.iter().filter(|t| !named(t)).collect();
        for gone in &gone {
            tracing::debug!(target: "folder", hash = %gone.hash, "lent: a lend's answer let go — unasked a day, its lend gone or lent anew, or its lender beside this computer nowhere");
            self.store.tags().delete(&gone.name).await.ok();
        }
        self.answers
            .send_modify(|a| a.let_go.extend(gone.iter().map(|t| t.hash)));
        !gone.is_empty()
    }

    /// The tag of every read of this computer's door and every placement here: what the store keeps of lends.
    fn named(&self) -> BTreeSet<String> {
        let (answers, placed) = (self.answers.borrow(), self.host.placements.borrow());
        let read = answers.read.iter().map(|(_, r)| r.tag.clone());
        read.chain(placed.values().map(LendPlacement::tag))
            .collect()
    }

    /// Each reader's placement again from its lasting tag, at start, held a day more.
    pub(super) async fn placed_again(&self) {
        let me = hex::encode(self.host.transport.id().as_bytes());
        for t in self.tagged(LEND).await {
            let name = String::from_utf8_lossy(&t.name.0).into_owned();
            let at: Vec<&str> = name.split('/').collect();
            let lender = at.get(1).and_then(|l| hex::decode(l).ok()?.try_into().ok());
            let lend = at.get(3).and_then(|l| Label::parse(l));
            let (Some(lender), Some(lend), false) = (lender, lend, at[1] == me) else {
                continue;
            };
            let placed = LendPlacement::new(t.hash, lender, (lend, at[2].parse().ok()));
            (self.host.placements).send_modify(|p| _ = p.insert(t.hash, placed));
        }
    }

    /// Whether this computer asks `contact` for a hash now: not resting, and its path direct within 5 s, else it rests
    /// (B4).
    pub(crate) async fn takes_hash(&self, contact: &Contact) -> bool {
        let key = hex::encode(contact.key.as_bytes());
        let rest = self.resting.borrow().get(&key).copied();
        if let Some((until, _)) = rest.filter(|(until, _)| now() < *until) {
            tracing::debug!(target: "folder", lender = key, ?until, "lent: no hash asked — its path was not direct, so it rests");
            return false;
        }
        let direct = self.host.transport.direct(contact, DIRECT_WITHIN).await;
        let jitter = rand::rng().random_range(0.5..1.5);
        self.resting.send_modify(|r| {
            let wait = rested(r.get(&key).map(|(_, w)| *w));
            match direct {
                true => _ = r.remove(&key),
                false => _ = r.insert(key.clone(), (now() + wait.mul_f64(jitter), wait)),
            }
        });
        tracing::debug!(target: "folder", lender = key, direct, "lent: a hash asked only over a direct path; one not direct within 5 s rests");
        direct
    }

    /// The player's ask from the store, last chunk first; placed unless a group or lend holds it (B19).
    pub(crate) async fn played(
        &self,
        (contact, lend, since, seeders): (&Contact, &Label, Option<i64>, Vec<String>),
        (hash, size): (Hash, u64),
        (range, mut head): (Option<&HeaderValue>, HeaderMap),
    ) -> Option<Response> {
        let lender = *contact.key.as_bytes();
        let placed = LendPlacement::new(hash, lender, (lend.clone(), since));
        let (tagged, until) = (placed.tag(), placed.until);
        let theirs = |p: &LendPlacement| (p.lender, &p.lend, p.since) != (lender, lend, since);
        let other = (self.host.placements.borrow().get(&hash)).is_some_and(theirs);
        let placing = !other && !self.host.placements.borrow().contains_key(&hash);
        let ours = placing && self.tagged("ours/").await.iter().any(|t| t.hash == hash);
        tracing::debug!(target: "folder", %hash, %lend, other, ours, "lent: placed as its lender's door told it, unless another lend holds the hash here, or a group's sync, which it plays and never serves");
        if other {
            return None;
        }
        if !ours {
            let entry = |p: &mut Placements| p.entry(hash).or_insert(placed).until = until;
            self.host.placements.send_modify(entry);
            self.answers.send_if_modified(|a| a.let_go.remove(&hash));
            self.store.tags().set(tagged, hash).await.ok();
            // Fetched to the end, whatever the player does (B21), from its source and its group's seeders (B18).
            if let Some(claim) = self.claim(&(None, hash)) {
                let (folders, holders) =
                    (self.clone(), [vec![hex::encode(lender)], seeders].concat());
                tokio::spawn(async move {
                    let held = folders.download(claim, &holders).await;
                    tracing::debug!(target: "folder", %hash, ?holders, whole = held.is_ok(), "lent: fetched to the end, or its holders gave out");
                });
            }
        }
        if size > 0 {
            self.part(contact, hash, size - 1..size).await?;
        }
        if self.size_of(hash).await != Some(size) {
            tracing::info!(target: "folder", %hash, %lend, "lent: refused — its last chunk proves another size than its door told");
            return None;
        }
        let Some((start, end, partial)) = ranged(range, size) else {
            let all = [(header::CONTENT_RANGE, format!("bytes */{size}"))];
            return Some((StatusCode::RANGE_NOT_SATISFIABLE, all).into_response());
        };
        let at = HeaderValue::from_str(&format!("bytes {start}-{}/{size}", end - 1));
        head.remove(BLOB_HEADER);
        head.insert(header::CONTENT_LENGTH, HeaderValue::from(end - start));
        let at = at.expect("digits are a header");
        head.extend(partial.then_some((header::CONTENT_RANGE, at)));
        let status = match partial {
            true => StatusCode::PARTIAL_CONTENT,
            false => StatusCode::OK,
        };
        let body = Body::from_stream(self.clone().parts((contact.clone(), hash), start..end));
        tracing::debug!(target: "folder", %hash, start, end, "lent: the player's range answered from the store, each part fetched from its source first");
        Some((status, head, body).into_response())
    }

    /// `hash`'s bytes `at`, part by part, each fetched from its source over a direct path first where not held.
    fn parts(self, of: (Contact, Hash), at: Range<u64>) -> impl Stream<Item = io::Result<Bytes>> {
        let (part, (from, hash)) = (u64::from(BLOBS_RECEIVE_WINDOW), of);
        n0_future::stream::unfold(at.start, move |start| {
            let (folders, from) = (self.clone(), from.clone());
            async move {
                let end = ((start / part + 1) * part).min(at.end);
                let read = (start < at.end).then(|| folders.part(&from, hash, start..end));
                let read = read?.await.ok_or_else(|| io::Error::other("a part"));
                Some((read, end))
            }
        })
    }

    /// One part's bytes, fetched over a direct path if not held (B4); turned away by a busy holder, asked again once
    /// rested (B5); refused, it ends (B23).
    async fn part(&self, contact: &Contact, hash: Hash, at: Range<u64>) -> Option<Bytes> {
        loop {
            let held = self.store.observe(hash).await.ok()?;
            let want = &ChunkRanges::bytes(at.clone()) - &held.ranges;
            if want.is_empty() {
                break;
            }
            let direct = self.host.transport.direct(contact, Duration::ZERO).await;
            let key = hex::encode(contact.key.as_bytes());
            let got = match direct {
                true => Some(self.fetch(&key, GetRequest::blob_ranges(hash, want)).await),
                false => None,
            };
            let away = matches!(got, Some(Err(super::Nothing::TurnedAway)));
            tracing::debug!(target: "folder", %hash, lender = key, direct, got = matches!(got, Some(Ok(_))), away, "lent: a part not held, asked of its source over a direct path only; turned away, asked again once rested");
            match got {
                Some(Ok(_)) => break,
                // Its own fetch to the end can hold both gets a holder serves at once; a turn-away is no refusal (B23).
                _ if away => tokio::time::sleep(super::swarm::REST).await,
                _ => return None,
            }
        }
        let read = self.store.export_ranges(hash, at).concatenate().await;
        read.ok().map(Bytes::from)
    }
}

impl crate::node::Host {
    /// What `lender` answered, asked at `asked_at`: each of its placements listed, ended when left out (B1, B3), or kept
    /// as it was when no list came (g 4).
    pub(crate) fn listed(&self, lender: &str, lends: Option<&[ListedLend]>, asked_at: Instant) {
        let on_list = |l: &LendPlacement| match lends {
            None => OnList::NoAnswer,
            Some(lends) => lends
                .iter()
                .find(|(lend, since, _)| (lend, *since) == (&l.lend, l.since))
                .map_or(OnList::Unlisted, |(_, since, groups)| OnList::Listed {
                    groups: groups.clone(),
                    since: *since,
                    asked_at,
                }),
        };
        let theirs: Vec<_> = self
            .placements
            .borrow()
            .values()
            .filter(|l| hex::encode(l.lender) == lender)
            .map(|l| (l.hash, on_list(l)))
            .collect();
        tracing::debug!(target: "folder", lender, ?theirs, "lent: each placement as its lender's list was last read");
        self.placements
            .send_modify(|p| p.retain(|h, _| !theirs.contains(&(*h, OnList::Unlisted))));
        self.on_list.send_modify(|m| {
            for (hash, on_list) in theirs {
                // No answer keeps the last on_list, which lapses 60 s from its ask, so the bytes wait out the day.
                if on_list != OnList::NoAnswer || !m.contains_key(&hash) {
                    m.insert(hash, on_list);
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "lent_tests.rs"]
mod tests;
