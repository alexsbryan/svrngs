//! The scale instrument: how a group's cost grows with members, journal and asleep computers. Ignored; check.sh runs
//! its hand count and ceiling canary.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
use common::loopback_sockets;
#[path = "common/timing.rs"]
mod timing;
#[path = "common/unjudged.rs"]
mod unjudged;
use svrngs_node::iroh::Net as _;

use std::collections::BTreeMap;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tracing::field::{Field, Visit};
use tracing::subscriber::Interest;
use tracing::{Event, Metadata};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

use svrngs_core::tests_support::Batch;
use svrngs_node::iroh::{PublicKey, RelayConfig};
use svrngs_node::node::{Lends, Node};
use svrngs_node::ring_sync::RoundOutcome;
use svrngs_node::{actor_of, Digest, Payload, Person, RailAct, Roster, SigningKey};

const GROUP: &str = "scale";

/// No node's own round inside a measured one.
const A_DAY: Duration = Duration::from_secs(86_400);

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn key(seed: u8) -> PublicKey {
    PublicKey::from_bytes(&signing(seed).verifying_key().to_bytes()).unwrap()
}

/// This process's CPU time so far (user and system) and peak resident memory as the platform reports it: bytes on macOS
/// and Windows, KiB on Linux.
#[cfg(unix)]
fn usage() -> (f64, i64) {
    // SAFETY: `getrusage` writes one `rusage` it is given a valid pointer
    // to; a zeroed `rusage` is a valid value of that plain C struct.
    let ru = unsafe {
        let mut ru: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut ru);
        ru
    };
    let secs = |tv: libc::timeval| tv.tv_sec as f64 + tv.tv_usec as f64 / 1e6;
    (secs(ru.ru_utime) + secs(ru.ru_stime), ru.ru_maxrss as i64)
}

#[cfg(windows)]
fn usage() -> (f64, i64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut t = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: each call writes only the structs it is given valid pointers
    // to, of the sizes it is told; zeroed counters are a valid plain struct.
    let (read, m) = unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let [c, e, k, u] = &mut t;
        let read = GetProcessTimes(GetCurrentProcess(), c, e, k, u) != 0
            && K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size) != 0;
        (read, m)
    };
    assert!(read, "this process's times and memory are read");
    let secs =
        |f: FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) as f64 / 1e7;
    (secs(t[2]) + secs(t[3]), m.PeakWorkingSetSize as i64)
}

fn cpu_secs() -> f64 {
    usage().0
}

fn dir_bytes(p: &std::path::Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let m = e.metadata().unwrap();
            n += if m.is_dir() {
                dir_bytes(&e.path())
            } else {
                m.len()
            };
        }
    }
    n
}

/// The journal bytes given to writers' views (`SignedOp::view`), counted from the file's `,"view":` keys, beside the
/// file's length (arch-view (a)).
fn view_bytes(group_dir: &std::path::Path) -> (u64, u64) {
    let text = std::fs::read_to_string(group_dir.join("ring_oplog.jsonl")).unwrap();
    let view = text
        .lines()
        .filter_map(|l| {
            serde_json::from_str::<serde_json::Value>(l)
                .ok()?
                .get("view")
                .cloned()
        })
        .map(|v| (",\"view\":".len() + serde_json::to_string(&v).unwrap().len()) as u64)
        .sum();
    (view, text.len() as u64)
}

/// An expense-sized act: about two hundred bytes of payload.
fn act(i: usize) -> RailAct {
    RailAct::Record {
        payload: Payload::new(serde_json::json!({
            "kind": "scale",
            "i": i,
            "amount_cents": 4720,
            "note": "propane for the house, split four ways, with a sentence of context"
        }))
        .unwrap(),
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Every act any node holds, ingested by every node: convergence without a round per member, so later rounds measure
/// the steady state.
async fn converge(nodes: &[Node]) {
    let mut all = Vec::new();
    for n in nodes {
        let (ops, more) = n
            .rail()
            .ops_missing_from_within(GROUP, &Digest::default(), usize::MAX)
            .unwrap();
        assert!(!more, "an unbounded budget leaves nothing behind");
        all.extend(ops);
    }
    let all = Arc::new(all);
    let mut ingests = Vec::new();
    for n in nodes {
        let rail = n.rail().clone();
        let all = all.clone();
        ingests.push(tokio::task::spawn_blocking(move || {
            rail.ingest_all(GROUP, &all).unwrap();
        }));
    }
    for i in ingests {
        i.await.unwrap();
    }
}

/// What a fold's debug line says of it.
#[derive(Clone, Copy)]
enum Says {
    /// Its words name a read of the whole journal.
    Rebuilt,
    /// Its words name an answer from a kept fold, the journal unread.
    Kept,
    /// It carries `restarted`: true when the fold began again from the top.
    Restarted,
}

/// Each fold of a journal a round pays for, by the line it traces in svrngs-runtime: write index, digest, offer and
/// register.
const FOLDS: [(&str, &str, Says); 7] = [
    (
        "write_index",
        "ring rail: write index caught up with the log",
        Says::Restarted,
    ),
    (
        "digest",
        "ring rail: digest caught up with the log",
        Says::Restarted,
    ),
    (
        "offer",
        "ring rail: offer folded from the whole log",
        Says::Rebuilt,
    ),
    (
        "offer",
        "ring rail: offer answered unread, the peer's digest is ours",
        Says::Kept,
    ),
    (
        "offer",
        "ring rail: offer answered from the one kept for this digest",
        Says::Kept,
    ),
    (
        "register",
        "register: standing read from the seed and the group's acts",
        Says::Rebuilt,
    ),
    (
        "register",
        "register: standing answered from the kept fold, no act that moves it since",
        Says::Kept,
    ),
];

/// The targets those lines and the round's membership line are traced at,
/// and the sync route's ([`SYNCED`]).
const TARGETS: [&str; 5] = [
    "svrngs_runtime::journal",
    "register",
    "svrngs_node::ring_sync",
    "transport",
    "rails",
];

/// The line the sync route traces per call (ring_routes.rs `ring_sync`): each call encodes two digests, the caller's
/// and this copy's.
const SYNCED: &str = "ring sync: exchange";

/// Digests encoded since the last [`take_digests`], two for each line at
/// [`SYNCED`].
static DIGESTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The line a request traces before it goes (iroh.rs `kept`): with rounds stopped, one per computer a lends read asks
/// (C1, the group of 25).
const ASKED: &str = "iroh: a request on the connection kept to it, else on one dialled (#178)";

/// Requests traced at [`ASKED`] since the last [`take_asks`].
static ASKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The line the round traces once it has listed its members and before it
/// dials any (ring_sync.rs `run_one_round`), where the hand count kills one.
const LISTED: &str = "ring sync: round membership";

/// Kept and rebuilt, per fold, since the last [`take_folds`].
static FOLDED: Mutex<BTreeMap<&str, (usize, usize)>> = Mutex::new(BTreeMap::new());

/// A round to hold at [`LISTED`]: it says so on `listed`, then waits for
/// `resume`.
struct Hold {
    listed: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

static HOLD: Mutex<Option<Hold>> = Mutex::new(None);

/// One instrument reading at a time: the counts are the process's.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The line a failed exchange traces (ring_sync.rs `exchange_with`), its `detail` kept so a reading tells a dial past
/// its cap (asleep) from late.
const FAILED: &str = "ring sync: exchange failed, so the member is unreachable this round";

/// Each [`FAILED`] line's detail since the last [`take_failures`].
static FAILURES: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Line {
    message: String,
    restarted: Option<bool>,
    detail: Option<String>,
}

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "message" => self.message = format!("{value:?}"),
            "detail" => self.detail = Some(format!("{value:?}")),
            _ => {}
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.to_string(),
            "detail" => self.detail = Some(value.to_string()),
            _ => {}
        }
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        if field.name() == "restarted" {
            self.restarted = Some(value);
        }
    }
}

struct Counter;

impl<S: tracing::Subscriber> Layer<S> for Counter {
    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        if meta.is_event() && TARGETS.contains(&meta.target()) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        if line.message == ASKED {
            ASKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        if line.message == FAILED {
            let detail = line
                .detail
                .expect("a failed exchange's line carries its detail");
            FAILURES.lock().unwrap().push(detail);
            return;
        }
        if line.message == SYNCED {
            DIGESTS.fetch_add(2, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        if line.message == LISTED {
            if let Some(hold) = HOLD.lock().unwrap().take() {
                hold.listed.send(()).unwrap();
                hold.resume
                    .recv_timeout(Duration::from_secs(60))
                    .expect("the held round is resumed within a minute");
            }
            return;
        }
        let Some((fold, _, says)) = FOLDS.iter().find(|(_, m, _)| *m == line.message) else {
            return;
        };
        let kept = match says {
            Says::Rebuilt => false,
            Says::Kept => true,
            Says::Restarted => !line
                .restarted
                .expect("a caught-up fold's line carries `restarted`"),
        };
        let mut folded = FOLDED.lock().unwrap();
        let n = folded.entry(fold).or_default();
        if kept {
            n.0 += 1;
        } else {
            n.1 += 1;
        }
    }
}

fn count_folds() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Counter))
            .expect("the instrument's counter is the process's one subscriber");
    });
}

fn take_folds() -> BTreeMap<&'static str, (usize, usize)> {
    std::mem::take(&mut *FOLDED.lock().unwrap())
}

fn take_asks() -> usize {
    ASKS.swap(0, std::sync::atomic::Ordering::SeqCst)
}

fn take_failures() -> Vec<String> {
    std::mem::take(&mut *FAILURES.lock().unwrap())
}

/// Every round once, at once, so each pair holds its kept connection and counts are dropped: first contact is never
/// inside a write's reading.
async fn warm(nodes: &[Node]) {
    let outs = n0_future::join_all(nodes.iter().map(|n| n.round())).await;
    for out in outs {
        assert_eq!(
            (out.peers_reached, out.ops_pulled + out.ops_pushed),
            (nodes.len() - 1, 0),
            "the warm-up round reached every member and moved nothing: {out:?}"
        );
    }
    take_folds();
    take_asks();
    take_failures();
    take_digests();
}

/// One write reaching everyone, in steps of rounds of changed computers (node.rs `on_write`) until none changes. The
/// caller asserts `dials` is 0.
async fn a_write(nodes: &[Node]) -> serde_json::Value {
    take_folds();
    take_asks();
    take_failures();
    take_digests();
    let digests = || -> Vec<Digest> {
        nodes
            .iter()
            .map(|n| n.rail().digest(GROUP).unwrap())
            .collect()
    };
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    nodes[0]
        .rail()
        .commit(GROUP, &Batch(vec![act(usize::MAX)]))
        .unwrap()
        .unwrap();
    let (mut held, mut woken, mut steps, mut exchanges) = (digests(), vec![0], 0, 0);
    while !woken.is_empty() {
        steps += 1;
        assert!(
            steps <= nodes.len(),
            "a write still moving after {} steps",
            nodes.len()
        );
        let outs = n0_future::join_all(woken.iter().map(|&i| nodes[i].round())).await;
        exchanges += (outs.iter())
            .map(|o| o.peers_reached + o.peers_refused + not_reached(o))
            .sum::<usize>();
        let now = digests();
        woken = (0..nodes.len()).filter(|&i| now[i] != held[i]).collect();
        held = now;
    }
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let folds = take_folds();
    serde_json::json!({
        "steps": steps, "exchanges": exchanges, "posts": take_asks(), "digests": take_digests(),
        "whole_offers": folds.get("offer").map_or(0, |f| f.1),
        "bytes": after.0 - w.0, "dials": after.1 - w.1,
        "failed": take_failures(), "folds": folds,
        "wall_s": wall_s, "cpu_s": cpu_s,
    })
}

/// The exchanges of a round that reached nobody: asleep, late, unreached,
/// and stopped here.
fn not_reached(o: &RoundOutcome) -> usize {
    o.peers_asleep + o.peers_late + o.peers_unreached + o.failed_here
}

fn take_digests() -> usize {
    DIGESTS.swap(0, std::sync::atomic::Ordering::SeqCst)
}

/// One round's own account of what it cost.
struct Cost {
    wall_s: f64,
    cpu_s: f64,
    out: svrngs_node::ring_sync::RoundOutcome,
    folds: BTreeMap<&'static str, (usize, usize)>,
    /// Each failed exchange's detail ([`FAILED`]).
    failed: Vec<String>,
    digests: usize,
}

impl Cost {
    /// [`Self::account`] with each failed exchange's detail, as a reading
    /// prints it; the account alone is what a check compares.
    fn reading(&self) -> serde_json::Value {
        let mut r = self.account();
        r["failed"] = self.failed.clone().into();
        r
    }

    /// Every member offered the group is dialled and lands in exactly one outcome (ring_sync.rs `run_one_round`, end of
    /// its peer loop).
    fn account(&self) -> serde_json::Value {
        let o = &self.out;
        serde_json::json!({
            "dialled": o.peers_reached + o.peers_refused + not_reached(o),
            "reached": o.peers_reached,
            "asleep": o.peers_asleep,
            "late": o.peers_late,
            "unreached": o.peers_unreached,
            "failed_here": o.failed_here,
            "refused": o.peers_refused,
            "acts_moved": o.ops_pulled + o.ops_pushed,
            // Encoded for the sync route's calls, on either side
            // ([`SYNCED`]): none where every member's ask says "same".
            "digests": self.digests,
            "cpu_s": self.cpu_s,
            "wall_s": self.wall_s,
            // Every fold, its lines counted: one that traced none reads kept 0, rebuilt 0. A two-line fold is named
            // twice and answers the same both times.
            "folds": FOLDS.iter()
                .map(|(f, _, _)| {
                    let (kept, rebuilt) = self.folds.get(f).copied().unwrap_or_default();
                    (f.to_string(), serde_json::json!({"kept": kept, "rebuilt": rebuilt}))
                })
                .collect::<serde_json::Map<_, _>>(),
        })
    }
}

async fn timed_round(node: &Node) -> Cost {
    take_folds();
    take_failures();
    take_digests();
    let (c, t) = (cpu_secs(), Instant::now());
    let out = tokio::time::timeout(Duration::from_secs(3600), node.round())
        .await
        .expect("a round finishes within the hour");
    let (wall_s, cpu_s) = (t.elapsed().as_secs_f64(), cpu_secs() - c);
    Cost {
        wall_s,
        cpu_s,
        out,
        folds: take_folds(),
        failed: take_failures(),
        digests: take_digests(),
    }
}

/// Member `i`'s computer over `dir`, keyed by seed `i + 1`, no relay, its
/// own round once now and then a day apart.
async fn start_node(i: usize, dir: &std::path::Path) -> Node {
    let no_relay = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: false,
    };
    Node::start_every(
        (dir.to_path_buf(), Some(dir.join("svrngs"))),
        signing(i as u8 + 1),
        &no_relay,
        &[],
        |_| Ok(None),
        "127.0.0.1:0".parse().unwrap(),
        (A_DAY, Node::keeps_nothing()),
    )
    .await
    .expect("a node starts")
}

/// The group's seed: member 0's key alone, as `p1`.
fn founded() -> Roster {
    Roster::new(
        [(Person::parse("p1").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    )
}

/// Seed `a`'s lookup with `b`'s loopback addresses, `b` being member `k`.
fn know(a: &Node, k: usize, b: &Node) {
    a.transport()
        .add_known_peer(key(k as u8 + 1), loopback_sockets(b.endpoint()));
}

/// A converged group of `members` real nodes, `acts` record acts written
/// in equal shares, with background sync stopped before setup writes.
async fn stand_up(members: usize, acts: usize) -> (Vec<tempfile::TempDir>, Vec<Node>) {
    let dirs: Vec<_> = (0..members).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut nodes = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        nodes.push(start_node(i, d.path()).await);
        nodes.last().unwrap().stop_sync();
    }
    for node in &nodes {
        node.rail().set_seed(GROUP, &founded()).unwrap();
    }
    for i in 2..=members {
        let person = format!("p{i}");
        svrngs_core::tests_support::let_in_by(GROUP, &signing(i as u8), &person, |act| {
            nodes[0]
                .rail()
                .commit(GROUP, &Batch(vec![act]))
                .unwrap()
                .unwrap()
                .lines()[0]
                .id
                .clone()
        });
    }
    for (i, a) in nodes.iter().enumerate() {
        for (k, b) in nodes.iter().enumerate() {
            if i != k {
                know(a, k, b);
            }
        }
    }
    converge(&nodes).await;
    // One act each, converged, so every member has written before the rest.
    for (i, node) in nodes.iter().enumerate() {
        node.rail()
            .commit(GROUP, &Batch(vec![act(i)]))
            .unwrap()
            .unwrap();
    }
    converge(&nodes).await;
    let share = acts / members;
    let mut writes = Vec::new();
    for node in &nodes {
        let rail = node.rail().clone();
        writes.push(tokio::task::spawn_blocking(move || {
            let mut left = share;
            while left > 0 {
                // One commit per five hundred: a batch shares one stamp, so
                // writing fast does not run the clock ahead (DESIGN §6).
                let k = left.min(500);
                rail.commit(GROUP, &Batch((0..k).map(act).collect()))
                    .unwrap()
                    .unwrap();
                left -= k;
            }
        }));
    }
    for w in writes {
        w.await.unwrap();
    }
    // Where the group meets, which its first round writes (node.rs `cut_over`), written now so the measured rounds
    // write and move nothing.
    let meets = svrngs_core::MeetsAt(Default::default());
    nodes[0].rail().commit(GROUP, &meets).unwrap().unwrap();
    converge(&nodes).await;
    let digest = nodes[0].rail().digest(GROUP).unwrap();
    for node in &nodes[1..] {
        assert_eq!(
            node.rail().digest(GROUP).unwrap(),
            digest,
            "every copy holds the same journal before anything is measured"
        );
    }
    (dirs, nodes)
}

/// Three idle rounds of node 0 that reached every member, their times and last cost; a round missing a member is no
/// reading, and another runs.
async fn idle_rounds(nodes: &[Node]) -> (Vec<f64>, Vec<f64>, Cost) {
    let (mut wall, mut cpu, mut last) = (Vec::new(), Vec::new(), None);
    let began = Instant::now();
    while wall.len() < 3 {
        let cost = timed_round(&nodes[0]).await;
        let out = &cost.out;
        assert_eq!(
            out.ops_pulled + out.ops_pushed,
            0,
            "an idle round moved acts: {out:?}"
        );
        if out.peers_reached != nodes.len() - 1 {
            assert!(
                began.elapsed() < timing::HANG_GUARD,
                "no three idle rounds reached every member within the hang guard; the last \
                 reached {} of {}: {out:?}",
                out.peers_reached,
                nodes.len() - 1
            );
            println!("an idle round reached fewer than every member, so another runs: {out:?}");
            continue;
        }
        wall.push(cost.wall_s);
        cpu.push(cost.cpu_s);
        last = Some(cost);
    }
    (wall, cpu, last.expect("three idle rounds ran"))
}

/// The ceiling (DESIGN §5; PLAN §4): an idle round's CPU line at 25 x 10,000, a reading never a verdict (operator,
/// 2026-11-30); over it, WARNING.
const CEILING_CPU_S: f64 = 0.1;

/// The idle round's account at 25 x 10,000, which load cannot move: all reached, no act moved, every fold kept. Each
/// count's history: module docs.
fn the_idle_account() -> serde_json::Value {
    serde_json::json!({
        "dialled": 24, "reached": 24, "asleep": 0, "late": 0, "unreached": 0,
        "failed_here": 0, "refused": 0,
        "acts_moved": 0,
        "digests": 0,
        "folds": {
            "digest": {"kept": 49, "rebuilt": 0},
            "offer": {"kept": 0, "rebuilt": 0},
            "register": {"kept": 28, "rebuilt": 0},
            "write_index": {"kept": 104, "rebuilt": 0},
        },
    })
}

/// The ceiling's canary (ceiling-4), run by name in release by `scripts/check.sh`: fails on [`the_idle_account`]; CPU
/// time is a WARNING reading only.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the ceiling's canary, in release"]
async fn an_idle_round_is_under_the_ceiling() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (_dirs, nodes) = stand_up(25, 10_000).await;
    let (_, cpu, last) = idle_rounds(&nodes).await;
    let idle = median(cpu.clone());
    let cheapest = cpu[1..].iter().copied().fold(f64::INFINITY, f64::min);
    let warning = if cheapest >= CEILING_CPU_S {
        "; WARNING: the cheapest is over the ceiling, so the round itself may cost more than it"
    } else if idle >= CEILING_CPU_S {
        "; WARNING: the median is over the ceiling and the cheapest under it, \
         so load on this computer moved the reading"
    } else {
        ""
    };
    let mut account = last.account();
    println!(
        "CEILING idle round at 25 x 10,000: {idle:.4} s of processor, the median of {cpu:?}, \
         the cheapest after the first {cheapest:.4} s, against {CEILING_CPU_S} s{warning}; \
         the last round's account {account}"
    );
    for timed in ["cpu_s", "wall_s"] {
        account.as_object_mut().unwrap().remove(timed);
    }
    assert_eq!(
        account,
        the_idle_account(),
        "the idle round's account at 25 x 10,000 against the one every run reads"
    );
    for node in &nodes {
        node.endpoint().close().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check: run in release (see the module docs)"]
async fn scale() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let members = setting("SVRNGS_SCALE_MEMBERS", 5);
    let acts = setting("SVRNGS_SCALE_ACTS", 1000);
    let asleep = setting("SVRNGS_SCALE_ASLEEP", 0).min(members - 1);
    assert!(
        (2..=250).contains(&members),
        "a key per member is seeded from one byte"
    );
    let started = Instant::now();
    let (_dirs, nodes) = stand_up(members, acts).await;
    let digest = nodes[0].rail().digest(GROUP).unwrap();
    let setup_s = started.elapsed().as_secs_f64();

    let (held, _) = nodes[0]
        .rail()
        .ops_missing_from_within(GROUP, &Digest::default(), usize::MAX)
        .unwrap();
    let journal_acts = held.len();
    let journal_bytes = dir_bytes(&nodes[0].rail().group_dir(GROUP).unwrap());
    let (view_bytes, oplog_bytes) = view_bytes(&nodes[0].rail().group_dir(GROUP).unwrap());
    let digest_bytes = serde_json::to_vec(&digest).unwrap().len();
    // First contact, then one write as a running group reacts to it: the per-write reading claims it dials nobody new.
    warm(&nodes).await;
    let write = a_write(&nodes).await;
    assert_eq!(
        write["dials"], 0,
        "the per-write reading dialled after the warm-up: {write}"
    );
    let digest_pass_s = median(
        (0..5)
            .map(|_| {
                let t = Instant::now();
                nodes[0].rail().digest(GROUP).unwrap();
                t.elapsed().as_secs_f64()
            })
            .collect(),
    );
    let append_s = median(
        (0..5)
            .map(|i| {
                let t = Instant::now();
                nodes[0]
                    .rail()
                    .commit(GROUP, &Batch(vec![act(i)]))
                    .unwrap()
                    .unwrap();
                t.elapsed().as_secs_f64()
            })
            .collect(),
    );
    // The five appends put node 0 ahead: its next round is one write
    // reaching everyone.
    let push = timed_round(&nodes[0]).await;

    let (idle_wall, idle_cpu, idle) = idle_rounds(&nodes).await;
    // What the process spends with no round running, every node idle: a
    // round's processor reading includes it for as long as the round takes.
    let c = cpu_secs();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let quiet_cpu_per_s = (cpu_secs() - c) / 2.0;

    let mut asleep_round = None;
    let mut rounds = serde_json::json!({
        "push": push.reading(),
        "idle": idle.reading(),
    });
    if asleep > 0 {
        for node in &nodes[members - asleep..] {
            node.endpoint().close().await;
        }
        let cost = timed_round(&nodes[0]).await;
        asleep_round = Some((cost.wall_s, not_reached(&cost.out)));
        rounds["asleep"] = cost.reading();
    }

    println!(
        "SCALE {}",
        serde_json::json!({
            "members": members, "acts": acts, "asleep": asleep,
            "setup_s": setup_s,
            "journal_acts": journal_acts,
            "journal_bytes": journal_bytes,
            "bytes_per_act": journal_bytes as f64 / journal_acts as f64,
            "oplog_bytes": oplog_bytes,
            "view_bytes": view_bytes,
            "view_share": view_bytes as f64 / oplog_bytes as f64,
            "digest_bytes": digest_bytes,
            "digest_pass_s": digest_pass_s,
            "append_s": append_s,
            "push_round_s": push.wall_s,
            "push_pushed": push.out.ops_pushed,
            "idle_round_wall_s": median(idle_wall),
            "idle_round_cpu_s": median(idle_cpu),
            "quiet_cpu_per_s": quiet_cpu_per_s,
            "asleep_round": asleep_round,
            "rounds": rounds,
            "write": write,
            "max_rss": usage().1,
        })
    );
    for node in &nodes[..members - asleep] {
        node.endpoint().close().await;
    }
}

/// The account against a hand count: four members, node 0 two acts ahead, member 3 killed after the round lists it and
/// before any dial.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_account_matches_a_hand_count() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (_dirs, nodes) = stand_up(4, 8).await;
    nodes[0]
        .rail()
        .commit(GROUP, &Batch(vec![act(100), act(101)]))
        .unwrap()
        .unwrap();

    // The killer runs on a worker; the round runs here and is held at its
    // membership line until member 3's computer is shut.
    let (listed_tx, listed) = mpsc::channel();
    let (resume, resume_rx) = mpsc::channel();
    *HOLD.lock().unwrap() = Some(Hold {
        listed: listed_tx,
        resume: resume_rx,
    });
    let doomed = nodes[3].endpoint().clone();
    let killer = tokio::spawn(async move {
        tokio::task::spawn_blocking(move || listed.recv())
            .await
            .unwrap()
            .expect("the round lists its members");
        doomed.close().await;
        resume.send(()).unwrap();
    });
    let cost = timed_round(&nodes[0]).await;
    killer.await.unwrap();
    assert!(
        HOLD.lock().unwrap().is_none(),
        "the round passed its membership line, so member 3 was killed mid-round"
    );

    let mut account = cost.account();
    let (cpu_s, wall_s) = (account["cpu_s"].take(), account["wall_s"].take());
    assert!(
        cpu_s.as_f64().unwrap() > 0.0 && wall_s.as_f64().unwrap() > 0.0,
        "{account}"
    );
    // Counted by hand from the code (ring_sync.rs, journal.rs, ring_routes.rs, carried.rs): each count's derivation,
    // and its value before the ask.
    let hand = serde_json::json!({
        "dialled": 3, "reached": 2, "asleep": 1, "late": 0, "unreached": 0,
        "failed_here": 0, "refused": 0,
        "acts_moved": 4,
        "digests": 8,
        "cpu_s": null, "wall_s": null,
        "folds": {
            "write_index": {"kept": 46, "rebuilt": 0},
            "digest": {"kept": 22, "rebuilt": 0},
            "offer": {"kept": 5, "rebuilt": 3},
            "register": {"kept": 10, "rebuilt": 2},
        },
    });
    // Member 3, endpoint closed, never answers: asleep, the dial's cap and the handshake's idle timer being one
    // (iroh.rs `not_dialled`).
    assert_eq!(
        account,
        hand,
        "the round's account against the hand count; its reading: {}",
        cost.reading()
    );
    for node in &nodes[..3] {
        node.endpoint().close().await;
    }
}

// ── The ring instrument: a join, a lends read and a wake at N (ring25) ──

/// How many steps of rounds a join is given to reach everyone awake before
/// the reading says it did not.
const RING_STEPS: usize = 3;

/// N and k from the environment, k capped at the members neither
/// admitting nor joining.
fn ring_settings() -> (usize, usize) {
    let n = setting("SVRNGS_RING_MEMBERS", 3);
    assert!(
        (3..=250).contains(&n),
        "a ring needs an admitter, a joiner and one more"
    );
    (n, setting("SVRNGS_RING_ASLEEP", 0).min(n - 2))
}

/// IP bytes sent and connections opened, summed over `nodes`, from iroh's counters (iroh 1.6.0 transports/ip.rs:343,
/// remote_state.rs:393).
fn wire(nodes: &[Node]) -> (u64, u64) {
    (nodes.iter()).fold((0, 0), |(b, c), n| {
        let m = &n.endpoint().metrics().socket;
        (
            b + m.send_ipv4.get() + m.send_ipv6.get(),
            c + m.num_conns_opened.get(),
        )
    })
}

/// Where `node` is dialled on loopback.
fn addr_of(node: &Node) -> svrngs_node::iroh::EndpointAddr {
    let mut at = svrngs_node::iroh::EndpointAddr::new(node.endpoint().id());
    for sock in loopback_sockets(node.endpoint()) {
        at = at.with_ip_addr(sock);
    }
    at
}

/// One lends read by `reader`: its counts, times and wire cost. `asks`: computers dialled, one per other standing key;
/// `answered`: those in no list.
async fn lends_read(nodes: &[Node], reader: usize) -> (serde_json::Value, Lends) {
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    let lends = nodes[reader].lends().await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let u = &lends.unlisted;
    let standings = nodes[reader].rail().standings().unwrap_or_default();
    let asks = (standings.iter()).find_map(|(ns, m)| (ns == GROUP).then(|| m.len() - 1));
    let unlisted = u.unanswered.len() + u.unheard.len() + u.refused.len() + u.older.len();
    let read = serde_json::json!({
        "asks": asks,
        "answered": asks.map(|a| a - unlisted),
        "unheard": u.unheard.len(), "unanswered": u.unanswered.len(),
        "unanswered_people": u.unanswered,
        "refused": u.refused.len(), "older": u.older.len(),
        "lent": lends.lent.len(),
        "bytes": after.0 - w.0, "conns": after.1 - w.1,
        "wall_s": wall_s, "cpu_s": cpu_s,
    });
    (read, lends)
}

/// Whether step `s` of `who`'s round reached fewer awake computers than it dialled; a dial past `DIAL_WITHIN` on a
/// loaded host leaves it unjudged.
fn dials_missed(s: &serde_json::Value, awake: &[bool], who: usize) -> bool {
    let up = (0..awake.len()).filter(|&i| i != who && awake[i]).count() as u64;
    let answered = ["reached", "refused"].map(|k| s[k].as_u64().unwrap_or(0));
    answered.iter().sum::<u64>() < up
}

/// [`dials_missed`] judges by whom the round reached: dials to the asleep stopping unreached are no miss; an awake one
/// unreached, or late, is.
#[test]
fn a_round_misses_only_an_awake_computer_it_did_not_reach() {
    let awake = [true, true, true, false, false];
    let at = |reached: u64, asleep: u64, late: u64, unreached: u64| {
        serde_json::json!({"reached": reached, "refused": 0, "asleep": asleep,
            "late": late, "unreached": unreached, "failed_here": 0})
    };
    assert!(
        !dials_missed(&at(2, 2, 0, 0), &awake, 0),
        "the asleep asleep"
    );
    assert!(
        !dials_missed(&at(2, 0, 0, 2), &awake, 0),
        "the asleep unreached, as from one woken"
    );
    assert!(
        dials_missed(&at(1, 2, 0, 1), &awake, 0),
        "an awake one unreached"
    );
    assert!(
        dials_missed(&at(1, 2, 1, 0), &awake, 0),
        "an awake one late"
    );
}

/// One step: `who`'s rounds at once; their cost, and how many computers but the joiner hold its admission after
/// (`holders`, `holders_awake`).
async fn step(nodes: &[Node], awake: &[bool], who: &[usize], name: &str) -> serde_json::Value {
    let joiner = actor_of(&signing(nodes.len() as u8));
    let (w, c, t) = (wire(nodes), cpu_secs(), Instant::now());
    let outs = n0_future::join_all(who.iter().map(|&i| nodes[i].round())).await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(nodes));
    let sum = |f: fn(&RoundOutcome) -> usize| outs.iter().map(f).sum::<usize>();
    let holds = |i: &usize| nodes[*i].rail().standing_anywhere(&joiner).is_some();
    let holders: Vec<usize> = (0..nodes.len() - 1).filter(holds).collect();
    serde_json::json!({
        "who": name, "rounds": who.len(),
        "reached": sum(|o| o.peers_reached),
        "refused": sum(|o| o.peers_refused),
        "asleep": sum(|o| o.peers_asleep),
        "late": sum(|o| o.peers_late),
        "unreached": sum(|o| o.peers_unreached),
        "failed_here": sum(|o| o.failed_here),
        "acts_moved": sum(|o| o.ops_pulled + o.ops_pushed),
        "holders": holders.len(),
        "holders_awake": holders.iter().filter(|&&i| awake[i]).count(),
        "bytes": after.0 - w.0, "conns": after.1 - w.1,
        "wall_s": wall_s, "cpu_s": cpu_s,
    })
}

/// How many times a read is asked while an awake computer it asked is
/// `unanswered`, before the claim that read stands for is said
/// could-not-judge.
const READS: usize = 3;

/// Whether `lends` heard from every awake computer it asked; one slower than `ANSWER_WITHIN` (3 s) reads as asleep, so
/// that read judges nothing.
fn heard_awake(lends: &Lends, awake: &[bool]) -> bool {
    let asleep =
        |x: &svrngs_node::node::Named| (0..awake.len()).any(|i| !awake[i] && x.person == person(i));
    lends.unlisted.unanswered.iter().all(asleep)
}

/// [`lends_read`] retried up to [`READS`] times while an awake computer is `unanswered`: the first read hearing all, or
/// the last as `Err`.
async fn judged_read(
    nodes: &[Node],
    awake: &[bool],
    reader: usize,
) -> Result<(serde_json::Value, Lends), serde_json::Value> {
    let mut last = serde_json::Value::Null;
    for read in 1..=READS {
        let (mut r, lends) = lends_read(nodes, reader).await;
        r["read"] = read.into();
        if heard_awake(&lends, awake) {
            return Ok((r, lends));
        }
        last = r;
    }
    Err(last)
}

/// Every reader asks the whole group, but W3 and W4 judge what it learns
/// about one computer. A silent third computer cannot undo that answer.
async fn reads_about(
    nodes: &[Node],
    readers: &[usize],
    subject: usize,
) -> Result<Vec<Lends>, Vec<usize>> {
    let who = person(subject);
    let actor = actor_of(&signing(subject as u8 + 1));
    for &r in readers {
        assert!(
            nodes[r].rail().standing_anywhere(&actor).is_some(),
            "reader {r} must know {who} to ask it"
        );
    }
    let reads = n0_future::join_all(readers.iter().map(|&r| nodes[r].lends())).await;
    let (mut judged, mut unjudged) = (Vec::new(), Vec::new());
    let silent = |lends: &Lends| lends.unlisted.unanswered.iter().any(|n| n.person == who);
    for (&r, mut lends) in readers.iter().zip(reads) {
        for _ in 1..READS {
            if !silent(&lends) {
                break;
            }
            lends = nodes[r].lends().await;
        }
        if silent(&lends) {
            unjudged.push(r);
        } else {
            judged.push(lends);
        }
    }
    if unjudged.is_empty() {
        Ok(judged)
    } else {
        Err(unjudged)
    }
}

/// [`step`] then the joiner's [`judged_read`]: whether the join arrived at every awake computer; `None` when no read
/// heard all, so not judged.
async fn step_and_read(
    nodes: &[Node],
    awake: &[bool],
    who: &[usize],
    name: &str,
) -> (serde_json::Value, Option<bool>) {
    let mut s = step(nodes, awake, who, name).await;
    let others = awake[..nodes.len() - 1].iter().filter(|&&a| a).count();
    let heard = match judged_read(nodes, awake, nodes.len() - 1).await {
        Ok((read, _)) => {
            s["read"] = read;
            Some(s["read"]["answered"] == others)
        }
        Err(read) => {
            s["read"] = read;
            None
        }
    };
    (s, heard)
}

/// A group of `n - 1` converged members, the last `k` asleep (never member 0), and a joiner holding the seed but
/// standing nowhere; who is awake.
async fn ring_of(n: usize, k: usize) -> (Vec<tempfile::TempDir>, Vec<Node>, Vec<bool>) {
    let (mut dirs, mut nodes) = stand_up(n - 1, 0).await;
    dirs.push(tempfile::tempdir().unwrap());
    let joiner = start_node(n - 1, dirs[n - 1].path()).await;
    joiner.stop_sync();
    joiner.rail().set_seed(GROUP, &founded()).unwrap();
    for (i, node) in nodes.iter().enumerate() {
        know(&joiner, i, node);
        know(node, n - 1, &joiner);
    }
    nodes.push(joiner);
    let mut awake = vec![true; n];
    for i in n - 1 - k..n - 1 {
        nodes[i].endpoint().close().await;
        awake[i] = false;
    }
    (dirs, nodes, awake)
}

/// Member 0 lets the joiner in and the joiner syncs once from it (join.rs `join`): what moved, and `stop` if it
/// stopped; then nothing after is judged.
async fn admit_joiner(nodes: &[Node]) -> serde_json::Value {
    let j = nodes.len() - 1;
    let person = format!("p{}", j + 1);
    svrngs_core::tests_support::let_in_by(GROUP, &signing(j as u8 + 1), &person, |act| {
        let said = nodes[0].rail().commit(GROUP, &Batch(vec![act]));
        said.unwrap().unwrap().lines()[0].id.clone()
    });
    let synced = nodes[j].host().sync_with(GROUP, &addr_of(&nodes[0])).await;
    let stop = synced.stop.as_ref().map(|why| format!("{why:?}"));
    serde_json::json!({"pulled": synced.pulled, "pushed": synced.pushed, "stop": stop})
}

/// Member `i` back: restarted over its own data dir, addresses exchanged with every awake computer, its loop stopped so
/// its first round is the next step.
async fn wake(dirs: &[tempfile::TempDir], nodes: &mut Vec<Node>, awake: &mut [bool], i: usize) {
    drop(nodes.remove(i));
    let back = start_node(i, dirs[i].path()).await;
    back.stop_sync();
    nodes.insert(i, back);
    awake[i] = true;
    for k in (0..nodes.len()).filter(|&k| k != i && awake[k]) {
        know(&nodes[i], k, &nodes[k]);
        know(&nodes[k], i, &nodes[i]);
    }
}

/// Whether a join arrived: `Ok(Some(step))` at that step, `Ok(None)` not yet, `Err(step)` unjudged after it
/// ([`step_and_read`]).
type Arrival = Result<Option<usize>, usize>;

/// Steps of every awake round, each with the joiner's read, until the join arrives, a read can't judge it, or
/// [`RING_STEPS`] are spent.
async fn until_heard(
    nodes: &[Node],
    awake: &[bool],
    steps: &mut Vec<serde_json::Value>,
) -> Arrival {
    let everyone: Vec<usize> = (0..nodes.len()).filter(|&i| awake[i]).collect();
    for _ in 0..RING_STEPS {
        let (s, heard) = step_and_read(nodes, awake, &everyone, "all").await;
        steps.push(s);
        match heard {
            Some(true) => return Ok(Some(steps.len())),
            Some(false) => {}
            None => return Err(steps.len()),
        }
    }
    Ok(None)
}

/// The last `k` of `nodes` put to sleep, their endpoints closed (as
/// `scale`'s asleep): whether each is awake.
async fn asleep_last(nodes: &[Node], k: usize) -> Vec<bool> {
    let n = nodes.len();
    for node in &nodes[n - k..] {
        node.endpoint().close().await;
    }
    (0..n).map(|i| i < n - k).collect()
}

/// Close every endpoint still open.
async fn close_awake(nodes: &[Node], awake: &[bool]) {
    for (node, up) in nodes.iter().zip(awake) {
        if *up {
            node.endpoint().close().await;
        }
    }
}

/// Reading 1, a join reaching the group (the module docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check (see the module docs)"]
async fn ring_join() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (n, k) = ring_settings();
    let away = setting("SVRNGS_RING_AWAY", 0) == 1;
    let (reading, _dirs, nodes, awake) = join_reading(n, k, away).await;
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
}

/// [`ring_join`]'s reading at `n` computers, `k` asleep, the admitter `away` after the join or not, and the group as
/// left: dirs, nodes, who is awake.
async fn join_reading(
    n: usize,
    k: usize,
    away: bool,
) -> (
    serde_json::Value,
    Vec<tempfile::TempDir>,
    Vec<Node>,
    Vec<bool>,
) {
    let (dirs, mut nodes, mut awake) = ring_of(n, k).await;
    let (w, t) = (wire(&nodes), Instant::now());
    let sync = admit_joiner(&nodes).await;
    if away {
        nodes[0].endpoint().close().await;
        awake[0] = false;
    }
    let after_sync = lends_read(&nodes, n - 1).await.0;
    let mut steps = Vec::new();
    // The admitter's write wakes its own round at once (node.rs `on_write`), so the first step is that round alone.
    // Step 0 is the joiner's sync.
    let mut arrived: Arrival = if sync["stop"].is_null() {
        Ok(None)
    } else {
        Err(0)
    };
    if !away && arrived == Ok(None) {
        let (s, heard) = step_and_read(&nodes, &awake, &[0], "admitter").await;
        let missed = dials_missed(&s, &awake, 0);
        steps.push(s);
        arrived = match missed {
            true => Err(1),
            false => heard.map(|h| h.then_some(1)).ok_or(1),
        };
    }
    if arrived == Ok(None) {
        arrived = until_heard(&nodes, &awake, &mut steps).await;
    }
    let mut back_at = None;
    if away && arrived == Ok(None) {
        // Does it ever arrive? The admitter comes back; its round on
        // starting is the next step, then every awake computer's.
        let bytes_before = wire(&nodes).0 - w.0;
        wake(&dirs, &mut nodes, &mut awake, 0).await;
        let (s, heard) = step_and_read(&nodes, &awake, &[0], "admitter back").await;
        let missed = dials_missed(&s, &awake, 0);
        steps.push(s);
        back_at = Some((steps.len(), bytes_before));
        arrived = match (missed, heard) {
            (false, Some(true)) => Ok(Some(steps.len())),
            (false, Some(false)) => until_heard(&nodes, &awake, &mut steps).await,
            _ => Err(steps.len()),
        };
    }
    let total = |f: &str| steps.iter().map(|s| s[f].as_u64().unwrap()).sum::<u64>();
    let reading = serde_json::json!({
        "reading": "join", "members": n, "asleep": k,
        "admitter": if away { "away" } else { "stays" },
        "sync": sync,
        "after_sync": after_sync,
        "steps": steps,
        "arrived_at_step": arrived.ok().flatten(),
        "unjudged_at_step": arrived.err(),
        "admitter_back_at_step": back_at.map(|b| b.0),
        "rounds": total("rounds"), "exchanges": total("reached"),
        "step_bytes": total("bytes"),
        "wall_s": t.elapsed().as_secs_f64(),
    });
    (reading, dirs, nodes, awake)
}

/// Reading 2, the cost of one lends read at N with k asleep, and of a page
/// asking every `SVRNGS_RING_EVERY_S` (the module docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check (see the module docs)"]
async fn ring_lends() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let n = setting("SVRNGS_RING_MEMBERS", 3);
    let k = setting("SVRNGS_RING_ASLEEP", 0).min(n - 1);
    let every = Duration::from_secs(setting("SVRNGS_RING_EVERY_S", 5) as u64);
    let ticks = setting("SVRNGS_RING_TICKS", 4);
    let (_dirs, nodes) = stand_up(n, 0).await;
    let awake = asleep_last(&nodes, k).await;
    let mut reads = Vec::new();
    for _ in 0..3 {
        let r = lends_read(&nodes, 0).await.0;
        assert_eq!(
            (r["unanswered"].as_u64(), r["answered"].as_u64()),
            (Some(k as u64), Some((n - 1 - k) as u64)),
            "could not judge: every asleep computer unanswered, every awake one answered: {r}"
        );
        reads.push(r);
    }
    // A page asking on a timer that never waits for its last answer: each
    // read's start and end from the first tick, and the most in flight.
    let t = Instant::now();
    let spans = n0_future::join_all((0..ticks).map(|i| {
        let reader = &nodes[0];
        async move {
            tokio::time::sleep(every * i as u32).await;
            let s = t.elapsed().as_secs_f64();
            reader.lends().await;
            (s, t.elapsed().as_secs_f64())
        }
    }))
    .await;
    let in_flight = (spans.iter())
        .map(|(s, _)| spans.iter().filter(|(a, b)| a <= s && s < b).count())
        .max();
    // Every awake computer's page asking at once: the group's tick.
    let (w, c, t) = (wire(&nodes), cpu_secs(), Instant::now());
    let burst = n0_future::join_all(nodes[..n - k].iter().map(|node| node.lends())).await;
    let (wall_s, cpu_s, after) = (t.elapsed().as_secs_f64(), cpu_secs() - c, wire(&nodes));
    let complete = burst
        .iter()
        .filter(|read| {
            let u = &read.unlisted;
            u.unanswered.len() == k
                && heard_awake(read, &awake)
                && u.unheard.is_empty()
                && u.refused.is_empty()
                && u.older.is_empty()
        })
        .count();
    let wall = |r: &serde_json::Value| r["wall_s"].as_f64().unwrap();
    let cpu = |r: &serde_json::Value| r["cpu_s"].as_f64().unwrap();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "lends", "members": n, "asleep": k,
            "reads": reads,
            "wall_s": median(reads.iter().map(wall).collect()),
            "cpu_s": median(reads.iter().map(cpu).collect()),
            "every_s": every.as_secs(), "polled": spans, "in_flight_max": in_flight,
            "group_tick": {
                "readers": n - k, "asks": (n - k) * (n - 1),
                "complete": complete,
                "bytes": after.0 - w.0, "conns": after.1 - w.1,
                "wall_s": wall_s, "cpu_s": cpu_s,
            },
        })
    );
    close_awake(&nodes, &awake).await;
}

/// [`ring_of`]'s group, joiner let in and the admitter's round run: all awake have heard the join, the first sleeper
/// has not.
async fn slept_through_a_join(
    n: usize,
    k: usize,
) -> (
    Vec<tempfile::TempDir>,
    Vec<Node>,
    Vec<bool>,
    Vec<serde_json::Value>,
    serde_json::Value,
) {
    let (dirs, nodes, awake) = ring_of(n, k).await;
    let sync = admit_joiner(&nodes).await;
    let steps = vec![step(&nodes, &awake, &[0], "admitter").await];
    // Not judged when the sync stopped or the admitter's round missed an
    // awake computer ([`dials_missed`]), as when no read heard from every one.
    let carried = sync["stop"].is_null() && !dials_missed(&steps[0], &awake, 0);
    let before = match judged_read(&nodes, &awake, n - 1).await {
        Ok((read, _)) if carried => read,
        Ok((mut read, _)) | Err(mut read) => {
            read["judged"] = false.into();
            read
        }
    };
    // A read that never heard from every awake computer is the caller's to
    // say could-not-judge (`judged` false); one that did names none unheard.
    assert!(
        before["judged"] == false || before["unheard"] == 0,
        "could not judge: every awake computer heard the join before the sleeper wakes: {before}"
    );
    (dirs, nodes, awake, steps, before)
}

/// Reading 3, a computer that slept through a join coming back (the module
/// docs, "The ring").
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "an instrument, not a check (see the module docs)"]
async fn ring_wake() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (n, k) = ring_settings();
    let k = k.max(1);
    let (dirs, mut nodes, mut awake, mut steps, before) = slept_through_a_join(n, k).await;
    let sleeper = n - 1 - k;
    let p = Person::parse(&format!("p{}", sleeper + 1)).unwrap();
    let t = Instant::now();
    wake(&dirs, &mut nodes, &mut awake, sleeper).await;
    let woke_s = t.elapsed().as_secs_f64();
    // Each reader reads after each step until the sleeper is in none of its lists: read 1 before any round, read 2
    // after the woken one's first round.
    let mut reads: BTreeMap<&str, Vec<serde_json::Value>> = BTreeMap::new();
    let mut listed: BTreeMap<&str, usize> = BTreeMap::new();
    for r in 0..2 + RING_STEPS {
        if r == 1 {
            steps.push(step(&nodes, &awake, &[sleeper], "woken").await);
        } else if r > 1 {
            let everyone: Vec<usize> = (0..n).filter(|&i| awake[i]).collect();
            steps.push(step(&nodes, &awake, &everyone, "all").await);
        }
        for (of, reader) in [("member", 0), ("joiner", n - 1)] {
            if listed.contains_key(of) {
                continue;
            }
            let (mut read, lends) = lends_read(&nodes, reader).await;
            read["since_wake_s"] = t.elapsed().as_secs_f64().into();
            let u = &lends.unlisted;
            let lists = [&u.unanswered, &u.unheard, &u.refused, &u.older];
            let named = lists.iter().any(|l| l.iter().any(|x| x.person == p));
            let theirs = reads.entry(of).or_default();
            theirs.push(read);
            if !named {
                listed.insert(of, theirs.len());
            }
        }
        if listed.len() == 2 {
            break;
        }
    }
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "wake", "members": n, "asleep": k,
            "before": before, "woke_s": woke_s,
            "reads": reads, "steps": steps,
            "listed_at_read": listed,
        })
    );
    close_awake(&nodes, &awake).await;
}

// The group of 25 (RING_OF_25.md §3), run by `scripts/check.sh` in release: workflows fail; counts C1-C4 are printed
// readings, never asserted.

// N and the asleep, in one home with the browser's home page on this
// group (common/ring_of_25.rs).
#[path = "common/ring_of_25.rs"]
mod ring_of_25;
use ring_of_25::{ASLEEP_IN_IT, GROUP_OF};

/// A [`judged_read`] as its reading, `judged` false when no read was.
fn judged_json(read: &Result<(serde_json::Value, Lends), serde_json::Value>) -> serde_json::Value {
    match read {
        Ok((r, _)) => r.clone(),
        Err(r) => serde_json::json!({"judged": false, "last": r}),
    }
}

/// Whom `lends`, a read by some computer, named as not saying what they
/// lend, by any of its four lists.
fn unlisted_names(lends: &Lends, p: &Person) -> bool {
    let u = &lends.unlisted;
    [&u.unanswered, &u.unheard, &u.refused, &u.older]
        .iter()
        .any(|l| l.iter().any(|x| &x.person == p))
}

/// Member `i`'s person, as `stand_up` lets them in.
fn person(i: usize) -> Person {
    Person::parse(&format!("p{}", i + 1)).unwrap()
}

/// W1, with C3 and C4: a join, the admitter staying up; after its round every awake computer answers the joiner, and a
/// further step moves nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the group of 25, in release"]
async fn a_join_is_heard_by_every_awake_computer_after_its_admitter_s_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (mut reading, _dirs, nodes, awake) = join_reading(GROUP_OF, ASLEEP_IN_IT, false).await;
    let everyone: Vec<usize> = (0..GROUP_OF).filter(|&i| awake[i]).collect();
    let idle = step(&nodes, &awake, &everyone, "idle").await;
    reading["idle"] = idle.clone();
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
    if let Some(at) = reading["unjudged_at_step"].as_u64() {
        return unjudged::unjudged(&format!(
            "W1: at step {at} (0 the joiner's sync, which stopped) the admitter's round \
             reached fewer awake computers than it dialled, or the joiner's {READS} reads after \
             it each had an awake computer unanswered, so whether the join arrived there is not \
             judged"
        ));
    }
    let others = everyone.len() - 1;
    assert_eq!(
        reading["arrived_at_step"], 1,
        "W1: every awake computer admits the joiner after its admitter's one round \
         (`arrived_at_step` 1): {reading}"
    );
    assert_eq!(
        reading["exchanges"], others,
        "C3: a join reaches everyone in one exchange per awake computer but the admitter, \
         {others}: {reading}"
    );
    assert_eq!(
        idle["acts_moved"], 0,
        "C4: a step of every awake computer's round, the join heard, moves no act: {idle}"
    );
}

/// W2: a join with its admitter away: no awake computer holds it until the admitter is back, whose first round carries
/// it to all.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the group of 25, in release"]
async fn a_join_with_its_admitter_away_reaches_every_awake_computer_in_its_round_on_return() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (reading, _dirs, nodes, awake) = join_reading(GROUP_OF, ASLEEP_IN_IT, true).await;
    println!("RING {reading}");
    close_awake(&nodes, &awake).await;
    if let Some(at) = reading["unjudged_at_step"].as_u64() {
        return unjudged::unjudged(&format!(
            "W2: at step {at} (0 the joiner's sync, which stopped) the admitter's round \
             reached fewer awake computers than it dialled, or the joiner's {READS} reads after \
             it each had an awake computer unanswered, so whether the join arrived there is not \
             judged"
        ));
    }
    let steps = reading["steps"].as_array().unwrap();
    let away = &steps[..steps.len().min(RING_STEPS)];
    let still = |s: &serde_json::Value| s["acts_moved"] == 0 && s["holders_awake"] == 0;
    assert!(
        reading["admitter_back_at_step"] == RING_STEPS + 1 && away.iter().all(still),
        "W2: with its admitter away, {RING_STEPS} steps of every awake computer's round each \
         move 0 acts and leave no awake computer holding the join, the admitter back after \
         them: {reading}"
    );
    assert_eq!(
        reading["arrived_at_step"],
        RING_STEPS + 1,
        "W2: the admitter back, its one round carries the join to every awake computer \
         (`arrived_at_step` {}, the step it came back): {reading}",
        RING_STEPS + 1
    );
}

/// W3: a computer asleep through a join wakes; after its own first round every awake computer, the joiner included,
/// lists it.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the group of 25, in release"]
async fn a_woken_computer_is_listed_by_every_awake_one_after_its_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (dirs, mut nodes, mut awake, mut steps, before) =
        slept_through_a_join(GROUP_OF, ASLEEP_IN_IT).await;
    let sleeper = GROUP_OF - 1 - ASLEEP_IN_IT;
    wake(&dirs, &mut nodes, &mut awake, sleeper).await;
    steps.push(step(&nodes, &awake, &[sleeper], "woken").await);
    let woken_missed = dials_missed(steps.last().unwrap(), &awake, sleeper);
    let readers: Vec<usize> = (0..GROUP_OF)
        .filter(|&i| awake[i] && i != sleeper)
        .collect();
    let reads = reads_about(&nodes, &readers, sleeper).await;
    let p = person(sleeper);
    let missed: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| unlisted_names(l, &p))
        .map(|(&r, _)| r)
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "woken, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "before": before, "steps": steps, "readers": readers.len(), "missed": missed,
            "unjudged": reads.as_ref().err(),
        })
    );
    close_awake(&nodes, &awake).await;
    if before["judged"] == false {
        return unjudged::unjudged(&format!(
            "W3: before the wake, the joiner's sync stopped, the admitter's round reached \
             fewer awake computers than it dialled, or the joiner's {READS} reads each had an \
             awake computer unanswered, so whether every awake one heard the join is not judged"
        ));
    }
    if let Err(readers) = reads {
        return unjudged::unjudged(&format!(
            "W3: {READS} reads by each of {readers:?} had the woken computer unanswered, so \
             whether they list the woken computer is not judged"
        ));
    }
    if woken_missed && !missed.is_empty() {
        return unjudged::unjudged(&format!(
            "W3: the woken computer's round reached fewer awake computers than it dialled, \
             and {missed:?} do not list it, so whether its one round is enough is not judged"
        ));
    }
    assert!(
        missed.is_empty(),
        "W3: every awake computer, the joiner ({}) included, lists the woken computer \
         ({sleeper}) after its one round; these did not: {missed:?}",
        GROUP_OF - 1
    );
}

/// W4's lend on the computer over `dir`, a port to the group with a test's fixed approval; what answers the port
/// changes only `answering`, not listing.
fn lend_film(dir: &std::path::Path) {
    let at = svrngs_node::lend::lends_dir(dir);
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({
        "port": 9, "kind": "app", "limit": 3, "groups": [GROUP],
        "approved": svrngs_node::node::approved(),
    });
    std::fs::write(at.join("film.json"), body.to_string()).unwrap();
}

/// W4, with C1 and C2: member 1 lends then stops; every awake read shows it, then none. C1, C2: a cold read's asks and
/// connections (READINGS log).
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the group of 25, in release"]
async fn a_lend_and_its_end_are_read_by_every_awake_computer_after_one_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    count_folds();
    let (dirs, nodes) = stand_up(GROUP_OF, 0).await;
    let awake = asleep_last(&nodes, ASLEEP_IN_IT).await;
    let awake_others = awake.iter().filter(|&&a| a).count() - 1;
    take_asks();
    let (cold, cold_lends) = lends_read(&nodes, 0).await;
    let cold_judged = heard_awake(&cold_lends, &awake);
    let asks = take_asks();

    let lender = 1;
    let key = actor_of(&signing(lender as u8 + 1));
    let readers: Vec<usize> = (0..GROUP_OF).filter(|&i| awake[i] && i != lender).collect();
    let shown =
        |l: &Lends| (l.lent.iter()).any(|x| x.key == key && x.offered.name.as_str() == "film");
    lend_film(dirs[lender].path());
    let lent = step(&nodes, &awake, &[lender], "lender").await;
    let reads = reads_about(&nodes, &readers, lender).await;
    let unseen: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| !shown(l))
        .map(|(&r, _)| r)
        .collect();
    let name = svrngs_node::lend::LendName::parse("film").unwrap();
    assert!(
        svrngs_node::lend::withdraw(dirs[lender].path(), &name).unwrap(),
        "could not judge: the lend was declared to take back"
    );
    let unseen_unjudged = reads.err();
    let lent_missed = dials_missed(&lent, &awake, lender);
    let ended = step(&nodes, &awake, &[lender], "lender").await;
    let ended_missed = dials_missed(&ended, &awake, lender);
    let reads = reads_about(&nodes, &readers, lender).await;
    let p = person(lender);
    let unheard: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| unlisted_names(l, &p))
        .map(|(&r, _)| r)
        .collect();
    let still: Vec<usize> = (readers.iter().zip(reads.as_deref().unwrap_or_default()))
        .filter(|(_, l)| shown(l))
        .map(|(&r, _)| r)
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "lend, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "cold": cold, "dialled": asks, "steps": [lent, ended],
            "readers": readers.len(), "unseen": unseen, "still": still, "lender_unlisted": unheard,
            "unjudged": [unseen_unjudged, reads.as_ref().err()],
        })
    );
    close_awake(&nodes, &awake).await;
    // C1 and C2 are judged only when the cold read heard every awake computer: a dial past its bound opens no
    // connection and is named unanswered.
    if !cold_judged {
        return unjudged::unjudged(&format!(
            "W4: C1 and C2: the cold read named an awake computer unanswered, so its asks \
             and connections are not judged: {cold}"
        ));
    }
    assert_eq!(
        asks,
        GROUP_OF - 1,
        "C1: one lends read asks every other computer once, N - 1: {cold}"
    );
    assert_eq!(
        cold["conns"],
        2 * awake_others,
        "C2: one cold lends read opens 2 connections an awake computer it asks, both ends \
         counted, and none an asleep one: {cold}"
    );
    if lent_missed || ended_missed {
        return unjudged::unjudged(&format!(
            "W4: a lender's round reached fewer awake computers than it dialled (lend {}, \
             end {}), so what every reader reads after it is not judged",
            lent, ended
        ));
    }
    if let Some(readers) = unseen_unjudged.or(reads.err()) {
        return unjudged::unjudged(&format!(
            "W4: {READS} reads by each of {readers:?} had the lender unanswered, so \
             whether they show the lend, or its end, is not judged"
        ));
    }
    assert!(
        unseen.is_empty(),
        "W4: every awake computer's read shows the lend after the lender's one round; these \
         did not: {unseen:?}"
    );
    assert!(
        unheard.is_empty(),
        "could not judge: every awake computer heard the lender answer after it stopped \
         lending; these did not: {unheard:?}"
    );
    assert!(
        still.is_empty(),
        "W4: no awake computer's read shows the lend after it stopped and the lender's one \
         round; these did: {still:?}"
    );
}

/// W5: the keeper removes member 1; after the remover's round no awake computer answers member 1: each is unheard or
/// refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 12)]
#[ignore = "run by name by scripts/check.sh: the group of 25, in release"]
async fn a_removed_member_is_answered_by_no_awake_computer_after_the_remover_s_round() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let (_dirs, nodes) = stand_up(GROUP_OF, 0).await;
    let awake = asleep_last(&nodes, ASLEEP_IN_IT).await;
    let (remover, removed) = (0, 1);
    let others: Vec<usize> = (0..GROUP_OF)
        .filter(|&i| awake[i] && i != removed)
        .collect();
    let before = judged_read(&nodes, &awake, removed).await;
    let removal = svrngs_core::Removal {
        person: person(removed),
        joined: None,
    };
    let cut = nodes[remover].rail().commit(GROUP, &removal).unwrap();
    assert!(
        cut.is_ok(),
        "could not judge: the keeper's removal is written: {cut:?}"
    );
    let s = step(&nodes, &awake, &[remover], "remover").await;
    let remover_missed = dials_missed(&s, &awake, remover);
    let after = judged_read(&nodes, &awake, removed).await;
    let lends = after.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
    let u = &lends.unlisted;
    let named =
        |l: &Vec<svrngs_node::node::Named>, i: usize| l.iter().any(|x| x.person == person(i));
    let answered: Vec<usize> = (others.iter().copied())
        .filter(|&i| {
            ![&u.unheard, &u.refused, &u.unanswered, &u.older]
                .iter()
                .any(|l| named(l, i))
        })
        .collect();
    let silent: Vec<usize> = (others.iter().copied())
        .filter(|&i| named(&u.unanswered, i))
        .collect();
    println!(
        "RING {}",
        serde_json::json!({
            "reading": "removal, the group of 25", "members": GROUP_OF, "asleep": ASLEEP_IN_IT,
            "before": judged_json(&before), "step": s, "after": judged_json(&after),
            "answered": answered, "silent": silent,
        })
    );
    close_awake(&nodes, &awake).await;
    if remover_missed && !answered.is_empty() {
        return unjudged::unjudged(&format!(
            "W5: the remover's round reached fewer awake computers than it dialled ({}), and \
             {answered:?} still answer, so whether its one round is enough is not judged",
            s
        ));
    }
    let (Ok((before, _)), Ok(_)) = (before, after) else {
        return unjudged::unjudged(&format!(
            "W5: {READS} reads by the removed member, before or after its removal, each had an \
             awake computer unanswered, so who answers it is not judged"
        ));
    };
    assert_eq!(
        before["answered"],
        others.len(),
        "could not judge: every awake computer answered member 1 before the removal: {before}"
    );
    assert!(
        answered.is_empty(),
        "W5: no awake computer answers a removed member after the remover's one round; these \
         did: {answered:?}"
    );
    assert!(
        silent.is_empty(),
        "could not judge: every awake computer answered the removed member's ask, refusing it; \
         these did not answer at all: {silent:?}"
    );
}

/// The wall clock in Unix seconds.
fn clock() -> i64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .as_secs() as i64
}

/// Alex's rail holding `acts` lines by bo, every tenth a folder change over a hundred paths; folded once.
fn a_journal_of(
    acts: usize,
    dir: &std::path::Path,
) -> (
    svrngs_node::RingRail,
    svrngs_node::Op<svrngs_node::SignedOp>,
) {
    use svrngs_core::{sign_act, Change, ContentHash, Entry, SyncPath};
    let rail = svrngs_node::RingRail::new(dir, Arc::new(signing(1)));
    let people = [("alex", 1u8), ("bo", 2)]
        .map(|(name, k)| (Person::parse(name).unwrap(), vec![actor_of(&signing(k))]));
    rail.set_seed(GROUP, &Roster::new(people.into_iter().collect()))
        .unwrap();
    let (bo, start) = (signing(2), clock() - acts as i64 - 600);
    let mut last: BTreeMap<usize, Entry> = BTreeMap::new();
    let (mut prev, mut batch) = (None::<svrngs_node::Op<svrngs_node::SignedOp>>, Vec::new());
    for i in 0..acts {
        let act = match i % 10 {
            9 => {
                let path = SyncPath::parse(&format!("notes/{}.md", i % 100)).unwrap();
                let base = last.insert(
                    i % 100,
                    Entry {
                        key: actor_of(&bo),
                        seq: i as u64,
                        path: path.clone(),
                    },
                );
                let now = Some((ContentHash::of(&i.to_be_bytes()), 64));
                RailAct::Synced {
                    folder: "Shared".into(),
                    changes: vec![Change { path, now, base }],
                }
            }
            _ => act(i),
        };
        let line = sign_act(
            &bo,
            GROUP,
            start + i as i64,
            i as u64,
            prev.map(|p| p.id),
            act,
            None,
            None,
            None,
        );
        prev = Some(line.clone());
        batch.push(line);
        if batch.len() == 5_000 || i + 1 == acts {
            rail.ingest_all(GROUP, &std::mem::take(&mut batch)).unwrap();
        }
    }
    drop(rail.admission(GROUP).unwrap());
    rail.digest(GROUP).unwrap();
    (rail, prev.unwrap())
}

/// The median seconds over `rounds` of each step an inert act takes, in the order `steps` names them.
fn an_inert_act_at(acts: usize, rounds: usize) -> [f64; 5] {
    let dir = tempfile::tempdir().unwrap();
    let (rail, mut prev) = a_journal_of(acts, dir.path());
    let bo = signing(2);
    let mut took: [Vec<f64>; 5] = Default::default();
    let mut timed = |step: usize, f: &mut dyn FnMut()| {
        let at = Instant::now();
        f();
        took[step].push(at.elapsed().as_secs_f64());
    };
    for i in 0..rounds {
        timed(0, &mut || {
            drop(rail.commit(GROUP, &Batch(vec![act(i)])).unwrap().unwrap())
        });
        let mut read = None;
        timed(1, &mut || read = Some(rail.admission(GROUP).unwrap()));
        timed(2, &mut || drop(rail.digest(GROUP).unwrap()));
        let read = read.unwrap();
        timed(3, &mut || drop(read.layout()));
        drop(read);
        let seq = prev.kind.seq + 1;
        let line = svrngs_core::sign_act(
            &bo,
            GROUP,
            clock(),
            seq,
            Some(prev.id.clone()),
            act(i),
            None,
            None,
            None,
        );
        timed(4, &mut || {
            let took = rail.ingest_all(GROUP, std::slice::from_ref(&line)).unwrap();
            assert_eq!(took, 1);
            drop(rail.admission(GROUP).unwrap());
        });
        prev = line;
    }
    took.map(median)
}

/// **An act that moves no earlier verdict costs the same at any length of record**: at 100,000 within twice 1,000.
#[test]
#[ignore = "an instrument: run in release, `cargo test --release -p svrngs-node --test scale -- --ignored --exact an_inert_act_costs_the_same_at_any_length_of_record`"]
fn an_inert_act_costs_the_same_at_any_length_of_record() {
    let (small, large) = (
        setting("SCALE_SMALL_RECORD", 1_000),
        setting("SCALE_LARGE_RECORD", 100_000),
    );
    let rounds = setting("SCALE_ROUNDS", 41);
    let (at_small, at_large) = (
        an_inert_act_at(small, rounds),
        an_inert_act_at(large, rounds),
    );
    let steps = [
        "commit",
        "admission",
        "digest",
        "layout",
        "a peer's line, read",
    ];
    let mut over = Vec::new();
    for ((step, s), l) in steps.iter().zip(at_small).zip(at_large) {
        println!(
            "{step}: {:.1} us at {small} acts, {:.1} us at {large}",
            s * 1e6,
            l * 1e6
        );
        if l > 2.0 * s {
            over.push(format!("{step} {:.1}x", l / s));
        }
    }
    assert!(
        over.is_empty(),
        "past twice the cost at {small} acts: {}",
        over.join(", ")
    );
}
