//! A device lend: its file as an older svrngs reads it, and a fake lamp over loopback QUIC, reached, refused or away.

use std::net::SocketAddr;
use std::num::NonZeroU16;
use std::sync::Arc;

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointId, RelayMode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{Admits, Device, DeviceAlpn, Pipes, Ticket};
use crate::iroh::{IrohTransport, Net};
use crate::lend::{self, Audience, Lend, LendName, Program, Source, Terms};

const ALPN: &str = "demo/lamp/0";

#[test]
fn a_device_alpn_is_bounded_printable_and_never_svrngs_s_own() {
    assert!(DeviceAlpn::try_from(ALPN.to_string()).is_ok());
    for refused in ["", "has space", &"x".repeat(65)] {
        assert!(
            DeviceAlpn::try_from(refused.to_string()).is_err(),
            "{refused:?}"
        );
    }
    for own in crate::alpn::Alpn::ALL {
        let own = String::from_utf8(own.bytes().to_vec()).unwrap();
        let refused = DeviceAlpn::try_from(own.clone()).unwrap_err();
        assert!(
            refused.contains("svrngs's own protocol"),
            "{own}: {refused}"
        );
    }
}

fn lamp_at(id: EndpointId) -> Device {
    let addr = iroh::EndpointAddr::from_parts(id, []);
    let ticket = Ticket::try_from(String::from(Ticket(addr))).unwrap();
    Device {
        ticket,
        alpn: DeviceAlpn::try_from(ALPN.to_string()).unwrap(),
    }
}

fn lent(device: Device, port: NonZeroU16) -> Lend {
    Lend {
        name: LendName::parse("lamp").unwrap(),
        source: Source::Device(port, device),
        kind: Program::parse("lamp").unwrap(),
        terms: Terms {
            audience: Audience::Selected(vec!["g".into()]),
            ..Terms::default()
        },
    }
}

fn published(dir: &std::path::Path, lend: Lend) {
    let rev = lend::revision(dir, &lend.name).unwrap();
    lend::publish(dir, lend, rev, (lend::Credentials::Replace(None), false)).unwrap();
}

#[test]
fn a_device_lend_reads_back_as_written_and_an_older_svrngs_refuses_it() {
    let root = tempfile::tempdir().unwrap();
    let device = lamp_at(iroh::SecretKey::generate().public());
    let port = NonZeroU16::new(18140).unwrap();
    published(root.path(), lent(device.clone(), port));
    let read = lend::read(root.path(), &LendName::parse("lamp").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(read.device(), Some((port, &device)));
    assert_eq!(
        read.program_port(),
        None,
        "no program is judged on a device's port"
    );
    // An older svrngs takes only port, raw and kind as the head: `device` lands in the terms, which refuse it.
    let text = std::fs::read_to_string(lend::lends_dir(root.path()).join("lamp.json")).unwrap();
    let mut file: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).unwrap();
    for head in ["port", "raw", "kind"] {
        file.remove(head);
    }
    let older = serde_json::from_value::<Terms>(file.into()).unwrap_err();
    assert!(
        older.to_string().contains("unknown field `device`"),
        "{older}"
    );
}

#[test]
fn a_device_lend_that_says_raw_too_is_refused() {
    let root = tempfile::tempdir().unwrap();
    published(
        root.path(),
        lent(
            lamp_at(iroh::SecretKey::generate().public()),
            NonZeroU16::new(18141).unwrap(),
        ),
    );
    let path = lend::lends_dir(root.path()).join("lamp.json");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replacen('{', "{\"raw\": \"tcp\",", 1);
    std::fs::write(&path, text).unwrap();
    let refused = lend::read(root.path(), &LendName::parse("lamp").unwrap()).unwrap_err();
    assert!(
        refused.to_string().contains("never with `raw`"),
        "{refused}"
    );
}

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
async fn lamp(allowed: EndpointId) -> Endpoint {
    let endpoint = loopback(vec![ALPN.as_bytes().to_vec()]).await;
    serve_lamp(endpoint.clone(), allowed);
    endpoint
}

/// The fake lamp's answers on `endpoint`, for `allowed` alone.
fn serve_lamp(endpoint: Endpoint, allowed: EndpointId) {
    let accepting = endpoint;
    tokio::spawn(async move {
        while let Some(incoming) = accepting.accept().await {
            let Ok(conn) = incoming.await else { continue };
            if conn.remote_id() != allowed {
                conn.close(403u32.into(), b"not let in");
                continue;
            }
            tokio::spawn(async move {
                while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                    // A head can arrive in pieces (seen in the spike): read to its blank line.
                    let mut asked = Vec::new();
                    while !asked.ends_with(b"\r\n\r\n") {
                        let mut piece = [0; 4096];
                        match AsyncReadExt::read(&mut recv, &mut piece).await {
                            Ok(n) if n > 0 => asked.extend(&piece[..n]),
                            _ => break,
                        }
                    }
                    let asked = String::from_utf8_lossy(&asked).to_lowercase();
                    let person = asked
                        .lines()
                        .find_map(|l| l.strip_prefix("x-svrngs-person: "))
                        .unwrap_or("nobody");
                    let body = format!("the lamp is on, {person}");
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = send.write_all(answer.as_bytes()).await;
                    let _ = send.finish();
                }
            });
        }
    });
}

/// The node's transport, and a lamp `lamp_for` makes for its key, named by its full address as a ticket holds it.
async fn met(
    lamp_for: impl AsyncFnOnce(EndpointId) -> Endpoint,
) -> (Arc<IrohTransport>, Endpoint, Device) {
    let node = Arc::new(IrohTransport::new(loopback(Vec::new()).await));
    let lamp = lamp_for(node.id()).await;
    let ticket = Ticket::try_from(String::from(Ticket(lamp.addr()))).unwrap();
    let device = Device {
        ticket,
        alpn: DeviceAlpn::try_from(ALPN.to_string()).unwrap(),
    };
    (node, lamp, device)
}

const ASK: &[u8] =
    b"GET / HTTP/1.1\r\nhost: lamp\r\nx-svrngs-person: Bo\r\nconnection: close\r\n\r\n";

#[tokio::test]
async fn the_door_s_stream_reaches_the_device_by_its_key_and_comes_back() {
    let (node, _lamp, device) = met(async |key| lamp(key).await).await;
    let dir = tempfile::tempdir().unwrap();
    let lend = lent(device.clone(), NonZeroU16::new(18140).unwrap());
    assert_eq!(lend.program_port(), None);
    let at = |lend| crate::door::bound::Target((node.as_ref(), dir.path(), lend));
    let mut udp = lend.clone();
    udp.source = Source::Raw(lend::Raw::Udp, lend.port().unwrap());
    assert!(matches!(
        at(&udp).open().await,
        Err(crate::door::bound::Unsent::Away)
    ));
    let carried = Lend::carried("lamp", "g").unwrap();
    assert!(matches!(
        at(&carried).open().await,
        Err(crate::door::bound::Unsent::Away)
    ));
    let target = at(&lend);
    let (using, _ended) = crate::door::Using::spawn(None);
    assert_eq!(target.probe(&using).await, None);
    assert_eq!(at(&carried).probe(&using).await, None);
    let mut stream = target.open().await.expect("a stream to the lamp").stream();
    stream.write_all(ASK).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
    assert_eq!(node.device_admits(&device).await.0, Admits::Lets);
}

#[tokio::test]
async fn a_device_that_lets_in_another_key_is_said_to_refuse_this_computer() {
    let (node, _lamp, device) =
        met(async |_| lamp(iroh::SecretKey::generate().public()).await).await;
    assert_eq!(
        node.device_admits(&device).await,
        (Admits::Refuses, "not let in".into())
    );
    let said = super::words(
        Some("Bo"),
        &LendName::parse("lamp").unwrap(),
        Admits::Refuses,
    );
    assert!(said.contains("doesn’t let Bo’s computer in"), "{said}");
}

/// The pipe a node holds for `device`'s lend in `dir`, at the port its file records, and one ask of it there.
async fn asked_of_pipe(
    node: Arc<IrohTransport>,
    dir: &std::path::Path,
    device: Device,
) -> (Pipes, String) {
    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = NonZeroU16::new(free.local_addr().unwrap().port()).unwrap();
    drop(free);
    published(dir, lent(device, port));
    let relay = crate::guest::RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let pipes = Pipes::start(node, dir.to_path_buf(), relay).await;
    let at = lend::read(dir, &LendName::parse("lamp").unwrap())
        .unwrap()
        .unwrap()
        .port()
        .unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "a test: the local program a pipe serves, no share's port"
    )]
    let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", at.get()))
        .await
        .unwrap();
    tcp.write_all(ASK).await.unwrap();
    let mut answer = String::new();
    tcp.read_to_string(&mut answer).await.unwrap();
    (pipes, answer)
}

#[tokio::test]
async fn the_pipe_carries_a_local_connection_to_the_device_untouched() {
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |key| lamp(key).await).await;
    let (_pipes, answer) = asked_of_pipe(node, root.path(), device).await;
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
}

#[tokio::test]
async fn a_pipe_to_a_device_that_refuses_this_computer_is_a_502_naming_its_key() {
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) =
        met(async |_| lamp(iroh::SecretKey::generate().public()).await).await;
    let key = node.id().to_string();
    let (_pipes, answer) = asked_of_pipe(node, root.path(), device).await;
    assert!(answer.starts_with("HTTP/1.1 502 Bad Gateway"), "{answer}");
    assert!(
        answer.contains(&format!("set it to let in {key}")),
        "{answer}"
    );
}

#[tokio::test]
async fn a_pipe_whose_port_was_taken_at_start_moves_to_a_fresh_one_written_in_its_file() {
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |key| lamp(key).await).await;
    let taken = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = NonZeroU16::new(taken.local_addr().unwrap().port()).unwrap();
    published(root.path(), lent(device, port));
    let relay = crate::guest::RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let _pipes = Pipes::start(node, root.path().to_path_buf(), relay).await;
    let now = lend::read(root.path(), &LendName::parse("lamp").unwrap())
        .unwrap()
        .unwrap();
    assert_ne!(
        now.port(),
        Some(port),
        "a port another program holds is never the pipe's"
    );
}

/// A device as a starter pairs: any key may send the code once to `PAIR_PATH`; the first right one is let in from then
/// on, alone, and the code is spent.
async fn pairing(code: &'static str) -> Endpoint {
    let endpoint = loopback(vec![ALPN.as_bytes().to_vec()]).await;
    let (accepting, paired) = (endpoint.clone(), tokio::sync::watch::Sender::new(None));
    tokio::spawn(async move {
        while let Some(incoming) = accepting.accept().await {
            let Ok(conn) = incoming.await else { continue };
            let held = *paired.borrow();
            if held.is_some_and(|key| key != conn.remote_id()) {
                conn.close(403u32.into(), b"paired with another key");
                continue;
            }
            let paired = paired.clone();
            tokio::spawn(async move {
                while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                    if paired.borrow().is_some_and(|key| key != conn.remote_id()) {
                        conn.close(403u32.into(), b"paired with another key");
                        break;
                    }
                    let mut asked = Vec::new();
                    let _ = (&mut recv).take(4096).read_to_end(&mut asked).await;
                    let asked = String::from_utf8_lossy(&asked);
                    let pairs = asked.starts_with(&format!("POST {} ", super::PAIR_PATH));
                    let right = pairs && asked.ends_with(&format!("\r\n\r\n{code}"));
                    let answer = match paired.borrow().is_none() && right {
                        true => {
                            paired.send_replace(Some(conn.remote_id()));
                            "HTTP/1.1 204 No Content\r\n\r\n".to_string()
                        }
                        false => "HTTP/1.1 403 Forbidden\r\ncontent-length: 19\r\n\r\nthat code is spent.".into(),
                    };
                    let _ = send.write_all(answer.as_bytes()).await;
                    let _ = send.finish();
                }
            });
        }
    });
    endpoint
}

fn asked(device: Device, pair: &str) -> super::Asked {
    super::Asked {
        device,
        kind: Program::parse("lamp").unwrap(),
        name: LendName::parse("lamp").unwrap(),
        groups: vec!["g".into()],
        pair: Some(super::PairCode::try_from(pair.to_string()).unwrap()),
    }
}

async fn pipes_in(node: Arc<IrohTransport>, dir: &std::path::Path) -> Pipes {
    let relay = crate::guest::RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    Pipes::start(node, dir.to_path_buf(), relay).await
}

#[tokio::test]
async fn a_device_paired_by_its_code_lets_in_this_computer_alone_and_is_lent() {
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |_| pairing("ab-12").await).await;
    let pipes = pipes_in(node, root.path()).await;
    let shared = shared(&pipes, asked(device, "ab-12")).await.unwrap();
    assert_eq!(
        (shared.this_computer, shared.anyone),
        (Admits::Lets, Ok(Admits::Refuses))
    );
    assert!(lend::read(root.path(), &shared.name)
        .unwrap()
        .is_some_and(|l| l.device().is_some()));
}

#[tokio::test]
async fn a_wrong_or_spent_pairing_code_is_refused_in_words_and_nothing_is_lent() {
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |_| pairing("ab-12").await).await;
    let pipes = pipes_in(node, root.path()).await;
    let wrong = shared(&pipes, asked(device.clone(), "zz-99"))
        .await
        .unwrap_err();
    assert!(
        wrong.contains("didn't take that pairing code (403: that code is spent.)"),
        "{wrong}"
    );
    let other = Arc::new(IrohTransport::new(loopback(Vec::new()).await));
    let elsewhere = pipes_in(other, tempfile::tempdir().unwrap().path()).await;
    shared(&elsewhere, asked(device.clone(), "ab-12"))
        .await
        .unwrap();
    let spent = shared(&pipes, asked(device, "ab-12")).await.unwrap_err();
    assert!(spent.contains("paired with another key already"), "{spent}");
    assert!(spent.contains("Unpair it at the device"), "{spent}");
    assert!(lend::read(root.path(), &LendName::parse("lamp").unwrap())
        .unwrap()
        .is_none());
}

/// **A device homed on a relay the node doesn't use is reached all the same**, so each new iroh proves it again.
#[tokio::test]
async fn a_device_homed_on_a_relay_outside_the_node_s_is_reached_by_its_ticket() {
    use iroh_relay::server::{RelayConfig as RelayServer, Server, ServerConfig};
    let relay = async || {
        let mut config = ServerConfig::default();
        config.relay = Some(RelayServer::new(SocketAddr::from(([127, 0, 0, 1], 0))));
        let server = Server::spawn(config).await.unwrap();
        let url = format!("http://{}/", server.http_addr().unwrap());
        (server, url)
    };
    let ((_ours, ours), (_theirs, theirs)) = (relay().await, relay().await);
    let cfg = crate::guest::RelayConfig {
        relay_urls: vec![ours],
        n0_services: false,
        loopback_only: true,
    };
    let node = crate::guest::build_relayed_endpoint(iroh::SecretKey::generate(), Vec::new(), &cfg)
        .await
        .unwrap();
    let node = IrohTransport::new(node);
    let home: iroh::RelayUrl = theirs.parse().unwrap();
    let builder = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([home.clone()]));
    let lamp_at = builder
        .alpns(vec![ALPN.as_bytes().to_vec()])
        .clear_ip_transports()
        .bind()
        .await
        .unwrap();
    lamp_at.online().await;
    serve_lamp(lamp_at.clone(), node.id());
    let only_relay =
        iroh::EndpointAddr::from_parts(lamp_at.id(), [iroh::TransportAddr::Relay(home)]);
    let device = Device {
        ticket: Ticket(only_relay),
        alpn: DeviceAlpn::try_from(ALPN.to_string()).unwrap(),
    };
    let mut stream = node
        .device(&device)
        .await
        .expect("a stream over the device's own relay");
    stream.write_all(ASK).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
}

/// **A lends folder unreadable at start binds no pipe; sharing the device again binds it**, at the port `share` prints.
#[cfg(unix)]
#[tokio::test]
async fn a_pipe_unbound_at_start_is_bound_when_the_device_is_shared_again() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |key| lamp(key).await).await;
    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = NonZeroU16::new(free.local_addr().unwrap().port()).unwrap();
    drop(free);
    published(root.path(), lent(device.clone(), port));
    let lends = lend::lends_dir(root.path());
    let mode = |m| std::fs::set_permissions(&lends, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    let pipes = pipes_in(node, root.path()).await;
    mode(0o755);
    let mut again = asked(device, "unused");
    again.pair = None;
    let shared = shared(&pipes, again).await.unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "a test: the local program a pipe serves, no share's port"
    )]
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", shared.port.get())).await;
    let mut tcp = tcp.expect("the pipe `share` names, bound");
    tcp.write_all(ASK).await.unwrap();
    let mut answer = String::new();
    tcp.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
}

/// **No throwaway key is could-not-judge, never a verdict**: whether the device lets in anyone is unknown, and why.
#[tokio::test]
async fn no_throwaway_key_leaves_whether_it_lets_in_anyone_unjudged() {
    let (_node, _lamp, device) = met(async |key| lamp(key).await).await;
    let unjudged = super::anyone(Err("no socket".into()), &device).await;
    assert_eq!(unjudged, Err("no socket".into()));
}

#[tokio::test]
async fn page_reviews_without_pairing_then_creates_once_and_keeps_the_code_out_of_replies() {
    let dir = tempfile::tempdir().unwrap();
    let (node, _lamp, device) = met(async |_| pairing("ab-12").await).await;
    let pipes = pipes_in(node, dir.path()).await;
    let line = format!("svrngs share {} --alpn {ALPN}", String::from(device.ticket));
    for bad in [
        format!("{line} --group other"),
        format!("{line} --pair a ; exit"),
        format!("{line}\n{line}"),
        format!("{line}\n--pair code"),
        "svrngs share bad --alpn a".to_owned(),
    ] {
        assert!(super::from_line(&bad).is_err());
    }
    assert!(super::from_line(&line).unwrap().pair.is_none());
    let parsed = |code| super::from_line(&format!("share: {line} --pair {code}")).unwrap();
    let preview = parsed("ab-12");
    assert!(lend::read(dir.path(), &preview.name).unwrap().is_none());
    let wrong = super::from_page(&pipes, parsed("zz-99"), vec!["g".into()])
        .await
        .unwrap_err();
    assert!(!wrong.contains("zz-99"));
    let first = super::from_page(&pipes, parsed("ab-12"), vec!["g".into()])
        .await
        .unwrap();
    assert!(!first.to_string().contains("ab-12"));
    assert!(!first.to_string().contains("endpoint"));
    let rev = lend::revision(dir.path(), &preview.name).unwrap();
    assert!(
        super::from_page(&pipes, parsed("ab-12"), vec!["another".into()])
            .await
            .is_err()
    );
    assert_eq!(lend::revision(dir.path(), &preview.name).unwrap(), rev);
}

async fn shared(pipes: &super::Pipes, asked: super::Asked) -> Result<super::Shared, String> {
    super::install(pipes, asked, super::Entry::Command).await
}

#[tokio::test]
async fn the_page_shares_an_already_authorized_endpoint_without_a_code() {
    let dir = tempfile::tempdir().unwrap();
    let (node, _device, device) = met(async |key| lamp(key).await).await;
    let pipes = pipes_in(node, dir.path()).await;
    let line = format!("svrngs share {} --alpn {ALPN}", String::from(device.ticket));
    let ask = super::from_line(&line).unwrap();
    let name = ask.name.clone();
    let outcome = super::from_page(&pipes, ask, vec!["g".into()])
        .await
        .unwrap();
    assert!(outcome["said"]
        .as_str()
        .unwrap()
        .contains("accepted this computer"));
    assert!(!outcome.to_string().contains("Paired"));
    let saved = lend::read(dir.path(), &name).unwrap().unwrap();
    let port = saved.port().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test connects to the saved pipe on loopback"
    )]
    let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port.get()))
        .await
        .unwrap();
    tcp.write_all(ASK).await.unwrap();
    let mut answer = String::new();
    tcp.read_to_string(&mut answer).await.unwrap();
    assert!(answer.ends_with("the lamp is on, bo"), "{answer}");
}
