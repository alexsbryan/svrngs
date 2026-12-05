#![allow(clippy::disallowed_methods, reason = "a test dials what it runs")]
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A TCP port is lent (give-tcp; svrn-docs rings/current/GIVE.md §6): Sam
//! runs `svrngs share <port> --tcp --kind echo`, and a program on Alex's
//! computer connects to a listener there and hears the lent port answer,
//! each connection one stream on the one connection Alex's computer keeps
//! to Sam's for the lend, between two nodes on 127.0.0.1, no relay. Two
//! connections at once are two streams: one stalled holds back neither the
//! other nor the record's sync. A half-close crosses, so a program that
//! answers at the end of what it is sent answers. What is refused, and why:
//! a key standing in no group Sam's computer holds is closed at the
//! connection, as on every protocol a member speaks, since a raw port
//! carries no pass; and a person past the lend's limit is told so, the
//! limit counting people, so one person's two connections are one; and a
//! person removed with a connection open is cut by Sam's computer within
//! seconds, since the member's own computer may not cut itself (give-cut).

#[path = "common/made.rs"]
mod made;
#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;
use std::net::SocketAddr;
use std::time::Duration;

use svrngs::cli::{self, Said, Verb};
use svrngs::group::{self, Name, Seed};
use svrngs::share::{self, ShareRefusal};
use svrngs_node::door::tcp::{self, Carried, Unopened};
use svrngs_node::door::unix_now;
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, RelayConfig};
use svrngs_node::lend::{Back, Lend, Raw, Source};
use svrngs_node::link::Link;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, SigningKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::timeout;

fn no_relay() -> RelayConfig {
    RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    }
}

fn name(s: &str) -> Name {
    Name::parse(s).unwrap()
}

struct Computer {
    node: Node,
    key: SigningKey,
    dir: tempfile::TempDir,
}

async fn computer(seed: u8) -> Computer {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[seed; 32]);
    let node = Node::start(
        dir.path().to_path_buf(),
        key.clone(),
        &no_relay(),
        group::seed_text,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .expect("a node starts");
    Computer { node, key, dir }
}

/// Where `node` is reached on 127.0.0.1.
fn at(node: &Node) -> EndpointAddr {
    let mut addr = EndpointAddr::new(node.endpoint().id());
    for mut a in node.endpoint().bound_sockets() {
        if a.ip().is_unspecified() {
            a.set_ip(
                if a.is_ipv4() { "127.0.0.1" } else { "::1" }
                    .parse()
                    .unwrap(),
            );
        }
        addr = addr.with_ip_addr(a);
    }
    addr
}

/// Sam makes house, and each of `joiners` is let in by Sam's link.
async fn house(joiners: &[(u8, &str)]) -> (Computer, Vec<Computer>, Seed) {
    let sam = computer(1).await;
    let made = made::new_group(&sam.node, name("house"), name("Sam"), None, &[]);
    let (seed, printed) = made.await.expect("Sam makes house");
    let mut them = Vec::new();
    for (n, who) in joiners {
        them.push(let_in(&sam, *n, &printed.client, who).await);
    }
    (sam, them, seed)
}

/// A computer of `seed` let in by `client`, a link Sam's computer printed,
/// as `who`.
async fn let_in(sam: &Computer, seed: u8, client: &str, who: &str) -> Computer {
    let c = computer(seed).await;
    let book = MemoryLookup::new();
    book.add_endpoint_info(at(&sam.node));
    c.node.endpoint().address_lookup().unwrap().add(book);
    let link = Link::parse(client).unwrap();
    let joined = made::join_group(&c.node, &link, &name(who)).await;
    joined.unwrap_or_else(|e| panic!("{who} is let in: {e:?}"));
    c
}

/// Sam's other computer, let in by a link for Sam's devices: it stands in
/// the house as Sam, by Sam's first key.
async fn sams_other(sam: &Computer) -> Computer {
    let linked = made::link_to(&sam.node, "house", None, true, &[]).await;
    let (_, printed, _) = linked.expect("Sam's computer makes a link for Sam's devices");
    let_in(sam, 4, &printed.client, "whoever").await
}

/// A program on Sam's computer that answers each connection with what it
/// is sent, as it comes, and closes its side once the other closes theirs.
async fn echo() -> u16 {
    serve(|mut c: TcpStream| async move {
        let (mut from, mut to) = c.split();
        let _ = tokio::io::copy(&mut from, &mut to).await;
        let _ = to.shutdown().await;
    })
    .await
}

/// A program on Sam's computer that answers only once the other side has
/// closed theirs: how many bytes it was sent.
async fn counts_at_the_end() -> u16 {
    serve(|mut c: TcpStream| async move {
        let mut all = Vec::new();
        let _ = c.read_to_end(&mut all).await;
        let _ = c.write_all(format!("{} bytes", all.len()).as_bytes()).await;
        let _ = c.shutdown().await;
    })
    .await
}

async fn serve<F, Fut>(each: F) -> u16
where
    F: Fn(TcpStream) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((c, from)) = listener.accept().await {
            assert!(
                from.ip().is_loopback(),
                "the door connects from 127.0.0.1: {from}"
            );
            tokio::spawn(each(c));
        }
    });
    port
}

/// `svrngs share <port> --tcp --kind echo [args]` on Sam's computer, as the
/// command parses and declares it.
fn share_tcp(sam: &Computer, port: u16, args: &[&str]) -> Lend {
    let argv = [
        "svrngs",
        "share",
        &port.to_string(),
        "--tcp",
        "--kind",
        "echo",
    ];
    let argv = argv.iter().chain(args).map(|s| s.to_string());
    let groups = ["--group", "house"].iter().map(|s| s.to_string());
    let Ok(Verb::Share(mut asked, named, _, _, _)) = cli::parse(argv.chain(groups)) else {
        panic!("share --tcp parses");
    };
    asked.audience = cli::audience_of(sam.dir.path(), &named).unwrap().0;
    assert_eq!(asked.raw, Some(Raw::Tcp));
    // A TCP port answers a connection, so it is lent only when one does.
    let unanswered = share::approve(
        (asked.port, Raw::Tcp),
        svrngs_node::uid::answering(Raw::Tcp, 1, None),
        None,
        None,
    );
    assert!(
        matches!(unanswered, Err(ShareRefusal::NothingListens(_))),
        "a TCP port nothing listens on is refused: {unanswered:?}"
    );
    let mut lend = share::lend_of(&asked, share::well_known_kind(asked.port), "")
        .expect("a TCP port and its kind");
    let read = svrngs_node::uid::answering(Raw::Tcp, port, None);
    lend.terms.approved = Some(
        share::approve((asked.port, Raw::Tcp), read, None, None)
            .expect("this test's echo")
            .0,
    );
    assert_eq!(lend.source, Source::Raw(Raw::Tcp, asked.port));
    svrngs_node::node::approve(&mut lend);
    svrngs_node::lend::declare(sam.dir.path(), &lend, None).unwrap();
    lend
}

/// Alex's (or Dee's) computer opens Sam's lend, a listener on 127.0.0.1 its
/// programs connect to.
async fn open(
    who: &Computer,
    sam: &Computer,
    lend: &Lend,
) -> (Result<Carried, Unopened>, SocketAddr) {
    let local = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = local.local_addr().unwrap();
    let carried = tcp::carried(who.node.net(), at(&sam.node), &lend.name, local).await;
    (carried, addr)
}

/// A program's connection writing `said` and reading as many bytes back,
/// inside the hang guard (common/timing.rs).
async fn asks(program: &mut TcpStream, said: &[u8]) -> Option<Vec<u8>> {
    program.write_all(said).await.ok()?;
    let mut heard = vec![0; said.len()];
    let read = timeout(timing::HANG_GUARD, program.read_exact(&mut heard));
    read.await.ok()?.ok()?;
    Some(heard)
}

#[tokio::test(flavor = "multi_thread")]
async fn share_tcp_lends_a_port_and_a_member_s_bytes_come_back() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let port = echo().await;
    let lend = share_tcp(&sam, port, &[]);
    let said = Said::Shared {
        open: "House".into(),
        lend: Box::new(lend.clone()),
        answers: Vec::new(),
        secret: false,
        accounts: None,
        client: None,
        issuer: None,
        terms: Some(Default::default()),
    };
    let said = said.to_string();
    assert!(
        said.contains(&format!("You lend echo (TCP port {port})")),
        "{said}"
    );

    let (carried, local) = open(&them[0], &sam, &lend).await;
    let _carried = carried.expect("Alex's computer opens Sam's echo");
    let mut program = TcpStream::connect(local).await.unwrap();
    let heard = asks(&mut program, b"hello from Alex").await;
    assert_eq!(heard.as_deref(), Some(&b"hello from Alex"[..]));
}

#[tokio::test(flavor = "multi_thread")]
async fn one_stalled_connection_holds_back_neither_the_other_nor_the_record() {
    let (sam, them, seed) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let alex = &them[0];
    let (carried, local) = open(alex, &sam, &lend).await;
    let _carried = carried.expect("Alex's computer opens Sam's echo");

    // One program writes without end and reads none of what comes back, so
    // its connection stalls end to end, whatever the buffers on the way
    // hold: it ends only if a write fails. A flood of 32 MiB was no more
    // than one socket's receive buffer where tcp_rmem's most is 32 MiB (the
    // Fedora box, 2026-12-04, lane-3f82e847: "the flood stalls" failed).
    let mut stalled = TcpStream::connect(local).await.unwrap();
    let flood = tokio::spawn(async move {
        let chunk = vec![7u8; 64 * 1024];
        while stalled.write_all(&chunk).await.is_ok() {}
        stalled
    });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        !flood.is_finished(),
        "the flood stalls: it is read by nobody"
    );

    // A second program's connection, at the same time, is answered.
    let mut other = TcpStream::connect(local).await.unwrap();
    let heard = asks(&mut other, b"still here").await;
    assert_eq!(
        heard.as_deref(),
        Some(&b"still here"[..]),
        "a second connection is its own stream, not held back by the first"
    );
    // And the record still syncs between the two computers.
    let (group, sam_at) = (seed.id(), at(&sam.node));
    let synced = timeout(
        timing::HANG_GUARD,
        alex.node.host().sync_with(&group, &sam_at),
    );
    let synced = synced.await.expect("the record syncs");
    assert!(synced.stop.is_none(), "the record syncs: {:?}", synced.stop);
    assert!(!flood.is_finished(), "the flood is still stalled");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_half_close_is_carried() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, counts_at_the_end().await, &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let _carried = carried.expect("Alex's computer opens Sam's counter");
    let mut program = TcpStream::connect(local).await.unwrap();
    program.write_all(&[1; 100_000]).await.unwrap();
    // The program closes its side and still reads: the lent port answers
    // only once that close reaches it, and closes its own after.
    program.shutdown().await.unwrap();
    let mut heard = Vec::new();
    let read = timeout(timing::HANG_GUARD, program.read_to_end(&mut heard));
    read.await.expect("the answer and its close come").unwrap();
    assert_eq!(String::from_utf8_lossy(&heard), "100000 bytes");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_standing_in_no_group_here_is_refused() {
    let (sam, _, _) = house(&[]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let stranger = computer(9).await;
    let (carried, _) = open(&stranger, &sam, &lend).await;
    assert!(
        matches!(carried, Err(Unopened::NotAdmitted)),
        "a key standing in no group Sam's computer holds is refused: {:?}",
        carried.err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_counts_people_across_connections() {
    let (sam, them, _) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let lend = share_tcp(&sam, echo().await, &["--limit", "1"]);
    let (alex, dee) = (&them[0], &them[1]);

    // Two programs on Alex's computer are two connections and one person.
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let _alex = carried.expect("Alex's computer opens Sam's echo");
    let mut one = TcpStream::connect(alex_s).await.unwrap();
    let mut two = TcpStream::connect(alex_s).await.unwrap();
    assert_eq!(asks(&mut one, b"one").await.as_deref(), Some(&b"one"[..]));
    assert_eq!(asks(&mut two, b"two").await.as_deref(), Some(&b"two"[..]));

    // Dee is a second person, past a limit of one: told so, and closed.
    let (carried, local) = open(dee, &sam, &lend).await;
    let (mut told, _dee) =
        carried.expect("Dee's computer opens it; a connection is what is counted");
    let mut theirs = TcpStream::connect(local).await.unwrap();
    let _ = theirs.write_all(b"dee").await;
    let mut heard = Vec::new();
    let read = timeout(timing::HANG_GUARD, theirs.read_to_end(&mut heard));
    let _ = read.await.expect("Dee's connection is closed");
    assert!(heard.is_empty(), "Dee's bytes are carried past the limit");
    let told = timeout(timing::HANG_GUARD, told.recv()).await;
    let told = told.expect("Dee is told").expect("the lender's words");
    assert!(
        told.starts_with("echo is lent to 1 person at once, and 1 is using it now"),
        "{told}"
    );
    // Alex's connections still cross.
    assert_eq!(
        asks(&mut one, b"again").await.as_deref(),
        Some(&b"again"[..])
    );
}

/// Sam's computer removes `who` from the group they stand in there: the
/// cut `svrngs remove` makes, written on Sam's record.
fn remove(sam: &Computer, who: &Computer) {
    let rail = sam.node.rail();
    let (group, member) = rail
        .standing_anywhere(&actor_of(&who.key))
        .expect("they stand");
    let cut = svrngs_core::Removal {
        person: member.person,
        joined: None,
    };
    rail.commit(&group, &cut).unwrap().unwrap();
}

/// **A member no longer standing is cut** (give-cut). Alex and Dee each
/// have a connection open on Sam's echo. Sam removes Alex, and within a few
/// seconds Sam's computer closes Alex's: Alex's program reads its end.
/// Dee, still standing, keeps theirs through the same window. Alex's side
/// is the door's own member half, not Play, so it is Sam's computer that
/// cuts: a removal says nothing new reaches the person, and an open
/// connection would otherwise run until it closes. Planted: the lender's
/// sweep that asks standing again, skipped.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_no_longer_standing_is_cut() {
    let (sam, them, _) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let (alex, dee) = (&them[0], &them[1]);
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let _alex = carried.expect("Alex's computer opens Sam's echo");
    let (carried, dee_s) = open(dee, &sam, &lend).await;
    let _dee = carried.expect("Dee's computer opens Sam's echo");
    let mut alexs = TcpStream::connect(alex_s).await.unwrap();
    let mut dees = TcpStream::connect(dee_s).await.unwrap();
    assert_eq!(
        asks(&mut alexs, b"alex").await.as_deref(),
        Some(&b"alex"[..])
    );
    assert_eq!(asks(&mut dees, b"dee").await.as_deref(), Some(&b"dee"[..]));

    let began = std::time::Instant::now();
    remove(&sam, alex);
    let mut rest = Vec::new();
    let ended = timeout(timing::HANG_GUARD, alexs.read_to_end(&mut rest)).await;
    assert!(
        ended.is_ok(),
        "Alex, removed, still has a connection open past the hang guard"
    );
    // How soon is a reading against the door's 2 s (common/timing.rs).
    timing::timing("cut-removed", began.elapsed(), Some(Duration::from_secs(2)));
    assert!(
        rest.is_empty(),
        "Alex hears {} bytes after the cut",
        rest.len()
    );
    assert_eq!(
        asks(&mut dees, b"still").await.as_deref(),
        Some(&b"still"[..]),
        "Dee, still standing, keeps their connection through the same window"
    );
}

/// **A port taken from a group is cut, and no other** (LENDING_SCOPE
/// §"Enforcement and disclosure" 2). Alex has a connection open on Sam's
/// echo and one on Sam's other, both lent to the house. Sam lends echo to
/// no group (`[]`, paused): Sam's computer closes Alex's echo, how soon
/// a `TIMING` reading against two seconds, read to its end, while Alex's other carries on. Planted:
/// the sweep asking the lend as it was opened, not as it is declared now.
#[tokio::test(flavor = "multi_thread")]
#[expect(
    clippy::disallowed_methods,
    reason = "the test's stopwatch, for the bound it reports"
)]
async fn a_port_its_group_is_taken_from_is_cut_and_no_other() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let echoes = share_tcp(&sam, echo().await, &[]);
    let other = share_tcp(&sam, echo().await, &["--name", "other"]);
    let alex = &them[0];
    let (carried, at_echo) = open(alex, &sam, &echoes).await;
    let _echo = carried.expect("Alex's computer opens Sam's echo");
    let (carried, at_other) = open(alex, &sam, &other).await;
    let _other = carried.expect("Alex's computer opens Sam's other");
    let mut e = TcpStream::connect(at_echo).await.unwrap();
    let mut o = TcpStream::connect(at_other).await.unwrap();
    assert_eq!(asks(&mut e, b"one").await.as_deref(), Some(&b"one"[..]));
    assert_eq!(asks(&mut o, b"one").await.as_deref(), Some(&b"one"[..]));

    let began = std::time::Instant::now();
    let paused = svrngs_node::lend::set_audience(sam.dir.path(), &echoes.name, Vec::new());
    assert!(paused.unwrap());
    let mut rest = Vec::new();
    let ended = timeout(timing::HANG_GUARD, e.read_to_end(&mut rest)).await;
    assert!(
        ended.is_ok(),
        "echo is still open past the hang guard after its group was taken away"
    );
    // How soon is a reading against the door's 2 s (common/timing.rs).
    timing::timing(
        "cut-group-taken-away",
        began.elapsed(),
        Some(Duration::from_secs(2)),
    );
    let still = asks(&mut o, b"two").await;
    assert_eq!(still.as_deref(), Some(&b"two"[..]), "other carries on");
}

/// **A raw TCP lend's port answered by another socket than its lender
/// approved is held** (SHARE_BINDING §5.2, §5.7): Sam's echo runs here; its
/// lend approved for another socket, Alex's connection is told so in Sam's
/// words and closed, its bytes carried nowhere; approved again as it
/// answers, it crosses. Read by this computer's own reader (svrngs-node
/// uid.rs), so it passes only with it right. Planted, watched failing: the
/// held connection carried anyway (the echo answered).
#[tokio::test(flavor = "multi_thread")]
async fn a_port_answered_by_another_socket_than_its_lender_approved_is_held() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let approved = lend.terms.approved.clone();
    let mut other = approved.clone().unwrap();
    other.sockets = [1].into();
    other.processes = [(1, 1)].into();
    let recorded =
        |a| svrngs_node::lend::mutate(sam.dir.path(), &lend.name, |l| l.terms.approved = Some(a));
    assert_eq!(recorded(other).ok(), Some(true));
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let mut theirs = TcpStream::connect(local).await.unwrap();
    let _ = theirs.write_all(b"held").await;
    let mut heard = Vec::new();
    let read = timeout(timing::HANG_GUARD, theirs.read_to_end(&mut heard));
    let _ = read.await.expect("the connection is closed");
    assert!(
        heard.is_empty(),
        "carried to another account's program: {heard:?}"
    );
    let told = timeout(timing::HANG_GUARD, told.recv()).await;
    let told = told.expect("told").expect("the lender's words");
    let words = "echo is closed for now: a program Sam didn’t choose was on its port";
    assert!(told.contains(words), "{told}");
    assert_eq!(recorded(approved.unwrap()).ok(), Some(true));
    let mut ours = TcpStream::connect(local).await.unwrap();
    assert_eq!(
        asks(&mut ours, b"ours").await.as_deref(),
        Some(&b"ours"[..])
    );
}

/// Sam holds `lend`, using it until `back`, the hold begun `ago` seconds
/// since, as `svrngs mine` keeps it; with no `back`, Sam is done.
fn hold(sam: &Computer, lend: &Lend, back: Option<Back>, ago: i64) {
    let dir = sam.dir.path();
    assert!(svrngs_node::lend::keep_mine(dir, &lend.name, None, 0).unwrap());
    if back.is_some() {
        let now = unix_now().expect("a clock") - ago;
        assert!(svrngs_node::lend::keep_mine(dir, &lend.name, back, now).unwrap());
    }
}

/// A new connection to `local` refused: closed with nothing carried back,
/// and the lender's words for it, told. The waits guard a hang, never the
/// claim.
async fn refused(local: SocketAddr, told: &mut mpsc::UnboundedReceiver<String>) -> String {
    let mut theirs = TcpStream::connect(local).await.unwrap();
    let _ = theirs.write_all(b"waits").await;
    let said = timeout(Duration::from_secs(60), told.recv()).await;
    let said = said.expect("told why").expect("the lender's words");
    let mut heard = Vec::new();
    let read = timeout(Duration::from_secs(60), theirs.read_to_end(&mut heard));
    let _ = read.await.expect("the refused connection is closed");
    assert!(heard.is_empty(), "carried while it should wait: {heard:?}");
    said
}

/// **Held whole, a member's new connection waits, told why** (LENDER_HOLD
/// §3.3-3.4, door/udp.rs `admitted`): echo, lent with no limit, is Sam's
/// alone while Sam uses it; Alex's new connection is closed, nothing
/// carried, and Alex is told what the raw door says, a member told nothing
/// of a link, at any age of the hold. Planted, watched failing: a lock
/// counted as no hold (carried), the raw door's refusal said as
/// `LENDS_NOTHING` (the words), and the hold, begun past `WINDOW`, closing
/// Alex's connection at the door (`NotAdmitted`).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_a_members_new_connection_waits_told_why() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    hold(&sam, &lend, Some(Back::Done), 31);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo; a connection waits");
    assert_eq!(
        refused(local, &mut told).await,
        "Sam is using echo until they’re done. Try again later."
    );
}

/// **Held whole, a connection already open is cut once its grace has
/// passed** (LENDER_HOLD §3.4, door/tcp.rs `held_past`): a hold just begun
/// leaves Alex's connection carrying through two sweeps; the hold written
/// as begun 31 s ago, past `WINDOW`, Sam's computer closes it, read to its
/// end, and a new connection is refused in the hold's words, the lend
/// still open. Planted, watched failing: the grace not counted (the young
/// hold cuts), and the sweep not asking the hold (never cut).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_an_open_connection_is_cut_past_its_grace() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let mut alexs = TcpStream::connect(local).await.unwrap();
    assert_eq!(asks(&mut alexs, b"one").await.as_deref(), Some(&b"one"[..]));

    hold(&sam, &lend, Some(Back::Done), 0);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        asks(&mut alexs, b"young").await.as_deref(),
        Some(&b"young"[..]),
        "a hold just begun cuts an open connection"
    );

    hold(&sam, &lend, Some(Back::Done), 31);
    // The claim is that it is cut, not how soon: the wait guards a hang.
    let mut rest = Vec::new();
    let ended = timeout(Duration::from_secs(60), alexs.read_to_end(&mut rest)).await;
    assert!(
        ended.is_ok(),
        "past its grace, Alex's connection is still open"
    );
    assert!(
        rest.is_empty(),
        "Alex hears {} bytes after the cut",
        rest.len()
    );
    assert_eq!(
        refused(local, &mut told).await,
        "Sam is using echo until they’re done. Try again later."
    );
}

/// **Held whole, the lender's own computer is let in** (LENDER_HOLD §3.2):
/// Sam's other computer, which stands as Sam, is answered while Alex waits.
/// Planted, watched failing: `lenders_own` asked as no one (Sam's other
/// computer waits).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_the_lenders_own_computer_is_let_in() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let other = sams_other(&sam).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    hold(&sam, &lend, Some(Back::Done), 0);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let _ = refused(local, &mut told).await;
    let (carried, local) = open(&other, &sam, &lend).await;
    let _own = carried.expect("Sam's other computer opens echo");
    let mut own = TcpStream::connect(local).await.unwrap();
    let heard = asks(&mut own, b"mine").await;
    assert_eq!(heard.as_deref(), Some(&b"mine"[..]), "Sam's own is let in");
}

/// **Held with a limit of 2, Sam keeps one place** (LENDER_HOLD §3.3):
/// Alex's connection, open before, carries on past the hold's grace; Dee,
/// past the one place left, is told Sam is using one. Planted, watched
/// failing: the grace cutting one place too (Alex cut), one place counted
/// as no hold (Dee carried), and the words not naming who keeps the place.
#[tokio::test(flavor = "multi_thread")]
async fn held_with_a_limit_of_two_the_lender_keeps_one_place() {
    let (sam, them, _) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let lend = share_tcp(&sam, echo().await, &["--limit", "2"]);
    let (alex, dee) = (&them[0], &them[1]);
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let _alex = carried.expect("Alex's computer opens Sam's echo");
    let mut alexs = TcpStream::connect(alex_s).await.unwrap();
    assert_eq!(asks(&mut alexs, b"one").await.as_deref(), Some(&b"one"[..]));

    hold(&sam, &lend, Some(Back::Done), 31);
    let (carried, dee_s) = open(dee, &sam, &lend).await;
    let (mut dee_told, _dee) = carried.expect("Dee's computer opens Sam's echo");
    let said = refused(dee_s, &mut dee_told).await;
    assert!(
        said.starts_with("echo is lent to 2 people at once. Sam is using one place"),
        "{said}"
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        asks(&mut alexs, b"kept").await.as_deref(),
        Some(&b"kept"[..]),
        "one place cuts an open connection"
    );
}

/// **Once the hold ends, a new connection is let in** (LENDER_HOLD §2.3):
/// Sam done (`keep_mine(None)`), and an end that has passed, each lets
/// Alex's next connection in, as nothing has to be undone. Planted, watched
/// failing: done leaving the hold kept, and an end passed still read as
/// held.
#[tokio::test(flavor = "multi_thread")]
async fn once_the_hold_ends_a_new_connection_is_let_in() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");

    hold(&sam, &lend, Some(Back::Done), 0);
    let _ = refused(local, &mut told).await;
    hold(&sam, &lend, None, 0);
    let mut done = TcpStream::connect(local).await.unwrap();
    let heard = asks(&mut done, b"done").await;
    assert_eq!(
        heard.as_deref(),
        Some(&b"done"[..]),
        "Sam done, shared again"
    );

    hold(&sam, &lend, Some(Back::Done), 0);
    let _ = refused(local, &mut told).await;
    // Kept from two seconds ago, when its end, a second ago, was still to
    // come: both from one reading of the clock, so a second's turn between
    // two readings can't put the end at or before the start (Passed).
    let then = unix_now().expect("a clock") - 2;
    let dir = sam.dir.path();
    assert!(svrngs_node::lend::keep_mine(dir, &lend.name, None, 0).unwrap());
    let at = Some(Back::At(then + 1));
    assert!(svrngs_node::lend::keep_mine(dir, &lend.name, at, then).unwrap());
    let mut back = TcpStream::connect(local).await.unwrap();
    let heard = asks(&mut back, b"back").await;
    assert_eq!(
        heard.as_deref(),
        Some(&b"back"[..]),
        "its end passed, shared again"
    );
}

/// **A hold that can't be read keeps others out** (LENDER_HOLD §3.1, ARCH 6):
/// Sam's hold file holds a field it doesn't know, and Alex's new connection
/// is refused in words saying so, never read as shared. Planted, watched
/// failing: a hold that can't be read counted as none (carried).
#[tokio::test(flavor = "multi_thread")]
async fn a_hold_that_cant_be_read_keeps_others_out() {
    let (sam, them, _) = house(&[(2, "Alex")]).await;
    let lend = share_tcp(&sam, echo().await, &[]);
    hold(&sam, &lend, Some(Back::Done), 0);
    let kept = svrngs_node::lend::mine_path(sam.dir.path(), &lend.name);
    std::fs::write(&kept, r#"{"from":1,"back":"done","why":1}"#).unwrap();
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    assert_eq!(
        refused(local, &mut told).await,
        "Sam’s computer can’t read whether they are using echo. Try again later."
    );
}
