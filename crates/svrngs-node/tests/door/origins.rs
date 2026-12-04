// SPDX-License-Identifier: AGPL-3.0-or-later
// `picky_origin`: ported from commonwealth-ai commonwealth/crates/commonwealth-rails/tests/two_daemons.rs@e1a43bcd2
// `byte_at`, `parse_range`, `serve_http`: ported from commonwealth-ai commonwealth/crates/commonwealth-transport/examples/media_bridge_bench.rs@e1a43bcd2
//! The services the door's tests lend: upstream's two fixtures (PLAN §4,
//! U3's inventory, its fixture row), and two of the door's own.
//!
//! Edits to upstream's: `picky_origin` (two_daemons.rs:208-255) kept but for
//! `use` lines and the header it judges, a parameter here; the Range origin
//! (media_bridge_bench.rs:93-100, 211-325) loses its pacing (`Pacing`, the
//! stall and the rate), its 256 KiB `CHUNK` kept, and serves one file from a
//! listener on 127.0.0.1:0 this file binds (`range_origin`), where upstream's
//! `origin` read its port and file from flags, and keeps each request head
//! it reads (`kept_range_origin`, u4-6), but svrngs's own ask for the lend's
//! tile, answered no tile (`tile_ask`).

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

// Its own copy: each binary that includes this file names its modules
// its own way, and its test waits on the one hang guard.
#[allow(
    clippy::duplicate_mod,
    reason = "the one hang guard, where a binary holds timing.rs already or not"
)]
#[path = "../common/timing.rs"]
mod timing;

/// Read/write granularity. 256 KiB is large enough that the syscall rate
/// is not the ceiling and small enough that a stall is still visible as a
/// gap between arrivals rather than smeared inside one read.
const CHUNK: usize = 256 * 1024;

/// Byte at absolute offset `i`. Position-dependent so ANY range can be
/// verified without holding the file, and so a splice that reorders,
/// duplicates or drops a window is caught at the first wrong byte rather
/// than only in a whole-file digest.
pub fn byte_at(i: u64) -> u8 {
    (i.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
        >> 33) as u8
}

/// An origin that authenticates its OWN clients, like Jellyfin does. Answers
/// 200 only when `X-Emby-Token` carries exactly `token`, 401 otherwise —
/// including when the header is absent, and including when it appears twice
/// with the wrong value first.
///
/// It is the JUDGE of this test. A permissive origin would return 200 whether
/// or not the header arrived, which is exactly the blunt predicate the first
/// draft of this campaign shipped with.
/// (svrngs: the header it judges is `header`, lowercase.)
pub async fn picky_origin(header: &'static str, token: &'static str) -> std::net::SocketAddr {
    let mut listener = Listener::bind().await;
    let addr = match listener.local_addr() {
        Ok(a) => a,
        Err(e) => panic!("the picky origin has no local addr: {e}"),
    };
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let want = format!("{header}: {token}\r\n");
                // EXACTLY ONE token line, and it is the holder's. Two lines
                // would mean the viewer's copy survived beside ours.
                let ok = head.matches(&format!("{header}:")).count() == 1 && head.contains(&want);
                let body = if ok { "OK" } else { "NO" };
                let status = if ok { "200 OK" } else { "401 Unauthorized" };
                let _ = sock
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await;
                let _ = sock.flush().await;
            });
        }
    });
    addr
}

/// Upstream's Range origin over one file of `total` bytes at `file`, on a
/// port of its own.
pub async fn range_origin(file: std::path::PathBuf, total: u64) -> SocketAddr {
    kept_range_origin(file, total).await.0
}

/// [`range_origin`], keeping every request head it is sent for the test to
/// read: the browser's runtime test (u4-6) reads which key each door named.
pub async fn kept_range_origin(
    file: std::path::PathBuf,
    total: u64,
) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let file = Arc::new(file);
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _peer)) = listener.accept().await else {
                break;
            };
            let file = Arc::clone(&file);
            let kept = kept.clone();
            tokio::spawn(async move {
                let _ = serve_http(sock, file.to_str().unwrap(), total, &kept).await;
            });
        }
    });
    (addr, heads)
}

/// Whether `head` is svrngs's own ask of a lent program for its tile, each
/// time a list of lends is drawn (door/tile.rs `said`), known by its whole
/// shape: a GET of `/.well-known/svrngs-tile` that names nobody, no
/// `x-svrngs-` header on it. A stand-in that keeps what people asked keeps
/// this apart and answers it [`NO_TILE`]: DESIGN §3 has a program asked
/// with no key, and never read as anyone's. Never known by its path alone:
/// a person's request to that path names them through the door, so it is
/// kept and held to their key like any other (door/lists.rs
/// `a_tile_is_asked_as_nobody_and_a_person_at_its_path_is_named`).
pub fn tile_ask(head: &str) -> bool {
    let mut lines = head.lines();
    let asked = (lines.next()).is_some_and(|l| l.starts_with("GET /.well-known/svrngs-tile "));
    asked && lines.all(|l| !l.to_ascii_lowercase().starts_with("x-svrngs-"))
}

/// A stand-in's answer to [`tile_ask`]: no tile, as a program that says no
/// look of its own answers.
pub const NO_TILE: &[u8] =
    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// Parse `Range: bytes=a-b` / `bytes=a-` / `bytes=-n` into an inclusive
/// byte range. `None` for an absent header; `Err` for one that is present
/// and unsatisfiable — those are different answers and the caller must
/// distinguish them (416 vs 200).
fn parse_range(h: &str, total: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = h.strip_prefix("bytes=")?.trim();
    let (a, b) = spec.split_once('-')?;
    let (start, end) = match (a.trim(), b.trim()) {
        ("", "") => return Some(Err(())),
        ("", n) => {
            let n: u64 = n.parse().ok()?;
            if n == 0 || total == 0 {
                return Some(Err(()));
            }
            (total.saturating_sub(n), total - 1)
        }
        (s, "") => {
            let s: u64 = s.parse().ok()?;
            (s, total.saturating_sub(1))
        }
        (s, e) => {
            let s: u64 = s.parse().ok()?;
            let e: u64 = e.parse().ok()?;
            (s, e.min(total.saturating_sub(1)))
        }
    };
    if start > end || start >= total {
        return Some(Err(()));
    }
    Some(Ok((start, end)))
}

async fn serve_http(
    mut sock: TcpStream,
    file: &str,
    total: u64,
    kept: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    sock.set_nodelay(true).ok();
    // Read request head.
    let mut head = Vec::with_capacity(2048);
    let mut buf = [0u8; 1024];
    loop {
        let n = sock.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        head.extend_from_slice(&buf[..n]);
        if head.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        if head.len() > 64 * 1024 {
            return Ok(());
        }
    }
    let text = String::from_utf8_lossy(&head).to_string();
    if tile_ask(&text) {
        return sock.write_all(NO_TILE).await;
    }
    kept.lock().unwrap().push(text.clone());
    let range_hdr = text
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
        .map(|l| l[6..].trim().to_string());

    let (status, start, len) = match range_hdr.as_deref().and_then(|h| parse_range(h, total)) {
        Some(Ok((s, e))) => ("206 Partial Content", s, e - s + 1),
        Some(Err(())) => {
            let body = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\n\
                 Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            sock.write_all(body.as_bytes()).await?;
            return Ok(());
        }
        None => ("200 OK", 0, total),
    };

    let mut hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\n\
         Content-Length: {len}\r\n"
    );
    if status.starts_with("206") {
        hdr.push_str(&format!(
            "Content-Range: bytes {}-{}/{}\r\n",
            start,
            start + len - 1,
            total
        ));
    }
    hdr.push_str("Connection: close\r\n\r\n");
    sock.write_all(hdr.as_bytes()).await?;

    let mut f = tokio::fs::File::open(file).await?;
    f.seek(std::io::SeekFrom::Start(start)).await?;
    let mut buf = vec![0u8; CHUNK];
    let mut sent: u64 = 0;
    while sent < len {
        let want = CHUNK.min((len - sent) as usize);
        let n = f.read(&mut buf[..want]).await?;
        if n == 0 {
            break;
        }
        sock.write_all(&buf[..n]).await?;
        sent += n as u64;
    }
    sock.flush().await?;
    let _ = sock.shutdown().await;
    Ok(())
}

/// The door's own: an origin that keeps every request head it is sent, for
/// the test to read, and answers 200 `ok` — echoing any `authorization` it
/// received in `x-seen-authorization`, as a careless service might, so every
/// test through it watches the door keep a secret from going back.
pub async fn head_origin() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            tokio::spawn(answer_head(sock, kept.clone()));
        }
    });
    (addr, heads)
}

/// A connection a service answers, a socket's or a pipe's end.
pub trait Conn: AsyncReadExt + AsyncWriteExt + Unpin + Send + 'static {}
impl<T: AsyncReadExt + AsyncWriteExt + Unpin + Send + 'static> Conn for T {}

/// [`head_origin`]'s answer on one connection, its head kept in `kept`.
pub async fn answer_head(mut sock: impl Conn, kept: Arc<Mutex<Vec<String>>>) {
    let Some(head) = read_head(&mut sock).await else {
        return;
    };
    let seen: Vec<String> = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(n, _)| n.trim().eq_ignore_ascii_case("authorization"))
        .map(|(_, v)| format!("x-seen-authorization: {}\r\n", v.trim()))
        .collect();
    kept.lock().unwrap().push(head);
    let _ = sock
        .write_all(
            format!(
                "HTTP/1.1 200 OK\r\n{}Content-Length: 2\r\nConnection: close\r\n\r\nok",
                seen.concat()
            )
            .as_bytes(),
        )
        .await;
    let _ = sock.shutdown().await;
}

/// The door's own (mnp-1): an origin that refuses everything 403 as an
/// app does, with a JSON body and svrngs's own header forged on it
/// (`x-svrngs-refused: pass`), which the door must drop: the lend's word
/// is the lend's.
pub async fn refusing_origin() -> SocketAddr {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            tokio::spawn(async move {
                if read_head(&mut sock).await.is_none() {
                    return;
                }
                let body = r#"{"error":"the app's own no","kind":"pass"}"#;
                let answer = format!(
                    "HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\n\
                     x-svrngs-refused: pass\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(answer.as_bytes()).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    addr
}

/// The door's own: an origin that takes one upload, says when its body's
/// first byte arrives, and answers its length and SHA-256.
pub async fn upload_origin() -> (SocketAddr, tokio::sync::oneshot::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let (first, first_rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        // The upload is the first connection that sends a person's head:
        // one that sends nothing is its lender asking whether it runs
        // (door.rs `answering`), and one that sends svrngs's own ask for
        // its tile ([`tile_ask`]) is answered no tile; the next is taken.
        let (mut sock, head) = loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if sock.read(&mut byte).await.unwrap_or(0) == 0 {
                    break;
                }
                head.push(byte[0]);
            }
            if tile_ask(&String::from_utf8_lossy(&head)) {
                let _ = sock.write_all(NO_TILE).await;
            } else if head.ends_with(b"\r\n\r\n") {
                break (sock, head);
            }
        };
        let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
        let length: u64 = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse().ok())
            .expect("the upload's head carries its length");
        let (mut sha, mut got, mut first) = (Sha256::new(), 0u64, Some(first));
        let mut buf = vec![0u8; CHUNK];
        while got < length {
            let n = sock.read(&mut buf).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            if let Some(tx) = first.take() {
                let _ = tx.send(());
            }
            sha.update(&buf[..n]);
            got += n as u64;
        }
        let body = format!("{got} {}", hex::encode(sha.finalize()));
        let _ = sock
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await;
        let _ = sock.shutdown().await;
    });
    (addr, first_rx)
}

/// The door's own (u3-6): an origin that keeps every request head, and
/// answers a path under `/stream` with a chunk every 50 ms for as long as
/// someone reads it, as a player's stream is fed; `/silent` with nothing,
/// its head never sent; and any other path with 200 `ok` at once.
pub async fn streaming_origin() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let Some(head) = read_head(&mut sock).await else {
                    return;
                };
                let streams = head
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .starts_with("/stream");
                kept.lock().unwrap().push(head.clone());
                // `/silent` is read and never answered, until its asker goes.
                if head.split_whitespace().nth(1) == Some("/silent") {
                    let _ = sock.read(&mut [0u8; 1]).await;
                    return;
                }
                if !streams {
                    let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = sock.write_all(ok).await;
                    let _ = sock.shutdown().await;
                    return;
                }
                let head = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
                if sock.write_all(head).await.is_err() {
                    return;
                }
                while sock.write_all(b"5\r\nhello\r\n").await.is_ok() {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            });
        }
    });
    (addr, heads)
}

thread_local! {
    /// Where this thread's stubs are answered in place of a loopback port
    /// ([`answer_on`]): the next port, and what listens at one.
    static ON: std::cell::RefCell<Option<(u16, Listens)>> = Default::default();
}

/// What listens at a port on a wire ([`answer_on`]).
type Listens = std::rc::Rc<dyn Fn(u16) -> Pipes>;

/// A wire's connections to one port, one pipe's end each
/// (`Wire::listen`, docs/CHECKS.md harness 2).
pub type Pipes = tokio::sync::mpsc::UnboundedReceiver<tokio::io::DuplexStream>;

/// This thread's stubs answered on a wire from here on, each at a port of
/// its own from 9001, `listen` giving its connections: no port is bound.
#[allow(
    dead_code,
    reason = "only the binaries whose computers meet on a wire ask it"
)]
pub fn answer_on(listen: impl Fn(u16) -> Pipes + 'static) {
    ON.with(|on| *on.borrow_mut() = Some((9000, std::rc::Rc::new(listen))));
}

/// Whether this thread's stubs are answered on a wire ([`answer_on`]).
#[allow(
    dead_code,
    reason = "only the binaries whose computers meet on a wire ask it"
)]
pub fn answering() -> bool {
    ON.with(|on| on.borrow().is_some())
}

/// Where a stub takes its connections: a loopback port, or a wire's pipes
/// when this thread answers on one ([`answer_on`]).
pub enum Listener {
    Port(TcpListener),
    Wire(u16, Pipes),
}

impl Listener {
    pub async fn bind() -> Self {
        let on = ON.with(|on| {
            let mut on = on.borrow_mut();
            let (next, listen) = on.as_mut()?;
            *next += 1;
            Some((*next, listen.clone()))
        });
        match on {
            Some((port, listen)) => Self::Wire(port, listen(port)),
            None => Self::Port(TcpListener::bind("127.0.0.1:0").await.expect("bind")),
        }
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        match self {
            Self::Port(l) => l.local_addr(),
            Self::Wire(port, _) => Ok(SocketAddr::from(([127, 0, 0, 1], *port))),
        }
    }

    pub async fn accept(&mut self) -> std::io::Result<(Box<dyn svrngs_node::iroh::Duplex>, ())> {
        match self {
            Self::Port(l) => Ok((Box::new(l.accept().await?.0), ())),
            Self::Wire(_, pipes) => match pipes.recv().await {
                Some(pipe) => Ok((Box::new(pipe), ())),
                None => Err(std::io::ErrorKind::NotConnected.into()),
            },
        }
    }
}

/// A request head off `sock`, up to its blank line.
pub async fn read_head(sock: &mut (impl AsyncReadExt + Unpin)) -> Option<String> {
    let mut head = Vec::new();
    let mut buf = [0u8; 4096];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = sock.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        head.extend_from_slice(&buf[..n]);
    }
    Some(String::from_utf8_lossy(&head).into_owned())
}

/// The door's own (u5-2): an origin that switches a request asking
/// `Upgrade: websocket` to the raw connection and echoes every byte it
/// reads after, as a WebSocket echo does below its frames; any other
/// request is answered 426 naming the upgrade it wants. It keeps each
/// request head.
pub async fn upgrade_origin() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let Some(head) = read_head(&mut sock).await else {
                    return;
                };
                let asks = head.to_ascii_lowercase().contains("\r\nupgrade: websocket");
                kept.lock().unwrap().push(head);
                if !asks {
                    let no = b"HTTP/1.1 426 Upgrade Required\r\nContent-Length: 7\r\nConnection: close\r\n\r\nupgrade";
                    let _ = sock.write_all(no).await;
                    return;
                }
                let yes = b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n";
                if sock.write_all(yes).await.is_err() {
                    return;
                }
                let (mut r, mut w) = tokio::io::split(sock);
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    (addr, heads)
}

/// The door's own (u5-2): an origin that answers only a request whose
/// `Host` is its own, `localhost:<its port>`, as an app guarding against
/// DNS rebinding does, and answers it with an absolute redirect built
/// from that `Host`, to `/landed?x=1`; at `/away` to `//evil.example/cb`
/// and at `/away-back` to `/\evil.example/cb`, which a browser would read
/// as another host's were the door to make them paths. Any other `Host` is
/// refused 403 naming it.
pub async fn host_origin() -> SocketAddr {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    let own = format!("localhost:{}", addr.port());
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            tokio::spawn(answer_host(sock, own.clone()));
        }
    });
    addr
}

/// [`host_origin`]'s answer on one connection, `own` its `Host`.
pub async fn answer_host(mut sock: impl Conn, own: String) {
    let Some(head) = read_head(&mut sock).await else {
        return;
    };
    let host = head
        .lines()
        .find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.eq_ignore_ascii_case("host").then(|| v.trim().to_string())
        })
        .unwrap_or_default();
    let to = match head.split_whitespace().nth(1) {
        Some("/away") => "//evil.example/cb",
        Some("/away-back") => "/\\evil.example/cb",
        _ => "/landed?x=1",
    };
    let answer = if host == own {
        format!("HTTP/1.1 302 Found\r\nLocation: http://{host}{to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    } else {
        let why = format!("host {host} is not allowed");
        format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{why}",
            why.len()
        )
    };
    let _ = sock.write_all(answer.as_bytes()).await;
}

/// The door's own (club-origin): an origin that keeps every request head,
/// as [`head_origin`] does, and answers a path under `/stream` with numbered
/// chunks, `chunk 1\n`, `chunk 2\n`, …, each sent only when the test
/// releases it ([`Stream::release`]). Nothing is sent on a timer and the
/// answer never ends of itself, so a test holds a stream open with output
/// still to give, and an end it reads is a cut, never the service done. Any
/// other path is answered 200 `ok` at once.
pub async fn released_origin() -> Released {
    let mut listener = Listener::bind().await;
    let addr = listener.local_addr().unwrap();
    let released = Released {
        addr,
        heads: Arc::default(),
        streams: Arc::default(),
        arrived: Arc::default(),
    };
    let (heads, streams, arrived) = (
        released.heads.clone(),
        released.streams.clone(),
        released.arrived.clone(),
    );
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let (heads, streams, arrived) = (heads.clone(), streams.clone(), arrived.clone());
            tokio::spawn(async move {
                let Some(head) = read_head(&mut sock).await else {
                    return;
                };
                let streams_it = head
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .starts_with("/stream");
                heads.lock().unwrap().push(head);
                if !streams_it {
                    let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = sock.write_all(ok).await;
                    let _ = sock.shutdown().await;
                    return;
                }
                let (release, mut to) = tokio::sync::watch::channel(0u32);
                streams.lock().unwrap().push(release);
                arrived.notify_waiters();
                let head = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
                if sock.write_all(head).await.is_err() {
                    return;
                }
                let mut sent = 0u32;
                // Ends only when the reader goes or the test drops the origin.
                while to.changed().await.is_ok() {
                    let through = *to.borrow_and_update();
                    for n in sent + 1..=through {
                        let chunk = format!("chunk {n}\n");
                        let frame = format!("{:x}\r\n{chunk}\r\n", chunk.len());
                        if sock.write_all(frame.as_bytes()).await.is_err() {
                            return;
                        }
                    }
                    sent = through;
                }
            });
        }
    });
    released
}

/// [`released_origin`]: where it listens, every head it was sent, and its
/// streams in the order they arrived.
pub struct Released {
    pub addr: SocketAddr,
    pub heads: Arc<Mutex<Vec<String>>>,
    streams: Arc<Mutex<Vec<tokio::sync::watch::Sender<u32>>>>,
    arrived: Arc<tokio::sync::Notify>,
}

impl Released {
    /// The `i`th stream asked of it (from 0), once it has arrived.
    pub async fn stream(&self, i: usize) -> Stream {
        loop {
            let arrived = self.arrived.notified();
            if let Some(s) = self.streams.lock().unwrap().get(i) {
                return Stream(s.clone());
            }
            arrived.await;
        }
    }
}

/// One of [`released_origin`]'s open streams.
pub struct Stream(tokio::sync::watch::Sender<u32>);

impl Stream {
    /// Sends this stream's next numbered chunk.
    pub fn release(&self) {
        self.0.send_modify(|n| *n += 1);
    }
}

/// Planted, watched failing: the origin emitting on a timer, a chunk every
/// 50 ms as [`streaming_origin`] does (a chunk arrived unreleased).
#[tokio::test]
async fn a_released_origin_sends_each_numbered_chunk_only_when_released() {
    use std::time::Duration;
    let origin = released_origin().await;
    let mut sock = TcpStream::connect(origin.addr).await.unwrap();
    sock.write_all(b"GET /stream/model HTTP/1.1\r\nHost: local\r\n\r\n")
        .await
        .unwrap();
    let head = read_head(&mut sock).await.expect("the stream's head");
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    let stream = origin.stream(0).await;
    assert_eq!(origin.heads.lock().unwrap().len(), 1);

    // Nothing comes unreleased. A quiet wait can only be passed by an
    // origin that holds its output; a timer's chunk lands well inside it.
    let mut buf = [0u8; 64];
    let quiet = Duration::from_millis(300);
    for n in 1..=3 {
        let early = tokio::time::timeout(quiet, sock.read(&mut buf)).await;
        assert!(
            early.is_err(),
            "chunk {n} arrived before it was released: {early:?}"
        );
        stream.release();
        let chunk = format!("chunk {n}\n");
        let want = format!("{:x}\r\n{chunk}\r\n", chunk.len());
        let mut got = vec![0u8; want.len()];
        tokio::time::timeout(timing::HANG_GUARD, sock.read_exact(&mut got))
            .await
            .expect("a released chunk arrives")
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&got), want);
    }
    // Still open, with output to give: the next release is the next chunk.
    let early = tokio::time::timeout(quiet, sock.read(&mut buf)).await;
    assert!(early.is_err(), "the stream ended or ran on: {early:?}");
}
