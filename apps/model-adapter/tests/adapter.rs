//! The adapter as the door and its owner meet it, before a stand-in model that counts a token a word and says its
//! use.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a stand-in model and its asks, test code at its own edge"
)]

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use serde_json::{Value, json};

const SECRET: &str = "the-lends-secret";

/// What the stand-in model was asked to bound each reply to, in order; and how it answers.
#[derive(Default)]
struct Model {
    asked: Mutex<Vec<u64>>,
    /// Each reply's words, at most what was asked; none for as many as asked.
    says: Mutex<Option<u64>>,
    slow: Mutex<Duration>,
}

async fn model(
    at: Arc<Model>,
    req: hyper::Request<hyper::body::Incoming>,
) -> Result<hyper::Response<Full<Bytes>>, Infallible> {
    let path = req.uri().path().to_string();
    let body: Value = serde_json::from_slice(&req.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default();
    let words = |v: &Value| v.as_str().unwrap_or_default().split_whitespace().count() as u64;
    let said = match path.as_str() {
        "/apply-template" => {
            let all = body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["content"].as_str().unwrap_or_default());
            json!({ "prompt": all.collect::<Vec<_>>().join(" ") })
        }
        "/tokenize" => json!({ "tokens": vec![0; words(&body["content"]) as usize] }),
        _ => {
            let most = body["max_tokens"].as_u64().unwrap_or(u64::MAX);
            at.asked.lock().unwrap().push(most);
            let slow = *at.slow.lock().unwrap();
            tokio::time::sleep(slow).await;
            let reply = at.says.lock().unwrap().map_or(most, |s| s.min(most));
            let prompt: u64 = body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| words(&m["content"]))
                .sum();
            json!({ "choices": [{ "message": { "content": "w ".repeat(reply as usize) } }],
                "usage": { "prompt_tokens": prompt, "completion_tokens": reply } })
        }
    };
    Ok(hyper::Response::new(Full::new(Bytes::from(said.to_string()))))
}

async fn serve<F, Fut>(handle: F) -> u16
where
    F: Fn(hyper::Request<hyper::body::Incoming>) -> Fut + Clone + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<hyper::Response<Full<Bytes>>, Infallible>> + Send,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let handle = handle.clone();
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(io, hyper::service::service_fn(handle))
                    .await;
            });
        }
    });
    port
}

/// The stand-in, the adapter before it, the file its memory is read from, and where it listens.
struct Lent {
    model: Arc<Model>,
    memory: std::path::PathBuf,
    /// The lent port, the door's alone; and the owner's own.
    at: u16,
    own: u16,
    model_port: u16,
    _dir: tempfile::TempDir,
    _adapter: tokio::process::Child,
}

async fn lent() -> Lent {
    let stand_in = Arc::new(Model::default());
    let at = stand_in.clone();
    let port = serve(move |req| model(at.clone(), req)).await;
    let dir = tempfile::tempdir().unwrap();
    let (secret, memory) = (dir.path().join("secret"), dir.path().join("memory"));
    std::fs::write(&secret, SECRET).unwrap();
    std::fs::write(&memory, "9000000000").unwrap();
    // A port can be taken between its choice here and the adapter's bind, by a test beside this one: chosen again then.
    let mut tries = 0;
    let (adapter, free, own) = loop {
        // Both held until both are known, so the two ports differ.
        let pair = [0, 1].map(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
        let [free, own] = pair.each_ref().map(|l| l.local_addr().unwrap().port());
        drop(pair);
        let mut adapter = tokio::process::Command::new(env!("CARGO_BIN_EXE_model-adapter"))
            .args([
                "--listen",
                &free.to_string(),
                "--owner",
                &own.to_string(),
                "--model",
                &port.to_string(),
            ])
            .arg("--secret")
            .arg(&secret)
            .arg("--data")
            .arg(dir.path().join("data"))
            .arg("--memory")
            .arg(format!("cat {}", memory.display()))
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        if listening(&mut adapter, free).await {
            break (adapter, free, own);
        }
        tries += 1;
        assert!(tries < 5, "the adapter exited before listening, five times");
    };
    Lent {
        model: stand_in,
        memory,
        at: free,
        own,
        model_port: port,
        _dir: dir,
        _adapter: adapter,
    }
}

/// Whether `adapter` answers HTTP at `port`: false if it exits first; neither in 30 s fails.
// A connection alone proved nothing: a port just released is still held by a child forked and not yet exec'd.
async fn listening(adapter: &mut tokio::process::Child, port: u16) -> bool {
    for _ in 0..600 {
        let answered = tokio::time::timeout(Duration::from_secs(2), answers_once(port)).await;
        if matches!(answered, Ok(true)) {
            return true;
        }
        if adapter.try_wait().unwrap().is_some() {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the adapter neither answered at {port} nor exited in 30 s");
}

/// Whether one HTTP request at `port` is answered at all, whatever the answer.
async fn answers_once(port: u16) -> bool {
    let Ok(stream) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await else {
        return false;
    };
    let io = hyper_util::rt::TokioIo::new(stream);
    let Ok((mut send, conn)) = hyper::client::conn::http1::handshake(io).await else {
        return false;
    };
    tokio::spawn(conn);
    let req = hyper::Request::get("/").header("host", "local");
    let req = req.body(Full::new(Bytes::new())).unwrap();
    send.send_request(req).await.is_ok()
}

/// The lender's terms: `tokens` each, and these conditions.
fn terms(tokens: u64, conditions: Value) -> String {
    json!({ "allowances": [{ "measure": { "service": "tokens" }, "per_person": tokens, "reset": "explicit" }],
        "conditions": conditions })
    .to_string()
}

/// A chat of `words` words with `max` reply tokens if given, as the door carries it for `person`, or as the owner.
async fn ask(lent: &Lent, person: Option<(&str, &str)>, words: usize, max: Option<u64>) -> (u16, Value) {
    let port = if person.is_some() { lent.at } else { lent.own };
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (mut send, conn) = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let mut body = json!({ "messages": [{ "role": "user", "content": "w ".repeat(words) }], "stream": false });
    if let Some(max) = max {
        body["max_tokens"] = json!(max);
    }
    let mut req = hyper::Request::post("/v1/chat/completions").header("host", "local");
    if let Some((key, terms)) = person {
        req = req
            .header("authorization", format!("Bearer {SECRET}"))
            .header("x-svrngs-key", key)
            .header("x-svrngs-terms", terms);
    }
    let got = send
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .unwrap();
    let status = got.status().as_u16();
    (
        status,
        serde_json::from_slice(&got.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default(),
    )
}

/// Kim's and Bo's tokens: the last raced for, a reply bounded, its unused rest freed, no retry overdraws. Planted:
/// limit lowered; held at max.
#[tokio::test(flavor = "multi_thread")]
async fn each_person_s_tokens_are_held_before_work_and_closed_at_what_was_used() {
    let lent = lent().await;
    let kim = terms(100, json!([]));
    // A race for Kim's last tokens: two asks of 10 + 50 against 100, one goes ahead.
    let (one, two) = tokio::join!(
        ask(&lent, Some(("kim", &kim)), 10, Some(50)),
        ask(&lent, Some(("kim", &kim)), 10, Some(50))
    );
    let mut statuses = [one.0, two.0];
    statuses.sort();
    assert_eq!(statuses, [200, 429], "one of the two goes ahead: {one:?} {two:?}");
    // 60 used; a stated reply past what is left is refused, never lowered.
    let (status, said) = ask(&lent, Some(("kim", &kim)), 10, Some(31)).await;
    assert_eq!(status, 429, "{said}");
    assert_eq!(said["error"], "This needs up to 41 tokens; you have 40 left.");
    // With no reply limit, the reply is bounded to what is left: 40 - 10.
    *lent.model.says.lock().unwrap() = Some(5);
    let (status, _) = ask(&lent, Some(("kim", &kim)), 10, None).await;
    assert_eq!(status, 200);
    assert_eq!(
        lent.model.asked.lock().unwrap().last(),
        Some(&30),
        "bounded before it starts"
    );
    // It said 5 of the 30: 15 used, 25 left, and no more.
    *lent.model.says.lock().unwrap() = None;
    assert_eq!(
        ask(&lent, Some(("kim", &kim)), 5, Some(21)).await.0,
        429,
        "26 is past 25"
    );
    assert_eq!(ask(&lent, Some(("kim", &kim)), 5, Some(20)).await.0, 200, "25 fits");
    assert_eq!(
        ask(&lent, Some(("kim", &kim)), 1, Some(1)).await.0,
        429,
        "a retry once spent cannot overdraw"
    );
    assert_eq!(
        ask(&lent, Some(("bo", &kim)), 10, Some(50)).await.0,
        200,
        "Bo's tokens are his own"
    );
}

/// The owner's use, the idle time after, the memory free and a lost reading each block a start, spending none.
/// Planted: owner's ask uncounted.
#[tokio::test(flavor = "multi_thread")]
async fn the_owner_s_use_and_the_memory_free_hold_a_start_without_spending() {
    let lent = lent().await;
    let idle = terms(
        100,
        json!([{ "reading": "model.idle_seconds", "bound": { "at_least": 2 } },
        { "reading": "memory.available_bytes", "bound": { "more_than": 8_000_000_000u64 } }]),
    );
    // The adapter started under 2 s ago, so the owner's last use counts from then.
    let (status, said) = ask(&lent, Some(("kim", &idle)), 10, Some(10)).await;
    assert_eq!(status, 503, "{said}");
    tokio::time::sleep(Duration::from_millis(2100)).await;
    assert_eq!(ask(&lent, Some(("kim", &idle)), 10, Some(10)).await.0, 200, "2 s idle");
    // The owner asks, slowly: while it runs Kim waits; after it, she waits the idle time again.
    *lent.model.slow.lock().unwrap() = Duration::from_millis(800);
    let owner = tokio::spawn({
        let (at, own) = (lent.at, lent.own);
        async move {
            let lent = Lent { at, own, ..stub() };
            ask(&lent, None, 3, Some(3)).await
        }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (status, said) = ask(&lent, Some(("kim", &idle)), 10, Some(10)).await;
    assert_eq!(
        (status, said["error"].as_str()),
        (
            503,
            Some("Its lender is using the model now; it starts others' requests once they stop.")
        )
    );
    assert_eq!(owner.await.unwrap().0, 200);
    *lent.model.slow.lock().unwrap() = Duration::ZERO;
    assert_eq!(
        ask(&lent, Some(("kim", &idle)), 10, Some(10)).await.0,
        503,
        "right after the owner stops"
    );
    tokio::time::sleep(Duration::from_millis(2100)).await;
    // Exactly 8 GB free blocks; a reading gone blocks; just above passes. None of these spent a token.
    std::fs::write(&lent.memory, "8000000000").unwrap();
    assert_eq!(
        ask(&lent, Some(("kim", &idle)), 10, Some(10)).await.0,
        503,
        "exactly 8 GB"
    );
    std::fs::remove_file(&lent.memory).unwrap();
    assert_eq!(
        ask(&lent, Some(("kim", &idle)), 10, Some(10)).await.0,
        503,
        "no reading"
    );
    std::fs::write(&lent.memory, "8000000001").unwrap();
    assert_eq!(
        ask(&lent, Some(("kim", &idle)), 10, Some(60)).await.0,
        200,
        "100 - 20 used before: 70 fits, none spent since"
    );
}

/// A start that waited its turn is checked again: the memory gone while it waited sends it nothing and frees its hold.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_that_waited_its_turn_is_checked_again() {
    let lent = lent().await;
    let held = terms(
        100,
        json!([{ "reading": "memory.available_bytes", "bound": { "more_than": 8_000_000_000u64 } }]),
    );
    *lent.model.slow.lock().unwrap() = Duration::from_millis(800);
    let bo = tokio::spawn({
        let (at, held) = (lent.at, held.clone());
        async move { ask(&Lent { at, ..stub() }, Some(("bo", &held)), 10, Some(10)).await }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let kim = tokio::spawn({
        let (at, held) = (lent.at, held.clone());
        async move { ask(&Lent { at, ..stub() }, Some(("kim", &held)), 10, Some(90)).await }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    std::fs::write(&lent.memory, "1000").unwrap();
    assert_eq!(bo.await.unwrap().0, 200);
    let (status, said) = kim.await.unwrap();
    assert_eq!(status, 503, "checked again in its turn: {said}");
    assert_eq!(
        lent.model.asked.lock().unwrap().len(),
        1,
        "Kim's ask never reached the model"
    );
    std::fs::write(&lent.memory, "9000000000").unwrap();
    *lent.model.slow.lock().unwrap() = Duration::ZERO;
    assert_eq!(
        ask(&lent, Some(("kim", &held)), 10, Some(90)).await.0,
        200,
        "her hold was freed: all 100 there"
    );
}

/// A `Lent` that only says where the adapter listens, for a task that asks it.
fn stub() -> Lent {
    let dir = tempfile::tempdir().unwrap();
    let child = tokio::process::Command::new("true").kill_on_drop(true).spawn().unwrap();
    Lent {
        model: Arc::default(),
        memory: dir.path().join("memory"),
        at: 0,
        own: 0,
        model_port: 0,
        _dir: dir,
        _adapter: child,
    }
}

/// One raw chat on `port` with `headers`, its body `body`: the status and answer.
async fn raw(port: u16, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (mut send, conn) = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let mut req = hyper::Request::post("/v1/chat/completions").header("host", "local");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let got = send
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .unwrap();
    let status = got.status().as_u16();
    (
        status,
        serde_json::from_slice(&got.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default(),
    )
}

/// Only door asks proved by the secret reach the model; bad reply bounds and widening fields refuse before a hold.
/// Planted: unproved as owner.
#[tokio::test(flavor = "multi_thread")]
async fn only_the_door_s_proved_requests_reach_the_model_and_none_holds_without_work() {
    let lent = lent().await;
    let kim = terms(100, json!([]));
    let chat = json!({ "messages": [{ "role": "user", "content": "w w w" }], "max_tokens": 5 });
    for headers in [
        vec![("x-svrngs-key", "kim"), ("x-svrngs-terms", kim.as_str())],
        vec![
            ("authorization", "Bearer not-the-secret"),
            ("x-svrngs-key", "kim"),
            ("x-svrngs-terms", kim.as_str()),
        ],
        vec![],
    ] {
        let (status, said) = raw(lent.at, &headers, chat.clone()).await;
        assert_eq!(status, 403, "{headers:?}: {said}");
    }
    assert!(
        lent.model.asked.lock().unwrap().is_empty(),
        "no unproved ask reached the model"
    );
    let door = |key: &'static str| {
        vec![
            ("authorization", "Bearer the-lends-secret"),
            ("x-svrngs-key", key),
            ("x-svrngs-terms", kim.as_str()),
        ]
    };
    for (body, why) in [
        (json!({ "messages": [], "max_tokens": 0 }), "a reply bound of 0"),
        (
            json!({ "messages": [], "max_tokens": "lots" }),
            "a reply bound not a number",
        ),
        (
            json!({ "messages": [], "n_predict": 100_000 }),
            "a field that widens the work",
        ),
    ] {
        assert_eq!(raw(lent.at, &door("kim"), body).await.0, 400, "{why}");
    }
    // 100 words leave nothing for a reply: refused, and nothing held, so Kim's 100 are whole after.
    let (status, said) = ask(&lent, Some(("kim", &kim)), 100, None).await;
    assert_eq!(status, 429, "{said}");
    assert_eq!(
        ask(&lent, Some(("kim", &kim)), 10, Some(90)).await.0,
        200,
        "all 100 still there"
    );
    assert_eq!(
        lent.model.asked.lock().unwrap().len(),
        1,
        "only the one that fit reached the model"
    );
    // A sum past counting, under an allowance as large as a count can be: refused before any hold, the model unasked.
    let most = terms(u64::MAX, json!([]));
    let (status, said) = ask(&lent, Some(("jo", &most)), 10, Some(u64::MAX)).await;
    assert_eq!(status, 429, "{said}");
    assert_eq!(
        lent.model.asked.lock().unwrap().len(),
        1,
        "the overflowing ask never reached the model"
    );
}

/// Killed with a hold open and restarted on its journal: the hold counts at its maximum until resolved. Planted: an
/// open hold read as 0.
#[tokio::test(flavor = "multi_thread")]
async fn a_hold_open_when_the_adapter_dies_stays_held_after_it_starts_again() {
    let mut lent = lent().await;
    let kim = terms(100, json!([]));
    *lent.model.slow.lock().unwrap() = Duration::from_secs(5);
    let at = lent.at;
    let kim2 = kim.clone();
    let open = tokio::spawn(async move { ask(&Lent { at, ..stub() }, Some(("kim", &kim2)), 10, Some(60)).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    lent._adapter.kill().await.unwrap();
    let _ = open.await;
    let data = lent._dir.path().join("data");
    let journal = std::fs::read_to_string(data.join("tokens.jsonl")).unwrap();
    assert!(
        journal.contains("\"maximum\":70") && !journal.contains("close"),
        "a hold written, none closed: {journal}"
    );
    *lent.model.slow.lock().unwrap() = Duration::ZERO;
    lent._adapter = tokio::process::Command::new(env!("CARGO_BIN_EXE_model-adapter"))
        .args([
            "--listen",
            &lent.at.to_string(),
            "--owner",
            &lent.own.to_string(),
            "--model",
            &lent.model_port.to_string(),
        ])
        .arg("--secret")
        .arg(lent._dir.path().join("secret"))
        .arg("--data")
        .arg(&data)
        .arg("--memory")
        .arg(format!("cat {}", lent.memory.display()))
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        listening(&mut lent._adapter, lent.at).await,
        "the adapter started again"
    );
    assert_eq!(
        ask(&lent, Some(("kim", &kim)), 10, Some(21)).await.0,
        429,
        "70 still held: 31 is past 30"
    );
    assert_eq!(ask(&lent, Some(("kim", &kim)), 10, Some(20)).await.0, 200, "30 fits");
}
