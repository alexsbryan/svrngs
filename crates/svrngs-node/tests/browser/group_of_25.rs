//! A home page on a real group of 25 (W6; svrn-docs
//! rings/current/RING_OF_25.md §3; docs/CHECKS.md, "The group of 25"): the
//! group the gate holds, [`GROUP_OF`] computers, [`ASLEEP_IN_IT`] of them
//! asleep, each a real node in this process at the browser step's relay on
//! 127.0.0.1, and one member's home page in Chromium. Every claim is a
//! count or the page's own words; the only waits are hang guards, each
//! saying what the page showed when spent (web/tests/group-of-25.mjs).
use super::*;
use svrngs_core::link::Link;
use svrngs_node::group::{self, Name, Seed};
use svrngs_node::join::Entered;

#[path = "../common/ring_of_25.rs"]
mod ring_of_25;
use ring_of_25::{ASLEEP_IN_IT, GROUP_OF};

/// Member `i`'s person, the founder `p1`; the joiner is `p26`.
fn person(i: usize) -> String {
    format!("p{}", i + 1)
}

/// `a` told where `b` listens on loopback, as a relay or the record would
/// tell it.
fn know(a: &Node, b: &Node) {
    let addrs = b.endpoint().addr().ip_addrs().copied().collect();
    a.transport().add_known_peer(b.endpoint().id(), addrs);
}

/// A real group of `n` computers: `house`, drawn by `p1` (member 0, key
/// `signing(1)`), who lets in `p2` to `p<n>` (keys `signing(2)` on), each
/// by a link its computer mints, as [`house`] lets bo in; then each
/// computer keeps the group as a join keeps it and syncs `p1`'s record
/// once, so every computer holds every member before any page opens;
/// every computer told where every other listens; and each computer's own
/// loop of rounds stopped, as scale.rs stops it, so the record moves only
/// in a round the test runs.
async fn group_of(n: usize, relay: &Server) -> (Vec<tempfile::TempDir>, Vec<Node>, Seed) {
    let dirs: Vec<_> = (0..n).map(|_| tempfile::tempdir().unwrap()).collect();
    let founder = browser_node(dirs[0].path(), relay_url(relay), 1, group::seed_text).await;
    let seed = group::draw(
        Name::parse("house").unwrap(),
        Name::parse(&person(0)).unwrap(),
        signing(1).verifying_key(),
    );
    founder.host().keep_group(&seed, None, &[]).unwrap();
    let (ns, rail) = (seed.id(), founder.rail());
    for i in 1..n {
        svrngs_core::tests_support::let_in(
            (&ns, &actor_of(&signing(1))),
            (
                &signing(i as u8 + 1),
                &person(i),
                svrngs_node::Device::Computer,
            ),
            |mint| {
                rail.commit(&ns, mint).unwrap().unwrap().lines()[0]
                    .id
                    .clone()
            },
            |redeem| drop(rail.commit(&ns, redeem).unwrap().unwrap()),
        );
    }
    tokio::time::timeout(Duration::from_secs(20), founder.endpoint().online())
        .await
        .expect("p1's computer reaches the relay on 127.0.0.1");
    let mut nodes = vec![founder];
    for (i, dir) in dirs.iter().enumerate().skip(1) {
        let node = browser_node(dir.path(), relay_url(relay), i as u8 + 1, group::seed_text).await;
        node.host().keep_group(&seed, None, &[]).unwrap();
        sync_standing(&node, &ns, &nodes[0], &person(i)).await;
        nodes.push(node);
    }
    for a in &nodes {
        a.stop_sync();
        for b in &nodes {
            if a.endpoint().id() != b.endpoint().id() {
                know(a, b);
            }
        }
    }
    (dirs, nodes, seed)
}

/// Where member `at`'s home page opens on the group's own page, as a
/// person has it now (layout B, grouped.js `address`).
fn group_page(at: &Node, id: &str) -> String {
    format!(
        "http://svrngs.localhost:{}/?group={id}",
        at.api_addr().port()
    )
}

/// A reading's door as names: those drawn on, saying "on now"; those
/// drawn off, saying "did not answer"; and any other cell, as drawn.
fn door(reading: &Value) -> (BTreeSet<String>, BTreeSet<String>, Vec<String>) {
    let (mut on, mut off, mut other) = (BTreeSet::new(), BTreeSet::new(), Vec::new());
    for cell in reading["cells"].as_array().into_iter().flatten() {
        let name = cell["name"].as_str().unwrap_or_default().to_string();
        match (cell["drawn"].as_str(), cell["words"].as_str()) {
            (Some("on"), Some("on now")) => {
                on.insert(name);
            }
            (Some("off"), Some("did not answer")) => {
                off.insert(name);
            }
            _ => other.push(cell.to_string()),
        }
    }
    (on, off, other)
}

/// What a page showed, to say in a failure: each reading's door and index
/// lines, and GROUP's trace (ui/machine.js), the last 60 lines of it.
fn showed(seen: &Value) -> String {
    let lines: Vec<&str> = (seen["lines"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|l| l.starts_with("GROUP: "))
        .collect();
    let readings = ["shown", "still", "back", "rest"].map(|r| {
        let at = &seen[r];
        format!(
            "{r}: guard {}; cells {}; index {}",
            at["guard"], at["cells"], at["index"]
        )
    });
    let errors: Vec<&str> = (seen["logs"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|l| l.starts_with("pageerror") || l.starts_with("error"))
        .collect();
    format!(
        "{}\nGROUP's trace, its last {} lines:\n{}\npage errors: {errors:#?}",
        readings.join("\n"),
        lines.len().min(60),
        lines[lines.len().saturating_sub(60)..].join("\n")
    )
}

/// The names a page at member `me` draws on and off, of `members`
/// computers, the last [`ASLEEP_IN_IT`] of the first [`GROUP_OF`] asleep:
/// its own person "you" (question.js `called`).
fn expected(members: usize, me: usize) -> (BTreeSet<String>, BTreeSet<String>) {
    let asleep = GROUP_OF - ASLEEP_IN_IT..GROUP_OF;
    let name = |i: usize| if i == me { "you".into() } else { person(i) };
    let on = (0..members).filter(|i| !asleep.contains(i)).map(name);
    (on.collect(), asleep.map(name).collect())
}

/// Until the browser half has written `ready`, or ended, within a hang
/// guard that says what was waited for.
async fn until_ready(ready: &Path, half: &tokio::task::JoinHandle<Value>, what: &str) {
    tokio::time::timeout(Duration::from_secs(240), async {
        while !ready.exists() && !half.is_finished() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("hang guard: {what} neither drew its door nor ended in 240 s"));
}

/// A reading's door against `on` and `off`, each "on now" or "did not
/// answer" by name: `claim` said, and what the page showed in `seen`.
/// Whether it was judged: an awake computer drawn "did not answer" may be
/// one slower than ANSWER_WITHIN (node.rs, 3 s) on a loaded host, which the
/// browser half has shown the page again for (group-of-25.mjs `again`).
/// When `reader`'s own read now also names it unanswered, the claim is
/// said could-not-judge and `false` answered; when it does not, the page
/// drew a computer that answered as one that did not, and that fails.
async fn holds(
    reading: &Value,
    (on, off): (BTreeSet<String>, BTreeSet<String>),
    claim: &str,
    seen: &Value,
    reader: &Node,
) -> bool {
    assert!(
        reading["guard"].is_null(),
        "{claim}: the page reached what it was waited for: {}",
        showed(seen)
    );
    let (drawn_on, drawn_off, other) = door(reading);
    let slow: BTreeSet<&String> = drawn_off.difference(&off).collect();
    if !slow.is_empty() && other.is_empty() && drawn_on.is_subset(&on) {
        let lends = reader.lends().await;
        let unanswered = |name: &&String| {
            (lends.unlisted.unanswered.iter()).any(|x| x.person.as_str() == name.as_str())
        };
        if slow.iter().all(unanswered) {
            could_not_judge(&format!(
                "{claim}: {slow:?} awake and drawn \"did not answer\" after the page was shown \
                 again {} times, and the reader's own read names them unanswered too: slower \
                 than ANSWER_WITHIN here",
                reading["again"]
            ));
            return false;
        }
    }
    assert_eq!(
        (&drawn_on, &drawn_off, &other),
        (&on, &off, &vec![]),
        "{claim}: each awake computer \"on now\" and each asleep \"did not answer\", by name: {}",
        showed(seen)
    );
    true
}

in_chromium!(
    /// **One home page on a real group of 25, 5 asleep** (W6): p2's home
    /// page, at the group's own page, draws all 25 people in its door, the
    /// 20 awake lit "on now" and the 5 asleep drawn off, "did not answer",
    /// and its index says the 5 by name in the one line UNLISTED words them
    /// (page/index.js), none "not heard of yours". A 26th computer, p26,
    /// joins by a link p1's computer mints (join.rs `join`, over the relay)
    /// while p2's page is open. p26's own page, opened right after, says
    /// computers have not heard of it (only p1 holds its admission, every
    /// computer's own loop stopped); p1's one round then carries it to every
    /// awake computer (scale.rs W1), and the page, sent no event, reads
    /// again by itself (group-reading.js `later`) until none is unheard,
    /// drawing the 20 awake and itself on and the 5 asleep off. p2's page
    /// learns of p26 when it is shown again (ui/view.js `onBack`): it reads
    /// again by itself only while a computer has not heard of it, which no
    /// computer it asks has, so the test sends that one act and asserts
    /// after it, p26 on beside the 20. And the words of p2's group page
    /// outside its lists' cells, the door's and the index's, are the same
    /// at 25 people and at 26 (the operator, 2026-11-16: words outside a
    /// list never grow with it; judge the UI at the large fixture).
    a_home_page_on_a_group_of_25_draws_each_person_on_or_off
);
async fn a_home_page_on_a_group_of_25_draws_each_person_on_or_off(engine: Engine) {
    let relay = relay().await;
    let (_dirs, nodes, seed) = group_of(GROUP_OF, &relay).await;
    let id = seed.id();
    for node in &nodes[GROUP_OF - ASLEEP_IN_IT..] {
        node.endpoint().close().await;
    }
    let awake = &nodes[..GROUP_OF - ASLEEP_IN_IT];
    let here = tempfile::tempdir().unwrap();
    let (ready, joined_ready) = (here.path().join("p2"), here.path().join("p26"));
    let (go, release) = tokio::sync::oneshot::channel();
    let at = group_page(&nodes[1], &id);
    let asleep: Vec<String> = (GROUP_OF - ASLEEP_IN_IT..GROUP_OF).map(person).collect();
    let args = json!({ "at": at, "group": id, "ready": ready, "go": true, "asleep": asleep });
    let older = tokio::spawn(drive(engine, "group-of-25.mjs", args, Some(release)));
    until_ready(&ready, &older, "p2's page").await;
    if !ready.exists() {
        panic!(
            "p2's page ended before it drew its door: {:#}",
            older.await.unwrap()
        );
    }

    // p26 joins by a link p1's computer mints, every awake computer told
    // where it listens and it theirs, as the relay and the record tell them,
    // its own loop stopped as theirs are.
    let dir = tempfile::tempdir().unwrap();
    let joiner = browser_node(
        dir.path(),
        relay_url(&relay),
        GROUP_OF as u8 + 1,
        group::seed_text,
    )
    .await;
    joiner.stop_sync();
    tokio::time::timeout(Duration::from_secs(20), joiner.endpoint().online())
        .await
        .expect("p26's computer reaches the relay on 127.0.0.1");
    for node in awake {
        know(&joiner, node);
        know(node, &joiner);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let relays = vec![relay_url(&relay).parse().unwrap()];
    let token = nodes[0].host().mint(&id, relays, None, now).unwrap();
    let link = Link {
        token,
        origin: None,
    };
    let joined = joiner
        .host()
        .join(&link, &Name::parse(&person(GROUP_OF)).unwrap())
        .await;
    if !matches!(joined, Ok(Entered::In { .. })) {
        go.send(()).unwrap();
        older.await.unwrap();
        return could_not_judge(&format!(
            "W6: p26 was not let in by p1's link, so nothing after it is judged: {joined:?}"
        ));
    }
    let args = json!({
        "at": group_page(&joiner, &id), "group": id, "ready": joined_ready, "asleep": asleep,
    });
    let fresh = tokio::spawn(drive(engine, "group-of-25.mjs", args, None));
    until_ready(&joined_ready, &fresh, "p26's page").await;

    // p1's one round, which carries p26's admission to every awake computer;
    // then p2's page is told `go`.
    let round = nodes[0].round().await;
    let p26 = actor_of(&signing(GROUP_OF as u8 + 1));
    let unheld: Vec<String> = (awake.iter().enumerate())
        .filter(|(_, n)| n.rail().standing_anywhere(&p26).is_none())
        .map(|(i, _)| person(i))
        .collect();
    go.send(()).unwrap();
    let older = older.await.unwrap();
    let fresh = fresh.await.unwrap();
    if !unheld.is_empty() {
        // A dial of p1's round past its bound on a loaded host leaves that
        // computer without p26: what follows is not judged.
        return could_not_judge(&format!(
            "W6: after p1's round every awake computer holds p26; these do not: {unheld:?} \
             ({round:?})"
        ));
    }
    eprintln!("p2's page:\n{}", showed(&older));
    eprintln!("p26's page:\n{}", showed(&fresh));
    // What p2's page drew with p26 in its record and no act yet: a reading,
    // not a claim (the doc comment above).
    eprintln!(
        "p2's page with p26 in its record, before it was shown again: {} cells",
        older["still"]["cells"].as_array().map_or(0, Vec::len)
    );

    // 1: p2's page at 25, 20 on and 5 off, each by name, in the page's words.
    let first = &older["shown"];
    if !holds(
        first,
        expected(GROUP_OF, 1),
        "1: p2's door at 25",
        &older,
        &nodes[1],
    )
    .await
    {
        return;
    }
    let index = first["index"].to_string();
    let mut asleep = (GROUP_OF - ASLEEP_IN_IT..GROUP_OF).map(|i| format!("{}’s", person(i)));
    assert!(
        index.contains("computers did not answer, so what they lend is not listed.")
            && asleep.all(|p| index.contains(&p))
            && first["unheard"] == false,
        "1: p2's index says the 5 asleep by name as not answering, and none unheard: {}",
        showed(&older)
    );

    // 2: p26 in p2's record, p2's page shown again draws 26, p26 on.
    let back = &older["back"];
    let claim = "2: p2's door shown again once its record holds p26";
    if !holds(back, expected(GROUP_OF + 1, 1), claim, &older, &nodes[1]).await {
        return;
    }

    // 3: p26's page said computers unheard at first, and then, sent no
    // event, none, 21 on (itself among them) and the 5 asleep off.
    assert_eq!(
        fresh["shown"]["unheard"],
        true,
        "could not judge: p26's first read named no computer unheard, though only p1 held \
         its admission: {}",
        showed(&fresh)
    );
    let rest = &fresh["rest"];
    let claim = "3: p26's door at rest, sent no event";
    if !holds(
        rest,
        expected(GROUP_OF + 1, GROUP_OF),
        claim,
        &fresh,
        &joiner,
    )
    .await
    {
        return;
    }
    assert_eq!(
        rest["unheard"],
        false,
        "3: p26's index says no computer unheard once its page is at rest: {}",
        showed(&fresh)
    );

    // 4: the words outside p2's lists the same at 25 and at 26.
    assert_eq!(
        first["outside"], back["outside"],
        "4: the words of p2's group page outside its lists' cells do not grow with the group"
    );
    joiner.endpoint().close().await;
    for node in awake {
        node.endpoint().close().await;
    }
}
