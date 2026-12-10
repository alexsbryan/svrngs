//! Each connection to a loopback port becomes one bi-stream to an iroh device, bytes untouched, headers too (README.md).
#![deny(unsafe_code)]

use iroh::endpoint::ConnectionError;
use iroh::{Endpoint, EndpointAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

/// How long a dial waits for the device's handshake: past it the asker gets words, never a hang.
pub const CONNECT_WITHIN: Duration = Duration::from_secs(10);

/// Forwards every connection `listener` takes to `device` on `alpn`, as `endpoint`'s key.
pub async fn serve(endpoint: Endpoint, device: EndpointAddr, alpn: Vec<u8>, listener: TcpListener) {
    while let Ok((tcp, _)) = listener.accept().await {
        let (endpoint, device, alpn) = (endpoint.clone(), device.clone(), alpn.clone());
        tokio::spawn(async move {
            let (from, mut to) = tcp.into_split();
            if let Err(words) = pipe(&endpoint, device, &alpn, from, &mut to).await {
                eprintln!("iroh-forwarder: answered 502: {words}");
                let _ = to.write_all(&problem(&words)).await;
            }
            let _ = to.shutdown().await;
        });
    }
}

/// Ok once the device's answer is passing through; the words for the asker where it never began.
async fn pipe(
    endpoint: &Endpoint,
    device: EndpointAddr,
    alpn: &[u8],
    mut from: OwnedReadHalf,
    to: &mut OwnedWriteHalf,
) -> Result<(), String> {
    let (id, on) = (device.id, String::from_utf8_lossy(alpn));
    let conn = match tokio::time::timeout(CONNECT_WITHIN, endpoint.connect(device, alpn)).await {
        Err(_) => {
            return Err(format!(
                "Waited {}s for the device {id} to answer on {on}. It may be off or away from its network.",
                CONNECT_WITHIN.as_secs()
            ));
        }
        Ok(Err(e)) => return Err(format!("Couldn't reach the device {id} on {on}: {e}.")),
        Ok(Ok(conn)) => conn,
    };
    // A device that lets in other keys closes right after the handshake: its close says so, a stream error does not.
    let unanswered = |e: String| match conn.close_reason() {
        Some(ConnectionError::ApplicationClosed(c)) => format!(
            "The device {id} closed the connection without answering: \"{}\". If it lets in one key, let in this computer's: {}.",
            String::from_utf8_lossy(&c.reason),
            endpoint.id()
        ),
        _ => format!("The device {id} didn't answer on {on}: {e}."),
    };
    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| unanswered(e.to_string()))?;
    let up = tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from, &mut send).await;
        let _ = send.finish();
    });
    let mut first = vec![0; 16 * 1024];
    let read = AsyncReadExt::read(&mut recv, &mut first).await;
    let n = match read {
        Ok(0) => Err(unanswered("it ended the stream".into())),
        Ok(n) => Ok(n),
        Err(e) => Err(unanswered(e.to_string())),
    }
    .inspect_err(|_| up.abort())?;
    let _ = to.write_all(&first[..n]).await;
    let _ = tokio::io::copy(&mut recv, to).await;
    // The device has said all it will; an asker that keeps its side open must not hold the answer back.
    up.abort();
    Ok(())
}

/// A 502 with a Problem Details body (RFC 9457), as apps/forwarder answers for a device that doesn't.
fn problem(words: &str) -> Vec<u8> {
    let body = serde_json::json!({"title": "The device didn't answer", "status": 502, "detail": words}).to_string();
    format!(
        "HTTP/1.1 502 Bad Gateway\r\ncontent-type: application/problem+json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}
