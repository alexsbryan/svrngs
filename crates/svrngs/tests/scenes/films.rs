//! Films (svrn-docs rings/demo/a.md): Sam lends his Jellyfin, two people stream different films at once; a lend carries nothing of its
//! lender's sign-in.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{json, Value};
use tokio::io::AsyncBufReadExt as _;

use crate::harness::{browsers, repo, Engine};
use crate::people::{Person, Scene};

/// check.sh `<step> <scratch> <out>`, with Jellyfin on `port`, its films
/// `media`'s when one is named (check.sh `MEDIA`), else its own.
async fn check(
    step: &str,
    scratch: &Path,
    port: u16,
    media: Option<&Path>,
) -> std::process::Output {
    let script = repo().join("apps/jellyfin/check/check.sh");
    let mut run = tokio::process::Command::new(script);
    run.args([
        step,
        &scratch.join("r").to_string_lossy(),
        &scratch.join("out").to_string_lossy(),
    ])
    .env("JF_PORT", port.to_string());
    if let Some(media) = media {
        run.env("MEDIA", media);
    }
    crate::people::ended(&format!("check.sh {step}"), run).await
}

/// Sam's scratch Jellyfin, its films and his account, up on `port`;
/// stopped by check.sh `down` when dropped.
pub struct Jellyfin {
    pub scratch: PathBuf,
    pub port: u16,
}

impl Jellyfin {
    /// Or check.sh's words where this computer has no Jellyfin (its exit
    /// 4): where Jellyfin is installed has one home, check.sh `JF_BIN`.
    pub async fn up(scratch: PathBuf) -> Result<Jellyfin, String> {
        Jellyfin::up_with(scratch, None).await
    }

    /// As [`Jellyfin::up`], its library the films in `media`: the three
    /// test patterns check.sh looks up by name among them.
    pub async fn up_with(scratch: PathBuf, media: Option<&Path>) -> Result<Jellyfin, String> {
        // Its library's path as Jellyfin keeps it, with no `..` in it: a
        // library at `crates/svrngs/../../target/…` scans to no films.
        std::fs::create_dir_all(&scratch).unwrap();
        let scratch = scratch.canonicalize().unwrap();
        // A port nothing holds now, for this engine's Jellyfin alone.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let jf = Jellyfin { scratch, port };
        let ran = check("jellyfin", &jf.scratch, port, media).await;
        if ran.status.code() == Some(4) {
            return Err(String::from_utf8_lossy(&ran.stderr).trim().to_string());
        }
        assert!(
            ran.status.success(),
            "Sam's Jellyfin did not come up: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        Ok(jf)
    }

    pub fn at(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// What check.sh wrote to `<scratch>/r/<file>`.
    pub fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.scratch.join("r").join(file)).unwrap()
    }

    /// `key` of the films and the server check.sh found (its env).
    pub fn env(&self, key: &str) -> String {
        let env = self.read("env");
        let line = env.lines().find_map(|l| l.strip_prefix(&format!("{key}=")));
        line.unwrap_or_else(|| panic!("check.sh's env lacks {key}: {env}"))
            .to_string()
    }
}

impl Drop for Jellyfin {
    fn drop(&mut self) {
        let script = repo().join("apps/jellyfin/check/check.sh");
        let r = self.scratch.join("r");
        let _ = std::process::Command::new(script)
            .args([
                "down",
                &r.to_string_lossy(),
                &self.scratch.join("out").to_string_lossy(),
            ])
            .output();
    }
}

/// `node <script> <args>` of the films check, `env` given: its last line.
pub async fn node(script: &str, args: &[&str], env: &[(&str, String)]) -> Value {
    let mut run = tokio::process::Command::new("node");
    run.arg(repo().join("apps/jellyfin/check").join(script))
        .args(args)
        .env("SVRNGS_BROWSERS", browsers());
    for (k, v) in env {
        run.env(k, v);
    }
    let out = crate::people::ended(script, run).await;
    let said = String::from_utf8_lossy(&out.stdout);
    let line = said.lines().last().unwrap_or_default();
    serde_json::from_str(line).unwrap_or_else(|_| {
        panic!(
            "{script} printed no JSON: {said}{}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Every file under `dir` that holds `secret`.
pub fn holding(dir: &Path, secret: &[u8]) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(holding(&path, secret));
        } else if std::fs::read(&path)
            .unwrap_or_default()
            .windows(secret.len())
            .any(|w| w == secret)
        {
            found.push(path);
        }
    }
    found
}

struct Played {
    scene: Scene,
    sam: Person,
    alex: Person,
    bo: Person,
    group: String,
    seen: Value,
    jf: Jellyfin,
}

scene!(
    /// Planted, watched failing: `SCENES_PLANT=films:token`, Sam's own Jellyfin token kept as the lend's secret, sent
    /// by the door on every request.
    films => {
        let Some(super::Played { scene, sam, alex, bo, group, seen, jf }) = super::films(Engine::Chromium).await else {
            return;
        };
        let sam = crate::usage::demo(&scene, sam, &alex, &group, &seen).await;
        drop((sam, alex, bo, jf));
    }
);
async fn films(engine: Engine) -> Option<Played> {
    let scene = Scene::new("films", engine).await;
    let jf = match Jellyfin::up(scene.scratch("jellyfin")).await {
        Ok(jf) => jf,
        Err(why) => {
            scene.never_ran(&why);
            return None;
        }
    };
    let secrets = jf.scratch.join("r/secrets");

    // 1. Sam makes House and lends his Jellyfin, typing nothing.
    let (sam, group) = scene.founds("Sam", "House").await;
    let port = jf.port.to_string();
    let shared = scene
        .command(
            &sam,
            &["share", &port, "--kind", "jellyfin", "--group", "House"],
            "\n",
        )
        .await;
    if std::env::var("SCENES_PLANT").as_deref() == Ok("films:token") {
        // The plant: Sam's token kept as the lend's secret where the door reads one (lend.rs `secret_dir`), as check.sh
        // `plant token` does; `share` asks none.
        let kept = sam.home.join(".svrngs/secrets/lends/jellyfin");
        std::fs::create_dir_all(&kept).unwrap();
        let device = r#"MediaBrowser Client="svrngs lend", Device="Sam computer", DeviceId="svrngs-lend-token", Version="1""#;
        let token = jf.read("secrets/admin_token");
        let kept = kept.join("authorization");
        std::fs::write(kept, format!("{device}, Token=\"{token}\"")).unwrap();
    }
    assert!(shared.contains("You lend jellyfin"), "{shared}");
    let how = shared
        .lines()
        .find(|l| l.contains("asks each person to sign in once"))
        .unwrap_or_else(|| panic!("share tells Sam nothing of accounts: {shared}"));

    // 2. Sam makes Alex and Bo an account each, as that line says.
    let secrets_env = [("SECRETS", secrets.to_string_lossy().to_string())];
    let made = node(
        "lender.mjs",
        &[how, &jf.at(), "sam", "alex", "bo"],
        &secrets_env,
    )
    .await;
    assert!(
        made.get("stopped").is_none(),
        "Sam makes the accounts: {made:#}"
    );

    // 3. Alex and Bo join, each on a computer of their own.
    let link = sam.invites(&group).await;
    let alex = scene.joins("Alex", &link, "House").await;
    let bo = scene.joins("Bo", &link, "House").await;
    // Each opened by their svrngs, as the home page's link opens it
    // (give-session).
    // Each the lend's address on their own computer, and what opens it.
    let opened = |at: String| crate::people::open_of(&at).expect("svrngs opens it");
    let (alex_lend, alex_at) = opened(alex.lent_by(&group, "Sam", "jellyfin").await);
    let (bo_lend, bo_at) = opened(bo.lent_by(&group, "Sam", "jellyfin").await);

    // Sam's own app client listens before either friend starts a film.
    let script = r#"
        import { svrngs } from './apps/client/svrngs.mjs';
        const answer = await svrngs(process.argv[1]).fetch('/v1/activity');
        if (!answer.ok) throw new Error(`activity answered ${answer.status}`);
        console.log('ready');
        for await (const chunk of answer.body) process.stdout.write(Buffer.from(chunk));
    "#;
    let mut activity = tokio::process::Command::new("node")
        .current_dir(repo())
        .args(["--input-type=module", "-e", script, "--"])
        .arg(sam.home.join(".svrngs"))
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .expect("Sam's app client starts");
    let mut lines = tokio::io::BufReader::new(activity.stdout.take().unwrap()).lines();
    let ready = tokio::time::timeout(crate::timing::HANG_GUARD, lines.next_line())
        .await
        .expect("Sam's client opens the activity feed")
        .unwrap();
    assert_eq!(ready.as_deref(), Some("ready"), "activity: {ready:?}");
    let (sent, mut events) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok(Some(line)) = lines.next_line().await {
            if sent.send(line).is_err() {
                break;
            }
        }
    });

    // 4. Each signs in and plays a film of their own, the other's still
    // open.
    let dump = scene.scratch("received");
    let people = json!({
        "way": "computer", "engine": engine.as_str(), "server": jf.env("SERVER"),
        "until": "streamed",
        "people": [
            { "name": "Alex", "user": "alex", "film": jf.env("ONE"), "at": alex_at },
            { "name": "Bo", "user": "bo", "film": jf.env("TWO"), "at": bo_at },
        ],
    });
    let env = [
        secrets_env[0].clone(),
        ("JF", jf.at()),
        ("ADMIN", jf.read("secrets/admin_token")),
        ("DUMP", dump.to_string_lossy().to_string()),
    ];
    let seen = node("drive.mjs", &[&people.to_string()], &env).await;
    eprintln!("what Alex and Bo saw: {seen:#}");
    assert!(seen.get("stopped").is_none(), "{seen:#}");
    for (who, film, lend) in [("alex", "ONE", &alex_lend), ("bo", "TWO", &bo_lend)] {
        let p = &seen["people"][who];
        assert!(
            p.get("stopped").is_none_or(Value::is_null),
            "{who} gets to their film's stream: {p:#}"
        );
        // Their film's bytes, through their own computer's address of Sam's
        // Jellyfin, not the other's nor Jellyfin's own.
        let streamed = &p["streamed"];
        assert!(
            streamed["ms"].is_number(),
            "{who}'s browser receives their film's stream: {p:#}"
        );
        assert_eq!(
            streamed["origin"],
            format!("http://{lend}"),
            "{who}'s film comes through their own computer's address: {p:#}"
        );
        let path = streamed["path"].as_str().unwrap_or_default().to_lowercase();
        let id = jf.env(film).to_lowercase();
        assert!(
            path.replace('-', "").starts_with(&format!("/videos/{id}/")),
            "{who}'s stream is their own film's, {id}: {p:#}"
        );
        assert_eq!(
            p["signed_in_after"], who,
            "{who} is in Jellyfin as themselves: {p:#}"
        );
    }
    assert_eq!(
        seen["devices_apart"], true,
        "Alex and Bo are each a device of their own: {seen:#}"
    );

    // The stream reports both friends' asks while they play, with body bytes out of Sam's door.
    let mut began = std::collections::HashMap::new();
    let mut streamed = std::collections::HashSet::new();
    let mut sampled = Vec::new();
    while streamed.len() < 2 {
        let line = tokio::time::timeout(crate::timing::HANG_GUARD, events.recv())
            .await
            .unwrap_or_else(|_| panic!("Sam's feed says each film ask: {sampled:?}"))
            .expect("Sam's feed remains open");
        let event: Value = serde_json::from_str(&line).expect("activity is a JSON line");
        if event["direction"] != "asked-of-you" || event["lend"] != "jellyfin" {
            continue;
        }
        if sampled.len() < 12 {
            sampled.push((
                event["state"].clone(),
                event["person"].clone(),
                event["status"].clone(),
                event["out"].clone(),
            ));
        }
        let person = event["person"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !["alex", "bo"].contains(&person.as_str()) {
            continue;
        }
        assert!(!event["id"].is_null(), "an activity id: {event}");
        let id = event["id"].to_string();
        if event["state"] == "began" {
            began.insert(id, person.clone());
        } else if event["state"] == "ended"
            && event["outcome"] == "answered"
            && event["status"] == seen["people"][person.as_str()]["streamed"]["status"]
            && event["in"] == 0
            && began.get(&id).is_some_and(|who| who == &person)
        {
            let mut out = event["out"].as_u64().expect("activity counts body bytes");
            if std::env::var("SCENES_PLANT").as_deref() == Ok("films:activity") {
                out = 0;
            }
            assert!(out > 0, "Sam's feed counts an answered body: {event}");
            streamed.insert(person);
        }
    }
    activity.kill().await.expect("the app client stops");
    let _ = activity.wait().await;

    // Sam's password is in nothing they received, nor in their logs.
    let password = jf.read("secrets/sam_pw");
    let mut held = holding(&dump, password.as_bytes());
    for who in [&alex, &bo] {
        held.extend(holding(&who.home, password.as_bytes()));
    }
    assert!(held.is_empty(), "Sam's password reached them: {held:?}");
    Some(Played {
        scene,
        sam,
        alex,
        bo,
        group,
        seen,
        jf,
    })
}
