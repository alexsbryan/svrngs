// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lending club's allocation path against a real model (svrn-docs
//! LENDING_CLUB_FIRST_PROOF, "Also exercise the same allocation path with
//! one real, bounded local model; report that run separately"). The scene's
//! door, rings and allocator ([`Scene::lending`]) in front of a real
//! `llama-server` with two slots, Qwen2.5-0.5B-Instruct Q4_K_M, in place of
//! the fixture backend. A chat's `max_tokens` is the most a job may charge.
//!
//! The model cannot be held, fed or told what to report, so each case is
//! the bar's shape with what the model really does: an answer the test
//! keeps open asks for more tokens than it can give in the time judged
//! (`ignore_eos`), and each settlement is held to the usage the model
//! itself reported in the answer the asker read. The model's own word on
//! what ran is its `/slots` and its `/metrics` count of tokens predicted.
//!
//! Each bar ends in one verdict, as the scene's do. C4's model half, that
//! nothing of svrngs reaches the model, needs a backend that says what
//! headers came; llama-server says none, so it is could-not-judge here and
//! the fixture's C4 judges it. Never-ran where llama-server or the model is
//! not on this computer, or llama-server does not come up.
//!
//! `cargo test -p svrngs-node --test door club::model -- --ignored --nocapture`
//! (`SVRNGS_CLUB_MODEL` names another `.gguf` than `~/models/qwen2.5-0.5b.gguf`).

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::header_values;
use super::rings::{ELI, FILM_KEY, KIM, MEI, NORA, WALLER_KEY};
use super::scene::{of, one_live_a_ring, spent, unjudged, Caught, Proc, Scene, Verdict};

/// Each key's tokens a window: a fixture value, not a product's.
const ALLOWANCE: u64 = 1000;
/// A long answer: more than the model gives in the seconds a case watches.
const LONG: u64 = 900;
const TWO: Duration = Duration::from_secs(2);
const SOON: Duration = Duration::from_secs(30);

/// A question the model answers in a few tokens, so a settlement below its
/// reservation shows.
const SHORT: &str = "Answer with one word: what color is the sky on a clear day?";

/// A streamed chat of at most `max` tokens; `on` keeps the model writing
/// until `max` (`ignore_eos`).
fn body(question: &str, max: u64, on: bool) -> Value {
    json!({ "model": "qwen2.5-0.5b", "stream": true, "max_tokens": max,
        "temperature": 0, "ignore_eos": on,
        "messages": [{ "role": "user", "content": question }] })
}

/// The completion tokens the model reported in an answer, as the asker read it.
fn reported(text: &str) -> Option<u64> {
    text.match_indices("\"completion_tokens\":")
        .filter_map(|(at, k)| {
            let rest = &text[at + k.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        })
        .last()
}

/// The model's own counters and slots.
async fn predicted(s: &Scene) -> u64 {
    let url = format!("http://127.0.0.1:{}/metrics", s.model.port);
    let got = s.http.get(url).send().await;
    let text = got
        .unwrap_or_else(|e| unjudged!("the model's /metrics did not answer: {e}"))
        .text()
        .await
        .unwrap();
    text.lines()
        .find_map(|l| l.strip_prefix("llamacpp:tokens_predicted_total "))
        .and_then(|n| n.trim().parse::<f64>().ok())
        .map(|n| n as u64)
        .unwrap_or_else(|| unjudged!("no tokens_predicted_total in /metrics"))
}

/// Whether the model says slot `id` is running a job.
async fn processing(s: &Scene, id: u64) -> bool {
    let url = format!("http://127.0.0.1:{}/slots", s.model.port);
    let got = s.http.get(url).send().await;
    let slots: Value = got
        .unwrap_or_else(|e| unjudged!("the model's /slots did not answer: {e}"))
        .json()
        .await
        .unwrap();
    let slot = slots
        .as_array()
        .and_then(|a| a.iter().find(|x| x["id"] == id));
    slot.unwrap_or_else(|| unjudged!("no slot {id} in /slots: {slots}"))["is_processing"]
        .as_bool()
        .unwrap()
}

/// The slot the allocator last said `key` reserved, from its own lines.
fn slot_of(lines: &[String], key: u8) -> u64 {
    of(lines, key)
        .filter(|l| l.contains(", reserved "))
        .filter_map(|l| l.split(", slot ").nth(1)?.split(',').next()?.parse().ok())
        .last()
        .unwrap_or_else(|| unjudged!("no slot reserved for {key}: {lines:#?}"))
}

/// C1 · One model, two agreements: each debit is the model's own count, in
/// the ring chosen; Kim and a replayed pass reach nothing.
async fn c1(s: &mut Scene) {
    s.trust(FILM_KEY, "Film Club");
    s.trust(WALLER_KEY, "Waller Block");
    let mut nora = s.dial(NORA).await;
    for (by, ring) in [(FILM_KEY, "Film Club"), (WALLER_KEY, "Waller Block")] {
        let request = s.request(&s.pass(by, NORA), &body(SHORT, 48, false), "");
        let got = s.ask(&mut nora, &request).await.whole().await;
        assert!(got.starts_with("HTTP/1.1 200"), "Nora under {ring}: {got}");
        let used = reported(&got).unwrap_or_else(|| unjudged!("the model said no usage: {got}"));
        if used >= 48 {
            unjudged!(
                "the model used all 48 it reserved, so a settlement at its count does not show"
            );
        }
        let lines = s.club.lines();
        assert_eq!(
            spent(&lines, by),
            Some(used),
            "{ring} is charged what the model reported, {used} of the 48 reserved: {lines:#?}"
        );
        eprintln!(
            "C1: Nora under {ring}: the model answered in {used} tokens; {ring} spent {used}"
        );
    }
    let lines = s.club.lines();
    let (film, waller) = (spent(&lines, FILM_KEY), spent(&lines, WALLER_KEY));
    eprintln!(
        "C1: Film Club {film:?} spent, Waller Block {waller:?}: each debit in the ring chosen"
    );

    let (said, before) = (s.club.lines().len(), predicted(s).await);
    let mut kim = s.dial(KIM).await;
    for (what, pass) in [
        ("Kim, the same reference and no pass", String::new()),
        ("Kim, replaying Mei's pass", s.pass(FILM_KEY, MEI)),
    ] {
        let request = s.request(&pass, &body(SHORT, 48, false), "");
        let got = s.ask(&mut kim, &request).await.whole().await;
        let kind = header_values(&got, "x-svrngs-refused");
        assert!(
            got.starts_with("HTTP/1.1 403")
                && kind == [if pass.is_empty() { "pass" } else { "unvouched" }],
            "{what}: {got}"
        );
        eprintln!("C1: {what}: refused at the door");
    }
    assert_eq!(
        predicted(s).await,
        before,
        "a refused ask reached the model"
    );
    assert_eq!(
        s.club.lines().len(),
        said,
        "a refused ask reached the allocator"
    );
    eprintln!("C1: the model predicted no token for either");
}

/// C2 · An allowance is a cap, in the model's tokens.
async fn c2(s: &mut Scene) {
    s.step().await;
    let (mut nora, mut mei) = (s.dial(NORA).await, s.dial(MEI).await);
    // Two 600s against Film Club's 1000, both slots free: one runs.
    let long = |holder| {
        s.request(
            &s.pass(FILM_KEY, holder),
            &body("Tell me a long story.", 600, true),
            "",
        )
    };
    let (first, second) = (long(NORA), long(MEI));
    let mut a = s.ask(&mut nora, &first).await;
    let mut b = s.ask(&mut mei, &second).await;
    let (sa, sb) = (a.status().await, b.status().await);
    let (mut ran, mut refused) = match (sa, sb) {
        (200, 429) => (a, b),
        (429, 200) => (b, a),
        _ => panic!("two 600s against 1000 answered {sa} and {sb}"),
    };
    let no = refused.whole().await;
    assert!(no.contains("resets"), "{no}");
    let got = ran.whole().await;
    let used = reported(&got).unwrap_or_else(|| unjudged!("the model said no usage: {got}"));
    assert_eq!(
        spent(&s.club.lines(), FILM_KEY),
        Some(used),
        "{:#?}",
        s.club.lines()
    );
    eprintln!("C2: two 600s against 1000 with both slots free: one ran, the other refused 429; settled at the model's {used}");

    // What is left, and one more, against the cap.
    let left = ALLOWANCE - used;
    let over = s.request(&s.pass(FILM_KEY, MEI), &body(SHORT, left + 1, false), "");
    let no = s.ask(&mut mei, &over).await.whole().await;
    let resets = header_values(&no, "retry-after");
    assert!(
        no.starts_with("HTTP/1.1 429") && !resets.is_empty(),
        "{left} + 1: {no}"
    );
    eprintln!(
        "C2: {} asked with {left} left: 429, retry-after {resets:?}",
        left + 1
    );

    let mark = "Idempotency-Key: c2-model-ask\r\n";
    let fits = s.request(&s.pass(FILM_KEY, NORA), &body(SHORT, left, false), mark);
    let got = s.ask(&mut nora, &fits).await.whole().await;
    assert!(
        got.starts_with("HTTP/1.1 200"),
        "{left} asked with {left} left: {got}"
    );
    let more = reported(&got).unwrap_or_else(|| unjudged!("the model said no usage: {got}"));
    assert_eq!(spent(&s.club.lines(), FILM_KEY), Some(used + more));
    eprintln!("C2: {left} asked with {left} left ran, and settled at the model's {more}");

    let lines = s.club.lines();
    let before = (predicted(s).await, spent(&lines, WALLER_KEY));
    let moved = s.request(&s.pass(WALLER_KEY, NORA), &body(SHORT, left, false), mark);
    let no = s.ask(&mut nora, &moved).await.whole().await;
    assert!(
        no.starts_with("HTTP/1.1 409"),
        "the retry under Waller Block's pass: {no}"
    );
    let lines = s.club.lines();
    assert_eq!(spent(&lines, WALLER_KEY), before.1, "{lines:#?}");
    let last = of(&lines, WALLER_KEY).last();
    assert!(last.is_some_and(|l| l.contains("refused")), "{lines:#?}");
    assert_eq!(spent(&lines, FILM_KEY), Some(used + more), "{lines:#?}");
    assert_eq!(predicted(s).await, before.0, "the retry reached the model");
    eprintln!("C2: that ask retried under Waller Block's pass: 409, nothing charged and nothing predicted");

    let mut eli = s.dial(ELI).await;
    let full = s.request(&s.pass(WALLER_KEY, ELI), &body(SHORT, ALLOWANCE, false), "");
    let got = s.ask(&mut eli, &full).await.whole().await;
    assert!(
        got.starts_with("HTTP/1.1 200"),
        "Waller Block's whole 1000: {got}"
    );
    eprintln!(
        "C2: Waller Block reserved its whole {ALLOWANCE}, settled at {:?}",
        spent(&s.club.lines(), WALLER_KEY)
    );
}

/// C3 · Remove a ring while the model writes for both.
async fn c3(s: &mut Scene) {
    one_live_a_ring(s).await;
    let (mut mei, mut eli, mut nora) = (s.dial(MEI).await, s.dial(ELI).await, s.dial(NORA).await);
    let story = |by, holder| {
        s.request(
            &s.pass(by, holder),
            &body("Tell me a long story.", LONG, true),
            "",
        )
    };
    // Waller Block first, then Mei: her head's arrival is when the door
    // starts watching her answer, once at once and then every second.
    let mut waller = s.ask(&mut eli, &story(WALLER_KEY, ELI)).await;
    if waller.status().await != 200 {
        unjudged!(
            "Waller Block's live answer did not start: {}",
            waller.text()
        );
    }
    let mut film = s.ask(&mut mei, &story(FILM_KEY, MEI)).await;
    if film.status().await != 200 {
        unjudged!("Film Club's live answer did not start: {}", film.text());
    }
    let mei_at = Instant::now();
    if !(film.carries("\"content\":", SOON).await && waller.carries("\"content\":", SOON).await) {
        unjudged!("the two live answers did not both stream");
    }
    // Nora's ask asks little, so it still fits Film Club's allowance once
    // Mei's cut answer is charged all it reserved: whether it starts is
    // then the line's and the door's alone. Its head comes about 400 ms
    // after Mei's, so the door's checks of the two are that far apart.
    tokio::time::sleep(Duration::from_millis(400).saturating_sub(mei_at.elapsed())).await;
    let short = s.request(&s.pass(FILM_KEY, NORA), &body(SHORT, 48, false), "");
    let mut queued = s.ask(&mut nora, &short).await;
    if !queued.carries(": waits in line", TWO).await {
        unjudged!(
            "Film Club's second ask is not waiting in line: {}",
            queued.text()
        );
    }
    let nora_at = Instant::now();
    let apart = nora_at - mei_at;
    if !(Duration::from_millis(200)..Duration::from_millis(800)).contains(&apart) {
        unjudged!("Nora's head came {apart:?} after Mei's, not about 400 ms");
    }
    let slot = slot_of(&s.club.lines(), FILM_KEY);
    eprintln!("C3: the model writes for Mei under Film Club (slot {slot}) and Eli under Waller Block; Nora under Film Club waits in line, her head {apart:?} after Mei's");

    // The removal lands just after the door's check of Nora's place, so
    // Mei's check comes first, `apart` before Nora's next.
    let ticks = nora_at.elapsed().as_millis() / 1000 + 1;
    let after = nora_at + Duration::from_millis(ticks as u64 * 1000 + 50);
    tokio::time::sleep_until(after.into()).await;
    let from = s.club.lines().len();
    let at_cut = waller.text().len();
    s.untrust("Film Club");
    let began = Instant::now();
    let cut = film.ends_within(TWO).await;
    let at = began.elapsed();
    let left = queued
        .ends_within(TWO.saturating_sub(began.elapsed()))
        .await;
    let left_at = began.elapsed();
    eprintln!("C3: on a monotonic clock from the removal's return, Mei's live answer ended: {cut:?} at {at:?}; Nora's place in line: {left:?} at {left_at:?}");
    let started: Vec<_> = of(&s.club.lines()[from..], FILM_KEY)
        .filter(|l| l.contains(", reserved "))
        .cloned()
        .collect();
    assert!(
        started.is_empty(),
        "Film Club's waiting ask started after its key was removed: {started:?}"
    );
    assert!(
        cut.is_some() && at <= TWO,
        "Film Club's live answer carries on past 2 s"
    );
    assert!(
        left.is_some() && left_at <= TWO,
        "Film Club's waiting ask is still open past 2 s"
    );
    let cut_text = film.text();
    assert!(
        !cut_text.contains("[DONE]") && reported(&cut_text).is_none(),
        "Mei's answer ended on its own, not by the cut: the model had no more to give"
    );
    eprintln!("C3: Mei's answer was cut mid-answer: no usage and no [DONE] reached her");

    // Waller Block's already-open answer goes on.
    let began = Instant::now();
    while waller.text().len() <= at_cut + 200 && began.elapsed() < TWO {
        waller.read(TWO).await;
    }
    assert!(
        waller.text().len() > at_cut + 200,
        "Eli's answer stopped with the cut"
    );
    eprintln!(
        "C3: Eli's already-open answer carried {} more bytes after the cut",
        waller.text().len() - at_cut
    );

    // The slot frees on the model's word, and the line's ask never runs.
    let freed = s
        .club
        .saw(
            from,
            |l| l.contains("free, the model says it stopped"),
            SOON,
        )
        .await;
    assert!(freed.is_some(), "{:#?}", &s.club.lines()[from..]);
    let lines = s.club.lines();
    let film_after: Vec<_> = lines[from..]
        .iter()
        .filter(|l| l.contains(&format!(" club: {}, ", super::scene::who(FILM_KEY))))
        .collect();
    let stopping = film_after
        .iter()
        .position(|l| l.contains("stopping, held until the model says it stopped"));
    let free = film_after
        .iter()
        .position(|l| l.contains("free, the model says it stopped"));
    assert!(stopping.is_some() && stopping < free, "{film_after:#?}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !processing(s, slot).await,
        "the model runs slot {slot} after the cut"
    );
    let lines = s.club.lines();
    let film_after: Vec<_> = lines[from..]
        .iter()
        .filter(|l| l.contains(&format!(" club: {}, ", super::scene::who(FILM_KEY))))
        .collect();
    assert!(
        film_after
            .iter()
            .any(|l| l.contains("left the line before it started")),
        "{film_after:#?}"
    );
    assert!(
        !film_after.iter().any(|l| l.contains("reserved")),
        "{film_after:#?}"
    );
    eprintln!("C3: slot {slot} freed when the model's /slots said it stopped; it stays idle, and Film Club's waiting ask never started");

    let mut fresh = s.dial(MEI).await;
    for (on, held) in [
        ("the connection held", &mut mei),
        ("a new connection", &mut fresh),
    ] {
        let request = s.request(&s.pass(FILM_KEY, MEI), &body(SHORT, 48, false), "");
        let got = s.ask(held, &request).await.whole().await;
        let kind = header_values(&got, "x-svrngs-refused");
        assert!(
            got.starts_with("HTTP/1.1 403") && kind == ["pass"],
            "Mei on {on}: {got}"
        );
        eprintln!("C3: Mei under Film Club's pass, on {on}: refused at the door");
    }

    let got = waller.whole().await;
    let used = reported(&got).unwrap_or_else(|| unjudged!("the model said no usage: {got}"));
    assert_eq!(spent(&s.club.lines(), WALLER_KEY), Some(used));
    let next = s.request(&s.pass(WALLER_KEY, ELI), &body(SHORT, 48, false), "");
    let got = s.ask(&mut eli, &next).await.whole().await;
    assert!(
        got.starts_with("HTTP/1.1 200"),
        "Waller Block's next job: {got}"
    );
    eprintln!("C3: Eli's answer ended at the model's {used}, charged {used}; Waller Block started another job");
}

/// llama-server with two slots on a free loopback port, once `/health`
/// answers: the reason it could not be, otherwise.
async fn llama(gguf: &std::path::Path, log: &std::path::Path) -> Result<Proc, String> {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let out = std::fs::File::create(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let child = tokio::process::Command::new("/opt/homebrew/bin/llama-server")
        .args([
            "-m",
            &gguf.to_string_lossy(),
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .args(["-np", "2", "-c", "8192", "--metrics", "--no-webui"])
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("llama-server did not start: {e}"))?;
    let health = format!("http://127.0.0.1:{port}/health");
    let http = reqwest::Client::new();
    for _ in 0..120 {
        if http
            .get(&health)
            .send()
            .await
            .is_ok_and(|a| a.status().is_success())
        {
            return Ok(Proc::ran(child, port));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(format!(
        "llama-server did not answer /health within a minute; see {}",
        log.display()
    ))
}

#[tokio::test]
#[ignore = "a real llama-server and its model; by hand"]
async fn the_club_lends_a_real_model() {
    let bars = [
        "C1 · One model, two agreements",
        "C2 · An allowance is a cap",
        "C3 · Remove a ring while it uses the model",
        "C4 · Removal stays local to the club",
    ];
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let gguf = std::env::var_os("SVRNGS_CLUB_MODEL")
        .map(Into::into)
        .unwrap_or_else(|| home.join("models/qwen2.5-0.5b.gguf"));
    let log = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("club-model-llama.log");
    let missing = [
        (!gguf.is_file()).then(|| gguf.display().to_string()),
        (!std::path::Path::new("/opt/homebrew/bin/llama-server").is_file())
            .then(|| "/opt/homebrew/bin/llama-server".to_string()),
    ];
    let missing: Vec<_> = missing.into_iter().flatten().collect();
    let started = if missing.is_empty() {
        match llama(&gguf, &log).await {
            Ok(model) => Scene::lending(model, ALLOWANCE).await,
            Err(why) => Err(why),
        }
    } else {
        Err(format!("not on this computer: {}", missing.join(", ")))
    };
    let verdicts: Vec<Verdict> = match started {
        Err(why) => bars
            .iter()
            .map(|_| Verdict::NeverRan(why.clone()))
            .collect(),
        Ok(mut s) => {
            eprintln!(
                "model| {} under llama-server, two slots, its log {}",
                gguf.display(),
                log.display()
            );
            let mut verdicts = Vec::new();
            for (n, bar) in bars.iter().enumerate().take(3) {
                eprintln!("— {bar}");
                let run: Pin<Box<dyn Future<Output = ()> + '_>> = match n {
                    0 => Box::pin(c1(&mut s)),
                    1 => Box::pin(c2(&mut s)),
                    _ => Box::pin(c3(&mut s)),
                };
                verdicts.push(Caught(run).await);
            }
            verdicts.push(Verdict::CouldNotJudge(
                "llama-server does not say what headers came with a job; the fixture's C4 judges what reaches the model, and the rings' records need no model".into(),
            ));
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
    let judged = verdicts[..3].iter().all(|v| matches!(v, Verdict::Passed));
    if matches!(verdicts[0], Verdict::NeverRan(_)) {
        eprintln!("CLUB_MODEL=never-ran");
        return;
    }
    assert!(judged, "a bar the model judges did not pass");
    eprintln!("CLUB_MODEL=passed");
}
