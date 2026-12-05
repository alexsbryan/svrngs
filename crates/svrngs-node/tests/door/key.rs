// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend opened by a key its lender lists (DESIGN §3, "A lend opens only
//! to who its lender listed"): a pass that key signed, naming the lend as
//! its own app, opens it to the pass's holder, carried as nobody. A's
//! `shelf` lists Film Club's key and Waller Block's beside its group, the
//! house, and keeps a secret of its own; bo (key 2) stands in the house,
//! and a third entry lists bo's key too, so one signer is both a member and
//! a listed key. Nora, Mei and Kim stand in no group held here.
//!
//! The rules a listed key's pass is judged by are Eudoxia's
//! (`lend::vouch`, judged there rule by rule); here, that the door states
//! them truly, chooses the entry of the key that signed, and carries what
//! it lets in with none of the lender's credential and no person.

use super::live::{cut, ends_within, opened};
use super::{actor_of, ask, header_values, origins, pass, signing, unix_now, World, NS, SECRET};
use std::time::{Duration, Instant};
use svrngs_core::alpn::Alpn;
use svrngs_core::pass::{Label, Pass};
use svrngs_node::lend::{self, LendName};
use tokio::io::AsyncReadExt;

const FILM: u8 = 30;
const WALLER: u8 = 31;
/// A key no lend lists.
const OTHER: u8 = 32;
const NORA: u8 = 20;
const MEI: u8 = 21;
const KIM: u8 = 23;
const ELI: u8 = 22;
/// Bo's key in the house, listed by the shelf as well.
const BO: u8 = 2;

/// A, lending the streaming origin as `shelf` to the house and to the
/// keys of Film Club, Waller Block and bo, with its secret: the origin's
/// heads, and the shelf's label.
async fn lending_by_key() -> (World, std::sync::Arc<std::sync::Mutex<Vec<String>>>, Label) {
    let world = World::new(|_| {}).await;
    let (origin, heads) = origins::streaming_origin().await;
    let entry = |seed: u8, name: &str| serde_json::json!({ "key": actor_of(&signing(seed)), "name": name, "longest": 120, "since": 1 });
    world.lend(
        "shelf",
        serde_json::json!({ "port": origin.port(), "kind": "k", "refused": ["/Auth/Keys"], "groups": [NS],
            "sends": ["POST /v1/chat"],
            "keys": [entry(FILM, "Film Club"), entry(WALLER, "Waller Block"), entry(BO, "Bo's ring")] }),
    );
    world.secret("shelf", "authorization", SECRET);
    let label = world.label("shelf");
    (world, heads, label)
}

/// `by`'s pass to `holder` for `label` alone, lasting `secs`.
fn pass_for(by: u8, holder: u8, label: &Label, secs: i64) -> String {
    pass(by, holder, label, &[], unix_now() + secs)
}

/// What the door traced at debug since `heard` began, as text.
fn traced(heard: &super::common::Said) -> String {
    String::from_utf8_lossy(&heard.0.lock().unwrap()).into_owned()
}

/// The value of `name` in `head`, the values joined.
fn one(head: &str, name: &str) -> String {
    header_values(head, name).join(",")
}

/// Nothing in `head` tells the service who asks, nor hands it the lend's
/// secret: only the key that vouched, the ask's mark and the label.
fn told_nobody(head: &str, holder: u8) {
    for absent in [
        "x-svrngs-person",
        "x-svrngs-key",
        "x-svrngs-user",
        "x-svrngs-device",
        "x-svrngs-app",
        "x-svrngs-pages",
        "x-svrngs-pass",
        "x-svrngs-share",
        "authorization",
    ] {
        assert!(
            header_values(head, absent).is_empty(),
            "{absent} told: {head}"
        );
    }
    assert!(
        !head.contains("a-key-1234"),
        "the lend's secret told: {head}"
    );
    assert!(
        !head.contains(&actor_of(&signing(holder))),
        "the holder's key told: {head}"
    );
}

#[tokio::test]
async fn a_listed_key_s_pass_opens_the_lend_to_its_holder_as_nobody() {
    let (heard, _heard) = super::common::heard("door=debug");
    let (world, heads, label) = lending_by_key().await;
    let at = |key: u8| world.as_key(key, Alpn::Lend);
    let (nora, mei, kim) = (at(NORA).await, at(MEI).await, at(KIM).await);
    let chat = format!("/lend/{label}/v1/chat");
    let retry = "Idempotency-Key: r1\r\nX-Svrngs-Vouched: forged\r\nX-Svrngs-Person: forged\r\n";

    // Nora asks once under each key: the service is told which, and
    // nothing of her. The same retry under the other key is the same ask.
    for by in [FILM, WALLER] {
        let reply = ask(
            nora,
            "POST",
            &chat,
            &format!("{}{retry}", pass_for(by, NORA, &label, 60)),
        )
        .await;
        assert_eq!(reply.status, 200, "{}", reply.text);
    }
    let told = heads.lock().unwrap().clone();
    assert_eq!(told.len(), 2);
    assert_eq!(one(&told[0], "x-svrngs-vouched"), actor_of(&signing(FILM)));
    assert_eq!(
        one(&told[1], "x-svrngs-vouched"),
        actor_of(&signing(WALLER))
    );
    assert_eq!(one(&told[0], "x-svrngs-ask"), one(&told[1], "x-svrngs-ask"));
    assert_eq!(one(&told[0], "x-svrngs-ask").len(), 64);
    for head in &told {
        told_nobody(head, NORA);
        assert_eq!(one(head, "x-svrngs-label"), label.to_string());
    }
    eprintln!(
        "Nora, one ask under each key, told only {:?}",
        told[0]
            .lines()
            .filter(|l| l.to_ascii_lowercase().starts_with("x-svrngs"))
            .collect::<Vec<_>>()
    );

    // Mei's ask, the same retry id, is another ask; with no Idempotency-Key, no mark.
    let reply = ask(
        mei,
        "POST",
        &chat,
        &format!("{}{retry}", pass_for(FILM, MEI, &label, 60)),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let reply = ask(
        mei,
        "GET",
        &format!("/lend/{label}/x"),
        &pass_for(FILM, MEI, &label, 60),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let told = heads.lock().unwrap().clone();
    assert_ne!(one(&told[2], "x-svrngs-ask"), one(&told[0], "x-svrngs-ask"));
    assert!(
        header_values(&told[3], "x-svrngs-ask").is_empty(),
        "{}",
        told[3]
    );

    // A listed key's pass uses the lend as its group does: a write no
    // `sends:` row names, a send with a query and an upgrade each reach
    // the service, as nobody.
    let mei_s = pass_for(FILM, MEI, &label, 60);
    let upgrade = format!("{mei_s}Connection: Upgrade\r\nUpgrade: websocket\r\n");
    let let_in = [
        ("a write", "POST", format!("/lend/{label}/v1/other"), &mei_s),
        ("a send with a query", "POST", format!("{chat}?x=1"), &mei_s),
        ("an upgrade", "GET", format!("/lend/{label}/x"), &upgrade),
    ];
    for (what, method, path, headers) in let_in {
        let before = heads.lock().unwrap().len();
        let reply = ask(mei, method, &path, headers).await;
        let told = heads.lock().unwrap().clone();
        assert_eq!(told.len(), before + 1, "{what}: {}", reply.text);
        told_nobody(&told[before], MEI);
        let by = one(&told[before], "x-svrngs-vouched");
        assert_eq!(by, actor_of(&signing(FILM)), "{what}");
    }
    let started = heads.lock().unwrap().len();

    // Each of these reaches nothing.
    let other = world.label("booth");
    let wide = Pass::sign(
        &signing(FILM),
        &actor_of(&signing(MEI)),
        (other, vec![label.clone()]),
        unix_now() + 60,
    );
    let wide = format!("x-svrngs-pass: {}\r\n", wide.encode());
    let mei_s = pass_for(FILM, MEI, &label, 60);
    let link = Pass::sign(
        &signing(MEI),
        &actor_of(&signing(KIM)),
        (label.clone(), vec![]),
        unix_now() + 60,
    );
    let linked = format!("{mei_s}x-svrngs-link: {}\r\n", link.encode());
    let x = format!("/lend/{label}/x");
    let refused = [
        (
            "Kim replays Mei's pass",
            kim,
            "GET",
            x.clone(),
            mei_s.clone(),
            "unvouched",
        ),
        (
            "Kim with Mei's pass and her link to him",
            kim,
            "GET",
            x.clone(),
            linked.clone(),
            "unvouched",
        ),
        (
            "Mei's pass with a link",
            mei,
            "GET",
            x.clone(),
            linked,
            "unvouched",
        ),
        (
            "a pass from a key nobody lists",
            kim,
            "GET",
            x.clone(),
            pass_for(OTHER, KIM, &label, 60),
            "pass",
        ),
        (
            "no pass (a copied reference)",
            kim,
            "GET",
            x.clone(),
            String::new(),
            "pass",
        ),
        (
            "a pass for another app that reads this",
            mei,
            "GET",
            x.clone(),
            wide,
            "unvouched",
        ),
        (
            "a pass longer than the lender accepts",
            mei,
            "GET",
            x.clone(),
            pass_for(FILM, MEI, &label, 3600),
            "unvouched",
        ),
        (
            "a path the lend refuses",
            mei,
            "GET",
            format!("/lend/{label}/Auth/Keys"),
            mei_s.clone(),
            "path",
        ),
        (
            "its sign-in",
            mei,
            "GET",
            format!("/lend/{label}/.svrngs/oidc/authorize"),
            mei_s.clone(),
            "closed",
        ),
    ];
    // The words each says: what stopped and its fix. What its lender calls
    // a key is said only to a pass whose own rules hold.
    let shelf = "shelf is open only with a current pass; ask whoever gave you yours for a new one";
    let group = "shelf is not open to you here; open it again from your group's page, or ask whoever lent it to you";
    let longer = "shelf takes a pass from Film Club only if it ends within the longest its lender accepts, and this one ends later; ask them for one that ends sooner";
    let kept = "shelf is lent without /Auth/Keys";
    let sign_in = "shelf signs in with svrngs only the people of its lender's groups; sign in to it with an account its lender made you";
    for (what, at, method, path, headers, kind) in refused {
        let reply = ask(at, method, &path, &headers).await;
        assert_eq!(
            (reply.status, header_values(&reply.text, "x-svrngs-refused")),
            (403, vec![kind]),
            "{what}: {}",
            reply.text
        );
        let words = match what {
            "a pass from a key nobody lists" | "no pass (a copied reference)" => group,
            "a pass longer than the lender accepts" => longer,
            "a path the lend refuses" => kept,
            "its sign-in" => sign_in,
            _ => shelf,
        };
        assert!(reply.text.contains(words), "{what}: {}", reply.text);
        if words != longer {
            assert!(
                !reply.text.contains("Film Club"),
                "{what} names the key: {}",
                reply.text
            );
        }
        eprintln!("refused, {kind}: {what}");
    }
    // A pass whose signer no entry lists is judged as a group member's, said.
    let unlisted = format!("signer=\"{}\"", actor_of(&signing(OTHER)));
    let said = traced(&heard);
    let went =
        "the pass's signer is no key this lend lists, so the pass is judged as a group member's";
    assert!(
        said.lines()
            .any(|l| l.contains(&unlisted) && l.contains(went)),
        "no trace says a pass of an unlisted signer goes the group's way"
    );
    assert_eq!(
        heads.lock().unwrap().len(),
        started,
        "a refused request reached the service"
    );
    world.a.net().close().await;
}

#[tokio::test]
async fn a_group_s_request_is_carried_as_before_and_a_listed_member_s_pass_as_nobody() {
    let (world, heads, label) = lending_by_key().await;
    let bo = world.as_key(BO, Alpn::Member).await;
    let reply = ask(bo, "GET", "/lend/shelf/x", "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = heads.lock().unwrap().last().cloned().unwrap();
    assert_eq!(header_values(&head, "x-svrngs-person"), ["bo"], "{head}");
    assert_eq!(header_values(&head, "authorization"), [SECRET], "{head}");
    assert!(
        header_values(&head, "x-svrngs-vouched").is_empty(),
        "{head}"
    );

    // Bo's key signs Nora a pass: it is a listed key's, so she is let in
    // by that entry alone, as nobody, though its signer stands in the house.
    let nora = world.as_key(NORA, Alpn::Lend).await;
    let reply = ask(
        nora,
        "GET",
        &format!("/lend/{label}/x"),
        &pass_for(BO, NORA, &label, 60),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let head = heads.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        one(&head, "x-svrngs-vouched"),
        actor_of(&signing(BO)),
        "{head}"
    );
    told_nobody(&head, NORA);
    eprintln!(
        "bo as a member: told as bo, with the secret; bo's listed key's pass: told as nobody"
    );
    world.a.net().close().await;
}

/// A listed key's pass bounds when a request may start, not how long its
/// answer lasts. Mei's answer under Film Club's key, opened with a pass
/// that lapses in 2 s, still carries 5 s on; a new ask with that pass is
/// refused, lapsed; and the answer ends within 2 s of Film Club's key
/// being taken away, as `svrngs unshare --key` and Stop lending do.
///
/// Planted, each watched failing: the watch given the pass's time, so the
/// answer ended at the lapse; the watch answering "still let in" for a
/// listed key, so the answer outlived its key.
#[tokio::test]
async fn open_past_its_pass_s_end_and_cut_when_its_key_is_taken_away() {
    let (world, _, label) = lending_by_key().await;
    let mei = world.as_key(MEI, Alpn::Lend).await;
    let pass = pass_for(FILM, MEI, &label, 2);
    let head = format!("GET /lend/{label}/stream HTTP/1.1\r\n{pass}");
    let mut answer = opened(mei, &head).await;
    let ended = ends_within(&mut answer, Duration::from_secs(5)).await;
    eprintln!("a 2 s pass under an open answer: ended after {ended:?}, in 5 s");
    assert!(ended.is_none(), "cut {ended:?} after, at its pass's end");
    let again = world.as_key(MEI, Alpn::Lend).await;
    let reply = ask(again, "GET", &format!("/lend/{label}/x"), &pass).await;
    assert_eq!(
        (reply.status, header_values(&reply.text, "x-svrngs-refused")),
        (403, vec!["unvouched"]),
        "a new ask on the lapsed pass: {}",
        reply.text
    );
    let film_key = lend::Signer::parse(&actor_of(&signing(FILM))).unwrap();
    let name = LendName::parse("shelf").unwrap();
    let began = std::time::Instant::now();
    assert!(lend::mutate(
        world.dir.path(),
        &name,
        svrngs_node::events::By::Test,
        |l| l.terms.keys.retain(|k| k.key != film_key)
    )
    .unwrap());
    // Ended is the claim; how soon a reading against the door's 2 s.
    cut(
        &mut answer,
        began,
        "cut-key-taken-away",
        Duration::from_secs(2),
    )
    .await;
    world.a.net().close().await;
}

/// Reads `sock` until it has carried `text`, inside the hang guard: the
/// claim. How soon is a `TIMING` reading against `line` (common/timing.rs).
pub(super) async fn carries(sock: &mut tokio::net::TcpStream, text: &str, line: Duration) {
    let began = std::time::Instant::now();
    let mut seen = Vec::new();
    let read = async {
        let mut buf = [0u8; 256];
        while !String::from_utf8_lossy(&seen).contains(text) {
            let n = sock.read(&mut buf).await.unwrap();
            assert!(
                n > 0,
                "ended before {text:?}: {:?}",
                String::from_utf8_lossy(&seen)
            );
            seen.extend_from_slice(&buf[..n]);
        }
    };
    tokio::time::timeout(super::timing::HANG_GUARD, read)
        .await
        .unwrap_or_else(|_| panic!("{text:?} not carried within the hang guard"));
    super::timing::timing("carried", began.elapsed(), Some(line));
}

/// I6, C3's door half. Mei's answer under Film Club's key and Eli's under
/// Waller Block's are open on an origin that sends a chunk only when
/// released, so it always has output to give and an end read is a cut.
/// Film Club's key is taken away as `svrngs unshare --key` does and added
/// again as `svrngs trust` does, both inside one sweep: from the removal's
/// return on a monotonic clock, Mei's answer ends within 2 s, and Eli's
/// already-open answer carries a chunk released after the cut.
///
/// Planted, each watched failing: the arm answering "still let in"; the
/// watch comparing the key alone, not the entry.
#[tokio::test]
async fn cut_when_its_key_is_taken_away_and_not_revived_when_added_again() {
    let (heard, _heard) = super::common::heard("door=debug");
    let world = World::new(|_| {}).await;
    let origin = origins::released_origin().await;
    let entry = |seed: u8, name: &str| serde_json::json!({ "key": actor_of(&signing(seed)), "name": name, "longest": 120, "since": 1 });
    world.lend(
        "model",
        serde_json::json!({ "port": origin.addr.port(), "kind": "k", "groups": [],
            "keys": [entry(FILM, "Film Club"), entry(WALLER, "Waller Block")] }),
    );
    let label = world.label("model");
    let name = LendName::parse("model").unwrap();
    let (mei, eli) = (
        world.as_key(MEI, Alpn::Lend).await,
        world.as_key(ELI, Alpn::Lend).await,
    );
    let film_pass = pass_for(FILM, MEI, &label, 60);
    let stream = |pass: &str| format!("GET /lend/{label}/stream HTTP/1.1\r\n{pass}");
    let two = Duration::from_secs(2);

    let mut film = opened(mei, &stream(&film_pass)).await;
    let film_chunks = origin.stream(0).await;
    let mut waller = opened(eli, &stream(&pass_for(WALLER, ELI, &label, 60))).await;
    let waller_chunks = origin.stream(1).await;
    film_chunks.release();
    waller_chunks.release();
    carries(&mut film, "chunk 1\n", two).await;
    carries(&mut waller, "chunk 1\n", two).await;

    // Taken away, then added again inside one sweep.
    let film_key = lend::Signer::parse(&actor_of(&signing(FILM))).unwrap();
    assert!(lend::mutate(
        world.dir.path(),
        &name,
        svrngs_node::events::By::Test,
        |l| l.terms.keys.retain(|k| k.key != film_key)
    )
    .unwrap());
    let began = Instant::now();
    let again = lend::trust(
        world.dir.path(),
        &name,
        film_key.clone(),
        "Film Club".into(),
    );
    assert_eq!(again.unwrap(), lend::Trusting::Added);
    let added = began.elapsed();
    film_chunks.release();
    let from_removal = cut(&mut film, began, "cut-entry-taken-away", two).await;
    eprintln!("C3: Film Club's key taken away, added again {added:?} later; Mei's open answer ended {from_removal:?} from the removal's return");
    waller_chunks.release();
    carries(&mut waller, "chunk 2\n", two).await;
    eprintln!("C3: Waller Block's already-open answer carried chunk 2 after the cut");
    // The cut names its facts: neither removed, the entry it came under gone.
    assert!(
        traced(&heard).contains("facts=Some((false, false, false))"),
        "the cut does not say its entry is no longer listed"
    );

    // The key added again: Mei's pass from before counts again, for a new ask.
    let x = format!("/lend/{label}/x");
    let reply = ask(mei, "GET", &x, &film_pass).await;
    assert_eq!(reply.status, 200, "{}", reply.text);

    // Taken away for good: no new ask, on the connection held or a new one.
    assert!(lend::mutate(
        world.dir.path(),
        &name,
        svrngs_node::events::By::Test,
        |l| l.terms.keys.retain(|k| k.key != film_key)
    )
    .unwrap());
    for at in [mei, world.as_key(MEI, Alpn::Lend).await] {
        let reply = ask(at, "GET", &x, &film_pass).await;
        assert_eq!(
            (reply.status, header_values(&reply.text, "x-svrngs-refused")),
            (403, vec!["pass"]),
            "{}",
            reply.text
        );
        // No group page is hers: the fix names whoever lent it to her,
        // in words a member who never held a link's pass reads plainly.
        let words = "or ask whoever lent it to you";
        assert!(reply.text.contains(words), "{}", reply.text);
    }
    eprintln!("the key taken away: Mei's pass is refused, on the connection held and a new one");
    world.a.net().close().await;
}

/// Ron's key, in the house and listed by the lend as his ring's.
const RON: u8 = 14;

/// I8, removal wins on the key path. The lend lists Film Club's, Waller
/// Block's and Ron's keys; Ron and Mei stand in the house, which A holds.
/// Nora's answer under Ron's key, Mei's under Film Club's and Eli's under
/// Waller Block's are open. The house removes Ron and Mei: within the next
/// sweep the answer Ron signed for and the one Mei holds end, Eli's carries
/// on, and a new ask by Ron's pass or Mei's is refused while Film Club's
/// key still opens the lend to Nora.
///
/// Planted, watched failing: the removal fact not stated, at admission and
/// in the watch.
#[tokio::test]
async fn removed_signer_or_holder_by_a_group_held_here_is_refused_on_the_key_path() {
    let (heard, _heard) = super::common::heard("door=debug");
    let world = World::new(|_| {}).await;
    world.let_in(NS, RON, "ron");
    world.let_in(NS, MEI, "mei");
    let origin = origins::released_origin().await;
    let entry = |seed: u8, name: &str| serde_json::json!({ "key": actor_of(&signing(seed)), "name": name, "longest": 120, "since": 1 });
    world.lend(
        "model",
        serde_json::json!({ "port": origin.addr.port(), "kind": "k", "groups": [],
            "keys": [entry(FILM, "Film Club"), entry(WALLER, "Waller Block"), entry(RON, "Ron's ring")] }),
    );
    let label = world.label("model");
    let at = |key: u8| world.as_key(key, Alpn::Lend);
    let (nora, mei, eli) = (at(NORA).await, at(MEI).await, at(ELI).await);
    let stream = |pass: &str| format!("GET /lend/{label}/stream HTTP/1.1\r\n{pass}");
    let (rons, meis) = (
        pass_for(RON, NORA, &label, 60),
        pass_for(FILM, MEI, &label, 60),
    );
    let two = Duration::from_secs(2);

    let mut by_ron = opened(nora, &stream(&rons)).await;
    let by_ron_chunks = origin.stream(0).await;
    let mut to_mei = opened(mei, &stream(&meis)).await;
    let to_mei_chunks = origin.stream(1).await;
    let mut waller = opened(eli, &stream(&pass_for(WALLER, ELI, &label, 60))).await;
    let waller_chunks = origin.stream(2).await;
    for chunks in [&by_ron_chunks, &to_mei_chunks, &waller_chunks] {
        chunks.release();
    }
    for sock in [&mut by_ron, &mut to_mei, &mut waller] {
        carries(sock, "chunk 1\n", two).await;
    }

    for person in ["ron", "mei"] {
        let removal = svrngs_node::Removal {
            person: svrngs_node::Person::parse(person).unwrap(),
            joined: None,
        };
        world.a.rail().commit(NS, &removal).unwrap().unwrap();
    }
    let began = Instant::now();
    by_ron_chunks.release();
    to_mei_chunks.release();
    for (whose, sock) in [("ron-signed", &mut by_ron), ("mei-holds", &mut to_mei)] {
        cut(sock, began, &format!("cut-{whose}-removed"), two).await;
    }
    waller_chunks.release();
    carries(&mut waller, "chunk 2\n", two).await;
    eprintln!("I8: Waller Block's open answer carried chunk 2 after the removal");
    // Each cut names the fact that cut it: the signer removed, or the holder.
    let said = traced(&heard);
    for facts in [
        "facts=Some((true, false, true))",
        "facts=Some((false, true, true))",
    ] {
        assert!(said.contains(facts), "no cut traced {facts}");
    }

    let x = format!("/lend/{label}/x");
    for (whose, from, pass) in [
        ("Ron signed", at(NORA).await, &rons),
        ("Mei holds", at(MEI).await, &meis),
    ] {
        let reply = ask(from, "GET", &x, pass).await;
        assert_eq!(
            (reply.status, header_values(&reply.text, "x-svrngs-refused")),
            (403, vec!["unvouched"]),
            "a new ask by the pass {whose}: {}",
            reply.text
        );
        let ring = if pass == &rons {
            "Ron's ring"
        } else {
            "Film Club"
        };
        let words = format!("model is not open to you: a group on this computer removed you, or {ring}'s key, so no new pass opens it");
        assert!(reply.text.contains(&words), "{whose}: {}", reply.text);
    }
    let reply = ask(at(NORA).await, "GET", &x, &pass_for(FILM, NORA, &label, 60)).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    eprintln!("I8: new asks by the pass Ron signed and the pass Mei holds are refused; Film Club's still opens to Nora");
    world.a.net().close().await;
}

/// An origin that reads each request head and never answers it, holding
/// the connection: the heads it has, and a close of each said on `closed`.
async fn silent_origin() -> (
    u16,
    tokio::sync::mpsc::UnboundedReceiver<()>,
    tokio::sync::mpsc::UnboundedReceiver<()>,
) {
    let mut listener = origins::Listener::bind().await;
    let port = listener.local_addr().unwrap().port();
    let (head_tx, heads) = tokio::sync::mpsc::unbounded_channel();
    let (closed_tx, closed) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let (head_tx, closed_tx) = (head_tx.clone(), closed_tx.clone());
            tokio::spawn(async move {
                if origins::read_head(&mut sock).await.is_none() {
                    return;
                }
                let _ = head_tx.send(());
                let mut buf = [0u8; 256];
                while sock.read(&mut buf).await.is_ok_and(|n| n > 0) {}
                let _ = closed_tx.send(());
            });
        }
    });
    (port, heads, closed)
}

/// I5 and I6 before the service's head: a use is watched from admission,
/// not from the head. Mei's ask under Film Club's key reaches a service
/// that never answers it. Her pass lapsing ends nothing: the ask, begun in
/// time, still waits two seconds past the pass's end. Film Club's key is
/// taken away, and her ask is refused 403, how soon after the removal's
/// return a `TIMING` reading against the sweep and two seconds of slack,
/// and the door drops its connection to the service.
///
/// Planted, watched failing: `forward` awaiting the service's head alone.
#[tokio::test]
async fn ended_before_the_service_s_head_when_its_key_is_taken_away_not_when_its_pass_lapses() {
    let bound = Duration::from_secs(3);
    for lapses in [false, true] {
        let world = World::new(|_| {}).await;
        let (port, mut heads, mut closed) = silent_origin().await;
        let entry = |seed: u8, name: &str| serde_json::json!({ "key": actor_of(&signing(seed)), "name": name, "longest": 120, "since": 1 });
        world.lend(
            "model",
            serde_json::json!({ "port": port, "kind": "k", "groups": [], "sends": ["POST /v1/chat"],
                "keys": [entry(FILM, "Film Club"), entry(WALLER, "Waller Block")] }),
        );
        let label = world.label("model");
        let name = LendName::parse("model").unwrap();
        let mei = world.as_key(MEI, Alpn::Lend).await;
        let secs = if lapses { 2 } else { 60 };
        let ends = unix_now() + secs;
        let pass = pass_for(FILM, MEI, &label, secs);
        let asked = tokio::spawn(async move {
            ask(mei, "POST", &format!("/lend/{label}/v1/chat"), &pass).await
        });
        tokio::time::timeout(super::timing::HANG_GUARD, heads.recv())
            .await
            .expect("the service has the ask's head");
        let mut asked = asked;
        if lapses {
            // Two seconds past the pass's last second: the ask still waits.
            let past = Duration::from_secs((ends - unix_now()).max(0) as u64 + 2);
            let early = tokio::time::timeout(past, &mut asked).await;
            assert!(early.is_err(), "the ask ended at its pass's end");
        }
        let film_key = lend::Signer::parse(&actor_of(&signing(FILM))).unwrap();
        assert!(lend::mutate(
            world.dir.path(),
            &name,
            svrngs_node::events::By::Test,
            |l| l.terms.keys.retain(|k| k.key != film_key)
        )
        .unwrap());
        // Ended is the claim, inside the hang guard; how soon a reading
        // against the sweep and its slack (common/timing.rs).
        let began = Instant::now();
        let reply = tokio::time::timeout(super::timing::HANG_GUARD, asked)
            .await
            .unwrap_or_else(|_| {
                panic!("lapses {lapses}: the ask still waits past the hang guard, with no head from the service")
            })
            .unwrap();
        super::timing::timing("refused-before-head", began.elapsed(), Some(bound));
        assert_eq!(
            (reply.status, header_values(&reply.text, "x-svrngs-refused")),
            (403, vec!["closed"]),
            "{}",
            reply.text
        );
        assert!(
            reply.text.contains("no longer lent to you"),
            "{}",
            reply.text
        );
        tokio::time::timeout(super::timing::HANG_GUARD, closed.recv())
            .await
            .expect("the door drops its connection to the service");
        world.a.net().close().await;
    }
}
