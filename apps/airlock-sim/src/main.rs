//! A printer for demo 3 (HOUSE_ACCESS_RIGOR.md §3): a command runs only while its sensor file ("<celsius> <unix
//! seconds>") is fresh and cool.

mod device;
/// P's step controller, given `--state`: registered work steps by number alone, and never a raw temperature.
mod step;

use std::collections::HashMap;
use std::convert::Infallible;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, StatusCode};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

/// The local cutoff: at this measured temperature or above, a command is dropped, whatever was permitted.
const CUTOFF: f64 = 260.0;
/// Its exact commands, as its lender reviews them: set a temperature up to 260 °C, list its files; its status read.
const SAYS: &str = r#"{"svrngs":{"v":1,"governed":{"v":1,"resource":"printer","reads":["/status"],"commands":[
{"verb":"set_temperature","key":{"name":"celsius","unit":"celsius","min":0,"max":260,"step":5,"may_lower":false}},
{"verb":"list_files"}]}}}"#;

/// The controller's exact command: one registered work step, by its number. Its registry says what each runs.
const STEPS: &str = r#"{"svrngs":{"v":1,"governed":{"v":1,"resource":"printer","reads":["/status"],"commands":[
{"verb":"run_step","key":{"name":"step","unit":"step","min":1,"max":1000000,"step":1,"may_lower":false}}]}}}"#;

/// How old a reading may be and still be one.
const FRESH: u64 = 5;

/// Why P stops itself with `measured` (fresh, or none): no reading, or one at its cutoff; none if it may heat.
fn stopped(measured: Option<f64>) -> Option<String> {
    match measured {
        None => Some("no fresh reading".into()),
        Some(c) if c >= CUTOFF => Some(format!("measured {c} °C, at or past {CUTOFF} °C")),
        Some(_) => None,
    }
}

/// The printer's own state, held by one task ([`own`]): every command and status read is a message to it.
struct Printer {
    sensor: std::path::PathBuf,
    log: std::fs::File,
    /// The temperature last set, by a command that ran: what was asked, never what is measured.
    target: Option<i64>,
    next: u64,
    /// Each request ID given, with what it asked and its answer: one entry per request, as the log has one line.
    answered: HashMap<String, (String, Value, (StatusCode, Value))>,
    /// P's step controller, whose journal is also its orders' record, and P itself, when it runs only steps.
    steps: Option<(step::Steps, device::Device)>,
}

enum Ask {
    Status(oneshot::Sender<Value>),
    /// Its verb, its body, and the request's own ID if it gave one (`Idempotency-Key`).
    Command(String, Value, Option<String>, oneshot::Sender<(StatusCode, Value)>),
    /// A step to run: its body, and who asked (the request's ID, the approval the door names).
    Step(Value, step::Asked, oneshot::Sender<(StatusCode, Value)>),
    /// The issuer's own: fund, register, reserve or cancel (Pat's, into the claims' journal); never through the door.
    Issuer(String, Value, oneshot::Sender<(StatusCode, Value)>),
    Ledger(oneshot::Sender<(StatusCode, Value)>),
}

/// 32 bytes from the system's randomness, for the controller's key: none to be had, it doesn't start.
#[expect(clippy::disallowed_methods, reason = "main is the adapter that draws randomness")]
fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system's randomness");
    bytes
}

#[expect(clippy::disallowed_methods, reason = "main is the adapter that reads the clock")]
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Printer {
    /// The measured temperature, if the sensor's reading is a finite number dated in the last FRESH seconds: never a
    /// requested value.
    fn measured(&self) -> Option<f64> {
        let text = std::fs::read_to_string(&self.sensor).ok()?;
        let (celsius, at) = text.trim().split_once(' ')?;
        let (at, now): (u64, u64) = (at.parse().ok()?, now());
        let celsius: f64 = celsius.parse().ok()?;
        (at <= now && now - at <= FRESH && celsius.is_finite()).then_some(celsius)
    }

    fn logged(&mut self, line: Value) {
        let _ = writeln!(self.log, "{line}").and_then(|()| self.log.sync_data());
    }

    /// The command a request asks, `id` the request's own if it gave one: sent again, its first answer, never run twice.
    fn ask(&mut self, id: Option<String>, verb: &str, asked: Value) -> (StatusCode, Value) {
        let Some(id) = id else {
            return self.run(verb, asked);
        };
        if let Some((was, had, answer)) = self.answered.get(&id) {
            if (was.as_str(), had) == (verb, &asked) {
                return answer.clone();
            }
            let said = json!({ "error": "this request ID was given with another request; send it with a new ID" });
            return (StatusCode::UNPROCESSABLE_ENTITY, said);
        }
        let answer = self.run(verb, asked.clone());
        self.answered.insert(id, (verb.into(), asked, answer.clone()));
        answer
    }

    /// A command, checked live as it runs: a measured temperature at the cutoff, or none fresh, drops it here, never
    /// queued.
    fn run(&mut self, verb: &str, asked: Value) -> (StatusCode, Value) {
        self.next += 1;
        let (id, measured) = (self.next, self.measured());
        if self.steps.is_some() {
            let said = json!({ "error": format!("P runs only its registered steps (run_step), never {verb}") });
            return (StatusCode::FORBIDDEN, said);
        }
        if let Some(why) = stopped(measured).filter(|_| verb == "set_temperature") {
            self.logged(
                json!({ "id": id, "dropped": verb, "asked": asked, "measured": measured, "why": why, "at": now() }),
            );
            return (StatusCode::CONFLICT, json!({ "dropped": id, "why": why }));
        }
        let effect = match verb {
            "set_temperature" => {
                self.target = asked["celsius"].as_i64();
                json!({ "target_celsius": self.target })
            }
            "list_files" => json!({ "files": ["bracket.gcode", "hinge.gcode"] }),
            _ => return (StatusCode::NOT_FOUND, json!({ "error": "no such command" })),
        };
        self.logged(json!({ "id": id, "ran": verb, "asked": asked, "measured": measured, "at": now() }));
        (StatusCode::OK, json!({ "ran": id, "effect": effect }))
    }

    /// A step asked as `{"step": n}` and nothing else, run by P's controller; refused where there is none.
    fn step(&mut self, body: &Value, asked: &step::Asked) -> (StatusCode, Value) {
        let measured = self.measured();
        let Some((steps, device)) = &mut self.steps else {
            return (StatusCode::NOT_FOUND, json!({ "error": "no such command" }));
        };
        let n = body
            .as_object()
            .filter(|o| o.len() == 1)
            .and_then(|o| o.get("step")?.as_u64());
        let Some(n) = n.and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0) else {
            let said = json!({ "error": "a step is asked as {\"step\": <number>} alone" });
            return (StatusCode::UNPROCESSABLE_ENTITY, said);
        };
        let ran = steps.run(n, asked, measured, device);
        let (status, said) = match &ran {
            step::Ran::Effect { effect, ran, again } => {
                let said = json!({ "ran": effect, "step": n, "order": ran.order, "revision": ran.revision,
                    "effect": { "target_celsius": ran.celsius }, "again": again });
                (StatusCode::OK, said)
            }
            step::Ran::Refused(why) => (StatusCode::FORBIDDEN, json!({ "refused": n, "why": why })),
            step::Ran::Stopped(why) => (StatusCode::CONFLICT, json!({ "dropped": n, "why": why })),
            step::Ran::Uncertain(why) => (StatusCode::CONFLICT, json!({ "uncertain": n, "why": why })),
        };
        if let step::Ran::Effect { again: false, ran, .. } = &ran {
            self.target = Some(ran.celsius);
        }
        let line = json!({ "step": n, "request": asked.request, "approval": asked.approval, "answer": said,
            "status": status.as_u16(), "measured": measured, "at": now() });
        self.logged(line);
        (status, said)
    }

    /// The issuer's `op` with `body`: fund `{"units"}`, register a work, reserve `{"step","units"}`, cancel `{"step"}`.
    fn issue(&mut self, op: &str, body: Value) -> (StatusCode, Value) {
        let Some((steps, ..)) = &mut self.steps else {
            return (StatusCode::NOT_FOUND, json!({ "error": "no step controller here" }));
        };
        let n = |k: &str| body[k].as_u64();
        let done = match op {
            "fund" => n("units")
                .ok_or("units".to_string())
                .and_then(|u| steps.fund(u))
                .map(|()| json!({})),
            "register" => serde_json::from_value(body)
                .map_err(|e| e.to_string())
                .and_then(|w| steps.register(w))
                .map(|()| json!({})),
            "reserve" => match (n("step").and_then(|s| u32::try_from(s).ok()), n("units")) {
                (Some(s), Some(u)) => steps.reserve(s, u).map(|()| json!({})),
                _ => Err("a step and units".into()),
            },
            "cancel" => match n("step").and_then(|s| u32::try_from(s).ok()) {
                Some(s) => steps.cancel(s).map(|released| json!({ "released": released })),
                None => Err("a step".into()),
            },
            _ => return (StatusCode::NOT_FOUND, json!({ "error": "no such issuer operation" })),
        };
        match done {
            Ok(said) => (StatusCode::OK, said),
            Err(why) => (StatusCode::CONFLICT, json!({ "error": why })),
        }
    }
}

/// The one task that holds the printer: each ask answered in turn.
async fn own(mut printer: Printer, mut asks: mpsc::Receiver<Ask>) {
    while let Some(ask) = asks.recv().await {
        match ask {
            Ask::Status(reply) => {
                let measured = printer.measured();
                let _ = reply.send(json!({ "measured_celsius": measured, "target_celsius": printer.target }));
            }
            Ask::Command(verb, asked, id, reply) => drop(reply.send(printer.ask(id, &verb, asked))),
            Ask::Step(body, asked, reply) => drop(reply.send(printer.step(&body, &asked))),
            Ask::Issuer(op, body, reply) => drop(reply.send(printer.issue(&op, body))),
            Ask::Ledger(reply) => {
                let ledger = printer.steps.as_ref().map(|(s, ..)| s.ledger());
                drop(reply.send((StatusCode::OK, ledger.unwrap_or_default())));
            }
        }
    }
}

/// The controller's two tokens, kept in its state folder: the door's, sent by svrngs as the lend's password; the issuer's.
struct Tokens {
    door: String,
    issuer: String,
}

/// Whether `given`, a request's Authorization, is `Bearer <token>`; compared as digests, so its timing says nothing of
/// the token.
fn bearer(given: Option<&str>, token: &str) -> bool {
    use sha2::{Digest, Sha256};
    given.is_some_and(|g| Sha256::digest(g) == Sha256::digest(format!("Bearer {token}")))
}

fn answer(status: StatusCode, body: Value) -> Response<Full<Bytes>> {
    let mut said = Response::new(Full::new(Bytes::from(body.to_string())));
    *said.status_mut() = status;
    said.headers_mut()
        .insert("content-type", "application/json".parse().unwrap());
    said
}

async fn handle(
    (printer, says, tokens): (mpsc::Sender<Ask>, &'static str, Option<&'static Tokens>),
    req: Request<hyper::body::Incoming>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    let header = |name: &str| {
        (req.headers().get(name))
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    // The approval the door names, kept beside the claim. Only a request with the door's token came through the door.
    let (id, approval) = (header("idempotency-key"), header("x-svrngs-approval"));
    let given = header("authorization");
    let from = |token: fn(&Tokens) -> &String| tokens.is_none_or(|t| bearer(given.as_deref(), token(t)));
    let body = req
        .into_body()
        .collect()
        .await
        .map(|b| b.to_bytes())
        .unwrap_or_default();
    let (reply, said) = oneshot::channel();
    let ask = match path.strip_prefix("/ops/v1/") {
        // What it says of itself, for its lender's review at share (RFC 8631 `service-desc`): its exact commands.
        _ if method == hyper::Method::GET && (path == "/" || path == "/svrngs.json") => {
            let mut said = answer(StatusCode::OK, serde_json::from_str(says).unwrap_or_default());
            said.headers_mut()
                .insert("link", r#"</svrngs.json>; rel="service-desc""#.parse().unwrap());
            return Ok(said);
        }
        _ if method == hyper::Method::GET && path == "/status" => {
            let (status, said) = oneshot::channel();
            let _ = printer.send(Ask::Status(status)).await;
            return Ok(answer(StatusCode::OK, said.await.unwrap_or_default()));
        }
        _ if method == hyper::Method::GET && path == "/ledger" => Ask::Ledger(reply),
        Some("run_step") if method == hyper::Method::POST && !from(|t| &t.door) => {
            let said = "run_step is taken only through svrngs's door: lend P with `Bearer ` and its door.token as its \
                        Authorization";
            return Ok(answer(StatusCode::UNAUTHORIZED, json!({ "error": said })));
        }
        None if path.starts_with("/issuer/v1/") && !from(|t| &t.issuer) => {
            let said = "the issuer's asks take `Bearer ` and the controller's issuer.token as their Authorization";
            return Ok(answer(StatusCode::UNAUTHORIZED, json!({ "error": said })));
        }
        Some("run_step") if method == hyper::Method::POST => {
            let body = serde_json::from_slice(&body).unwrap_or_default();
            Ask::Step(body, step::Asked { request: id, approval }, reply)
        }
        None if method == hyper::Method::POST && path.starts_with("/issuer/v1/") => {
            let op = path.trim_start_matches("/issuer/v1/").to_string();
            Ask::Issuer(op, serde_json::from_slice(&body).unwrap_or_default(), reply)
        }
        Some(verb) if method == hyper::Method::POST => Ask::Command(
            verb.into(),
            serde_json::from_slice(&body).unwrap_or_default(),
            id,
            reply,
        ),
        _ => return Ok(answer(StatusCode::NOT_FOUND, json!({ "error": "no such command" }))),
    };
    let _ = printer.send(ask).await;
    let (status, body) = said.await.unwrap_or((
        StatusCode::SERVICE_UNAVAILABLE,
        json!({ "error": "the printer stopped" }),
    ));
    Ok(answer(status, body))
}

fn arg(args: &[String], name: &str) -> String {
    let at = args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    at.cloned().unwrap_or_else(|| {
        panic!(
            "{name} is needed: airlock-sim --listen <port> --sensor <file> --log <file> [--state <dir> --device <dir>]"
        )
    })
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(arg(&args, "--log"))
        .expect("its log");
    // P's step controller, when given its own folder and P's: a journal it can't read or call its own stops it here.
    let given = |name: &str| args.iter().position(|a| a == name).map(|_| arg(&args, name));
    let steps = given("--state").map(|state| {
        let steps = step::Steps::open(state.as_ref(), random).unwrap_or_else(|e| panic!("its journal: {e}"));
        let device = device::Device::open(arg(&args, "--device").as_ref()).expect("P's directory");
        let token = |name| step::kept(state.as_ref(), name, random).unwrap_or_else(|e| panic!("its {name}: {e}"));
        let tokens = Tokens {
            door: token("door.token"),
            issuer: token("issuer.token"),
        };
        (steps, device, &*Box::leak(Box::new(tokens)))
    });
    let (steps, tokens) = steps.map(|(s, d, t)| ((s, d), t)).unzip();
    let says = if steps.is_some() { STEPS } else { SAYS };
    let printer = Printer {
        sensor: arg(&args, "--sensor").into(),
        log,
        target: None,
        next: 0,
        answered: HashMap::new(),
        steps,
    };
    let (asks, held) = mpsc::channel(64);
    tokio::spawn(own(printer, held));
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", arg(&args, "--listen")))
        .await
        .unwrap();
    println!("airlock-sim: on {}", listener.local_addr().unwrap());
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let printer = asks.clone();
        tokio::spawn(async move {
            let serve = hyper::service::service_fn(move |req| handle((printer.clone(), says, tokens), req));
            let io = hyper_util::rt::TokioIo::new(stream);
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(io, serve)
                .await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A printer whose sensor file says `said`, its log beside it, in a directory of its own.
    fn printer(name: &str, said: &str) -> Printer {
        let dir = std::env::temp_dir().join(format!("airlock-sim-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sensor"), said).unwrap();
        let log = std::fs::File::create(dir.join("effects.jsonl")).unwrap();
        Printer {
            sensor: dir.join("sensor"),
            log,
            target: None,
            next: 0,
            answered: HashMap::new(),
            steps: None,
        }
    }

    /// A reading is a finite number taken now or just before: else there is none, and a set is dropped.
    #[test]
    fn a_reading_not_a_finite_number_or_dated_ahead_is_no_reading() {
        let t = now();
        assert_eq!(printer("fresh", &format!("200 {t}")).measured(), Some(200.0));
        for (name, said) in [
            ("nan", format!("NaN {t}")),
            ("inf", format!("inf {t}")),
            ("below", format!("-inf {t}")),
            ("ahead", format!("200 {}", t + 60)),
        ] {
            let mut printer = printer(name, &said);
            assert_eq!(printer.measured(), None, "{said}");
            let (status, _) = printer.run("set_temperature", json!({ "celsius": 100 }));
            assert_eq!(status, StatusCode::CONFLICT, "{said}: dropped");
        }
    }

    /// A request sent again with its ID is the same request: answered as before, run once; its ID on another is refused.
    #[test]
    fn a_retried_request_keeps_its_id_and_runs_once() {
        let mut printer = printer("retry", &format!("200 {}", now()));
        let set = |c: i64| json!({ "celsius": c });
        let first = printer.ask(Some("print-1".into()), "set_temperature", set(240));
        assert_eq!(first.0, StatusCode::OK, "{}", first.1);
        let again = printer.ask(Some("print-1".into()), "set_temperature", set(240));
        assert_eq!(again, first, "a retry: its first answer, its ID kept");
        let other = printer.ask(Some("print-1".into()), "set_temperature", set(100));
        assert_eq!(other.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", other.1);
        let (fresh, said) = printer.ask(None, "set_temperature", set(100));
        assert_eq!(
            (fresh, said["ran"].as_u64()),
            (StatusCode::OK, Some(2)),
            "a request with no ID is a new one"
        );
        let log = std::fs::read_to_string(printer.sensor.with_file_name("effects.jsonl")).unwrap();
        assert_eq!(log.lines().count(), 2, "two requests, two lines: {log}");
    }
    /// Only `Bearer <token>` itself is the token's: none, another, or the token bare is not.
    #[test]
    fn a_request_bears_a_token_only_as_bearer_and_that_token() {
        assert!(bearer(Some("Bearer 0a1b"), "0a1b"));
        for given in [
            None,
            Some("Bearer 0a1c"),
            Some("0a1b"),
            Some("bearer 0a1b"),
            Some("Bearer 0a1b "),
        ] {
            assert!(!bearer(given, "0a1b"), "{given:?}");
        }
    }

    /// P as a step controller: a step asked by number alone, run once; no raw temperature, no other body, ever.
    #[test]
    fn p_takes_its_registered_steps_by_number_alone_and_no_raw_temperature() {
        let mut printer = printer("steps", &format!("200 {}", now()));
        let dir = printer.sensor.with_file_name("");
        let _ = std::fs::remove_dir_all(dir.join("p"));
        let _ = std::fs::remove_dir_all(dir.join("state"));
        let steps = step::Steps::open(&dir.join("state"), || [1; 32]).unwrap();
        let p = device::Device::open(&dir.join("p")).unwrap();
        printer.steps = Some((steps, p));
        let issue = |p: &mut Printer, op: &str, body: Value| assert_eq!(p.issue(op, body).0, StatusCode::OK, "{op}");
        issue(&mut printer, "fund", json!({ "units": 100 }));
        issue(
            &mut printer,
            "register",
            json!({ "step": 17, "order": "J", "revision": 1, "celsius": 240 }),
        );
        issue(&mut printer, "reserve", json!({ "step": 17, "units": 80 }));
        let raw = printer.ask(None, "set_temperature", json!({ "celsius": 240 }));
        assert_eq!(raw.0, StatusCode::FORBIDDEN, "no raw temperature: {}", raw.1);
        let asked = step::Asked::default();
        for body in [
            json!({}),
            json!({ "step": 17, "celsius": 240 }),
            json!({ "step": "17" }),
            json!({ "step": 0 }),
        ] {
            assert_eq!(
                printer.step(&body, &asked).0,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{body}"
            );
        }
        let cancel = printer.issue("cancel", json!({ "step": 17 }));
        assert_eq!(cancel.1["released"], 80, "Pat's cancel, in the journal: {}", cancel.1);
        let (status, said) = printer.step(&json!({ "step": 17 }), &asked);
        assert_eq!(status, StatusCode::FORBIDDEN, "cancelled at the writer: {said}");
        let ledger = printer.steps.as_ref().unwrap().0.ledger();
        assert_eq!(
            (ledger["spent"].as_u64(), ledger["available"].as_u64()),
            (Some(0), Some(100))
        );
        printer.issue(
            "register",
            json!({ "step": 18, "order": "K", "revision": 1, "celsius": 240 }),
        );
        printer.issue("reserve", json!({ "step": 18, "units": 80 }));
        let (status, said) = printer.step(&json!({ "step": 18 }), &asked);
        assert_eq!(
            (status, &said["order"], said["again"].as_bool()),
            (StatusCode::OK, &json!("K"), Some(false))
        );
        let (_, said) = printer.step(&json!({ "step": 18 }), &asked);
        assert_eq!(said["again"].as_bool(), Some(true), "run once: {said}");
        let ledger = printer.steps.as_ref().unwrap().0.ledger();
        assert_eq!(
            (ledger["spent"].as_u64(), ledger["available"].as_u64()),
            (Some(80), Some(20))
        );
    }

    /// Kim's claim of J and Pat's cancel sent at once on two connections, 16 times: the owner's journal takes one, never both.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_claim_and_a_cancel_sent_at_once_commit_exactly_one() {
        let mut wins = [0, 0];
        for trial in 0..16 {
            let mut printer = printer(&format!("race-{trial}"), &format!("200 {}", now()));
            let dir = printer.sensor.with_file_name("");
            let _ = std::fs::remove_dir_all(dir.join("p"));
            let _ = std::fs::remove_dir_all(dir.join("state"));
            let steps = step::Steps::open(&dir.join("state"), || [1; 32]).unwrap();
            printer.steps = Some((steps, device::Device::open(&dir.join("p")).unwrap()));
            let j = json!({ "step": 17, "order": "J", "revision": 1, "celsius": 240 });
            for (op, body) in [
                ("fund", json!({ "units": 100 })),
                ("register", j),
                ("reserve", json!({ "step": 17, "units": 80 })),
            ] {
                assert_eq!(printer.issue(op, body).0, StatusCode::OK, "{op}");
            }
            let (asks, held) = mpsc::channel(64);
            tokio::spawn(own(printer, held));
            let start = std::sync::Arc::new(tokio::sync::Barrier::new(2));
            // Each connection a sender of its own into the one owner, as main gives every connection it accepts.
            let send = |ask: fn(oneshot::Sender<(StatusCode, Value)>) -> Ask| {
                let (asks, start) = (asks.clone(), start.clone());
                tokio::spawn(async move {
                    let (reply, said) = oneshot::channel();
                    start.wait().await;
                    asks.send(ask(reply)).await.unwrap();
                    said.await.unwrap()
                })
            };
            let claim = send(|r| Ask::Step(json!({ "step": 17 }), step::Asked::default(), r));
            let cancel = send(|r| Ask::Issuer("cancel".into(), json!({ "step": 17 }), r));
            let (claim, cancel) = (claim.await.unwrap(), cancel.await.unwrap());
            let (claimed, released) = (claim.0 == StatusCode::OK, cancel.1["released"] == 80);
            assert!(
                claimed != released,
                "trial {trial}: exactly one wins: {claim:?} {cancel:?}"
            );
            let journal = std::fs::read_to_string(dir.join("state/journal.jsonl")).unwrap();
            let lines = |s: &str| journal.matches(s).count();
            assert_eq!(
                lines(r#""line":"claim""#) + lines(r#""released":80"#),
                1,
                "trial {trial}: {journal}"
            );
            let ran = std::fs::read_to_string(dir.join("p/ran.jsonl")).unwrap_or_default();
            assert_eq!(
                ran.lines().count(),
                usize::from(claimed),
                "trial {trial}: P ran only for a winning claim"
            );
            wins[usize::from(claimed)] += 1;
        }
        eprintln!("16 races: {} cancels first, {} claims first", wins[0], wins[1]);
    }
}
