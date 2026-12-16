// SPDX-License-Identifier: AGPL-3.0-or-later
//! The curator run at the door (HOUSE_ACCESS_WORK story 2): A and B keep featuring for a curator, Kim in both, a change
//! made as one by saying so.
use super::catalogue::{attest, featured, films, governed, post, with_tv, Catalogue, BO, IN_HOUSE};
use super::house::{after_held, agreed_in, Writer};
use super::{actor_of, kind, on_wire, pass, raw_to, signing, unix_now, Reply, World, NS, SAM};
use std::time::Duration;
use svrngs_core::alpn::Alpn;
use svrngs_node::door::governed::pause;

/// House A: an appointment takes effect once the house agrees it.
const A: &str = NS;
/// House B: once the person appointed accepts it too.
const B: &str = "trip";
/// A change asked through B, chosen by name.
const IN_B: &str = "x-svrngs-house: trip\r\n";
/// A change that says it is made as curator: the role taken up for that one command, which decide checks.
const AS_CURATOR: &str = "x-svrngs-role: curator\r\n";
/// Dee, a member of both houses, never appointed.
const DEE: u8 = 12;
const FEATURE: &str = "/ops/v1/feature";

fn days(n: i64) -> String {
    format!(r#"{{"days":{n}}}"#)
}

/// One house's House rules for films as Kim (Bo) and Dee write them: an office keeping featuring for its curator, and
/// Kim's appointment to it now.
struct Rules {
    ns: &'static str,
    kim: Writer,
    dee: Writer,
    office: String,
    appointed: String,
}

impl Rules {
    /// Most of house `ns` agree to keep featuring for a curator, appointments taking effect `takes_effect`, and appoint Kim.
    async fn appointed(world: &World, ns: &'static str, takes_effect: &str) -> Self {
        Self::taken_up(world, ns, (takes_effect, None)).await
    }

    /// As [`Rules::appointed`], the office's way of taking the role up `takes_up` where one is said.
    async fn taken_up(
        world: &World,
        ns: &'static str,
        (takes_effect, takes_up): (&str, Option<&str>),
    ) -> Self {
        let mut office = serde_json::json!({ "role": "curator", "operations": ["feature"], "takes_effect": takes_effect });
        if let Some(up) = takes_up {
            office["takes_up"] = up.into();
        }
        let office = serde_json::json!({ "lend": "films", "office": office });
        let text = "Films: only its curator may feature a film.";
        let (kim, dee) = agreed_in(world, (ns, BO, DEE), &[(office, text)]).await;
        let office = kim.rules[0].clone();
        let mut rules = Rules {
            ns,
            kim,
            dee,
            office,
            appointed: String::new(),
        };
        rules.held(world).await;
        rules.appoint(world).await;
        rules
    }

    /// Kim appointed curator afresh, by most of the house: the appointment's id.
    async fn appoint(&mut self, world: &World) -> String {
        let id = self.seat(world, BO).await;
        self.appointed = id.clone();
        id
    }

    /// The member signing with `seed` appointed curator, by most of the house: the appointment's id.
    async fn seat(&mut self, world: &World, seed: u8) -> String {
        let t = after_held(world, self.ns);
        let member = actor_of(&signing(seed));
        let value = serde_json::json!({ "lend": "films",
            "appoint": { "role": "curator", "member": member, "under": self.office } });
        let id = self.kim.propose(value, None, t);
        self.dee.yes(&id, t + 1);
        self.held(world).await;
        id
    }

    /// Kim accepts the appointment now, an entry of her own naming it: the entry as signed, to replay.
    async fn accept(&mut self, world: &World) -> svrngs_core::Op<svrngs_core::SignedOp> {
        let t = after_held(world, self.ns);
        let accepts =
            serde_json::json!({ "op": "svrngs.accepts/1", "appointment": self.appointed });
        self.kim.write(accepts, t);
        self.held(world).await;
        self.kim.ops.last().unwrap().clone()
    }

    /// The house takes Kim's appointment back, by most of it.
    async fn withdraw(&mut self, world: &World) {
        let t = after_held(world, self.ns);
        let back = serde_json::json!({ "op": "retract", "target": self.appointed });
        let id = self.kim.write(back, t);
        self.dee.yes(&id, t + 1);
        self.held(world).await;
    }

    /// The house's ceiling on featuring, `most` days, in place of `old` if any: the rule's id.
    async fn ceiling(&mut self, world: &World, most: i64, old: Option<&str>) -> String {
        let t = after_held(world, self.ns);
        let value = serde_json::json!({ "lend": "films",
            "ceiling": { "operation": "feature", "most": { "value": most, "unit": "days" } } });
        let id = self.kim.propose(value, old, t);
        self.dee.yes(&id, t + 1);
        self.held(world).await;
        id
    }

    /// The office replaced, by most of the house, with one keeping `operations`: the new office's id.
    async fn replace_office(&mut self, world: &World, operations: &[&str]) -> String {
        let t = after_held(world, self.ns);
        let value = serde_json::json!({ "lend": "films",
            "office": { "role": "curator", "operations": operations, "takes_effect": "on_decision" } });
        let id = self.kim.propose(value, Some(&self.office.clone()), t);
        self.dee.yes(&id, t + 1);
        self.office = id.clone();
        self.held(world).await;
        id
    }

    /// Every entry carried to A, and A's clock past the last.
    async fn held(&self, world: &World) {
        for w in [&self.kim, &self.dee] {
            world.a.rail().ingest_all(self.ns, &w.ops).unwrap();
        }
        let last = (self.kim.ops.iter().chain(&self.dee.ops))
            .map(|o| o.ts_unix)
            .max()
            .unwrap();
        while unix_now() <= last {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// A lending films through A and B, the catalogue behind it, Dee in both houses: the app.
async fn run(world: &World, max: i64) -> Catalogue {
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    films(world, app.port, &[A, B], max);
    world.let_in(A, DEE, "dee");
    world.let_in(B, DEE, "dee");
    app
}

/// `headers` with the change said to be made as curator.
fn as_curator(headers: &str) -> String {
    format!("{AS_CURATOR}{headers}")
}

/// The appointment a permit stood on, as the door attests it: decide's resolution of the role the change named.
fn stood_on(said: &serde_json::Value) -> serde_json::Value {
    said["rule"]["witness"][0]["seat"].clone()
}

/// `reply` refused before anything was sent, in words that say `words`.
fn refused(reply: &Reply, words: &str) -> serde_json::Value {
    assert_eq!(
        (reply.status, kind(reply).as_deref()),
        (403, Some("closed")),
        "{}",
        reply.text
    );
    assert!(reply.text.contains(words), "{words:?}: {}", reply.text);
    let said = attest(reply);
    assert_eq!(said["outcome"], "refused_before_sent", "{said}");
    assert_eq!(said["sent"], serde_json::Value::Null, "{said}");
    said
}

/// `reply` handed off through `house` and saved: what the app saved.
fn saved(reply: &Reply, house: &str) -> serde_json::Value {
    saved_as(reply, house).0
}

/// `reply` handed off through `house` and saved: what the app saved, and what the door attested.
fn saved_as(reply: &Reply, house: &str) -> (serde_json::Value, serde_json::Value) {
    assert_eq!(reply.status, 200, "{}", reply.text);
    let said = attest(reply);
    assert_eq!(
        (said["outcome"].as_str(), said["group"].as_str()),
        (Some("handed_off"), Some(house)),
        "{said}"
    );
    assert_eq!(said["rule"]["verdict"], "permitted", "{said}");
    // The one JSON object of the body, after the head whose attestation holds one too, however it was framed.
    let body = &reply.text[reply.text.find("\r\n\r\n").unwrap()..];
    let body = &body[body.find('{').unwrap()..=body.rfind('}').unwrap()];
    let featured = serde_json::from_str::<serde_json::Value>(body).unwrap()["featured"].clone();
    (featured, said)
}

/// **Steps 1-2: Kim edits only with a change made as curator; in B, once she accepted too.** Planted: the role the
/// change names left off.
#[tokio::test]
async fn a_curator_changes_the_catalogue_only_with_a_change_made_as_curator() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let a = Rules::appointed(&world, A, "on_decision").await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let unnamed = post(kim, FEATURE, &days(1), IN_HOUSE).await;
    refused(
        &unnamed,
        "You're curator in your group, but this change doesn't say it's made as curator",
    );
    let waiting = post(kim, FEATURE, &days(1), &as_curator(IN_B)).await;
    refused(
        &waiting,
        "Your group is waiting for you to accept being curator",
    );
    let (_, said) = saved_as(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(
        stood_on(&said),
        a.appointed.as_str(),
        "stood on A's appointment: {said}"
    );
    assert_eq!(app.heard().len(), 1);
    let still = post(kim, FEATURE, &days(1), &as_curator(IN_B)).await;
    refused(
        &still,
        "Your group is waiting for you to accept being curator",
    );
    b.accept(&world).await;
    let accepted = post(kim, FEATURE, &days(1), IN_B).await;
    refused(&accepted, "this change doesn't say it's made as curator");
    assert_eq!(app.heard().len(), 1, "acceptance alone changes nothing");
    let (_, said) = saved_as(&post(kim, FEATURE, &days(1), &as_curator(IN_B)).await, B);
    assert_eq!(
        stood_on(&said),
        b.appointed.as_str(),
        "stood on B's appointment: {said}"
    );
    saved(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(app.heard().len(), 3, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **A house that chose "holding is enough" lets its curator's change in unnamed; another member still can't.** Planted:
/// holding never enough.
#[tokio::test]
async fn where_a_house_chose_holding_is_enough_an_unnamed_change_goes_in() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let a = Rules::taken_up(&world, A, ("on_decision", Some("holding"))).await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let (_, said) = saved_as(&post(kim, FEATURE, &days(1), IN_HOUSE).await, A);
    assert_eq!(stood_on(&said), a.appointed.as_str(), "{said}");
    saved(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    let dee = world.as_key(DEE, Alpn::Member).await;
    refused(
        &post(dee, FEATURE, &days(1), IN_HOUSE).await,
        "you're not curator",
    );
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **In two groups, a change names the group it is for: never chosen for her, whichever holds the role.** Planted: the
/// first group always.
#[tokio::test]
async fn a_change_names_its_group_when_she_stands_in_two() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let _a = Rules::appointed(&world, A, "on_decision").await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let unnamed =
        "films is shared with more than one of your groups: choose the group this change is for";
    let said = refused(&post(kim, FEATURE, &days(1), AS_CURATOR).await, unnamed);
    assert_eq!(
        said["group"],
        serde_json::Value::Null,
        "judged through no group: {said}"
    );
    saved(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    b.accept(&world).await;
    refused(&post(kim, FEATURE, &days(1), AS_CURATOR).await, unnamed);
    saved(&post(kim, FEATURE, &days(1), &as_curator(IN_B)).await, B);
    let dee = world.as_key(DEE, Alpn::Member).await;
    refused(&post(dee, FEATURE, &days(1), AS_CURATOR).await, unnamed);
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **Step 3: over the lower of B's and Ada's ceilings nothing is sent and its most is offered.** Planted: the most offered one less.
#[tokio::test]
async fn the_lower_of_the_house_s_and_the_lender_s_ceilings_binds_and_its_most_is_offered() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    b.accept(&world).await;
    let two = b.ceiling(&world, 2, None).await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    saved(&post(kim, FEATURE, &days(2), &in_b).await, B);
    let over = post(kim, FEATURE, &days(3), &in_b).await;
    let said = refused(
        &over,
        "Your group's rule lets its curator ask at most 2 days of films",
    );
    assert_eq!(said["allowed"], serde_json::json!({ "days": 2 }), "{said}");
    assert!(
        over.text
            .contains("2 days is allowed: send it again with 2"),
        "{}",
        over.text
    );
    b.ceiling(&world, 4, Some(&two)).await;
    let last = saved(&post(kim, FEATURE, &days(3), &in_b).await, B);
    let lender = post(kim, FEATURE, &days(4), &in_b).await;
    let said = refused(
        &lender,
        "Whoever lends films lets it take at most 3 days, and your group can't raise that",
    );
    assert_eq!(said["allowed"], serde_json::json!({ "days": 3 }), "{said}");
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    let dee = world.as_key(DEE, Alpn::Member).await;
    assert_eq!(
        featured(dee).await,
        last,
        "another reader sees the last change saved"
    );
    world.a.net().close().await;
}

/// Ada's own most binds at the next request under the declared 3; raised back, 3 goes in again. Planted: the group's
/// offer read at the top.
#[tokio::test]
async fn the_lenders_own_most_binds_at_the_next_request_and_raised_back_lets_more_in() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    b.accept(&world).await;
    let films = svrngs_node::lend::LendName::parse("films").unwrap();
    let most =
        |n| svrngs_node::lend::most(world.dir.path(), &films, ("feature", n, "days")).unwrap();
    assert_eq!(most(2), svrngs_node::lend::Most::Set);
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    saved(&post(kim, FEATURE, &days(2), &in_b).await, B);
    let over = post(kim, FEATURE, &days(3), &in_b).await;
    let said = refused(&over, "Whoever lends films lets it take at most 2 days");
    assert_eq!(said["allowed"], serde_json::json!({ "days": 2 }), "{said}");
    assert_eq!(
        most(3),
        svrngs_node::lend::Most::Set,
        "raised back within the declared 3"
    );
    saved(&post(kim, FEATURE, &days(3), &in_b).await, B);
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **Step 4: a withdrawal installed before the final check stops a paused change, and the next made as curator.**
/// Planted: no house asked at handoff.
#[tokio::test]
async fn a_withdrawal_stops_a_paused_change_and_the_next_in_the_open_session() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let _a = Rules::appointed(&world, A, "on_decision").await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    b.accept(&world).await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    let kept = saved(&post(kim, FEATURE, &days(2), &in_b).await, B);
    let mut paused = pause::before_handoff(world.dir.path(), "films");
    let asked =
        tokio::spawn(async move { post(kim, FEATURE, r#"{"days":1}"#, &as_curator(IN_B)).await });
    paused.reached().await;
    b.withdraw(&world).await;
    paused.resume();
    let reply = asked.await.unwrap();
    let said = refused(&reply, "Your group took back your appointment as curator");
    assert_eq!(
        said["group"], B,
        "judged through B, never through A: {said}"
    );
    let retry = post(kim, FEATURE, &days(1), &in_b).await;
    assert_eq!(refused(&retry, "You can still use films")["group"], B);
    let dee = world.as_key(DEE, Alpn::Member).await;
    refused(
        &post(dee, FEATURE, &days(1), &in_b).await,
        "nobody is curator now",
    );
    assert_eq!(
        featured(dee).await,
        kept,
        "the saved end date unchanged, and viewing works"
    );
    saved(
        &post(kim, FEATURE, &days(2), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **Step 4: a command held while B withdraws Kim, chooses her again and she accepts sends nothing; a fresh one
/// saves.** Planted: a check by name.
#[tokio::test]
async fn an_old_command_held_across_two_appointments_sends_nothing() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let _a = Rules::appointed(&world, A, "on_decision").await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    b.accept(&world).await;
    let first = b.appointed.clone();
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    let mut paused = pause::before_handoff(world.dir.path(), "films");
    let asked = tokio::spawn(async move { post(kim, FEATURE, &days(1), &as_curator(IN_B)).await });
    paused.reached().await;
    b.withdraw(&world).await;
    let second = b.appoint(&world).await;
    b.accept(&world).await;
    assert_ne!(first, second);
    // A stays usable while B's old command waits, and is never B's fallback.
    saved(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    paused.resume();
    let old = asked.await.unwrap();
    let said = refused(
        &old,
        "Your appointment as curator changed after this change was let in, so nothing was sent",
    );
    assert_eq!(said["group"], B, "judged through B alone: {said}");
    assert_eq!(
        app.heard().len(),
        1,
        "the old command reached nothing: {:?}",
        app.heard()
    );
    let (_, said) = saved_as(&post(kim, FEATURE, &days(1), &in_b).await, B);
    assert_eq!(
        stood_on(&said),
        second.as_str(),
        "the fresh command stands on the fresh appointment: {said}"
    );
    let heard = app.heard();
    assert_eq!(heard.len(), 2, "{heard:?}");
    assert_eq!(
        heard.iter().filter(|h| h["house"] == B).count(),
        1,
        "saved through B exactly once: {heard:?}"
    );
    world.a.net().close().await;
}

/// **Step 5: a replayed acceptance leaves B waiting; only a fresh one lets a change made as curator in.** Planted: taken
/// up while it waits.
#[tokio::test]
async fn a_fresh_appointment_needs_a_fresh_acceptance_however_the_old_is_replayed() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    let earlier = b.accept(&world).await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    saved(&post(kim, FEATURE, &days(1), &in_b).await, B);
    b.withdraw(&world).await;
    b.appoint(&world).await;
    world.a.rail().ingest_all(B, &[earlier]).unwrap();
    let waiting = post(kim, FEATURE, &days(1), &in_b).await;
    refused(
        &waiting,
        "Your group is waiting for you to accept being curator",
    );
    assert_eq!(app.heard().len(), 1, "nothing pending ran by itself");
    b.accept(&world).await;
    let unnamed = post(kim, FEATURE, &days(1), IN_B).await;
    refused(&unnamed, "this change doesn't say it's made as curator");
    let (now, said) = saved_as(&post(kim, FEATURE, &days(1), &in_b).await, B);
    assert_eq!(stood_on(&said), b.appointed.as_str(), "{said}");
    let dee = world.as_key(DEE, Alpn::Member).await;
    assert_eq!(
        featured(dee).await,
        now,
        "another reader sees it take effect"
    );
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}

/// **Mixed revisions never authorize (proof case 1)**: Kim's seat under A's office joined to B's permission sends
/// nothing. Planted: any office read.
#[tokio::test]
async fn an_appointment_from_one_revision_never_joins_another_s_permission() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut b = Rules::appointed(&world, B, "on_decision").await;
    b.replace_office(&world, &["list"]).await;
    // Revision A: curators keep `list` alone; Kim is appointed under the office it replaced, so under no office here.
    let kim = world.as_key(BO, Alpn::Member).await;
    let in_b = as_curator(IN_B);
    refused(
        &post(kim, FEATURE, &days(1), &in_b).await,
        "nothing was sent",
    );
    b.appoint(&world).await;
    let a = post(kim, FEATURE, &days(1), &in_b).await;
    refused(&a, "nothing was sent");
    // Revision B, in one decision: the office replaced by one that keeps `feature`; Kim's appointment is A's.
    b.replace_office(&world, &["feature"]).await;
    let mixed = post(kim, FEATURE, &days(1), &in_b).await;
    refused(
        &mixed,
        "Your group changed how its curator is chosen after you were appointed",
    );
    let unnamed = post(kim, FEATURE, &days(1), IN_B).await;
    refused(&unnamed, "nothing was sent");
    assert!(app.heard().is_empty(), "{:?}", app.heard());
    world.a.net().close().await;
}

/// The change POSTed to the lend by its label on the pass holders' protocol, `headers` added: a guest's or a listed key's.
async fn post_by_label(at: std::net::SocketAddr, label: &str, headers: &str) -> Reply {
    let body = days(1);
    let head = format!(
        "POST /lend/{label}{FEATURE} HTTP/1.1\r\nHost: local\r\nContent-Type: application/json\r\n"
    );
    let request = format!(
        "{head}{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    raw_to(at, request).await
}

/// **F3**: a curator's change by a listed key's pass, a guest or a member in no role leaves nothing at the app; Kim's,
/// one. Planted: a vouched key.
#[tokio::test]
async fn only_the_curator_s_change_reaches_the_app_whoever_else_names_the_role() {
    let world = World::on_wire(with_tv).await;
    let app = Catalogue::start().await;
    on_wire::forward(&world.a, app.port);
    let ring = serde_json::json!({ "key": actor_of(&signing(21)), "name": "Nora's ring", "longest": 120, "since": 1 });
    let body = serde_json::json!({ "port": app.port, "kind": "catalogue", "groups": [A], "governed": governed(3), "keys": [ring] });
    world.lend("films", body);
    world.let_in(A, DEE, "dee");
    let _a = Rules::appointed(&world, A, "on_decision").await;
    world.visit(&["films"]);
    let label = world.label("films");
    let curator = as_curator("");
    let nora = pass(21, 20, &label, &[], unix_now() + 60);
    let by_key = post_by_label(
        world.as_key(20, Alpn::Lend).await,
        label.as_str(),
        &format!("{nora}{curator}"),
    )
    .await;
    refused(&by_key, "A pass can't change films");
    assert!(
        app.heard().is_empty(),
        "a listed key's pass: {:?}",
        app.heard()
    );
    let visit = pass(SAM, 11, &label, &[], unix_now() + 3600);
    let guest = post_by_label(
        world.as_key(11, Alpn::Lend).await,
        label.as_str(),
        &format!("{visit}{curator}"),
    )
    .await;
    assert_eq!(guest.status, 403, "{}", guest.text);
    assert!(
        app.heard().is_empty(),
        "a guest on a visit: {:?}",
        app.heard()
    );
    let dee = world.as_key(DEE, Alpn::Member).await;
    refused(
        &post(dee, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        "you're not curator",
    );
    assert!(
        app.heard().is_empty(),
        "a member with no role: {:?}",
        app.heard()
    );
    let kim = world.as_key(BO, Alpn::Member).await;
    saved(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(
        app.heard().len(),
        1,
        "the permitted control: {:?}",
        app.heard()
    );
    world.a.net().close().await;
}

/// **F13**: last check, then a withdrawal, then the write: that one command reaches the app once, the next refused.
/// Planted: a retry after handoff.
#[tokio::test]
async fn a_withdrawal_after_the_last_check_lets_that_one_command_go_and_no_other() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut b = Rules::appointed(&world, B, "on_acceptance").await;
    b.accept(&world).await;
    let kim = world.as_key(BO, Alpn::Member).await;
    let mut paused = pause::after_check(world.dir.path(), "films");
    let asked = tokio::spawn(async move { post(kim, FEATURE, &days(1), &as_curator(IN_B)).await });
    paused.reached().await;
    // The last check passed and the command is marked handed; only now is the withdrawal taken in.
    b.withdraw(&world).await;
    assert!(app.heard().is_empty(), "nothing written before the release");
    paused.resume();
    let went = asked.await.unwrap();
    saved(&went, B);
    assert_eq!(
        app.heard().len(),
        1,
        "that one command, once: {:?}",
        app.heard()
    );
    let next = post(kim, FEATURE, &days(1), &as_curator(IN_B)).await;
    refused(&next, "Your group took back your appointment as curator");
    assert_eq!(
        app.heard().len(),
        1,
        "never sent again, the next refused: {:?}",
        app.heard()
    );
    world.a.net().close().await;
}

/// **Two hold one job**: Kim's command, held while she is reseated, sends nothing; Dee's on her own seat goes on.
/// Planted: the witness not compared.
#[tokio::test]
async fn of_two_holders_one_reseated_in_flight_sends_nothing_and_the_other_is_untouched() {
    let world = World::on_wire(with_tv).await;
    let app = run(&world, 3).await;
    let mut a = Rules::appointed(&world, A, "on_decision").await;
    let deed = a.seat(&world, DEE).await;
    let (kim, dee) = (
        world.as_key(BO, Alpn::Member).await,
        world.as_key(DEE, Alpn::Member).await,
    );
    let mut paused = pause::before_handoff(world.dir.path(), "films");
    let asked =
        tokio::spawn(async move { post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await });
    paused.reached().await;
    a.withdraw(&world).await;
    let again = a.appoint(&world).await;
    let (_, said) = saved_as(
        &post(dee, FEATURE, &days(2), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(
        stood_on(&said),
        deed.as_str(),
        "Dee on her own seat: {said}"
    );
    paused.resume();
    refused(
        &asked.await.unwrap(),
        "Your appointment as curator changed after this change was let in, so nothing was sent",
    );
    assert_eq!(app.heard().len(), 1, "Dee's alone: {:?}", app.heard());
    let (_, said) = saved_as(
        &post(kim, FEATURE, &days(1), &as_curator(IN_HOUSE)).await,
        A,
    );
    assert_eq!(stood_on(&said), again.as_str(), "the fresh seat: {said}");
    assert_eq!(app.heard().len(), 2, "{:?}", app.heard());
    world.a.net().close().await;
}
