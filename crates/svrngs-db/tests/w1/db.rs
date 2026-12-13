//! `DbCopy`, svrngs-db's own copy behind `Replica`, held at every call to the simulator's `Variant::Vouched`
//! bookkeeping (`sync.rs` `Book`), phones too.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use svrngs_core::pass::{Label, Pass};
use svrngs_db::{Ask, Asked, Db, SigningKey, States, Took};

use crate::change::{Change, ChangeSet, SetId, Site, State, Val};
use crate::live::{named, sited};
use crate::replica::{Op, Replica};
use crate::rule::Rule;
use crate::sim::{self, PHONE, Shape, Verdict};
use crate::sim::{SCHEMA, TABLES};
use crate::sync::{Book, Call, Carry, Ingested, Variant};
use crate::syncs;

// What each device holds, counted from the file as `Db::held` counted it
// before its totals: the reference they are held to.
#[path = "../common/held.rs"]
mod held;

// A phone's signer, the page's file compiled here as tests/phones.rs
// compiles it, formatted by its own crate's rustfmt.toml.
#[path = "../../../../web/src/set.rs"]
#[allow(dead_code)]
#[rustfmt::skip]
mod signer;

const GROUP: &str = "g";
const APP: &str = "board";

/// The lapse of every phone's open's pass, and the stamp an honest phone
/// signs its sets at, within it (tests/phones.rs, `pass_until`, `asked`).
const UNTIL: i64 = 2_000_000_000;
const STAMP: i64 = 1_000;

/// Phone `p`'s key, its number's in every byte as a computer's is
/// (`DbCopy::new`), and its open's approver's, a key of its own.
fn phone_keys(p: u8) -> (SigningKey, SigningKey) {
    let n = PHONE + 1 + p;
    (SigningKey::from_bytes(&[n; 32]), SigningKey::from_bytes(&[n + 100; 32]))
}

/// The site of the database `set` was written in, derived as every copy
/// derives it (`svrngs_core::set::site`).
fn real_site(set: &svrngs_db::Set) -> [u8; 16] {
    svrngs_core::set::site(GROUP, APP, set.head.device.as_str(), &set.head.nonce)
}

/// What a phone's approver signs for `head` at stamp `ts` (`Phoned::signer`'s frame), so a test can sign a refused
/// stamp; held to the signer's own.
fn phoned_message(head: &svrngs_db::Head, ts: i64) -> Vec<u8> {
    let at = svrngs_core::set::At {
        group: GROUP,
        app: APP,
        device: head.device.as_str(),
        nonce: &head.nonce,
        seq: head.seq.get(),
        schema: &head.schema,
    };
    let mut message = b"svrngs/db-phone-set/v1\0".to_vec();
    message.extend(at.message(&head.changes));
    message.extend(ts.to_be_bytes());
    message
}

/// Each table's key columns, in key order, as `SCHEMA` declares them.
const KEYS: &[(&str, &[&str])] = &[
    ("magnets", &["id"]),
    ("votes", &["person_key", "item"]),
    ("tiles", &["id"]),
];

/// What a run's copies share: its seed, each device's key and site, each phone signer's store, each database's real
/// site, and every set sealed.
#[derive(Default)]
pub struct Run {
    seed: u64,
    devices: BTreeMap<String, Site>,
    signers: BTreeMap<u8, Signer>,
    sites: BTreeMap<[u8; 16], Site>,
    sets: BTreeMap<SetId, svrngs_db::Set>,
}

/// A phone signer's store, one record as web/sign.js keeps it so a clear takes all: its index in the run, and the last
/// seq it signed at each home.
#[derive(Default)]
struct Signer {
    store: u8,
    counts: BTreeMap<Site, u64>,
}

impl Signer {
    /// Its store's id in the run `seed`, for phone `p`.
    fn id(&self, seed: u64, p: u8) -> [u8; 16] {
        let mut id = [0; 16];
        id[..8].copy_from_slice(&seed.to_be_bytes());
        (id[8], id[9]) = (p, self.store);
        id
    }
}

/// svrngs-db's database, as one computer keeps it.
pub struct DbCopy {
    site: Site,
    db: Arc<Db>,
    /// A second connection to the same file, which reads its clocks and rows.
    side: Option<Connection>,
    run: Rc<RefCell<Run>>,
    _dir: tempfile::TempDir,
}

/// Copies for one run, each of its own computer, sharing what the run sealed:
/// a hand case's, seed 0's.
pub fn maker() -> impl Fn(Site) -> DbCopy {
    phoned(0, 0)
}

/// [`maker`] for run `seed`, nonces pinned from it, the record binding `phones` phones, each its own person, from the
/// start.
pub fn phoned(seed: u64, phones: u8) -> impl Fn(Site) -> DbCopy {
    let mut run = Run { seed, ..Run::default() };
    for p in 0..phones {
        let device = svrngs_core::actor_of(&phone_keys(p).0);
        run.devices.insert(device, Site::of(PHONE + 1 + p));
    }
    let run = Rc::new(RefCell::new(run));
    move |site| DbCopy::new(site, (seed, &run))
}

/// A change row as svrngs-db writes one into a set, for a test to read.
#[derive(Serialize, Deserialize)]
struct Row {
    table: String,
    pk: Vec<u8>,
    cid: String,
    val: Kept,
    col_version: i64,
    cl: i64,
    seq: i64,
}

#[derive(Serialize, Deserialize)]
enum Kept {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

thread_local! {
    static RUN: RefCell<String> = const { RefCell::new(String::new()) };
    static PARTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What `f` returns, run as `run`, and each copy's first disagreement with
/// the reference's bookkeeping in it.
pub fn watched<T>(run: String, f: impl FnOnce() -> T) -> (T, Vec<String>) {
    RUN.set(run);
    PARTED.take();
    let out = f();
    (out, PARTED.take())
}

fn json(v: &Val) -> Json {
    match v {
        Val::Null => Json::Null,
        Val::Integer(i) => json!(i),
        Val::Real(r) => json!(r),
        Val::Text(t) => json!(t),
        Val::Blob(b) => json!({ "base64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b) }),
    }
}

fn val(v: ValueRef) -> Val {
    match v {
        ValueRef::Null => Val::Null,
        ValueRef::Integer(i) => Val::Integer(i),
        ValueRef::Real(r) => Val::Real(r),
        ValueRef::Text(t) => Val::Text(String::from_utf8(t.to_vec()).expect("text is UTF-8")),
        ValueRef::Blob(b) => Val::Blob(b.to_vec()),
    }
}

/// `key`'s columns named, for the write form.
fn keyed(table: &str, key: &[Val]) -> serde_json::Map<String, Json> {
    let names = KEYS.iter().find(|(t, _)| *t == table).expect("a table of SCHEMA").1;
    names.iter().zip(key).map(|(n, v)| (n.to_string(), json(v))).collect()
}

/// `ops` in svrngs's write form (APP_STATE §4, "The write form").
fn form(ops: &[Op]) -> Json {
    let named = |cols: &[(&str, Val)]| {
        cols.iter()
            .map(|(c, v)| (c.to_string(), json(v)))
            .collect::<serde_json::Map<_, _>>()
    };
    let each = ops.iter().map(|op| match op {
        Op::Insert {
            table,
            key,
            row,
            on_conflict,
        } => {
            assert!(
                row.iter().all(|(c, _)| on_conflict.contains(c)),
                "the write form sets every column it names"
            );
            let mut all = keyed(table, key);
            all.extend(named(row));
            json!({ "insert": table, "row": all })
        }
        Op::Update { table, key, set } => json!({ "update": table, "key": keyed(table, key), "set": named(set) }),
        Op::Delete { table, key } => json!({ "delete": table, "key": keyed(table, key) }),
    });
    Json::Array(each.collect())
}

impl DbCopy {
    /// The copy at `site` in the run `seed` of `run`.
    pub fn new(site: Site, (seed, run): (u64, &Rc<RefCell<Run>>)) -> DbCopy {
        let dir = tempfile::tempdir().expect("a directory for the copy");
        let key = SigningKey::from_bytes(&[site.0[0]; 32]);
        let device = svrngs_core::actor_of(&key);
        // Copy 1 carries the board, so its copy is the root every other is
        // synced from (APP_STATE §7, invariant 8).
        let states = States::new(dir.path(), key);
        let db = if site == Site::of(1) {
            states.carry(GROUP, APP, SCHEMA)
        } else {
            states.open(GROUP, APP, Some(SCHEMA))
        };
        drop(db.expect("the database opens"));
        states.close(GROUP);
        // Nonce pinned from seed and copy, then reopened: a drawn nonce would reorder sets and cr-sqlite's site
        // tie-breaks, varying runs (phones-simplify §5).
        let path = dir.path().join(format!("state/{GROUP}/{APP}.db"));
        let mut nonce = [0; 16];
        nonce[0] = site.0[0];
        nonce[1..9].copy_from_slice(&seed.to_be_bytes());
        let real = svrngs_core::set::site(GROUP, APP, &device, &nonce);
        let pin = Connection::open(&path).expect("a connection to pin it");
        pin.execute("UPDATE svrngs_db SET nonce = ?1", [nonce])
            .expect("its nonce pinned");
        let sited = "UPDATE crsql_site_id SET site_id = ?1 WHERE ordinal = 0";
        pin.execute(sited, [real]).expect("its site pinned");
        svrngs_db::close(pin).expect("the pin's connection closes");
        let db = states.open(GROUP, APP, None).expect("the database opens pinned");
        let side = Connection::open(&path).expect("a second connection");
        let mut shared = run.borrow_mut();
        shared.devices.insert(device, site);
        shared.sites.insert(real, site);
        drop(shared);
        DbCopy {
            site,
            db,
            side: Some(side),
            run: run.clone(),
            _dir: dir,
        }
    }

    /// The record as the run binds it: each device to the person whose
    /// rows it writes (`sync.rs`, `person`), none cut.
    fn binds(&self) -> svrngs_db::Binds {
        let run = self.run.borrow();
        let each = run
            .devices
            .iter()
            .map(|(k, s)| (k.clone(), crate::sync::person(*s), false));
        svrngs_db::Binds::new(each, 4 << 20)
    }

    fn side(&self) -> &Connection {
        self.side.as_ref().expect("open until the copy drops")
    }

    /// A real set as the simulator names it: its rows at its database's
    /// site, a computer's or a phone's at its home, and its seq; and it
    /// noted, as the run's.
    fn change_set(&self, set: &svrngs_db::Set) -> ChangeSet {
        let site = self.run.borrow().sites[&real_site(set)];
        let rows: Vec<Row> = postcard::from_bytes(&set.changes).expect("a set's rows");
        let each = rows.into_iter().map(|r| Change {
            table: r.table,
            pk: r.pk,
            cid: r.cid,
            val: match r.val {
                Kept::Null => Val::Null,
                Kept::Integer(i) => Val::Integer(i),
                Kept::Real(f) => Val::Real(f),
                Kept::Text(t) => Val::Text(t),
                Kept::Blob(b) => Val::Blob(b),
            },
            col_version: r.col_version,
            db_version: set.head.seq.get() as i64,
            site,
            cl: r.cl,
            seq: r.seq,
        });
        let cs = ChangeSet::new(each.collect()).expect("a set has rows");
        self.run.borrow_mut().sets.insert(cs.id(), set.clone());
        cs
    }

    /// Every set this copy keeps, as svrngs-db keeps them.
    fn sets(&self) -> Vec<svrngs_db::Set> {
        self.db.missing(&Ask::default(), usize::MAX).expect("its sets").sets
    }

    /// Whether svrngs-db says this copy has synced in full once
    /// (`Db::syncing`).
    pub fn synced(&self) -> bool {
        !self.db.syncing()
    }

    /// The real ask in the simulator's names: its marks, and its haves.
    pub fn book(&self) -> (BTreeMap<Site, i64>, BTreeSet<SetId>) {
        let ask = self.db.ask().expect("its ask");
        let run = self.run.borrow();
        let marks = ask.marks.iter().map(|(s, m)| (run.sites[s], m.get() as i64)).collect();
        let haves = ask.haves.iter().map(|(s, q)| (run.sites[s], q.get() as i64)).collect();
        (marks, haves)
    }

    /// The sets this copy keeps whole, as svrngs-db's own table holds them:
    /// `kept` 0, `Kept::Taken` (sync.rs).
    fn whole(&self) -> BTreeSet<SetId> {
        let mut stmt = (self
            .side()
            .prepare_cached("SELECT site, seq FROM svrngs_sets WHERE kept = 0"))
        .unwrap();
        let rows = stmt.query_map([], |r| Ok((r.get::<_, [u8; 16]>(0)?, r.get::<_, i64>(1)?)));
        let run = self.run.borrow();
        rows.unwrap()
            .map(|r| r.unwrap())
            .map(|(s, q)| (run.sites[&s], q))
            .collect()
    }

    /// **Prune's result is the full prune's** (prune-cost-2026-11-23/): the visiting prune keeps what one reading every
    /// kept set would, leaving none to drop.
    fn pruned_whole(&self, before: BTreeSet<SetId>, new: BTreeSet<SetId>, what: &str) {
        let stands = TABLES.iter().map(|t| {
            format!(
                "SELECT 1 FROM \"{}__crsql_clock\" c WHERE c.site_id = o.ordinal AND c.db_version = s.seq",
                t.name
            )
        });
        let full = format!(
            "SELECT s.site, s.seq FROM svrngs_sets s LEFT JOIN crsql_site_id o ON o.site_id = s.site \
            WHERE s.kept = 0 AND NOT EXISTS ({})",
            stands.collect::<Vec<_>>().join(" UNION ALL ")
        );
        let mut stmt = self.side().prepare_cached(&full).unwrap();
        let left = stmt.query_map([], |r| Ok((r.get::<_, [u8; 16]>(0)?, r.get::<_, i64>(1)?)));
        let left: BTreeSet<SetId> = {
            let run = self.run.borrow();
            left.unwrap()
                .map(|r| r.unwrap())
                .map(|(s, q)| (run.sites[&s], q))
                .collect()
        };
        let standing = self.standing();
        let want: BTreeSet<SetId> = before.union(&new).filter(|id| standing.contains(id)).copied().collect();
        let kept = self.whole();
        if kept != want || !left.is_empty() {
            self.parted(format!(
                "{what}: svrngs-db keeps {:?} whole, the full prune {:?}, and would drop {:?} more",
                names(&kept),
                names(&want),
                names(&left)
            ));
        }
        // **What each device holds is the count over the file** (prune-cost-2026-11-23/): SQLite's totals equal the old
        // `Db::held` count after each step.
        let (totals, counted) = (held::totals(&self.db), held::counted(self.side()));
        if totals != counted {
            self.parted(format!(
                "{what}: svrngs-db's totals {totals:?}, the count over its file {counted:?}"
            ));
        }
    }

    /// The first disagreement with the reference, said once a run.
    fn parted(&self, what: String) {
        let run = RUN.with_borrow(String::clone);
        PARTED.with_borrow_mut(|p| {
            if p.is_empty() {
                p.push(format!("{run}, copy {}: {what}", self.site.0[0]));
            }
        });
    }
}

impl Drop for DbCopy {
    fn drop(&mut self) {
        let side = self.side.take().expect("open until the copy drops");
        if let Err(e) = svrngs_db::close(side)
            && !std::thread::panicking()
        {
            panic!("the copy's second connection closes: {e}");
        }
    }
}

fn ids(sets: &[ChangeSet]) -> Vec<SetId> {
    sets.iter().map(ChangeSet::id).collect()
}

fn names(ids: &BTreeSet<SetId>) -> Vec<String> {
    ids.iter().map(|id| named(*id)).collect()
}

/// Marks, each as its site's name and its mark, `101@1.0 at 2`.
fn marked(marks: &BTreeMap<Site, i64>) -> Vec<String> {
    marks.iter().map(|(s, m)| format!("{} at {m}", sited(*s))).collect()
}

impl Replica for DbCopy {
    fn site(&self) -> Site {
        self.site
    }

    fn write(&mut self, ops: &[Op]) -> Option<ChangeSet> {
        let last = "SELECT coalesce(max(rowid), 0) FROM svrngs_sets";
        let before: i64 = self.side().query_row(last, [], |r| r.get(0)).unwrap();
        let (binds, whole) = (self.binds(), self.whole());
        self.db
            .write(&form(ops), &binds)
            .unwrap_or_else(|r| panic!("the write {ops:?} is refused: {r}"));
        let sealed = "SELECT bytes FROM svrngs_sets WHERE rowid > ?1";
        let sealed: Option<Vec<u8>> = self.side().query_row(sealed, [before], |r| r.get(0)).ok();
        let sealed = sealed.map(|b| self.change_set(&postcard::from_bytes(&b).expect("a kept set")));
        let new = sealed.iter().map(ChangeSet::id).collect();
        self.pruned_whole(whole, new, &format!("writing {ops:?}"));
        sealed
    }

    fn take(&mut self, set: &ChangeSet) {
        panic!(
            "svrngs-db takes whole calls, under the sync's variants: {}",
            named(set.id())
        );
    }

    fn kept(&self) -> Vec<ChangeSet> {
        self.sets().iter().map(|s| self.change_set(s)).collect()
    }

    fn standing(&self) -> BTreeSet<SetId> {
        let mut stmt = self
            .side()
            .prepare_cached("SELECT DISTINCT site_id, db_version FROM crsql_changes")
            .unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, [u8; 16]>(0)?, r.get::<_, i64>(1)?)))
            .unwrap();
        let run = self.run.borrow();
        rows.map(|r| r.unwrap()).map(|(s, v)| (run.sites[&s], v)).collect()
    }

    fn state(&self) -> State {
        let mut state = State::new();
        for t in TABLES {
            let keys = KEYS.iter().find(|(n, _)| *n == t.name).unwrap().1;
            let quoted = |n: &[&str]| n.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
            let sql = format!(
                "SELECT crsql_pack_columns({}), {} FROM \"{}\"",
                quoted(keys),
                quoted(t.cols),
                t.name
            );
            let mut stmt = self.side().prepare_cached(&sql).unwrap();
            let mut rows = stmt.query([]).unwrap();
            while let Some(r) = rows.next().unwrap() {
                let cols = t.cols.iter().enumerate();
                let values = cols.map(|(i, c)| (c.to_string(), val(r.get_ref(i + 1).unwrap())));
                let values = values.filter(|(_, v)| *v != Val::Null).collect();
                state.insert((t.name.to_owned(), r.get(0).unwrap()), values);
            }
        }
        state
    }

    fn removed(&mut self, _site: Site) {}

    fn takes_sets(&self) -> bool {
        false
    }

    /// Takes the call as a computer does (a phone's lone set as `{carry}`); its took, refused, passed and dropped sets,
    /// marks and haves match the reference.
    fn called(&mut self, call: &Call, out: &Ingested, book: &Book) {
        let real = {
            let run = self.run.borrow();
            let to_real: BTreeMap<Site, [u8; 16]> = run.sites.iter().map(|(r, s)| (*s, *r)).collect();
            let sets = call.sets.iter().map(|s| run.sets[&s.id()].clone()).collect();
            let marks = call
                .marks
                .iter()
                .flatten()
                .map(|(s, m)| (to_real[s], svrngs_db::Seq::new(*m as u64).expect("a mark is a seq")))
                .collect();
            let ask = Ask {
                marks,
                ..Ask::default()
            };
            svrngs_db::Call {
                ask,
                sets,
                full: call.marks.is_some(),
                synced: call.marks.is_some() && call.synced,
            }
        };
        // The caller's own device, which vouches for its own site's mark.
        let from = {
            let run = self.run.borrow();
            let from = run.devices.iter().find(|(_, s)| Some(**s) == call.from);
            from.and_then(|(d, _)| svrngs_db::Device::parse(d))
        };
        let (binds, whole) = (self.binds(), self.whole());
        let got = match (&call.marks, &real.sets[..]) {
            (None, [set]) if set.phone.is_some() => {
                let bytes = STANDARD.encode(postcard::to_allocvec(set).expect("a set is written in memory"));
                let Ok(Asked::Carry(set)) = svrngs_db::asked(&json!({ "carry": bytes })) else {
                    panic!("a phone's set is a carry")
                };
                let call = svrngs_db::Call {
                    sets: vec![set],
                    ..Default::default()
                };
                self.db.ingest(&call, &binds, None).expect("svrngs-db takes the carry")
            }
            _ => (self.db)
                .ingest(&real, &binds, from.as_ref())
                .expect("svrngs-db takes the call"),
        };
        let run = self.run.borrow();
        let of = |t: Took| -> BTreeSet<SetId> {
            got.iter()
                .filter(|(_, k)| *k == t)
                .map(|((s, q), _)| (run.sites[s], q.get() as i64))
                .collect()
        };
        let set = |v: &[SetId]| v.iter().copied().collect::<BTreeSet<_>>();
        let mut wrong = Vec::new();
        for (what, real, want) in [
            ("took", &of(Took::Taken), &set(&out.taken)),
            ("refused", &of(Took::Refused), &set(&out.refused)),
            ("passed by", &of(Took::Held), &set(&out.held)),
            (
                "dropped as not its device's",
                &of(Took::NotItsDevice),
                &set(&out.dropped),
            ),
        ] {
            if real != want {
                wrong.push(format!(
                    "svrngs-db {what} {:?}, the reference {:?}",
                    names(real),
                    names(want)
                ));
            }
        }
        let other = got
            .iter()
            .filter(|(_, t)| !matches!(t, Took::Taken | Took::Refused | Took::Held | Took::NotItsDevice));
        wrong.extend(other.map(|((_, q), t)| format!("svrngs-db's set at seq {} ended {t:?}", q.get())));
        let new = of(Took::Taken).union(&of(Took::Twin)).copied().collect();
        drop(run);
        self.pruned_whole(
            whole,
            new,
            &format!("taking {:?}", names(&ids(&call.sets).into_iter().collect())),
        );
        let (marks, haves) = self.book();
        if marks != *book.marks() || haves != *book.above() {
            let said = format!("{:?} above {:?}", marked(&marks), names(&haves));
            wrong.push(format!(
                "svrngs-db's marks {said}; the reference's {:?} above {:?}",
                marked(book.marks()),
                names(book.above())
            ));
        }
        if !wrong.is_empty() {
            self.parted(format!(
                "taking {:?}: {}",
                ids(&call.sets).iter().map(|i| named(*i)).collect::<Vec<_>>(),
                wrong.join("; ")
            ));
        }
    }

    /// What svrngs-db sends `to` by its ask must be what the reference sends, and its synced flag what the reference's
    /// book says.
    fn sent(&self, to: &DbCopy, call: &Call) {
        if call.synced == self.db.syncing() {
            let said = format!(
                "sending {}: svrngs-db synced {}, the reference's book {}",
                to.site.0[0],
                !self.db.syncing(),
                call.synced
            );
            self.parted(said);
        }
        let real = self
            .db
            .missing(&to.db.ask().expect("its ask"), usize::MAX)
            .expect("what it lacks");
        let run = self.run.borrow();
        let real: BTreeSet<SetId> = real
            .sets
            .iter()
            .map(|s| (run.sites[&real_site(s)], s.head.seq.get() as i64))
            .collect();
        let want: BTreeSet<SetId> = ids(&call.sets).into_iter().collect();
        drop(run);
        if real != want {
            let said = format!(
                "sending {}: svrngs-db sends {:?}, the reference {:?}",
                to.site.0[0],
                names(&real),
                names(&want)
            );
            self.parted(said);
        }
    }

    /// Prepares a phone's write at its home, as tests/phones.rs does, and has its signer sign at the place it picks;
    /// refused, its words and no place spent.
    fn prepare(&mut self, phone: u8, ops: &[Op], (lapsed, cleared): (bool, bool)) -> Result<Option<ChangeSet>, String> {
        let (key, approver) = phone_keys(phone);
        let (device, ops) = (svrngs_core::actor_of(&key), form(ops));
        let answer = (self.db.prepare(&ops, (&device, &self.binds())))
            .unwrap_or_else(|r| panic!("the prepare of {ops} is refused: {r}"));
        let text = |f: &str| answer[f].as_str().expect("a prepare's text").to_owned();
        let label = Label::carried(APP, GROUP);
        let pass = Pass::approvable(
            &key,
            &"h".repeat(64),
            (label.clone(), vec![]),
            UNTIL,
            Some(svrngs_core::actor_of(&approver)),
        );
        let (store, at, seq) = {
            let run = &mut *self.run.borrow_mut();
            let signer = run.signers.entry(phone).or_default();
            if cleared {
                *signer = Signer {
                    store: signer.store + 1,
                    ..Signer::default()
                };
            }
            let seq = signer.counts.get(&self.site).copied().unwrap_or(0) + 1;
            (signer.id(run.seed, phone), signer.store, seq)
        };
        let asked = signer::Asked {
            group: GROUP.into(),
            app: APP.into(),
            ops,
            prepared: text("prepared"),
            by: text("by"),
            sig: text("sig"),
            pass: pass.encode(),
            ts: STAMP,
            store,
            seq,
        };
        let Some((message, set, place)) = signer::signed(&label.to_string(), &asked)? else {
            return Ok(None);
        };
        let sealed = signer::sealed(&set, &svrngs_core::sign_message(&approver, &message)).expect("a sealed set");
        let bytes = STANDARD.decode(sealed).expect("base64");
        let mut set: svrngs_db::Set = postcard::from_bytes(&bytes).expect("a phone's set");
        assert_eq!(
            phoned_message(&set.head, STAMP),
            message,
            "wire.rs's frame, as the signer signs it"
        );
        assert_eq!((place, set.head.seq.get()), (format!("{}/{seq}", asked.by), seq));
        // Its count moves only with a set signed, so no refusal spends a place.
        if let Some(signer) = self.run.borrow_mut().signers.get_mut(&phone) {
            signer.counts.insert(self.site, seq);
        }
        if lapsed {
            let phoned = set.phone.as_mut().expect("a phone's set");
            phoned.ts = UNTIL + 1;
            let sig = svrngs_core::sign_message(&approver, &phoned_message(&set.head, phoned.ts));
            set.head.sig = svrngs_db::Sig::parse(&sig).expect("a signature");
        }
        let site = Site::phone(PHONE + 1 + phone, self.site, at);
        let was = self.run.borrow_mut().sites.insert(real_site(&set), site);
        assert!(
            was.is_none_or(|w| w == site),
            "one site in the simulator for one real site"
        );
        let set = self.change_set(&set);
        Ok(Some(if lapsed { set.lapsed() } else { set }))
    }
}

/// One seeded run on svrngs-db's copies under `carry`, with one or two phones, met and judged, with each copy's first
/// disagreement with the reference.
fn seeded(seed: u64, carry: Carry) -> (Verdict, Vec<String>) {
    let shape = Shape::phoned(seed);
    watched(format!("seed {seed}, {}", carry.name()), || {
        let make = phoned(seed, shape.phones);
        sim::one_shaped((seed, shape), Rule::default(), (Variant::Vouched, carry), &make)
    })
}

/// What the phones did over a seed range: runs, sets carried, those under a lapsed pass, and each write their signer
/// refused, with its run.
#[derive(Default)]
struct Phoned {
    runs: usize,
    carried: usize,
    lapsed: usize,
    cleared: usize,
    declined: Vec<String>,
}

impl Phoned {
    fn add(&mut self, run: String, v: &Verdict) {
        self.runs += 1;
        self.carried += v.phoned;
        self.lapsed += v.lapsed;
        self.cleared += v.cleared;
        self.declined.extend(v.declined.iter().map(|d| format!("{run}: {d}")));
    }

    /// Said, with the first of the refused writes.
    fn line(&self) -> String {
        let first = self
            .declined
            .first()
            .map_or(String::new(), |d| format!("; the first: {d}"));
        format!(
            "phones: {} runs, {} sets carried, {} of them under a pass that doesn't hold; {} signer's stores cleared; {} writes their signer refused to sign{first}",
            self.runs,
            self.carried,
            self.lapsed,
            self.cleared,
            self.declined.len()
        )
    }
}

/// Seeds `range` on svrngs-db's copies, carried both ways, across threads: each failure (W1's or bookkeeping's) and
/// what the phones did.
fn on_seeds(range: std::ops::Range<u64>) -> (Vec<String>, Phoned) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|s| {
        let each = (0..threads).map(|t| {
            let range = range.clone();
            s.spawn(move || {
                let (mut failed, mut phoned) = (Vec::new(), Phoned::default());
                for seed in range.filter(|seed| seed % threads == t) {
                    for carry in Carry::ALL {
                        let (v, parted) = seeded(seed, carry);
                        failed.extend(v.failure.as_ref().map(|(class, e)| format!("{}: {e}", class.name())));
                        failed.extend(parted);
                        if v.passed + v.refetched + v.resent + v.late > 0 {
                            failed.push(format!("seed {seed}, {}: {v:?}", carry.name()));
                        }
                        phoned.add(format!("seed {seed}, {}", carry.name()), &v);
                    }
                }
                (failed, phoned)
            })
        });
        let each: Vec<_> = each.collect();
        let (mut failed, mut phoned) = (Vec::new(), Phoned::default());
        for (f, p) in each.into_iter().map(|h| h.join().expect("a thread of seeds")) {
            failed.extend(f);
            phoned.runs += p.runs;
            phoned.carried += p.carried;
            phoned.lapsed += p.lapsed;
            phoned.cleared += p.cleared;
            phoned.declined.extend(p.declined);
        }
        phoned.declined.sort();
        (failed, phoned)
    })
}

/// Judges seeds `range`: failures said, and the phones held to having run a lapsed pass and a cleared store, so no
/// check passes by never running.
fn held_on(range: std::ops::Range<u64>) {
    let (failed, phoned) = on_seeds(range);
    println!("{}", phoned.line());
    for d in &phoned.declined {
        println!("REFUSED TO SIGN, {d}");
    }
    assert!(failed.is_empty(), "{} failed:\n{}", failed.len(), failed.join("\n"));
    assert!(
        phoned.carried > 0 && phoned.lapsed > 0 && phoned.cleared > 0,
        "{}",
        phoned.line()
    );
}

/// **svrngs-db's sync is the reference's at every call, on the gate's seeds** (APP_STATE §11 W1; inv. 3, 11, 12): 100
/// here, `W1_DB_SEEDS=0..1000` all.
#[test]
fn svrngs_db_s_sync_is_the_reference_s_on_the_gate_s_seeds() {
    held_on(syncs::range("W1_DB_SEEDS", "0..100"));
}

/// **A seed's run on svrngs-db's copies is the same each time** (phones-simplify-2026-11-22/ §5): a soak failure
/// reproduces alone. Plant: unpinned nonce.
#[test]
fn a_seed_s_run_on_svrngs_db_s_copies_is_the_same_each_time() {
    let run = |seed: u64, carry: Carry| {
        let shape = Shape::phoned(seed);
        let make = phoned(seed, shape.phones);
        let (said, parted) = watched(String::new(), || {
            let mut sim = sim::Sim::synced(seed, shape, &make, Variant::Vouched, carry);
            sim.run(shape.steps);
            sim.meet();
            let copies = sim.copies().iter();
            let kept: Vec<BTreeSet<SetId>> = copies.clone().map(|c| ids(&c.kept()).into_iter().collect()).collect();
            let books: Vec<_> = copies.map(DbCopy::book).collect();
            let drawn = sim.fingerprint().0;
            let print = format!("{drawn} {kept:?} {books:?} {}", sim.said());
            format!("{print} {:?}", sim.verdict(Rule::default(), &make))
        });
        format!("{said} {parted:?}")
    };
    let differ: Vec<String> = std::thread::scope(|s| {
        let each = (0..20).flat_map(|seed| Carry::ALL.map(|carry| (seed, carry)));
        let each = each.map(|(seed, carry)| {
            let differs = move || run(seed, carry) != run(seed, carry);
            (format!("seed {seed}, {}", carry.name()), s.spawn(differs))
        });
        let each: Vec<_> = each.collect();
        let joined = each
            .into_iter()
            .map(|(name, d)| (name, d.join().expect("a seed's two runs")));
        joined.filter_map(|(name, differs)| differs.then_some(name)).collect()
    });
    assert!(differ.is_empty(), "runs of one seed differ: {differ:?}");
}

/// The soak on svrngs-db's copies, out of the gate: `W1_DB_SEEDS`, 0..100,000
/// by default, run on the Fedora box.
#[test]
#[ignore = "beside `svrngs_db_s_sync_is_the_reference_s_on_the_gate_s_seeds`, which the gate runs: its soak on svrngs-db's copies"]
fn svrngs_db_s_sync_soak() {
    held_on(syncs::range("W1_DB_SEEDS", "0..100000"));
}

/// W's sync cases on svrngs-db's copies, held at every call (inv. 11, 6); the 2^53 refusal is `tests/sync.rs`'s
/// invariant 12.
#[test]
fn w_s_sync_cases_hold_on_svrngs_db_s_copies() {
    let sync = Variant::Vouched.sync().expect("§4's marks, as svrngs-db adopts them");
    let cases: [(&str, CaseOf); 3] = [
        ("two sets carried", syncs::carried::<DbCopy>),
        ("a removed device's set", syncs::cut::<DbCopy>),
        ("a set outranked by one refused", syncs::outranked::<DbCopy>),
    ];
    let mut failed = Vec::new();
    for (name, case) in cases {
        let ((said, v), parted) = watched(name.to_owned(), || case(sync, &maker()));
        println!("{name}, svrngs-db's copies:\n{said}");
        failed.extend(v.err().map(|e| format!("{name}: {e}")));
        failed.extend(parted);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

type CaseOf = fn(crate::sync::Sync, &dyn Fn(Site) -> DbCopy) -> (String, Result<(), String>);

/// **The review's case, between computers alone** (APP_STATE §7 inv. 6; §4): all end on Sam's 3. Plants: unbinding a
/// removed key; no prune.
#[test]
fn the_review_s_case_between_computers() {
    let make = maker();
    let mut copies: Vec<DbCopy> = (1..=4).map(|i| make(Site::of(i))).collect();
    let (jo, sam, mia, away) = (0, 1, 2, 3);
    // The record binds every key it ever admitted: removal stops new writes at the members' sync and undoes nothing
    // (Eudoxia's `db::set`).
    let key = |i: u8| svrngs_core::actor_of(&SigningKey::from_bytes(&[i; 32]));
    let (admitted, sam_s): (BTreeSet<String>, _) = ((1..=4).map(key).collect(), key(2));
    let removed = std::cell::Cell::new(false);
    let bound = svrngs_db::Binds::new(admitted.iter().map(|k| (k.clone(), k.clone(), false)), 4 << 20);
    let meet = |copies: &[DbCopy], who: &[usize]| {
        for _ in 0..10 {
            let before: Vec<Ask> = who.iter().map(|&c| copies[c].db.ask().unwrap()).collect();
            for &from in who {
                for &to in who.iter().filter(|&&t| t != from) {
                    let call = copies[from]
                        .db
                        .missing(&copies[to].db.ask().unwrap(), usize::MAX)
                        .unwrap();
                    copies[to].db.ingest(&call, &bound, None).unwrap();
                }
            }
            if who.iter().map(|&c| copies[c].db.ask().unwrap()).collect::<Vec<_>>() == before {
                return;
            }
        }
        panic!("the meet settles");
    };
    let moved = |pos| {
        vec![Op::insert(
            "magnets",
            vec![Val::text("cat")],
            vec![("pos", Val::Integer(pos))],
        )]
    };
    let first = copies[mia].write(&moved(1)).expect("the cat placed");
    meet(&copies, &[jo, sam, mia, away]);
    let jo_s = copies[jo].write(&moved(2)).expect("Jo's move");
    meet(&copies, &[jo, sam, mia]);
    let sam_set = copies[sam].write(&moved(3)).expect("Sam's move");
    meet(&copies, &[jo, sam, mia]);
    for (c, name) in [(jo, "Jo's"), (sam, "Sam's"), (mia, "Mia's")] {
        let kept = ids(&copies[c].kept());
        assert!(
            !kept.contains(&jo_s.id()),
            "{name} copy still keeps Jo's set: the case needs it pruned"
        );
    }
    removed.set(true);
    println!(
        "Sam ({}) removed: {}; Jo's, Mia's and the offline computer meet",
        &sam_s[..8],
        removed.get()
    );
    meet(&copies, &[jo, mia, away]);
    let want = crate::reference::state(TABLES, [&first, &jo_s, &sam_set]);
    let pos = |c: &DbCopy| json!(c.db.read("SELECT pos FROM magnets WHERE id = 'cat'", &[]).unwrap())["rows"].clone();
    for (c, name) in [(jo, "Jo's"), (mia, "Mia's"), (away, "the offline")] {
        println!(
            "{name} copy: the cat at {}, keeping {:?}",
            pos(&copies[c]),
            ids(&copies[c].kept()).iter().map(|i| named(*i)).collect::<Vec<_>>()
        );
        assert_eq!(
            copies[c].state(),
            want,
            "{name} copy is not the reference's, Sam's 3: {}",
            pos(&copies[c])
        );
    }
}
