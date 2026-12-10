//! `iroh-forwarder <ticket> <alpn> <port> [--key <file>] [--relay <url>]`: a device that runs iroh, on 127.0.0.1:<port>.
#![deny(unsafe_code)]

use iroh::endpoint::presets;
use iroh::{Endpoint, RelayMode, SecretKey};
use iroh_tickets::endpoint::EndpointTicket;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const USAGE: &str = "usage: iroh-forwarder <ticket> <alpn> <port> [--key <file>] [--relay <url>]";

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let [ticket, alpn, port] = [0, 1, 2].map(|i| args.get(i).filter(|a| !a.starts_with("--")).cloned());
    let (Some(ticket), Some(alpn), Some(port)) = (ticket, alpn, port) else {
        return Err(USAGE.into());
    };
    let ticket: EndpointTicket = ticket.parse().map_err(|e| format!("That ticket doesn't read: {e}"))?;
    let port: u16 = port.parse().map_err(|_| format!("{port} is no port: {USAGE}"))?;
    let relay = flag("--relay").unwrap_or("https://relay.svrnme.sh/".into());
    let relay = relay.parse().map_err(|e| format!("{relay} is no relay address: {e}"))?;
    let key = held_key(&flag("--key").unwrap_or("iroh-forwarder.key".into()))?;
    // svrngs's own endpoint, minus its protocols: Minimal, one relay, no lookup; it offers no ALPN, so nothing dials in.
    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(RelayMode::custom([relay]));
    let endpoint = endpoint
        .bind()
        .await
        .map_err(|e| format!("iroh would not start: {e}"))?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await;
    let listener = listener.map_err(|e| format!("127.0.0.1:{port} is taken or refused: {e}"))?;
    println!("Let this key in on the device: {}", endpoint.id());
    println!(
        "Forwarding 127.0.0.1:{port} to {} on {alpn}. Lend it with:",
        ticket.endpoint_addr().id
    );
    println!("  svrngs share {port} --program <name> --group <group>");
    iroh_forwarder::serve(endpoint, ticket.endpoint_addr().clone(), alpn.into_bytes(), listener).await;
    Ok(())
}

/// The forwarder's own key, made once and kept in `path`, readable by this account alone, so the device lets in one key.
fn held_key(path: &str) -> Result<SecretKey, String> {
    if let Ok(bytes) = std::fs::read(path) {
        let bytes: [u8; 32] = bytes
            .try_into()
            .map_err(|_| format!("{path} is not a key: move it away to make one"))?;
        return Ok(SecretKey::from_bytes(&bytes));
    }
    let key = SecretKey::generate();
    let kept = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    kept.and_then(|mut file| file.write_all(&key.to_bytes()))
        .map_err(|e| format!("couldn't keep a key at {path}: {e}"))?;
    Ok(key)
}
