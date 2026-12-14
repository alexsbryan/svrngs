//! Removal through the node (U7; DESIGN §6 Removal has one decider): `/v1/removals` and `/v1/handovers` on the record
//! API, three nodes on one wire.
// What only the Unix-only tests here use is unused on Windows (issue #6).
#![cfg_attr(
    windows,
    allow(dead_code, unused_imports, unused_variables, unused_mut)
)]
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/on_wire.rs"]
mod on_wire;
#[path = "common/timing.rs"]
mod timing;
use on_wire::http;

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::Duration;

use tracing_subscriber::layer::SubscriberExt;

use svrngs_node::node::Node;
use svrngs_node::removal::{Outcome, RemovalAsk, ACCEPTS_ROUTE, HANDOVERS_ROUTE, REMOVALS_ROUTE};
use svrngs_node::{actor_of, Person, Roster, SigningKey};

const NS: &str = "trip";

fn signing(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// `seed`'s computer over `dir` on this test's wire, the plant set first.
/// No seed file is written here, so its seed reader answers none.
async fn start(seed: u8, dir: &tempfile::TempDir) -> Node {
    plant();
    on_wire::start(seed, dir.path()).await
}

/// Sam's group: Sam's key (1) its seed, so Sam decides removals.
fn sams() -> Roster {
    Roster::new(
        [(Person::parse("sam").unwrap(), vec![actor_of(&signing(1))])]
            .into_iter()
            .collect(),
    )
}

/// `joining` let in as `person` in `ns` by a link `node` mints: no bare
/// `Admit` counts (release 2).
fn admit(node: &Node, ns: &str, person: &str, joining: u8) {
    svrngs_core::tests_support::let_in_by(ns, &signing(joining), person, |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        node.rail().commit(ns, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
}

/// What the command asks `node` at `route`, and the node's answer.
async fn ask(node: &Node, route: &str, person: &str) -> (u16, Outcome) {
    let answer = http()
        .post(format!("http://{}{route}", node.api_addr()))
        .asked_as_you()
        .json(&RemovalAsk {
            group: NS.into(),
            person: person.into(),
            joined: None,
        })
        .send()
        .await
        .unwrap();
    let status = answer.status().as_u16();
    (status, answer.json().await.unwrap())
}

fn stands(node: &Node, seed: u8) -> bool {
    node.rail()
        .register(NS)
        .unwrap()
        .members
        .contains_key(&actor_of(&signing(seed)))
}

/// Sam, Ana and Bo, each a computer holding the group, Sam's copy the one
/// that admitted the others; each reaches the others on the wire.
async fn three(dirs: &[tempfile::TempDir; 3]) -> [Node; 3] {
    let nodes = [
        start(1, &dirs[0]).await,
        start(2, &dirs[1]).await,
        start(3, &dirs[2]).await,
    ];
    knit(&nodes, NS, &sams(), [("ana", 2), ("bo", 3)]).await;
    nodes
}

/// `nodes` made one group, `ns`: `seed` its seed on every copy, `admitted`
/// admitted on the first's, and the others holding the group by one round
/// each.
async fn knit(nodes: &[Node; 3], ns: &str, seed: &Roster, admitted: [(&str, u8); 2]) {
    for n in nodes {
        n.rail().set_seed(ns, seed).unwrap();
    }
    for (person, k) in admitted {
        admit(&nodes[0], ns, person, k);
    }
    for n in &nodes[1..] {
        tokio::time::timeout(timing::HANG_GUARD, n.round())
            .await
            .expect("a round finishes inside the hang guard");
    }
}

/// **Only the person who decides makes a removal count, and the removed computer is told** (U7 (e)): others' asks are
/// written but stand; Sam's cuts.
#[tokio::test]
async fn the_keeper_removes_and_the_removed_computer_is_told() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [sam, ana, bo] = three(&dirs).await;
    assert!(
        stands(&ana, 3) && stands(&bo, 3),
        "control: bo stands on every copy"
    );

    let (status, asked) = ask(&ana, REMOVALS_ROUTE, "bo").await;
    assert_eq!(status, 200);
    assert_eq!(
        asked,
        Outcome::Asked {
            decides: Some(Person::parse("sam").unwrap())
        }
    );
    assert!(stands(&ana, 3), "Ana's ask cuts nobody");
    // The ask as /v1/groups lists it (register.rs `Removing`): who asked and of whom, by first key, which tells two of
    // one name apart (home-acts.test.mjs).
    let removals = ana.rail().register(NS).unwrap().removals;
    let named: Vec<_> = (removals.iter())
        .map(|r| (r.by_key.as_str(), r.of_key.as_str()))
        .collect();
    assert_eq!(
        named,
        [(
            actor_of(&signing(2)).as_str(),
            actor_of(&signing(3)).as_str()
        )],
        "Ana's ask, by her key and bo's"
    );

    assert_eq!(ask(&sam, REMOVALS_ROUTE, "bo").await, (200, Outcome::Out));
    assert!(!stands(&sam, 3), "Bo is out on Sam's copy");
    let told = tokio::time::timeout(timing::HANG_GUARD, async {
        while stands(&bo, 3) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await;
    assert!(
        told.is_ok(),
        "Bo's computer was told its cut within the hang guard"
    );
    assert!(bo
        .rail()
        .register(NS)
        .unwrap()
        .removed
        .contains_key(&actor_of(&signing(3))));
    // What bo's home page reads of it (surface.rs `Held`, `removed`), which
    // web/tests/pages/home.test.mjs draws as "You are no longer in this group."
    let groups: serde_json::Value = http()
        .get(format!(
            "http://{}{}",
            bo.api_addr(),
            svrngs_node::surface::GROUPS_ROUTE
        ))
        .asked_as_you()
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(groups["groups"][0]["removed"], true, "{groups:#}");
    assert_eq!(ask(&bo, REMOVALS_ROUTE, "ana").await, (409, Outcome::NotIn));
    assert!(stands(&sam, 2), "Ana stands");
}

/// Only Sam can hand on to Ana. After accepting, Ana can remove Sam and serve Bo while Sam is offline (U7).
#[tokio::test]
async fn only_the_keeper_hands_on() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [sam, ana, bo] = three(&dirs).await;
    assert_eq!(
        ask(&ana, HANDOVERS_ROUTE, "ana").await,
        (
            409,
            Outcome::NotDecider {
                decides: Some(Person::parse("sam").unwrap())
            }
        )
    );
    assert_eq!(
        ask(&sam, REMOVALS_ROUTE, "dee").await,
        (409, Outcome::NotInGroup)
    );
    assert_eq!(
        ask(&sam, REMOVALS_ROUTE, "sam").await,
        (409, Outcome::Decides)
    );
    assert_eq!(
        ask(&sam, HANDOVERS_ROUTE, "ana").await,
        (200, Outcome::Offered)
    );
    tokio::time::timeout(timing::HANG_GUARD, ana.round())
        .await
        .expect("a round finishes inside the hang guard");
    // The office passes at Ana's own Accept, on her computer.
    assert_eq!(ask(&ana, ACCEPTS_ROUTE, "").await, (200, Outcome::Taken));
    sam.net().close().await;
    drop(sam);
    assert_eq!(ask(&ana, REMOVALS_ROUTE, "sam").await, (200, Outcome::Out));
    assert!(holds_cut(&bo, 1, Duration::from_secs(5)).await);
    let _send = ana_lends_a_stream(&ana, &dirs[1], &[NS]);
    let _answer = bos_stream_from(&ana).await;
}

/// Whether `node`'s copy holds `seed`'s key cut, within `within`.
async fn holds_cut(node: &Node, seed: u8, within: Duration) -> bool {
    tokio::time::timeout(within, async {
        while !node
            .rail()
            .register(NS)
            .unwrap()
            .removed
            .contains_key(&actor_of(&signing(seed)))
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .is_ok()
}

/// **A removal goes now, not at the next round** (U7 (e); svrn-docs rings/demo/runs/u7/2026-10-11): ask, cut and
/// hand-on arrive in 5 s on a held clock.
#[tokio::test(start_paused = true)]
async fn a_removal_reaches_every_computer_without_waiting_for_a_round() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [sam, ana, _bo] = three(&dirs).await;
    let soon = Duration::from_secs(5);
    // Ana's ask is her first act, so any act of hers held is it.
    let asks = |node: &Node| {
        node.rail()
            .digest(NS)
            .unwrap()
            .get(&actor_of(&signing(2)))
            .is_some()
    };

    assert_eq!(
        ask(&ana, REMOVALS_ROUTE, "bo").await.1,
        Outcome::Asked {
            decides: Some(Person::parse("sam").unwrap())
        }
    );
    let reached = tokio::time::timeout(soon, async {
        while !asks(&sam) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await;
    assert!(
        reached.is_ok(),
        "Ana's ask reached Sam's computer within 5 s"
    );

    assert_eq!(ask(&sam, REMOVALS_ROUTE, "bo").await, (200, Outcome::Out));
    assert!(
        holds_cut(&ana, 3, soon).await,
        "Sam's cut reached Ana's computer within 5 s"
    );

    assert_eq!(
        ask(&sam, HANDOVERS_ROUTE, "ana").await,
        (200, Outcome::Offered)
    );
    let to_ana = |office| matches!(office, svrngs_node::Office::Pending { to, .. } if to == actor_of(&signing(2)));
    let handed = tokio::time::timeout(soon, async {
        while !to_ana(ana.rail().register(NS).unwrap().office) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await;
    assert!(
        handed.is_ok(),
        "Sam's hand-on reached Ana's computer within 5 s"
    );
}

/// `node`'s copy of the group's seed, the file the register reads first.
fn seed_path(node: &Node) -> PathBuf {
    node.rail().group_dir(NS).unwrap().join("roster.json")
}

/// The plant for #123: a layer making the seed unreadable as the core gives the armed thread its hand-on verdict, so
/// the read after the commit fails.
static ARMED: Mutex<Option<(ThreadId, PathBuf)>> = Mutex::new(None);

struct Unreadable;

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Unreadable {
    #[cfg(unix)]
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        use std::os::unix::fs::PermissionsExt;
        struct Message(String);
        impl tracing::field::Visit for Message {
            #[cfg(unix)]
            fn record_debug(&mut self, f: &tracing::field::Field, v: &dyn std::fmt::Debug) {
                if f.name() == "message" {
                    self.0 = format!("{v:?}");
                }
            }
        }
        let mut m = Message(String::new());
        event.record(&mut m);
        if m.0 != "hand-on: the fold's verdict" {
            return;
        }
        match &*ARMED.lock().unwrap() {
            Some((thread, seed)) if *thread == std::thread::current().id() => {
                std::fs::set_permissions(seed, std::fs::Permissions::from_mode(0o000)).unwrap()
            }
            _ => {}
        }
    }
}

/// The plant is the process's one global subscriber: per test with `set_default` it missed the verdict under load
/// (tracing-core 0.1.36 callsite cache).
fn plant() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Unreadable))
            .expect("the plant is the process's one subscriber");
    });
}

/// **A register that cannot be read is said as itself** (#123): Ana's refused hand-on says the register is unreadable,
/// not that nobody decides.
#[cfg(unix)]
#[tokio::test]
async fn an_unreadable_register_is_said_on_a_hand_on() {
    use std::os::unix::fs::PermissionsExt;
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [_sam, ana, _bo] = three(&dirs).await;
    let seed = seed_path(&ana);
    let readable = || std::fs::set_permissions(&seed, std::fs::Permissions::from_mode(0o644));

    *ARMED.lock().unwrap() = Some((std::thread::current().id(), seed.clone()));
    let after = ask(&ana, HANDOVERS_ROUTE, "ana").await;
    *ARMED.lock().unwrap() = None;
    let unread = ana.rail().register(NS).is_err();
    readable().unwrap();
    assert!(
        unread,
        "the plant: Ana's register turned unreadable after the refusal"
    );
    assert_eq!(after, (409, Outcome::NotDeciderUnread));
}

/// #211, a leave outrunning its leaver's last act (svrn-docs rings/demo/runs/leave/2026-10-21/SURVEY.md): no background
/// sync; the test picks what moves.
mod leave_race {
    use super::*;
    use svrngs_core::tests_support::{applied, record, Batch};
    use svrngs_node::removal::{LeaveAsk, LEAVES_ROUTE};

    const NS: &str = "oak";

    /// `seed`'s computer on this test's wire, its background round stopped
    /// at once, so each round is the test's own.
    async fn start(seed: u8, dir: &tempfile::TempDir) -> Node {
        let node = on_wire::start(seed, dir.path()).await;
        node.stop_sync();
        node
    }

    /// Oak: Ana's key (1) its seed, so Ana keeps it; Kim (2) and Bo (3)
    /// admitted by Ana; every copy holding all three, by one round each.
    async fn oak(dirs: &[tempfile::TempDir; 3]) -> [Node; 3] {
        let nodes = [
            start(1, &dirs[0]).await,
            start(2, &dirs[1]).await,
            start(3, &dirs[2]).await,
        ];
        let seed =
            Roster::new([(Person::parse("ana").unwrap(), vec![actor_of(&signing(1))])].into());
        knit(&nodes, NS, &seed, [("kim", 2), ("bo", 3)]).await;
        nodes
    }

    /// `node` writes a money entry, `what`, and the lines it wrote. Sync is
    /// stopped in this fixture, so it remains local until the test rounds.
    fn writes(node: &Node, what: &str) -> Vec<svrngs_node::Op<svrngs_node::SignedOp>> {
        let done = node
            .rail()
            .commit(NS, &Batch(vec![record(what)]))
            .unwrap()
            .unwrap();
        done.lines().to_vec()
    }

    async fn leaves(node: &Node) -> Outcome {
        let answer = http()
            .post(format!("http://{}{LEAVES_ROUTE}", node.api_addr()))
            .asked_as_you()
            .json(&LeaveAsk { group: NS.into() })
            .send()
            .await
            .unwrap();
        let outcome = answer.json().await.unwrap();
        node.round().await;
        outcome
    }

    async fn removes(node: &Node, person: &str) -> Outcome {
        let ask = RemovalAsk {
            group: NS.into(),
            person: person.into(),
            joined: None,
        };
        let answer = http()
            .post(format!("http://{}{REMOVALS_ROUTE}", node.api_addr()))
            .asked_as_you()
            .json(&ask)
            .send()
            .await
            .unwrap();
        let outcome = answer.json().await.unwrap();
        node.round().await;
        outcome
    }

    /// Whether `node`'s copy holds `seed`'s key cut, polled inside the hang guard: the cut was already sent by its
    /// write's wake; load only delays it.
    async fn holds_cut(node: &Node, seed: u8) -> bool {
        let cut = || {
            node.rail()
                .register(NS)
                .unwrap()
                .removed
                .contains_key(&actor_of(&signing(seed)))
        };
        tokio::time::timeout(super::timing::HANG_GUARD, async {
            while !cut() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .is_ok()
    }

    /// Every copy rounds, three times over: each exchange there is to have.
    async fn rounds(nodes: &[&Node]) {
        for _ in 0..3 {
            for n in nodes {
                tokio::time::timeout(super::timing::HANG_GUARD, n.round())
                    .await
                    .expect("a round finishes inside the hang guard");
            }
        }
    }

    /// What a copy's person reads of the record: `GET /v1/rail/log`'s
    /// completeness and each gap's sentence, and the money entries that apply.
    async fn says(name: &str, node: &Node) -> Vec<String> {
        let log: serde_json::Value = http()
            .get(format!(
                "http://{}/v1/rail/log?namespace={NS}",
                node.api_addr()
            ))
            .asked_as_you()
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let gaps: Vec<&str> = (log["gaps"].as_array().unwrap().iter())
            .map(|g| g["message"].as_str().unwrap())
            .collect();
        let entries = applied(&node.rail().admission(NS).unwrap());
        eprintln!(
            "  {name:<4} entries {entries:?}; complete {}; gaps {gaps:?}",
            log["complete"]
        );
        entries
    }

    /// **A leave reaches every copy with the acts it covers** (#211): only the leave's telling can carry Kim's last
    /// unsynced entry (removal.rs `tell`).
    #[tokio::test]
    async fn a_leave_reaches_every_copy_with_the_acts_it_covers() {
        let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
        let [ana, kim, bo] = oak(&dirs).await;
        writes(&kim, "kim-paid");
        rounds(&[&kim]).await;
        writes(&kim, "kim-last");
        assert_eq!(leaves(&kim).await, Outcome::Left);
        assert!(
            holds_cut(&ana, 2).await && holds_cut(&bo, 2).await,
            "the leave reached both"
        );
        rounds(&[&ana, &bo, &kim]).await;
        eprintln!("after Kim's leave and three rounds of every computer:");
        let kims = says("Kim", &kim).await;
        let (anas, bos) = (says("Ana", &ana).await, says("Bo", &bo).await);
        assert_eq!(kims, ["kim-paid", "kim-last"], "control: Kim's copy");
        assert_eq!(anas, kims, "Ana's copy agrees with Kim's");
        assert_eq!(bos, kims, "Bo's copy agrees with Kim's");
    }

    /// **It heals when a standing copy holds the act** (passes before #211's fix and after): after Ana's round with Bo,
    /// Ana's copy agrees with Kim's.
    #[tokio::test]
    async fn a_leave_heals_where_a_standing_copy_holds_its_last_act() {
        let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
        let [ana, kim, bo] = oak(&dirs).await;
        writes(&kim, "kim-paid");
        rounds(&[&kim]).await;
        let last = writes(&kim, "kim-last");
        bo.rail().ingest_all(NS, &last).unwrap();
        assert_eq!(leaves(&kim).await, Outcome::Left);
        assert!(holds_cut(&ana, 2).await, "the leave reached Ana");
        rounds(&[&ana]).await;
        eprintln!("after Ana's round with Bo:");
        assert_eq!(says("Ana", &ana).await, ["kim-paid", "kim-last"]);
        assert_eq!(says("Kim", &kim).await, ["kim-paid", "kim-last"]);
    }

    /// **A keeper's removal carries what it names**: Bo gets the cut and what it names together; an entry above the cut
    /// counts nowhere. Copies agree.
    #[tokio::test]
    async fn a_keepers_removal_reaches_every_copy_with_what_it_names() {
        let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
        let [ana, kim, bo] = oak(&dirs).await;
        let seen = writes(&kim, "kim-seen");
        ana.rail().ingest_all(NS, &seen).unwrap();
        writes(&kim, "kim-unseen");
        assert_eq!(removes(&ana, "kim").await, Outcome::Out);
        assert!(
            holds_cut(&bo, 2).await && holds_cut(&kim, 2).await,
            "the cut reached both"
        );
        rounds(&[&ana, &bo, &kim]).await;
        eprintln!("after Ana removed Kim and three rounds of every computer:");
        for (name, node) in [("Ana", &ana), ("Bo", &bo), ("Kim", &kim)] {
            assert_eq!(says(name, node).await, ["kim-seen"], "{name}'s copy");
        }
    }

    /// **The leaver's computer takes nothing more of the group** (#211; LEAVING.md §3.4): Kim's copy must not keep acts
    /// from her tell's answers.
    #[tokio::test]
    async fn a_leave_takes_nothing_more_of_the_group() {
        let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
        let [ana, kim, bo] = oak(&dirs).await;
        writes(&kim, "kim-last");
        writes(&bo, "bo-unsent");
        assert_eq!(leaves(&kim).await, Outcome::Left);
        assert!(
            holds_cut(&ana, 2).await && holds_cut(&bo, 2).await,
            "the leave reached both"
        );
        eprintln!("after Kim's leave:");
        assert_eq!(
            says("Kim", &kim).await,
            ["kim-last"],
            "Kim's copy takes nothing of Bo's"
        );
        assert_eq!(says("Ana", &ana).await, ["kim-last"]);
        assert_eq!(says("Bo", &bo).await, ["kim-last", "bo-unsent"]);
    }

    /// **A person's other computer is told the leave of its signing key** (#179, #211): told through the signer's
    /// highest `Remove`, both keys cut.
    #[tokio::test]
    async fn a_persons_other_computer_is_told_the_signing_keys_leave() {
        let dirs = [(); 4].map(|_| tempfile::tempdir().unwrap());
        let mut nodes = Vec::new();
        for (i, dir) in dirs.iter().enumerate() {
            nodes.push(start(i as u8 + 1, dir).await);
        }
        // Kim's two keys are one person's, as a seed row's keys are.
        let kim = vec![actor_of(&signing(2)), actor_of(&signing(4))];
        let ana = vec![actor_of(&signing(1))];
        let rows = [("ana", ana), ("kim", kim)].map(|(p, k)| (Person::parse(p).unwrap(), k));
        for n in &nodes {
            n.rail()
                .set_seed(NS, &Roster::new(rows.clone().into()))
                .unwrap();
        }
        admit(&nodes[0], NS, "bo", 3);
        // Kim's first computer (index 1) never reaches her second (3).
        on_wire::part(&nodes[1], &nodes[3]);
        for n in &nodes[1..] {
            tokio::time::timeout(super::timing::HANG_GUARD, n.round())
                .await
                .expect("a round finishes inside the hang guard");
        }
        let (ana, kim, other) = (&nodes[0], &nodes[1], &nodes[3]);
        assert_eq!(leaves(kim).await, Outcome::Left);
        assert!(
            holds_cut(ana, 2).await && holds_cut(ana, 4).await,
            "the leave reached Ana"
        );
        let cut = |seed| {
            other
                .rail()
                .register(NS)
                .unwrap()
                .removed
                .contains_key(&actor_of(&signing(seed)))
        };
        // Read once each other computer's round has ended past the leave, so no wait judges it: the second holds the
        // cut only by its own ask.
        let mut rounds = Vec::new();
        for n in [kim, ana, &nodes[2]] {
            let round = tokio::time::timeout(super::timing::HANG_GUARD, n.round());
            rounds.push(round.await.expect("a round finishes inside the hang guard"));
        }
        assert!(
            !cut(4),
            "the second computer is not told before it asks; the others' rounds: {rounds:?}"
        );
        tokio::time::timeout(super::timing::HANG_GUARD, other.round())
            .await
            .expect("a round finishes inside the hang guard");
        assert!(cut(4), "the second computer reads itself out");
        assert!(cut(2), "and the key that signed the leave");
    }
}

/// Bo's computer's call for the board's database in [`NS`] at `to`'s
/// `/internal/ring/state`, dialled on the members' protocol: its status.
async fn state_as_bo(to: &Node) -> u16 {
    let bridge = on_wire::bridge_as(&signing(3), to, svrngs_core::alpn::Alpn::Member).await;
    let call = ((NS, "board"), svrngs_db::Call::default());
    let body = postcard::to_allocvec(&call).unwrap();
    let url = format!("http://{}/internal/ring/state", bridge.local_addr());
    http()
        .post(url)
        .body(body)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

/// **A removed computer is refused an app's database** (APP_STATE.md §7, invariant 6): once cut, Bo is refused 403 and
/// nothing it sends is taken.
#[tokio::test]
async fn a_removed_computer_is_refused_an_app_s_database() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [sam, _ana, bo] = three(&dirs).await;
    assert_eq!(state_as_bo(&sam).await, 404, "served while Bo stands");
    assert_eq!(ask(&sam, REMOVALS_ROUTE, "bo").await, (200, Outcome::Out));
    assert!(!stands(&sam, 3), "Bo is out on Sam's copy");
    assert_eq!(state_as_bo(&sam).await, 403, "refused once cut");
    drop(bo);
}

/// A port Ana's streaming service answers at on the wire; none is bound.
const SHELF: u16 = 9002;

/// Ana's service says `hello` and waits for a signal to send more bytes.
fn ana_lends_a_stream(
    ana: &Node,
    dir: &tempfile::TempDir,
    groups: &[&str],
) -> tokio::sync::watch::Sender<bool> {
    let at = svrngs_node::lend::lends_dir(dir.path());
    std::fs::create_dir_all(&at).unwrap();
    let body = serde_json::json!({
        "port": SHELF, "kind": "app", "groups": groups,
        "approved": svrngs_node::node::approved(),
    });
    std::fs::write(at.join("shelf.json"), body.to_string()).unwrap();
    on_wire::reads(
        ana,
        SHELF,
        Ok((
            svrngs_node::node::answering().read,
            svrngs_node::binding::Took::Waiting,
        )),
    );
    let (send, receive) = tokio::sync::watch::channel(false);
    on_wire::serve(ana, SHELF, move |mut sock| {
        let mut next = receive.clone();
        async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut head, mut byte) = (Vec::new(), [0u8; 1]);
            while !head.ends_with(b"\r\n\r\n") {
                if sock.read(&mut byte).await.map_or(true, |n| n == 0) {
                    return;
                }
                head.push(byte[0]);
            }
            let open = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n";
            let _ = sock.write_all(open).await;
            if next.wait_for(|&ready| ready).await.is_ok() {
                let _ = sock.write_all(b"5\r\nagain\r\n").await;
            }
            std::future::pending::<()>().await;
        }
    });
    send
}

/// Bo's computer's open answer from Ana's `shelf`, dialled on the members' protocol, its first chunk read.
async fn bos_stream_from(ana: &Node) -> axum::body::Body {
    use http_body_util::BodyExt;
    let bridge = on_wire::bridge_as(&signing(3), ana, svrngs_core::alpn::Alpn::Member).await;
    let asked = "GET /lend/shelf/stream HTTP/1.1\r\nHost: local\r\n\r\n";
    let held = on_wire::raw_held(bridge.local_addr(), asked).await;
    let (head, mut body) = held.expect("let in");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let first = tokio::time::timeout(timing::HANG_GUARD, body.frame()).await;
    let first = first.expect("the stream starts").unwrap().unwrap();
    assert_eq!(first.into_data().unwrap(), "hello");
    body
}

/// **A removed member's open stream on another's lend is cut** (door.rs `withdrawn`): within a sweep of the lender's
/// copy holding it.
#[tokio::test(start_paused = true)]
async fn a_removed_members_open_stream_on_another_members_lend_is_cut() {
    use http_body_util::BodyExt;
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let [sam, ana, _bo] = three(&dirs).await;
    let _send = ana_lends_a_stream(&ana, &dirs[1], &[NS]);
    let mut stream = bos_stream_from(&ana).await;

    assert_eq!(ask(&sam, REMOVALS_ROUTE, "bo").await, (200, Outcome::Out));
    assert!(
        holds_cut(&ana, 3, Duration::from_secs(5)).await,
        "Sam's cut reached Ana's computer within 5 s"
    );
    let held = tokio::time::Instant::now();
    let ended = tokio::time::timeout(timing::HANG_GUARD, async {
        while let Some(Ok(_)) = stream.frame().await {}
    })
    .await;
    assert!(ended.is_ok(), "Bo's answer carries on past the hang guard");
    let took = held.elapsed();
    assert!(
        took <= Duration::from_secs(1),
        "cut {took:?} after Ana's copy held the removal, past the door's 1 s sweep"
    );
}

/// Plant: leave the second group off the lend's audience.
#[tokio::test(start_paused = true)]
async fn a_second_group_preserves_the_open_stream_after_removal_from_the_first() {
    use http_body_util::BodyExt;
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let nodes = three(&dirs).await;
    let other = "club";
    knit(&nodes, other, &sams(), [("ana", 2), ("bo", 3)]).await;
    let [sam, ana, _bo] = nodes;
    let send = ana_lends_a_stream(&ana, &dirs[1], &[NS, other]);
    let mut stream = bos_stream_from(&ana).await;

    assert_eq!(ask(&sam, REMOVALS_ROUTE, "bo").await, (200, Outcome::Out));
    assert!(holds_cut(&ana, 3, Duration::from_secs(5)).await);
    assert!(ana
        .rail()
        .register(other)
        .unwrap()
        .members
        .contains_key(&actor_of(&signing(3))));
    tokio::time::sleep(Duration::from_secs(2)).await;
    send.send(true).unwrap();
    let frame = tokio::time::timeout(timing::HANG_GUARD, stream.frame())
        .await
        .expect("the second group still permits service bytes")
        .expect("the open answer still has a body")
        .unwrap();
    assert_eq!(frame.into_data().unwrap(), "again");
    send.send(false).unwrap();
    let _reconnected = bos_stream_from(&ana).await;
}
