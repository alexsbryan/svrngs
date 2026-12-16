// SPDX-License-Identifier: AGPL-3.0-or-later
//! A house's rule narrows a lend at the door (HOUSE_DECISIONS_SET_LENDS §3), its entries signed elsewhere, carried here.
use super::*;
use svrngs_core::alpn::Alpn;
use svrngs_core::sign_act;
use svrngs_core::tests_support::wire_ops;
use svrngs_node::Payload;

/// A House rules entry: canon's act, under the page's own kind, its references canon's ids by first key (house.js `KEYED`).
fn entry(act: serde_json::Value) -> RailAct {
    let payload =
        serde_json::json!({ "kind": "House-rules/act", "app": "canon", "act": act, "refs": 2 });
    RailAct::Record {
        payload: Payload::new(payload).unwrap(),
    }
}

/// A rule's value as a page before settings wrote it, re-encoded as the one setting it says in the room, a lend by its
/// World::lend id.
pub(super) fn setting(value: &serde_json::Value) -> String {
    use serde_json::{json, Value};
    let mut v = value.as_object().unwrap().clone();
    if let Some(lend) = v.remove("lend") {
        let named = lend
            .as_str()
            .map_or(lend.clone(), |n| json!(format!("{n}-thing")));
        v.insert("thing".into(), named);
    }
    let value = if let Some(office) = v.remove("office") {
        let takes = match office.get("takes_up").and_then(Value::as_str) {
            Some("holding") => "held",
            _ => "named",
        };
        let starts = office
            .get("takes_effect")
            .cloned()
            .unwrap_or(json!("on_decision"));
        let job = json!({ "thing": v.get("thing"), "name": office["role"], "may": office["operations"], "starts": starts, "takes": takes });
        json!({ "job": job })
    } else if let Some(a) = v.remove("appoint") {
        json!({ "seat": { "job": a["under"], "member": a["member"] } })
    } else {
        if let Some(c) = v.remove("ceiling") {
            v.insert(
                "most".into(),
                json!({ c["operation"].as_str().unwrap(): c["most"] }),
            );
        }
        match v.remove("guests") {
            Some(Value::Bool(false)) => drop(v.insert("no_guests".into(), json!(true))),
            Some(Value::Bool(true)) | None => {}
            Some(other) => drop(v.insert("guests".into(), other)),
        }
        json!({ "limit": v })
    };
    let setting = json!({ "scope": "house", "value": value });
    format!("{}{setting}", eudoxia_community::group::SETTING)
}

/// One person's entries in their house `ns`, signed by `seed`'s key, each with its time.
pub(super) struct Writer {
    ns: &'static str,
    seed: u8,
    pub(super) ops: Vec<svrngs_core::Op<svrngs_core::SignedOp>>,
    /// The lend rules they proposed, by canon id.
    pub(super) rules: Vec<String>,
}

impl Writer {
    fn new(seed: u8) -> Self {
        Self::in_house(NS, seed)
    }
    pub(super) fn in_house(ns: &'static str, seed: u8) -> Self {
        Self {
            ns,
            seed,
            ops: Vec::new(),
            rules: Vec::new(),
        }
    }
    /// `act` written at `ts`: its canon id, as canon makes it from what the record says, by its writer's first key.
    pub(super) fn write(&mut self, act: serde_json::Value, ts: i64) -> String {
        self.write_for(act, ts, None)
    }
    /// The same, signed for `named` when some: an older svrngs's entry for another person (`on_behalf_of`).
    fn write_for(&mut self, act: serde_json::Value, ts: i64, named: Option<&str>) -> String {
        let k = signing(self.seed);
        let prev = self.ops.last().map(|p| p.id.clone());
        let seq = self.ops.len() as u64;
        self.ops.push(sign_act(
            &k,
            self.ns,
            ts,
            seq,
            prev,
            entry(act.clone()),
            named,
            None,
            None,
        ));
        let kind: canon_core::ActKind = serde_json::from_value(act).unwrap();
        canon_core::Act::new(kind, ts, format!("human:{}", actor_of(&k)))
            .id
            .to_string()
    }
    /// A lend rule in the room: one act carrying the setting `value` says, in place of rule `old` if any.
    pub(super) fn propose(
        &mut self,
        value: serde_json::Value,
        old: Option<&str>,
        ts: i64,
    ) -> String {
        self.propose_as(value, "A lend rule", old, ts)
    }
    /// [`Self::propose`]: the page's words are its own now, so a rule is its setting alone.
    fn propose_as(
        &mut self,
        value: serde_json::Value,
        _text: &str,
        old: Option<&str>,
        ts: i64,
    ) -> String {
        let text = setting(&value);
        let rule = match old {
            Some(old) => {
                serde_json::json!({ "op": "supersede", "text": text, "old": [old], "rationale": "" })
            }
            None => serde_json::json!({ "op": "assert", "text": text }),
        };
        let id = self.write(rule, ts);
        self.rules.push(id.clone());
        id
    }
    pub(super) fn yes(&mut self, about: &str, ts: i64) {
        let yes = serde_json::json!({ "op": "position", "about": about, "pull": "toward", "because": "" });
        self.write(yes, ts);
    }
    /// A yes and a no to `about` at one place in this writer's chain: the yes chained on, the no returned beside it.
    fn fork(&mut self, about: &str, ts: i64) -> svrngs_core::Op<svrngs_core::SignedOp> {
        let no = serde_json::json!({ "op": "position", "about": about, "pull": "against", "because": "" });
        let (prev, seq) = (self.ops.last().map(|p| p.id.clone()), self.ops.len() as u64);
        let no = sign_act(
            &signing(self.seed),
            self.ns,
            ts,
            seq,
            prev,
            entry(no),
            None,
            None,
            None,
        );
        self.yes(about, ts);
        no
    }
}

/// The page's words for agreeing to set limits by most of the house (apps/canon/house.js `optIn("most")`).
const OPT_IN: &str = "Our house sets limits on what’s shared with it, and the computers sharing it keep to them. Most of you agree.";

/// Bo and Dee agree a room, then `rules`, dated after all A holds (Dee's joining too), then wait until A's clock passes.
async fn agreed(world: &World, rules: &[serde_json::Value]) -> (Writer, Writer) {
    let rules: Vec<_> = rules.iter().map(|r| (r.clone(), "A lend rule")).collect();
    agreed_in(world, (NS, 2, 12), &rules).await
}

/// [`agreed`] in house `ns` by `b` and `d`, each rule in its words.
pub(super) async fn agreed_in(
    world: &World,
    (ns, b, d): (&'static str, u8, u8),
    rules: &[(serde_json::Value, &str)],
) -> (Writer, Writer) {
    let held = world.a.rail().admission(ns).unwrap();
    let t = wire_ops(&held).iter().map(|o| o.ts_unix).max().unwrap();
    let (mut b, mut d) = (Writer::in_house(ns, b), Writer::in_house(ns, d));
    let most = serde_json::json!({ "op": "ratification", "text": "Most of you agree.", "rule": { "rule": "majority" } });
    b.write(most, t + 1);
    let room = serde_json::json!({ "op": "ratification", "text": OPT_IN,
        "rule": { "rule": "majority" }, "scope": "house", "governs": "all" });
    // A yes in the second its writer joined has no say, a rule in its room's agreeing second never counts (house_stories_tests.rs).
    let room = b.write(room, t + 2);
    d.yes(&room, t + 3);
    for (rule, text) in rules {
        let id = b.propose_as(rule.clone(), text, None, t + 4);
        d.yes(&id, t + 5);
    }
    while unix_now() <= t + 5 {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    (b, d)
}

/// One person at once on films, and books for Bo alone.
fn rules() -> [serde_json::Value; 2] {
    let bo = actor_of(&signing(2));
    [
        serde_json::json!({ "lend": "films", "at_once": 1 }),
        serde_json::json!({ "lend": "books", "members": [bo] }),
    ]
}

/// The house's [`rules`], agreed. Ada lends both; her own use is never the house's to narrow.
#[tokio::test]
async fn a_rule_most_of_the_house_agreed_narrows_a_lend_at_the_door() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    for name in ["films", "books"] {
        let (origin, _) = origins::head_origin().await;
        world.lend(
            name,
            serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] }),
        );
    }
    let (bo, dee) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(12, Alpn::Member).await,
    );
    // Before the house agrees anything, the lend is as lent.
    assert_eq!(ask(dee, "GET", "/lend/books/x", "").await.status, 200);

    let (b, d) = agreed(&world, &rules()).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    // Books, Bo's alone by the house's rule: Dee is shut out, Bo let in.
    let shut = ask(dee, "GET", "/lend/books/x", "").await;
    assert_eq!(
        (shut.status, kind(&shut).as_deref()),
        (403, Some("closed")),
        "{}",
        shut.text
    );
    assert!(
        shut.text
            .contains("Your group's rule lets only the members it names use books, and you're not one of them."),
        "{}",
        shut.text
    );
    assert_eq!(ask(bo, "GET", "/lend/books/x", "").await.status, 200);
    // Ada lends it: the house names only Bo, and her own use is still hers.
    let ada = world.as_key(1, Alpn::Member).await;
    assert_eq!(ask(ada, "GET", "/lend/books/x", "").await.status, 200);
    // Films, one at once by the house's rule though Ada lends three: Bo, still counted, fills it.
    assert_eq!(ask(bo, "GET", "/lend/films/x", "").await.status, 200);
    let full = ask(dee, "GET", "/lend/films/x", "").await;
    assert_eq!(kind(&full).as_deref(), Some("full"), "{}", full.text);
}

/// Bo's computer signs Dee's yes to the room for her: admission counts it as nobody's, so the house never agreed a room.
#[tokio::test]
async fn an_entry_signed_for_someone_else_is_never_their_answer() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] });
    world.lend("books", body);
    let held = world.a.rail().admission(NS).unwrap();
    let t = wire_ops(&held).iter().map(|o| o.ts_unix).max().unwrap();
    let (mut b, mut d) = (Writer::new(2), Writer::new(12));
    let most = serde_json::json!({ "op": "ratification", "text": "Most of you agree.", "rule": { "rule": "majority" } });
    b.write(most, t + 1);
    let room = serde_json::json!({ "op": "ratification", "text": "Lend rules, by most of us.",
        "rule": { "rule": "majority" }, "scope": "house", "governs": "all" });
    let room = b.write(room, t + 2);
    let yes =
        serde_json::json!({ "op": "position", "about": room, "pull": "toward", "because": "" });
    b.write_for(yes, t + 3, Some("dee"));
    let signed_for = b.ops.last().unwrap().id.clone();
    // Counted as Dee's, her yes would agree the room, and with it this rule naming Bo alone.
    let id = b.propose(rules()[1].clone(), None, t + 4);
    d.yes(&id, t + 5);
    while unix_now() <= t + 5 {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let held = world.a.rail().admission(NS).unwrap();
    assert!(wire_ops(&held)
        .iter()
        .all(|o| o.on_behalf_of.is_none() && o.id != signed_for));
    let uncounted = |g: &svrngs_core::RailGap| matches!(g, svrngs_core::RailGap::NotAMember { id, .. } if *id == signed_for);
    assert!(held.gaps().iter().any(uncounted), "{:?}", held.gaps());
    let dee = world.as_key(12, Alpn::Member).await;
    assert_eq!(
        ask(dee, "GET", "/lend/books/x", "").await.status,
        200,
        "as lent: no room was agreed"
    );
}

/// `seed`'s computer with A's raw TCP lend `name` opened (door/udp.rs `serve`), dialled at `at` or loopback: kept open.
async fn raw_tcp(
    world: &World,
    (seed, at): (u8, Option<std::net::IpAddr>),
    name: &str,
) -> (iroh::Endpoint, iroh::endpoint::Connection) {
    use svrngs_node::iroh::{EndpointAddr, SecretKey};
    use tokio::io::AsyncBufReadExt;
    let me = iroh::endpoint::Builder::empty()
        .crypto_provider(svrngs_node::guest::crypto_provider())
        .secret_key(SecretKey::from_bytes(&signing(seed).to_bytes()))
        .bind()
        .await
        .unwrap();
    let mut to = EndpointAddr::new(world.a.endpoint().id());
    for mut sock in loopback_sockets(world.a.endpoint()) {
        // Dialled at `at` alone: a loopback of the other family left beside it won the race at times, judged away.
        match at {
            Some(ip) if ip.is_ipv4() != sock.is_ipv4() => continue,
            Some(ip) => sock.set_ip(ip),
            None => {}
        }
        to = to.with_ip_addr(sock);
    }
    let conn = me.connect(to, Alpn::Port.bytes()).await.unwrap();
    let (mut send, recv) = conn.open_bi().await.unwrap();
    send.write_all(format!("TCP {name}\n").as_bytes())
        .await
        .unwrap();
    let said = tokio::io::BufReader::new(recv).lines().next_line().await;
    assert_eq!(
        said.unwrap().as_deref(),
        Some("ok"),
        "{name} opens as a TCP port"
    );
    (me, conn)
}

/// A program's connection carried on its own stream, both halves.
type Stream = (
    iroh::endpoint::SendStream,
    tokio::io::BufReader<iroh::endpoint::RecvStream>,
);

/// One program's connection through a raw lend (door/tcp.rs `carry`): the door's first line, and the stream, open.
async fn use_raw(conn: &iroh::endpoint::Connection) -> (String, Stream) {
    use tokio::io::AsyncBufReadExt;
    let (mut send, recv) = conn.open_bi().await.unwrap();
    send.write_all(b"\n").await.unwrap();
    let (mut recv, mut said) = (tokio::io::BufReader::new(recv), String::new());
    recv.read_line(&mut said).await.unwrap();
    (said.trim().to_string(), (send, recv))
}

/// The same [`rules`] hold on a raw port as on a page: every way in asks the one check (door/mine.rs `ask`).
#[tokio::test]
async fn a_house_rule_narrows_a_raw_lend_as_it_does_a_page() {
    let world = World::new(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let mut origins = Vec::new();
    for name in ["films", "books"] {
        let (origin, _) = origins::head_origin().await;
        let body = serde_json::json!({ "port": origin.port(), "raw": "tcp", "kind": "k", "limit": 3, "groups": [NS] });
        world.lend(name, body);
        origins.push(origin);
    }
    let (b, d) = agreed(&world, &rules()).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let (bo, dee) = (
        raw_tcp(&world, (2, None), "books").await,
        raw_tcp(&world, (12, None), "books").await,
    );
    let (said, _) = use_raw(&dee.1).await;
    assert!(
        said.starts_with("Your group's rule lets only the members it names use books"),
        "{said}"
    );
    assert_eq!(use_raw(&bo.1).await.0, "ok");
    // Films, one at once by the house though Ada lends three: Bo's open connection fills it.
    let (bo, dee) = (
        raw_tcp(&world, (2, None), "films").await,
        raw_tcp(&world, (12, None), "films").await,
    );
    let (said, _held) = use_raw(&bo.1).await;
    assert_eq!(said, "ok");
    let (said, _) = use_raw(&dee.1).await;
    let house = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    assert_eq!(said, house);
}

/// A hole in Dee's chain may hide her yes, so the house opens nothing until it comes; then its rules hold.
#[tokio::test]
async fn a_house_missing_an_act_opens_nothing_until_it_arrives() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] });
    world.lend("books", body);
    let (b, d) = agreed(&world, &rules()).await;
    // Dee's yes to the room has not arrived: without it the house never agreed a room, and the lend fell to as lent.
    world.a.rail().ingest_all(NS, &b.ops).unwrap();
    world.a.rail().ingest_all(NS, &d.ops[1..]).unwrap();
    let (bo, dee) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(12, Alpn::Member).await,
    );
    for who in [bo, dee] {
        let shut = ask(who, "GET", "/lend/books/x", "").await;
        assert_eq!(kind(&shut).as_deref(), Some("closed"), "{}", shut.text);
        assert!(
            shut.text.contains("We're missing part of dee's record of Group rules, so books stays closed until it arrives."),
            "{}",
            shut.text
        );
    }
    world.a.rail().ingest_all(NS, &d.ops[..1]).unwrap();
    assert_eq!(ask(bo, "GET", "/lend/books/x", "").await.status, 200);
    let shut = ask(dee, "GET", "/lend/books/x", "").await;
    assert!(
        shut.text
            .contains("lets only the members it names use books"),
        "{}",
        shut.text
    );
}

/// Films, two at once, to the house (one through it) and the yard: each counts its own, and the words say whose is full.
#[tokio::test]
async fn a_house_counts_only_those_it_let_in_and_says_its_number_is_its_own() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body = serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 2, "groups": [NS, "yard"] });
    world.lend("films", body);
    let (b, d) = agreed(&world, &rules()[..1]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let (bo, dee, cy) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(12, Alpn::Member).await,
        world.as_key(3, Alpn::Member).await,
    );
    assert_eq!(ask(bo, "GET", "/lend/films/x", "").await.status, 200);
    let full = ask(dee, "GET", "/lend/films/x", "").await;
    assert_eq!(kind(&full).as_deref(), Some("full"), "{}", full.text);
    let house = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    assert!(full.text.contains(house), "{}", full.text);
    // Cy, let in by the yard, is not one of the house's: Bo's place doesn't stop him, and he fills the lender's two.
    assert_eq!(ask(cy, "GET", "/lend/films/x", "").await.status, 200);
    let full = ask(dee, "GET", "/lend/films/x", "").await;
    let lender = "lent to 2 people at once, and 2 are using it now: try again when one stops. That number is the choice of the person who lends it";
    assert!(full.text.contains(lender), "{}", full.text);
}

/// Films, five at once; the house two. Bo on Ada's Wi-Fi and Dee away fill it, Cy (yard) gets in, Eve waits for three.
#[tokio::test]
async fn a_house_counts_its_own_on_the_lenders_wifi_and_away() {
    let Some(here) = unjudged::address() else {
        return;
    };
    let world = World::on_lan(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body = serde_json::json!({ "port": origin.port(), "raw": "tcp", "kind": "k", "limit": 5, "groups": [NS, "yard"] });
    world.lend("films", body);
    let two = serde_json::json!({ "lend": "films", "at_once": 2 });
    let (mut b, mut d) = agreed(&world, &[two]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    // Eve joins once the house agreed two: four of them now, so three is most.
    world.let_in(NS, 13, "eve");
    let bo = raw_tcp(&world, (2, Some(here.into())), "films").await;
    let (said, _bo) = use_raw(&bo.1).await;
    assert_eq!(said, "ok", "Bo, on Ada's Wi-Fi");
    let dee = raw_tcp(&world, (12, None), "films").await;
    let (said, _dee) = use_raw(&dee.1).await;
    assert_eq!(said, "ok", "Dee, away");
    let cy = raw_tcp(&world, (3, None), "films").await;
    let (said, _cy) = use_raw(&cy.1).await;
    assert_eq!(said, "ok", "Cy, through the yard, isn't one of the house's");
    let eve = raw_tcp(&world, (13, None), "films").await;
    let (said, _) = use_raw(&eve.1).await;
    let full = "Both films places for your group are taken. Try again later, or suggest a change in Group rules.";
    assert_eq!(said, full);
    // Bo, Dee and Eve agree three in place of two, a second after all A holds.
    let held = world.a.rail().admission(NS).unwrap();
    let t = wire_ops(&held).iter().map(|o| o.ts_unix).max().unwrap();
    let old = b.rules[0].clone();
    let three = b.propose(
        serde_json::json!({ "lend": "films", "at_once": 3 }),
        Some(&old),
        t + 1,
    );
    let mut e = Writer::new(13);
    d.yes(&three, t + 2);
    e.yes(&three, t + 2);
    while unix_now() <= t + 2 {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for w in [&b, &d, &e] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let (said, _eve) = use_raw(&eve.1).await;
    assert_eq!(said, "ok", "Eve, once the house agrees three");
}

/// House B, the terrace: Ada, Bo and Cy; Bo, on her one key, stands in both houses.
const B: &str = "terrace";
/// The page's words for each films limit (apps/canon/index.js `words`).
const ONE: &str = "Films: at most 1 at once and everyone in your house may open it.";
const TWO: &str = "Films: at most 2 at once and everyone in your house may open it.";
const THREE: &str = "Films: at most 3 at once and everyone in your house may open it.";

/// How many people A's own number counts on films now, as its list says (door.rs `lends`): none at A's home.
async fn using(world: &World) -> u64 {
    let at = world.as_key(12, Alpn::Member).await;
    let reply = ask(at, "GET", "/lends", "x-svrngs-version: 5\r\n").await;
    let body = reply.text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let doc: serde_json::Value = serde_json::from_str(body).expect(&reply.text);
    let films = doc["lends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "films");
    films.expect(&reply.text)["using"].as_u64().unwrap()
}

/// Dee's and Eve's yes, at `t`, to Bo's proposal `rule`: three of four with hers; then wait until A's clock passes `t`.
async fn most_agree((d, e): (&mut Writer, &mut Writer), rule: &str, t: i64) {
    d.yes(rule, t);
    e.yes(rule, t);
    while unix_now() <= t {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The second after every entry A holds of `ns`.
pub(super) fn after_held(world: &World, ns: &str) -> i64 {
    let held = world.a.rail().admission(ns).unwrap();
    wire_ops(&held).iter().map(|o| o.ts_unix).max().unwrap() + 1
}

/// Film night at the door (svrn-docs HOUSE_ACCESS_WORK story 1): two, three, back to two, a restart, the old three replayed.
#[tokio::test]
async fn film_night() {
    common::traced();
    let Some(here) = unjudged::address() else {
        return;
    };
    let world = World::on_lan(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(1)));
        let keys = |ks: &[u8]| ks.iter().map(|k| actor_of(&signing(*k))).collect();
        let people = [("ada", keys(&[1])), ("bo", keys(&[2])), ("cy", keys(&[3]))];
        let people = people
            .into_iter()
            .map(|(p, k)| (Person::parse(p).unwrap(), k));
        rail.set_seed(B, &Roster::new(people.collect())).unwrap();
    })
    .await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body = serde_json::json!({ "port": origin.port(), "raw": "tcp", "kind": "k", "limit": 5, "groups": [NS, B] });
    world.lend("films", body);
    let two = serde_json::json!({ "lend": "films", "at_once": 2 });
    let (mut b, mut d) = agreed_in(&world, (NS, 2, 12), &[(two.clone(), TWO)]).await;
    let one = serde_json::json!({ "lend": "films", "at_once": 1 });
    let (tb, tc) = agreed_in(&world, (B, 2, 3), &[(one, ONE)]).await;
    for (ns, w) in [(NS, &b), (NS, &d), (B, &tb), (B, &tc)] {
        world.a.rail().ingest_all(ns, &w.ops).unwrap();
    }
    // Eve joins once the house agreed two: four of them now, so three is most.
    world.let_in(NS, 13, "eve");
    let mut e = Writer::new(13);
    let both = "Both films places for your group are taken. Try again later, or suggest a change in Group rules.";

    // 1. Two places: Bo on Ada's Wi-Fi and Dee away take them, Eve is refused in the house's words, Cy (terrace) gets in.
    tracing::info!(target: "film_night", "1: the house agreed two, the terrace one; Bo at home, Dee away, Eve, then Cy");
    let bo = raw_tcp(&world, (2, Some(here.into())), "films").await;
    let (said, bo_use) = use_raw(&bo.1).await;
    assert_eq!(said, "ok", "Bo, on Ada's Wi-Fi");
    let dee = raw_tcp(&world, (12, None), "films").await;
    let (said, dee_use) = use_raw(&dee.1).await;
    assert_eq!(said, "ok", "Dee, away");
    let eve = raw_tcp(&world, (13, None), "films").await;
    let (said, _) = use_raw(&eve.1).await;
    assert_eq!(said, both, "Eve, third through the house");
    let cy = raw_tcp(&world, (3, None), "films").await;
    let (said, cy_use) = use_raw(&cy.1).await;
    assert_eq!(
        said, "ok",
        "Cy, through the terrace, while the house is full"
    );
    assert_eq!(
        using(&world).await,
        2,
        "Ada's own number: Dee and Cy away, Bo at her home uncounted"
    );
    tracing::info!(target: "film_night", said = both, "1: Bo and Dee in, Eve refused, Cy in; Ada's number counts 2");

    // 2. The house supersedes two with three: once the door holds it, Eve is let in, and the terrace's Cy keeps his place.
    let t = after_held(&world, NS);
    let old = b.rules[0].clone();
    let three = b.propose_as(
        serde_json::json!({ "lend": "films", "at_once": 3 }),
        THREE,
        Some(&old),
        t,
    );
    most_agree((&mut d, &mut e), &three, t + 1).await;
    for w in [&b, &d, &e] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    tracing::info!(target: "film_night", three, "2: the house agreed three in place of two, held at the door");
    let (said, eve_use) = use_raw(&eve.1).await;
    assert_eq!(said, "ok", "Eve, once the house agrees three");
    assert_eq!(
        use_raw(&cy.1).await.0,
        "ok",
        "Cy, again: the terrace's place is still his"
    );
    assert_eq!(using(&world).await, 3, "Dee, Cy and Eve away");
    tracing::info!(target: "film_night", "2: Eve in at three; Cy's place unmoved; Ada's number counts 3");

    // 3. Everyone leaves; the house returns to two; Ada's computer restarts; the old three is presented again.
    drop((bo_use, dee_use, eve_use, cy_use));
    drop((bo, dee, eve, cy));
    // The three-place decision: Bo's rule, room and value, Dee's yes and Eve's.
    let lines = [(&b, b.ops.len() - 3), (&d, d.ops.len() - 1), (&e, 0)];
    let replayed: Vec<_> = lines
        .into_iter()
        .flat_map(|(w, from)| w.ops[from..].to_vec())
        .collect();
    let t = after_held(&world, NS);
    let back = b.propose_as(two, TWO, Some(&three), t);
    most_agree((&mut d, &mut e), &back, t + 1).await;
    for w in [&b, &d, &e] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    tracing::info!(target: "film_night", back, "3: everyone left; the house agreed two in place of three");
    let world = world.restarted(false).await;
    assert_eq!(using(&world).await, 0, "a restart holds no places");
    let held = wire_ops(&world.a.rail().admission(NS).unwrap()).len();
    let taken = world.a.rail().ingest_all(NS, &replayed).unwrap();
    let again = wire_ops(&world.a.rail().admission(NS).unwrap()).len();
    let once = "the old three's signed lines, presented again, are held once";
    assert_eq!((taken, again), (0, held), "{once}: {}", replayed.len());
    tracing::info!(target: "film_night", lines = replayed.len(), taken, held, "3: restarted; the three-place decision's lines presented again");
    let dee = raw_tcp(&world, (12, None), "films").await;
    let (said, _dee_use) = use_raw(&dee.1).await;
    assert_eq!(said, "ok", "Dee, away, after the restart");
    let eve = raw_tcp(&world, (13, None), "films").await;
    let (said, _eve_use) = use_raw(&eve.1).await;
    assert_eq!(said, "ok", "Eve, away, after the restart");
    // Bo, in both houses on one key: the house is full at two, so she comes in through the terrace and takes its place.
    let bo = raw_tcp(&world, (2, Some(here.into())), "films").await;
    let (said, _bo_use) = use_raw(&bo.1).await;
    assert_eq!(said, "ok", "Bo, on Ada's Wi-Fi, through the terrace");
    let one = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    let cy = raw_tcp(&world, (3, None), "films").await;
    let (said, _) = use_raw(&cy.1).await;
    assert_eq!(
        said, one,
        "Cy: Bo came in through the terrace, as the house held two though the old three was presented again"
    );
    assert_eq!(
        using(&world).await,
        2,
        "Dee and Eve away; Bo at Ada's home uncounted"
    );
    tracing::info!(target: "film_night", said = one, "3: Dee and Eve in at two; Bo in through the terrace, Cy refused there; Ada's number counts 2");

    // 4. Both houses full: Bo is refused, told each house's own rule; a place in one never counts for the other.
    let world = world.restarted(false).await;
    let mut held = Vec::new();
    for (key, who) in [(12, "Dee"), (13, "Eve"), (3, "Cy, through the terrace")] {
        let conn = raw_tcp(&world, (key, None), "films").await;
        let (said, used) = use_raw(&conn.1).await;
        assert_eq!(said, "ok", "{who}, after the second restart");
        held.push((conn, used));
    }
    let bo = raw_tcp(&world, (2, None), "films").await;
    let (said, _) = use_raw(&bo.1).await;
    let neither = format!(
        "None of your groups lets you use films now. Through {NS}: {both} Through {B}: {one}"
    );
    assert_eq!(said, neither, "Bo, both her houses full");
    assert_eq!(using(&world).await, 3, "Dee, Eve and Cy away");
    tracing::info!(target: "film_night", said = neither, "4: both houses full; Bo refused, each house's rule named");
}

/// Bo, in both houses, asks through the one her page chose: the full house refuses her, the terrace lets her in, a
/// house she isn't in, none.
#[tokio::test]
async fn a_member_of_two_houses_asks_through_the_one_her_page_chose() {
    common::traced();
    let world = World::on_wire(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(1)));
        let people = [("ada", 1), ("bo", 2), ("cy", 3)]
            .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&signing(k))]));
        rail.set_seed(B, &Roster::new(people.into_iter().collect()))
            .unwrap();
    })
    .await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 5, "groups": [NS, B] });
    world.lend("films", body);
    let one = serde_json::json!({ "lend": "films", "at_once": 1 });
    let (b, d) = agreed_in(&world, (NS, 2, 12), &[(one, ONE)]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let dee = ask(
        world.as_key(12, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!(
        dee.status, 200,
        "Dee takes the house's one place: {}",
        dee.text
    );
    let bo = world.as_key(2, Alpn::Member).await;
    let through = |house: &str| format!("x-svrngs-house: {house}\r\n");
    let chose_house = ask(bo, "GET", "/lend/films/x", &through(NS)).await;
    let full = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    assert_eq!(
        kind(&chose_house).as_deref(),
        Some("full"),
        "{}",
        chose_house.text
    );
    assert!(chose_house.text.contains(full), "{}", chose_house.text);
    let chose_other = ask(bo, "GET", "/lend/films/x", &through("yard")).await;
    let none = "films isn't shared with you through the group you chose.";
    assert!(chose_other.text.contains(none), "{}", chose_other.text);
    let chose_terrace = ask(bo, "GET", "/lend/films/x", &through(B)).await;
    assert_eq!(
        chose_terrace.status, 200,
        "through the terrace: {}",
        chose_terrace.text
    );
    let any = ask(bo, "GET", "/lend/films/x", "").await;
    assert_eq!(any.status, 200, "unchosen, through either: {}", any.text);
    tracing::info!(target: "film_night", "two houses: Bo refused through the full house she chose, in through the terrace");
}

/// Films, the house's alone, one at once: only one standing in it now gets in; a stranger is never answered, the rest told why.
#[tokio::test]
async fn a_house_lend_admits_only_those_standing_in_the_house_now() {
    common::traced();
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 5, "groups": [NS] });
    world.lend("films", body);
    let one = serde_json::json!({ "lend": "films", "at_once": 1 });
    let (b, d) = agreed_in(&world, (NS, 2, 12), &[(one, ONE)]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    // Fay joins once the house agreed one, and is cut.
    world.let_in(NS, 14, "fay");
    let cut = svrngs_node::Removal {
        person: Person::parse("fay").unwrap(),
        joined: None,
    };
    world.a.rail().commit(NS, &cut).unwrap().unwrap();
    let refused = |reply: &Reply, want: &str, words: &str| {
        assert_eq!(reply.status, 403, "{want}: {}", reply.text);
        assert_eq!(kind(reply).as_deref(), Some(want), "{}", reply.text);
        assert!(reply.text.contains(words), "{words}: {}", reply.text);
    };
    // A key no group held here vouches for is never answered: refused at the connection, before any words.
    let at = world.as_key(15, Alpn::Member).await;
    let request = "GET /lend/films/x HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";
    let stranger = on_wire::raw_held(at, request).await.map(|(head, _)| head);
    tracing::info!(target: "film_night", ?stranger, "members: a key no group holds, unanswered");
    let unsent = format!("{:?}", stranger.unwrap_err());
    assert_eq!(unsent, "NotAdmitted", "a stranger is told nothing");
    let fay = ask(
        world.as_key(14, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    tracing::info!(target: "film_night", status = fay.status, kind = ?kind(&fay), "members: Fay, cut from the house");
    refused(&fay, "removed", "You are no longer in this group");
    let cy = ask(
        world.as_key(3, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    tracing::info!(target: "film_night", status = cy.status, kind = ?kind(&cy), "members: Cy, of the yard, through the house");
    refused(&cy, "closed", "lends nothing to you");
    let dee = ask(
        world.as_key(12, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!(dee.status, 200, "Dee, standing in the house: {}", dee.text);
    // The house's rule governs it: Bo, a member too, waits on Dee's one place.
    let bo = ask(
        world.as_key(2, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    let house = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    assert!(bo.text.contains(house), "{}", bo.text);
    let ada = ask(
        world.as_key(1, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!(ada.status, 200, "Ada, whose lend it is: {}", ada.text);
    tracing::info!(target: "film_night", "members: Dee let in through the house; Ada her own");
}

/// A guest refused by the house's number is told it's their host's house, and to ask their host.
#[tokio::test]
async fn a_guest_refused_by_the_house_number_is_told_its_their_hosts_house() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] });
    world.lend("films", body);
    let (b, d) = agreed(&world, &rules()[..1]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    world.visit(&["films"]);
    let bo = world.as_key(2, Alpn::Member).await;
    assert_eq!(ask(bo, "GET", "/lend/films/x", "").await.status, 200);
    let (label, sam) = (world.label("films"), world.as_key(11, Alpn::Lend).await);
    let visit = pass(SAM, 11, &label, &[], unix_now() + 3600);
    let full = ask(sam, "GET", &format!("/lend/{label}/x"), &visit).await;
    assert_eq!(kind(&full).as_deref(), Some("full"), "{}", full.text);
    let host =
        "The one place your host's group has for films is taken. Try again later or ask your host.";
    assert!(full.text.contains(host), "{}", full.text);
    assert!(
        !full.text.contains("Group rules"),
        "a guest has no say there: {}",
        full.text
    );
}

/// Dee's yes and no to Bo's books rule at one place in her chain, either order: books waits, films stays open, and her
/// answer again settles nothing.
#[tokio::test]
async fn a_fork_in_a_members_answer_holds_only_what_it_decides_in_either_order() {
    for yes_first in [true, false] {
        let world = World::on_wire(|_| {}).await;
        world.let_in(NS, 12, "dee");
        for name in ["films", "books"] {
            let (origin, _) = origins::head_origin().await;
            world.lend(
                name,
                serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] }),
            );
        }
        let (mut b, mut d) = agreed(&world, &[]).await;
        let t = unix_now() + 1;
        let rule = b.propose(rules()[1].clone(), None, t);
        // A second after the rule: an answer dated at or before what it answers counts for nothing (eudoxia `fold`).
        let no = d.fork(&rule, t + 1);
        let yes = d.ops.pop().unwrap();
        d.ops.push(yes.clone());
        while unix_now() <= t + 1 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        world.a.rail().ingest_all(NS, &b.ops).unwrap();
        world
            .a
            .rail()
            .ingest_all(NS, &d.ops[..d.ops.len() - 1])
            .unwrap();
        let (first, second) = if yes_first { (yes, no) } else { (no, yes) };
        world.a.rail().ingest_all(NS, &[first]).unwrap();
        let dee = world.as_key(12, Alpn::Member).await;
        let before = ask(dee, "GET", "/lend/books/x", "").await;
        assert_eq!(
            before.status,
            if yes_first { 403 } else { 200 },
            "{}",
            before.text
        );
        world.a.rail().ingest_all(NS, &[second]).unwrap();
        let held = world.a.rail().admission(NS).unwrap();
        let forked =
            |g: &svrngs_core::RailGap| matches!(g, svrngs_core::RailGap::SequenceFork { .. });
        assert!(held.gaps().iter().any(forked), "{:?}", held.gaps());
        let shut = ask(dee, "GET", "/lend/books/x", "").await;
        assert_eq!(kind(&shut).as_deref(), Some("closed"), "{}", shut.text);
        assert!(shut.text.contains("We have two different versions of some of dee's Group rules answers, so books stays closed until the rest of your group's answers decide it either way."), "{}", shut.text);
        assert_eq!(
            ask(dee, "GET", "/lend/films/x", "").await.status,
            200,
            "films, which nothing decides"
        );
        d.yes(&rule, t + 2);
        while unix_now() <= t + 2 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        world.a.rail().ingest_all(NS, &d.ops).unwrap();
        let again = ask(dee, "GET", "/lend/books/x", "").await;
        let fresh = "a fresh answer is evidence, not a settlement";
        assert_eq!(
            kind(&again).as_deref(),
            Some("closed"),
            "{fresh}: {}",
            again.text
        );
    }
}

/// Bo in through the terrace; the full house agrees two: Bo stays there, Eve gets the new place, Cy waits. Planted:
/// no binding.
#[tokio::test]
async fn a_place_held_through_one_house_keeps_the_next_request_there() {
    common::traced();
    let world = World::on_wire(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(1)));
        let people = [("ada", 1), ("bo", 2), ("cy", 3)]
            .map(|(p, k)| (Person::parse(p).unwrap(), vec![actor_of(&signing(k))]));
        rail.set_seed(B, &Roster::new(people.into_iter().collect()))
            .unwrap();
    })
    .await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 5, "groups": [NS, B] });
    world.lend("films", body);
    let one = serde_json::json!({ "lend": "films", "at_once": 1 });
    let (mut b, mut d) = agreed_in(&world, (NS, 2, 12), &[(one.clone(), ONE)]).await;
    let (tb, tc) = agreed_in(&world, (B, 2, 3), &[(one, ONE)]).await;
    for (ns, w) in [(NS, &b), (NS, &d), (B, &tb), (B, &tc)] {
        world.a.rail().ingest_all(ns, &w.ops).unwrap();
    }
    world.let_in(NS, 13, "eve");
    let mut e = Writer::new(13);
    let (bo, dee, eve, cy) = (
        world.as_key(2, Alpn::Member).await,
        world.as_key(12, Alpn::Member).await,
        world.as_key(13, Alpn::Member).await,
        world.as_key(3, Alpn::Member).await,
    );
    assert_eq!(
        ask(dee, "GET", "/lend/films/x", "").await.status,
        200,
        "Dee takes the house's one place"
    );
    assert_eq!(
        ask(bo, "GET", "/lend/films/x", "").await.status,
        200,
        "Bo, through the terrace"
    );
    // The house agrees two in place of one: a place frees there while Bo holds the terrace's.
    let t = after_held(&world, NS);
    let old = b.rules[0].clone();
    let two = b.propose_as(
        serde_json::json!({ "lend": "films", "at_once": 2 }),
        TWO,
        Some(&old),
        t,
    );
    most_agree((&mut d, &mut e), &two, t + 1).await;
    for w in [&b, &d, &e] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    assert_eq!(
        ask(bo, "GET", "/lend/films/x", "").await.status,
        200,
        "Bo's next request"
    );
    let eve_in = ask(eve, "GET", "/lend/films/x", "").await;
    assert_eq!(
        eve_in.status, 200,
        "Eve takes the house's new place: {}",
        eve_in.text
    );
    let cy_in = ask(cy, "GET", "/lend/films/x", "").await;
    let one = "The one films place for your group is taken. Try again later, or suggest a change in Group rules.";
    assert!(
        cy_in.text.contains(one),
        "Cy waits on Bo's terrace place: {}",
        cy_in.text
    );
}

/// GET films under a rule of Dee alone, no guests: members and a verified guest judged; a listed key's pass is its own.
/// Planted: a guest skips it.
#[tokio::test]
async fn one_request_is_the_house_s_for_members_and_guests_and_a_listed_key_s_for_its_pass() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, heads) = origins::head_origin().await;
    let ring = serde_json::json!({ "key": actor_of(&signing(2)), "name": "Bo's ring", "longest": 120, "since": 1 });
    let body = serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 5, "groups": [NS], "keys": [ring] });
    world.lend("films", body);
    let only = serde_json::json!({ "lend": "films", "members": [actor_of(&signing(12))], "guests": false });
    let (b, d) = agreed_in(&world, (NS, 2, 12), &[(only, "A lend rule")]).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    world.visit(&["films"]);
    let label = world.label("films");
    let heard = || heads.lock().unwrap().len();
    let dee = ask(
        world.as_key(12, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!(
        (dee.status, heard()),
        (200, 1),
        "the permitted control: {}",
        dee.text
    );
    let bo = ask(
        world.as_key(2, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!((bo.status, heard()), (403, 1), "{}", bo.text);
    assert!(
        bo.text.contains("lets only the members it names"),
        "{}",
        bo.text
    );
    let visit = pass(SAM, 11, &label, &[], unix_now() + 3600);
    let path = format!("/lend/{label}/x");
    let sam = ask(world.as_key(11, Alpn::Lend).await, "GET", &path, &visit).await;
    assert_eq!((sam.status, heard()), (403, 1), "{}", sam.text);
    assert!(
        sam.text.contains("doesn't let guests use films"),
        "{}",
        sam.text
    );
    let ringed = pass(2, 20, &label, &[], unix_now() + 60);
    let nora = ask(world.as_key(20, Alpn::Lend).await, "GET", &path, &ringed).await;
    assert_eq!(
        (nora.status, heard()),
        (200, 2),
        "Bo's ring's pass, its own entry's: {}",
        nora.text
    );
    world.a.net().close().await;
}

/// The same entries taken in twice add nothing: no line, no gap, the same answer. Planted: ingestion keeping a line
/// already held.
#[tokio::test]
async fn the_same_entries_taken_in_twice_add_nothing() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    let body =
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 5, "groups": [NS] });
    world.lend("films", body);
    let one = serde_json::json!({ "lend": "films", "at_once": 1 });
    let (b, d) = agreed_in(&world, (NS, 2, 12), &[(one, ONE)]).await;
    let took: usize = [&b, &d]
        .map(|w| world.a.rail().ingest_all(NS, &w.ops).unwrap())
        .iter()
        .sum();
    assert_eq!(
        took,
        b.ops.len() + d.ops.len(),
        "the control: each line new once"
    );
    let held = world.a.rail().admission(NS).unwrap();
    let (lines, gaps) = (wire_ops(&held).len(), held.gaps().to_vec());
    let dee = ask(
        world.as_key(12, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    assert_eq!(dee.status, 200, "{}", dee.text);
    let again: usize = [&b, &d]
        .map(|w| world.a.rail().ingest_all(NS, &w.ops).unwrap())
        .iter()
        .sum();
    let held = world.a.rail().admission(NS).unwrap();
    assert_eq!(
        (again, wire_ops(&held).len(), held.gaps()),
        (0, lines, &gaps[..])
    );
    let bo = ask(
        world.as_key(2, Alpn::Member).await,
        "GET",
        "/lend/films/x",
        "",
    )
    .await;
    let one = "The one films place for your group is taken.";
    assert!(
        bo.text.contains(one),
        "the same rule, one place: {}",
        bo.text
    );
    world.a.net().close().await;
}

/// A place at home never spends the lender's one away place. Only the house can bound home and away together.
#[tokio::test]
async fn the_lenders_away_limit_is_never_a_house_vote() {
    let Some(here) = unjudged::address() else {
        return;
    };
    for places in [None, Some(1), Some(2)] {
        let world = World::on_lan(|_| {}).await;
        world.let_in(NS, 12, "dee");
        let (origin, _) = origins::head_origin().await;
        let body = serde_json::json!({ "port": origin.port(), "raw": "tcp", "kind": "k", "limit": 1, "groups": [NS, "yard"] });
        world.lend("films", body);
        let mut rule = serde_json::json!({ "lend": "films", "guests": false });
        if let Some(n) = places {
            rule["at_once"] = n.into();
        }
        let (b, d) = agreed(&world, &[rule]).await;
        for w in [&b, &d] {
            world.a.rail().ingest_all(NS, &w.ops).unwrap();
        }
        world.let_in(NS, 13, "eve");
        let bo = raw_tcp(&world, (2, Some(here.into())), "films").await;
        let (said, _bo) = use_raw(&bo.1).await;
        assert_eq!(said, "ok", "Bo, home");
        assert_eq!(using(&world).await, 0, "Bo holds no away place");
        let dee = raw_tcp(&world, (12, None), "films").await;
        let (said, _dee) = use_raw(&dee.1).await;
        if places == Some(1) {
            assert!(
                said.starts_with("The one films place for your group is taken"),
                "{said}"
            );
            eprintln!("house {places:?}: home then away: {said}");
            continue;
        }
        assert_eq!(said, "ok", "Dee, first away, house {places:?}");
        let eve = raw_tcp(&world, (13, Some(here.into())), "films").await;
        let (said, _eve) = use_raw(&eve.1).await;
        if places == Some(2) {
            assert!(
                said.starts_with("Both films places for your group are taken"),
                "{said}"
            );
        } else {
            assert_eq!(said, "ok", "Eve at home, no house limit");
        }
        eprintln!("house {places:?}: home then away, third at home: {said}");
    }
}

/// `from` copied whole to `to`, as a disk restored from an older copy holds it.
fn copied(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let at = to.join(e.file_name());
        match e.file_type().unwrap().is_dir() {
            true => copied(&e.path(), &at),
            false => drop(std::fs::copy(e.path(), at).unwrap()),
        }
    }
}

/// **A record rolled back while A is down never widens what A learned**: Dee held out as missing, never as lent.
/// Planted: learning not kept.
#[tokio::test]
async fn a_record_rolled_back_across_a_restart_never_reads_as_lent() {
    let world = World::on_wire(|_| {}).await;
    world.let_in(NS, 12, "dee");
    let (origin, _) = origins::head_origin().await;
    world.lend(
        "books",
        serde_json::json!({ "port": origin.port(), "kind": "k", "limit": 3, "groups": [NS] }),
    );
    let dee = world.as_key(12, Alpn::Member).await;
    assert_eq!(
        ask(dee, "GET", "/lend/books/x", "").await.status,
        200,
        "as lent"
    );
    let earlier = tempfile::tempdir().unwrap();
    let held_before = wire_ops(&world.a.rail().admission(NS).unwrap()).len();
    let rings = world.dir.path().join("rings").join(NS);
    copied(&rings, earlier.path());
    let (b, d) = agreed(&world, &rules()).await;
    for w in [&b, &d] {
        world.a.rail().ingest_all(NS, &w.ops).unwrap();
    }
    let shut = ask(dee, "GET", "/lend/books/x", "").await;
    assert!(
        shut.text.contains("lets only the members it names"),
        "{}",
        shut.text
    );
    let world = world
        .restarted_after(false, |dir| {
            let rings = dir.join("rings").join(NS);
            std::fs::remove_dir_all(&rings).unwrap();
            copied(earlier.path(), &rings);
        })
        .await;
    let held_now = wire_ops(&world.a.rail().admission(NS).unwrap()).len();
    assert_eq!(held_now, held_before, "rolled back to before the rules");
    let dee = world.as_key(12, Alpn::Member).await;
    let held = ask(dee, "GET", "/lend/books/x", "").await;
    assert_eq!(kind(&held).as_deref(), Some("closed"), "{}", held.text);
    assert!(held.text.contains("We're missing part of"), "{}", held.text);
    world.a.net().close().await;
}
