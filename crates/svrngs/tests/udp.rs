#![allow(clippy::disallowed_methods, reason = "a test dials what it runs")]
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A UDP port is lent (give-udp; svrn-docs rings/current/GIVE.md §6): Sam
//! runs `svrngs share <port> --udp --kind echo`, and a program on Alex's
//! computer sends to a socket there and hears the lent port answer, its
//! packets crossing as QUIC datagrams between two nodes on 127.0.0.1, no
//! relay. A packet larger than one datagram arrives whole. What is refused,
//! and why: a key standing in no group Sam's computer holds is closed at
//! the connection, as on every protocol a member speaks, since a raw port
//! carries no pass; and a person past the lend's limit is told so, the
//! limit counting people, so one person's two programs are one; and a
//! person removed while their program keeps sending is cut by Sam's
//! computer within seconds, since the member's own computer may not cut
//! itself (give-cut).

#[path = "common/made.rs"]
mod made;
#[path = "../../svrngs-node/tests/common/timing.rs"]
mod timing;
use std::net::SocketAddr;
use std::time::Duration;

use svrngs::cli::{self, Said, Verb};
use svrngs::group::{self, Name};
use svrngs::share;
use svrngs_node::door::udp::{self, Carried, Unopened};
use svrngs_node::door::unix_now;
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, RelayConfig};
use svrngs_node::lend::{Back, Lend, Raw, Source};
use svrngs_node::link::Link;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, SigningKey};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TryRecvError;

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
async fn house(joiners: &[(u8, &str)]) -> (Computer, Vec<Computer>) {
    let sam = computer(1).await;
    let made = made::new_group(&sam.node, name("house"), name("Sam"), None, &[]);
    let (_, printed) = made.await.expect("Sam makes house");
    let mut them = Vec::new();
    for (seed, who) in joiners {
        them.push(let_in(&sam, *seed, &printed.client, who).await);
    }
    (sam, them)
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

/// A program on Sam's computer that answers each packet with itself.
async fn echo() -> SocketAddr {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buf = vec![0; 65_535];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            assert!(
                from.ip().is_loopback(),
                "the door sends from 127.0.0.1: {from}"
            );
            let _ = socket.send_to(&buf[..n], from).await;
        }
    });
    addr
}

/// `svrngs share <port> --udp --kind echo [args]` on Sam's computer, as the
/// command parses and declares it.
fn share_udp(sam: &Computer, port: u16, args: &[&str]) -> Lend {
    let argv = [
        "svrngs",
        "share",
        &port.to_string(),
        "--udp",
        "--kind",
        "echo",
    ];
    let argv = argv.iter().chain(args).map(|s| s.to_string());
    let groups = ["--group", "house"].iter().map(|s| s.to_string());
    let Ok(Verb::Share(mut asked, named, _, _, _)) = cli::parse(argv.chain(groups)) else {
        panic!("share --udp parses");
    };
    asked.audience = cli::audience_of(sam.dir.path(), &named).unwrap().0;
    assert_eq!(asked.raw, Some(Raw::Udp));
    // A UDP port answers no connection, so it is lent unprobed.
    let mut lend = share::lend_of(&asked, share::well_known_kind(asked.port), "")
        .expect("a UDP port and its kind");
    assert_eq!(lend.source, Source::Raw(Raw::Udp, asked.port));
    svrngs_node::node::approve(&mut lend);
    svrngs_node::lend::declare(sam.dir.path(), &lend, None).unwrap();
    lend
}

/// Alex's (or Dee's) computer opens Sam's lend, a socket on 127.0.0.1 its
/// programs send to.
async fn open(
    who: &Computer,
    sam: &Computer,
    lend: &Lend,
) -> (Result<Carried, Unopened>, SocketAddr) {
    let local = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = local.local_addr().unwrap();
    let carried = udp::carried(who.node.net(), at(&sam.node), &lend.name, local).await;
    (carried, addr)
}

/// A program sending `packet` to `to` until an answer comes, a datagram
/// being one that may be lost: the answer, or `None` once `within` is spent,
/// two seconds a try. A claim that it answers waits the hang guard; one
/// that it does not, [`NOT_CARRIED`].
async fn asks(
    program: &UdpSocket,
    to: SocketAddr,
    packet: &[u8],
    within: Duration,
) -> Option<Vec<u8>> {
    let mut buf = vec![0; 65_535];
    for _ in 0..within.as_secs().div_ceil(2) {
        program.send_to(packet, to).await.unwrap();
        let heard = tokio::time::timeout(Duration::from_secs(2), program.recv_from(&mut buf));
        if let Ok(Ok((n, _))) = heard.await {
            return Some(buf[..n].to_vec());
        }
    }
    None
}

async fn program() -> UdpSocket {
    UdpSocket::bind("127.0.0.1:0").await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn share_udp_lends_a_port_and_a_member_s_datagrams_come_back() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let port = echo().await.port();
    let lend = share_udp(&sam, port, &[]);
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
        said.contains(&format!("You lend echo (UDP port {port})")),
        "{said}"
    );

    let (carried, local) = open(&them[0], &sam, &lend).await;
    let _carried = carried.expect("Alex's computer opens Sam's echo");
    let heard = asks(
        &program().await,
        local,
        b"hello from Alex",
        timing::HANG_GUARD,
    )
    .await;
    assert_eq!(heard.as_deref(), Some(&b"hello from Alex"[..]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_packet_larger_than_a_datagram_arrives_whole() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let _carried = carried.expect("Alex's computer opens Sam's echo");
    // About eight times what a datagram carries (some 1,200 bytes on a
    // path), and under what macOS sends at once (net.inet.udp.maxdgram, 9,216).
    let packet: Vec<u8> = (0..9_000u32).map(|i| (i % 251) as u8).collect();
    let heard = asks(&program().await, local, &packet, timing::HANG_GUARD).await;
    let heard = heard.expect("the packet comes back");
    assert_eq!(heard.len(), packet.len(), "the packet arrives whole");
    assert!(heard == packet, "the packet arrives whole, in order");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_standing_in_no_group_here_is_refused() {
    let (sam, _) = house(&[]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    let stranger = computer(9).await;
    let (carried, _) = open(&stranger, &sam, &lend).await;
    assert!(
        matches!(carried, Err(Unopened::NotAdmitted)),
        "a key standing in no group Sam's computer holds is refused: {:?}",
        carried.err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_counts_people_across_flows() {
    let (sam, them) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let lend = share_udp(&sam, echo().await.port(), &["--limit", "1"]);
    let (alex, dee) = (&them[0], &them[1]);

    // Two programs on Alex's computer are two flows and one person.
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let _alex = carried.expect("Alex's computer opens Sam's echo");
    let (one, two) = (program().await, program().await);
    assert_eq!(
        asks(&one, alex_s, b"one", timing::HANG_GUARD)
            .await
            .as_deref(),
        Some(&b"one"[..])
    );
    assert_eq!(
        asks(&two, alex_s, b"two", timing::HANG_GUARD)
            .await
            .as_deref(),
        Some(&b"two"[..])
    );

    // Dee is a second person, past a limit of one: told so, and not carried.
    let (carried, local) = open(dee, &sam, &lend).await;
    let (mut told, _dee) = carried.expect("Dee's computer opens it; a flow is what is counted");
    let theirs = program().await;
    assert_eq!(
        asks(&theirs, local, b"dee", NOT_CARRIED).await,
        None,
        "Dee's packet is carried past the limit"
    );
    let told = tokio::time::timeout(timing::HANG_GUARD, told.recv()).await;
    let told = told.expect("Dee is told").expect("the lender's words");
    assert!(
        told.starts_with("echo is lent to 1 person at once, and 1 is using it now"),
        "{told}"
    );
    // Alex's flows still cross.
    assert_eq!(
        asks(&one, alex_s, b"again", timing::HANG_GUARD)
            .await
            .as_deref(),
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

/// A program on Sam's computer that answers each packet with itself, and
/// tells each packet it is sent.
async fn told_echo() -> (SocketAddr, mpsc::UnboundedReceiver<Vec<u8>>) {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (addr, (tell, told)) = (socket.local_addr().unwrap(), mpsc::unbounded_channel());
    tokio::spawn(async move {
        let mut buf = vec![0; 65_535];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            let _ = tell.send(buf[..n].to_vec());
            let _ = socket.send_to(&buf[..n], from).await;
        }
    });
    (addr, told)
}

/// How long a packet is sent, unanswered, before it is taken as not
/// carried: five tries.
const NOT_CARRIED: Duration = Duration::from_secs(10);

/// How long each of [`until_window`]'s windows is.
const WINDOW: Duration = Duration::from_secs(1);

/// One [`WINDOW`] at a time, from `began`, drained by `window`, until it
/// says what was waited for happened (`Ok`) or the hang guard is spent,
/// which fails with its last `Err`: a flow cut while another carries on,
/// judged in one window, never in one guessed long enough. How soon is a
/// `TIMING` reading `what` against `line` (common/timing.rs): the start of
/// the window that said so, the latest it can have happened, to a window.
async fn until_window(
    began: std::time::Instant,
    what: &str,
    line: Option<Duration>,
    mut window: impl FnMut() -> Result<(), String>,
) {
    let mut last = String::from("no window read");
    while began.elapsed() < timing::HANG_GUARD {
        let opened = began.elapsed();
        tokio::time::sleep(WINDOW).await;
        match window() {
            Ok(()) => return timing::timing(what, opened, line),
            Err(why) => last = why,
        }
    }
    panic!("{what}: not seen within the hang guard: {last}");
}

/// The line for a cut's reading: the door's sweep, which a flow is cut
/// within (svrngs-node door/udp.rs `SWEEP`, 1 s), and one [`WINDOW`], what
/// the reading is resolved to. Read as each window's end, a cut at the
/// sweep read 2.01 s against this on a quiet host, by construction.
const CUT: Duration = Duration::from_secs(2);

/// A program that sends `packet` to `to` every 100 ms and tells each
/// answer it hears, until the test ends.
fn keeps_sending(
    program: UdpSocket,
    to: SocketAddr,
    packet: &'static [u8],
) -> mpsc::UnboundedReceiver<Vec<u8>> {
    let (tell, told) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut buf = vec![0; 65_535];
        let mut every = tokio::time::interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                _ = every.tick() => drop(program.send_to(packet, to).await),
                Ok((n, _)) = program.recv_from(&mut buf) => drop(tell.send(buf[..n].to_vec())),
            }
        }
    });
    told
}

/// What came on `told` since it was last drained.
fn drained(told: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| told.try_recv().ok()).collect()
}

/// **A member no longer standing is cut** (give-cut). Alex and Dee each
/// have a program that keeps sending to Sam's echo. Sam removes Alex, and
/// within a few seconds none of Alex's packets reaches the lent port and
/// nothing comes back to Alex's program; Dee, still standing, is carried
/// through the same window. Alex's side is the door's own member half, not
/// Play, so it is Sam's computer that cuts: a removal says nothing new
/// reaches the person, and a flow that never idles would otherwise run on.
/// Planted: the lender's sweep that asks standing again, skipped.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_no_longer_standing_is_cut() {
    let (sam, them) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let (echo, mut lent) = told_echo().await;
    let lend = share_udp(&sam, echo.port(), &[]);
    let (alex, dee) = (&them[0], &them[1]);
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let _alex = carried.expect("Alex's computer opens Sam's echo");
    let (carried, dee_s) = open(dee, &sam, &lend).await;
    let _dee = carried.expect("Dee's computer opens Sam's echo");
    let mut alex_hears = keeps_sending(program().await, alex_s, b"alex");
    let mut dee_hears = keeps_sending(program().await, dee_s, b"dee");
    let (mut reaches, mut hears) = (false, false);
    until_window(std::time::Instant::now(), "control-carried", None, || {
        reaches |= drained(&mut lent).iter().any(|p| p == b"alex");
        hears |= !drained(&mut alex_hears).is_empty();
        (reaches && hears)
            .then_some(())
            .ok_or(format!("control: Alex's packets reach the lent port ({reaches}) and Alex's program hears the echo ({hears})"))
    })
    .await;

    // Cut is the claim: a window in which none of Alex's packets reaches
    // the lent port and nothing comes back to Alex, Dee carried through it.
    let began = std::time::Instant::now();
    remove(&sam, alex);
    until_window(began, "cut-removed", Some(CUT), || {
        let reached = drained(&mut lent);
        let alex_reached = reached.iter().filter(|p| *p == b"alex").count();
        let alex_heard = drained(&mut alex_hears).len();
        let dee = reached.iter().any(|p| p == b"dee") && !drained(&mut dee_hears).is_empty();
        (alex_reached == 0 && alex_heard == 0 && dee).then_some(()).ok_or(format!(
            "Alex, removed, reached the lent port {alex_reached} times and heard {alex_heard} answers in the last second; Dee carried through it: {dee}"
        ))
    })
    .await;
}

/// **A port taken from a group is cut, and no other** (LENDING_SCOPE
/// §"Enforcement and disclosure" 2). Alex keeps sending to Sam's echo and
/// to Sam's other, both lent to the house. Sam lends echo to no group
/// (`[]`): two seconds on, none of Alex's packets reaches echo and none
/// comes back, while other still carries Alex's. Planted: the sweep asking
/// the lend as it was opened, not as it is declared now.
#[tokio::test(flavor = "multi_thread")]
async fn a_port_its_group_is_taken_from_is_cut_and_no_other() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let (echo, mut lent) = told_echo().await;
    let (other_at, mut others) = told_echo().await;
    let echoes = share_udp(&sam, echo.port(), &[]);
    let other = share_udp(&sam, other_at.port(), &["--name", "other"]);
    let alex = &them[0];
    let (carried, at_echo) = open(alex, &sam, &echoes).await;
    let _echo = carried.expect("Alex's computer opens Sam's echo");
    let (carried, at_other) = open(alex, &sam, &other).await;
    let _other = carried.expect("Alex's computer opens Sam's other");
    let mut hears = keeps_sending(program().await, at_echo, b"echo");
    let _other_hears = keeps_sending(program().await, at_other, b"other");
    until_window(std::time::Instant::now(), "control-carried", None, || {
        let reached = drained(&mut lent).iter().any(|p| p == b"echo");
        reached
            .then_some(())
            .ok_or("control: echo is not reached".into())
    })
    .await;

    // Cut is the claim: a window in which echo is reached by none of
    // Alex's packets and answers none, while other carries Alex's.
    let began = std::time::Instant::now();
    let paused = svrngs_node::lend::set_audience(sam.dir.path(), &echoes.name, Vec::new());
    assert!(paused.unwrap());
    until_window(began, "cut-group-taken-away", Some(CUT), || {
        let reached = drained(&mut lent).iter().filter(|p| *p == b"echo").count();
        let heard = drained(&mut hears).len();
        let other = drained(&mut others).iter().any(|p| p == b"other");
        (reached == 0 && heard == 0 && other).then_some(()).ok_or(format!(
            "echo reached {reached} times and answered {heard} in the last second; other carried: {other}"
        ))
    })
    .await;
}

/// **A flow open on a share that is held stops** (SHARE_BINDING_REVIEWS §7
/// #3). Alex keeps sending to Sam's echo. Sam's share of it is held in its
/// file, as another flow's check or Sam's own list holds it: within two
/// seconds none of Alex's packets reaches echo, and none of the flows opened
/// again carries. Planted, watched failing: the flow's tick not reading its
/// lend again (Alex's open flow still reaches echo).
#[tokio::test(flavor = "multi_thread")]
async fn a_flow_open_on_a_share_that_is_held_stops() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let (echo, mut lent) = told_echo().await;
    let echoes = share_udp(&sam, echo.port(), &[]);
    let (carried, at_echo) = open(&them[0], &sam, &echoes).await;
    let _echo = carried.expect("Alex's computer opens Sam's echo");
    let _hears = keeps_sending(program().await, at_echo, b"echo");
    until_window(std::time::Instant::now(), "control-carried", None, || {
        let reached = drained(&mut lent).iter().any(|p| p == b"echo");
        reached
            .then_some(())
            .ok_or("control: echo is not reached".into())
    })
    .await;
    let began = std::time::Instant::now();
    let held = svrngs_node::lend::mutate(
        sam.dir.path(),
        &echoes.name,
        svrngs_node::events::By::Test,
        |lend| {
            lend.terms.approved.as_mut().expect("approved").held = true;
        },
    );
    assert!(held.unwrap());
    // Stopped is the claim: a window in which echo is reached by nothing.
    until_window(began, "stopped-share-held", Some(CUT), || {
        let reached = drained(&mut lent).len();
        (reached == 0).then_some(()).ok_or(format!(
            "echo still reached {reached} times in the last second"
        ))
    })
    .await;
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

/// A new flow to `local` refused: nothing of it carried back, and the
/// lender's words for it, told. The waits guard a hang, never the claim.
async fn refused(local: SocketAddr, told: &mut mpsc::UnboundedReceiver<String>) -> String {
    let heard = asks(&program().await, local, b"waits", NOT_CARRIED).await;
    assert_eq!(heard, None, "a flow carried while it should wait");
    let said = tokio::time::timeout(Duration::from_secs(60), told.recv()).await;
    said.expect("told why").expect("the lender's words")
}

/// That the lend `told` is of is still open: its lender has not closed it.
fn still_open(told: &mut mpsc::UnboundedReceiver<String>) -> bool {
    matches!(told.try_recv(), Err(TryRecvError::Empty))
}

/// **Held whole, a member's new flow waits, told why** (LENDER_HOLD §3.3-3.4,
/// door/udp.rs `admitted`): echo, lent with no limit, is Sam's alone while
/// Sam uses it; Alex's new flow carries nothing and Alex is told what the
/// raw door says, a member told nothing of a link, at any age of the hold.
/// Planted, watched failing: a lock counted as no hold (carried), the raw
/// door's refusal said as `LENDS_NOTHING` (the words), and the hold, begun
/// past `WINDOW`, closing Alex's connection at the door (`NotAdmitted`).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_a_members_new_flow_waits_told_why() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    hold(&sam, &lend, Some(Back::Done), 31);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo; a flow waits");
    assert_eq!(
        refused(local, &mut told).await,
        "Sam is using echo until they’re done. Try again later."
    );
}

/// **Held whole, a flow already open is cut once its grace has passed**
/// (LENDER_HOLD §3.4, door/udp.rs `flowing`): Alex's program keeps sending;
/// a hold just begun leaves the flow carried and the lend open through two
/// sweeps; the hold written as begun 31 s ago, past `WINDOW`, Sam's
/// computer cuts Alex's flow, and its next packet, a new use, is refused in
/// the hold's words, the lend still open. Planted, watched failing: the
/// grace not counted (the young hold cuts), and the sweep not asking the
/// hold (never cut).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_an_open_flow_is_cut_past_its_grace() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let mut hears = keeps_sending(program().await, local, b"alex");
    assert!(
        asks(&program().await, local, b"control", timing::HANG_GUARD)
            .await
            .is_some(),
        "control: echo answers Alex"
    );

    hold(&sam, &lend, Some(Back::Done), 0);
    drained(&mut hears);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        !drained(&mut hears).is_empty() && still_open(&mut told),
        "a hold just begun cuts an open flow"
    );

    hold(&sam, &lend, Some(Back::Done), 31);
    // The claim is that it is cut, not how soon: the wait guards a hang.
    let cut = tokio::time::timeout(Duration::from_secs(60), told.recv()).await;
    assert_eq!(
        cut.expect("cut").as_deref(),
        Some("Sam is using echo until they’re done. Try again later."),
        "past its grace, Alex's flow is cut and asks again, refused"
    );
}

/// **Held whole, the lender's own computer is let in** (LENDER_HOLD §3.2):
/// Sam's other computer, which stands as Sam, is answered while Alex waits.
/// Planted, watched failing: `lenders_own` asked as no one (Sam's other
/// computer waits).
#[tokio::test(flavor = "multi_thread")]
async fn held_whole_the_lenders_own_computer_is_let_in() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let other = sams_other(&sam).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    hold(&sam, &lend, Some(Back::Done), 0);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let _ = refused(local, &mut told).await;
    let (carried, local) = open(&other, &sam, &lend).await;
    let _own = carried.expect("Sam's other computer opens echo");
    let heard = asks(&program().await, local, b"mine", timing::HANG_GUARD).await;
    assert_eq!(heard.as_deref(), Some(&b"mine"[..]), "Sam's own is let in");
}

/// **Held with a limit of 2, Sam keeps one place** (LENDER_HOLD §3.3):
/// Alex's flow, open before, carries on past the hold's grace; Dee, past the
/// one place left, is told Sam is using one. Planted, watched failing:
/// the grace cutting one place too (Alex cut), one place counted as no hold
/// (Dee carried), and the words not naming who keeps the place.
#[tokio::test(flavor = "multi_thread")]
async fn held_with_a_limit_of_two_the_lender_keeps_one_place() {
    let (sam, them) = house(&[(2, "Alex"), (3, "Dee")]).await;
    let lend = share_udp(&sam, echo().await.port(), &["--limit", "2"]);
    let (alex, dee) = (&them[0], &them[1]);
    let (carried, alex_s) = open(alex, &sam, &lend).await;
    let (mut alex_told, _alex) = carried.expect("Alex's computer opens Sam's echo");
    let mut hears = keeps_sending(program().await, alex_s, b"alex");
    assert!(
        asks(&program().await, alex_s, b"control", timing::HANG_GUARD)
            .await
            .is_some(),
        "control: echo answers Alex"
    );

    hold(&sam, &lend, Some(Back::Done), 31);
    let (carried, dee_s) = open(dee, &sam, &lend).await;
    let (mut dee_told, _dee) = carried.expect("Dee's computer opens Sam's echo");
    let said = refused(dee_s, &mut dee_told).await;
    assert!(
        said.starts_with("echo is lent to 2 people at once. Sam is using one place"),
        "{said}"
    );
    drained(&mut hears);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        !drained(&mut hears).is_empty() && still_open(&mut alex_told),
        "one place cuts an open flow"
    );
}

/// **Once the hold ends, a new flow is let in** (LENDER_HOLD §2.3): Sam done
/// (`keep_mine(None)`), and an end that has passed, each lets Alex's next
/// flow in, as nothing has to be undone. Planted, watched failing: done
/// leaving the hold kept, and an end passed still read as held.
#[tokio::test(flavor = "multi_thread")]
async fn once_the_hold_ends_a_new_flow_is_let_in() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
    let (carried, local) = open(&them[0], &sam, &lend).await;
    let (mut told, _alex) = carried.expect("Alex's computer opens Sam's echo");

    hold(&sam, &lend, Some(Back::Done), 0);
    let _ = refused(local, &mut told).await;
    hold(&sam, &lend, None, 0);
    let heard = asks(&program().await, local, b"done", timing::HANG_GUARD).await;
    assert_eq!(
        heard.as_deref(),
        Some(&b"done"[..]),
        "Sam done, shared again"
    );

    hold(&sam, &lend, Some(Back::Done), 0);
    let _ = refused(local, &mut told).await;
    // Kept from two seconds ago, when its end a second ago was still to
    // come. One reading of the clock sets both, so a second turning
    // between two readings can't put the end at or before the start.
    let now = unix_now().expect("a clock");
    hold(&sam, &lend, None, 0);
    let back = Some(Back::At(now - 1));
    assert!(svrngs_node::lend::keep_mine(sam.dir.path(), &lend.name, back, now - 2).unwrap());
    let heard = asks(&program().await, local, b"back", timing::HANG_GUARD).await;
    assert_eq!(
        heard.as_deref(),
        Some(&b"back"[..]),
        "its end passed, shared again"
    );
}

/// **A hold that can't be read keeps others out** (LENDER_HOLD §3.1, ARCH 6):
/// Sam's hold file holds a field it doesn't know, and Alex's new flow is
/// refused in words saying so, never read as shared. Planted, watched
/// failing: a hold that can't be read counted as none (carried).
#[tokio::test(flavor = "multi_thread")]
async fn a_hold_that_cant_be_read_keeps_others_out() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let lend = share_udp(&sam, echo().await.port(), &[]);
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

/// A Python program on Sam's computer, as its first argument says: `echo`,
/// answering each packet with itself on 127.0.0.1, with `SO_REUSEPORT` so
/// another socket may bind its address beside it, and printing its port;
/// `orphan`, binding the port its second argument names beside it, sending
/// once, so it is that socket's last user, then leaving it to a child that
/// sends nothing and printing the child's pid as it exits. A Mac then reads
/// that socket's last user as gone, and can't judge it.
#[cfg(target_os = "macos")]
const BESIDE: &str = r#"
import os, socket, sys, time
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
s.bind(("127.0.0.1", int(sys.argv[2]) if sys.argv[1] == "orphan" else 0))
if sys.argv[1] == "orphan":
    s.sendto(b"x", ("127.0.0.1", 9))
    child = os.fork()
    if child == 0:
        time.sleep(60)
        os._exit(0)
    print(child, flush=True)
    os._exit(0)
print(s.getsockname()[1], flush=True)
while True:
    data, at = s.recvfrom(65535)
    s.sendto(data, at)
"#;

/// [`BESIDE`] run as `how` beside `port`, and the line it printed.
#[cfg(target_os = "macos")]
fn beside(how: &str, port: u16) -> (std::process::Child, u32) {
    use std::io::BufRead as _;
    let mut python = std::process::Command::new("python3")
        .args(["-c", BESIDE, how, &port.to_string()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("python3 runs here");
    let mut said = String::new();
    let out = python.stdout.take().unwrap();
    std::io::BufReader::new(out).read_line(&mut said).unwrap();
    (python, said.trim().parse().expect("a number"))
}

/// **A flow opened while what answers on its port can't be judged opens,
/// carries nothing then, and carries once it can** (door/udp.rs `opened`):
/// on Sam's Mac a socket beside echo's on its port whose last user has
/// exited can't be judged, as a socket a server is still making for another
/// flow can't on Linux. Alex's program keeps sending: nothing comes back
/// while that socket is there, Alex is told why once at most, and once it
/// closes, echo's answers come back on the flow opened first, how soon a
/// `TIMING` reading.
/// Planted, watched failing: an unjudged opening refused and remembered for
/// a minute (no answer within the wait).
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_flow_opened_while_its_port_is_unjudged_carries_once_it_is() {
    let (sam, them) = house(&[(2, "Alex")]).await;
    let (mut echo, port) = beside("echo", 0);
    let echoes = share_udp(&sam, u16::try_from(port).unwrap(), &[]);
    let (mut orphan, child) = beside("orphan", u16::try_from(port).unwrap());
    orphan.wait().unwrap();
    let (carried, at_echo) = open(&them[0], &sam, &echoes).await;
    let (mut told, _echo) = carried.expect("Alex's computer opens Sam's echo");
    let mut heard = keeps_sending(program().await, at_echo, b"echo");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        drained(&mut heard).is_empty(),
        "nothing carried while it can't be judged"
    );
    let gone = std::process::Command::new("kill")
        .args(["-9", &child.to_string()])
        .status();
    assert!(gone.unwrap().success(), "the orphan's child stops");
    let began = std::time::Instant::now();
    let mut answered = false;
    while !answered && began.elapsed() < timing::HANG_GUARD {
        tokio::time::sleep(Duration::from_millis(100)).await;
        answered = drained(&mut heard).iter().any(|p| p == b"echo");
    }
    timing::timing("answered-once-judged", began.elapsed(), None);
    let _ = (echo.kill(), echo.wait());
    let lines = std::iter::from_fn(|| told.try_recv().ok()).count();
    assert!(answered, "echo's answers come back once it can be judged");
    assert!(lines <= 1, "told why {lines} times");
}
