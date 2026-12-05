//! **A library lends its model to two groups it is not in** (demo/
//! lending-club.md, "The borrower's side"): the acceptance scene of the
//! borrow branch, by the home pages in a real browser. Lin's computer is
//! Elm Street Library's. She lends llama-server from her home page, then
//! lends it to Film Club and to Waller Block, a link each. Mei, in Film
//! Club, and Eli, in Waller Block, each paste their group's link into the
//! box on their own home page, open the model and type. While both answers
//! stream, Lin stops Film Club: Mei's answer ends inside 2 s and Eli's goes
//! on. Kim, a stranger, pastes a link that names the library and its lend
//! but carries no secret it made, and gets nothing. Mei's computer, asked
//! again after the stop, and Film Club's link pasted again, say who
//! stopped it. Eli opens a page the model does not have, and Lin's row
//! says how much the clubs used it: requests, the one that failed, and MB
//! each way (svrngs-node door/usage.rs).
//!
//! The invariant it relies on: **the link is the key**
//! (`svrngs_node::borrow`): the library lists the key a link's secret
//! derives on one lend, a member's computer signs its passes with it, and
//! the library's door judges each pass, and each open answer every sweep,
//! by that key's entry still listed.
//!
//! Each bar has one verdict: passed; failed, with the assertion that
//! failed (a wait that ran out past the hang guard among them);
//! could-not-judge, a bar after one that did not pass; never-ran,
//! the model or llama-server not where `crate::model::here` finds them,
//! said with what is missing and how to get it. The scene prints
//! `BORROW_SCENE=passed` only when every bar passed.
//!
//! The model is Qwen2.5-0.5B-Instruct Q4_K_M under llama-server, each
//! where `crate::model::here` finds it, as door borrow::chat runs it: the
//! gate image has both (scripts/gate/Containerfile). It runs two slots, so both
//! groups' answers stream at once, and ignores the end of its answer, so
//! an answer stops only when it is cut: the fixture's, not a product's.

use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::Engine;
use crate::people::{Browsers, Person, Scene};

const DRIVER: &str = "crates/svrngs/tests/scenes/borrow.mjs";
/// The lend's name, as Lin types it.
const LEND: &str = "model";
const STAFF: &str = "Library staff";
const LIBRARY: &str = "Elm Street Library";
const FILM: &str = "Film Club";
const WALLER: &str = "Waller Block";
/// The most an open answer may run on once its group's link is stopped
/// (LENDING_CLUB_BORROW.md B5: within about a second).
const TWO: Duration = Duration::from_secs(2);
/// How many times a streaming answer's page changes, read every 100 ms
/// (borrow.mjs `cut`), to say it streams: before Stop, each answer; after
/// it, Eli's past Mei's last, so hers ended while his went on.
const CHANGES: usize = 10;
/// How many of a page's last reads before Stop are looked at for a change,
/// to say its answer still streams as Lin presses (100 ms apart).
const STILL: usize = 5;
const PROMPT: &str = "Describe a day at a small neighborhood library, from opening to closing.";

/// The one error llama-server's own chat page raises, and the scene lets
/// pass: the page starts its Workbox service worker (`sw.js`), which svrngs
/// runs as a worker of the page's (svrngs-node home/session.js
/// `registered`), whose global names no `FetchEvent`. The page and its
/// chat go on (L2 reads the answer streaming after it).
const WORKBOX: &str = "ReferenceError: FetchEvent is not defined";

/// How a bar ended (AGENTS 6), for this scene's bars and the hold's
/// (hold.rs): never-ran, with what is missing, is the hold's film night's
/// alone, where Jellyfin is not installed.
pub(crate) enum Verdict {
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

/// A bar run to its end or its first panic: a panic failed, its words kept.
pub(crate) struct Caught<'a>(pub(crate) Pin<Box<dyn Future<Output = ()> + Send + 'a>>);

impl Future for Caught<'_> {
    type Output = Verdict;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Verdict> {
        let bar = &mut self.get_mut().0;
        match std::panic::catch_unwind(AssertUnwindSafe(|| bar.as_mut().poll(cx))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(())) => Poll::Ready(Verdict::Passed),
            Err(payload) => Poll::Ready(Verdict::Failed(
                (payload.downcast_ref::<String>().cloned())
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "a panic with no words".into()),
            )),
        }
    }
}

/// Everyone in the scene, and the links Lin made.
struct Cast {
    browsers: Browsers,
    lin: Person,
    mei: Person,
    eli: Person,
    kim: Person,
    /// Where llama-server answers on Lin's computer.
    port: u16,
    /// Film Club's link and Waller Block's.
    links: (String, String),
}

/// `steps` pressed on `who`'s page by the driver: each step's answer. A
/// step that failed, a wait past the hang guard among them, fails the bar.
async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    let last = done.last().cloned().unwrap_or(got.clone());
    assert!(
        got["failed"] != true
            && got["errors"]
                .as_array()
                .is_none_or(|e| e.iter().all(|e| e == WORKBOX)),
        "{who}'s steps did not go as demo/lending-club.md says: {last:#}; the page's errors {:#}",
        got["errors"]
    );
    done
}

/// `words` as a JavaScript regular expression matching them exactly.
pub(crate) fn exact(words: &str) -> String {
    let mut re = String::new();
    for c in words.chars() {
        if "\\^$.|?*+()[]{}/".contains(c) {
            re.push('\\');
        }
        re.push(c);
    }
    re
}

/// The page's words after the last of `done`.
pub(crate) fn text(done: &[Value]) -> String {
    let last = done.last().map(|d| d["text"].as_str().unwrap_or_default());
    last.unwrap_or_default().to_string()
}

/// The link the page says to send `group`, in `text`.
pub(crate) fn link_for(text: &str, group: &str) -> String {
    let said = format!("Send {group} this link: ");
    let at = text
        .find(&said)
        .unwrap_or_else(|| panic!("no link for {group}: {text}"));
    let link = text[at + said.len()..]
        .split_whitespace()
        .next()
        .unwrap_or_default();
    assert!(
        link.starts_with(svrngs_node::borrow::PREFIX),
        "{group}'s link: {link}"
    );
    link.to_string()
}

/// What a member's computer says of a link its library no longer takes
/// (borrow.rs `said_stopped`), in Film Club's names.
fn stopped() -> String {
    format!("The library this link names, “{LIBRARY}”, does not take it for “{FILM}”: it was stopped, or never lent. Ask them for a new link.")
}

/// L1. Lin lends llama-server from her home page, then to Film Club and
/// to Waller Block, a link each; the page says what they can and cannot
/// do before anything is lent to them.
async fn lends(c: &mut Cast) {
    let port = c.port;
    let at = format!("llama-server, at localhost:{port}");
    let found = format!("details:has(> summary:text-is(\"{at}\"))");
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
            { "click": "Lend an app", "until": format!("llama-server, at localhost:{port}"), "within": 60_000 },
            { "unfold": found },
            { "fill": format!("{found} input[name=name]"), "value": LEND },
            { "fill": format!("{found} input[name=kind]"), "value": "llama-server" },
            { "check": format!("{found} label:has-text(\"{STAFF}\") input") },
            { "click": format!("Lend it to {STAFF}"), "in": at, "until": "Yes, lend it" },
            { "click": "Yes, lend it", "in": at, "until": exact(&format!("Lent to {STAFF}.")) },
            { "unfold": format!("details[aria-label=\"{LEND}\"]"), },
            { "see": "input[name=group]" },
            { "shot": "lin-offer", "say": "Lin lends Elm Street Library's model from the home page. To lend it to a club the library is not in, Lin types the club's name. The page says first what the club can and cannot do.", "at": "input[name=group]" },
        ]),
    )
    .await;
    let before = text(&done);
    let offer = format!("Lend {LEND} like a library: anyone with the link can use it, on your terms. Say a book club you’re not in wants it: type Book club below, send them the link, and they use {LEND} as you lend it. They never see your files, your other programs, or who else borrows it. You can stop it any time.");
    assert!(
        before.contains(&offer),
        "before anything is lent, the row says {offer:?}: {before}"
    );
    eprintln!("L1: Lin's row, before lending to a group: {offer}");

    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "fill": "input[name=group]", "value": FILM },
            { "fill": "input[name=library]", "value": LIBRARY },
            { "click": "Lend to a group", "until": exact(&format!("Send {FILM} this link: svrngs://borrow/")) },
            { "shot": "lin-film-link", "say": "Film Club gets a link of its own. Lin sends it in the club's chat.", "at": "input[name=group]" },
        ]),
    )
    .await;
    let film = link_for(&text(&done), FILM);
    // The library's name stays typed for the row's next link.
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            { "fill": "input[name=group]", "value": WALLER },
            { "click": "Lend to a group", "until": exact(&format!("Send {WALLER} this link: svrngs://borrow/")) },
            { "shot": "lin-two-links", "say": "Waller Block gets another link, its own.", "at": "input[name=group]" },
        ]),
    )
    .await;
    let waller = link_for(&text(&done), WALLER);
    assert_ne!(film, waller, "each group has a link of its own");
    eprintln!(
        "L1: a link for {FILM} and one for {WALLER}, each {} characters",
        film.len()
    );
    c.links = (film, waller);
}

/// L2. Mei and Eli each paste their group's link into their home page's
/// box, nothing asked, open the model and type; Lin's row says each group
/// uses it from one computer, never whose; neither member's page names the
/// other group.
async fn pastes(c: &mut Cast) {
    let (film, waller) = c.links.clone();
    // The changelog's captions (borrow.mjs `shot`), the member's story.
    let mei = [
        "Mei, in Film Club, pastes the club's link into the box on the home page. Nothing is asked.",
        "Mei opens the model and types. The answer comes from the library's computer.",
    ];
    let eli = [
        "Eli, in Waller Block, pastes that club's own link.",
        "Eli opens the model and types too.",
    ];
    for (who, person, link, group, other, [pasted, typed]) in [
        ("mei", &c.mei, film, FILM, WALLER, mei),
        ("eli", &c.eli, waller, WALLER, FILM, eli),
    ] {
        let kept = format!("{LEND}, lent to “{group}” by “{LIBRARY}”. Open it below.");
        let done = steps(
            &mut c.browsers,
            who,
            json!([
                { "goto": format!("{}?view=join", person.home_page()) },
                { "see": "input[name=link]" },
                { "fill": "input[name=link]", "value": link },
                { "wait": exact(&kept) },
                { "shot": format!("member-{who}-kept"), "say": pasted, "at": "text=Lent to your group" },
            ]),
        )
        .await;
        let home = text(&done);
        assert!(
            !home.contains(other),
            "{who}'s home page names {other}: {home}"
        );
        assert!(
            !home.contains(&link),
            "{who}'s home page shows the link after it was kept: {home}"
        );
        eprintln!("L2: {who} pasted {group}'s link; the page says {kept:?}");
        steps(
            &mut c.browsers,
            who,
            json!([
                { "tab": format!("Open {LEND}") },
                { "see": "textarea", "within": 90_000 },
                { "fill": "textarea", "value": PROMPT },
                { "press": "Enter", "on": "textarea" },
                { "grows": 60_000 },
                { "shot": format!("member-{who}-chat"), "say": typed },
            ]),
        )
        .await;
        eprintln!("L2: {who} typed, and the model's answer streams");
    }
    let done = steps(
        &mut c.browsers,
        "lin",
        json!([
            // The row's lines are read as the page opens, and on a write.
            { "goto": format!("{}?view=computer", c.lin.home_page()) },
            { "unfold": format!("details[aria-label=\"{LEND}\"]") },
            { "wait": exact(&format!("{FILM}: used from 1 computer, in use now")), "within": 30_000 },
            { "wait": exact(&format!("{WALLER}: used from 1 computer, in use now")), "within": 30_000 },
            { "shot": "lin-in-use", "say": "Both clubs use the model now, each from 1 computer. The page names no one.", "at": format!("summary[aria-label=\"Stop lending to {WALLER}\"]") },
        ]),
    )
    .await;
    let row = text(&done);
    for name in ["Mei", "Eli", "Kim"] {
        assert!(!row.contains(name), "Lin's page names {name}: {row}");
    }
    eprintln!("L2: Lin's row says each group uses it from 1 computer, now, and names no one");
}

/// The page's words' length at each change in `lengths`, `[ms, length]`
/// read every 100 ms: (ms from `pressed`, length).
fn changes(lengths: &[Value], pressed: i64) -> Vec<(i64, i64)> {
    let at = |l: &Value| {
        (
            l[0].as_i64().unwrap_or(0) - pressed,
            l[1].as_i64().unwrap_or(0),
        )
    };
    let read: Vec<(i64, i64)> = lengths.iter().map(at).collect();
    read.windows(2)
        .filter(|w| w[1].1 != w[0].1)
        .map(|w| w[1])
        .collect()
}

/// The last ms of `changed` ([`changes`]) after `from`, if any.
fn last_after(changed: &[(i64, i64)], from: i64) -> Option<i64> {
    changed.iter().rev().map(|c| c.0).find(|&t| t > from)
}

/// L3. With both answers streaming, Lin stops Film Club from her home
/// page, asked once: Mei's answer ends while Eli's goes on, how soon a
/// reading against [`TWO`], and Lin's row says what stopped and who is
/// unaffected.
async fn stops(c: &mut Cast) {
    let stop = format!("details:has(> summary[aria-label=\"Stop lending to {FILM}\"])");
    let ask = json!([{ "unfold": stop }, { "shot": "lin-ask", "say": "Lin stops lending to Film Club, and is asked once.", "at": stop }]);
    steps(&mut c.browsers, "lin", ask).await;
    let from = crate::grapevine::mark(&c.lin);
    let cut = c
        .browsers
        .tell(json!({ "do": "cut", "who": "lin", "click": "Yes, stop lending", "in": format!("{FILM}:"), "watch": ["mei", "eli"], "ends": "mei", "changes": CHANGES }))
        .await;
    let pressed = cut["pressed"].as_i64().expect("the press's time");
    let told =
        format!("{FILM} can no longer use {LEND}. 1 answer was stopped. {WALLER} is unaffected.");
    steps(&mut c.browsers, "lin", json!([{ "wait": exact(&told) }])).await;
    eprintln!("L3: Lin's row says {told:?}");
    for (who, shot, say) in [
        (
            "lin",
            "lin-stopped",
            "Film Club's answer stopped. Waller Block is unaffected.",
        ),
        (
            "mei",
            "member-mei-stopped",
            "The library stops lending to Film Club. Mei's answer ends within a second.",
        ),
        ("eli", "member-eli-on", "Eli's answer goes on. The demo's tiny model is set never to finish, so it repeats itself."),
    ] {
        steps(&mut c.browsers, who, json!([{ "shot": shot, "say": say }])).await;
    }
    let seen = |who: &str| {
        let lengths = cut["seen"][who]["lengths"].as_array().cloned();
        changes(&lengths.unwrap_or_default(), pressed)
    };
    let (mei, eli) = (seen("mei"), seen("eli"));
    eprintln!("L3: Mei's page's words, (ms from the press, length) at each change: {mei:?}");
    eprintln!("L3: Eli's: {eli:?}");
    let before = |seen: &[(i64, i64)]| seen.iter().filter(|c| c.0 < 0).count();
    assert!(
        before(&mei) >= CHANGES && before(&eli) >= CHANGES,
        "both answers stream before Stop, {CHANGES} changes each"
    );
    // Still streaming as Lin pressed, so neither had ended by itself: each
    // page's words changed among its last reads before the press.
    for who in ["mei", "eli"] {
        let lengths = cut["seen"][who]["lengths"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let last: Vec<i64> = (lengths.iter())
            .filter(|l| l[0].as_i64().is_some_and(|t| t <= pressed))
            .map(|l| l[1].as_i64().unwrap_or(0))
            .collect();
        let last = &last[last.len().saturating_sub(STILL)..];
        assert!(
            last.windows(2).any(|w| w[0] != w[1]),
            "{who}'s answer still streams as Lin presses Stop: its last {STILL} reads before it {last:?}"
        );
    }
    // Mei's answer ended BY THE STOP: the door on Lin's computer cut a use
    // of the lend (door.rs `withdrawn`, "so it is cut"), waited for in its
    // log inside the hang guard; an answer the model ended by itself leaves
    // no such line. And it ended while Eli's went on: past Mei's last
    // change, Eli's changed CHANGES times while hers did not (the driver
    // read until it did, or the hang guard). Counts and states, no clock:
    // how soon after the press it ended is a reading against B5's bar.
    let mut cuts = door_cuts(&c.lin, from);
    // Each opening spends some 85 of the page's proofs, and the home page
    // takes 4,096 an origin a minute (session.rs `PER_ORIGIN`): read every
    // 2 s, so the guard never refuses the page itself.
    for _ in 0..crate::people::tries(Duration::from_secs(2)) {
        if !cuts.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
        cuts = door_cuts(&c.lin, from);
    }
    assert!(
        !cuts.is_empty(),
        "the stop cut Mei's open answer: Lin's door cut no use of {LEND} within the hang guard; her log is {}",
        c.lin.log().display()
    );
    eprintln!("L3: Lin's door: {cuts:#?}");
    let ended = last_after(&mei, 0).unwrap_or(0);
    let on = eli.iter().filter(|c| c.0 > ended).count();
    assert!(
        on >= CHANGES,
        "Mei's answer ends while Eli's goes on: Eli's changed {on} times after Mei's last, {ended} ms after Stop was pressed, not {CHANGES}"
    );
    eprintln!(
        "L3: Mei's answer last changed {ended} ms after Stop was pressed; Eli's {on} times since"
    );
    let ended = Duration::from_millis(u64::try_from(ended).unwrap_or(0));
    crate::timing::timing("film-club-answer-ended", ended, Some(TWO));
}

/// The door's cuts of a use of [`LEND`] in `lin`'s log past `from`: each
/// line door.rs `withdrawn` traces as it cuts one (target `door`, at
/// debug, as people.rs `TRACED` keeps it).
fn door_cuts(lin: &Person, from: u64) -> Vec<String> {
    let log = std::fs::read(lin.log()).unwrap_or_default();
    let past = log
        .get(usize::try_from(from).unwrap_or(0)..)
        .unwrap_or_default();
    let lend = format!("lend={LEND}");
    (String::from_utf8_lossy(past).lines())
        .filter(|l| l.contains("so it is cut") && l.contains(&lend))
        .map(str::to_string)
        .collect()
}

/// L4. Kim, in no group, pastes a link naming the library, its lend and
/// Film Club, but whose secret the library never made: her page says the
/// library does not take it, and nothing of the model reaches her.
async fn stranger(c: &mut Cast) {
    let film = svrngs_node::borrow::Borrow::parse(&c.links.0).expect("Film Club's link");
    let mut forged = film.clone();
    forged.token.secret.iter_mut().for_each(|b| *b ^= 0x5a);
    let forged = forged.encode();
    let done = steps(
        &mut c.browsers,
        "kim",
        json!([
            // Where a link is pasted, as Mei pastes Film Club's below.
            { "goto": format!("{}?view=join", c.kim.home_page()) },
            { "see": "input[name=link]" },
        ]),
    )
    .await;
    let first = text(&done);
    assert!(
        !first.contains("Lent to your group"),
        "Kim's page lists a lend before any link: {first}"
    );
    let done = steps(
        &mut c.browsers,
        "kim",
        json!([
            { "fill": "input[name=link]", "value": forged },
            { "wait": exact(&format!("{LEND}, lent to “{FILM}” by “{LIBRARY}”.")) },
            { "tab": format!("Open {LEND}"), "until": exact(&stopped()), "within": 60_000 },
            { "shot": "member-kim-refused", "say": "Kim, in neither club, tries a made-up link. The library does not take it." },
        ]),
    )
    .await;
    let opened = text(&done);
    // llama-server's chat page names its model where it draws.
    assert!(
        !opened.contains("qwen"),
        "Kim's tab opens the chat page: {opened}"
    );
    eprintln!(
        "L4: Kim's link with no secret of the library's: {:?}",
        stopped()
    );
}

/// L5. Mei's tab, asked again after the stop, and Film Club's link pasted
/// again on her home page each say who stopped it, and offer no Open.
async fn after_the_stop(c: &mut Cast) {
    steps(
        &mut c.browsers,
        "mei",
        json!([
            { "reload": true, "until": exact(&stopped()), "within": 60_000 },
        ]),
    )
    .await;
    eprintln!("L5: Mei's tab, asked again: {:?}", stopped());
    let done = steps(
        &mut c.browsers,
        "mei",
        json!([
            { "goto": format!("{}?view=join", c.mei.home_page()) },
            { "see": "input[name=link]" },
            { "fill": "input[name=link]", "value": c.links.0 },
            { "wait": format!("{}[\\s\\S]*{}", exact(&stopped()), exact(&stopped())) },
            { "shot": "member-mei-pasted-again", "say": "Mei's page says the library stopped Film Club's link, and what to do: ask for a new one." },
        ]),
    )
    .await;
    let home = text(&done);
    assert!(
        !home.contains(&format!("Open {LEND}")),
        "Mei's page offers Open after the stop: {home}"
    );
    eprintln!("L5: Film Club's link pasted again: said below the box and on its row");
}

/// The number written `back` words before `word` (or its plural, as one
/// is said "1 error") in `line`, as the usage line says each count
/// (lent-row.js `activityDetail`): "12 requests, 1 error or unanswered;
/// 0.01 MB received, 2.34 MB sent."
fn count_before(line: &str, word: &str, back: usize) -> Option<f64> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let at = words.iter().position(|w| {
        let w = w.trim_end_matches([',', ';', '.']);
        w == word || w.strip_suffix('s') == Some(word)
    })?;
    words.get(at.checked_sub(back)?)?.parse().ok()
}

/// L6. Eli opens a page the model does not have, which it answers 404;
/// Lin's row then says how much the clubs used it: their requests, that
/// one among those that failed, and MB each way. The line is read as the
/// page opens, and the door writes it as each request ends, so the page
/// is opened again until it counts Eli's 404, inside the hang guard.
async fn usage(c: &mut Cast) {
    let done = steps(&mut c.browsers, "eli", json!([{ "see": "textarea" }])).await;
    let at = done
        .last()
        .and_then(|d| d["url"].as_str())
        .unwrap_or_default();
    let origin = at
        .find("://")
        .map(|s| s + 3)
        .and_then(|s| at[s..].find('/').map(|e| &at[..s + e]))
        .unwrap_or(at);
    assert!(!origin.is_empty(), "Eli's tab has an address: {done:?}");
    steps(
        &mut c.browsers,
        "eli",
        json!([
            { "goto": format!("{origin}/no-such-page") },
            { "shot": "usage-eli-missing", "say": "Eli opens a page the model doesn’t have. It answers that there is none." },
        ]),
    )
    .await;
    let detail = "p:has-text(\"Shared HTTP activity since\")";
    let mut line = String::new();
    // Each opening spends some 85 of the page's proofs, and the home page
    // takes 4,096 an origin a minute (session.rs `PER_ORIGIN`): read every
    // 2 s, so the guard never refuses the page itself.
    for _ in 0..crate::people::tries(Duration::from_secs(2)) {
        let done = steps(
            &mut c.browsers,
            "lin",
            json!([
                { "goto": format!("{}?view=computer", c.lin.home_page()) },
                { "unfold": format!("details[aria-label=\"{LEND}\"]") },
                { "see": detail },
            ]),
        )
        .await;
        let read = text(&done);
        line = (read.lines())
            .find(|l| l.starts_with("Shared HTTP activity since"))
            .unwrap_or_default()
            .to_string();
        if count_before(&line, "error", 1).is_some_and(|n| n >= 1.0) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    eprintln!("L6: Lin's row: {line}");
    let requests = count_before(&line, "request", 1).unwrap_or(0.0);
    let errors = count_before(&line, "error", 1).unwrap_or(0.0);
    let sent = count_before(&line, "sent", 2).unwrap_or(0.0);
    assert!(
        errors >= 1.0,
        "Lin's row counts Eli's 404 among the failed: {line:?}"
    );
    assert!(
        requests > errors,
        "Lin's row counts the clubs' requests that answered too: {line:?}"
    );
    assert!(
        sent > 0.0,
        "Lin's row says MB went out to the clubs: {line:?}"
    );
    steps(
        &mut c.browsers,
        "lin",
        json!([{ "shot": "usage-lin", "say": "On Lin’s home page, the model’s line says how much the clubs used it: how many requests, how many failed, and how many MB went each way.", "at": detail }]),
    )
    .await;
}

/// llama-server on a free port of Lin's computer, its own chat page on,
/// once `/health` answers; why not, otherwise.
pub(crate) async fn llama(
    model: &crate::model::Model,
    log: PathBuf,
) -> Result<(tokio::process::Child, u16), String> {
    // Under 49152: the home page's look asks no port above (share.rs
    // `listening`), as it asks none of macOS's ephemeral range.
    let free = (20_000..40_000)
        .map(|p| p + std::process::id() as u16 % 7_919)
        .find_map(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok());
    let port = free
        .expect("a free port under 49152")
        .local_addr()
        .unwrap()
        .port();
    let out = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let child = tokio::process::Command::new(&model.server)
        .args(["-m", &model.gguf.to_string_lossy(), "--host", "127.0.0.1"])
        .args([
            "--port",
            &port.to_string(),
            "-c",
            "32768",
            "-np",
            "2",
            "--ignore-eos",
        ])
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("llama-server did not start: {e}"))?;
    let health = format!("http://127.0.0.1:{port}/health");
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    // Each opening spends some 85 of the page's proofs, and the home page
    // takes 4,096 an origin a minute (session.rs `PER_ORIGIN`): read every
    // 2 s, so the guard never refuses the page itself.
    for _ in 0..crate::people::tries(Duration::from_secs(2)) {
        if http
            .get(&health)
            .send()
            .await
            .is_ok_and(|a| a.status().is_success())
        {
            return Ok((child, port));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(format!(
        "llama-server did not answer /health within the hang guard; see {}",
        log.display()
    ))
}

scene!(
    /// Planted, watched failing: the stop not reaching the door, the
    /// sweep's arm for a listed key's use answering it still listed
    /// (svrngs-node door.rs `withdrawn`): L3 fails, Mei's answer going on.
    borrow
);
async fn borrow(engine: Engine) {
    let bars = [
        "L1 · The librarian lends to two groups, a link each",
        "L2 · Each member pastes the link, opens the model and types",
        "L3 · The librarian stops Film Club while both use it",
        "L4 · A stranger with no link gets nothing",
        "L5 · Film Club's link after the stop says who stopped it",
        "L6 · The librarian's row says how much the clubs used the model",
    ];
    let scene = Scene::new("borrow", engine).await;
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
    let people = [
        ("lin", Engine::Chromium),
        ("mei", Engine::Chromium),
        ("eli", Engine::Chromium),
        ("kim", Engine::Chromium),
    ];
    let browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, _) = scene.founds("Lin", STAFF).await;
    let (mei, _) = scene.founds("Mei", FILM).await;
    let (eli, _) = scene.founds("Eli", WALLER).await;
    let kim = scene.start("Kim", &[]).await;
    let mut c = Cast {
        browsers,
        lin,
        mei,
        eli,
        kim,
        port,
        links: Default::default(),
    };

    let mut verdicts = Vec::new();
    for (n, bar) in bars.iter().enumerate() {
        eprintln!("— {bar}");
        if let Some(before) = verdicts.iter().position(|v| !matches!(v, Verdict::Passed)) {
            verdicts.push(Verdict::CouldNotJudge(format!(
                "{} did not pass",
                bars[before]
            )));
            continue;
        }
        let run: Pin<Box<dyn Future<Output = ()> + Send + '_>> = match n {
            0 => Box::pin(lends(&mut c)),
            1 => Box::pin(pastes(&mut c)),
            2 => Box::pin(stops(&mut c)),
            3 => Box::pin(stranger(&mut c)),
            4 => Box::pin(after_the_stop(&mut c)),
            _ => Box::pin(usage(&mut c)),
        };
        verdicts.push(Caught(run).await);
    }
    for (bar, verdict) in bars.iter().zip(&verdicts) {
        eprintln!("{bar}: {verdict}");
    }
    let failed = verdicts.iter().any(|v| matches!(v, Verdict::Failed(_)));
    assert!(
        !failed,
        "a bar failed; each person's svrngs.log is under target/scenes/borrow-chromium/"
    );
    eprintln!("BORROW_SCENE=passed");
}
