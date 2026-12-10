//! The lamp's HTTP and the one key it lets in, with no radio: iroh-forwarder's tests run this file on a computer.

use iroh::EndpointId;
use iroh::endpoint::Connection;
use std::sync::atomic::{AtomicBool, Ordering};

/// The protocol the lamp serves HTTP on. `svrngs share <ticket> --alpn demo/lamp/0` names it.
pub const ALPN: &[u8] = b"demo/lamp/0";

/// The most a request's head may hold: a head past it is answered 431, never read without end.
pub const HEAD_MAX: usize = 8 * 1024;

/// Who the lamp lets in, read once from `LET_IN` at build time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LetIn<K> {
    /// No key yet: everyone is refused, with words that say how to set one.
    Nobody,
    /// One key, the one `svrngs share` prints: svrngs's door decides who gets past it.
    One(K),
    /// Anyone who holds the ticket, svrngs's door or not. Only on purpose.
    Anyone,
}

impl<K: std::str::FromStr + PartialEq> LetIn<K> {
    /// `LET_IN` as built: unset or empty is nobody, `anyone` is anyone, else a key, or the words for why it is none.
    pub fn parse(set: Option<&str>) -> Result<Self, String> {
        match set.map(str::trim) {
            None | Some("") => Ok(Self::Nobody),
            Some("anyone") => Ok(Self::Anyone),
            Some(key) => key
                .parse()
                .map(Self::One)
                .map_err(|_| format!("LET_IN is \"{key}\", which is no key: set it to the key svrngs share printed")),
        }
    }

    /// Ok if `dialer` is let in; else the reason the lamp closes the connection with, which svrngs shows the asker.
    pub fn admits(&self, dialer: &K) -> Result<(), &'static str> {
        match self {
            Self::Anyone => Ok(()),
            Self::One(key) if key == dialer => Ok(()),
            Self::One(_) => Err("not let in: this lamp lets in one other key"),
            Self::Nobody => Err("not let in: this lamp lets in no key yet; build it with LET_IN set"),
        }
    }
}

/// A lamp: who it lets in, whether it is on, how it lights, and where it says what it did.
pub struct Lamp {
    pub let_in: LetIn<EndpointId>,
    on: AtomicBool,
    light: Box<dyn Fn(bool) + Send + Sync>,
    say: Box<dyn Fn(String) + Send + Sync>,
}

impl Lamp {
    /// A lamp that is off, lit by `light` and saying each request and refusal to `say`.
    pub fn new(
        let_in: LetIn<EndpointId>,
        light: impl Fn(bool) + Send + Sync + 'static,
        say: impl Fn(String) + Send + Sync + 'static,
    ) -> Self {
        Self {
            let_in,
            on: AtomicBool::new(false),
            light: Box::new(light),
            say: Box::new(say),
        }
    }

    /// One connection: closed with words unless its key is let in, else each bi-stream is one request.
    pub async fn serve(&self, conn: Connection) {
        let who = conn.remote_id();
        if let Err(why) = self.let_in.admits(&who) {
            (self.say)(format!("refused {who}: {why}"));
            conn.close(403u32.into(), why.as_bytes());
            return;
        }
        while let Ok((mut send, mut recv)) = conn.accept_bi().await {
            // A head can come in pieces (the spike lost x-svrngs-person twice in five): read to its blank line.
            let mut read = Vec::new();
            let answer = loop {
                if let Some(end) = head_end(&read) {
                    break Some(self.answer(&read[..end], &who));
                }
                if read.len() > HEAD_MAX {
                    (self.say)(format!(
                        "a head from {} passed {HEAD_MAX} bytes: answered 431",
                        who.fmt_short()
                    ));
                    break Some(too_large());
                }
                let mut piece = [0; 1024];
                match recv.read(&mut piece).await {
                    Ok(Some(n)) => read.extend_from_slice(&piece[..n]),
                    Ok(None) | Err(_) => break None,
                }
            };
            let Some(answer) = answer else {
                (self.say)(format!("a stream from {} ended before its head did", who.fmt_short()));
                continue;
            };
            if let Err(e) = send.write_all(&answer).await {
                (self.say)(format!("the answer to {} was cut off: {e}", who.fmt_short()));
            }
            let _ = send.finish();
        }
    }

    fn answer(&self, head: &[u8], who: &EndpointId) -> Vec<u8> {
        let asked = Asked::read(head);
        (self.say)(format!(
            "{} {} from {} as {:?}",
            asked.method,
            asked.path,
            who.fmt_short(),
            asked.person
        ));
        let was = self.on.load(Ordering::SeqCst);
        let (bytes, now) = answer(&asked, was);
        if now != was {
            self.on.store(now, Ordering::SeqCst);
            (self.light)(now);
        }
        bytes
    }
}

/// Where a request's head ends, just past its blank line; None while more is to come.
pub fn head_end(read: &[u8]) -> Option<usize> {
    read.windows(4).position(|w| w == b"\r\n\r\n").map(|at| at + 4)
}

/// What a request's head asks, and who svrngs says is asking.
pub struct Asked {
    pub method: String,
    pub path: String,
    pub person: Option<String>,
}

impl Asked {
    pub fn read(head: &[u8]) -> Self {
        let head = String::from_utf8_lossy(head);
        let mut lines = head.split("\r\n");
        let mut first = lines.next().unwrap_or("").split(' ');
        let (method, path) = (
            first.next().unwrap_or("").to_owned(),
            first.next().unwrap_or("").to_owned(),
        );
        let person = lines
            .filter_map(|l| l.split_once(':'))
            .find(|(name, _)| name.trim().eq_ignore_ascii_case("x-svrngs-person"))
            .map(|(_, v)| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        Self { method, path, person }
    }
}

/// The answer to `asked` with the lamp `on`, and the lamp's state after it.
pub fn answer(asked: &Asked, on: bool) -> (Vec<u8>, bool) {
    let who = asked.person.as_deref().unwrap_or("nobody svrngs named");
    match (asked.method.as_str(), asked.path.as_str()) {
        ("GET", "/") => {
            let page = format!(
                "<!doctype html><html lang=en><meta charset=utf-8><title>Lamp</title>\
                 <p>The lamp is {}.</p><p>Asked by: <b id=person>{}</b></p>\
                 <form method=post action=state><button>Turn it {}</button></form></html>",
                if on { "on" } else { "off" },
                html(who),
                if on { "off" } else { "on" }
            );
            (reply("200 OK", "text/html; charset=utf-8", &page, ""), on)
        }
        ("GET", "/state") => (reply("200 OK", "application/json", &state_json(on, who), ""), on),
        ("POST", "/state") => (
            reply(
                "303 See Other",
                "application/json",
                &state_json(!on, who),
                "location: /\r\n",
            ),
            !on,
        ),
        (_, "/" | "/state") => (
            reply(
                "405 Method Not Allowed",
                "text/plain",
                "GET / or /state, or POST /state.",
                "",
            ),
            on,
        ),
        _ => (
            reply("404 Not Found", "text/plain", "This lamp has / and /state.", ""),
            on,
        ),
    }
}

/// The answer to a head past `HEAD_MAX`.
pub fn too_large() -> Vec<u8> {
    reply(
        "431 Request Header Fields Too Large",
        "text/plain",
        "This lamp reads a head of 8 KiB at most.",
        "",
    )
}

fn state_json(on: bool, who: &str) -> String {
    let who: String = who.chars().filter(|c| !c.is_control()).collect();
    format!(
        "{{\"on\":{on},\"asked_by\":\"{}\"}}",
        who.replace('\\', "\\\\").replace('"', "\\\"")
    )
}

fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn reply(status: &str, kind: &str, body: &str, more: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n{more}connection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}
