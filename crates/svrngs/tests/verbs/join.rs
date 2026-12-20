//! Join by link, U2's bar (PLAN §4), on the wire: a link lets each joiner in once; closed, lapsed, forged or missigned
//! ones are refused naming no group.

use crate::made;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use svrngs::cli::{self, Printed, Refusal, Refused, Said, Unjudged, Verb};
use svrngs::group::{self, Seed};
use svrngs_node::iroh::{Alpn, RelayUrl, Unsent};
use svrngs_node::join as issuer;
use svrngs_node::link::{https_link, Link, Origin, Token, KEPT_WORDS};
use svrngs_node::node::{Node, Wire};
use svrngs_node::redeem::{
    ask as ask_issuer, redeem, AskRequest, Asked, RedeemError, RedeemRequest, Redeemed, REFUSAL,
};
use svrngs_node::{
    actor_of, derive_id, sign_message, Device, OpId, Person, RailAct, SigningKey,
    BROWSER_LINE_VERSION, LINK_LINE_VERSION,
};

use crate::node_common::heard;
use crate::{ask, computer, name, no_relay, Computer};

/// The lines a group's journal holds on disk, as written.
fn lines(node: &Node, group: &str) -> Vec<svrngs_node::Op<svrngs_node::SignedOp>> {
    let file = node
        .rail()
        .group_dir(group)
        .unwrap()
        .join("ring_oplog.jsonl");
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// Sam's computer makes the group house, as Sam: no page, no `--relay`.
async fn sams_house(sam: &Computer) -> (Seed, Printed) {
    made::new_group(&sam.node, name("house"), name("Sam"), None, &[])
        .await
        .expect("Sam makes house")
}

/// A printed client's link, parsed, after checking it dials Sam.
fn parsed(printed: &Printed, sam: &Node) -> Link {
    let link = Link::parse(&printed.client).expect("the printed link parses");
    assert_eq!(issuer::key(&link.token), sam.net().id());
    link
}

/// The id of the `Invite` in Sam's record naming `link`'s key.
fn invite_of(node: &Node, group: &str, link: &Link) -> OpId {
    let key = actor_of(&link.token.key());
    let ops = lines(node, group);
    ops.iter()
        .find(|op| matches!(&op.kind.act, RailAct::Invite { key: k, .. } if *k == key))
        .map(|op| derive_id(op, group))
        .expect("Sam's record names the link's key")
}

/// The ids Sam's record holds, each as its content derives it.
fn held(node: &Node, group: &str) -> BTreeSet<OpId> {
    let ops = lines(node, group);
    ops.iter().map(|op| derive_id(op, group)).collect()
}

/// The keys Sam's record names in an `Admit`, one entry per `Admit`.
fn admitted(node: &Node, group: &str) -> Vec<String> {
    let ops = lines(node, group);
    ops.into_iter()
        .filter_map(|op| match op.kind.act {
            RailAct::Admit { key, .. } => Some(key),
            _ => None,
        })
        .collect()
}

fn stands(node: &Node, group: &str, key: &SigningKey) -> bool {
    node.rail().standing(group).unwrap().names(&actor_of(key))
}

/// The issuer's answer to `link` presented by `who` on the wire, under
/// the `Invite` `invite` of `group`: its refusal's words, or what it did.
async fn present(
    who: &Computer,
    link: &Link,
    group: &str,
    invite: &OpId,
    person: &str,
) -> Result<Redeemed, String> {
    present_from(who, link, group, invite, person, Device::Computer).await
}

/// [`present`], the request naming `device` as what holds `who`'s key.
async fn present_from(
    who: &Computer,
    link: &Link,
    group: &str,
    invite: &OpId,
    person: &str,
    device: Device,
) -> Result<Redeemed, String> {
    let req = RedeemRequest::sign(
        &link.token.key(),
        &who.key,
        group,
        invite,
        &Person::parse(person).unwrap(),
        device,
    );
    send(who, link, &req).await
}

/// The issuer's answer to `req`, sent by `who` to `link`'s issuer.
async fn send(who: &Computer, link: &Link, req: &RedeemRequest) -> Result<Redeemed, String> {
    words(redeem(who.node.net(), issuer::addr(&link.token), req).await)
}

/// The issuer's answer to `who` asking what `link` is for.
async fn asks(who: &Computer, link: &Link) -> Result<Asked, String> {
    let req = AskRequest::sign(&link.token.key(), &who.key);
    words(ask_issuer(who.node.net(), issuer::addr(&link.token), &req).await)
}

/// An answer, or a refusal's words; never no answer.
fn words<T>(answer: Result<T, RedeemError>) -> Result<T, String> {
    match answer {
        Ok(r) => Ok(r),
        Err(RedeemError::Refused(words)) => Err(words),
        Err(other) => panic!("an answer, not {other}"),
    }
}

/// `svrngs join <raw>` parsed: the link the command would redeem.
fn typed(raw: &str) -> Link {
    let argv = ["svrngs", "join", raw].map(String::from);
    match cli::parse(argv).expect("join parses") {
        Verb::Join { link, .. } => *link,
        other => panic!("{other:?}"),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[tokio::test(flavor = "multi_thread")]
async fn three_people_open_one_link_and_each_is_let_in_once() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let mut said = vec![Said::Made {
        seed: seed.clone(),
        link: printed.clone(),
        beside: Vec::new(),
    }
    .to_string()];
    let link = parsed(&printed, &sam.node);
    let invite = invite_of(&sam.node, &group, &link);

    // ── Alex, Bo and Cy open Sam's one link: Alex as the client's link,
    // Bo on a page of the group's, Cy as the bare token.
    let token = link.token.encode();
    let page = Origin::parse("https://x.example/").unwrap();
    let forms = [
        (2u8, "Alex", printed.client.clone()),
        (3, "Bo", https_link(&page, &link.token)),
        (4, "Cy", token.clone()),
    ];
    let mut friends = Vec::new();
    for (n, who, raw) in forms {
        let friend = computer(&wire, n).await;
        let opened = typed(&raw);
        assert_eq!(
            opened.token, link.token,
            "{who}'s form carries the one token"
        );
        let started = Instant::now();
        let joined = made::join_group(&friend.node, &opened, &name(who))
            .await
            .unwrap_or_else(|e| panic!("{who} is let in: {e}"));
        let took = started.elapsed();
        eprintln!("join: {who} let in and synced once in {took:?} on loopback, from {raw}");
        assert_eq!(
            joined,
            Said::Joined {
                seed: seed.clone(),
                person: name(who)
            }
        );
        said.push(joined.to_string());
        assert!(
            stands(&sam.node, &group, &friend.key),
            "{who} stands at Sam's"
        );
        assert!(
            held(&sam.node, &group).is_subset(&held(&friend.node, &group)),
            "{who}'s copy holds everything Sam's held"
        );
        assert!(
            stands(&friend.node, &group, &friend.key),
            "{who}'s own copy of the register lets {who} in"
        );
        let dir = friend.node.rail().group_dir(&group).unwrap();
        let kept = svrngs_node::invite::kept_page(&dir).unwrap();
        assert_eq!(
            kept, opened.origin,
            "{who} keeps the origin of an https link, and none from another"
        );
        friends.push(friend);
    }
    let three: Vec<String> = friends.iter().map(|f| actor_of(&f.key)).collect();
    assert_eq!(admitted(&sam.node, &group), three, "one Admit each");

    // ── Alex opens it again: nothing new is written.
    let alex = &friends[0];
    assert_eq!(
        present(alex, &link, &group, &invite, "Alex").await,
        Ok(Redeemed::AlreadyIn)
    );
    let again = made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .unwrap();
    assert_eq!(again, Said::AlreadyIn(seed.clone()));
    said.push(again.to_string());
    assert_eq!(admitted(&sam.node, &group), three, "no second Admit");

    // ── Sam sends a new link: Dee, with the old one, is refused, Sam's computer taking no asks to join (0 days).
    assert_eq!(terms(&sam.node, 0, 5).await, 200);
    let (linked, printed2, _) = made::link_to(&sam.node, "house", None, false, &[])
        .await
        .unwrap();
    said.push(
        Said::Linked {
            seed: linked,
            link: printed2.clone(),
            device: None,
        }
        .to_string(),
    );
    let dee = computer(&wire, 5).await;
    let closed = present(&dee, &link, &group, &invite, "Dee").await;
    let refused = made::join_group(&dee.node, &link, &name("Dee")).await;
    assert!(
        matches!(refused, Err(Refusal::Refused(Refused::LinkRefused))),
        "Dee with the old link: {}",
        refused.map_or_else(|e| e.to_string(), |s| s.to_string())
    );
    assert!(!stands(&sam.node, &group, &dee.key));
    for f in &friends {
        assert!(
            stands(&sam.node, &group, &f.key),
            "the old link's three stay"
        );
    }

    // ── A link Sam never issued: asked about, and presented with Sam's
    // open Invite, Fay is refused.
    let open = parsed(&printed2, &sam.node);
    let open_invite = invite_of(&sam.node, &group, &open);
    let forged = Link {
        token: Token {
            secret: [0xF0; 16],
            ..open.token.clone()
        },
        origin: None,
    };
    let fay = computer(&wire, 7).await;
    let unasked = asks(&fay, &forged).await.map(|_| ());
    let never = present(&fay, &forged, &group, &open_invite, "Fay").await;
    assert!(matches!(
        made::join_group(&fay.node, &forged, &name("Fay")).await,
        Err(Refusal::Refused(Refused::LinkRefused))
    ));
    assert!(!stands(&sam.node, &group, &fay.key));

    // ── Sam's open link key, which every copy of the record shows in its
    // `Invite`, on a request another key signed: Gus is refused.
    let gus = computer(&wire, 8).await;
    let mut req = RedeemRequest::sign(
        &forged.token.key(),
        &gus.key,
        &group,
        &open_invite,
        &Person::parse("Gus").unwrap(),
        Device::Computer,
    );
    req.link = actor_of(&open.token.key());
    let unsigned = send(&gus, &open, &req).await;
    let mut asked = AskRequest::sign(&forged.token.key(), &gus.key);
    asked.link = actor_of(&open.token.key());
    let unsigned_ask =
        words(ask_issuer(gus.node.net(), issuer::addr(&open.token), &asked).await).map(|_| ());
    assert!(!stands(&sam.node, &group, &gus.key));

    // ── Sam's link, past its lapse: Eve is refused.
    let lapsed_link = Link {
        token: Token {
            secret: [0xE0; 16],
            ..open.token.clone()
        },
        origin: None,
    };
    let mint = svrngs_node::MintInvite {
        key: actor_of(&lapsed_link.token.key()),
        until: now() - 1,
        device_of: None,
    };
    let lapsed = sam
        .node
        .rail()
        .commit(&group, &mint)
        .unwrap()
        .unwrap()
        .lines()[0]
        .clone();
    let eve = computer(&wire, 6).await;
    let past = present(&eve, &lapsed_link, &group, &lapsed.id, "Eve").await;
    assert!(matches!(
        made::join_group(&eve.node, &lapsed_link, &name("Eve")).await,
        Err(Refusal::Refused(Refused::LinkRefused))
    ));
    assert!(!stands(&sam.node, &group, &eve.key));

    // ── One refusal, naming nothing.
    let unit = |a: &Result<Redeemed, String>| a.clone().map(|_| ());
    for (who, answer) in [
        ("Dee", unit(&closed)),
        ("Eve", unit(&past)),
        ("Fay", unit(&never)),
        ("Fay, asking", unasked),
        ("Gus", unit(&unsigned)),
        ("Gus, asking", unsigned_ask),
    ] {
        let words = answer.expect_err(&format!("{who} is refused"));
        assert_eq!(
            words,
            closed.clone().unwrap_err(),
            "{who}: the same refusal"
        );
        assert!(words.contains(REFUSAL), "{words}");
        assert!(
            !words.contains(&group) && !words.contains(&group[..8]) && !words.contains("house"),
            "{who}'s refusal names the group: {words}"
        );
    }
    assert_eq!(admitted(&sam.node, &group), three, "nobody else let in");

    // ── A stranger on the members' protocol: closed, no answer.
    let stranger = axum::http::Request::post("/internal/ring/sync")
        .body(axum::body::Body::from("{}"))
        .unwrap();
    let answer = wire
        .ask_as(&dee.key, &sam.node.net().id(), Alpn::Member, stranger)
        .await;
    assert!(
        matches!(answer, Err(Unsent::NotAdmitted)),
        "a stranger must get no answer on the members' protocol, got {:?}",
        answer.map(|r| r.status())
    );

    // ── Nothing printed says a word kept from people, the links included.
    let api = sam.node.api_addr();
    said.push(
        Said::Running {
            groups: vec![name("house")],
            older: vec![name("pier")],
            api,
            lends: Default::default(),
        }
        .to_string(),
    );
    said.push(
        Said::Running {
            groups: Vec::new(),
            older: Vec::new(),
            api,
            lends: Default::default(),
        }
        .to_string(),
    );
    for r in [
        Refusal::Refused(Refused::NoNameToJoin),
        Refusal::Refused(Refused::LinkRefused),
        Refusal::Unjudged(Unjudged::IssuerAway),
        Refusal::Unjudged(Unjudged::Offline),
    ] {
        said.push(r.to_string());
    }
    for line in &said {
        let lower = line.to_lowercase();
        for word in KEPT_WORDS {
            assert!(!lower.contains(word), "{line:?} says {word}");
        }
    }
}

/// A person's name is parsed at Sam's computer too (REVIEW_FINDINGS #23): a bad one is refused, naming no group, and
/// the record is unchanged.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_is_not_one_is_refused_and_nothing_is_written() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let link = parsed(&printed, &sam.node);
    let invite = invite_of(&sam.node, &group, &link);
    let file = sam
        .node
        .rail()
        .group_dir(&group)
        .unwrap()
        .join("ring_oplog.jsonl");
    let hal = computer(&wire, 9).await;
    for (bad, why) in [
        (String::new(), "cannot be empty"),
        ("x".repeat(10 * 1024), "at most 64 bytes"),
        ("\x1b[2J".to_string(), "control characters"),
    ] {
        let before = std::fs::read_to_string(&file).unwrap();
        let mut req = RedeemRequest::sign(
            &link.token.key(),
            &hal.key,
            &group,
            &invite,
            &Person::parse("Hal").unwrap(),
            Device::Computer,
        );
        // No `Person` holds the name, so the consent stays Hal's: the issuer
        // refuses the name before it reads a consent.
        req.person = bad.clone();
        req.sig = sign_message(&link.token.key(), &req.message());
        let answer = send(&hal, &link, &req).await;
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            before,
            "{bad:?}: Sam's record is unchanged, answered {answer:?}"
        );
        let words = answer.expect_err(&format!("{bad:?} is refused"));
        assert!(words.contains(why), "{bad:?}: {words}");
        assert!(
            !words.contains(&group[..8]) && !words.contains("house"),
            "{bad:?}'s refusal names the group: {words}"
        );
        assert!(!stands(&sam.node, &group, &hal.key));
    }

    let zoe = computer(&wire, 10).await;
    made::join_group(&zoe.node, &link, &name("Zoë Ann"))
        .await
        .expect("Zoë Ann is let in");
    assert!(stands(&sam.node, &group, &zoe.key));
    let ops = lines(&sam.node, &group);
    assert!(ops.iter().any(|op| matches!(&op.kind.act,
        RailAct::Admit { person, key, .. }
            if person.as_str() == "Zoë Ann" && *key == actor_of(&zoe.key))));
}

/// A name binds once (the charter's "The name"): joining as a name someone goes by is refused with how to join under
/// another, exit 1, record unchanged.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_someone_in_the_group_goes_by_is_refused_with_how_to_join() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let link = parsed(&printed, &sam.node);
    let file = sam
        .node
        .rail()
        .group_dir(&group)
        .unwrap()
        .join("ring_oplog.jsonl");
    let before = std::fs::read_to_string(&file).unwrap();
    let hal = computer(&wire, 9).await;
    let refused = made::join_group(&hal.node, &link, &name("sam"))
        .await
        .expect_err("a second sam is refused");
    let words = refused.to_string();
    assert!(
        matches!(&refused, Refusal::Refused(Refused::NameTaken { holder, .. }) if *holder == name("Sam")),
        "{refused:?}"
    );
    // How to add this computer as Sam, if it is Sam's (bash-devices (d)).
    assert!(
        words.contains("already goes by Sam")
            && words.contains("`svrngs link house --device`")
            && words.contains("--as <your name>"),
        "{words}"
    );
    assert_eq!(refused.exit_code(), 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    assert!(!stands(&sam.node, &group, &hal.key));
    made::join_group(&hal.node, &link, &name("Hal"))
        .await
        .expect("Hal is let in");
    assert!(stands(&sam.node, &group, &hal.key));
}

/// A link for Sam's devices (`svrngs link house --device`) lets another computer in as Sam, whatever name the command
/// would give.
#[tokio::test]
async fn another_computer_of_sams_joins_as_sam_by_a_link_for_sams_devices() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, _) = sams_house(&sam).await;
    let (_, printed, device) = made::link_to(&sam.node, "house", None, true, &[])
        .await
        .expect("Sam's computer makes a link for Sam's devices");
    assert_eq!(device.map(|p| p.to_string()), Some("Sam".to_string()));
    let link = parsed(&printed, &sam.node);
    let second = computer(&wire, 4).await;
    let joined = made::join_group(&second.node, &link, &name("whoever"))
        .await
        .expect("Sam's second computer is let in");
    assert_eq!(joined.to_string(), "You're in house, as Sam.\n");
    let group = seed.id();
    let standing = sam.node.rail().standing(&group).unwrap();
    let svrngs_node::register::Standing::Members(members) = standing else {
        panic!("house is held at Sam's")
    };
    let m = &members[&actor_of(&second.key)];
    assert_eq!(
        (m.person.as_str(), m.person_key.as_str()),
        ("Sam", actor_of(&sam.key).as_str()),
        "Sam's second computer is Sam, by Sam's first key"
    );
}

/// A browser redeeming a link for Sam's devices stands as Sam: one `Admit` naming a browser, by Sam's first key
/// (join_page.rs; page: enter.test.mjs).
#[tokio::test]
async fn a_browser_redeeming_a_link_for_sams_devices_stands_as_sam() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, _) = sams_house(&sam).await;
    let group = seed.id();
    let (_, printed, _) = made::link_to(&sam.node, "house", None, true, &[])
        .await
        .expect("Sam's computer makes a link for Sam's devices");
    let link = parsed(&printed, &sam.node);
    let invite = invite_of(&sam.node, &group, &link);
    let phone = computer(&wire, 13).await;
    let answer = present_from(&phone, &link, &group, &invite, "Pia", Device::Browser).await;
    assert!(matches!(answer, Ok(Redeemed::Admitted(_))), "{answer:?}");
    let phones = actor_of(&phone.key);
    let devices: Vec<_> = (lines(&sam.node, &group).into_iter())
        .filter_map(|op| match op.kind.act {
            RailAct::Admit { key, invite, .. } if key == phones => Some(invite.map(|i| i.device)),
            _ => None,
        })
        .collect();
    assert_eq!(
        devices,
        [Some(Device::Browser)],
        "one Admit of the phone's key"
    );
    let standing = sam.node.rail().standing(&group).unwrap();
    let svrngs_node::register::Standing::Members(members) = standing else {
        panic!("house is held at Sam's")
    };
    let m = &members[&phones];
    assert_eq!(
        (m.person.as_str(), m.person_key.as_str()),
        ("Sam", actor_of(&sam.key).as_str()),
        "the phone is Sam's, by Sam's first key"
    );
}

/// The redeem route writes the device kind the request names (DESIGN §3 "Joining", call 2). Watched failing with it
/// writing a computer whatever named.
#[tokio::test(flavor = "multi_thread")]
async fn the_redeem_route_writes_the_device_the_request_names() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let link = parsed(&printed, &sam.node);
    let invite = invite_of(&sam.node, &group, &link);
    for (n, who, device, version) in [
        (11u8, "Pia", Device::Browser, BROWSER_LINE_VERSION),
        (12, "Quin", Device::Computer, LINK_LINE_VERSION),
    ] {
        let joiner = computer(&wire, n).await;
        let answer = present_from(&joiner, &link, &group, &invite, who, device).await;
        assert!(
            matches!(answer, Ok(Redeemed::Admitted(_))),
            "{who}: {answer:?}"
        );
        let admits: Vec<_> = lines(&sam.node, &group)
            .into_iter()
            .filter(|op| matches!(&op.kind.act, RailAct::Admit { key, .. } if *key == actor_of(&joiner.key)))
            .collect();
        assert_eq!(admits.len(), 1, "{who}: one Admit");
        let RailAct::Admit {
            invite: Some(redeemed),
            ..
        } = &admits[0].kind.act
        else {
            panic!("{who}: an Admit redeeming the link, not {:?}", admits[0])
        };
        assert_eq!(
            (
                redeemed.device,
                svrngs_node::Journaled::line_version(&admits[0].kind)
            ),
            (device, version),
            "{who}: the Admit names what the request named"
        );
        let register = sam
            .node
            .rail()
            .admission(&group)
            .unwrap()
            .membership()
            .clone();
        assert_eq!(
            register.device(&actor_of(&joiner.key)),
            Some(device),
            "{who}"
        );
    }
}

/// How soon a newcomer lists the lends; on a paused clock 5 s is an order, not a rate (svrn-docs
/// rings/demo/runs/first-minute/2026-10-12/README.md).
const HEARD_WITHIN: Duration = Duration::from_secs(5);

/// A newcomer is heard by the group at once, before any 60 s timed round (Demo C dry run, finding 8). Watched failing:
/// the redeem route woke no round.
#[tokio::test(start_paused = true)]
async fn a_newcomer_lists_what_every_computer_lends_within_seconds() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (house, printed) = sams_house(&sam).await;
    let link = parsed(&printed, &sam.node);
    let ana = computer(&wire, 2).await;
    made::join_group(&ana.node, &link, &name("ana"))
        .await
        .expect("Ana is let in");
    let lends = svrngs_node::lend::lends_dir(ana.dir.path());
    std::fs::create_dir_all(&lends).unwrap();
    let music = serde_json::json!({ "port": 4533, "kind": "navidrome", "limit": 3, "groups": [house.id()] });
    std::fs::write(
        lends.join("music.json"),
        svrngs_node::node::approving(&music),
    )
    .unwrap();
    let alex = computer(&wire, 3).await;
    made::join_group(&alex.node, &link, &name("alex"))
        .await
        .expect("Alex is let in");
    let started = tokio::time::Instant::now();
    loop {
        let lends = alex.node.lends().await;
        if lends.lent.iter().any(|l| l.person.as_str() == "ana") {
            eprintln!(
                "Alex lists Ana's lend {:?} after being let in",
                started.elapsed()
            );
            break;
        }
        assert!(
            started.elapsed() < HEARD_WITHIN,
            "Alex's computer lists no lend of Ana's {:?} after being let in: {lends:?}",
            started.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A member's later link opens the page the founder's did (u2-7): let in by an https link, a member keeps its origin;
/// by the client's link, none.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_prints_links_on_the_page_the_founders_opened() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let x = Origin::parse("https://x.example/").unwrap();
    let (_, printed) = made::new_group(&sam.node, name("house"), name("Sam"), Some(&x), &[])
        .await
        .expect("Sam makes house on x.example");
    let https = printed.https.clone().expect("an https link on x.example");
    let alex = computer(&wire, 2).await;
    let cy = computer(&wire, 4).await;
    for (who, n, raw) in [(&alex, "Alex", &https), (&cy, "Cy", &printed.client)] {
        made::join_group(&who.node, &typed(raw), &name(n))
            .await
            .unwrap_or_else(|e| panic!("{n} is let in: {e}"));
    }
    let (_, theirs, _) = made::link_to(&alex.node, "house", None, false, &[])
        .await
        .expect("Alex, in house, prints a link");
    let on = theirs.https.unwrap_or_default();
    assert!(on.starts_with("https://x.example/#"), "{on}");
    let (_, cys, _) = made::link_to(&cy.node, "house", None, false, &[])
        .await
        .expect("Cy, in house, prints a link");
    assert_eq!(cys.https, None, "{cys}");
}

/// A computer without address lookup puts its relay in its link, without the root's dot, and a joiner with lookup off
/// is let in by it (u4-9).
#[tokio::test(flavor = "multi_thread")]
async fn a_link_from_a_computer_without_lookup_carries_its_relay() {
    let wire = Wire::default();
    let relay: RelayUrl = "https://relay.example./".parse().unwrap();
    let sam = computer(&wire, 1).await;
    // The relay its endpoint is given, as one configured with lookup off
    // is: no lookup on the wire, and nothing answers there.
    sam.node.host().meet_at(&[relay.clone().into()]).await;
    let (seed, printed) = made::new_group(&sam.node, name("house"), name("Sam"), None, &[])
        .await
        .expect("Sam makes house");
    eprintln!(
        "a relayed client's link, {} characters: {}",
        printed.client.len(),
        printed.client
    );
    let link = parsed(&printed, &sam.node);
    assert_eq!(
        link.token.relays,
        ["https://relay.example/".parse().unwrap()],
        "the link carries the relay, dotless"
    );
    let alex = computer(&wire, 2).await;
    let joined = made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex is let in, with lookup off");
    assert_eq!(
        joined,
        Said::Joined {
            seed: seed.clone(),
            person: name("Alex")
        }
    );
    assert!(stands(&sam.node, &seed.id(), &alex.key));
}

/// A computer the group cut is told so by the issuer, never that its link was refused (#181). Red at f53e06f6: the link
/// refused, and neither trace.
#[tokio::test]
async fn a_computer_the_group_cut_is_told_so_by_the_issuer() {
    let wire = Wire::default();
    let (said, _heard) = heard("join=debug,redeem=debug");
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let hal = computer(&wire, 9).await;
    let link = parsed(&printed, &sam.node);
    made::join_group(&hal.node, &link, &name("Hal"))
        .await
        .expect("Hal is let in");
    let cut = svrngs_node::Removal {
        person: Person::parse("Hal").unwrap(),
        joined: None,
    };
    let cut = sam.node.rail().commit(&group, &cut).unwrap();
    assert!(cut.is_ok(), "control: Sam's computer cuts Hal: {cut:?}");
    drop(hal);

    let again = computer(&wire, 9).await;
    let dir = again.node.rail().group_dir(&group).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("roster.json"), "no roster").unwrap();
    let (_, printed, _) = made::link_to(&sam.node, "house", None, false, &[])
        .await
        .expect("Sam's computer makes its next link");
    let link = parsed(&printed, &sam.node);
    let refused = made::join_group(&again.node, &link, &name("Hal")).await;
    assert!(
        matches!(&refused, Err(Refusal::Refused(Refused::Left(g))) if *g == name("house")),
        "{refused:?}"
    );
    let said = String::from_utf8(said.0.lock().unwrap().clone()).unwrap();
    for trace in [
        "join: whether this computer was cut in the group cannot be read here",
        "redeem: refused — the group cut this key",
    ] {
        assert!(said.contains(trace), "{trace}: {said}");
    }
}

/// An ended link reaches its inviter's computer, held there as an ask; the computer asking keeps its key on disk so it
/// asks again as the same key.
#[tokio::test]
async fn an_ended_link_reaches_its_inviter_and_the_joiner_keeps_its_key() {
    let wire = Wire::default();
    let (said, _heard) = heard("redeem=debug");
    let sam = computer(&wire, 1).await;
    let (_, printed) = sams_house(&sam).await;
    let link = parsed(&printed, &sam.node);
    made::link_to(&sam.node, "house", None, false, &[])
        .await
        .expect("Sam's next link ends the first");
    let dir = tempfile::tempdir().unwrap();
    let key = svrngs::identity::load_or_generate_node_key(dir.path()).unwrap();
    let dee = Node::on_wire(&wire, dir.path().into(), key.clone(), group::seed_text);
    let refused = made::join_group(&dee.await.unwrap(), &link, &name("Dee")).await;
    let Err(Refusal::Refused(Refused::Said(told))) = refused else {
        panic!("{refused:?}")
    };
    assert!(told.contains("Send them this code: "), "{told}");
    let said = String::from_utf8(said.0.lock().unwrap().clone()).unwrap();
    assert!(said.contains("held as an ask; answered 423"), "{said}");
    let again = svrngs::identity::load_or_generate_node_key(dir.path()).unwrap();
    assert_eq!(again.to_bytes(), key.to_bytes(), "the same key asks again");
}

/// The issuer's answer to `who` redeeming `link` as `person`, the link asked of first, as a joiner asks it.
async fn joins(
    who: &Computer,
    link: &Link,
    group: &str,
    person: &str,
) -> Result<Redeemed, RedeemError> {
    let asked = asks(who, link)
        .await
        .expect("an ended link is still asked of");
    let person = Person::parse(person).unwrap();
    let req = RedeemRequest::sign(
        &link.token.key(),
        &who.key,
        group,
        &asked.invite,
        &person,
        Device::Computer,
    );
    redeem(who.node.net(), issuer::addr(&link.token), &req).await
}

/// Who asks to join `group` on `node`'s home page: each name typed and code.
async fn asking(node: &Node, group: &str) -> Vec<(String, String)> {
    let path = format!("/asks?group={group}");
    let (_, read) = crate::home::paged(node, "GET", &path, serde_json::Value::Null).await;
    let each = read.as_array().unwrap().iter();
    each.map(|a| (a[1].as_str().unwrap().into(), a[2].as_str().unwrap().into()))
        .collect()
}

/// The asks' terms chosen on Sam's home page (home.rs `set_terms`): the status.
async fn terms(sam: &Node, days: u8, at_once: u8) -> u16 {
    let body = serde_json::json!({ "days": days, "at_once": at_once });
    crate::home::paged(sam, "POST", "/asks/terms", body)
        .await
        .0
        .as_u16()
}

/// Sam's computer pressing Let in for `who`: the status.
async fn let_in(sam: &Node, group: &str, who: &Computer) -> u16 {
    let body = serde_json::json!([group, actor_of(&who.key)]);
    crate::home::paged(sam, "POST", "/asks", body)
        .await
        .0
        .as_u16()
}

/// `svrngs join` at an ended link waits, its code said once, and joins by itself once Sam lets it in: nothing to run again.
#[tokio::test]
async fn svrngs_join_at_an_ended_link_waits_and_joins_once_let_in() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let link = parsed(&printed, &sam.node);
    made::link_to(&sam.node, "house", None, false, &[])
        .await
        .expect("Sam's next link ends the first");
    let dee = computer(&wire, 5).await;
    let _held = cli::claim(dee.dir.path()).expect("Dee's svrngs holds the data dir");
    let verb = Verb::Join {
        link: Box::new(link),
        person: Some(name("Dee")),
        run: true,
    };
    let (here, relay) = (crate::Running(&dee), no_relay());
    let waits = cli::answer(verb, &here, &relay);
    let lets_in = async {
        // Sam's page lists Dee once Dee's first ask reaches it; then Sam presses Let in.
        while asking(&sam.node, &seed.id()).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(let_in(&sam.node, &seed.id(), &dee).await, 200);
    };
    let (said, ()) = tokio::join!(waits, lets_in);
    let said = said.expect("Dee joins once let in");
    assert!(said.contains("You're in house, as Dee."), "{said}");
}

/// An ended link's redemption is held as an ask, listed, capped; Let in admits that key alone; a member is in; 0 days
/// takes none.
#[tokio::test]
async fn an_ended_link_holds_asks_and_only_its_inviters_let_in_admits_that_key() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let link = parsed(&printed, &sam.node);
    let alex = computer(&wire, 2).await;
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex is let in");
    made::link_to(&sam.node, "house", None, false, &[])
        .await
        .expect("Sam's next link ends the first");
    let [dee, eve, fay] = [
        computer(&wire, 5).await,
        computer(&wire, 6).await,
        computer(&wire, 7).await,
    ];

    assert!(
        matches!(
            joins(&alex, &link, &group, "Alex").await,
            Ok(Redeemed::AlreadyIn)
        ),
        "Alex is in already"
    );
    let held = |r: Result<Redeemed, RedeemError>| match r {
        Err(RedeemError::Asked(code)) => code,
        other => panic!("held as an ask, not {other:?}"),
    };
    let code = held(joins(&dee, &link, &group, "Dee").await);
    assert!(
        code.len() == 7 && code.chars().all(|c| c.is_ascii_digit() || c == ' '),
        "{code}"
    );
    assert_eq!(
        held(joins(&dee, &link, &group, "Dee").await),
        code,
        "asked again, the same code"
    );
    let eves = held(joins(&eve, &link, &group, "Eve").await);
    assert_eq!(
        asking(&sam.node, &group).await,
        [("Dee".into(), code), ("Eve".into(), eves.clone())]
    );
    // Who asks is the home page's alone: an app reading the groups on Sam's computer sees neither name nor code.
    let (_, groups) = ask(&sam.node, "GET", "/v1/groups", &serde_json::Value::Null).await;
    assert!(
        !groups.contains("Eve") && !groups.contains(&eves),
        "{groups}"
    );

    assert_eq!(terms(&sam.node, 7, 2).await, 200);
    let full = joins(&fay, &link, &group, "Fay").await;
    assert!(
        matches!(&full, Err(RedeemError::Refused(w)) if w.contains(REFUSAL)),
        "{full:?}"
    );
    assert_eq!(
        let_in(&sam.node, &group, &fay).await,
        403,
        "Fay does not wait, so nobody is let in"
    );

    assert_eq!(let_in(&sam.node, &group, &dee).await, 200);
    assert!(matches!(
        joins(&dee, &link, &group, "Dee").await,
        Ok(Redeemed::Admitted(_))
    ));
    assert!(stands(&sam.node, &group, &dee.key));
    held(joins(&eve, &link, &group, "Eve").await);
    assert!(
        !stands(&sam.node, &group, &eve.key),
        "the link opened again for Dee alone"
    );
    assert!(matches!(
        joins(&alex, &link, &group, "Alex").await,
        Ok(Redeemed::AlreadyIn)
    ));
    assert_eq!(asking(&sam.node, &group).await.len(), 1, "Eve waits");

    assert_eq!(terms(&sam.node, 0, 2).await, 200);
    assert!(
        asking(&sam.node, &group).await.is_empty(),
        "at 0 days nobody asks"
    );
    assert!(matches!(
        joins(&eve, &link, &group, "Eve").await,
        Err(RedeemError::Refused(_))
    ));
}

/// `POST /v1/joins` of `node`, as the command asks it: the status and
/// the body.
async fn ask_to_join(node: &Node, body: serde_json::Value) -> (u16, serde_json::Value) {
    let (status, text) = ask(node, "POST", "/v1/joins", &body).await;
    let said = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    (status.as_u16(), said)
}

/// A running svrngs answers `POST /v1/joins` with what happened; a cut-short link is 400, a taken name `name_taken`,
/// neither writing. Planted: 404.
#[tokio::test(flavor = "multi_thread")]
async fn a_running_svrngs_answers_a_join_asked_of_its_record_api() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (_, printed) = sams_house(&sam).await;
    let alex = computer(&wire, 2).await;
    let held = group::groups(alex.node.rail().root());

    // A link cut short is refused before anything is dialled.
    let cut = printed.client[..printed.client.len() - 4].to_string();
    let (status, said) = ask_to_join(
        &alex.node,
        serde_json::json!({ "link": cut, "person": "Alex" }),
    )
    .await;
    assert_eq!(status, 400, "{said}");
    assert_eq!(said["kind"], "no_link", "{said}");

    // A name someone in the group goes by is answered, writing nothing.
    let (status, said) = ask_to_join(
        &alex.node,
        serde_json::json!({ "link": printed.client, "person": "Sam" }),
    )
    .await;
    assert_eq!(status, 409, "{said}");
    assert_eq!(said["outcome"], "name_taken", "{said}");
    assert_eq!(said["holder"], "Sam", "{said}");
    assert_eq!(said["group"], "house", "{said}");
    assert_eq!(
        group::groups(alex.node.rail().root()),
        held,
        "nothing written by a refused join"
    );

    // A name that is not one is refused, naming why.
    let (status, said) = ask_to_join(
        &alex.node,
        serde_json::json!({ "link": printed.client, "person": "" }),
    )
    .await;
    assert_eq!(status, 400, "{said}");
    assert_eq!(said["kind"], "no_name", "{said}");
}

/// `svrngs join` with svrngs running joins through it, placing the folder and starting nothing (DESIGN §3). Planted:
/// busy arm's join dropped.
#[tokio::test]
async fn join_asks_the_svrngs_running_here_for_another_group() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (house, printed) = sams_house(&sam).await;
    let made = made::new_group(&sam.node, name("party"), name("Sam"), None, &[]);
    let (party, party_link) = made.await.expect("Sam makes party");
    let alex = computer(&wire, 2).await;
    let link = parsed(&printed, &sam.node);
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex's first join, as the svrngs running here made it");
    let _held = cli::claim(alex.dir.path()).expect("Alex's svrngs holds the data dir");

    let party_link = Link::parse(&party_link.client).unwrap();
    let verb = Verb::Join {
        link: Box::new(party_link),
        person: Some(name("Alex")),
        run: true,
    };
    let said = cli::answer(verb, &crate::Running(&alex), &no_relay()).await;
    let said = said.expect("the second join, asked of the svrngs running here");
    eprintln!("svrngs join party, svrngs running: {said}");
    assert!(said.contains("You're in party, as Alex."), "{said}");
    let places = alex.dir.path().join("svrngs").display().to_string();
    assert!(
        said.lines()
            .any(|l| l.starts_with("party's folder is") && l.contains(&places)),
        "{said}"
    );
    assert!(!said.contains("already running"), "not refused: {said}");
    assert!(!said.contains("Leave this running"), "runs nothing: {said}");

    let (_, groups) = ask(&alex.node, "GET", "/v1/groups", &serde_json::Value::Null).await;
    let groups: serde_json::Value = serde_json::from_str(&groups).unwrap();
    let held: Vec<&str> = (groups["groups"].as_array().into_iter().flatten())
        .filter_map(|g| g["id"].as_str())
        .collect();
    assert!(held.contains(&house.id().as_str()), "{groups}");
    assert!(held.contains(&party.id().as_str()), "{groups}");
}

/// A svrngs from before `/v1/joins`, as the command reaches it (cli.rs `Here`): it answers every ask 404 with nothing.
struct Older(tempfile::TempDir);

impl cli::Here for Older {
    fn root(&self) -> &std::path::Path {
        self.0.path()
    }
    async fn asked(&self, _: &str, _: Option<String>) -> cli::Answered {
        let answer = axum::Router::new().into_service();
        let req = axum::http::Request::post("/v1/joins").body(axum::body::Body::empty());
        let answer = tower::ServiceExt::oneshot(answer, req.unwrap())
            .await
            .unwrap();
        Ok((answer.status().as_u16(), String::new()))
    }
    fn answering(
        &self,
        _: svrngs_node::lend::Raw,
        _: std::num::NonZeroU16,
        _: Option<u32>,
    ) -> crate::Answered {
        unreachable!("a join reads no port")
    }
    async fn bound(&self, _: &svrngs_node::lend::Lend) -> crate::Checked {
        unreachable!("a join dials no port")
    }
    async fn says_itself(&self, _: std::num::NonZeroU16) -> cli::Itself {
        unreachable!("a join dials no port")
    }
    fn prompt(&self, _: &svrngs_node::lend::LendName, _: &str, _: bool) -> cli::Prompted {
        unreachable!("a join asks nothing at the terminal")
    }
    fn browse(&self, _: &std::ffi::OsStr) -> bool {
        unreachable!("a join opens no browser")
    }
}

/// A join an older running svrngs did not answer says it is too old and gives `svrngs restart`. Planted: the fallback
/// at `Refused::Busy`.
#[tokio::test]
async fn a_join_an_older_svrngs_did_not_answer_says_it_is_too_old() {
    let older = Older(tempfile::tempdir().unwrap());
    let _held = cli::claim(older.0.path()).expect("the older svrngs holds the data dir");
    let token = Token {
        issuer: SigningKey::from_bytes(&[1; 32]).verifying_key(),
        secret: [7; 16],
        relays: Vec::new(),
    };
    let link = Link::parse(&svrngs_node::link::client_link(&token)).unwrap();
    let verb = Verb::Join {
        link: Box::new(link),
        person: Some(name("Alex")),
        run: true,
    };
    let refused = cli::answer(verb, &older, &no_relay()).await;
    let words = refused
        .as_ref()
        .expect_err("no join, for nothing answered it")
        .to_string();
    assert!(
        matches!(refused, Err(Refusal::Refused(Refused::Older))),
        "{words}"
    );
    assert!(
        words.contains("svrngs update") && words.contains("svrngs restart"),
        "{words}"
    );
}

/// Alex, in house, given Sam's ended link: in already, house to open; Sam off, the groups he shares with Sam named.
#[tokio::test]
async fn a_member_given_an_ended_link_is_shown_the_groups_held_with_its_sender_on_or_off() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let link = parsed(&printed, &sam.node);
    let alex = computer(&wire, 2).await;
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .expect("Alex is let in");
    made::link_to(&sam.node, "house", None, false, &[])
        .await
        .expect("Sam's next link ends the first");
    let house = (seed.id(), seed.name().clone());

    let check = format!("/join?link={}", crate::home::urlencoding(&printed.client));
    let (status, said) =
        crate::home::paged(&alex.node, "GET", &check, serde_json::Value::Null).await;
    assert_eq!(status.as_u16(), 409, "{said}");
    assert_eq!(said["error"], "You’re already in house.", "{said}");
    assert_eq!(said["groups"], serde_json::json!([house]), "{said}");

    sam.node.net().close().await;
    let off = alex.node.host().join(&link, &name("Alex")).await;
    let Err(issuer::NotJoined::InWith { person, groups }) = off else {
        panic!("{off:?}")
    };
    assert_eq!((person.as_str(), groups), ("Sam", vec![house]));
    let dee = computer(&wire, 5).await;
    let away = dee.node.host().join(&link, &name("Dee")).await;
    assert!(
        matches!(away, Err(issuer::NotJoined::IssuerAway)),
        "{away:?}"
    );
}

/// A computer on `wire` that meets at `relay` alone and has no direct address, as one behind a phone's hotspot.
async fn behind(wire: &Wire, seed: u8, relay: &RelayUrl) -> Computer {
    let (dir, key) = (
        tempfile::tempdir().unwrap(),
        SigningKey::from_bytes(&[seed; 32]),
    );
    let config = svrngs_node::iroh::RelayConfig {
        relay_urls: vec![relay.to_string()],
        ..no_relay()
    };
    let every = svrngs_node::ring_sync::DEFAULT_RING_SYNC_INTERVAL;
    let at = (dir.path().to_path_buf(), key.clone());
    let node = Node::on_wire_relayed(wire, at, &config, &[], every).await;
    let node = node.expect("a computer starts on the wire");
    wire.relay_only(node.net().id());
    Computer { node, key, dir }
}

/// `POST /v1/joins` waits for this computer's relay before it dials, and says which side wasn't reached. Planted: the
/// relay held down (B1).
#[tokio::test(start_paused = true)]
async fn a_join_asked_of_svrngs_running_here_waits_until_this_computer_is_online() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (_, printed) = sams_house(&sam).await;
    let slow: RelayUrl = "https://slow.relay.example/".parse().unwrap();
    let alex = behind(&wire, 2, &slow).await;
    let up = (wire.clone(), slow.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        up.0.relay(&up.1, svrngs_node::node::Relaying::Up);
    });
    let join = serde_json::json!({ "link": printed.client, "person": "Alex" });
    let (status, said) = ask_to_join(&alex.node, join).await;
    assert_eq!((status, &said["outcome"]), (200, &"in".into()), "{said}");

    let never: RelayUrl = "https://never.relay.example/".parse().unwrap();
    let dee = behind(&wire, 5, &never).await;
    let join = serde_json::json!({ "link": printed.client, "person": "Dee" });
    let (status, said) = ask_to_join(&dee.node, join).await;
    assert_eq!(
        (status, &said["outcome"]),
        (409, &"offline".into()),
        "{said}"
    );
}

/// The issuer has written the admission but the new computer has no reply to act on yet.
#[tokio::test]
async fn a_lost_join_answer_leaves_one_admission_after_the_client_retries() {
    let wire = Wire::default();
    let sam = computer(&wire, 1).await;
    let (seed, printed) = sams_house(&sam).await;
    let group = seed.id();
    let link = parsed(&printed, &sam.node);
    let alex = computer(&wire, 2).await;
    let invite = invite_of(&sam.node, &group, &link);
    // Discard the signed exchange's result before the joining computer installs the group.
    drop(present(&alex, &link, &group, &invite, "Alex").await);
    assert_eq!(admitted(&sam.node, &group), [actor_of(&alex.key)]);
    let before = held(&sam.node, &group);
    assert!(!alex.node.rail().namespaces().unwrap().contains(&group));
    made::join_group(&alex.node, &link, &name("Alex"))
        .await
        .unwrap();
    assert_eq!(held(&sam.node, &group), before);
    assert_eq!(admitted(&sam.node, &group), [actor_of(&alex.key)]);
    assert_eq!(admitted(&alex.node, &group), [actor_of(&alex.key)]);
    assert!(stands(&alex.node, &group, &alex.key));
    alex.node.net().close().await;
    sam.node.net().close().await;
}
