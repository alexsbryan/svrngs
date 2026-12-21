//! A printer for demo 3 (HOUSE_ACCESS_RIGOR.md §3): a command runs only while its sensor file ("<celsius> <unix
//! seconds>") is fresh and cool.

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

/// How old a reading may be and still be one.
const FRESH: u64 = 5;

/// The printer's own state, held by one task ([`own`]): every command and status read is a message to it.
struct Printer {
    sensor: std::path::PathBuf,
    log: std::fs::File,
    /// The temperature last set, by a command that ran: what was asked, never what is measured.
    target: Option<i64>,
    next: u64,
}

enum Ask {
    Status(oneshot::Sender<Value>),
    Command(String, Value, oneshot::Sender<(StatusCode, Value)>),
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

    /// A command, checked live as it runs: a measured temperature at the cutoff, or none fresh, drops it here, never
    /// queued.
    fn run(&mut self, verb: &str, asked: Value) -> (StatusCode, Value) {
        self.next += 1;
        let (id, measured) = (self.next, self.measured());
        if verb == "set_temperature" && measured.is_none_or(|c| c >= CUTOFF) {
            let why = measured.map_or("no fresh reading".to_string(), |c| {
                format!("measured {c} °C, at or past {CUTOFF} °C")
            });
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
}

/// The one task that holds the printer: each ask answered in turn.
async fn own(mut printer: Printer, mut asks: mpsc::Receiver<Ask>) {
    while let Some(ask) = asks.recv().await {
        match ask {
            Ask::Status(reply) => {
                let measured = printer.measured();
                let _ = reply.send(json!({ "measured_celsius": measured, "target_celsius": printer.target }));
            }
            Ask::Command(verb, asked, reply) => drop(reply.send(printer.run(&verb, asked))),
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

async fn handle(
    printer: mpsc::Sender<Ask>,
    req: Request<hyper::body::Incoming>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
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
            let mut said = answer(StatusCode::OK, serde_json::from_str(SAYS).unwrap_or_default());
            said.headers_mut()
                .insert("link", r#"</svrngs.json>; rel="service-desc""#.parse().unwrap());
            return Ok(said);
        }
        _ if method == hyper::Method::GET && path == "/status" => {
            let (status, said) = oneshot::channel();
            let _ = printer.send(Ask::Status(status)).await;
            return Ok(answer(StatusCode::OK, said.await.unwrap_or_default()));
        }
        Some(verb) if method == hyper::Method::POST => {
            Ask::Command(verb.into(), serde_json::from_slice(&body).unwrap_or_default(), reply)
        }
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
    at.cloned()
        .unwrap_or_else(|| panic!("{name} is needed: airlock-sim --listen <port> --sensor <file> --log <file>"))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(arg(&args, "--log"))
        .expect("its log");
    let printer = Printer {
        sensor: arg(&args, "--sensor").into(),
        log,
        target: None,
        next: 0,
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
            let serve = hyper::service::service_fn(move |req| handle(printer.clone(), req));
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
}
