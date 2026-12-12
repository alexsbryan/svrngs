//! The lamp, and the device side of svrngs's device contract it shows: pairing once, one key, each request read whole.

use iroh::EndpointId;
use iroh::endpoint::{Connection, RecvStream};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The protocol the lamp serves HTTP on. `svrngs share <ticket> --alpn demo/lamp/0` names it.
pub const ALPN: &[u8] = b"demo/lamp/0";

/// Where svrngs sends the pairing code (README.md, "Pairing").
pub const PAIR_PATH: &str = "/svrngs-pair";

/// The most a request's head may hold: a head past it is answered 431, never read without end.
pub const HEAD_MAX: usize = 8 * 1024;

/// The most a pairing ask's body may hold; a code is 16 letters.
pub const BODY_MAX: usize = 64;

/// One pairing guess this often, from anyone: 80 bits of code then take longer than the lamp will last.
pub const GUESS_EVERY: Duration = Duration::from_secs(3);

/// A one-time pairing code: 16 letters of base32, from 10 random bytes the board gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code(String);

impl Code {
    pub fn from_random(bytes: [u8; 10]) -> Self {
        const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        let bits = bytes.iter().fold(0u128, |all, b| (all << 8) | u128::from(*b));
        Self(
            (0..16)
                .map(|i| char::from(LETTERS[((bits >> (75 - 5 * i)) & 31) as usize]))
                .collect(),
        )
    }

    /// A code as kept: 16 letters of base32, else none.
    pub fn parse(kept: &str) -> Option<Self> {
        let ok = kept.len() == 16
            && kept
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b));
        ok.then(|| Self(kept.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `guess` is this code, in a time that does not depend on how much of it is right.
    fn matches(&self, guess: &str) -> bool {
        let guess = guess.trim().as_bytes();
        guess.len() == self.0.len() && guess.iter().zip(self.0.as_bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0
    }
}

/// Who the lamp lets in as it boots: nobody but a pairing ask, or the one key that paired. There is no third way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LetIn {
    /// Not paired: any key may ask to pair with this code, and nothing else is answered.
    Unpaired(Code),
    /// Paired: this key alone, svrngs's computer, whose door decides who gets past it.
    One(EndpointId),
}

/// What the board does for the lamp: light it, keep the key that paired, and say what happened.
pub struct Board {
    pub light: Box<dyn Fn(bool) + Send + Sync>,
    pub keep: Box<dyn Fn(EndpointId) + Send + Sync>,
    pub say: Box<dyn Fn(String) + Send + Sync>,
    /// How a person at the device pairs it again, said to a key that is refused.
    pub pair_again: &'static str,
    /// The board's clock, read for the pairing guesses' pace.
    pub clock: fn() -> Instant,
}

/// A lamp: its code until it pairs, the key it paired with, whether it is on, and its board.
pub struct Lamp {
    code: Option<Code>,
    paired: OnceLock<EndpointId>,
    born: Instant,
    /// When the next pairing guess may come, in tenths of a second since boot: 32 bits, as Xtensa's atomics are.
    next_guess: AtomicU32,
    on: AtomicBool,
    board: Board,
}

impl Lamp {
    pub fn new(let_in: LetIn, board: Board) -> Self {
        let (code, paired) = match let_in {
            LetIn::Unpaired(code) => (Some(code), OnceLock::new()),
            LetIn::One(key) => (None, OnceLock::from(key)),
        };
        Self {
            code,
            paired,
            born: (board.clock)(),
            next_guess: AtomicU32::new(0),
            on: AtomicBool::new(false),
            board,
        }
    }

    /// One connection: a key other than the paired one is closed with words; else each bi-stream is one request.
    pub async fn serve(&self, conn: Connection) {
        let who = conn.remote_id();
        if let Err(why) = self.admits(&who) {
            (self.board.say)(format!("refused {who}: {why}"));
            conn.close(403u32.into(), why.as_bytes());
            return;
        }
        while let Ok((mut send, mut recv)) = conn.accept_bi().await {
            let answer = match read(&mut recv).await {
                Err(Unread::Ended) => {
                    (self.board.say)(format!(
                        "a stream from {} ended before its request did",
                        who.fmt_short()
                    ));
                    continue;
                }
                Err(Unread::TooLarge) => too_large(),
                Ok((asked, body)) => {
                    // Paired on another connection while this one was open: it is closed now, as a new one would be.
                    if let Err(why) = self.admits(&who) {
                        (self.board.say)(format!("refused {who} after pairing: {why}"));
                        conn.close(403u32.into(), why.as_bytes());
                        return;
                    }
                    self.answer(&asked, &body, &who)
                }
            };
            if let Err(e) = send.write_all(&answer).await {
                (self.board.say)(format!("the answer to {} was cut off: {e}", who.fmt_short()));
            }
            let _ = send.finish();
        }
    }

    /// Ok for the paired key, and for any key while unpaired, which may only ask to pair; else the words it is closed with.
    fn admits(&self, dialer: &EndpointId) -> Result<(), String> {
        match self.paired.get() {
            Some(key) if key != dialer => Err(format!(
                "not let in: this lamp is paired with another key. {}",
                self.board.pair_again
            )),
            _ => Ok(()),
        }
    }

    fn answer(&self, asked: &Asked, body: &[u8], who: &EndpointId) -> Vec<u8> {
        (self.board.say)(format!(
            "{} {} from {} as {:?}",
            asked.method,
            asked.path,
            who.fmt_short(),
            asked.person
        ));
        if asked.path == PAIR_PATH {
            return match asked.method.as_str() {
                "POST" => self.pair(&String::from_utf8_lossy(body), who),
                _ => reply("405 Method Not Allowed", "POST the pairing code to /svrngs-pair.", ""),
            };
        }
        if self.paired.get().is_none() {
            return reply(
                "403 Forbidden",
                "This lamp isn't paired yet. Run the share: line it printed.",
                "",
            );
        }
        let was = self.on.load(Ordering::SeqCst);
        let (bytes, now) = answer(asked, was);
        if now != was {
            self.on.store(now, Ordering::SeqCst);
            (self.board.light)(now);
        }
        bytes
    }

    fn pair(&self, guess: &str, who: &EndpointId) -> Vec<u8> {
        if let Some(key) = self.paired.get() {
            // Only the paired key gets here: a repeated ask, as after a lost answer.
            return reply("200 OK", &format!("Paired: this lamp lets in {key} alone."), "");
        }
        // Each ask takes the next slot or none, at once, so asks on many streams together get one guess between them.
        let tenths = |d: Duration| u32::try_from(d.as_millis() / 100).unwrap_or(u32::MAX);
        let (now, every) = (
            tenths((self.board.clock)().duration_since(self.born)),
            tenths(GUESS_EVERY),
        );
        let next = self.next_guess.load(Ordering::SeqCst);
        let taken = next <= now
            && self
                .next_guess
                .compare_exchange(next, now.saturating_add(every), Ordering::SeqCst, Ordering::SeqCst)
                .is_ok();
        if !taken {
            let secs = self
                .next_guess
                .load(Ordering::SeqCst)
                .saturating_sub(now)
                .div_ceil(10)
                .max(1);
            (self.board.say)(format!("a pairing ask from {} came {secs}s too soon", who.fmt_short()));
            let words = format!(
                "Too soon: this lamp takes one pairing code every {}s. Try again in {secs}s.",
                GUESS_EVERY.as_secs()
            );
            return reply("429 Too Many Requests", &words, &format!("retry-after: {secs}\r\n"));
        }
        let right = self.code.as_ref().is_some_and(|code| code.matches(guess));
        if !right || self.paired.set(*who).is_err() {
            (self.board.say)(format!(
                "a wrong pairing code from {}: the code stands",
                who.fmt_short()
            ));
            return reply(
                "403 Forbidden",
                "That isn't this lamp's pairing code. Copy the share: line the lamp printed.",
                "",
            );
        }
        (self.board.keep)(*who);
        (self.board.say)(format!("paired with {who}: the code is spent"));
        reply("200 OK", &format!("Paired: this lamp lets in {who} alone."), "")
    }
}

/// Why a request was not read: its stream ended first, or its head or body passed what the lamp reads.
enum Unread {
    Ended,
    TooLarge,
}

/// One request read whole: its head to the blank line (a head can come in pieces), then `content-length` bytes of body.
async fn read(recv: &mut RecvStream) -> Result<(Asked, Vec<u8>), Unread> {
    let mut read = Vec::new();
    let mut piece = [0; 1024];
    let end = loop {
        if let Some(end) = head_end(&read) {
            break end;
        }
        if read.len() > HEAD_MAX {
            return Err(Unread::TooLarge);
        }
        match recv.read(&mut piece).await {
            Ok(Some(n)) => read.extend_from_slice(&piece[..n]),
            Ok(None) | Err(_) => return Err(Unread::Ended),
        }
    };
    let asked = Asked::read(&read[..end]);
    if asked.length > BODY_MAX {
        return Err(Unread::TooLarge);
    }
    let mut body = read.split_off(end);
    while body.len() < asked.length {
        match recv.read(&mut piece).await {
            Ok(Some(n)) => body.extend_from_slice(&piece[..n]),
            Ok(None) | Err(_) => return Err(Unread::Ended),
        }
    }
    body.truncate(asked.length);
    Ok((asked, body))
}

/// Where a request's head ends, just past its blank line; None while more is to come.
pub fn head_end(read: &[u8]) -> Option<usize> {
    read.windows(4).position(|w| w == b"\r\n\r\n").map(|at| at + 4)
}

/// What a request's head asks, who svrngs says is asking, and how long its body is.
pub struct Asked {
    pub method: String,
    pub path: String,
    pub person: Option<String>,
    pub length: usize,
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
        let headers: Vec<(&str, &str)> = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(n, v)| (n.trim(), v.trim()))
            .collect();
        let header = |name: &str| {
            headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| *v)
        };
        let person = header("x-svrngs-person").filter(|v| !v.is_empty()).map(str::to_owned);
        // A length that is no number is read as too long, so the ask is refused rather than its body misread.
        let length = header("content-length").map_or(0, |v| v.parse().unwrap_or(usize::MAX));
        Self {
            method,
            path,
            person,
            length,
        }
    }
}

/// The lamp's answer to `asked` with the lamp `on`, once it is paired; and the lamp's state after it.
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
            (typed("200 OK", "text/html; charset=utf-8", &page, ""), on)
        }
        ("GET", "/state") => (typed("200 OK", "application/json", &state_json(on, who), ""), on),
        ("POST", "/state") => (
            typed(
                "303 See Other",
                "application/json",
                &state_json(!on, who),
                "location: /\r\n",
            ),
            !on,
        ),
        (_, "/" | "/state") => (
            reply("405 Method Not Allowed", "GET / or /state, or POST /state.", ""),
            on,
        ),
        _ => (reply("404 Not Found", "This lamp has / and /state.", ""), on),
    }
}

/// The answer to a head past `HEAD_MAX`, or a body past `BODY_MAX`.
pub fn too_large() -> Vec<u8> {
    reply(
        "431 Request Header Fields Too Large",
        "This lamp reads a head of 8 KiB and a body of 64 bytes at most.",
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

fn reply(status: &str, words: &str, more: &str) -> Vec<u8> {
    typed(status, "text/plain; charset=utf-8", words, more)
}

fn typed(status: &str, kind: &str, body: &str, more: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n{more}connection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}
