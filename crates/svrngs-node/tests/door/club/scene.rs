// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lending club's scene (svrn-docs LENDING_CLUB_FIRST_PROOF, bars C1–C4;
//! the run of show is `demo/lending-club.md`). The library lends one model,
//! `apps/club`'s allocator in front of its fixture backend, each a real
//! `node` process on loopback, to no group: the declaration of `share`
//! with no `--group`. It then trusts Film Club's key and Waller Block's, and
//! later takes Film Club's away, by what `svrngs trust` and `svrngs unshare
//! --key` run (`lend::trust`; `lend::mutate`, which `cli::untrust` calls),
//! each committed when it returns. Nora, Mei, Eli and Kim ask through the
//! real door, each on one QUIC connection it holds ([`Held`]), with passes
//! the rings' keys signed ([`Rings`]).
//!
//! What is judged is what each side sees for itself: the asker's answer,
//! the allocator's own lines (reservation, settlement, the line), and the
//! backend's start count, jobs and the headers each came with. The test
//! never reaches into a process to learn a count.
//!
//! Each bar ends in one verdict, printed as the transcript's last lines:
//! passed; failed, with the assertion that failed; could-not-judge, when
//! what the bar needs could not be set up; never-ran, when the allocator
//! or the backend could not start. The test passes only when all four
//! passed, and prints `LENDING_CLUB=passed` then.
//!
//! Fixture values, the proof's and not a product's: 100 units a key a
//! window of an hour, two slots, a line of four. Each pass lasts as long
//! as the one a member's computer signs (`origin::OWN_PASS_FOR`), the
//! longest `svrngs trust` accepts.
//! The proof's one live job per ring holds except in C1 and C2: the
//! allocator's `--per-key` is said at its start, so the library starts it
//! with 2 for C1 and C2, where C2 lets Film Club take both slots, then
//! again with 1 for C3 and C4, re-approved as `svrngs approve` approves a
//! program that started again. The allocator's test clock (`--test-clock`)
//! opens each fresh window from outside its process.

use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::Label;
use svrngs_node::lend::{self, LendName};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::super::{actor_of, header_values, pass, signing, unix_now};
use super::one_connection::{Asked, Held};
use super::rings::{Ring, Rings, ELI, FILM_KEY, KIM, MEI, NORA, WALLER_KEY};
use crate::timing::HANG_GUARD;
use svrngs_node::declared;
use svrngs_node::origin::OWN_PASS_FOR;

const APPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/club/");
/// The lend's name on the library's computer.
const MODEL: &str = "model";
/// The proof's fixture values.
const ALLOWANCE: u64 = 100;
const WINDOW: u64 = 3600;
/// A credential of the library's own for its model, which no request a key
/// lets in may carry (I7).
const STAFF: &str = "Bearer library-staff-only";
const TWO: Duration = Duration::from_secs(2);

/// How a bar ended.
pub(super) enum Verdict {
    Passed,
    Failed(String),
    CouldNotJudge(String),
    NeverRan(String),
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Passed => write!(f, "passed"),
            Verdict::Failed(why) => write!(f, "failed: {why}"),
            Verdict::CouldNotJudge(why) => write!(f, "could-not-judge: {why}"),
            Verdict::NeverRan(why) => write!(f, "never-ran: {why}"),
        }
    }
}

/// What a bar's set-up could not reach: the bar is could-not-judge, not
/// failed, since what it claims was never asked.
macro_rules! unjudged {
    ($($arg:tt)*) => { panic!("could-not-judge: {}", format!($($arg)*)) };
}
pub(super) use unjudged;

/// A bar run to its end or its first panic, the panic's words kept: so one
/// bar's failure is its verdict and the next bar still runs.
pub(super) struct Caught<'a>(pub(super) Pin<Box<dyn Future<Output = ()> + 'a>>);

impl Future for Caught<'_> {
    type Output = Verdict;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Verdict> {
        let bar = &mut self.get_mut().0;
        match std::panic::catch_unwind(AssertUnwindSafe(|| bar.as_mut().poll(cx))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(())) => Poll::Ready(Verdict::Passed),
            Err(payload) => {
                let said = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "a panic with no words".into());
                Poll::Ready(match said.strip_prefix("could-not-judge: ") {
                    Some(why) => Verdict::CouldNotJudge(why.into()),
                    None => Verdict::Failed(said),
                })
            }
        }
    }
}

/// A `node` process of `apps/club`, every line it prints kept and echoed
/// into the transcript.
pub(super) struct Proc {
    child: tokio::process::Child,
    stdin: Option<tokio::process::ChildStdin>,
    said: Arc<Mutex<Vec<String>>>,
    pub(super) port: u16,
}

impl Proc {
    /// `script` with `args`, once it says the loopback address it listens on.
    async fn start(tag: &'static str, script: &str, args: &[String]) -> Result<Self, String> {
        let mut child = tokio::process::Command::new("node")
            .arg(format!("{APPS}{script}"))
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("`node {script}` did not start: {e}"))?;
        let out = child.stdout.take().expect("stdout is piped");
        let said = Arc::new(Mutex::new(Vec::new()));
        let kept = said.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                eprintln!("  {tag}| {line}");
                kept.lock().unwrap().push(line);
            }
        });
        let mut proc = Proc {
            stdin: child.stdin.take(),
            child,
            said,
            port: 0,
        };
        let at = "at http://127.0.0.1:";
        let Some(line) = proc.saw(0, |l| l.contains(at), HANG_GUARD).await else {
            let ended = proc.child.try_wait().ok().flatten();
            return Err(format!(
                "`node {script}` never said where it listens (exited: {ended:?})"
            ));
        };
        let port = line
            .split(at)
            .nth(1)
            .and_then(|r| r.trim_end_matches('/').parse().ok());
        proc.port = port.ok_or_else(|| format!("no port in {line:?}"))?;
        Ok(proc)
    }

    /// A process this module did not start, listening on `port`, whose
    /// lines are not read.
    pub(super) fn ran(child: tokio::process::Child, port: u16) -> Self {
        Proc {
            child,
            stdin: None,
            said: Arc::new(Mutex::new(Vec::new())),
            port,
        }
    }

    pub(super) fn lines(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }

    /// The first line from the `from`th on that `has`, waited for up to `within`.
    pub(super) async fn saw(
        &self,
        from: usize,
        has: impl Fn(&str) -> bool,
        within: Duration,
    ) -> Option<String> {
        let began = Instant::now();
        loop {
            let found = self.lines().into_iter().skip(from).find(|l| has(l));
            if found.is_some() || began.elapsed() > within {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub(super) async fn stop(&mut self) {
        let _ = self.child.kill().await;
    }
}

/// `seed`'s key, as the allocator names it in its lines.
pub(super) fn who(seed: u8) -> String {
    actor_of(&signing(seed))
}

/// The allocator's lines for `key` among `lines`, each after its time.
pub(super) fn of<'a>(lines: &'a [String], key: u8) -> impl Iterator<Item = &'a String> + 'a {
    let named = format!(" club: {}, ", who(key));
    lines.iter().filter(move |l| l.contains(&named))
}

/// What the allocator last said `key` has spent this window, from its own
/// settlement lines ("… 40 spent of 100").
pub(super) fn spent(lines: &[String], key: u8) -> Option<u64> {
    of(lines, key)
        .filter_map(|l| {
            l.split(" spent of ")
                .next()?
                .rsplit(' ')
                .next()?
                .parse()
                .ok()
        })
        .last()
}

/// An answer on a held connection, read as it comes.
pub(super) struct Answer {
    asked: Asked,
    seen: Vec<u8>,
    ended: bool,
}

impl Answer {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.seen).into_owned()
    }

    /// One read, up to `within`: whether bytes came, `Some(false)` at its
    /// end, `None` on the wait running out.
    pub(super) async fn read(&mut self, within: Duration) -> Option<bool> {
        if self.ended {
            return Some(false);
        }
        let mut buf = [0u8; 4096];
        match tokio::time::timeout(within, self.asked.recv.read(&mut buf)).await {
            Err(_) => None,
            Ok(Ok(Some(n))) => {
                self.seen.extend_from_slice(&buf[..n]);
                Some(true)
            }
            Ok(_) => {
                self.ended = true;
                Some(false)
            }
        }
    }

    /// Read until the text holds `what` or `within` passes or it ends.
    pub(super) async fn carries(&mut self, what: &str, within: Duration) -> bool {
        let began = Instant::now();
        while !self.text().contains(what) {
            let left = within.saturating_sub(began.elapsed());
            if left.is_zero() || self.read(left).await != Some(true) {
                return self.text().contains(what);
            }
        }
        true
    }

    /// Its status, once its head has come.
    pub(super) async fn status(&mut self) -> u16 {
        if !self.carries("\r\n\r\n", HANG_GUARD).await {
            unjudged!("no answer's head came: {:?}", self.text());
        }
        let text = self.text();
        text.split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| unjudged!("no status in {text:?}"))
    }

    /// How long it carries on before it ends, up to `within`.
    pub(super) async fn ends_within(&mut self, within: Duration) -> Option<Duration> {
        let began = Instant::now();
        loop {
            let left = within.saturating_sub(began.elapsed());
            match self.read(left).await {
                Some(false) => return Some(began.elapsed()),
                None => return None,
                Some(true) if left.is_zero() => return None,
                Some(true) => {}
            }
        }
    }

    /// Its whole text, once it ends.
    pub(super) async fn whole(&mut self) -> String {
        if self.ends_within(HANG_GUARD).await.is_none() {
            unjudged!("the answer did not end: {:?}", self.text());
        }
        self.text()
    }
}

/// The scene's world: two rings, the library, its model and allocator.
pub(super) struct Scene {
    pub(super) rings: Rings,
    name: LendName,
    label: Label,
    pub(super) model: Proc,
    pub(super) club: Proc,
    /// Each key's units a window, as the allocator was started with.
    allowance: u64,
    pub(super) http: reqwest::Client,
}

impl Scene {
    async fn new() -> Result<Self, String> {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let model = Proc::start(
            "model",
            "backend.mjs",
            &args(&["--port", "0", "--slots", "2", "--usage", "40"]),
        )
        .await?;
        Self::lending(model, ALLOWANCE).await
    }

    /// The library lending `model`, two slots, through the allocator with
    /// `allowance` units a key a window and two live jobs a key.
    pub(super) async fn lending(model: Proc, allowance: u64) -> Result<Self, String> {
        let rings = Rings::new().await;
        let club = Self::allocator(model.port, 0, 2, allowance).await?;
        let name = LendName::parse(MODEL).unwrap();
        let label = Label::of(rings.library.net().id().as_bytes(), MODEL);
        let scene = Scene {
            rings,
            name,
            label,
            model,
            club,
            allowance,
            http: reqwest::Client::new(),
        };
        // What `svrngs share <port> --no-group` declares: a page's port,
        // approved as what answers on it now, open to no group and no key.
        let dir = lend::lends_dir(scene.root());
        std::fs::create_dir_all(&dir).unwrap();
        let body = json!({ "port": scene.club.port, "kind": "k", "groups": [], "sends": ["POST /v1/chat/completions"] });
        let body = svrngs_node::node::approving(&body);
        std::fs::write(dir.join(format!("{MODEL}.json")), body).unwrap();
        let secrets = lend::secret_dir(scene.root(), &scene.name);
        declared::write_declared_in(&secrets, "authorization", STAFF).unwrap();
        Ok(scene)
    }

    /// The allocator in front of the model on `port` (0 for any free one).
    async fn allocator(model: u16, port: u16, per_key: u8, allowance: u64) -> Result<Proc, String> {
        let words = [
            "--port".to_string(),
            port.to_string(),
            "--backend".into(),
            format!("http://127.0.0.1:{model}"),
            "--slots".into(),
            "2".into(),
            "--per-key".into(),
            per_key.to_string(),
            "--queue".into(),
            "4".into(),
            "--allowance".into(),
            allowance.to_string(),
            "--window".into(),
            WINDOW.to_string(),
            "--quiet".into(),
            "120".into(),
            "--test-clock".into(),
        ];
        Proc::start("club", "server.mjs", &words).await
    }

    fn root(&self) -> &Path {
        self.rings.dir.path()
    }

    /// `svrngs trust model <key> --name <words>`.
    pub(super) fn trust(&self, key: u8, words: &str) {
        let key = lend::Signer::parse(&actor_of(&signing(key))).unwrap();
        let found = lend::trust(self.root(), &self.name, key, words.into()).unwrap();
        assert_eq!(
            found,
            lend::Trusting::Added,
            "svrngs trust {MODEL} … --name {words:?}"
        );
        eprintln!("$ svrngs trust {MODEL} <{words}'s key> --name \"{words}\"");
    }

    /// `svrngs unshare model --key <words>`: committed when this returns.
    pub(super) fn untrust(&self, words: &str) {
        let taken = lend::mutate(
            self.root(),
            &self.name,
            svrngs_node::events::By::Test,
            |l| l.terms.keys.retain(|k| k.name != words),
        );
        assert!(taken.unwrap(), "svrngs unshare {MODEL} --key {words:?}");
        eprintln!("$ svrngs unshare {MODEL} --key \"{words}\"");
    }

    /// `by`'s pass to `holder` for the model, as a request carries it,
    /// lasting as long as a member's computer signs one for.
    pub(super) fn pass(&self, by: u8, holder: u8) -> String {
        let until = unix_now() + i64::from(OWN_PASS_FOR.get());
        pass(by, holder, &self.label, &[], until)
    }

    /// A streamed chat asking up to `max` units, under `pass`, with `extra`
    /// headers.
    fn chat(&self, pass: &str, max: u64, extra: &str) -> Vec<u8> {
        let body = json!({ "model": "fixture", "stream": true, "max_tokens": max,
            "messages": [{ "role": "user", "content": "a question" }] });
        self.request(pass, &body, extra)
    }

    /// A chat whose body is `body`, under `pass`, with `extra` headers.
    pub(super) fn request(&self, pass: &str, body: &Value, extra: &str) -> Vec<u8> {
        let body = body.to_string();
        format!(
            "POST /lend/{}/v1/chat/completions HTTP/1.1\r\nHost: local\r\n{pass}{extra}Content-Type: application/json\r\nAccept: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            self.label,
            body.len()
        )
        .into_bytes()
    }

    pub(super) async fn dial(&self, asker: u8) -> Held {
        Held::dial(asker, &self.rings.library, Alpn::Lend).await
    }

    /// `request` sent on `held`.
    pub(super) async fn ask(&self, held: &mut Held, request: &[u8]) -> Answer {
        Answer {
            asked: held.send(request).await,
            seen: Vec::new(),
            ended: false,
        }
    }

    /// The backend's own view of itself (`GET /fixture`).
    async fn view(&self) -> Value {
        let url = format!("http://127.0.0.1:{}/fixture", self.model.port);
        let got = self.http.get(url).send().await;
        let got = got.unwrap_or_else(|e| unjudged!("the backend did not answer: {e}"));
        got.json().await.unwrap()
    }

    async fn starts(&self) -> u64 {
        self.view().await["starts"].as_u64().unwrap()
    }

    /// The `n`th job the backend started, once it has: its id.
    async fn job(&self, n: u64) -> String {
        let began = Instant::now();
        while self.starts().await < n {
            if began.elapsed() > HANG_GUARD {
                unjudged!("the backend never started job {n}");
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        format!("job-{n}")
    }

    /// The backend's control route `path` with `body`: whether it applied.
    async fn fixture(&self, path: &str, body: Value) -> bool {
        let url = format!("http://127.0.0.1:{}/fixture/{path}", self.model.port);
        let got = self.http.post(url).json(&body).send().await.unwrap();
        got.status().is_success()
    }

    async fn write(&self, job: &str, text: &str) -> bool {
        self.fixture(&format!("jobs/{job}/write"), json!({ "text": text }))
            .await
    }

    async fn end(&self, job: &str, usage: u64) {
        if !self
            .fixture(&format!("jobs/{job}/end"), json!({ "usage": usage }))
            .await
        {
            unjudged!("{job} could not be ended at {usage}");
        }
    }

    async fn state(&self, job: &str) -> String {
        let view = self.view().await;
        let jobs = view["jobs"].as_array().unwrap();
        let found = jobs.iter().find(|j| j["id"] == job);
        found.map_or("unknown".into(), |j| j["state"].as_str().unwrap().into())
    }

    /// `step <seconds>` on the allocator's standard input: a fresh window.
    pub(super) async fn step(&mut self) {
        let from = self.club.lines().len();
        let stdin = self
            .club
            .stdin
            .as_mut()
            .expect("the allocator's stdin is piped");
        stdin
            .write_all(format!("step {WINDOW}\n").as_bytes())
            .await
            .unwrap();
        stdin.flush().await.unwrap();
        let stepped = |l: &str| l.contains("test clock stepped");
        if self.club.saw(from, stepped, HANG_GUARD).await.is_none() {
            unjudged!("the allocator's test clock did not step");
        }
        eprintln!("$ echo 'step {WINDOW}' > the allocator's standard input: a fresh window");
    }
}

/// C1 · One model, two agreements.
async fn c1(s: &mut Scene) {
    s.trust(FILM_KEY, "Film Club");
    s.trust(WALLER_KEY, "Waller Block");
    let mut nora = s.dial(NORA).await;
    let mut ran = 0;
    // Nora asks once under each ring's pass; each is charged to that ring.
    for (by, ring, usage) in [
        (FILM_KEY, "Film Club", 25),
        (WALLER_KEY, "Waller Block", 15),
    ] {
        let request = s.chat(&s.pass(by, NORA), 30, "");
        let mut answer = s.ask(&mut nora, &request).await;
        ran += 1;
        let job = s.job(ran).await;
        let text = format!("nora, under {ring}");
        s.write(&job, &text).await;
        s.end(&job, usage).await;
        let got = answer.whole().await;
        assert!(got.contains(&text), "Nora under {ring}: {got}");
        eprintln!("C1: Nora under {ring}: answered by the one model, {job}");
    }
    let lines = s.club.lines();
    assert_eq!(
        spent(&lines, FILM_KEY),
        Some(25),
        "Film Club's account: {lines:#?}"
    );
    assert_eq!(
        spent(&lines, WALLER_KEY),
        Some(15),
        "Waller Block's account: {lines:#?}"
    );
    eprintln!("C1: Film Club 25 spent of 100, Waller Block 15: each debit in the ring chosen");

    // Mei under Film Club's pass, a forged header naming Waller Block's key:
    // charged to Film Club.
    let forged = format!("X-Svrngs-Vouched: {}\r\n", actor_of(&signing(WALLER_KEY)));
    let mut mei = s.dial(MEI).await;
    let request = s.chat(&s.pass(FILM_KEY, MEI), 30, &forged);
    let mut answer = s.ask(&mut mei, &request).await;
    ran += 1;
    let job = s.job(ran).await;
    s.end(&job, 10).await;
    answer.whole().await;
    let lines = s.club.lines();
    assert_eq!(spent(&lines, FILM_KEY), Some(35), "{lines:#?}");
    assert_eq!(spent(&lines, WALLER_KEY), Some(15), "{lines:#?}");
    eprintln!("C1: Mei under Film Club's pass, Waller Block's key forged in a header: charged to Film Club, 35 spent");

    // None of these starts a job or reaches the allocator at all. The
    // allocator says Mei's slot is free once her answer's end reaches it,
    // which can be after her last byte reached her (a Linux gate run,
    // 2026-12-04: that line came in among the refusals), so the count is
    // taken once it has said so for each job run.
    let freed = |l: &str| l.contains(" free, the answer ended");
    let lines = s.club.lines();
    let ended = lines.iter().filter(|l| freed(l)).count();
    if u64::try_from(ended).unwrap_or(u64::MAX) < ran {
        let at = lines.len();
        let heard = s.club.saw(at, freed, Duration::from_secs(30)).await;
        assert!(
            heard.is_some(),
            "Mei's slot never freed: {:#?}",
            s.club.lines()
        );
    }
    let (said, starts) = (s.club.lines().len(), s.starts().await);
    let mut kim = s.dial(KIM).await;
    // A listed key's pass refused is told apart from an unlisted signer's.
    let refused = [
        (
            "Kim, the same reference and no pass",
            KIM,
            String::new(),
            "pass",
        ),
        (
            "Kim, replaying Mei's pass",
            KIM,
            s.pass(FILM_KEY, MEI),
            "unvouched",
        ),
        (
            "Mei, with Nora's pass from Waller Block",
            MEI,
            s.pass(WALLER_KEY, NORA),
            "unvouched",
        ),
        (
            "Mei, a pass her own key signed",
            MEI,
            s.pass(MEI, MEI),
            "pass",
        ),
    ];
    for (what, from, pass, want) in refused {
        let held = if from == KIM { &mut kim } else { &mut mei };
        let request = s.chat(&pass, 30, "");
        let mut answer = s.ask(held, &request).await;
        let got = answer.whole().await;
        let status = got.split_whitespace().nth(1).unwrap_or("");
        let kind = header_values(&got, "x-svrngs-refused");
        assert_eq!((status, kind), ("403", vec![want]), "{what}: {got}");
        eprintln!("C1: {what}: refused at the door");
    }
    assert_eq!(s.starts().await, starts, "a refused ask started a job");
    assert_eq!(
        s.club.lines().len(),
        said,
        "a refused ask reached the allocator: {:#?}",
        &s.club.lines()[said..]
    );
    nora.one();
    mei.one();
    eprintln!("C1: no job started and nothing spent for any of them");
}

/// C2 · An allowance is a cap.
async fn c2(s: &mut Scene) {
    s.step().await;
    let base = s.starts().await;
    let (mut nora, mut mei) = (s.dial(NORA).await, s.dial(MEI).await);

    // Two 60s against Film Club's 100, sent together, both slots free.
    let first = s.chat(&s.pass(FILM_KEY, NORA), 60, "");
    let second = s.chat(&s.pass(FILM_KEY, MEI), 60, "");
    let (mut a, mut b) = (
        s.ask(&mut nora, &first).await,
        s.ask(&mut mei, &second).await,
    );
    let (sa, sb) = (a.status().await, b.status().await);
    // The one let in has started once the backend says so; a second start
    // is judged here if it came first, and by the count after the next
    // ask below ("a refused or retried ask started a job") if it came later.
    s.job(base + 1).await;
    let started = s.starts().await - base;
    assert_eq!(
        started, 1,
        "two 60s against 100 both started (answers {sa} and {sb})"
    );
    let (mut held, mut refused) = if sa == 200 { (a, b) } else { (b, a) };
    let no = refused.whole().await;
    assert!(
        no.starts_with("HTTP/1.1 429") && no.contains("resets"),
        "{no}"
    );
    eprintln!("C2: two 60s against 100 with both slots free: one started, the other refused 429 while it holds");

    let job = s.job(base + 1).await;
    s.end(&job, 40).await;
    held.whole().await;
    assert_eq!(
        spent(&s.club.lines(), FILM_KEY),
        Some(40),
        "{:#?}",
        s.club.lines()
    );
    eprintln!("C2: settled at 40");

    // Another 60 starts, under a retry mark; its retries start nothing.
    let mark = "Idempotency-Key: c2-one-ask\r\n";
    let again = s.chat(&s.pass(FILM_KEY, NORA), 60, mark);
    let mut c = s.ask(&mut nora, &again).await;
    let job = s.job(base + 2).await;
    assert_eq!(c.status().await, 200);
    let mut retry = s.ask(&mut nora, &again).await;
    let no = retry.whole().await;
    assert!(
        no.starts_with("HTTP/1.1 409"),
        "the same ask again while it runs: {no}"
    );
    s.end(&job, 60).await;
    c.whole().await;
    let lines = s.club.lines();
    assert_eq!(spent(&lines, FILM_KEY), Some(100), "{lines:#?}");
    eprintln!("C2: another 60 started once 40 settled; its retry while it ran: 409, no second job");

    let waller_before = of(&lines, WALLER_KEY).count();
    let moved = s.chat(&s.pass(WALLER_KEY, NORA), 60, mark);
    let mut moved = s.ask(&mut nora, &moved).await;
    let no = moved.whole().await;
    assert!(
        no.starts_with("HTTP/1.1 409"),
        "the retry under Waller Block's pass: {no}"
    );
    let lines = s.club.lines();
    assert_eq!(
        of(&lines, WALLER_KEY).count(),
        waller_before + 1,
        "{lines:#?}"
    );
    assert!(
        of(&lines, WALLER_KEY).last().unwrap().contains("refused"),
        "{lines:#?}"
    );
    assert_eq!(spent(&lines, FILM_KEY), Some(100), "{lines:#?}");
    eprintln!("C2: the same ask retried under Waller Block's pass: 409, nothing charged to Waller Block, Film Club's 100 unmoved");

    let spent_up = s.chat(&s.pass(FILM_KEY, MEI), 10, "");
    let mut spent_up = s.ask(&mut mei, &spent_up).await;
    let no = spent_up.whole().await;
    let resets = header_values(&no, "retry-after");
    assert!(
        no.starts_with("HTTP/1.1 429") && no.contains("\"resets\"") && !resets.is_empty(),
        "{no}"
    );
    eprintln!("C2: 100 spent, a new ask of 10: 429, retry-after {resets:?}");
    assert_eq!(
        s.starts().await,
        base + 2,
        "a refused or retried ask started a job"
    );

    // Waller Block's window is its own: all 100 at once.
    let mut eli = s.dial(ELI).await;
    let full = s.chat(&s.pass(WALLER_KEY, ELI), 100, "");
    let mut full = s.ask(&mut eli, &full).await;
    let job = s.job(base + 3).await;
    assert_eq!(full.status().await, 200);
    s.end(&job, 30).await;
    full.whole().await;
    assert_eq!(spent(&s.club.lines(), WALLER_KEY), Some(30));
    eprintln!("C2: Waller Block reserved its whole 100 and spent 30");

    // Film Club sees its reset come: the clock stepped, it asks again.
    s.step().await;
    let fresh = s.chat(&s.pass(FILM_KEY, MEI), 10, "");
    let mut fresh = s.ask(&mut mei, &fresh).await;
    let job = s.job(base + 4).await;
    assert_eq!(fresh.status().await, 200);
    s.end(&job, 5).await;
    fresh.whole().await;
    eprintln!("C2: a fresh window opened from outside the allocator: Film Club's ask starts again");
}

/// The allocator started again with one live job a ring, on the lend's
/// port, approved again as `svrngs approve` approves what answers there.
pub(super) async fn one_live_a_ring(s: &mut Scene) {
    s.club.stop().await;
    let port = s.club.port;
    s.club = Scene::allocator(s.model.port, port, 1, s.allowance)
        .await
        .unwrap_or_else(|e| unjudged!("the allocator did not start again: {e}"));
    let approved = lend::mutate(
        s.root(),
        &s.name,
        svrngs_node::events::By::Test,
        svrngs_node::node::approve,
    );
    assert!(approved.unwrap());
    eprintln!("$ svrngs approve {MODEL}   (the allocator started again, --per-key 1)");
}

/// C3 · Remove a ring while it uses the model.
async fn c3(s: &mut Scene) {
    one_live_a_ring(s).await;
    let base = s.starts().await;
    let (mut mei, mut eli, mut nora) = (s.dial(MEI).await, s.dial(ELI).await, s.dial(NORA).await);

    let film = s.chat(&s.pass(FILM_KEY, MEI), 30, "");
    let mut film = s.ask(&mut mei, &film).await;
    let film_job = s.job(base + 1).await;
    let waller = s.chat(&s.pass(WALLER_KEY, ELI), 30, "");
    let mut waller = s.ask(&mut eli, &waller).await;
    let waller_job = s.job(base + 2).await;
    s.write(&film_job, "film chunk 1").await;
    s.write(&waller_job, "waller chunk 1").await;
    // Set-up waits are hang guards (common/timing.rs): a loaded host only
    // makes them later.
    if !(film.carries("film chunk 1", HANG_GUARD).await
        && waller.carries("waller chunk 1", HANG_GUARD).await)
    {
        unjudged!("the two live answers did not both stream");
    }
    let queued = s.chat(&s.pass(FILM_KEY, NORA), 30, "");
    let mut queued = s.ask(&mut nora, &queued).await;
    if !queued.carries(": waits in line", HANG_GUARD).await {
        unjudged!(
            "Film Club's second ask is not waiting in line: {}",
            queued.text()
        );
    }
    if !s.fixture("hold-stops", json!({ "hold": true })).await {
        unjudged!("the backend would not hold its stops");
    }
    eprintln!("C3: live, Mei under Film Club ({film_job}) and Eli under Waller Block ({waller_job}); Nora under Film Club waits in line");

    let from = s.club.lines().len();
    s.untrust("Film Club");
    let began = Instant::now();
    // The model still has output to give: only a cut ends Mei's answer.
    let gave = s.write(&film_job, "film chunk 2").await;
    // Ended is the claim, inside the hang guard; how soon a reading against
    // the door's 2 s (common/timing.rs).
    let cut = film.ends_within(HANG_GUARD).await;
    let at = began.elapsed();
    let left = queued.ends_within(HANG_GUARD).await;
    let left_at = began.elapsed();
    let ended = |cut: Option<Duration>, at: Duration| match cut {
        Some(_) => format!("ended {at:?} after the removal's return"),
        None => format!("still open {at:?} after the removal's return"),
    };
    eprintln!(
        "C3: on a monotonic clock, Mei's live answer {} (a chunk written after the removal: {gave}); Nora's place in line {}",
        ended(cut, at),
        ended(left, left_at)
    );
    assert!(
        cut.is_some(),
        "Film Club's live answer carries on past the hang guard"
    );
    assert!(
        left.is_some(),
        "Film Club's waiting ask is still open past the hang guard"
    );
    crate::timing::timing("cut-live-answer", at, Some(TWO));
    crate::timing::timing("cut-waiting-ask", left_at, Some(TWO));

    // Waller Block's already-open answer carries a chunk written after the cut.
    s.write(&waller_job, "waller chunk 2").await;
    assert!(
        waller.carries("waller chunk 2", HANG_GUARD).await,
        "{}",
        waller.text()
    );
    eprintln!("C3: Eli's already-open answer carried waller chunk 2 after the cut");

    // The stop is the backend's to confirm; the slot is held until it does.
    let began = Instant::now();
    while s.state(&film_job).await != "stopping" {
        if began.elapsed() > HANG_GUARD {
            unjudged!(
                "{film_job} never began stopping: {}",
                s.state(&film_job).await
            );
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    s.fixture(&format!("jobs/{film_job}/confirm"), json!({}))
        .await;
    let confirmed = s
        .club
        .saw(
            from,
            |l| l.contains("free, the model says it stopped"),
            HANG_GUARD,
        )
        .await;
    assert!(confirmed.is_some(), "{:#?}", &s.club.lines()[from..]);
    // Judged by the allocator's own order, not a wait: its lines are kept
    // as it prints them, so a free before the confirmation is among them
    // by now, ahead of the confirmation's.
    let film = format!(" club: {}, ", who(FILM_KEY));
    let lines = s.club.lines();
    let first_free = lines[from..]
        .iter()
        .find(|l| l.contains(&film) && l.contains(" free, "));
    assert!(
        first_free.is_some_and(|l| l.contains("free, the model says it stopped")),
        "Film Club's slot freed before the backend confirmed: {:#?}",
        &lines[from..]
    );
    eprintln!(
        "C3: Film Club's job stopping; its slot freed only once the backend confirmed the stop"
    );

    // A slot open, the waiting ask never starts: it leaves the line, and
    // the count after Waller Block's next job, below, says nothing else
    // started.
    let left_line = |l: &str| l.contains(&film) && l.contains("left the line before it started");
    let left = s.club.saw(from, left_line, HANG_GUARD).await;
    assert!(
        left.is_some(),
        "Film Club's waiting ask never left the line: {:#?}",
        &s.club.lines()[from..]
    );
    eprintln!("C3: a slot open, Film Club's waiting ask left the line");

    // No new ask under that entry, on the connection held or a new one.
    let mut fresh = s.dial(MEI).await;
    for (on, held) in [
        ("the connection held", &mut mei),
        ("a new connection", &mut fresh),
    ] {
        let request = s.chat(&s.pass(FILM_KEY, MEI), 30, "");
        let got = s.ask(held, &request).await.whole().await;
        let kind = header_values(&got, "x-svrngs-refused");
        assert!(
            got.starts_with("HTTP/1.1 403") && kind == ["pass"],
            "Mei on {on}: {got}"
        );
        eprintln!("C3: Mei under Film Club's pass, on {on}: refused at the door");
    }
    mei.one();
    assert_eq!(s.starts().await, base + 2);

    // Waller Block starts another job once its first ends.
    s.end(&waller_job, 10).await;
    waller.whole().await;
    let next = s.chat(&s.pass(WALLER_KEY, ELI), 30, "");
    let mut next = s.ask(&mut eli, &next).await;
    let job = s.job(base + 3).await;
    assert_eq!(next.status().await, 200);
    s.end(&job, 10).await;
    next.whole().await;
    s.fixture("hold-stops", json!({ "hold": false })).await;
    eprintln!("C3: Waller Block started another job ({job})");
    // Counted after a later start the allocator made: Film Club's waiting
    // ask, had the open slot started it, would be one more job here, and a
    // reservation of Film Club's after the removal.
    assert_eq!(
        s.starts().await,
        base + 3,
        "a job started after the removal"
    );
    let lines = s.club.lines();
    let after: Vec<_> = lines[from..].iter().filter(|l| l.contains(&film)).collect();
    assert!(!after.iter().any(|l| l.contains("reserved")), "{after:#?}");
    eprintln!(
        "C3: Film Club's waiting ask never started: the backend's starts are {} with Waller Block's next",
        base + 3
    );
}

/// C4 · Removal stays local to the club.
async fn c4(s: &mut Scene) {
    let read = lend::read(s.root(), &s.name)
        .unwrap()
        .expect("the lend is declared");
    if read.terms.keys.iter().any(|k| k.name == "Film Club") {
        unjudged!("Film Club's key was never taken away (C3), so nothing is re-admitted");
    }
    let (base, from) = (s.starts().await, s.club.lines().len());
    s.trust(FILM_KEY, "Film Club");

    let mut mei = s.dial(MEI).await;
    let request = s.chat(&s.pass(FILM_KEY, MEI), 30, "");
    let mut answer = s.ask(&mut mei, &request).await;
    let job = s.job(base + 1).await;
    s.end(&job, 10).await;
    assert!(answer.whole().await.starts_with("HTTP/1.1 200"));
    eprintln!("C4: under the fresh entry, a new ask from Film Club starts ({job})");
    // Counted after that ask, not after a wait: anything of Film Club's the
    // re-admission revived, waiting or open, is one more start, reservation
    // or place in line than Mei's one ask.
    assert_eq!(s.starts().await, base + 1, "re-admission revived a job");
    let lines = s.club.lines();
    let film: Vec<_> = of(&lines[from..], FILM_KEY).collect();
    let reserved = film.iter().filter(|l| l.contains("reserved")).count();
    let waiting = film.iter().filter(|l| l.contains("waits in line")).count();
    assert_eq!((reserved, waiting), (1, 0), "{film:#?}");
    eprintln!("C4: Film Club trusted again: nothing it had waiting or open came back");

    // What reached the model, every job of the scene: nothing of svrngs,
    // the library's credential or a ring.
    let view = s.view().await;
    let jobs = view["jobs"].as_array().unwrap();
    for j in jobs {
        let heads: Vec<&str> = j["heads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_str().unwrap())
            .collect();
        let told = |h: &&str| h.starts_with("x-svrngs") || ["authorization", "cookie"].contains(h);
        assert!(!heads.iter().any(told), "{} came with {heads:?}", j["id"]);
    }
    eprintln!(
        "C4: {} jobs reached the model with no svrngs header and no credential: {}",
        jobs.len(),
        jobs[0]["heads"]
    );

    // The library stops altogether; each ring still keeps its own record.
    assert!(
        s.rings.library.rail().namespaces().unwrap().is_empty(),
        "the library holds a ring's record"
    );
    s.club.stop().await;
    s.model.stop().await;
    s.rings.library.net().close().await;
    let library = actor_of(&signing(40));
    for (ring, other, what) in [
        (
            &s.rings.film,
            &s.rings.waller,
            "film club meets on thursday",
        ),
        (
            &s.rings.waller,
            &s.rings.film,
            "waller block meets on sunday",
        ),
    ] {
        keeps_its_own(ring, other, what, &library);
    }
    eprintln!("C4: the library stopped; each ring appended an act and read it, the other ring holds none of it, and neither roster names the library");
}

/// `ring` appends `what` by its own authority and reads it; `other` holds
/// none of its record, and its roster does not name `library`.
fn keeps_its_own(ring: &Ring, other: &Ring, what: &str, library: &str) {
    use svrngs_core::tests_support::{record, Fixture};
    ring.node
        .rail()
        .commit(&ring.id, &Fixture { act: record(what) })
        .unwrap()
        .unwrap();
    assert!(
        ring.acts().contains(&what.to_string()),
        "{} cannot read its own act",
        ring.id
    );
    assert!(
        !other.node.rail().namespaces().unwrap().contains(&ring.id),
        "{} holds {}'s record",
        other.id,
        ring.id
    );
    assert!(
        !ring.roster().iter().any(|(_, k)| k == library),
        "{} names the library",
        ring.id
    );
}

/// The scene: C1–C4 in order, one verdict each.
#[tokio::test]
async fn the_library_lends_one_model_to_two_rings_and_removes_one() {
    let bars = [
        "C1 · One model, two agreements",
        "C2 · An allowance is a cap",
        "C3 · Remove a ring while it uses the model",
        "C4 · Removal stays local to the club",
    ];
    let verdicts: Vec<Verdict> = match Scene::new().await {
        Err(why) => bars
            .iter()
            .map(|_| Verdict::NeverRan(why.clone()))
            .collect(),
        Ok(mut s) => {
            let mut verdicts = Vec::new();
            for (n, bar) in bars.iter().enumerate() {
                eprintln!("— {bar}");
                let run: Pin<Box<dyn Future<Output = ()> + '_>> = match n {
                    0 => Box::pin(c1(&mut s)),
                    1 => Box::pin(c2(&mut s)),
                    2 => Box::pin(c3(&mut s)),
                    _ => Box::pin(c4(&mut s)),
                };
                verdicts.push(Caught(run).await);
            }
            s.club.stop().await;
            s.model.stop().await;
            s.rings.film.node.net().close().await;
            s.rings.waller.node.net().close().await;
            verdicts
        }
    };
    for (bar, verdict) in bars.iter().zip(&verdicts) {
        eprintln!("{bar}: {verdict}");
    }
    // A bar that failed fails the scene; one that could not judge or never
    // ran is said so the one way check.sh reads (common/unjudged.rs), never
    // a failure and never a pass (AGENTS.md 6).
    let failed = verdicts.iter().any(|v| matches!(v, Verdict::Failed(_)));
    assert!(!failed, "a bar failed");
    for (bar, verdict) in bars.iter().zip(&verdicts) {
        match verdict {
            Verdict::CouldNotJudge(why) => crate::unjudged::unjudged(&format!("{bar}: {why}")),
            Verdict::NeverRan(why) => crate::unjudged::never_ran(&format!("{bar}: {why}")),
            Verdict::Passed | Verdict::Failed(_) => {}
        }
    }
    if verdicts.iter().all(|v| matches!(v, Verdict::Passed)) {
        eprintln!("LENDING_CLUB=passed");
    }
}
