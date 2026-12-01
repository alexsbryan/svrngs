//! **A lender uses her own lend for a while** (svrn-docs rings/current/
//! LENDER_HOLD.md, its §6 demo): the acceptance scene of "I'm using it",
//! by the home pages in a real browser, a real llama-server and a real
//! Jellyfin. Lin lends her model to House, her own group, where Sam and Bo
//! are, and to Film Club by a link, which Mei and Ana each paste. While
//! Mei's answer streams, Lin opens **I'm using it** on her model's line,
//! reads what it will do, and picks **For an hour**. Ana, opening the link
//! fresh, is told Lin is using it, when it's back, and that her link still
//! works. Mei's answer is cut once its thirty seconds are up, and
//! llama-server's own slot goes idle. Lin uses the model herself, through
//! svrngs and on localhost. She changes the end, then, from a terminal,
//! makes it a minute: when the minute passes it is shared again with no one
//! pressing anything, and Mei's and Ana's same links answer. With a limit
//! of 2, the same button keeps Lin one place: nobody is cut, and Bo, past
//! the one place left, is told Lin is using one. Letting everyone in while
//! she keeps her place asks first, and Cancel leaves it. On film night Sam
//! is watching Lin's Jellyfin; Lin holds it until she's done; Sam's player
//! is refused its next request, Ana's saved link tells her the same, and
//! after **I'm done** the same link plays.
//!
//! The invariant it relies on: **a hold is a state beside the lend, read
//! at each request and each sweep against the clock** (svrngs-node
//! lend/mine.rs `mine`, door/mine.rs `facing` and `past_grace`): nothing
//! of the lend's terms is written, its end needs no timer, and what it
//! does is decided once from the lend's limit (`Held::of`).
//!
//! No bar passes or fails on how long something took: each asserts a
//! state, and each wait is a hang guard, which past the load bar is
//! could-not-judge (people.rs `late`). Where a bar compares times, it is
//! an instant against an instant (a cut no earlier than its grace's end;
//! a link refused after its end began, or let in before it), which load
//! can only push later, never cross.
//!
//! Each bar has one verdict: passed; failed, with the assertion that
//! failed; could-not-judge, a wait that ran out past the load bar, a
//! condition the scene could not set (B9: a path guessed in Lin's home is
//! never counted), or a bar after one it needs that did not pass;
//! never-ran, the model or llama-server not where `crate::model::here`
//! finds them, or, for film night alone, Jellyfin not installed, said with
//! what is missing. The scene prints `HOLD_SCENE=passed` only when every
//! bar passed.
//!
//! llama-server runs as the borrow scene runs it (borrow.rs `llama`): two
//! slots, ignoring the end of its answer, so an answer stops only when it
//! is cut, the fixture's choice and not a product's. Its `GET /slots` is
//! asked on localhost, as Lin's own computer asks it, never through svrngs.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;

use serde_json::{json, Value};
use svrngs_node::lend::{self, Back, Held, LendName, Mine};

use crate::borrow::{exact, link_for, llama, text, Caught, Verdict};
use crate::films::{node, Jellyfin};
use crate::harness::Engine;
use crate::people::{late, Browsers, Person, Scene, Unjudged};

const DRIVER: &str = "crates/svrngs/tests/scenes/hold.mjs";
/// The lend's name, as Lin types it.
const LEND: &str = "model";
const HOUSE: &str = "House";
const FILM: &str = "Film Club";
/// How Lin's links name her, as she types it.
const LIBRARY: &str = "Lin's house";
const PROMPT: &str = "Describe an evening in a shared house, room by room.";
/// Lin's model's line on her home page, and its two folds: the settings,
/// and I'm using it, which sits beside them so it shows with the row shut.
const ROW: &str = "#lent li:has(> details[aria-label=\"model\"])";
const FOLD: &str = "details[aria-label=\"model\"]";
const HOLD: &str = "#lent li:has(> details[aria-label=\"model\"]) > details:has(> summary:text-is(\"I’m using it\"))";
const CHANGE: &str = "#lent li:has(> details[aria-label=\"model\"]) > details:has(> summary:text-is(\"Change end time\"))";
/// What the door traces as it decides whether a use outlives a lock's
/// grace (svrngs-node door/mine.rs `past_grace`), on every sweep: it cuts
/// only where the trace says `own=false`, `held=Lock` and `past=true`.
const CUT: &str = "a use cut once its lender's lock is past its grace";

/// The grace a lock gives what was open: the door's own measure of "a
/// person is using it" (svrngs-node door/limit.rs `WINDOW`).
fn grace() -> i64 {
    svrngs_node::door::limit::WINDOW.as_secs() as i64
}

/// Everyone in the scene, and what the bars hand on.
struct Cast {
    scene: Scene,
    browsers: Browsers,
    lin: Person,
    sam: Person,
    bo: Person,
    mei: Person,
    ana: Person,
    /// House's id.
    house: String,
    /// Where llama-server answers on Lin's computer.
    port: u16,
    /// Film Club's link to the model.
    link: String,
    /// When Lin's first hold began, by her computer's clock.
    from: i64,
    /// The length of Lin's svrngs.log when she pressed, for the traces after.
    pressed: usize,
    /// Where Lin's svrngs.log stood when she kept one place.
    kept: usize,
    /// Why film night never ran, where Jellyfin is not installed.
    never: Option<String>,
    /// llama-server's task for Mei's first answer.
    mei_task: i64,
    /// Mei's and Sam's tasks as Lin keeps one place.
    tasks: Vec<i64>,
    /// When llama-server was started, by the wall clock: its log stamps
    /// time since then.
    llama_t0: f64,
    /// When Lin's door traced Mei's cut.
    cut_at: f64,
    /// llama-server's log, where it says each task it cancelled.
    llama_log: PathBuf,
    /// Jellyfin, kept until the scene ends.
    jellyfin: Option<Jellyfin>,
}

/// `steps` pressed on `who`'s page by the driver: each step's answer. A
/// wait that ran out is [`late`]; any other step that failed fails the bar,
/// as does an error raised on a page of svrngs's own (its host
/// `svrngs.localhost`). A lent program's page's errors are printed, not
/// judged: llama-server's chat and Jellyfin are told 503 while Lin uses
/// them, and how their scripts take it is theirs.
async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    let last = done.last().cloned().unwrap_or(got.clone());
    let error = last["error"].as_str().unwrap_or_default();
    let errors = got["errors"].as_array().cloned().unwrap_or_default();
    let (own, lent): (Vec<_>, Vec<_>) = errors.iter().partition(|e| {
        e.as_str()
            .unwrap_or_default()
            .starts_with("svrngs.localhost")
    });
    if !lent.is_empty() {
        eprintln!("{who}'s lent pages raised, not judged: {lent:?}");
    }
    if got["failed"] == true
        && (error.contains(" ms") && error.contains("within") || error.contains("Timeout"))
    {
        late(format!(
            "{who}'s steps did not go as LENDER_HOLD §6 says within their bound: {last:#}"
        ))
        .await;
    }
    assert!(
        got["failed"] != true && own.is_empty(),
        "{who}'s steps did not go as LENDER_HOLD §6 says: {last:#}; svrngs's pages' errors {own:?}"
    );
    done
}

/// The status and refusal kind the step at `i` of `done` landed on.
fn landed(done: &[Value], i: usize) -> (i64, String) {
    let step = &done[i];
    let status = step["status"].as_i64().unwrap_or(0);
    (
        status,
        step["refused"].as_str().unwrap_or_default().to_string(),
    )
}

/// Seconds since 1970 by this computer's clock, which every person's
/// computer here shares.
fn now() -> f64 {
    let since = std::time::UNIX_EPOCH
        .elapsed()
        .expect("the clock is past 1970");
    since.as_secs_f64()
}

/// `person`'s data dir, where their svrngs keeps what they lend and borrow.
fn data(person: &Person) -> PathBuf {
    person.home.join(".svrngs")
}

fn named(lend: &str) -> LendName {
    LendName::parse(lend).expect("a lend's name")
}

/// Lin's hold on `lend` now, as her door reads it (lend/mine.rs `mine`).
fn held(lin: &Person, lend: &str) -> Option<Mine> {
    let read = lend::mine(&data(lin), &named(lend), svrngs_node::door::unix_now());
    read.expect("Lin's hold reads")
}

/// The bytes of Lin's declaration of `lend`, and of her hold on it.
fn kept_bytes(lin: &Person, lend: &str) -> (Vec<u8>, Vec<u8>) {
    let dir = data(lin);
    let declared = lend::lends_dir(&dir).join(format!("{lend}.json"));
    let held = lend::mine_path(&dir, &named(lend));
    (
        std::fs::read(declared).expect("Lin's declaration"),
        std::fs::read(held).unwrap_or_default(),
    )
}

/// The limit Lin's declaration of `lend` says.
fn limit(lin: &Person, lend: &str) -> Option<std::num::NonZeroU16> {
    let read = lend::read(&data(lin), &named(lend)).expect("Lin's declaration reads");
    read.expect("Lin lends it").terms.limit
}

/// Whether `person`'s computer marks `link` stopped (svrngs-node borrow.rs
/// `stopped`).
fn stopped(person: &Person, link: &str) -> bool {
    let link = svrngs_node::borrow::Borrow::parse(link).expect("a borrow link");
    link.stopped(&data(person))
}

/// The tasks llama-server on `port` is decoding now, by its own `/slots`.
async fn decoding(port: u16) -> Vec<i64> {
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let got = http
        .get(format!("http://127.0.0.1:{port}/slots"))
        .send()
        .await;
    let got = got
        .expect("llama-server answers /slots")
        .bytes()
        .await
        .unwrap();
    let slots: Value = serde_json::from_slice(&got).expect("/slots answers JSON");
    let slots = slots.as_array().cloned().unwrap_or_default();
    let busy = slots.iter().filter(|s| s["is_processing"] == true);
    busy.map(|s| s["id_task"].as_i64().unwrap_or(-1)).collect()
}

/// Until llama-server decodes exactly `n` tasks, read every half second, a
/// hang guard of `within` seconds: the tasks then.
async fn decoding_n(port: u16, n: usize, within: f64, why: &str) -> Vec<i64> {
    let end = now() + within;
    loop {
        let tasks = decoding(port).await;
        if tasks.len() == n {
            return tasks;
        }
        if now() > end {
            late(format!(
                "llama-server decodes {tasks:?}, not {n} tasks, {within} s on: {why}"
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// What llama-server holds now, said at `when` after the cut: every TCP
/// connection on its port and whose (`lsof`), and each slot's task, whether
/// it is processing, and how many tokens it has decoded (`/slots`).
async fn snapshot(c: &Cast, when: &str) {
    let at = format!("-iTCP:{}", c.port);
    let held = std::process::Command::new("lsof")
        .args(["-nP", &at])
        .output();
    let held = held.map_or_else(
        |e| e.to_string(),
        |o| String::from_utf8_lossy(&o.stdout).into_owned(),
    );
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let got = http
        .get(format!("http://127.0.0.1:{}/slots", c.port))
        .send()
        .await;
    let slots = match got {
        Ok(got) => serde_json::from_slice::<Value>(&got.bytes().await.unwrap_or_default())
            .unwrap_or(Value::Null),
        Err(e) => Value::String(e.to_string()),
    };
    let slots: Vec<String> = slots
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let next = &s["next_token"];
            let decoded = next[0]["n_decoded"].as_i64().or(next["n_decoded"].as_i64());
            format!(
                "slot {} task {} processing {} decoded {decoded:?}",
                s["id"], s["id_task"], s["is_processing"]
            )
        })
        .collect();
    eprintln!(
        "B5 {when} (wall {:.3}, cut+{:.3} s): slots {slots:?}; lsof:\n{held}",
        now(),
        now() - c.cut_at
    );
}

/// llama-server's log lines for `task`, each with its uptime stamp put on
/// the wall clock (`M.SS.mmm.uuu` since [`Cast::llama_t0`]).
fn llama_lines(c: &Cast, task: i64) -> Vec<String> {
    let log = std::fs::read_to_string(&c.llama_log).unwrap_or_default();
    let of = format!("task {task} |");
    let cancel = format!("id_task = {task}");
    let wall = |stamp: &str| {
        let p: Vec<f64> = stamp.split('.').filter_map(|n| n.parse().ok()).collect();
        (p.len() == 4).then(|| c.llama_t0 + p[0] * 60.0 + p[1] + p[2] / 1e3 + p[3] / 1e6)
    };
    let kept = log.lines().filter(|l| {
        (l.contains(&of)
            && (l.contains("launch") || l.contains("release") || l.contains("n_decoded")))
            || l.ends_with(&cancel)
    });
    let said = kept.map(|l| {
        let stamp = l.split_whitespace().next().unwrap_or_default();
        let at = wall(stamp).map_or("?".into(), |w| format!("{w:.3}, cut{:+.3} s", w - c.cut_at));
        format!("[{at}] {l}")
    });
    said.collect()
}

/// Until llama-server's own log says it cancelled `task`, read every half
/// second, a hang guard of `within` seconds: the GPU freed by the client
/// going, not by the answer reaching its context's end (`truncated = 1`),
/// which /slots alone cannot tell apart. Ran out, who still holds a
/// connection to it is said first (`lsof`), so the next run's reader knows
/// where the stream is kept open.
async fn cancelled(c: &Cast, task: i64, within: f64, why: &str) {
    let said = format!("cancel task, id_task = {task}");
    let end = now() + within;
    loop {
        let log = std::fs::read_to_string(&c.llama_log).unwrap_or_default();
        if log.lines().any(|l| l.ends_with(&said)) {
            return;
        }
        if now() > end {
            let at = format!("-iTCP:{}", c.port);
            let held = std::process::Command::new("lsof")
                .args(["-nP", &at])
                .output();
            let held = held.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
            let ended = log
                .lines()
                .filter(|l| l.contains(&format!("task {task} | stop processing")))
                .collect::<Vec<_>>();
            eprintln!("llama-server's connections now: {held:?}; task {task}'s end: {ended:?}");
            late(format!(
                "llama-server did not cancel task {task} {within} s on: {why}; its end: {ended:?}"
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// How long `person`'s svrngs.log is now.
fn log_len(person: &Person) -> usize {
    std::fs::metadata(person.log()).map_or(0, |m| m.len() as usize)
}

/// `person`'s svrngs.log from byte `from` to `to`, or its end.
fn log_between(person: &Person, from: usize, to: Option<usize>) -> String {
    let all = std::fs::read(person.log()).unwrap_or_default();
    let to = to.unwrap_or(all.len()).min(all.len());
    String::from_utf8_lossy(&all[from.min(to)..to]).into_owned()
}

/// Each trace in `log` of a use of `lend` cut for outlasting a lock's grace.
fn cuts<'a>(log: &'a str, lend: &str) -> Vec<&'a str> {
    let of = format!("lend={lend} ");
    log.lines()
        .filter(|l| l.contains(CUT) && l.contains(&of))
        .filter(|l| {
            [" own=false", " held=Lock", " past=true"]
                .iter()
                .all(|w| l.contains(w))
        })
        .collect()
}

/// The instant a trace line was written, in seconds since 1970.
fn traced_at(line: &str) -> f64 {
    let stamp = line.split_whitespace().next().unwrap_or_default();
    let at = chrono::DateTime::parse_from_rfc3339(stamp);
    let at = at.unwrap_or_else(|e| panic!("a trace with no time ({e}): {line}"));
    at.timestamp_micros() as f64 / 1e6
}

/// The `/videos/<film>/…` paths of `person`'s browser, each answer and failure.
async fn film_net(browsers: &mut Browsers, who: &str, film: &str) -> Vec<Value> {
    let id = film.to_lowercase().replace('-', "");
    let got = browsers
        .tell(json!({ "do": "net", "who": who, "match": format!("^/videos/{id}/") }))
        .await;
    got["net"].as_array().cloned().unwrap_or_default()
}

/// The words a borrower's tab reads while Lin holds `lend` for a time.
fn waits_words(lend: &str) -> String {
    format!(
        "Lin is using {lend} now\\. It’s back in about (a minute|\\d+ minutes|\\d+ hours)\\. Your link still works\\."
    )
}

/// B1. Lin lends llama-server from her home page to House, then to Film
/// Club by a link; I'm using it shows on her model's line with its
/// settings shut. Mei pastes Film Club's link and her answer streams, one
/// task on llama-server.
async fn lends(c: &mut Cast) {
    let port = c.port;
    let at = format!("llama-server, at localhost:{port}");
    let found = format!("details:has(> summary:text-is(\"{at}\"))");
    let home = format!("{}?view=computer", c.lin.home_page());
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": home },
            { "click": "Look for programs running on this computer", "until": format!("llama-server, at localhost:{port}"), "within": 60_000 },
            { "unfold": found },
            { "fill": format!("{found} input[name=name]"), "value": LEND },
            { "fill": format!("{found} input[name=kind]"), "value": "llama-server" },
            { "check": format!("{found} label:has-text(\"{HOUSE}\") input") },
            { "click": format!("Lend it to {HOUSE}"), "in": at, "until": "Yes, lend it" },
            { "click": "Yes, lend it", "in": at, "until": exact(&format!("Lent to {HOUSE}.")) },
            { "goto": home },
            { "shown": format!("{HOLD} > summary") },
            { "unfold": FOLD },
            { "see": "input[name=group]" },
            { "fill": "input[name=group]", "value": FILM },
            { "fill": "input[name=library]", "value": LIBRARY },
            { "click": "Lend to a group", "until": exact(&format!("Send {FILM} this link: svrngs://borrow/")) },
            { "shot": "lin-lends", "say": "Lin lends her model to the house, and to Film Club by a link. On its line: I’m using it.", "at": ROW },
        ]),
    )
    .await;
    c.link = link_for(&text(&done), FILM);
    eprintln!("B1: Lin lends {LEND} to {HOUSE} and to {FILM} by a link; I’m using it shows with the row shut");

    let kept = format!("{LEND}, lent to “{FILM}” by “{LIBRARY}”. Open it below.");
    steps(
        &mut c.browsers,
        "mei",
        json!([
            { "goto": format!("{}?view=join", c.mei.home_page()) },
            { "see": "input[name=link]" },
            { "fill": "input[name=link]", "value": c.link },
            { "wait": exact(&kept) },
            { "tab": format!("Open {LEND}") },
            { "see": "textarea", "within": 90_000 },
            { "fill": "textarea", "value": PROMPT },
            { "press": "Enter", "on": "textarea" },
            { "grows": 60_000 },
            { "shot": "borrower-mei-streams", "say": "Mei, in Film Club, pasted the club’s link. She asks the model something long; the answer streams." },
        ]),
    )
    .await;
    let tasks = decoding_n(c.port, 1, 60.0, "Mei's answer streaming").await;
    c.mei_task = tasks[0];
    eprintln!("B1: Mei's answer streams; llama-server decodes task {tasks:?}");
}

/// B2. Lin opens I'm using it on her model's line: before she chooses,
/// it says sharing will pause, and nothing is held yet; she picks For an
/// hour, her line says so, and her hold is an hour from then, kept beside
/// a declaration left byte for byte.
async fn holds(c: &mut Cast) {
    let before = kept_bytes(&c.lin, LEND).0;
    let effect = format!("Sharing will pause while you use {LEND}.");
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
            { "unfold": HOLD },
            { "wait": exact(&effect) },
            { "shot": "lin-effect", "say": "Tonight Lin wants the whole GPU. Before she picks anything, the page says what will happen: sharing will pause.", "at": HOLD },
        ]),
    )
    .await;
    assert!(text(&done).contains(&effect), "Lin's line says {effect:?}");
    assert_eq!(
        held(&c.lin, LEND),
        None,
        "nothing is held before Lin chooses"
    );
    eprintln!("B2: before choosing, Lin's line says {effect:?}, and nothing is held");

    c.pressed = log_len(&c.lin);
    let t0 = now().floor() as i64;
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "click": "For an hour", "at": HOLD, "until": "You’re using it\\. Sharing is paused until " },
            { "shot": "lin-held", "say": "She picks For an hour. Her line says sharing is paused, and until when.", "at": ROW },
        ]),
    )
    .await;
    let t1 = now().ceil() as i64;
    let mine = held(&c.lin, LEND).expect("Lin's hold is kept");
    let Back::At(at) = mine.back else {
        panic!("For an hour keeps an end at a time: {mine:?}")
    };
    assert!(
        (t0 + 3600..=t1 + 3600).contains(&at),
        "For an hour ends an hour on: {at}, pressed between {t0} and {t1}"
    );
    assert!(
        (t0..=t1).contains(&mine.from),
        "the hold began as Lin pressed: {mine:?}"
    );
    assert_eq!(
        kept_bytes(&c.lin, LEND).0,
        before,
        "the declaration is untouched"
    );
    c.from = mine.from;
    eprintln!(
        "B2: Lin holds {LEND} from {} until {at}; its declaration untouched",
        mine.from
    );
}

/// B3. Ana, new to the link, pastes it and opens the model: her tab is
/// refused `using`, in words naming Lin, saying when it's back and that
/// her link still works; her computer does not mark the link stopped.
async fn ana_waits(c: &mut Cast) {
    let kept = format!("{LEND}, lent to “{FILM}” by “{LIBRARY}”. Open it below.");
    let done = steps(
        &mut c.browsers,
        "ana",
        json!([
            { "goto": format!("{}?view=join", c.ana.home_page()) },
            { "see": "input[name=link]" },
            { "fill": "input[name=link]", "value": c.link },
            { "wait": exact(&kept) },
            { "tab": format!("Open {LEND}"), "until": waits_words(LEND), "within": 60_000 },
            { "shot": "borrower-ana-waits", "say": "Ana, also in Film Club, opens the same kind of link. Lin is using it, it says when it’s back, and that her link still works." },
        ]),
    )
    .await;
    let (status, refused) = landed(&done, 4);
    assert_eq!(
        (status, refused.as_str()),
        (503, "using"),
        "Ana's tab is refused as held: {:#}",
        done[4]
    );
    let said = text(&done);
    assert!(
        said.contains("Lin is using model now. It’s back in about "),
        "{said}"
    );
    assert!(said.contains("Your link still works."), "{said}");
    assert!(
        !stopped(&c.ana, &c.link),
        "Ana's computer marks the link stopped"
    );
    assert!(held(&c.lin, LEND).is_some(), "Lin still holds it");
    eprintln!("B3: Ana's tab: 503 using, {said:?}; her link not marked stopped");
}

/// B4. Mei's answer, open as Lin pressed, is cut by Lin's door once the
/// grace from the hold's start has passed, never before: the door's own
/// trace of the cut, its instant, and the link still listed. The wait for
/// it is a hang guard.
async fn cut(c: &mut Cast) {
    let end = (c.from + grace()) as f64 + 120.0;
    let line = loop {
        let log = log_between(&c.lin, c.pressed, None);
        if let Some(line) = cuts(&log, LEND).first() {
            break line.to_string();
        }
        if now() > end {
            late(format!(
                "no use of {LEND} cut by Lin's hold 120 s past its grace; Lin's log is {}",
                c.lin.log().display()
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    let at = traced_at(&line);
    c.cut_at = at;
    snapshot(c, "at the cut").await;
    let due = (c.from + grace()) as f64;
    assert!(
        at >= due,
        "Mei's answer cut at {at}, before its grace ended at {due}: {line}"
    );
    let log = log_between(&c.lin, c.pressed, None);
    let still = "facts=Some((false, false, true))";
    let by_hold = log.lines().any(|l| {
        l.contains("a use no longer let in") && l.contains("lend=model ") && l.contains(still)
    });
    assert!(
        by_hold,
        "the use cut is Film Club's, its key still listed: {log}"
    );
    assert!(
        !stopped(&c.mei, &c.link),
        "Mei's computer marks the link stopped"
    );
    steps(
        &mut c.browsers,
        "mei",
        json!([{ "shot": "borrower-mei-cut", "say": "Mei’s answer had thirty seconds to finish, then it stopped. Her link still works." }]),
    )
    .await;
    eprintln!(
        "B4: Mei's answer cut {:.1} s after the hold began (grace {} s): {line}",
        at - c.from as f64,
        grace()
    );
}

/// B5. The model's slot is freed: llama-server's own log says it
/// cancelled Mei's task, the client gone, and its `/slots` decodes nothing.
/// A task that ran to its context's end would also leave /slots idle, so
/// the cancel is the claim. The waits are hang guards.
async fn freed(c: &mut Cast) {
    for off in [1.0, 3.0, 10.0] {
        let wait = c.cut_at + off - now();
        if wait > 0.0 {
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
        }
        snapshot(c, &format!("cut+{off}")).await;
    }
    let posts = std::fs::read_to_string(c.lin.log()).unwrap_or_default();
    let posts = posts
        .lines()
        .filter(|l| l.contains("method=POST path=\"/v1/chat/completions\""));
    let posts: Vec<String> = posts
        .map(|l| format!("{:.3} {}", traced_at(l), &l[..l.len().min(160)]))
        .collect();
    eprintln!("B5: chat POSTs Lin's door carried: {posts:#?}");
    eprintln!(
        "B5: llama-server started {:.3}; task {}: {:#?}",
        c.llama_t0,
        c.mei_task,
        llama_lines(c, c.mei_task)
    );
    cancelled(c, c.mei_task, 60.0, "Mei's answer cut").await;
    decoding_n(c.port, 0, 60.0, "Mei's answer cut").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let again = decoding(c.port).await;
    assert!(
        again.is_empty(),
        "llama-server decodes again with nobody let in: {again:?}"
    );
    eprintln!(
        "B5: llama-server cancelled task {}; /slots: no task decoding after the cut",
        c.mei_task
    );
}

/// B6. Lin uses the model while she holds it: her own page of it through
/// svrngs streams an answer, and llama-server on localhost answers her.
async fn lin_uses(c: &mut Cast) {
    let own = c.lin.lent_by(&c.house, "Lin", LEND).await;
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": own },
            { "see": "textarea", "within": 90_000 },
            { "fill": "textarea", "value": PROMPT },
            { "press": "Enter", "on": "textarea" },
            { "grows": 60_000 },
            { "shot": "lin-uses", "say": "The model is Lin’s now: her own page of it answers her while sharing is paused." },
        ]),
    )
    .await;
    assert_eq!(
        landed(&done, 0).0,
        200,
        "Lin's own page of it opens: {:#}",
        done[0]
    );
    let lins = decoding_n(c.port, 1, 60.0, "Lin's own answer").await[0];
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let asked = json!({ "prompt": "Hello", "n_predict": 8 });
    let got = http
        .post(format!("http://127.0.0.1:{}/completion", c.port))
        .json(&asked)
        .send()
        .await;
    let got = got.expect("llama-server answers on localhost");
    let status = got.status();
    let body: Value = serde_json::from_slice(&got.bytes().await.unwrap()).unwrap_or(Value::Null);
    assert!(
        status.is_success(),
        "llama-server on localhost: {status} {body}"
    );
    assert!(
        body["content"].as_str().is_some_and(|s| !s.is_empty()),
        "an answer: {body}"
    );
    assert!(held(&c.lin, LEND).is_some(), "Lin still holds it");
    // She stops her answer with her page's own Stop (llama.cpp 11b068d06
    // chat.service.ts `cancelServerStream`: its fetch aborted), and leaves;
    // with no X-Conversation-Id reaching llama-server (door.rs `lend_for`),
    // the abort ends it, and the borrowers' come back to two free slots.
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "click": "Stop" },
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
        ]),
    )
    .await;
    cancelled(c, lins, 60.0, "Lin pressed her own page's Stop").await;
    decoding_n(c.port, 0, 60.0, "Lin's page left").await;
    eprintln!(
        "B6: Lin's own page of it answered while held, and llama-server on localhost: {status}"
    );
}

/// B7. Lin changes the end to a time she picks: the hold ends then, and
/// began when it began, so the grace never starts again.
async fn change_end(c: &mut Cast) {
    let then = chrono::Local::now() + chrono::Duration::hours(2);
    let typed = then.format("%H:%M").to_string();
    // The minute typed, as the page turns it into an instant (lent-row.js `nextAt`).
    let at = then.timestamp() - then.timestamp().rem_euclid(60);
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "unfold": CHANGE },
            { "fill": format!("{CHANGE} input[name=until]"), "value": typed },
            { "pick": "^Until (tomorrow at )?\\d", "at": CHANGE, "until": "You’re using it\\. Sharing is paused until " },
            { "shot": "lin-change", "say": "Lin changes the end time. Sharing stays paused, until the time she picked.", "at": ROW },
        ]),
    )
    .await;
    let mine = held(&c.lin, LEND).expect("Lin still holds it");
    assert_eq!(
        mine.back,
        Back::At(at),
        "the end is the time Lin typed, {typed}: {mine:?}"
    );
    assert_eq!(
        mine.from, c.from,
        "changing the end keeps when the hold began: {mine:?}"
    );
    eprintln!(
        "B7: Lin's end is {typed} ({at}); the hold still began at {}",
        c.from
    );
}

/// B8. From a terminal Lin makes it a minute, the shortest end the product
/// takes; when the minute is up it is shared again with nobody pressing
/// anything: Ana's same tab, refused while it is held and let in after,
/// and Mei's, each answer again on the links they pasted once.
async fn expires(c: &mut Cast) {
    let t0 = now().floor() as i64;
    let said = c
        .scene
        .command(&c.lin, &["mine", LEND, "--for", "1m"], "")
        .await;
    let t1 = now().ceil() as i64;
    assert!(
        said.contains("Sharing is paused while you use model, for 1 minute"),
        "{said}"
    );
    let mine = held(&c.lin, LEND).expect("Lin still holds it");
    let Back::At(back) = mine.back else {
        panic!("--for keeps an end at a time: {mine:?}")
    };
    assert!(
        (t0 + 60..=t1 + 60).contains(&back),
        "--for 1m ends a minute on: {back}, run between {t0} and {t1}"
    );
    assert_eq!(
        mine.from, c.from,
        "a new end keeps when the hold began: {mine:?}"
    );
    eprintln!("B8: `svrngs mine {LEND} --for 1m` said {said:?}; it ends at {back}");

    let end = back as f64 + 120.0;
    let mut refused = 0;
    loop {
        let asked = now();
        let done = steps(&mut c.browsers, "ana", json!([{ "again": true }])).await;
        let answered = now();
        let (status, kind) = landed(&done, 0);
        if kind == "using" {
            assert!(
                asked < back as f64,
                "Ana is refused at {asked}, after the hold ended at {back}"
            );
            refused += 1;
        } else {
            assert_eq!(
                status, 200,
                "Ana's tab, once it is shared again: {:#}",
                done[0]
            );
            assert!(
                answered >= back as f64,
                "Ana is let in at {answered}, before the hold ends at {back}"
            );
            break;
        }
        if now() > end {
            late(format!(
                "Ana is still refused 120 s past the hold's end at {back}"
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let path = lend::mine_path(&data(&c.lin), &named(LEND));
    assert!(
        path.exists(),
        "the hold's file is still there: nobody pressed I’m done"
    );
    assert_eq!(held(&c.lin, LEND), None, "Lin's hold reads as over");
    eprintln!("B8: Ana refused {refused} times while held, then let in once its end passed, its file untouched");

    let typed = json!([
        { "see": "textarea", "within": 90_000 },
        { "fill": "textarea", "value": PROMPT },
        { "press": "Enter", "on": "textarea" },
        { "grows": 60_000 },
    ]);
    let mut ana = typed.as_array().cloned().unwrap();
    ana.push(json!({ "shot": "borrower-ana-answers", "say": "When Lin’s time is up, it is shared again by itself. Ana’s same link answers; nobody sent a new one." }));
    steps(&mut c.browsers, "ana", Value::Array(ana)).await;
    let mut mei = vec![json!({ "again": true })];
    mei.extend(typed.as_array().cloned().unwrap());
    mei.push(json!({ "shot": "borrower-mei-answers", "say": "Mei’s link answers again too, the one she pasted once." }));
    let done = steps(&mut c.browsers, "mei", Value::Array(mei)).await;
    assert_eq!(
        landed(&done, 0).0,
        200,
        "Mei's tab, shared again: {:#}",
        done[0]
    );
    for (who, person) in [("Ana", &c.ana), ("Mei", &c.mei)] {
        assert!(
            !stopped(person, &c.link),
            "{who}'s computer marks the link stopped"
        );
    }
    let both = decoding_n(c.port, 2, 60.0, "Ana's and Mei's answers").await;
    // Ana's answer left, so Mei's alone streams into the next bar.
    steps(
        &mut c.browsers,
        "ana",
        json!([{ "goto": c.ana.home_page() }]),
    )
    .await;
    let left = decoding_n(c.port, 1, 60.0, "Ana's page left").await;
    let anas = both
        .iter()
        .copied()
        .find(|t| !left.contains(t))
        .expect("Ana's task");
    cancelled(c, anas, 60.0, "Ana's page left").await;
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
            { "shown": format!("{HOLD} > summary") },
            { "shot": "lin-shared-again", "say": "On Lin’s page the model is shared again, its line as before. She chose nothing about who can use it again.", "at": ROW },
        ]),
    )
    .await;
    eprintln!("B8: Ana's and Mei's same links answer; llama-server decodes both");
}

/// B9. With a limit of 2, I'm using it keeps Lin one place: its line says
/// so before she presses; pressing cuts nobody, Mei's answer on the link
/// and Sam's in House decoding on past the grace; and Bo, past the one
/// place left, is refused in words naming Lin's place. A path guessed in
/// Lin's home is never counted (door/limit.rs), so where Sam's or Bo's was,
/// the refusal could not be judged here.
async fn one_place(c: &mut Cast) {
    // More settings' own field: Film Club's link has one of its own above it.
    let more = format!("{FOLD} details:has(> summary:text-is(\"More settings\"))");
    let number = format!("{more} input[type=number]");
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "unfold": FOLD },
            { "unfold": more },
            { "fill": number, "value": "2" },
            { "click": "Let in this many", "at": FOLD },
        ]),
    )
    .await;
    let end = now() + 30.0;
    while limit(&c.lin, LEND).map(|l| l.get()) != Some(2) {
        if now() > end {
            let said = steps(
                &mut c.browsers,
                "lin",
                json!([{ "wait": ".", "within": 1_000 }]),
            )
            .await;
            late(format!(
                "Lin's limit of 2 is not kept 30 s after Let in this many; her page: {said:?}"
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let effect = "You’ll keep one place. Your group can still use it.";
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "unfold": HOLD },
            { "wait": exact(effect) },
            { "shot": "lin-one-place", "say": "With a limit of 2, the same button keeps Lin one place, and says so first: the house can still use it.", "at": HOLD },
        ]),
    )
    .await;
    eprintln!("B9: with a limit of 2, Lin's line says {effect:?}");

    let at_sam = c.sam.lent_by(&c.house, "Lin", LEND).await;
    let done = steps(
        &mut c.browsers,
        "sam",
        json!([
            { "goto": at_sam },
            { "see": "textarea", "within": 90_000 },
            { "fill": "textarea", "value": PROMPT },
            { "press": "Enter", "on": "textarea" },
            { "grows": 60_000 },
        ]),
    )
    .await;
    assert_eq!(
        landed(&done, 0).0,
        200,
        "Sam's page of it opens: {:#}",
        done[0]
    );
    let tasks = decoding_n(c.port, 2, 60.0, "Mei's and Sam's answers").await;
    c.tasks = tasks.clone();

    c.kept = log_len(&c.lin);
    let t0 = now().floor() as i64;
    steps(
        &mut c.browsers,
        "lin",
        json!([{ "click": "For an hour", "at": HOLD, "until": "You’re using one of its 2 places until " }]),
    )
    .await;
    let t1 = now().ceil() as i64;
    let mine = held(&c.lin, LEND).expect("Lin keeps her place");
    assert!(
        (t0..=t1).contains(&mine.from),
        "a hold after one that ended begins anew: {mine:?}"
    );
    assert!(
        matches!(Held::of(limit(&c.lin, LEND)), Held::OnePlace(n) if n.get() == 1),
        "a limit of 2 held is one place, one left"
    );
    // Past the grace by Lin's clock: a lock would have cut both by now.
    let due = (mine.from + grace()) as f64 + 2.0;
    while now() < due {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let at_bo = c.bo.lent_by(&c.house, "Lin", LEND).await;
    let done = steps(&mut c.browsers, "bo", json!([{ "goto": at_bo }])).await;
    let (status, kind) = landed(&done, 0);
    let bo = text(&done);

    let log = log_between(&c.lin, c.kept, None);
    let cut = cuts(&log, LEND);
    assert!(cut.is_empty(), "keeping one place cut someone: {cut:?}");
    let now_tasks = decoding(c.port).await;
    for task in &tasks {
        assert!(
            now_tasks.contains(task),
            "task {task} stopped decoding, of {tasks:?}: now {now_tasks:?}"
        );
    }
    eprintln!("B9: past the grace, nobody cut; llama-server still decodes {now_tasks:?}");

    if (status, kind.as_str()) == (503, "full") {
        let words = "model is lent to 2 people at once. Lin is using one place";
        assert!(
            bo.to_lowercase().contains(&words.to_lowercase()),
            "Bo's words: {bo}"
        );
        eprintln!("B9: Bo, past the one place left, is told: {bo:?}");
        return;
    }
    let home = "guessed in this computer's home";
    let guessed: Vec<&str> = log
        .lines()
        .filter(|l| {
            l.contains(home) && (l.contains("person=\"Sam\"") || l.contains("person=\"Bo\""))
        })
        .collect();
    if !guessed.is_empty() {
        let why = format!("Bo was let in ({status} {kind}), but Lin's door guessed Sam's or Bo's path in her home, which is never counted, so the scene could not set two counted at once: {guessed:?}");
        std::panic::panic_any(Unjudged(why));
    }
    panic!("Bo, past the one place left, is let in: {status} {kind}: {bo}");
}

/// B10. Held as one place, Let everyone in would pause sharing: the page
/// asks first, Pause sharing or Cancel, with nothing written; Cancel
/// leaves it as it was. Then Pause sharing applies it: the lock cuts what
/// was open, and only from then on.
async fn asks_first(c: &mut Cast) {
    let before = kept_bytes(&c.lin, LEND);
    let ask = "This pauses sharing while you use it.";
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "unfold": FOLD },
            { "unfold": format!("{FOLD} details:has(> summary:text-is(\"More settings\"))") },
            { "click": "Let everyone in", "at": FOLD, "until": exact(ask) },
            { "shown": format!("{FOLD} button:text-is(\"Pause sharing\")") },
            { "shown": format!("{FOLD} button:text-is(\"Cancel\")") },
            { "shot": "lin-asks", "say": "Letting everyone in would pause sharing while Lin keeps her place, so the page asks first.", "at": format!("{FOLD} button:text-is(\"Pause sharing\")") },
        ]),
    )
    .await;
    assert!(
        kept_bytes(&c.lin, LEND) == before,
        "nothing is written before Lin answers"
    );
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([{ "click": "Cancel", "at": FOLD }, { "gone": exact(ask) }]),
    )
    .await;
    assert!(
        kept_bytes(&c.lin, LEND) == before,
        "Cancel leaves the declaration and the hold as they were"
    );
    assert!(
        text(&done).contains("You’re using one of its 2 places until "),
        "{}",
        text(&done)
    );
    eprintln!("B10: Let everyone in asked {ask:?}; Cancel left it byte for byte");

    let paused = log_len(&c.lin);
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "click": "Let everyone in", "at": FOLD, "until": exact(ask) },
            { "click": "Pause sharing", "at": FOLD, "until": "You’re using it\\. Sharing is paused until " },
        ]),
    )
    .await;
    assert_eq!(limit(&c.lin, LEND), None, "Pause sharing lets everyone in");
    let between = log_between(&c.lin, c.kept, Some(paused));
    assert!(
        cuts(&between, LEND).is_empty(),
        "a use cut while Lin kept one place"
    );
    let end = now() + 60.0;
    loop {
        let after = log_between(&c.lin, paused, None);
        if cuts(&after, LEND).len() >= 2 {
            break;
        }
        if now() > end {
            late(format!(
                "Mei's and Sam's answers not both cut 60 s after Pause sharing: {:?}",
                cuts(&after, LEND)
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    for task in &c.tasks {
        cancelled(c, *task, 60.0, "the lock cutting Mei's and Sam's answers").await;
    }
    decoding_n(c.port, 0, 60.0, "the lock cutting Mei's and Sam's answers").await;
    steps(
        &mut c.browsers,
        "lin",
        json!([{ "click": "I’m done", "at": ROW }, { "shown": format!("{HOLD} > summary") }]),
    )
    .await;
    assert_eq!(held(&c.lin, LEND), None, "I’m done ends it");
    let path = lend::mine_path(&data(&c.lin), &named(LEND));
    assert!(!path.exists(), "I’m done removes the hold");
    eprintln!(
        "B10: Pause sharing made it a lock: both answers cut after it, none before; I’m done"
    );
}

/// B11. Film night: Sam watches Lin's Jellyfin in House, and Bo, in House
/// too, has signed in to it and played before; Lin holds it until she's
/// done, seeing first that sharing will pause. Sam's player is refused its
/// next request, and nothing of the film reaches him while it is held; Bo,
/// opening Jellyfin at his address of it, reads that Lin is using it until
/// she's done; after I'm done his same page plays, still signed in. A
/// borrow link still working after a hold is B8's, with the model:
/// Jellyfin has no `sends:` rows, so a link holder cannot sign in to it.
async fn film_night(c: &mut Cast) {
    let jf = match Jellyfin::up(c.scene.scratch("jellyfin")).await {
        Ok(jf) => jf,
        Err(why) => {
            c.never = Some(why);
            return;
        }
    };
    let secrets = jf.scratch.join("r/secrets");
    let secrets_env = [("SECRETS", secrets.to_string_lossy().to_string())];
    let port = jf.port.to_string();
    let jellyfin = ["share", &port, "--kind", "jellyfin", "--group", HOUSE];
    let shared = c.scene.command(&c.lin, &jellyfin, "\n").await;
    assert!(shared.contains("You lend jellyfin"), "{shared}");
    let how = shared
        .lines()
        .find(|l| l.contains("asks each person to sign in once"))
        .unwrap_or_else(|| panic!("share tells Lin nothing of accounts: {shared}"));
    // check.sh's own account for Jellyfin's owner is `sam`; Sam watches as `samuel`.
    let at = jf.at();
    let accounts = [how, at.as_str(), "sam", "samuel", "bo"];
    let made = node("lender.mjs", &accounts, &secrets_env).await;
    assert!(
        made.get("stopped").is_none(),
        "Lin makes the accounts: {made:#}"
    );
    let (two, server) = (jf.env("TWO"), jf.env("SERVER"));
    let password = |who: &str| jf.read(&format!("secrets/{who}_pw")).trim().to_string();
    let film = |who: &str, account: &str| json!({ "do": "film", "who": who, "account": account, "password": password(account), "film": two, "server": server });

    // Bo's place in Jellyfin: signed in as himself, the film played, left.
    let at_bo = c.bo.lent_by(&c.house, "Lin", "jellyfin").await;
    steps(&mut c.browsers, "bo", json!([{ "goto": at_bo }])).await;
    let played = c.browsers.tell(film("bo", "bo")).await;
    assert!(
        played.get("failed").is_none() && played["streamed"]["ms"].is_number(),
        "Bo plays the film first: {played:#}"
    );
    steps(&mut c.browsers, "bo", json!([{ "goto": c.bo.home_page() }])).await;

    let at_sam = c.sam.lent_by(&c.house, "Lin", "jellyfin").await;
    steps(&mut c.browsers, "sam", json!([{ "goto": at_sam }])).await;
    let watching = c.browsers.tell(film("sam", "samuel")).await;
    assert!(
        watching.get("failed").is_none() && watching["streamed"]["ms"].is_number(),
        "Sam watches the film: {watching:#}"
    );
    eprintln!("B11: Sam's film streams: {:#}", watching["streamed"]);

    let jrow = "#lent li:has(> details[aria-label=\"jellyfin\"])";
    let jhold = format!("{jrow} > details:has(> summary:text-is(\"I’m using it\"))");
    let effect = "Sharing will pause while you use jellyfin.";
    steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
            { "unfold": jhold },
            { "wait": exact(effect) },
            { "shot": "lin-film-night", "say": "Film night: Lin wants her Jellyfin for herself. Sharing will pause, the page says first.", "at": jhold },
            { "click": "Until I’m done", "at": jhold, "until": exact("You’re using it. Sharing is paused until you’re done.") },
        ]),
    )
    .await;
    let held_at = now();
    let mine = held(&c.lin, "jellyfin").expect("Lin holds Jellyfin");
    assert_eq!(mine.back, Back::Done, "Until I’m done: {mine:?}");

    let end = (mine.from + grace()) as f64 + 180.0;
    let (sent_after, due) = (held_at * 1000.0, (mine.from + grace()) as f64 * 1000.0);
    let stop = loop {
        let net = film_net(&mut c.browsers, "sam", &two).await;
        let stopped_at = net.iter().find(|e| {
            let sent = e["sent"].as_f64().unwrap_or(0.0);
            let refused = e["status"] == 503 && e["refused"] == "using" && sent > sent_after;
            let cut = e.get("failed").is_some() && e["at"].as_f64().unwrap_or(0.0) >= due;
            refused || cut
        });
        if let Some(e) = stopped_at {
            break e.clone();
        }
        if now() > end {
            late(format!(
                "Sam's player neither refused a request nor cut 180 s past the grace: {:?}",
                net.last()
            ))
            .await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    eprintln!("B11: Sam's player stopped at its next request: {stop}");

    let waits = "Lin is using jellyfin until they’re done. Try again later.";
    let done = steps(
        &mut c.browsers,
        "bo",
        json!([
            { "goto": at_bo },
            { "wait": exact(waits), "within": 60_000 },
        ]),
    )
    .await;
    assert_eq!(
        landed(&done, 0),
        (503, "using".to_string()),
        "Bo's Jellyfin while Lin holds it: {:#}",
        done[0]
    );
    eprintln!("B11: Bo opening Jellyfin reads {waits:?}");

    let done_at = now();
    steps(
        &mut c.browsers,
        "lin",
        json!([{ "click": "I’m done", "at": jrow }, { "shown": format!("{jhold} > summary") }]),
    )
    .await;
    assert_eq!(held(&c.lin, "jellyfin"), None, "I’m done ends it");
    let net = film_net(&mut c.browsers, "sam", &two).await;
    let reached: Vec<&Value> = net
        .iter()
        .filter(|e| {
            let sent = e["sent"].as_f64().unwrap_or(0.0);
            let ok = e["status"]
                .as_i64()
                .is_some_and(|s| (200..300).contains(&s));
            ok && sent > sent_after && e["at"].as_f64().unwrap_or(f64::MAX) < done_at * 1000.0
        })
        .collect();
    assert!(
        reached.is_empty(),
        "the film reached Sam while Lin held it: {reached:?}"
    );

    let done = steps(&mut c.browsers, "bo", json!([{ "again": true }])).await;
    assert_eq!(
        landed(&done, 0).0,
        200,
        "Bo's same page, after I’m done: {:#}",
        done[0]
    );
    let playing = c.browsers.tell(film("bo", "bo")).await;
    assert!(
        playing.get("failed").is_none() && playing["streamed"]["ms"].is_number(),
        "Bo's same page plays after I’m done: {playing:#}"
    );
    assert_eq!(
        playing["asked"], false,
        "Bo is still signed in: {playing:#}"
    );
    eprintln!(
        "B11: after I’m done, Bo's same page plays, still signed in: {:#}",
        playing["streamed"]
    );
    c.jellyfin = Some(jf);
}

scene!(
    /// Planted, watched failing: each plant the hold's commit names, one
    /// source line apiece, and the bar it fails.
    hold
);
async fn hold(engine: Engine) {
    let bars = [
        "B1 · Lin lends the model to House and to Film Club by a link; Mei streams",
        "B2 · I’m using it says sharing will pause, then holds for an hour",
        "B3 · Ana, fresh on the link, is told who, when, and that her link works",
        "B4 · Mei's open answer is cut once its grace has passed, never before",
        "B5 · llama-server's own slot is freed",
        "B6 · Lin uses the model while she holds it, through svrngs and on localhost",
        "B7 · Changing the end keeps when the hold began",
        "B8 · The hold ends by itself, and the same links answer",
        "B9 · With a limit of 2, Lin keeps one place: nobody cut, Bo told",
        "B10 · Letting everyone in while she keeps a place asks first",
        "B11 · Film night: Sam's player stops, Bo waits, his same page plays",
    ];
    // Which bars each needs passed: the model's in order, film night only
    // its people (B1).
    let needs: [&[usize]; 11] = [
        &[],
        &[0],
        &[0, 1],
        &[0, 1, 2],
        &[0, 1, 2, 3],
        &[0, 1, 2, 3, 4],
        &[0, 1, 2, 3, 4, 5],
        &[0, 1, 2, 3, 4, 5, 6],
        &[0, 1, 2, 3, 4, 5, 6, 7],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8],
        &[0],
    ];
    let scene = Scene::new("hold", engine).await;
    let llama_t0 = now();
    let up = match crate::model::here() {
        Ok(model) => llama(&model, scene.scratch("llama-server.log")).await,
        Err(missing) => Err(missing),
    };
    let (_model, port) = match up {
        Ok(up) => up,
        Err(why) => {
            for bar in bars {
                eprintln!("{bar}: never-ran: {why}");
            }
            return scene.never_ran(&why);
        }
    };
    let people = ["lin", "sam", "bo", "mei", "ana"].map(|who| (who, Engine::Chromium));
    let llama_log = scene.scratch("llama-server.log");
    let browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let (mei, film) = scene.founds("Mei", FILM).await;
    let invite = lin.invites(&house).await;
    let sam = scene.joins("Sam", &invite, HOUSE).await;
    let bo = scene.joins("Bo", &invite, HOUSE).await;
    let ana = scene.joins("Ana", &mei.invites(&film).await, FILM).await;
    let mut c = Cast {
        scene,
        browsers,
        lin,
        sam,
        bo,
        mei,
        ana,
        house,
        port,
        link: String::new(),
        from: 0,
        pressed: 0,
        kept: 0,
        never: None,
        mei_task: -1,
        tasks: Vec::new(),
        llama_t0,
        cut_at: 0.0,
        jellyfin: None,
        llama_log,
    };

    let mut verdicts: Vec<Verdict> = Vec::new();
    for (n, bar) in bars.iter().enumerate() {
        eprintln!("— {bar}");
        let before = needs[n]
            .iter()
            .find(|&&b| !matches!(verdicts[b], Verdict::Passed));
        if let Some(&before) = before {
            let why = format!("{} did not pass", bars[before]);
            verdicts.push(Verdict::CouldNotJudge(why));
            continue;
        }
        let run: Pin<Box<dyn Future<Output = ()> + Send + '_>> = match n {
            0 => Box::pin(lends(&mut c)),
            1 => Box::pin(holds(&mut c)),
            2 => Box::pin(ana_waits(&mut c)),
            3 => Box::pin(cut(&mut c)),
            4 => Box::pin(freed(&mut c)),
            5 => Box::pin(lin_uses(&mut c)),
            6 => Box::pin(change_end(&mut c)),
            7 => Box::pin(expires(&mut c)),
            8 => Box::pin(one_place(&mut c)),
            9 => Box::pin(asks_first(&mut c)),
            _ => Box::pin(film_night(&mut c)),
        };
        let verdict = Caught(run).await;
        verdicts.push(match (verdict, c.never.take()) {
            (Verdict::Passed, Some(why)) => Verdict::NeverRan(why),
            (verdict, _) => verdict,
        });
    }
    for (bar, verdict) in bars.iter().zip(&verdicts) {
        eprintln!("{bar}: {verdict}");
    }
    let failed = verdicts.iter().any(|v| matches!(v, Verdict::Failed(_)));
    assert!(
        !failed,
        "a bar failed; each person's svrngs.log is under target/scenes/hold-chromium/"
    );
    if let Some(Verdict::CouldNotJudge(why)) = verdicts
        .iter()
        .find(|v| matches!(v, Verdict::CouldNotJudge(_)))
    {
        std::panic::panic_any(Unjudged(why.clone()));
    }
    if let Some(Verdict::NeverRan(why)) =
        verdicts.iter().find(|v| matches!(v, Verdict::NeverRan(_)))
    {
        return c.scene.never_ran(why);
    }
    eprintln!("HOLD_SCENE=passed");
}
