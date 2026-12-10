//! The ESP32 lamp's own HTTP and admission (apps/iroh-device-esp32/src/lamp.rs) behind the forwarder, on a computer.

#[path = "../../iroh-device-esp32/src/lamp.rs"]
mod lamp;

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointId, RelayMode};
use lamp::{Lamp, LetIn};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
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

/// The lamp as the firmware runs it, letting in `let_in` (from the forwarder's key); the levels its LED is set to.
async fn device(
    let_in: impl FnOnce(EndpointId) -> LetIn<EndpointId>,
    forwarder: EndpointId,
) -> (Endpoint, Receiver<bool>) {
    let endpoint = loopback(vec![lamp::ALPN.to_vec()]).await;
    let (led, lit) = channel();
    let lamp = Arc::new(Lamp::new(
        let_in(forwarder),
        move |on| led.send(on).unwrap(),
        |line| eprintln!("lamp: {line}"),
    ));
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

/// A forwarder on a loopback port in front of a lamp letting in `let_in`; the port, and the LED's levels.
async fn forwarded(let_in: impl FnOnce(EndpointId) -> LetIn<EndpointId>) -> (SocketAddr, Receiver<bool>) {
    let forwarder = loopback(vec![]).await;
    let (device, lit) = device(let_in, forwarder.id()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(iroh_forwarder::serve(
        forwarder,
        device.addr(),
        lamp::ALPN.to_vec(),
        listener,
    ));
    (at, lit)
}

/// The answer to `pieces`, written to the port one at a time with a pause between, as a head that comes in pieces.
async fn ask(at: SocketAddr, pieces: &[&[u8]]) -> String {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test is the asker the door would be; no share's port"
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
    let (at, lit) = forwarded(LetIn::One).await;
    let state = ask(
        at,
        &[
            b"GET /state HTTP/1.1\r\nhost: lamp\r\nx-svrngs-",
            b"person: Bo\r\nconnection: close\r\n\r\n",
        ],
    )
    .await;
    assert!(state.starts_with("HTTP/1.1 200 OK"), "{state}");
    assert!(state.ends_with(r#"{"on":false,"asked_by":"Bo"}"#), "{state}");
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
    assert!(elsewhere.starts_with("HTTP/1.1 404 Not Found"), "{elsewhere}");
    let mut huge = b"GET / HTTP/1.1\r\nx-pad: ".to_vec();
    huge.extend([b'a'; lamp::HEAD_MAX]);
    let refused = ask(at, &[&huge]).await;
    assert!(refused.starts_with("HTTP/1.1 431"), "{refused}");
}

#[tokio::test]
async fn a_lamp_that_lets_in_another_key_or_none_yet_says_so_through_the_forwarder() {
    let stranger = iroh::SecretKey::generate().public();
    for (let_in, said) in [
        (LetIn::One(stranger), "not let in: this lamp lets in one other key"),
        (
            LetIn::Nobody,
            "not let in: this lamp lets in no key yet; build it with LET_IN set",
        ),
    ] {
        let (at, lit) = forwarded(|_| let_in).await;
        let answer = ask(at, &[b"POST /state HTTP/1.1\r\nx-svrngs-person: Bo\r\n\r\n"]).await;
        assert!(answer.starts_with("HTTP/1.1 502 Bad Gateway"), "{answer}");
        assert!(answer.contains(said), "{answer}");
        assert!(lit.try_recv().is_err(), "a refused key toggled the lamp");
    }
}

#[test]
fn let_in_reads_unset_anyone_a_key_and_says_why_a_key_is_none() {
    let key = iroh::SecretKey::generate().public();
    assert_eq!(LetIn::<EndpointId>::parse(None), Ok(LetIn::Nobody));
    assert_eq!(LetIn::<EndpointId>::parse(Some(" ")), Ok(LetIn::Nobody));
    assert_eq!(LetIn::<EndpointId>::parse(Some("anyone")), Ok(LetIn::Anyone));
    assert_eq!(LetIn::parse(Some(&key.to_string())), Ok(LetIn::One(key)));
    let why = LetIn::<EndpointId>::parse(Some("lamp")).unwrap_err();
    assert!(why.contains("\"lamp\", which is no key"), "{why}");
    assert_eq!(LetIn::<EndpointId>::Anyone.admits(&key), Ok(()));
}
