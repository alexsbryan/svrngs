//! **A newcomer pastes the address he was sent, then plays on the port his
//! program expects** (V1.17.0, by the home pages in a real browser): Bo's
//! svrngs is in no group. Ana sends him the short address her invitation
//! has at the place that hands out short addresses; Bo pastes it into his
//! home page, which shows the invitation, House, before he joins. Ana lends
//! a TCP program's port to House. Bo types the port his own program
//! expects in **Local port (optional)** and presses **Play**: his row says
//! to connect there, and his program is answered by Ana's. Then he tries a
//! port another program on his computer holds, and the row says so; once
//! that program quits, Play opens there by itself.
//!
//! The invariants it relies on: a short address is only resolved at the
//! resolver this computer names (svrngs-node publication.rs `resolve`), and
//! what is joined is the invitation the page showed (join.js `join`); a
//! fixed port is bound for Play, or said to be held, never swapped for
//! another (play.rs `opened`, `Open::Taken`).
//!
//! The place that hands out short addresses is a stand-in on 127.0.0.1,
//! named in Bo's data dir as `join-resolver` names one; it answers one
//! address with Ana's invitation, as the release's resolver answers.
//!
//! The changelog's pictures are its shots (newcomer-pictures.sh): `join-*`
//! Bo pasting the address, `port-*` Bo playing on his port.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use serde_json::{json, Value};

use crate::borrow::exact;
use crate::harness::Engine;
use crate::people::{Browsers, Person, Scene};
use crate::ports::{lends, tcp_asks, tcp_echo};

const DRIVER: &str = "crates/svrngs/tests/scenes/borrow.mjs";
const GROUP: &str = "House";
/// The short address's phrase, as the resolver issues one.
const PHRASE: &str = "maple-fern-otter-0417";

/// `steps` pressed on `who`'s page: each step's answer; one that failed,
/// or an error on the page, fails the scene, said with the page's words.
async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Vec<Value> {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    let done = got["done"].as_array().cloned().unwrap_or_default();
    let last = done.last().cloned().unwrap_or(got.clone());
    let errors = got["errors"].as_array().cloned().unwrap_or_default();
    assert!(
        got["failed"] != true && errors.is_empty(),
        "{who}'s steps did not go as the scene says: {last:#}; the page's errors {errors:?}"
    );
    done
}

/// The stand-in resolver on 127.0.0.1, answering [`PHRASE`] with `token`
/// open, as the release's resolver answers a short address: its address.
async fn resolver(token: String) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let reply = json!({ "state": "open", "page": null, "token": token });
    let router = axum::Router::new().route(
        &format!("/{PHRASE}"),
        axum::routing::get(move || async move { axum::Json(reply) }),
    );
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    at
}

/// A port on 127.0.0.1 nothing listens on now.
fn free_port() -> u16 {
    let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    probe.local_addr().unwrap().port()
}

/// Until Bo's svrngs says Play on `name` is open, read as the home page
/// reads it (`GET /v1/play`), every half second, inside the hang guard.
async fn opens(bo: &Person, name: &str) -> Value {
    let mut row = Value::Null;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let plays = bo.get("/v1/play").await;
        let rows = plays.as_array().cloned().unwrap_or_default();
        row = rows
            .into_iter()
            .find(|r| r["name"] == name)
            .unwrap_or_default();
        if row["open"]["is"] == "at" {
            return row;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("Bo's Play on {name} did not open within the hang guard: {row:#}")
}

scene!(
    /// Plant, not yet watched: play.rs `opened` answering a port held by
    /// another program as `Open::Unopened` in place of `Open::Taken`, so
    /// the row never says another program holds it.
    newcomer
);
async fn newcomer(engine: Engine) {
    let scene = Scene::new("newcomer", engine).await;
    let mut browsers = Browsers::driven(DRIVER, engine, &[("bo", Engine::Chromium)]).await;
    let (ana, group) = scene.founds("Ana", GROUP).await;
    let bo = scene.start("Bo", &[]).await;

    // Ana's invitation, behind a short address at the resolver Bo's
    // computer names.
    let link = ana.invites(&group).await;
    let token = link
        .strip_prefix(svrngs_core::link::CLIENT_PREFIX)
        .unwrap_or_else(|| panic!("Ana's invitation is a svrngs link: {link}"));
    let at = resolver(token.to_string()).await;
    std::fs::write(bo.home.join(".svrngs/join-resolver"), &at).unwrap();
    let short = format!("{at}/{PHRASE}");

    // Bo pastes it; the page shows the invitation before he joins.
    let joined = format!("You’re in {GROUP}, as Bo.");
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": format!("{}?view=join", bo.home_page()) },
            { "see": "input[name=link]" },
            { "fill": "input[name=link]", "value": short },
            { "wait": exact(&format!("Join {GROUP}")) },
            { "fill": "input[name=person]", "value": "Bo" },
            { "shot": "join-shown", "say": "Ana sent Bo a short address. He pastes it on his home page, which shows the invitation first: Join House.", "at": "#join" },
            { "click": format!("Join {GROUP} as Bo"), "until": exact(&joined) },
            { "shot": "join-joined", "say": "Bo presses Join House as Bo, and he is in." },
        ]),
    )
    .await;
    eprintln!("newcomer: Bo pasted {short}; his page says {joined:?}");
    bo.group_named(GROUP).await;

    // Ana lends a TCP program's port; Bo plays it on the port his own
    // program expects.
    lends(&scene, &ana, tcp_echo().await, "--tcp", "board").await;
    bo.lent_by(&group, "Ana", "board").await;
    let field = "input[aria-label=\"Local port for Ana’s board (optional)\"]";
    let wanted = free_port();
    let to = SocketAddr::from((Ipv4Addr::LOCALHOST, wanted));
    steps(
        &mut browsers,
        "bo",
        json!([
            // The board's row is in the group's index, on its page.
            { "goto": bo.group_page(&group) },
            { "see": field },
            { "fill": field, "value": wanted.to_string() },
            { "shot": "port-typed", "say": format!("Ana lends the house her game’s port. Bo’s game expects port {wanted}, so he types it in Local port before pressing Play."), "at": field },
            { "click": "Play Ana’s board", "until": exact(&format!("Connect to {to}.")) },
            { "shot": "port-plays", "say": format!("Play opens Ana’s game on port {wanted} of Bo’s computer."), "at": "button[aria-label=\"Stop Ana’s board\"]" },
        ]),
    )
    .await;
    let said = b"on the port it expects";
    assert_eq!(
        tcp_asks(to, said).await.as_deref(),
        Some(&said[..]),
        "Bo's program at {to} is answered by Ana's; Bo's log is {}",
        bo.log().display()
    );
    eprintln!("newcomer: Play opened Ana's board at {to}, and a program there is answered");

    // A port another program holds: said, and opened once it quits.
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let held = other.local_addr().unwrap();
    steps(
        &mut browsers,
        "bo",
        json!([
            { "click": "Stop Ana’s board" },
            { "see": field },
            { "fill": field, "value": held.port().to_string() },
            { "click": "Play Ana’s board", "until": exact(&format!("another program on this computer holds {held}")) },
            { "shot": "port-held", "say": format!("Another program on Bo’s computer already holds port {}. The page says so, and what to do.", held.port()), "at": "button[aria-label=\"Stop Ana’s board\"]" },
        ]),
    )
    .await;
    eprintln!("newcomer: Play on {held}, held by another program, says so");
    drop(other);
    let row = opens(&bo, "board").await;
    assert_eq!(
        row["at"],
        held.to_string(),
        "Play opens where Bo asked: {row:#}"
    );
    steps(
        &mut browsers,
        "bo",
        json!([
            { "reload": true, "until": exact(&format!("Connect to {held}.")) },
            { "shot": "port-freed", "say": "Bo quits the other program, and Play opens on that port by itself.", "at": "button[aria-label=\"Stop Ana’s board\"]" },
        ]),
    )
    .await;
    eprintln!("newcomer: the other program quit, and Play opened at {held}");
    drop((ana, bo));
}
