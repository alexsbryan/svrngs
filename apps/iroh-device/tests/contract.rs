//! The device contract against svrngs's own endpoint, as a node builds it, on the ESP32's TLS (src/tls.rs) and iroh's.

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey};
use iroh_device::lamp::{self, Board, Code, Lamp, LetIn};
use iroh_device::tls;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use svrngs_node::guest::{RelayConfig, build_relayed_endpoint};

/// What the board was told: each level the LED was set to, and each key kept.
struct Told {
    lit: Receiver<bool>,
    kept: Receiver<EndpointId>,
}

/// A lamp on loopback letting in `let_in`, its endpoint built as a starter builds it, on the ESP32's TLS or iroh's.
async fn device(let_in: LetIn, esp32: bool) -> (Endpoint, Told) {
    let builder = if esp32 {
        let tls = Endpoint::builder(presets::Empty).crypto_provider(Arc::new(tls::provider()));
        tls.ca_tls_config(tls::relay_tls())
    } else {
        Endpoint::builder(presets::Minimal)
    };
    let endpoint = builder
        .relay_mode(RelayMode::Disabled)
        .alpns(vec![lamp::ALPN.to_vec()])
        .clear_ip_transports()
        .bind_addr(SocketAddr::from(([127, 0, 0, 1], 0)))
        .unwrap()
        .bind()
        .await
        .unwrap();
    let (light, lit) = channel();
    let (keep, kept) = channel();
    let board = Board {
        light: Box::new(move |on| light.send(on).unwrap()),
        keep: Box::new(move |key| keep.send(key).unwrap()),
        say: Box::new(|line| eprintln!("lamp: {line}")),
        pair_again: "To pair it again, hold its BOOT button for 5 seconds.",
        clock,
    };
    let lamp = Arc::new(Lamp::new(let_in, board));
    let accepting = endpoint.clone();
    tokio::spawn(async move {
        while let Some(incoming) = accepting.accept().await {
            let Ok(conn) = incoming.await else { continue };
            let lamp = lamp.clone();
            tokio::spawn(async move { lamp.serve(conn).await });
        }
    });
    (endpoint, Told { lit, kept })
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test is the board, and its clock is the computer's"
)]
fn clock() -> std::time::Instant {
    std::time::Instant::now()
}

/// svrngs's endpoint, as a node builds it, on loopback with no relay.
async fn svrngs() -> Endpoint {
    let cfg = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    build_relayed_endpoint(SecretKey::generate(), Vec::new(), &cfg)
        .await
        .unwrap()
}

/// `request` sent to `to` from `from` on one bi-stream; the answer, or the words the lamp closed with.
async fn ask(from: &Endpoint, to: EndpointAddr, request: &str) -> String {
    let conn = from.connect(to, lamp::ALPN).await.unwrap();
    let words = |conn: &iroh::endpoint::Connection| format!("closed: {:?}", conn.close_reason());
    let Ok((mut send, mut recv)) = conn.open_bi().await else {
        return words(&conn);
    };
    send.write_all(request.as_bytes()).await.unwrap();
    send.finish().unwrap();
    match recv.read_to_end(64 * 1024).await {
        Ok(answer) if !answer.is_empty() => String::from_utf8(answer).unwrap(),
        _ => words(&conn),
    }
}

fn pair(code: &str) -> String {
    format!(
        "POST /svrngs-pair HTTP/1.1\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n{code}",
        code.len()
    )
}

async fn pairs_once_then_lets_in_that_key_alone(esp32: bool) {
    let code = Code::from_random(*b"0123456789");
    let (lamp, told) = device(LetIn::Unpaired(code.clone()), esp32).await;
    let (node, stranger) = (svrngs().await, svrngs().await);
    let asked = ask(&node, lamp.addr(), "GET /state HTTP/1.1\r\nx-svrngs-person: Bo\r\n\r\n").await;
    assert!(
        asked.starts_with("HTTP/1.1 403") && asked.contains("isn't paired yet"),
        "{asked}"
    );
    let wrong = ask(&node, lamp.addr(), &pair("aaaaaaaaaaaaaaaa")).await;
    assert!(
        wrong.starts_with("HTTP/1.1 403") && wrong.contains("isn't this lamp's pairing code"),
        "{wrong}"
    );
    let soon = ask(&node, lamp.addr(), &pair(code.as_str())).await;
    assert!(
        soon.starts_with("HTTP/1.1 429") && soon.contains("retry-after: 3"),
        "{soon}"
    );
    tokio::time::sleep(lamp::GUESS_EVERY).await;
    let paired = ask(&node, lamp.addr(), &pair(code.as_str())).await;
    assert!(
        paired.starts_with("HTTP/1.1 200") && paired.contains(&node.id().to_string()),
        "{paired}"
    );
    assert_eq!(told.kept.try_iter().collect::<Vec<_>>(), [node.id()]);
    let toggled = ask(
        &node,
        lamp.addr(),
        "POST /state HTTP/1.1\r\nx-svrngs-person: Bo\r\n\r\n",
    )
    .await;
    assert!(
        toggled.starts_with("HTTP/1.1 303") && toggled.contains(r#""asked_by":"Bo""#),
        "{toggled}"
    );
    assert_eq!(told.lit.try_iter().collect::<Vec<_>>(), [true]);
    let refused = ask(&stranger, lamp.addr(), &pair(code.as_str())).await;
    assert!(
        refused.contains("paired with another key") && refused.contains("BOOT"),
        "{refused}"
    );
}

#[tokio::test]
async fn on_the_esp32_s_tls_a_lamp_pairs_with_svrngs_once_then_lets_in_that_key_alone() {
    pairs_once_then_lets_in_that_key_alone(true).await;
}

#[tokio::test]
async fn on_iroh_s_own_tls_a_lamp_pairs_with_svrngs_once_then_lets_in_that_key_alone() {
    pairs_once_then_lets_in_that_key_alone(false).await;
}

#[tokio::test]
async fn a_lamp_booted_paired_refuses_any_pairing_ask_from_another_key() {
    let node = svrngs().await;
    let (lamp, told) = device(LetIn::One(node.id()), true).await;
    let again = ask(&node, lamp.addr(), &pair("anything")).await;
    assert!(
        again.starts_with("HTTP/1.1 200") && again.contains("lets in"),
        "{again}"
    );
    let stranger = ask(&svrngs().await, lamp.addr(), &pair("anything")).await;
    assert!(stranger.contains("paired with another key"), "{stranger}");
    assert!(told.kept.try_recv().is_err(), "a lamp booted paired kept a key");
}

#[test]
fn a_code_is_sixteen_letters_of_base32_and_reads_back() {
    let code = Code::from_random([0xff; 10]);
    assert_eq!(code.as_str(), "7777777777777777");
    assert_eq!(Code::from_random([0; 10]).as_str(), "aaaaaaaaaaaaaaaa");
    assert_eq!(Code::parse(code.as_str()), Some(code));
    assert_eq!(Code::parse("short"), None);
    assert_eq!(Code::parse("AAAAAAAAAAAAAAAA"), None);
}

/// The ESP32's relay check: relay.svrnme.sh's chain as served on 2026-12-10 holds; a self-signed one, same name, is refused.
#[test]
fn the_esp32_checks_its_relay_s_certificate_and_refuses_one_that_signs_itself() {
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    let verifier = tls::relay_tls()
        .server_cert_verifier(Arc::new(tls::provider()))
        .unwrap();
    let der = |name: &str| CertificateDer::from(std::fs::read(format!("tests/fixtures/{name}.der")).unwrap());
    let name = ServerName::try_from("relay.svrnme.sh").unwrap();
    let then = UnixTime::since_unix_epoch(std::time::Duration::from_secs(1_797_292_800)); // 2026-12-15
    let chain = [der("relay-1"), der("relay-2")];
    assert!(
        verifier
            .verify_server_cert(&der("relay-0"), &chain, &name, &[], then)
            .is_ok()
    );
    let refused = verifier.verify_server_cert(&der("self-signed"), &[], &name, &[], then);
    let words = format!("{refused:?}");
    assert!(
        words.contains("UnknownIssuer"),
        "a self-signed relay was not refused as unknown: {words}"
    );
}
