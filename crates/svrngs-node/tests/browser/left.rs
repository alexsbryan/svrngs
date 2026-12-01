//! A page left while it streams lets go of its service (web/tests/left.mjs).
//! A lender's own page of a lent llama-server, left while it streamed an
//! endless answer, kept the model decoding until its context filled, 73 s
//! later, while every door-level leaving freed it in 1-3 s: the leak sits
//! between the browser and svrngs, in the session worker that answers a
//! lend's page on a computer (home/session-worker.js `served`).

use super::*;

/// How long the service's stream may stay open after it started, the page
/// leaving at its first piece: a hang guard, not the claim. A door frees
/// its service in 1-3 s; the leak held one 73 s.
const GUARD: Duration = Duration::from_secs(30);

/// What the endless service saw of its one stream.
#[derive(Debug)]
enum Stream {
    /// Its head was written.
    Started,
    /// A write failed, its connection closed, after this many pieces.
    Closed(u64),
}

/// A service lent as a model is: `/` a page, every other path an endless
/// answer of server-sent events, a piece each 50 ms, each stream's start
/// and close said on the channel returned. Closed is seen by a write
/// failing, never by a read, as a door may close its writing half.
async fn endless() -> (
    std::net::SocketAddr,
    tokio::sync::mpsc::UnboundedReceiver<Stream>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (said, heard) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let said = said.clone();
            tokio::spawn(async move {
                let mut head = [0u8; 8192];
                let n = tokio::io::AsyncReadExt::read(&mut sock, &mut head)
                    .await
                    .unwrap_or(0);
                // A connection that sends nothing is its lender asking
                // whether it runs (door.rs `answering`), not a request.
                if n == 0 {
                    return;
                }
                if head.starts_with(b"GET / ") {
                    let page = "<!doctype html><title>model</title><body>model";
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\n\
                         content-length: {}\r\nconnection: close\r\n\r\n{page}",
                        page.len()
                    );
                    let _ = sock.write_all(answer.as_bytes()).await;
                    return;
                }
                let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
                            cache-control: no-cache\r\ntransfer-encoding: chunked\r\n\r\n";
                if sock.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                let _ = said.send(Stream::Started);
                let mut pieces = 0u64;
                loop {
                    let event = format!("data: {pieces}\n\n");
                    let chunk = format!("{:x}\r\n{event}\r\n", event.len());
                    if sock.write_all(chunk.as_bytes()).await.is_err() {
                        let _ = said.send(Stream::Closed(pieces));
                        return;
                    }
                    pieces += 1;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            });
        }
    });
    (addr, heard)
}

in_both_engines!(
    /// **A page left while it streams lets go of its service.** Ada's
    /// computer lends `model`, a service whose answer streams forever. Her
    /// own page of it, under svrngs's session worker, POSTs a question,
    /// reads the answer's first piece and goes on reading, then the tab
    /// goes to `about:blank`. The service's connection closes: the page
    /// gone, nothing is left asking. The browser half stays open until it
    /// is judged, so its closing frees nothing early.
    a_page_left_while_it_streams_lets_go_of_its_service
);
async fn a_page_left_while_it_streams_lets_go_of_its_service(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &signing(7)).await;
    let (service, mut heard) = endless().await;
    lend(dir.path(), "model", service.port());
    let port = ada.api_addr().port();
    let url = format!("http://{}.localhost:{port}/", label(1, "model"));

    let (go, release) = tokio::sync::oneshot::channel();
    let args = json!({ "url": url });
    let mut half = tokio::spawn(drive::browser_half(engine, "left.mjs", args, Some(release)));
    // The stream's start, or the browser half ending first, which says why.
    let started = tokio::select! {
        started = tokio::time::timeout(Duration::from_secs(90), heard.recv()) => started,
        out = &mut half => panic!(
            "the browser half ended before the service streamed: {}",
            String::from_utf8_lossy(&out.unwrap().stderr)
        ),
    };
    let closed = match started {
        Ok(Some(Stream::Started)) => tokio::time::timeout(GUARD, heard.recv()).await,
        other => {
            let _ = go.send(());
            let out = half.await.unwrap();
            panic!(
                "the service never streamed ({other:?}): {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    };
    let _ = go.send(());
    let seen = drive::browser_json(half.await.unwrap());
    eprintln!("the page's run: {seen:#}");
    assert_eq!(
        seen["controlled"], true,
        "svrngs's session worker answers the page: {seen:#}"
    );
    assert_eq!(seen["first"]["status"], 200, "{seen:#}");
    assert!(
        seen["first"]["piece"]
            .as_str()
            .is_some_and(|p| p.starts_with("data: ")),
        "the page read the answer's first piece: {seen:#}"
    );
    assert_eq!(seen["left"], "about:blank", "the tab left: {seen:#}");
    match closed {
        Ok(Some(Stream::Closed(pieces))) => {
            eprintln!("the service's stream closed after {pieces} pieces")
        }
        other => panic!(
            "the page left at its first piece, and the service's stream stayed open {GUARD:?} after it started ({other:?}): \
             the browser held the session worker's fetch of it (home/session-worker.js `authenticated`), \
             and so the door's, open with no page to read it: {seen:#}"
        ),
    }
    drop(ada);
}
