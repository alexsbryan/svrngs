//! A newcomer let in by every lender at once (mnp-1 (b); svrn-docs rings/demo/runs/mn/2026-10-08/README.md §9): timed
//! until B's door answers as nia.

use std::time::{Duration, Instant};
use svrngs_node::iroh::Net as _;

use super::common::loopback_sockets;
use super::{
    bridge_as, header_values, last, lends_on, origins, raw_to, signing, unix_now, Pair, NS,
};
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::{Label, Pass};
use svrngs_node::iroh::EndpointAddr;
use svrngs_node::{actor_of, Person, Roster};

/// Nia, admitted at A, asks B's `shelf` while Cy sleeps (asleep-1-none-held (a)): answered, never refused; how soon a
/// `TIMING` reading against [`SOON`].
#[tokio::test]
async fn a_newcomer_is_let_in_while_a_computer_of_the_group_sleeps() {
    const SOON: Duration = Duration::from_secs(2);
    let pair = Pair::new().await;
    let ada = actor_of(&signing(1));
    let cy = (10..=255u8)
        .find(|&s| actor_of(&signing(s)) < ada)
        .expect("a key sorting before ada's");
    let seed = Roster::new(
        [(Person::parse("ada").unwrap(), vec![ada])]
            .into_iter()
            .collect(),
    );
    pair.b.rail().set_seed(NS, &seed).unwrap();
    let admit = |person: &str, key: u8| {
        svrngs_core::tests_support::let_in_by(NS, &signing(key), person, |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            pair.a.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        })
    };
    admit("cy", cy);
    let (asleep, at_cy) = super::common::never_answers();
    asleep.set_nonblocking(true).unwrap();
    let asleep = tokio::net::UdpSocket::from_std(asleep).unwrap();
    let cy_key =
        svrngs_node::iroh::PublicKey::from_bytes(signing(cy).verifying_key().as_bytes()).unwrap();
    pair.b.transport().add_known_peer(cy_key, at_cy);
    let mut at_a = EndpointAddr::new(pair.a.endpoint().id());
    for sock in loopback_sockets(pair.a.endpoint()) {
        at_a = at_a.with_ip_addr(sock);
    }
    let synced = pair.b.host().sync_with(NS, &at_a).await;
    assert!(
        synced.stop.is_none(),
        "B holds the group, Cy in it: {synced:?}"
    );
    let (shelf_origin, heads) = origins::head_origin().await;
    lends_on(pair._db.path(), "shelf", shelf_origin.port());
    let shelf = Label::of(pair.b.endpoint().id().as_bytes(), "shelf");

    let holder = signing(9);
    let bridge = bridge_as(&holder, &pair.b, Alpn::Lend).await;
    let pass = Pass::sign(
        &signing(7),
        &actor_of(&holder),
        (shelf.clone(), vec![]),
        unix_now() + 3600,
    );
    let ask = || {
        raw_to(
            bridge.local_addr(),
            format!(
                "GET /lend/{shelf}/whoami HTTP/1.1\r\nHost: local\r\nx-svrngs-pass: {}\r\nConnection: close\r\n\r\n",
                pass.encode()
            ),
        )
    };

    // B's round dials asleep Cy and ends at DIAL_WITHIN; an ask meanwhile waits for the next round (docs/PLAN.md), so
    // nia is admitted after that round ends.
    let mut rounds = pair.b.rounds();
    let mut packet = vec![0u8; 1 << 16];
    tokio::time::timeout(super::timing::HANG_GUARD, asleep.recv_from(&mut packet))
        .await
        .expect("B's round never dialled asleep Cy")
        .unwrap();
    let dialling = rounds.borrow_and_update().begun;
    tokio::time::timeout(
        super::timing::HANG_GUARD,
        rounds.wait_for(|p| p.ended >= dialling),
    )
    .await
    .expect("B's round dialling asleep Cy never ended")
    .unwrap();
    admit("nia", 7);
    let joined = Instant::now();
    let mut refused = 0;
    let answered = loop {
        let reply = ask().await;
        if reply.status == 200 {
            break joined.elapsed();
        }
        assert_eq!(reply.status, 403, "{}", reply.text);
        refused += 1;
        eprintln!("nia refused {:?} after joining", joined.elapsed());
        assert!(
            joined.elapsed() < super::timing::HANG_GUARD,
            "nia was never let in: {}",
            reply.text
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    eprintln!("nia answered {answered:?} after joining, Cy asleep, refused {refused} times before");
    assert_eq!(
        refused, 0,
        "nia's first request must be answered as nia, never refused, Cy asleep: answered {answered:?} after joining, refused {refused} times before"
    );
    super::timing::timing("let-in", answered, Some(SOON));
    assert_eq!(header_values(&last(&heads), "x-svrngs-person"), vec!["nia"]);

    let stranger = Pass::sign(
        &signing(5),
        &actor_of(&holder),
        (shelf.clone(), vec![]),
        unix_now() + 3600,
    );
    let stranger = raw_to(
        bridge.local_addr(),
        format!(
            "GET /lend/{shelf}/whoami HTTP/1.1\r\nHost: local\r\nx-svrngs-pass: {}\r\nConnection: close\r\n\r\n",
            stranger.encode()
        ),
    )
    .await;
    assert_eq!(stranger.status, 403, "{}", stranger.text);
    assert!(
        stranger.text.contains("x-svrngs-refused: pass"),
        "{}",
        stranger.text
    );
    pair.close().await;
}
