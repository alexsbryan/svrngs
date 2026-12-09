//! Movie night (svrn-docs rings/demo/b.md): a device in the room reaches a lend through the computer it was opened on (room.rs); nobody
//! makes an account.

use serde_json::{json, Value};
use svrngs_node::room::Served;

use crate::films::{node, Jellyfin};
use crate::harness::{relay_url, Engine};
use crate::people::{at_page_host, Scene};

/// Demo B's bar from the link to the film on the TV (svrn-docs rings/demo/b.md): a
/// reading's line, never a claim.
const MINUTES_3: std::time::Duration = std::time::Duration::from_secs(180);
/// Demo B's bar for each of a pause, a seek and playing on, from the phone.
const SECONDS_10: std::time::Duration = std::time::Duration::from_secs(10);

/// `scheme://host:port` of the room's address `at`, as a browser writes a
/// response's origin.
fn origin(at: &str) -> &str {
    let host = at.find("://").map_or(0, |i| i + 3);
    at[host..].find('/').map_or(at, |end| &at[..host + end])
}

/// Chromecast's sender script, which jellyfin-web asks of Google on every
/// page it draws.
const CAST_SENDER: &str = "https://www.gstatic.com/cv/js/sender/v1/cast_sender.js";

/// Jellyfin's users by name, as Sam's own token reads them.
pub(crate) async fn users(jf: &Jellyfin) -> Vec<String> {
    let token = jf.read("secrets/admin_token");
    let auth = format!(
        r#"MediaBrowser Client="scenes", Device="Sam computer", DeviceId="scenes", Version="1", Token="{token}""#
    );
    let got = reqwest::Client::new()
        .get(format!("{}/Users", jf.at()))
        .header("authorization", auth)
        .send();
    let got = got.await.unwrap().bytes().await.unwrap();
    let got: Value = serde_json::from_slice(&got).unwrap();
    let names = got.as_array().into_iter().flatten();
    let mut names: Vec<String> = names
        .map(|u| u["Name"].as_str().unwrap_or_default().to_string())
        .collect();
    names.sort();
    names
}

scene!(
    /// Planted, watched failing: `serves` answering `Served::Elsewhere` (hand edit, reverted). `Served::Unread` is
    /// never-ran, with svrngs's words.
    night
);
async fn night(engine: Engine) {
    evening("night", engine, false).await
}

scene!(
    /// The evening played: the playback step's (scripts/check.sh
    /// `playback`, which runs `night_played::` alone, and the scenes step
    /// skips it).
    night_played
);
async fn night_played(engine: Engine) {
    evening("night_played", engine, true).await
}

/// The evening, as `name`: `played`, the film playing on the TV and Ana
/// pausing and seeking it; else up to the TV receiving its stream.
async fn evening(name: &str, engine: Engine, played: bool) {
    let scene = Scene::new(name, engine).await;
    let jf = match Jellyfin::up(scene.scratch("jellyfin")).await {
        Ok(jf) => jf,
        Err(why) => return scene.never_ran(&why),
    };
    let (page, _served) = scene.page().await;
    let at = relay_url(&scene.relay);

    // Before the evening. Sam makes House on the page's address, lends
    // Jellyfin, and makes the room its account.
    let sam = scene
        .start(
            "Sam",
            &[
                "new", "House", "--as", "Sam", "--origin", &page, "--relay", &at,
            ],
        )
        .await;
    let group = sam.group_named("House").await;
    let port = jf.port.to_string();
    let shared = scene
        .command(
            &sam,
            &["share", &port, "--kind", "jellyfin", "--group", "House"],
            "\n",
        )
        .await;
    let how = shared
        .lines()
        .find(|l| l.contains("asks each person to sign in once"))
        .unwrap_or_else(|| panic!("share tells Sam nothing of accounts: {shared}"));
    let secrets = jf.scratch.join("r/secrets");
    let secrets = ("SECRETS", secrets.to_string_lossy().to_string());
    let made = node(
        "lender.mjs",
        &[how, &jf.at(), "sam", "room"],
        &[secrets.clone()],
    )
    .await;
    assert!(
        made.get("stopped").is_none(),
        "Sam makes the room's account: {made:#}"
    );
    let before = users(&jf).await;

    // Dee joins on a computer and turns Sam's Jellyfin on for the room.
    let links = sam
        .on_home_page("/link", &json!({ "group": group, "device": false }))
        .await;
    let link = links["client"].as_str().unwrap();
    let dee = scene.joins("Dee", link, "House").await;
    // Dee's phone link, from her home page: her computer keeps no page of House's, so the link alone; on the group's
    // page it is `<page>#<token>` (link.rs).
    let device = json!({ "group": group, "device": true });
    let hers = dee.on_home_page("/link", &device).await;
    let token = hers["client"]
        .as_str()
        .unwrap()
        .trim_start_matches("svrngs://join/");
    let hers = json!(format!("{page}#{token}"));
    dee.lent_by(&group, "Sam", "jellyfin").await;
    let said = scene.command(&dee, &["room", "jellyfin"], "").await;
    // The room is served on the network a computer reads (room.rs `serves`); where that network is unreadable or has no
    // address, the evening is never-ran.
    for unserved in [Served::Unread, Served::NoAddress] {
        if said.contains(&unserved.said()) {
            return scene.never_ran(&format!(
                "this host's network cannot be served on: svrngs says {:?}",
                unserved.said()
            ));
        }
    }
    let line = said.lines().find(|l| l.starts_with("Sam's jellyfin: "));
    let room = line
        .and_then(|l| l.split_whitespace().find(|w| w.starts_with("http://")))
        .unwrap_or_else(|| panic!("Dee's computer opens Sam's jellyfin to the room: {said}"));
    let env = [
        secrets,
        ("JF", jf.at()),
        ("ADMIN", jf.read("secrets/admin_token")),
        (
            "DUMP",
            scene.scratch("received").to_string_lossy().to_string(),
        ),
    ];
    // The TV's profile is kept on disk, as a TV app keeps its sign-in; at a path with `..`, Chromium opened no
    // indexedDB store and the TV forgot it.
    let profile = scene.scratch("tv");
    std::fs::create_dir_all(&profile).unwrap();
    let profile = profile.canonicalize().unwrap();
    // The page's links as a phone's browser reaches the page (people.rs
    // `at_page_host`).
    let args = |link: &Value, people: Value| {
        at_page_host(
            json!({
                "room": room, "link": link, "server": jf.env("SERVER"),
                "profile": profile, "account": "room", "people": people,
                "until": if played { Value::Null } else { json!("streamed") },
            })
            .to_string(),
        )
    };

    // The TV, at the room's address, signed in by Quick Connect from
    // Dee's phone, nothing typed on the TV.
    let tv = node("night.mjs", &["tv", &args(&hers, json!([]))], &env).await;
    eprintln!("the TV, before the evening: {tv:#}");
    assert!(
        tv.get("stopped").is_none() && tv["tv_signed_in_ms"].is_number(),
        "the TV is signed in as the room by Dee's phone: {tv:#}"
    );
    assert_eq!(
        tv["kept"]["signed_in_as"], "room",
        "the TV is in Jellyfin as the room: {tv:#}"
    );

    // The evening: Ana, from the link to her film on the TV.
    let device = match engine {
        Engine::Chromium => json!("Pixel 7"),
        Engine::Webkit => Value::Null,
    };
    let ana = json!([{ "name": "Ana", "user": "ana", "engine": engine.as_str(), "device": device, "film": "Test Pattern Two", "film_id": jf.env("TWO") }]);
    let night = node("night.mjs", &["five", &args(&links["https"], ana)], &env).await;
    eprintln!("the evening: {night:#}");
    assert!(night.get("stopped").is_none(), "{night:#}");
    let ana = &night["people"][0];
    // night.mjs stops a turn at the first state it did not reach, and
    // names it: said first, the readings it kept after.
    if let Some(stopped) = ana["stopped"].as_str() {
        panic!("Ana's evening stopped: {stopped}; {ana:#}");
    }
    if played {
        // Play, pause, seek and play were each reached inside the hang guard (an unreached state stopped the turn
        // above); how soon each was is a reading.
        let ms = |v: &Value| v.as_u64().map(std::time::Duration::from_millis);
        let clock = ms(&ana["clock_ms"]).expect("the film plays on the TV, timed from the link");
        crate::timing::timing("link-to-film-on-the-tv", clock, Some(MINUTES_3));
        assert_eq!(
            ana["remote_control_offered"], true,
            "Ana's phone offers the TV's Remote Control: {ana:#}"
        );
        for step in ["paused", "sought", "played_on"] {
            let took = ms(&ana[step]["ms"]).unwrap_or_else(|| {
                panic!("Ana's phone has the TV {step}, within the hang guard: {ana:#}")
            });
            crate::timing::timing(&format!("tv-{step}"), took, Some(SECONDS_10));
        }
    } else {
        // The TV received her film at the room's address, and asked nowhere
        // else: it reaches the lend through Dee's computer alone.
        assert!(
            ana["streamed"]["ms"].is_number(),
            "the TV receives Ana's film after her Play: {ana:#}"
        );
        assert_eq!(
            ana["streamed"]["origin"].as_str(),
            Some(origin(room)),
            "the TV's film comes from the room's address: {ana:#}"
        );
        // Except jellyfin-web's Google Chromecast sender script, asked on every page (svrn-docs
        // rings/demo/runs/flakes/2026-11-12/mac/scenes.log); not a lend's.
        let elsewhere: Vec<&Value> = (night["asked"]["elsewhere"].as_array().into_iter())
            .flatten()
            .filter(|a| a["url"] != CAST_SENDER)
            .collect();
        assert!(
            elsewhere.is_empty(),
            "the TV asks nothing off the room's address: {night:#}"
        );
    }

    // Nobody made an account.
    assert_eq!(
        users(&jf).await,
        before,
        "Jellyfin's users are those Sam made"
    );
    drop((sam, dee, jf));
}
