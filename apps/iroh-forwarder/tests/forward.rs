//! A device and the forwarder in one process: a request round-trips with its person; a refused key is a 502 with words.

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointId, RelayMode};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const ALPN: &[u8] = b"demo/lamp/0";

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

/// The fake lamp: lets in `allowed` alone, and answers each stream with the `x-svrngs-person` it was sent.
async fn device(allowed: EndpointId) -> Endpoint {
    let endpoint = loopback(vec![ALPN.to_vec()]).await;
    let accepting = endpoint.clone();
    tokio::spawn(async move {
        while let Some(incoming) = accepting.accept().await {
            let Ok(conn) = incoming.await else { continue };
            if conn.remote_id() != allowed {
                conn.close(403u32.into(), b"not let in");
                continue;
            }
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                // A head can arrive in pieces (seen in the spike): read to its blank line.
                let mut asked = Vec::new();
                while !asked.ends_with(b"\r\n\r\n") {
                    let mut piece = [0; 4096];
                    let n = AsyncReadExt::read(&mut recv, &mut piece).await.unwrap();
                    assert_ne!(n, 0, "the stream ended before the request's head did");
                    asked.extend(&piece[..n]);
                }
                let asked = String::from_utf8_lossy(&asked).to_lowercase();
                let person = asked
                    .lines()
                    .find_map(|l| l.strip_prefix("x-svrngs-person: "))
                    .unwrap_or("nobody");
                let body = format!("the lamp is on, {person}");
                let answer = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len());
                send.write_all(answer.as_bytes()).await.unwrap();
                send.finish().unwrap();
            }
        }
    });
    endpoint
}

/// The forwarder on a loopback port, dialing the device `device_for` makes for its key; the answer to one GET carrying `x-svrngs-person`.
async fn asked(device_for: impl AsyncFnOnce(EndpointId) -> Endpoint) -> String {
    let forwarder = loopback(vec![]).await;
    let device = device_for(forwarder.id()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(iroh_forwarder::serve(forwarder, device.addr(), ALPN.to_vec(), listener));
    #[expect(
        clippy::disallowed_methods,
        reason = "the test is the asker the door would be; no share's port"
    )]
    let mut tcp = tokio::net::TcpStream::connect(at).await.unwrap();
    tcp.write_all(b"GET / HTTP/1.1\r\nhost: lamp\r\nx-svrngs-person: Bo\r\nconnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut answer = String::new();
    tcp.read_to_string(&mut answer).await.unwrap();
    answer
}

#[tokio::test]
async fn a_request_reaches_the_device_with_its_person_and_comes_back() {
    let answer = asked(async |forwarder| device(forwarder).await).await;
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
}

#[tokio::test]
async fn a_device_that_lets_in_another_key_is_a_502_with_words() {
    let stranger = iroh::SecretKey::generate().public();
    let answer = asked(async |_| device(stranger).await).await;
    assert!(answer.starts_with("HTTP/1.1 502 Bad Gateway"), "{answer}");
    assert!(
        answer.contains("closed the connection without answering: \\\"not let in\\\""),
        "{answer}"
    );
    assert!(answer.contains("let in this computer's"), "{answer}");
}
