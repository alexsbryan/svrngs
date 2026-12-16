//! Film night (svrn-docs HOUSE_ACCESS_WORK story 1): the House rules page sets Ada's films limit; her live door keeps
//! to it.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use svrngs_core::alpn::Alpn;
use svrngs_node::iroh::{EndpointAddr, SecretKey};
use svrngs_node::{play, SigningKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::harness::Engine;
use crate::house_rules::{rules_at, says, steps, DRAWN};
use crate::people::{Browsers, Person, Scene};

/// The door's words to a third through a house of two, and to a second through a house of one (door/house.rs).
const BOTH: &str = "Both films places for your group are taken. Try again later, or suggest a change in Group rules.";
const ONE: &str = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
/// Films' page saying its house agreed `n` under Ada's five, to anyone or to Ada (house.js `reasons`).
fn agreed(n: u8) -> String {
    format!(
        r"Up to 5 at once from away: (Ada allows|you allow) 5[^\n]*\s+Up to {n} of your group at once, at home or away: your group agreed {n}\."
    )
}

/// What a scene's run saw, each line with its second since the start, written beside the pictures as `run.json`.
pub(crate) struct Record {
    scene: &'static str,
    start: Instant,
    lines: Vec<Value>,
    dir: std::path::PathBuf,
}

impl Record {
    pub(crate) fn new(scene: &'static str, dir: std::path::PathBuf) -> Self {
        let (start, lines) = (Instant::now(), Vec::new());
        Self {
            scene,
            start,
            lines,
            dir,
        }
    }
    pub(crate) fn saw(&mut self, step: &str, seen: Value) {
        let at = (self.start.elapsed().as_millis() as f64) / 1000.0;
        eprintln!("{} {at:7.1}s {step}: {seen}", self.scene);
        self.lines
            .push(json!({ "at_s": at, "step": step, "seen": seen }));
        let text = serde_json::to_string_pretty(&self.lines).unwrap();
        std::fs::write(self.dir.join("run.json"), text).unwrap();
    }
    pub(crate) fn shot(&self, name: &str) -> Value {
        json!({ "shot": self.dir.join(format!("{name}.png")) })
    }
}

/// The key `who`'s computer runs as (svrngs identity.rs `load_or_generate_node_key`).
pub(crate) fn key_of(who: &Person) -> SigningKey {
    let bytes = std::fs::read(who.home.join(".svrngs/identity")).unwrap();
    SigningKey::from_bytes(&bytes.try_into().expect("a 32-byte key"))
}

/// Ada's computer as a viewer dials it: its key and each UDP port its svrngs holds, by `lsof`; none, never-ran.
pub(crate) fn door_of(ada: &Person) -> Option<(iroh::PublicKey, Vec<u16>)> {
    let pid = ada.pid().to_string();
    let out = std::process::Command::new("lsof")
        .args(["-nP", "-a", "-p", &pid, "-iUDP", "-Fn"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let ports: Vec<u16> = (text.lines().filter_map(|l| l.strip_prefix('n')))
        .filter_map(|n| n.rsplit(':').next()?.parse().ok())
        .collect();
    let id = iroh::PublicKey::from_bytes(key_of(ada).verifying_key().as_bytes()).unwrap();
    (!ports.is_empty()).then_some((id, ports))
}

/// `key`'s endpoint, for the record exchange alone: viewers reach films through their own svrngs.
async fn dialling(key: &SigningKey) -> iroh::Endpoint {
    iroh::endpoint::Builder::empty()
        .crypto_provider(svrngs_node::guest::crypto_provider())
        .secret_key(SecretKey::from_bytes(&key.to_bytes()))
        .bind()
        .await
        .unwrap()
}

fn at((id, ports): &(iroh::PublicKey, Vec<u16>), ip: IpAddr) -> EndpointAddr {
    let addr = EndpointAddr::new(*id);
    (ports.iter()).fold(addr, |a, p| a.with_ip_addr(SocketAddr::new(ip, *p)))
}

/// Play turned on for Ada's films on `who`'s own svrngs (play.rs `turn`), as the home page's Connect does: where it opens.
async fn play(who: &Person, group: &str) -> String {
    who.lent_by(group, "Ada", "films").await;
    let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
    let row = (lends["lent"].as_array().into_iter().flatten())
        .find(|l| l["person"] == "Ada" && l["name"] == "films");
    let key = row
        .and_then(|l| l["key"].as_str())
        .expect("Ada's films names her key");
    // One host holds every person here, so each takes a free port: Play's usual one, from the lend, is the same for all.
    let free = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let on = json!({ "on": { "key": key, "name": "films", "local_port": free } });
    let (status, said) = who.post(play::ROUTE, &on).await;
    assert!(
        status < 300,
        "{} turns Play on for films: {status} {said}",
        who.name
    );
    played(who).await.0
}

/// Where `who`'s Play has films open, and the lender's last words of a program refused, once it says it is open.
async fn played(who: &Person) -> (String, Option<String>) {
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        let plays = who.get(play::ROUTE).await;
        let on = plays.as_array().into_iter().flatten();
        if let Some(p) = on
            .into_iter()
            .find(|p| p["name"] == "films" && p["open"]["is"] == "at")
        {
            let words = p["open"]["words"].as_str().map(String::from);
            return (p["at"].as_str().expect("where it is open").into(), words);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    panic!(
        "{}'s Play never opened films within the hang guard",
        who.name
    )
}

/// One use of films as a program on `who`'s computer, at Play's port: `ok` and the connection while films echoes, or
/// the lender's words on close.
async fn watch(who: &Person) -> (String, Option<TcpStream>) {
    let (at, _) = played(who).await;
    let mut program = TcpStream::connect(&at)
        .await
        .expect("Play's port takes a connection");
    program.write_all(b"film\n").await.unwrap();
    let mut got = [0u8; 5];
    let read = tokio::time::timeout(Duration::from_secs(10), program.read_exact(&mut got)).await;
    if matches!(read, Ok(Ok(_))) && &got == b"film\n" {
        return ("ok".into(), Some(program));
    }
    // Refused: svrngs closes the program's connection and keeps the words Play shows (door/tcp.rs `carry`).
    for _ in 0..40 {
        if let (_, Some(words)) = played(who).await {
            return (words, None);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    ("closed, no words".into(), None)
}

/// `body` posted as `key`'s computer to Ada's record exchange (ring_sync.rs `SYNC_ROUTE`): her answer.
pub(crate) async fn exchange(
    key: &SigningKey,
    door: &(iroh::PublicKey, Vec<u16>),
    body: &Value,
) -> Value {
    let me = dialling(key).await;
    let to = at(door, IpAddr::V4(Ipv4Addr::LOCALHOST));
    let bridge = svrngs_node::node::splice(me, to, Alpn::Member.bytes()).await;
    let url = format!("http://{bridge}{}", svrngs_node::ring_sync::SYNC_ROUTE);
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let got = http.post(url).json(body).send().await.unwrap();
    assert!(
        got.status().is_success(),
        "Ada's exchange answered {}",
        got.status()
    );
    got.json().await.unwrap()
}

scene!(
    /// Planted, watched failing: index.js `draw(read)` again, so an entry a second ahead never redraws on Bo's
    /// page.
    film_night
);
async fn film_night(engine: Engine) {
    let scene = Scene::new("film_night", engine).await;
    let shots = scene.scratch("record");
    std::fs::create_dir_all(&shots).unwrap();
    let mut r = Record::new("film night", shots);
    let computers = ["ada", "bo", "dee", "eve", "fay", "cy"].map(|w| (w, Engine::Chromium));
    let driver = "crates/svrngs/tests/scenes/drivers/house.mjs";
    let mut browsers = Browsers::driven(driver, engine, &computers).await;

    // Elm, the house: Ada, Bo, Dee, Eve and Fay. The terrace: Ada, Bo and Cy. Ada lends films to both, five at once.
    let (ada, elm) = scene.founds("Ada", "Elm").await;
    let bo = scene.joins("Bo", &ada.invites(&elm).await, "Elm").await;
    let dee = scene.joins("Dee", &ada.invites(&elm).await, "Elm").await;
    let eve = scene.joins("Eve", &ada.invites(&elm).await, "Elm").await;
    let fay = scene.joins("Fay", &ada.invites(&elm).await, "Elm").await;
    let relay = crate::harness::relay_url(&scene.relay);
    let ada = scene
        .again(ada, &["new", "Terrace", "--as", "Ada", "--relay", &relay])
        .await;
    let terrace = ada.group_named("Terrace").await;
    let link = ada.invites(&terrace).await;
    let bo = scene.again(bo, &["join", &link, "--as", "Bo"]).await;
    bo.group_named("Terrace").await;
    let cy = scene
        .joins("Cy", &ada.invites(&terrace).await, "Terrace")
        .await;
    let port = crate::ports::tcp_echo().await.to_string();
    let share = [
        "share", &port, "--tcp", "--kind", "echo", "--name", "films", "--limit", "5",
    ];
    let groups = ["--group", "Elm", "--group", "Terrace"];
    let shared = scene
        .command(&ada, &[&share[..], &groups[..]].concat(), "\n")
        .await;
    assert!(
        shared.contains(&format!("You lend films (TCP port {port})")),
        "{shared}"
    );
    r.saw(
        "set up",
        json!({ "elm": elm, "terrace": terrace, "lent": shared.trim() }),
    );

    // Bo brings Group rules to each house from its group page.
    for (group, name) in [(&elm, "Elm"), (&terrace, "Terrace")] {
        steps(&mut browsers, "bo", json!([
            { "goto": bo.group_page(group) },
            { "summary": "Add an app" },
            { "wait": format!("Bring the ticked ones to {name}") },
            { "check": "#home label:visible:has-text('Group rules') input" },
            { "click": format!("Bring the ticked ones to {name}"), "until": "You brought|Nothing was brought|already" },
            says(&format!(r"You brought Group rules to {name}")),
        ])).await;
    }
    let mut at = BTreeMap::new();
    for (who, group) in [
        (&bo, &elm),
        (&dee, &elm),
        (&eve, &elm),
        (&fay, &elm),
        (&ada, &elm),
        (&bo, &terrace),
        (&cy, &terrace),
    ] {
        at.insert(
            (who.name.clone(), group.clone()),
            rules_at(who, group).await,
        );
    }
    // Films' own page in each person's House rules.
    let rules =
        |who: &Person, group: &str| format!("{}#films", at[&(who.name.clone(), group.to_string())]);

    // Each house, on films' page: most of you agree; films at most `n`, one proposal under that procedure. Bo proposes,
    // the rest agree.
    let decide = |rules: String| {
        json!([
            { "poll": rules, "re": DRAWN, "within": 120_000, "every": 5_000 },
            { "check": "input[name=way][value=most]" },
            { "click": "Make this how your group decides", "until": r"Waiting for your answer\n|Propose a limit\n" },
        ])
    };
    let agree = |rules: String, about: &str, done: &str| {
        json!([
            { "poll": rules, "re": about, "within": 180_000, "every": 5_000 },
            { "click": "Agree", "in": about, "until": format!("Agreed: [^\\n]*you|{done}") },
        ])
    };
    // A new limit replaces the one the house holds, never stands beside it: the page fills in what it holds.
    let propose = |n: u8| {
        json!([
            { "wait": r"Propose a limit\n", "within": 180_000 },
            { "summary": "Propose a limit" },
            { "fill": "#at_once", "value": n.to_string() },
            { "click": "Propose this limit", "until": format!("Waiting: [^\\n]*Films: up to {n} at once") },
        ])
    };
    let t = Instant::now();
    // Bo's page files the first limit once starting is agreed, and each yes to that is said to it by its own page.
    let first = |n: u8| format!("Waiting: Films: up to {n} at once");
    // A limit is offered wherever the group has a procedure (index.js `shown`).
    const NONE_YET: &str = "Propose a limit";
    steps(&mut browsers, "bo", decide(rules(&bo, &elm))).await;
    steps(&mut browsers, "bo", propose(2)).await;
    for who in [&dee, &eve] {
        steps(
            &mut browsers,
            &who.name.to_lowercase(),
            agree(rules(who, &elm), &first(2), NONE_YET),
        )
        .await;
    }
    // Agreed at Eve's yes: each page reads it so, and none writes anything more.
    let opened = |rules: String, re: String| json!([{ "poll": rules, "re": re, "within": 180_000, "every": 5_000 }]);
    steps(&mut browsers, "bo", opened(rules(&bo, &elm), agreed(2))).await;
    for who in [&dee, &eve] {
        steps(
            &mut browsers,
            &who.name.to_lowercase(),
            opened(rules(who, &elm), agreed(2)),
        )
        .await;
    }
    steps(&mut browsers, "bo", decide(rules(&bo, &terrace))).await;
    steps(&mut browsers, "bo", propose(1)).await;
    steps(
        &mut browsers,
        "cy",
        agree(rules(&cy, &terrace), &first(1), NONE_YET),
    )
    .await;
    steps(
        &mut browsers,
        "bo",
        // Cy's yes may already have made it Terrace's before Bo reads the page.
        opened(
            rules(&bo, &terrace),
            format!("Waiting: Films: up to 1 at once|{}", agreed(1)),
        ),
    )
    .await;
    steps(&mut browsers, "cy", opened(rules(&cy, &terrace), agreed(1))).await;
    r.saw(
        "1: the houses agreed on their pages",
        json!({ "elm": 2, "terrace": 1, "secs": t.elapsed().as_secs() }),
    );
    // Ada's own computer holds both: her page says so, read at her clock as her door reads.
    let t = Instant::now();
    steps(
        &mut browsers,
        "ada",
        json!([
            { "poll": rules(&ada, &elm), "re": agreed(2), "within": 180_000, "every": 5_000 },
            r.shot("1-elm-agreed-two-on-adas-page"),
        ]),
    )
    .await;
    r.saw(
        "1: Ada's computer holds Elm's two",
        json!({ "secs": t.elapsed().as_secs() }),
    );
    steps(&mut browsers, "bo", json!([{ "goto": rules(&bo, &elm) }, { "wait": agreed(2) }, r.shot("1-elm-two-on-bos-page")])).await;

    let door = door_of(&ada).expect("lsof names Ada's svrngs's UDP ports");
    r.saw("Ada's door", json!({ "udp_ports": door.1 }));
    let kd = key_of(&dee);
    let hex = |p: &Person| {
        key_of(p)
            .verifying_key()
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let keys: BTreeMap<_, _> = [&bo, &dee, &eve, &fay, &cy]
        .map(|p| (hex(p), p.name.clone()))
        .into();
    r.saw(
        "whose key is whose, as Ada's door log names them",
        json!(keys),
    );
    // Each viewer opens films through their own svrngs's Play. Elm's own: Dee, Eve, Fay. Cy is the terrace's; Bo, both.
    let t = Instant::now();
    for (who, group) in [
        (&dee, &elm),
        (&eve, &elm),
        (&fay, &elm),
        (&cy, &terrace),
        (&bo, &elm),
    ] {
        play(who, group).await;
    }
    r.saw(
        "1: Play on for each viewer",
        json!({ "secs": t.elapsed().as_secs() }),
    );
    let (said, dee_use) = watch(&dee).await;
    assert_eq!(said, "ok", "Dee");
    let (said, eve_use) = watch(&eve).await;
    assert_eq!(said, "ok", "Eve");
    let (said, _) = watch(&fay).await;
    assert_eq!(said, BOTH, "Fay, third through Elm");
    let (said, cy_use) = watch(&cy).await;
    assert_eq!(said, "ok", "Cy, through the terrace while Elm is full");
    r.saw(
        "1: at the door",
        json!({ "dee": "ok", "eve": "ok", "fay": BOTH, "cy (terrace)": "ok" }),
    );

    // 2. Three in place of two, on the page; once Ada's door holds it, Fay is let in.
    let t = Instant::now();
    steps(&mut browsers, "bo", json!([{ "goto": rules(&bo, &elm) }])).await;
    steps(&mut browsers, "bo", propose(3)).await;
    for who in [&dee, &eve] {
        steps(
            &mut browsers,
            &who.name.to_lowercase(),
            agree(
                rules(who, &elm),
                "Waiting: Films: up to 3 at once",
                &agreed(3),
            ),
        )
        .await;
    }
    let voted = t.elapsed().as_secs();
    let mut tries = 0;
    let fay_use = loop {
        tries += 1;
        let (said, used) = watch(&fay).await;
        if said == "ok" {
            break used;
        }
        assert_eq!(said, BOTH, "Fay, until Ada's door holds three");
        assert!(
            t.elapsed() < crate::timing::HANG_GUARD * 3,
            "Ada's door never let Fay in at three"
        );
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    };
    r.saw("2: Fay in at three", json!({ "page_secs": voted, "door_secs": t.elapsed().as_secs(), "refused_meanwhile": tries - 1 }));
    steps(&mut browsers, "fay", json!([{ "goto": rules(&fay, &elm) }, { "wait": agreed(3) }, r.shot("2-elm-three-on-fays-page")])).await;
    assert_eq!(
        watch(&cy).await.0,
        "ok",
        "Cy, again: the terrace's place is his"
    );
    // The record Ada held at three, as Dee's computer is answered it: the old three-place decision, kept to present again.
    let three = exchange(&kd, &door, &json!({ "namespace": elm })).await;
    let old = three["ops"].as_array().cloned().unwrap_or_default();
    r.saw(
        "2: the record at three, kept",
        json!({ "lines": old.len() }),
    );

    // 3. Everyone leaves; two again on the page; Ada's computer restarts; the old three is presented again.
    drop((dee_use, eve_use, fay_use, cy_use));
    let t = Instant::now();
    steps(&mut browsers, "bo", json!([{ "goto": rules(&bo, &elm) }])).await;
    steps(&mut browsers, "bo", propose(2)).await;
    for who in [&dee, &eve] {
        steps(
            &mut browsers,
            &who.name.to_lowercase(),
            agree(
                rules(who, &elm),
                "Waiting: Films: up to 2 at once",
                &agreed(2),
            ),
        )
        .await;
    }
    steps(
        &mut browsers,
        "ada",
        json!([
            { "poll": rules(&ada, &elm), "re": agreed(2), "within": 180_000, "every": 5_000 },
            r.shot("3-two-again-on-adas-page"),
        ]),
    )
    .await;
    r.saw(
        "3: two again, held on Ada's computer",
        json!({ "secs": t.elapsed().as_secs() }),
    );
    let t = Instant::now();
    let pid = ada.pid();
    let ada = scene.again(ada, &[]).await;
    assert_ne!(pid, ada.pid(), "Ada's svrngs is a new process");
    let door = door_of(&ada).expect("lsof names Ada's svrngs's UDP ports after her restart");
    let again = exchange(&kd, &door, &json!({ "namespace": elm, "ops": old })).await;
    let restarted = json!({ "secs": t.elapsed().as_secs(), "pids": [pid, ada.pid()], "lines": old.len(), "new_to_ada": again["ingested"] });
    r.saw(
        "3: Ada restarted; the record at three presented again",
        restarted,
    );
    assert_eq!(
        again["ingested"], 0,
        "every line of the old three Ada already held"
    );
    // Each Play opens films again on its own once Ada answers (play.rs `Open`); Dee's first use is timed from her restart.
    let t = Instant::now();
    let _dee_use = loop {
        let (said, used) = watch(&dee).await;
        if said == "ok" {
            break used;
        }
        assert!(
            t.elapsed() < crate::timing::HANG_GUARD * 3,
            "Dee's Play never reached the restarted Ada: {said}"
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    r.saw(
        "3: Dee in again after the restart",
        json!({ "secs": t.elapsed().as_secs() }),
    );
    let (said, _eve_use) = watch(&eve).await;
    assert_eq!(said, "ok", "Eve, after the restart");
    let (said, _) = watch(&fay).await;
    assert_eq!(
        said, BOTH,
        "Fay, third: the old three was presented again, and Elm holds two"
    );
    r.saw(
        "3: at the door after the restart",
        json!({ "dee": "ok", "eve": "ok", "fay": BOTH }),
    );
    // Fay, refused, asks her house for three on the page.
    steps(
        &mut browsers,
        "fay",
        json!([{ "goto": rules(&fay, &elm) }, { "wait": agreed(2) }]),
    )
    .await;
    let mut ask = propose(3).as_array().unwrap().clone();
    ask.push(says("Needs 2 more yeses, from 2 of (Ada|Bo|Dee|Eve), (Ada|Bo|Dee|Eve), (Ada|Bo|Dee|Eve) and (Ada|Bo|Dee|Eve)\\."));
    ask.push(r.shot("3-fay-proposes-three-needs-two-yeses"));
    let done = steps(&mut browsers, "fay", Value::Array(ask)).await;
    let text = done.last().unwrap()["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let needs = text
        .lines()
        .find(|l| l.starts_with("Needs"))
        .unwrap_or_default()
        .to_string();
    r.saw(
        "3: Fay proposed three on her page",
        json!({ "page_says": needs }),
    );

    // 4. Elm full: Bo, in both houses, comes in through the terrace and takes its one place, so Cy waits there.
    let (said, _bo_use) = watch(&bo).await;
    assert_eq!(said, "ok", "Bo, through the terrace while Elm is full");
    let (said, _) = watch(&cy).await;
    assert_eq!(
        said, ONE,
        "Cy: Bo's place is the terrace's, and Elm's two never count there"
    );
    r.saw(
        "4: Elm full; Bo through the terrace; Cy refused there",
        json!({ "bo (both)": "ok", "cy (terrace)": ONE }),
    );
    drop((ada, bo, dee, eve, fay, cy));
}
