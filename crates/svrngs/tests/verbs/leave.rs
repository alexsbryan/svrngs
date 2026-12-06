//! A leave or a cut reaches a computer that was off as it landed (#184, #190), on the wire; back on is a node restarted
//! over a copy of what it held.

use crate::made;
use std::time::Duration;

use svrngs::cli;
use svrngs::group;
use svrngs_node::link::{client_link, Link};
use svrngs_node::node::{Node, Wire};
use svrngs_node::removal::{LeaveAsk, Outcome, LEAVES_ROUTE};
use svrngs_node::{actor_of, Person, SigningKey};

use crate::{ask, computer, name, no_relay, Running};

/// A computer of `key`'s over `dir` on `wire`.
async fn on(wire: &Wire, dir: &std::path::Path, key: &SigningKey) -> Node {
    Node::on_wire(wire, dir.to_path_buf(), key.clone(), group::seed_text)
        .await
        .expect("a computer starts on the wire")
}

/// `svrngs leave <group>` asked of `node`, as the command asks it: what
/// happened.
async fn leave_from(node: &Node, group: &str) -> Outcome {
    let body = serde_json::to_value(LeaveAsk {
        group: group.to_string(),
    });
    let (_, text) = ask(node, "POST", LEAVES_ROUTE, &body.unwrap()).await;
    serde_json::from_str(&text).unwrap()
}

/// Whether `node` holds `key` out of `group`, inside the hang guard
/// (common/timing.rs).
async fn out_of(node: &Node, group: &str, key: &str) -> bool {
    let out = || {
        node.rail()
            .register(group)
            .unwrap()
            .removed
            .contains_key(key)
    };
    let held = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        while !out() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    held.await.is_ok()
}

/// Copies what an off computer holds, `from`, to `to` but its blob store, still held open by the stopped node; started
/// there, it holds what it held.
fn held_again(from: &std::path::Path, to: &std::path::Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (at, name) = (e.path(), e.file_name());
        if name == "blobs" {
            continue;
        }
        if at.is_dir() {
            std::fs::create_dir_all(to.join(&name)).unwrap();
            held_again(&at, &to.join(&name));
        } else {
            std::fs::copy(&at, to.join(&name)).unwrap();
        }
    }
}

/// A cut by a handed-on keeper reaches a computer that never heard of the hand-on (#184). Red at 7f2a8d1d: it still
/// named Sam keeper and refused the cut.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_by_a_handed_on_keeper_reaches_a_computer_off_as_it_landed() {
    let wire = Wire::default();
    let sam = computer(&wire, 6).await.node;
    let (seed, _) = made::new_group(&sam, name("Trip"), name("Sam"), None, &[])
        .await
        .expect("Sam makes Trip");
    let trip = seed.id();
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let keys = [9, 7, 8].map(|b| SigningKey::from_bytes(&[b; 32]));
    let bo = on(&wire, dirs[0].path(), &keys[0]).await;
    let one = on(&wire, dirs[1].path(), &keys[1]).await;
    let two = on(&wire, dirs[2].path(), &keys[2]).await;
    for (who, as_) in [(&bo, "Bo"), (&one, "Ana")] {
        let made = sam
            .host()
            .link(&trip, false, None, None)
            .expect("Sam makes a link");
        let sent = Link::parse(&client_link(&made.token)).unwrap();
        who.host()
            .join(&sent, &name(as_))
            .await
            .expect("joins Trip");
    }
    let made = one
        .host()
        .link(&trip, true, None, None)
        .expect("Ana's link for her devices");
    let sent = Link::parse(&client_link(&made.token)).unwrap();
    two.host()
        .join(&sent, &name("whoever"))
        .await
        .expect("Ana's second computer joins as Ana");
    let [bo_actor, two_actor] = [&keys[0], &keys[2]].map(actor_of);
    let all = [&sam, &bo, &one, &two];
    let held = || {
        all.iter().all(|n| {
            let s = n.rail().standing(&trip).unwrap();
            s.member(&two_actor)
                .is_some_and(|m| m.person.as_str() == "Ana")
                && s.names(&bo_actor)
        })
    };
    let settled = tokio::time::timeout(Duration::from_secs(60), async {
        while !held() {
            for n in all {
                let _ = tokio::time::timeout(Duration::from_secs(10), n.round()).await;
            }
        }
    });
    assert!(
        settled.await.is_ok(),
        "control: all four hold Bo, and Ana's second as Ana"
    );

    // Off as the hand-on and the cut land.
    two.net().close().await;
    drop(two);
    let to_bo = svrngs_core::HandOnTo {
        person: Person::parse("Bo").unwrap(),
        joined: None,
    };
    let handed = sam.rail().commit(&trip, &to_bo).unwrap();
    assert!(handed.is_ok(), "control: Sam hands on to Bo: {handed:?}");
    // Trip is sources-v1: the hand-on passes with Bo's own yes, once Bo's
    // computer holds it (refused, writing nothing, until then).
    let keeps = || {
        let _ = bo
            .rail()
            .commit(&trip, &svrngs_core::Take(bo_actor.clone()));
        bo.rail().register(&trip).unwrap().keeper == Some(bo_actor.clone())
    };
    let kept = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        while !keeps() {
            let _ = tokio::time::timeout(Duration::from_secs(10), bo.round()).await;
        }
    });
    assert!(
        kept.await.is_ok(),
        "control: Bo's computer says Bo keeps it"
    );
    let ana = svrngs_node::Removal {
        person: Person::parse("Ana").unwrap(),
        joined: None,
    };
    let cut = bo.rail().commit(&trip, &ana).unwrap();
    assert!(cut.is_ok(), "control: Bo cuts Ana: {cut:?}");
    let _ = tokio::time::timeout(Duration::from_secs(10), bo.round()).await;
    assert!(
        out_of(&sam, &trip, &two_actor).await,
        "control: Sam's computer holds Ana's second out of Trip"
    );

    let again = tempfile::tempdir().unwrap();
    held_again(dirs[2].path(), again.path());
    let two = on(&wire, again.path(), &keys[2]).await;
    let cut_here = || {
        let r = two.rail().register(&trip).unwrap();
        r.removed.contains_key(&two_actor)
    };
    let told = tokio::time::timeout(Duration::from_secs(90), async {
        while !cut_here() {
            let _ = tokio::time::timeout(Duration::from_secs(10), two.round()).await;
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let keeper = two.rail().register(&trip).unwrap().keeper;
    assert!(
        told.await.is_ok(),
        "back on, Ana's second computer holds her cut; its copy's keeper {keeper:?}, Bo {bo_actor}"
    );
}

/// A leave reaches a computer off as it landed, told by the leaver's round until it answers (#190). Red at fc2ad0ec:
/// told once, never again.
#[tokio::test]
async fn a_leave_reaches_a_computer_off_as_it_landed() {
    // Ana's round's telling, which says each computer it found no path to.
    let (heard, _heard) = crate::node_common::heard("removal=warn");
    let wire = Wire::default();
    let sam_dir = tempfile::tempdir().unwrap();
    let sam = on(&wire, sam_dir.path(), &SigningKey::from_bytes(&[6; 32])).await;
    let (seed, _) = made::new_group(&sam, name("Trip"), name("Sam"), None, &[])
        .await
        .expect("Sam makes a group");
    let trip = seed.id();
    let ana_dir = tempfile::tempdir().unwrap();
    let ana_key = SigningKey::from_bytes(&[7; 32]);
    let ana = on(&wire, ana_dir.path(), &ana_key).await;
    let made = sam
        .host()
        .link(&trip, false, None, None)
        .expect("Sam makes a link");
    let sent = Link::parse(&client_link(&made.token)).unwrap();
    ana.host()
        .join(&sent, &name("Ana"))
        .await
        .expect("Ana joins");
    let ana_actor = actor_of(&ana_key);
    assert!(
        sam.rail().standing(&trip).unwrap().names(&ana_actor),
        "control: Sam's computer holds Ana in Trip"
    );

    sam.net().close().await;
    drop(sam);
    assert_eq!(
        leave_from(&ana, &trip).await,
        Outcome::Left,
        "Ana leaves Trip while Sam's computer is off"
    );
    // Sam stays off until the leave's first telling found no path to it (removal.rs `tell`), so that telling alone
    // cannot carry the leave.
    let not_told = || {
        let said = heard.0.lock().unwrap();
        String::from_utf8_lossy(&said).contains("not told the cut")
    };
    let first = tokio::time::timeout(crate::timing::HANG_GUARD, async {
        while !not_told() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    assert!(
        first.await.is_ok(),
        "Ana's round told Sam's computer, off, of her leave, and found no path to it"
    );
    let again = tempfile::tempdir().unwrap();
    held_again(sam_dir.path(), again.path());
    let sam = on(&wire, again.path(), &SigningKey::from_bytes(&[6; 32])).await;
    let out = || {
        sam.rail()
            .register(&trip)
            .unwrap()
            .removed
            .contains_key(&ana_actor)
    };
    let told = tokio::time::timeout(Duration::from_secs(90), async {
        while !out() {
            for n in [&ana, &sam] {
                let _ = tokio::time::timeout(Duration::from_secs(10), n.round()).await;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    assert!(
        told.await.is_ok(),
        "back on, Sam's computer holds Ana's leave"
    );
}

/// `node`'s `/v1/groups`, what its home page reads: `group`'s entry.
async fn listed(node: &Node, group: &str) -> serde_json::Value {
    let (_, text) = ask(node, "GET", "/v1/groups", &serde_json::Value::Null).await;
    let held: serde_json::Value = serde_json::from_str(&text).unwrap();
    let found = (held["groups"].as_array().into_iter().flatten()).find(|g| g["id"] == group);
    found.cloned().unwrap_or_default()
}

/// Up to `within`, with a round on `node` each second if `rounds`:
/// whether its home page says it left `group`.
async fn until_left(node: &Node, group: &str, within: Duration, rounds: bool) -> bool {
    let left = || async { listed(node, group).await["left"] == true };
    let said = tokio::time::timeout(within, async {
        while !left().await {
            if rounds {
                let _ = tokio::time::timeout(Duration::from_secs(10), node.round()).await;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    said.await.is_ok()
}

/// A leave on the home page is held as a leave everywhere, never a removal (leave_page.rs); she cannot rejoin from
/// here. The page's words: home.test.mjs.
#[tokio::test]
async fn a_leave_on_the_home_page_is_held_as_a_leave_everywhere() {
    let wire = Wire::default();
    let crate::Computer {
        node: sam,
        dir: _sam_dir,
        ..
    } = computer(&wire, 6).await;
    let (seed, _) = made::new_group(&sam, name("Trip"), name("Sam"), None, &[])
        .await
        .expect("Sam makes Trip");
    let trip = seed.id();
    let ana_dir = tempfile::tempdir().unwrap();
    let ana_key = SigningKey::from_bytes(&[7; 32]);
    let ana = on(&wire, ana_dir.path(), &ana_key).await;
    let link = || {
        let made = sam.host().link(&trip, false, None, None);
        client_link(&made.expect("Sam makes a link to Trip").token)
    };
    let sent = Link::parse(&link()).unwrap();
    ana.host()
        .join(&sent, &name("Ana"))
        .await
        .expect("Ana joins Trip");
    assert_eq!(listed(&sam, &trip).await["keeps"], true, "Sam keeps Trip");
    let (_, people) = ask(
        &sam,
        "GET",
        &format!("/v1/rail/people?namespace={trip}"),
        &serde_json::Value::Null,
    )
    .await;
    assert!(people.contains("\"Ana\""), "Ana to hand it on to: {people}");

    assert_eq!(leave_from(&ana, &trip).await, Outcome::Left);
    let held = listed(&ana, &trip).await;
    assert_eq!(
        (&held["left"], &held["made"]["maker"]),
        (&serde_json::json!(true), &serde_json::json!("Sam")),
        "{held}"
    );
    let ana_actor = actor_of(&ana_key);
    assert!(
        out_of(&sam, &trip, &ana_actor).await,
        "Sam's computer holds Ana's leave"
    );
    let removals = listed(&sam, &trip).await["removals"].clone();
    let said: Vec<_> = (removals.as_array().into_iter().flatten())
        .map(|r| (r["of"].as_str(), r["said"].as_str()))
        .collect();
    assert_eq!(said, [(Some("Ana"), Some("left"))], "{removals}");

    // Her computer's old address of a lend of Sam's.
    let sams = actor_of(&SigningKey::from_bytes(&[6; 32]));
    let notes = svrngs_core::pass::Label::of_hex(&sams, "notes").unwrap();
    let old = svrngs_node::origin::origin(&notes, ana.api_addr().port());
    let host = old.trim_start_matches("http://").trim_end_matches('/');
    let (status, page) =
        crate::home::asked_at(&ana, host, "GET", "/", serde_json::Value::Null).await;
    assert!(page.contains("You left Trip on "), "{status} {page}");
    assert!(!page.contains("nothing is lent here"), "{page}");

    let again = format!("/join?link={}", crate::home::urlencoding(&link()));
    let (status, page) = crate::home::paged(&ana, "GET", &again, serde_json::Value::Null).await;
    let why =
        "You’re no longer in Trip on this computer, and you can’t join it again from here yet.";
    assert_eq!(status.as_u16(), 409, "{page}");
    assert!(
        page["error"].as_str().unwrap_or_default().starts_with(why),
        "{page}"
    );
}

/// A leave reaches the leaver's other computer, on or off as it lands (#179): off, within 90 s of its rounds; on,
/// within 30 s, told by her first.
#[tokio::test(flavor = "multi_thread")]
async fn a_leave_reaches_the_leavers_other_computer_on_or_off() {
    let wire = Wire::default();
    let crate::Computer {
        node: sam,
        dir: _sam_dir,
        ..
    } = computer(&wire, 6).await;
    let mut groups = Vec::new();
    for g in ["Films", "Trip", "Walk"] {
        let (seed, _) = made::new_group(&sam, name(g), name("Sam"), None, &[])
            .await
            .expect("Sam makes a group");
        groups.push(seed.id());
    }
    let [films, trip, walk] = [0, 1, 2].map(|i| groups[i].clone());
    let (one_dir, two_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let keys = [7, 8].map(|b| SigningKey::from_bytes(&[b; 32]));
    let one = on(&wire, one_dir.path(), &keys[0]).await;
    let mut two = on(&wire, two_dir.path(), &keys[1]).await;
    for g in &groups {
        let made = sam.host().link(g, false, None, None);
        let sent = Link::parse(&client_link(&made.expect("Sam makes a link").token)).unwrap();
        one.host()
            .join(&sent, &name("Ana"))
            .await
            .expect("Ana joins");
        let made = one.host().link(g, true, None, None);
        let sent = Link::parse(&client_link(&made.expect("Ana's device link").token)).unwrap();
        two.host()
            .join(&sent, &name("whoever"))
            .await
            .expect("Ana's second computer joins as Ana");
    }
    let two_actor = actor_of(&keys[1]);
    let held = || {
        groups.iter().all(|g| {
            let s = sam.rail().standing(g).unwrap();
            let o = one.rail().standing(g).unwrap();
            s.member(&two_actor)
                .is_some_and(|m| m.person.as_str() == "Ana")
                && o.names(&two_actor)
        })
    };
    let settled = tokio::time::timeout(Duration::from_secs(60), async {
        while !held() {
            for n in [&sam, &one, &two] {
                let _ = tokio::time::timeout(Duration::from_secs(10), n.round()).await;
            }
        }
    });
    assert!(
        settled.await.is_ok(),
        "control: Sam's and Ana's first computer hold Ana's second as Ana"
    );

    // Off as the leave of Films lands, in Trip and Walk still.
    two.net().close().await;
    drop(two);
    assert_eq!(leave_from(&one, &films).await, Outcome::Left);
    assert!(
        out_of(&sam, &films, &two_actor).await,
        "control: Sam's computer holds Ana's second out of Films"
    );
    let again = tempfile::tempdir().unwrap();
    held_again(two_dir.path(), again.path());
    two = on(&wire, again.path(), &keys[1]).await;
    assert!(
        until_left(&two, &films, Duration::from_secs(90), true).await,
        "back on, Ana's second computer says she left Films"
    );

    // On as the leave of Trip lands, as her first's home page asks it.
    assert_eq!(leave_from(&one, &trip).await, Outcome::Left);
    assert!(
        until_left(&two, &trip, crate::timing::HANG_GUARD, false).await,
        "on, Ana's second computer says she left Trip"
    );

    // Off as the leave of Walk lands, in no group of Sam's there.
    two.net().close().await;
    drop(two);
    assert_eq!(leave_from(&one, &walk).await, Outcome::Left);
    assert!(
        out_of(&sam, &walk, &two_actor).await,
        "control: Sam's computer holds it"
    );
    let third = tempfile::tempdir().unwrap();
    held_again(again.path(), third.path());
    two = on(&wire, third.path(), &keys[1]).await;
    assert!(
        until_left(&two, &walk, Duration::from_secs(90), true).await,
        "back on, Ana's second computer says she left Walk"
    );
    for g in [&films, &trip, &walk] {
        let held = listed(&two, g).await;
        assert_eq!(
            (&held["left"], &held["made"]["maker"]),
            (&serde_json::json!(true), &serde_json::json!("Sam")),
            "{held}"
        );
    }
}

/// `svrngs link` for a group this computer left is refused in the command's words, exit 1. Plant: the `not_in` arm
/// dropped from `link_running`.
#[tokio::test]
async fn a_link_asked_by_a_computer_not_in_the_group_is_refused_in_the_commands_words() {
    let wire = Wire::default();
    let sam = computer(&wire, 6).await;
    let (seed, _) = made::new_group(&sam.node, name("Trip"), name("Sam"), None, &[])
        .await
        .expect("Sam makes a group");
    let trip = seed.id();
    let ana = computer(&wire, 7).await;
    let made = sam.node.host().link(&trip, false, None, None);
    let made = made.expect("Sam makes a link");
    let sent = Link::parse(&client_link(&made.token)).unwrap();
    ana.node
        .host()
        .join(&sent, &name("Ana"))
        .await
        .expect("Ana joins");
    assert_eq!(leave_from(&ana.node, &trip).await, Outcome::Left);
    let asked = cli::Verb::Link {
        group: "Trip".into(),
        origin: None,
        device: false,
        relays: Vec::new(),
    };
    let refused = cli::asked(&Running(&ana), asked, &no_relay())
        .await
        .unwrap_err();
    let said = (refused.to_string(), refused.exit_code());
    let words = "you are not in Trip on this computer, so you cannot send its link";
    assert_eq!(said, (words.to_string(), 1));
}
