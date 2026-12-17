// SPDX-License-Identifier: AGPL-3.0-or-later
//! Demo 3 at the door (HOUSE_ACCESS_RIGOR.md §3): only the exact declared command reaches apps/airlock-sim, whose log
//! records each effect.

use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use svrngs_core::alpn::Alpn;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{origins, World, NS};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// The printer's own declaration, as its lender wrote it in the lend's Head.
fn declared(port: u16, groups: &[&str]) -> serde_json::Value {
    serde_json::json!({ "port": port, "kind": "airlock", "refused": [], "groups": groups,
        "governed": { "v": 1, "resource": "printer", "reads": ["/status"], "commands": [
            { "verb": "set_temperature", "key": { "name": "celsius", "unit": "celsius", "min": 0, "max": 260, "step": 5, "may_lower": false } },
            { "verb": "list_files" } ] } })
}

/// The simulator, built and started on a port of its own: its sensor file and its log.
async fn printer(
    dir: &std::path::Path,
) -> (
    tokio::process::Child,
    u16,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = std::process::Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "airlock-sim"])
        .current_dir(&root)
        .status();
    assert!(built.is_ok_and(|s| s.success()), "airlock-sim builds");
    let (sensor, log) = (dir.join("sensor"), dir.join("effects.jsonl"));
    std::fs::write(&sensor, format!("200 {}", now())).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let child = tokio::process::Command::new(root.join("target/debug/airlock-sim"))
        .args(["--listen", &port.to_string()])
        .arg("--sensor")
        .arg(&sensor)
        .arg("--log")
        .arg(&log)
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    (child, port, sensor, log)
}

/// Each line the simulator logged: a command that ran, or one it dropped.
fn effects(log: &std::path::Path) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// One request on an open connection `sock` to the door, its answer read whole by its length: status and body.
async fn on(
    sock: &mut tokio::net::TcpStream,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> (u16, String) {
    let ask = format!(
        "{method} {path} HTTP/1.1\r\nHost: local\r\n{headers}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    loop {
        let mut chunk = [0u8; 4096];
        let n = tokio::time::timeout(Duration::from_secs(10), sock.read(&mut chunk))
            .await
            .unwrap()
            .unwrap();
        assert!(
            n > 0,
            "the door closed the connection: {}",
            String::from_utf8_lossy(&got)
        );
        got.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&got).into_owned();
        if let Some(split) = text.find("\r\n\r\n") {
            let length = super::header_values(&text[..split], "content-length")
                .first()
                .and_then(|l| l.parse().ok())
                .unwrap_or(0);
            if got.len() >= split + 4 + length {
                let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
                return (status, text[split + 4..].to_string());
            }
        }
    }
}

const JSON: &str = "Content-Type: application/json\r\n";
const SET: &str = "/lend/printer/ops/v1/set_temperature";

/// Owner's approval alone: permitted, one effect; withdrawn, none, on an open connection too; hot or stale, dropped,
/// never replayed.
#[tokio::test(flavor = "multi_thread")]
async fn the_printer_takes_one_exact_command_while_permitted_and_drops_it_when_hot() {
    let world = World::new(|_| {}).await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, sensor, log) = printer(dir.path()).await;
    world.lend("printer", declared(port, &[NS]));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let ran = |log: &std::path::Path| effects(log).iter().filter(|e| e["ran"].is_string()).count();

    // Permitted and under the cutoff: one command, one effect.
    let (status, said) = on(&mut sock, "POST", SET, JSON, r#"{"celsius":240}"#).await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(ran(&log), 1, "one effect at the printer");
    // The same request in any other form reaches nothing.
    for (path, headers, body) in [
        (format!("{SET}?celsius=300"), JSON, r#"{"celsius":240}"#),
        (SET.to_string(), JSON, r#"{"celsius":300}"#),
        (SET.to_string(), JSON, r#"{"celsius":240,"celsius":260}"#),
        ("/lend/printer/ops/v1/eject".to_string(), JSON, "{}"),
        (
            SET.to_string(),
            "Content-Type: text/plain\r\n",
            r#"{"celsius":240}"#,
        ),
    ] {
        let (status, said) = on(&mut sock, "POST", &path, headers, body).await;
        assert!(
            (400..500).contains(&status),
            "{path} {body}: {status} {said}"
        );
    }
    assert_eq!(effects(&log).len(), 1, "nothing else reached the printer");
    let (status, said) = on(&mut sock, "GET", "/lend/printer/status", "", "").await;
    assert_eq!(status, 200, "{said}");
    let read: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(
        (
            read["measured_celsius"].as_f64(),
            read["target_celsius"].as_i64()
        ),
        (Some(200.0), Some(240)),
        "measured, apart from what was asked"
    );

    // Its owner withdraws: the next command on this open connection is refused before the printer.
    world.lend("printer", declared(port, &[]));
    let (status, _) = on(&mut sock, "POST", SET, JSON, r#"{"celsius":240}"#)
        .await
        .clone();
    assert!((400..500).contains(&status), "withdrawn: {status}");
    assert_eq!(effects(&log).len(), 1, "withdrawn: nothing sent");
    world.lend("printer", declared(port, &[NS]));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    assert_eq!(
        on(&mut sock, "POST", SET, JSON, r#"{"celsius":240}"#)
            .await
            .0,
        200,
        "restored"
    );

    // At 260 °C measured, or no fresh reading, the printer drops it itself, permitted or not; cooling replays nothing.
    std::fs::write(&sensor, format!("260 {}", now())).unwrap();
    assert_eq!(
        on(&mut sock, "POST", SET, JSON, r#"{"celsius":100}"#)
            .await
            .0,
        409,
        "dropped at 260 though 100 was asked"
    );
    std::fs::write(&sensor, format!("150 {}", now() - 60)).unwrap();
    assert_eq!(
        on(&mut sock, "POST", SET, JSON, r#"{"celsius":100}"#)
            .await
            .0,
        409,
        "dropped without a fresh reading"
    );
    std::fs::write(&sensor, format!("150 {}", now())).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(ran(&log), 2, "cooling replayed nothing");
    assert_eq!(
        on(&mut sock, "POST", SET, JSON, r#"{"celsius":100}"#)
            .await
            .0,
        200,
        "a fresh request runs"
    );
    assert_eq!(ran(&log), 3);
    assert_eq!(
        on(&mut sock, "GET", "/lend/printer/status", "", "").await.0,
        200,
        "status reads go on"
    );
    let _ = origins::byte_at(0);
}
