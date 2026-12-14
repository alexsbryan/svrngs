//! A visit made with a link in any chat (guests-link; GUESTS.md §3.9, §5; operator, 2026-10-18). The browser half is
//! `web/tests/visit.mjs`.

use super::*;

/// Whose computer Kim's is, Bo's and Cy's, and the key of a group of Sam's
/// own, kept on Sam's page.
const KIM: u8 = 1;
const BO: u8 = 7;
const CY: u8 = 8;
const OWN: u8 = 9;

in_webkit!(
    /// A visit by a link (guests-link): Sam, Kim's guest, watches Kim's Jellyfin as "Sam (Kim's guest)" for 48 hours;
    /// plants of (b) let nobody else in.
    sam_opens_the_link_kim_sent_and_watches_kims_film_as_kims_guest
);
async fn sam_opens_the_link_kim_sent_and_watches_kims_film_as_kims_guest(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let kim = computer(dir.path(), &relay, &signing(BO), KIM, "Kim").await;
    svrngs_core::tests_support::let_in_by(NS, &signing(CY), "Cy", |act| {
        let act = svrngs_core::tests_support::Fixture { act };
        kim.rail().commit(NS, &act).unwrap().unwrap().lines()[0]
            .id
            .clone()
    });
    let mp4 = dir.path().join("title.mp4");
    let size = film(&mp4);
    let (film_origin, film_heads) = origins::kept_range_origin(mp4.clone(), size).await;
    let html = "<!doctype html><title>Jellyfin</title>\
                <video src=\"title.mp4\" playsinline preload=\"auto\"></video>";
    let jellyfin = one_origin(page_origin(html).await, film_origin).await;
    lend(dir.path(), "jellyfin", jellyfin.port());
    // Lent to another group Kim stands in, never to House: its name reaches no visit made in House (LENDING_SCOPE).
    let lends = svrngs_node::lend::lends_dir(dir.path());
    let elsewhere = json!({ "groups": ["0".repeat(64)], "port": jellyfin.port(), "kind": "k", "limit": 3, "refused": [] });
    std::fs::write(
        lends.join("elsewhere.json"),
        svrngs_node::node::approving(&elsewhere),
    )
    .unwrap();

    // Kim's browser, opened at Kim's home page as svrngs opens it.
    let kims_home = crate::drive::opens(&json!(kim.api_addr().to_string()));
    let mut half = tokio::process::Command::new("node")
        .arg(repo().join("web/tests/visit.mjs"))
        .arg(json!({ "engine": engine.as_str(), "site": site(), "film": film_args() }).to_string())
        .env("SVRNGS_BROWSERS", crate::harness::browsers())
        .env("SVRNGS_OPENS", kims_home.to_string())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs: the browser tests need Node 24 or later");
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};
    let mut out = tokio::io::BufReader::new(half.stdout.take().unwrap()).lines();
    let first = out
        .next_line()
        .await
        .unwrap()
        .expect("the browser half prints its origin");
    let origin: Value = serde_json::from_str(&first).unwrap();
    let origin = origin["origin"].as_str().unwrap().to_string();
    // The group's links open on the page the browser half serves, as
    // `svrngs new --origin` keeps it.
    let group = kim.rail().group_dir(NS).unwrap();
    std::fs::write(group.join(svrngs_node::invite::ORIGIN_FILE), &origin).unwrap();
    let home = format!("http://svrngs.localhost:{}/", kim.api_addr().port());
    let mut stdin = half.stdin.take().unwrap();
    let own = hex::encode(signing(OWN).to_bytes());
    let told =
        json!({ "home": home, "name": "Sam", "open": "jellyfin", "group": NS, "ownKey": own });
    stdin
        .write_all(format!("{told}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();
    let mut last = None;
    while let Some(line) = out.next_line().await.unwrap() {
        last = Some(line);
    }
    let mut stderr = String::new();
    half.stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .await
        .unwrap();
    let status = half.wait().await.unwrap();
    assert!(
        status.success(),
        "the browser half failed ({status}):\n{stderr}"
    );
    let seen: Value = serde_json::from_str(&last.expect("the browser half printed")).unwrap();
    let mut shown = seen.clone();
    shown["logs"] = json!(format!(
        "{} lines",
        seen["logs"].as_array().map_or(0, Vec::len)
    ));
    eprintln!("the visit's run: {seen:#}");

    // Kim kept the starting length (none past 48 hours offered) and got a link whose secret stays in the fragment,
    // carried by no request.
    assert_eq!(seen["length"], "48 hours", "{shown:#}");
    let listed = seen["listed"].to_string();
    assert!(
        !listed.contains("elsewhere"),
        "a lend lent only to another group is listed to House's guest: {listed}"
    );
    let hours = |l: &Value| (l.as_str()?.strip_suffix(" hours")?.parse::<i64>()).ok();
    let lengths = seen["lengths"].as_array().cloned().unwrap_or_default();
    assert!(
        !lengths.is_empty() && lengths.iter().all(|l| hours(l).is_some_and(|h| h <= 48)),
        "{shown:#}"
    );
    assert_eq!(seen["secretAsked"], json!([]), "{shown:#}");
    let link = seen["link"].as_str().unwrap_or_default();
    // A guest's link, `<page>#visit=<token>`: its token a join link's.
    assert!(link.starts_with(&format!("{origin}#visit=")), "{shown:#}");
    let token = svrngs_core::link::Link::parse(&link.replacen("#visit=", "#", 1))
        .expect("the link shown is a link")
        .token;
    assert_eq!(token.issuer, signing(KIM).verifying_key(), "{shown:#}");

    // Sam asked their name once, and in as Kim's guest.
    assert_eq!(seen["askedAgain"], false, "{shown:#}");
    assert!(
        seen["status"]
            .as_str()
            .is_some_and(|s| s.contains("Kim’s guest")),
        "{shown:#}"
    );
    assert!(
        at_origin(&seen["opened"], &label(KIM, "jellyfin")),
        "{shown:#}"
    );
    film_answered(&seen["answered"], &mp4, "Kim's film must reach Sam", &shown);

    // Jellyfin told Sam, as Kim's guest, never Kim.
    let heads = film_heads.lock().unwrap().clone();
    assert!(!heads.is_empty(), "{shown:#}");
    for head in &heads {
        assert_eq!(
            told_in(head, "x-svrngs-person").as_deref(),
            Some("Sam (Kim's guest)"),
            "{head}"
        );
        assert_ne!(
            told_in(head, "x-svrngs-key"),
            Some(actor_of(&signing(KIM))),
            "{head}"
        );
    }

    // Ana is let in nowhere, at a 72-hour link or at Sam's after Sam; Sam, at the link again, sees the visit, then that
    // it ended; Sam's group stays apart.
    let refused = "This link lets nobody in. Ask for a new one.";
    assert_eq!(seen["anaLong"], refused, "{shown:#}");
    assert_eq!(seen["anaAgain"], refused, "{shown:#}");
    assert_eq!(seen["again"]["asked"], false, "{shown:#}");
    assert_eq!(seen["again"]["status"], seen["status"], "{shown:#}");
    assert_eq!(seen["ended"]["asked"], false, "{shown:#}");
    assert!(
        seen["ended"]["status"]
            .as_str()
            .is_some_and(|s| s.starts_with("Your visit as Kim’s guest ended")),
        "{shown:#}"
    );
    assert_eq!(seen["groups"], json!(["own"]), "{shown:#}");

    // One visit in Kim's record, Sam's, 48 hours from its act, its key
    // made for it, never the key of Sam's own group.
    let register = kim.rail().register(NS).unwrap();
    let visits: Vec<_> = register.visits.values().collect();
    assert_eq!(visits.len(), 1, "{visits:#?}");
    let sam = visits[0];
    assert_eq!(sam.visit.guest.as_str(), "Sam", "{sam:#?}");
    assert_ne!(sam.visit.key, actor_of(&signing(OWN)), "{sam:#?}");
    assert_eq!(sam.host, actor_of(&signing(KIM)), "{sam:#?}");
    let length = sam.visit.until - sam.at;
    assert!(
        (svrngs_core::VISIT_LONGEST - 5..=svrngs_core::VISIT_LONGEST).contains(&length),
        "48 hours from when Sam opened the link, not {length} s: {sam:#?}"
    );
    assert!(
        heads
            .iter()
            .all(|h| told_in(h, "x-svrngs-key") == Some(sam.visit.key.clone())),
        "Jellyfin told Sam's visit key: {heads:#?}"
    );
    drop(kim);
}
