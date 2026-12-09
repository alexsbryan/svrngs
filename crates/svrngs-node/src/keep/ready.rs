// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whether a started program answers HTTP on its port: Keep's readiness wait, before its witness is read.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[expect(
    clippy::disallowed_methods,
    reason = "dial: local readiness, without share credentials"
)]
fn http(addr: &str, port: u16, path: &str, end: Instant) -> Result<u16, String> {
    let at = format!("{addr}:{port}");
    let sock = at.parse().map_err(|e| format!("{at}: {e}"))?;
    let left = || {
        end.saturating_duration_since(Instant::now())
            .max(Duration::from_micros(1))
    };
    let mut s = TcpStream::connect_timeout(&sock, left().min(Duration::from_secs(1)))
        .map_err(|e| format!("{at}: {e}"))?;
    s.set_write_timeout(Some(left()))
        .map_err(|e| e.to_string())?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: {at}\r\n\r\n").map_err(|e| format!("{at}: {e}"))?;
    let mut got = Vec::new();
    let mut buf = [0; 8192];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || got.len() >= 1_048_576 {
            return Err(format!("{at} did not finish a bounded HTTP reply"));
        }
        s.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
        let n = s.read(&mut buf).map_err(|e| format!("{at}: {e}"))?;
        got.extend_from_slice(&buf[..n]);
        if n == 0 || got.windows(2).any(|w| w == b"\r\n") {
            break;
        }
    }
    let got = String::from_utf8_lossy(&got);
    let (head, _) = got.split_once("\r\n").ok_or("did not answer HTTP")?;
    head.strip_prefix("HTTP/")
        .and_then(|h| h.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|s| (200..600).contains(s))
        .ok_or_else(|| "did not answer HTTP".into())
}

/// Wait for an HTTP answer, not merely an open socket. A known model is
/// ready when its health endpoint no longer says it is loading.
#[expect(
    clippy::disallowed_methods,
    reason = "the local readiness probe waits at the edge"
)]
pub(super) fn wait_for_answer(port: u16, llama: bool, within: Duration) -> bool {
    let end = Instant::now() + within;
    let path = if llama { "/health" } else { "/" };
    while Instant::now() < end {
        for addr in ["127.0.0.1", "[::1]"] {
            let answer = http(
                addr,
                port,
                path,
                end.min(Instant::now() + Duration::from_secs(1)),
            );
            tracing::debug!(port, addr, path, ?answer, "run: readiness answer");
            if answer.is_ok_and(|status| !llama || status == 200) {
                return true;
            }
        }
        std::thread::sleep(
            end.saturating_duration_since(Instant::now())
                .min(Duration::from_millis(250)),
        );
    }
    false
}
