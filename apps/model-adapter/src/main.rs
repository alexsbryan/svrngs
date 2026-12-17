//! A thin adapter lent in front of a local llama-server: the door's proved requests are held to tokens and terms;
//! others are the owner's.

mod gate;
mod meter;

use std::convert::Infallible;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::{Request, Response, StatusCode};
use serde_json::{Value, json};
use tokio::sync::{Semaphore, mpsc, oneshot};

/// What it counts and reads, as its lender reads them: idle in minutes, memory in GB, each of its own count.
const SAYS: &str = r#"{"svrngs":{"v":1,"counts":["tokens"],"readings":[
{"reading":"model.idle_seconds","says":"time since you last used the model","unit":"minutes","per":60},
{"reading":"memory.available_bytes","says":"memory free","unit":"GB","per":1000000000}]}}"#;

/// The unit this adapter counts and declares: input plus output tokens, by the model's own tokenizer.
const UNIT: &str = "tokens";
/// The fields a borrower's chat may carry: none of them widens the model's work past `max_tokens`.
const FIELDS: [&str; 7] = [
    "messages",
    "max_tokens",
    "temperature",
    "top_p",
    "seed",
    "stop",
    "stream",
];

struct State {
    model: String,
    secret: String,
    /// The one owner of the meter and of the owner's own use ([`own`]), asked by message.
    ledger: mpsc::Sender<Ask>,
    /// One request at the model at a time: a start waits its turn, then is checked again.
    turn: Semaphore,
    memory: Vec<String>,
}

#[expect(clippy::disallowed_methods, reason = "main is the adapter that reads the clock")]
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What the ledger is asked: an account's use, a hold, a close, the owner's use beginning or ending, or that use now.
enum Ask {
    Used(String, oneshot::Sender<u64>),
    Reserve(String, u64, u64, oneshot::Sender<std::io::Result<Option<u64>>>),
    Close(u64, u64),
    Owner(bool, u64),
    Owners(oneshot::Sender<(u32, u64)>),
}

/// The one task that holds the meter and the owner's requests running and their last end, each ask in turn.
async fn own(mut meter: meter::Meter, started: u64, mut asks: mpsc::Receiver<Ask>) {
    let mut owner = (0u32, started);
    while let Some(ask) = asks.recv().await {
        match ask {
            Ask::Used(account, reply) => drop(reply.send(meter.used(&account))),
            Ask::Reserve(account, limit, want, reply) => drop(reply.send(meter.reserve(&account, limit, want))),
            Ask::Close(hold, used) => match meter.close(hold, used) {
                Ok(true) => {}
                closed => eprintln!("model-adapter: hold {hold} not closed at {used}: {closed:?}; it stays as it was"),
            },
            Ask::Owner(true, _) => owner.0 += 1,
            Ask::Owner(false, at) => owner = (owner.0.saturating_sub(1), at),
            Ask::Owners(reply) => drop(reply.send(owner)),
        }
    }
}

fn answer(status: StatusCode, body: Value) -> Response<Full<Bytes>> {
    let mut said = Response::new(Full::new(Bytes::from(body.to_string())));
    *said.status_mut() = status;
    said.headers_mut()
        .insert("content-type", "application/json".parse().unwrap());
    said
}

fn refused(status: StatusCode, words: &str) -> Response<Full<Bytes>> {
    eprintln!("model-adapter: {status}: {words}");
    answer(status, json!({ "error": words }))
}

impl State {
    async fn used(&self, account: &str) -> u64 {
        let (reply, said) = oneshot::channel();
        let _ = self.ledger.send(Ask::Used(account.into(), reply)).await;
        said.await.unwrap_or(u64::MAX)
    }

    async fn reserve(&self, account: &str, limit: u64, want: u64) -> std::io::Result<Option<u64>> {
        let (reply, said) = oneshot::channel();
        let _ = self.ledger.send(Ask::Reserve(account.into(), limit, want, reply)).await;
        said.await
            .unwrap_or_else(|_| Err(std::io::Error::other("the ledger stopped")))
    }

    async fn close(&self, hold: Option<(u64, u64)>, used: u64) {
        if let Some((hold, _)) = hold {
            let _ = self.ledger.send(Ask::Close(hold, used)).await;
        }
    }

    /// The host's available memory now, in bytes, by `--memory`'s command or the system's own count; none unread.
    async fn memory(&self) -> Option<u64> {
        let (program, args) = match self.memory.split_first() {
            Some((p, a)) => (p.as_str(), a.to_vec()),
            None if cfg!(target_os = "macos") => ("vm_stat", Vec::new()),
            None => ("cat", vec!["/proc/meminfo".to_string()]),
        };
        let run = tokio::process::Command::new(program).args(&args).output();
        let out = tokio::time::timeout(Duration::from_secs(2), run).await.ok()?.ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        if !self.memory.is_empty() {
            return text.trim().parse().ok();
        }
        available(&text)
    }

    /// The facts read now, for one check.
    async fn facts(&self) -> gate::Facts {
        let (reply, said) = oneshot::channel();
        let _ = self.ledger.send(Ask::Owners(reply)).await;
        let (active, ended) = said.await.unwrap_or((1, now()));
        let idle = now().checked_sub(ended);
        gate::Facts {
            owner_active: active > 0,
            idle_seconds: idle,
            memory: self.memory().await,
        }
    }

    /// `body` posted to the model at `path`: its status and JSON, or none when it does not answer.
    #[expect(
        clippy::disallowed_methods,
        reason = "the adapter dials its own model, never a share's port"
    )]
    async fn ask(&self, path: &str, body: Bytes, headers: &hyper::HeaderMap) -> Option<(StatusCode, Bytes)> {
        let stream = tokio::net::TcpStream::connect(&self.model).await.ok()?;
        let (mut sender, conn) = hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
            .await
            .ok()?;
        tokio::spawn(conn);
        let mut req = Request::post(path).body(Full::new(body)).ok()?;
        for (name, value) in headers.iter().filter(|(n, _)| !n.as_str().starts_with("x-svrngs-")) {
            if name != "authorization" && name != "content-length" {
                req.headers_mut().insert(name, value.clone());
            }
        }
        req.headers_mut().insert("host", self.model.parse().ok()?);
        let got = sender.send_request(req).await.ok()?;
        let status = got.status();
        Some((status, got.into_body().collect().await.ok()?.to_bytes()))
    }

    /// How many tokens `messages` are by the model's own template and tokenizer; none when it can't say.
    async fn prompt_tokens(&self, messages: &Value) -> Option<u64> {
        let headers = hyper::HeaderMap::new();
        let templated = self.ask(
            "/apply-template",
            json!({ "messages": messages }).to_string().into(),
            &headers,
        );
        let prompt: Value = serde_json::from_slice(&templated.await?.1).ok()?;
        let content = json!({ "content": prompt["prompt"], "add_special": true });
        let tokens: Value =
            serde_json::from_slice(&self.ask("/tokenize", content.to_string().into(), &headers).await?.1).ok()?;
        Some(tokens["tokens"].as_array()?.len() as u64)
    }
}

/// Available bytes from `vm_stat` (free, inactive, speculative and purgeable pages) or `/proc/meminfo`'s MemAvailable.
fn available(text: &str) -> Option<u64> {
    if let Some(kb) = text.lines().find_map(|l| l.strip_prefix("MemAvailable:")) {
        return kb
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse::<u64>()
            .ok()
            .map(|k| k * 1024);
    }
    let page: u64 = text
        .split("page size of ")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let pages = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|v| v.trim().trim_end_matches('.').parse::<u64>().ok())
    };
    let names = [
        "Pages free:",
        "Pages inactive:",
        "Pages speculative:",
        "Pages purgeable:",
    ];
    Some(names.iter().map(|n| pages(n)).sum::<Option<u64>>()? * page)
}

/// A request on the lent port reaches the model only as the door's, proved by the secret; on the owner's port, every
/// one is the owner's.
async fn handle(state: Arc<State>, lent: bool, req: Request<Incoming>) -> Result<Response<Full<Bytes>>, Infallible> {
    let door =
        req.headers().get("authorization").and_then(|v| v.to_str().ok()) == Some(&format!("Bearer {}", state.secret));
    let (parts, body) = req.into_parts();
    let Ok(body) = body.collect().await.map(|b| b.to_bytes()) else {
        return Ok(refused(
            StatusCode::BAD_REQUEST,
            "the request's body did not arrive whole",
        ));
    };
    let path = parts.uri.path_and_query().map_or("/", |p| p.as_str()).to_string();
    // What it says of itself, for its lender's review at share (RFC 8631 `service-desc`): no person's use.
    if parts.method == hyper::Method::GET && (path == "/" || path == "/svrngs.json") {
        let mut said = answer_bytes(StatusCode::OK, Bytes::from_static(SAYS.as_bytes()));
        said.headers_mut().insert(
            "link",
            hyper::header::HeaderValue::from_static("</svrngs.json>; rel=\"service-desc\""),
        );
        return Ok(said);
    }
    if lent && !door {
        return Ok(refused(
            StatusCode::FORBIDDEN,
            "only the door's requests, proved by the lend's secret, are taken here",
        ));
    }
    if !lent {
        // The owner's own use, counted while it runs: no person, no allowance, no condition.
        let _ = state.ledger.send(Ask::Owner(true, now())).await;
        let got = state.ask(&path, body, &parts.headers).await;
        let _ = state.ledger.send(Ask::Owner(false, now())).await;
        return Ok(got.map_or_else(
            || refused(StatusCode::BAD_GATEWAY, "the model did not answer"),
            |(s, b)| answer_bytes(s, b),
        ));
    }
    Ok(borrowed(&state, parts, path, body).await)
}

fn answer_bytes(status: StatusCode, body: Bytes) -> Response<Full<Bytes>> {
    let mut said = Response::new(Full::new(body));
    *said.status_mut() = status;
    said.headers_mut()
        .insert("content-type", "application/json".parse().unwrap());
    said
}

/// A borrower's request through the door: checked, held, started in its turn, checked again, then closed once.
async fn borrowed(
    state: &State,
    parts: hyper::http::request::Parts,
    path: String,
    body: Bytes,
) -> Response<Full<Bytes>> {
    let header = |name: &str| {
        parts
            .headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let (Some(person), Some(terms)) = (header("x-svrngs-key"), header("x-svrngs-terms")) else {
        return refused(
            StatusCode::FORBIDDEN,
            "svrngs told no person or terms, so this starts nothing",
        );
    };
    let Ok(terms) = serde_json::from_str::<gate::Terms>(&terms) else {
        return refused(
            StatusCode::FORBIDDEN,
            "its lender's terms could not be read, so this starts nothing",
        );
    };
    if path != "/v1/chat/completions" || parts.method != hyper::Method::POST {
        return refused(StatusCode::FORBIDDEN, "only chat completions are shared");
    }
    let Ok(mut asked) = serde_json::from_slice::<Value>(&body) else {
        return refused(StatusCode::BAD_REQUEST, "the request is not JSON");
    };
    if asked["stream"] == true {
        return refused(
            StatusCode::BAD_REQUEST,
            "this model is shared without streaming: ask with \"stream\": false",
        );
    }
    // Only fields that can't widen the model's work: another, as `n_predict` or `n`, could outrun the hold.
    let fields = asked
        .as_object()
        .map(|o| o.keys().find(|k| !FIELDS.contains(&k.as_str())).cloned());
    match fields {
        None => return refused(StatusCode::BAD_REQUEST, "the request is not a JSON object"),
        Some(Some(other)) => {
            return refused(
                StatusCode::BAD_REQUEST,
                &format!("{other} isn't taken here: only {}", FIELDS.join(", ")),
            );
        }
        Some(None) => {}
    }
    let stated = match &asked["max_tokens"] {
        Value::Null => None,
        said => match said.as_u64().filter(|n| *n > 0) {
            Some(n) => Some(n),
            None => return refused(StatusCode::BAD_REQUEST, "max_tokens is a whole number above 0"),
        },
    };
    if let Err(waits) = gate::may_start(&terms.conditions, state.facts().await) {
        return refused(StatusCode::SERVICE_UNAVAILABLE, &waits.words());
    }
    let Some(prompt) = state.prompt_tokens(&asked["messages"]).await else {
        return refused(StatusCode::BAD_GATEWAY, "the model could not count this prompt");
    };
    let hold = match terms.allowance(UNIT) {
        None => None,
        Some((limit, period)) => {
            let account = format!("{person}/{UNIT}/{period}");
            let left = limit.saturating_sub(state.used(&account).await);
            // A stated reply limit is never lowered; with none, the reply is bounded by what is left. No reply, no hold.
            let reply = stated.unwrap_or(left.saturating_sub(prompt));
            // No room for a reply, or a sum past counting: refused here, before any hold is asked.
            let Some(want) = prompt.checked_add(reply).filter(|_| reply > 0) else {
                let words = format!("You have {left} tokens left, not enough for this prompt and a reply.");
                return refused(StatusCode::TOO_MANY_REQUESTS, &words);
            };
            let held = state.reserve(&account, limit, want).await;
            match held {
                Ok(Some(hold)) => {
                    asked["max_tokens"] = json!(reply);
                    Some((hold, want))
                }
                Ok(None) => {
                    let words = format!("This needs up to {want} tokens; you have {left} left.");
                    return refused(StatusCode::TOO_MANY_REQUESTS, &words);
                }
                Err(e) => {
                    return refused(
                        StatusCode::SERVICE_UNAVAILABLE,
                        &format!("its count can't be read: {e}"),
                    );
                }
            }
        }
    };
    let turn = state.turn.acquire().await;
    // Checked again in its turn: a wait can outlast the owner's absence or the memory free.
    if let Err(waits) = gate::may_start(&terms.conditions, state.facts().await) {
        state.close(hold, 0).await;
        return refused(StatusCode::SERVICE_UNAVAILABLE, &waits.words());
    }
    let got = state.ask(&path, asked.to_string().into(), &parts.headers).await;
    drop(turn);
    let Some((status, answered)) = got else {
        // Handed off and no answer: the hold stays, counted at its maximum, until resolved.
        return refused(
            StatusCode::BAD_GATEWAY,
            "the model gave no answer; what it may have used stays held",
        );
    };
    let usage = serde_json::from_slice::<Value>(&answered)
        .ok()
        .map(|a| a["usage"].clone());
    let used = usage.and_then(|u| Some(u["prompt_tokens"].as_u64()? + u["completion_tokens"].as_u64()?));
    match (used, hold) {
        (Some(used), Some((_, want))) if used <= want => state.close(hold, used).await,
        (Some(used), Some((_, want))) => {
            eprintln!("model-adapter: overrun, a failed guarantee: {used} used of {want} held");
            state.close(hold, want).await;
        }
        (None, Some(_)) => eprintln!("model-adapter: no usage in the answer; its hold stays at its maximum"),
        (_, None) => {}
    }
    answer_bytes(status, answered)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let need =
        |name: &str| arg(&args, name).unwrap_or_else(|| panic!("{name} is needed: {}", include_str!("usage.txt")));
    let secret = std::fs::read_to_string(need("--secret"))
        .expect("the lend's secret is read")
        .trim()
        .to_string();
    let data = std::path::PathBuf::from(need("--data"));
    std::fs::create_dir_all(&data).expect("its data folder");
    let meter = meter::Meter::open(&data.join("tokens.jsonl")).expect("its meter opens");
    let memory = arg(&args, "--memory")
        .map(|m| m.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let (ledger, asks) = mpsc::channel(256);
    tokio::spawn(own(meter, now(), asks));
    let state = Arc::new(State {
        model: format!("127.0.0.1:{}", need("--model")),
        secret,
        ledger,
        turn: Semaphore::new(1),
        memory,
    });
    // The lent port takes the door's requests alone; the owner's own port, its own use, never lent.
    let owner = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", need("--owner")))
        .await
        .unwrap();
    tokio::spawn(serve(owner, state.clone(), false));
    let lent = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", need("--listen")))
        .await
        .unwrap();
    println!("model-adapter: lent on {}", lent.local_addr().unwrap());
    serve(lent, state, true).await;
}

/// Each connection to `listener` served, as the lent port's (`lent`) or the owner's own.
async fn serve(listener: tokio::net::TcpListener, state: Arc<State>, lent: bool) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let state = state.clone();
        tokio::spawn(async move {
            let serve = hyper::service::service_fn(move |req| handle(state.clone(), lent, req));
            let io = hyper_util::rt::TokioIo::new(stream);
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(io, serve)
                .await;
        });
    }
}
