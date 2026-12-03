// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lender using their own lend, through the door (svrn-docs
//! rings/current/LENDER_HOLD.md §3.2-3.4): ada (A, key 1) lends `films`
//! to the house, where bo stands, and to Film Club's key; the yard's cy
//! is asked where it is lent there too. Who waits is decided by how the
//! door resolved the request, the lender's own person never waiting; what
//! a hold does is decided by the limit, a lock with none, one place of
//! more. With no hold she is counted, and never refused by her own limit.

use super::live::{cut, ends_within, opened};
use super::{actor_of, ask, kind, origins, pass, signing, unix_now, World, NS, SAM};
use std::time::Duration;
use svrngs_core::alpn::Alpn;
use svrngs_node::lend::{self, Back, LendName};

const FILM: u8 = 30;
/// Ada's other computer, her TV's, which stands in the house as her.
const TV: u8 = 33;

/// The house as A holds it, ada with her TV's key too, before A starts.
fn with_tv(dir: &std::path::Path) {
    let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(signing(1)));
    let keys = |k: &[u8]| k.iter().map(|k| actor_of(&signing(*k))).collect();
    let people = [("ada", keys(&[1, TV])), ("bo", keys(&[2, 6]))];
    let people = people
        .into_iter()
        .map(|(p, k)| (svrngs_node::Person::parse(p).unwrap(), k));
    rail.set_seed(NS, &svrngs_node::Roster::new(people.collect()))
        .unwrap();
}

/// A lending `films` from `port` to `groups`, with `limit` and Film Club's
/// key listed.
fn films(world: &World, port: u16, groups: &[&str], limit: Option<u16>) {
    let club = serde_json::json!({ "key": actor_of(&signing(FILM)), "name": "Film Club", "longest": 120, "since": 1 });
    let mut body =
        serde_json::json!({ "port": port, "kind": "k", "groups": groups, "keys": [club] });
    if let Some(limit) = limit {
        body["limit"] = limit.into();
    }
    world.lend("films", body);
}

/// Ada holds `films` until `back`, the hold begun `ago` seconds since.
fn hold(world: &World, back: Option<Back>, ago: i64) {
    let name = LendName::parse("films").unwrap();
    assert!(lend::keep_mine(world.dir.path(), &name, None, 0).unwrap());
    if back.is_some() {
        assert!(lend::keep_mine(world.dir.path(), &name, back, unix_now() - ago).unwrap());
    }
}

/// That `reply` waits on ada's hold, in her name.
fn waits(reply: &super::Reply, why: &str) {
    assert_eq!(reply.status, 503, "{why}: {}", reply.text);
    assert_eq!(kind(reply).as_deref(), Some("using"), "{why}");
    assert!(
        reply.text.contains("ada is using films"),
        "{why}: {}",
        reply.text
    );
}

/// **The lender's phone and TV still work while a friend's pass waits**
/// (LENDER_HOLD §3.2): held whole, ada's own pass on another key (her
/// phone) and her TV's computer, which stands as her, are answered (the
/// room on her own computer opens her lend as its own origin, never
/// waiting);
/// Film Club's borrow link, Sam's visit and bo wait, each told why; bo's
/// list says it is held, and so when its hold can't be read, which is a
/// fault, never shared; done, bo is answered again. Only the link is told
/// it still works (§3.6). Planted, each watched failing: `lenders_own`
/// answering yes to anyone (bo answered), the door letting a key's
/// request past the hold (Film Club answered), `mine::listed` leaving
/// out a hold it can't read, and the link's words told to every asker
/// (bo told "Your link still works").
#[tokio::test]
async fn the_lenders_phone_and_tv_still_work_while_a_friends_pass_waits() {
    let world = World::new(with_tv).await;
    let (origin, _) = origins::head_origin().await;
    films(&world, origin.port(), &[NS], None);
    world.visit(&["films"]);
    let label = world.label("films");
    let until = unix_now() + 3600;
    hold(&world, Some(Back::Done), 0);

    let phone = world.as_key(19, Alpn::Lend).await;
    let own = pass(1, 19, &label, &[], until);
    let reply = ask(phone, "GET", &format!("/lend/{label}/x"), &own).await;
    assert_eq!(reply.status, 200, "her phone: {}", reply.text);
    let tv = world.as_key(TV, Alpn::Member).await;
    assert_eq!(
        ask(tv, "GET", "/lend/films/x", "").await.status,
        200,
        "her TV"
    );

    let club = world.as_key(40, Alpn::Lend).await;
    let link = pass(FILM, 40, &label, &[], unix_now() + 60);
    let reply = ask(club, "GET", &format!("/lend/{label}/x"), &link).await;
    waits(&reply, "Film Club's link");
    assert!(
        reply.text.contains("Your link still works"),
        "{}",
        reply.text
    );
    let sam = world.as_key(11, Alpn::Lend).await;
    let visit = pass(SAM, 11, &label, &[], until);
    waits(
        &ask(sam, "GET", &format!("/lend/{label}/x"), &visit).await,
        "Sam's visit",
    );
    let bo = world.as_key(2, Alpn::Member).await;
    let reply = ask(bo, "GET", "/lend/films/x", "").await;
    waits(&reply, "bo");
    assert!(!reply.text.contains("link"), "a member: {}", reply.text);
    assert!(
        reply.text.contains(r#""back":"done""#),
        "its end, for a page: {}",
        reply.text
    );
    assert!(reply.text.contains("until they’re done"), "{}", reply.text);

    let told = |text: &str| {
        let body = text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
        let lends: serde_json::Value = serde_json::from_str(body).unwrap();
        lends["lends"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == "films")
            .cloned()
            .unwrap()
    };
    let films = told(
        &ask(bo, "GET", "/lends", "x-svrngs-version: 5\r\n")
            .await
            .text,
    );
    assert_eq!(
        films["mine"],
        serde_json::json!({ "back": "done", "held": "lock" }),
        "{films}"
    );
    assert_eq!(
        films.get("holds"),
        None,
        "what a hold would do is the lender's alone"
    );
    let kept = lend::mine_path(world.dir.path(), &LendName::parse("films").unwrap());
    std::fs::write(&kept, r#"{"from":1,"back":"done","why":1}"#).unwrap();
    let films = told(
        &ask(bo, "GET", "/lends", "x-svrngs-version: 5\r\n")
            .await
            .text,
    );
    assert_eq!(
        films["mine"],
        serde_json::json!({ "back": null, "held": "lock" }),
        "unreadable, listed: {films}"
    );
    assert_eq!(
        kind(&ask(bo, "GET", "/lend/films/x", "").await).as_deref(),
        Some("fault")
    );

    hold(&world, None, 0);
    assert_eq!(
        ask(bo, "GET", "/lend/films/x", "").await.status,
        200,
        "done, shared again"
    );
    world.a.endpoint().close().await;
}

/// **A held lend with no limit, or a limit of 1, is the lender's alone**
/// (LENDER_HOLD §3.3-3.4): a new request waits, told when it is back,
/// with `Retry-After`; an answer already open runs on while the hold is
/// young and is cut once [`WINDOW`] has passed since it began (the hold
/// written as begun 31 s ago, so no clock is waited on); the lender is let
/// in. Planted, watched failing: a limit of 2 on `films` (one place, so
/// bo is let in and nothing is cut).
#[tokio::test]
async fn a_held_lend_with_no_limit_or_a_limit_of_one_is_the_lenders_alone() {
    let world = World::new(with_tv).await;
    let (origin, _) = origins::streaming_origin().await;
    films(&world, origin.port(), &[NS], None);
    let bo = world.as_key(2, Alpn::Member).await;
    let mut open = opened(bo, "GET /lend/films/stream HTTP/1.1\r\n").await;

    hold(&world, Some(Back::At(unix_now() + 40 * 60)), 0);
    let reply = ask(bo, "GET", "/lend/films/x", "").await;
    waits(&reply, "bo, newly");
    assert!(
        reply.text.contains("back in about 40 minutes"),
        "{}",
        reply.text
    );
    assert!(
        reply.text.to_lowercase().contains("retry-after: "),
        "{}",
        reply.text
    );
    let young = ends_within(&mut open, Duration::from_secs(2)).await;
    assert_eq!(young, None, "work underway runs on while the hold is young");

    let began = std::time::Instant::now();
    hold(&world, Some(Back::Done), 31);
    // The claim is that it is cut; how soon is a reading against the sweep.
    cut(
        &mut open,
        began,
        "cut-past-the-hold-s-grace",
        Duration::from_secs(2),
    )
    .await;
    let tv = world.as_key(TV, Alpn::Member).await;
    assert_eq!(
        ask(tv, "GET", "/lend/films/x", "").await.status,
        200,
        "the lender"
    );
    world.a.endpoint().close().await;
}

/// **A held lend of more places keeps the lender one** (LENDER_HOLD §3.3):
/// lent to the house and the yard, two at once, bo is let in and cy, past
/// the one left, is told ada is using one place; bo's answer is never cut;
/// the lender is let in uncounted. Planted, watched failing: `Held::of`
/// giving a lock for 2 (bo refused).
#[tokio::test]
async fn a_held_lend_of_more_places_keeps_the_lender_one() {
    let world = World::new(with_tv).await;
    let (origin, _) = origins::streaming_origin().await;
    films(&world, origin.port(), &[NS, "yard"], Some(2));
    hold(&world, Some(Back::Done), 31);
    let bo = world.as_key(2, Alpn::Member).await;
    let mut open = opened(bo, "GET /lend/films/stream HTTP/1.1\r\n").await;
    let cy = world.as_key(3, Alpn::Member).await;
    let reply = ask(cy, "GET", "/lend/films/x", "").await;
    assert_eq!(reply.status, 503, "{}", reply.text);
    assert_eq!(kind(&reply).as_deref(), Some("full"));
    assert!(
        reply
            .text
            .contains("films is lent to 2 people at once. ada is using one place"),
        "{}",
        reply.text
    );
    let tv = world.as_key(TV, Alpn::Member).await;
    assert_eq!(
        ask(tv, "GET", "/lend/films/x", "").await.status,
        200,
        "the lender, uncounted"
    );
    let kept = ends_within(&mut open, Duration::from_secs(2)).await;
    assert_eq!(kept, None, "one place cuts nothing");
    world.a.endpoint().close().await;
}

/// **A lender is never refused by their own limit** (DESIGN §3, "Too many
/// at once"): `films` lent to one at once and no hold kept, bo has it open,
/// so cy is refused, one using it; ada's TV, away as they are, is answered
/// and counted, so cy is refused again, two using it. Planted, watched
/// failing: the door as it was, asking whose a request is only of a held
/// lend (her TV told 503 `full`).
#[tokio::test]
async fn a_lender_is_never_refused_by_their_own_limit() {
    let world = World::new(with_tv).await;
    let (origin, _) = origins::streaming_origin().await;
    films(&world, origin.port(), &[NS, "yard"], Some(1));
    let bo = world.as_key(2, Alpn::Member).await;
    let _open = opened(bo, "GET /lend/films/stream HTTP/1.1\r\n").await;
    let cy = world.as_key(3, Alpn::Member).await;
    let full = |using: u8| async move {
        let reply = ask(cy, "GET", "/lend/films/x", "").await;
        assert_eq!(kind(&reply).as_deref(), Some("full"), "{}", reply.text);
        let using = format!(r#""using":{using}"#);
        assert!(reply.text.contains(&using), "{using}: {}", reply.text);
    };
    full(1).await;
    let tv = world.as_key(TV, Alpn::Member).await;
    let reply = ask(tv, "GET", "/lend/films/x", "").await;
    assert_eq!(reply.status, 200, "the lender: {}", reply.text);
    full(2).await;
    world.a.endpoint().close().await;
}

/// **A use cut by the hold is told the hold's words** (LENDER_HOLD §3.4,
/// §3.6): bo's ask, let in and not yet answered, is cut once ada's lock
/// passes its grace, and told `using`, 503, that ada is using films, with
/// `Retry-After`, as a new ask would be; never `closed`, which is a
/// removal's. Planted, watched failing: the cut answered as before, 403
/// `closed`, "this is no longer lent to you".
#[tokio::test]
async fn a_use_cut_by_the_hold_is_told_the_holds_words() {
    let world = World::new(with_tv).await;
    let (origin, heads) = origins::streaming_origin().await;
    films(&world, origin.port(), &[NS], None);
    let bo = world.as_key(2, Alpn::Member).await;
    let asked = tokio::spawn(ask(bo, "GET", "/lend/films/silent", ""));
    // A hang guard: the ask reaches the service, its answer's head unsent.
    let reached = async {
        while !heads.lock().unwrap().iter().any(|h| h.contains("/silent")) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(super::timing::HANG_GUARD, reached)
        .await
        .expect("bo's ask reaches films");
    hold(&world, Some(Back::At(unix_now() + 40 * 60)), 31);
    let reply = tokio::time::timeout(super::timing::HANG_GUARD, asked)
        .await
        .expect("the cut is answered")
        .unwrap();
    waits(&reply, "bo, cut");
    assert!(
        reply.text.contains("back in about 40 minutes"),
        "{}",
        reply.text
    );
    assert!(
        reply.text.to_lowercase().contains("retry-after: "),
        "{}",
        reply.text
    );
    world.a.endpoint().close().await;
}
