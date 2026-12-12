//! The ESP32 lamp's own code (apps/iroh-device/src/lamp.rs) behind svrngs's pipe, its lend file as `share` writes it.

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointId, RelayMode};
use iroh_device::lamp::{self, Board, Code, Lamp, LetIn};
use std::net::SocketAddr;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use svrngs_node::device::{Pipes, Ticket};
use svrngs_node::iroh::{IrohTransport, Net, RelayConfig};
use svrngs_node::lend;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn loopback(alpns: Vec<Vec<u8>>) -> Endpoint {
    let builder = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .alpns(alpns);
    let builder = builder
        .clear_ip_transports()
        .bind_addr(SocketAddr::from(([127, 0, 0, 1], 0)))
        .unwrap();
    builder.bind().await.unwrap()
}

/// The lamp as the firmware runs it, letting in `let_in` (from the node's key); the levels its LED is set to.
async fn device(
    let_in: impl FnOnce(EndpointId) -> LetIn,
    node: EndpointId,
) -> (Endpoint, Receiver<bool>) {
    let endpoint = loopback(vec![lamp::ALPN.to_vec()]).await;
    let (led, lit) = channel();
    let board = Board {
        light: Box::new(move |on| led.send(on).unwrap()),
        keep: Box::new(|key| eprintln!("lamp: keeps {key}")),
        say: Box::new(|line| eprintln!("lamp: {line}")),
        pair_again: "To pair it again, hold its BOOT button for 5 seconds.",
        clock,
    };
    let lamp = Arc::new(Lamp::new(let_in(node), board));
    let accepting = endpoint.clone();
    tokio::spawn(async move {
        while let Some(incoming) = accepting.accept().await {
            let Ok(conn) = incoming.await else { continue };
            tokio::spawn({
                let lamp = lamp.clone();
                async move { lamp.serve(conn).await }
            });
        }
    });
    (endpoint, lit)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test is the board, and its clock is the computer's"
)]
fn clock() -> std::time::Instant {
    std::time::Instant::now()
}

/// A node's pipe on a loopback port to a lamp letting in `let_in`, lent from `dir`; the port, the LED's levels, and what
/// holds the pipe and the lamp.
async fn forwarded(let_in: impl FnOnce(EndpointId) -> LetIn) -> (SocketAddr, Receiver<bool>, Held) {
    let node = Arc::new(IrohTransport::new(loopback(vec![]).await));
    let (device, lit) = device(let_in, node.id()).await;
    let dir = tempfile::tempdir().unwrap();
    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let ticket = String::from(Ticket(device.addr()));
    let alpn = String::from_utf8(lamp::ALPN.to_vec()).unwrap();
    let file = serde_json::json!({"port": port, "kind": "lamp", "device": {"ticket": ticket, "alpn": alpn}, "groups": ["g"]});
    std::fs::create_dir_all(lend::lends_dir(dir.path())).unwrap();
    std::fs::write(
        lend::lends_dir(dir.path()).join("lamp.json"),
        file.to_string(),
    )
    .unwrap();
    let relay = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let pipes = Pipes::start(node, dir.path().to_path_buf(), relay).await;
    (
        SocketAddr::from(([127, 0, 0, 1], port)),
        lit,
        (pipes, device, dir),
    )
}

/// What keeps a lamp's pipe open: the pipes, the lamp's endpoint, and the folder its lend is in.
type Held = (Pipes, Endpoint, tempfile::TempDir);

/// The answer to `pieces`, written to the port one at a time with a pause between, as a head that comes in pieces.
async fn ask(at: SocketAddr, pieces: &[&[u8]]) -> String {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test is a program of this computer's, asking the pipe; no share's port"
    )]
    let mut tcp = tokio::net::TcpStream::connect(at).await.unwrap();
    for piece in pieces {
        tcp.write_all(piece).await.unwrap();
        tcp.flush().await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut answer = String::new();
    tcp.read_to_string(&mut answer).await.unwrap();
    answer
}

#[tokio::test]
async fn the_lamp_answers_its_state_toggles_and_names_who_asked_even_from_a_head_in_pieces() {
    let (at, lit, _held) = forwarded(LetIn::One).await;
    let state = ask(
        at,
        &[
            b"GET /state HTTP/1.1\r\nhost: lamp\r\nx-svrngs-",
            b"person: Bo\r\nconnection: close\r\n\r\n",
        ],
    )
    .await;
    assert!(state.starts_with("HTTP/1.1 200 OK"), "{state}");
    assert!(
        state.ends_with(r#"{"on":false,"asked_by":"Bo"}"#),
        "{state}"
    );
    let toggled = ask(
        at,
        &[b"POST /state HTTP/1.1\r\nX-Svrngs-Person: Cy\r\ncontent-length: 0\r\n\r\n"],
    )
    .await;
    assert!(toggled.starts_with("HTTP/1.1 303 See Other"), "{toggled}");
    assert!(toggled.contains("location: /\r\n"), "{toggled}");
    assert_eq!(lit.try_iter().collect::<Vec<_>>(), [true]);
    let page = ask(at, &[b"GET / HTTP/1.1\r\nx-svrngs-person: <Di>\r\n\r\n"]).await;
    assert!(
        page.contains("The lamp is on.") && page.contains("<b id=person>&lt;Di&gt;</b>"),
        "{page}"
    );
    let elsewhere = ask(at, &[b"GET /nope HTTP/1.1\r\n\r\n"]).await;
    assert!(
        elsewhere.starts_with("HTTP/1.1 404 Not Found"),
        "{elsewhere}"
    );
    let mut huge = b"GET / HTTP/1.1\r\nx-pad: ".to_vec();
    huge.extend([b'a'; lamp::HEAD_MAX]);
    let refused = ask(at, &[&huge]).await;
    assert!(refused.starts_with("HTTP/1.1 431"), "{refused}");
}

#[tokio::test]
async fn a_lamp_that_lets_in_another_key_or_none_yet_says_so_through_the_pipe() {
    let stranger = iroh::SecretKey::generate().public();
    let code = Code::from_random([7; 10]);
    for (let_in, status, said) in [
        (
            LetIn::One(stranger),
            "HTTP/1.1 502 Bad Gateway",
            "not let in: this lamp is paired with another key. To pair it again, hold its BOOT button",
        ),
        (
            LetIn::Unpaired(code),
            "HTTP/1.1 403 Forbidden",
            "This lamp isn't paired yet. Run the share: line it printed.",
        ),
    ] {
        let (at, lit, _held) = forwarded(|_| let_in).await;
        let answer = ask(
            at,
            &[b"POST /state HTTP/1.1\r\nx-svrngs-person: Bo\r\n\r\n"],
        )
        .await;
        assert!(answer.starts_with(status), "{answer}");
        assert!(answer.contains(said), "{answer}");
        assert!(lit.try_recv().is_err(), "a refused key toggled the lamp");
    }
}
