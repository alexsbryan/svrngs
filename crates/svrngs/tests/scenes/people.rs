//! The people of a scene: each a `svrngs` of this build, or of another
//! where a scene says so ([`Scene::runs`]), run as the demos' drivers run
//! one (demo/runs/c/dry-2026-10-12-rerun/run.py, `env`), with a `HOME` and so a data dir of its own and nothing else of
//! this computer's environment but its `PATH`; the scene's group made by
//! `svrngs new --relay` at the relay on 127.0.0.1 and joined by `svrngs
//! join` at the link the founder's home page makes, so every act goes
//! through the real door, relay and record. Each svrngs is src/main.rs's
//! but for the build's relays ([`program`]): it meets at the scene's relay
//! and at one more on 127.0.0.1, never one off this host, whose reach is
//! check.sh's `internet` step alone (docs/CHECKS.md, seam R). What each person sees is read
//! in a browser, through `drive` (tests/browser/drive.rs).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use iroh_relay::server::Server;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

use crate::harness::{browsers, relay, relay_url, repo, site, Engine};

/// The traces each person's svrngs keeps in `svrngs.log` in its `HOME`:
/// the door's, the record's, the folder's and an app's database's
/// decisions, and whose a lent program's socket was read as, at debug.
const TRACED: &str =
    "info,door=debug,uid=debug,origin=debug,folder=debug,state=debug,home=debug,removal=debug,svrngs_node::ring_sync=debug,transport=warn";

/// [`TRACED`], and the filters `SCENES_TRACED` names after it, as a run
/// that reads iroh's path choices adds `iroh::_events=debug` (give-redial).
fn traced() -> String {
    match std::env::var("SCENES_TRACED") {
        Ok(more) => format!("{TRACED},{more}"),
        Err(_) => TRACED.to_string(),
    }
}

/// How long a scene waits on a driver process (a node script, a check's
/// shell) before it says the driver hung: for a hung process alone,
/// never a claim. Each driver stops at the first state it did not reach
/// within the hang guard and says which (common/timing.rs), so a run
/// that is not hung is a sum of waits each inside the guard; the longest,
/// night.mjs's evening through person.mjs and tv.mjs, makes under twenty
/// in a row (counted 2026-11-30), so thirty guards cannot undercut one.
pub const DRIVER_HUNG: Duration = Duration::from_secs(crate::timing::HANG_GUARD.as_secs() * 30);

/// `run` to its end, its output; or, past [`DRIVER_HUNG`], killed, and the
/// scene fails saying `what` hung, with the last of what it printed.
pub async fn ended(what: &str, mut run: Command) -> std::process::Output {
    use tokio::io::AsyncReadExt;
    let mut child = run
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap_or_else(|e| panic!("{what} runs: {e}"));
    let kept = |from: Option<Box<dyn tokio::io::AsyncRead + Send + Unpin>>| {
        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = said.clone();
        let reading = tokio::spawn(async move {
            let (mut from, mut chunk) = (from.unwrap(), [0u8; 8192]);
            while let Ok(n @ 1..) = from.read(&mut chunk).await {
                into.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        (said, reading)
    };
    let (out, reading_out) = kept(child.stdout.take().map(|o| Box::new(o) as _));
    let (err, reading_err) = kept(child.stderr.take().map(|e| Box::new(e) as _));
    let said =
        |s: &std::sync::Mutex<Vec<u8>>| String::from_utf8_lossy(&s.lock().unwrap()).into_owned();
    let Ok(status) = tokio::time::timeout(DRIVER_HUNG, child.wait()).await else {
        let _ = child.kill().await;
        let tail = |s: String| {
            s.chars()
                .rev()
                .take(4000)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>()
        };
        panic!(
            "{what} hung: no end within {DRIVER_HUNG:?}, thirty hang guards; its stdout ends {}\nits stderr ends {}",
            tail(said(&out)),
            tail(said(&err))
        );
    };
    let _ = (reading_out.await, reading_err.await);
    let (stdout, stderr) = (out.lock().unwrap().clone(), err.lock().unwrap().clone());
    std::process::Output {
        status: status.unwrap_or_else(|e| panic!("{what} ends: {e}")),
        stdout,
        stderr,
    }
}

/// How many reads `every` apart a scene's wait makes before it says what
/// it did not see: enough to fill the hang guard (common/timing.rs), so
/// load only makes a read later, never the wait shorter.
pub fn tries(every: Duration) -> u32 {
    (crate::timing::HANG_GUARD.as_millis() / every.as_millis()) as u32
}

/// A scene's place: its relay on 127.0.0.1 and its people's homes, under
/// `target/scenes/` (scratch stays under `target/`), kept after a failure
/// so each person's `svrngs.log` can be read.
pub struct Scene {
    pub relay: Server,
    dir: PathBuf,
    /// The program each person whose computer runs another build runs as
    /// `svrngs` ([`Scene::runs`]); everyone else runs [`program`].
    builds: std::sync::Mutex<std::collections::BTreeMap<String, PathBuf>>,
}

impl Scene {
    /// The scene `name` in `engine`, its place emptied first.
    pub async fn new(name: &str, engine: Engine) -> Scene {
        let dir = repo().join(format!("target/scenes/{name}-{}", engine.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scene {
            relay: relay().await,
            dir,
            builds: Default::default(),
        }
    }

    /// `name`'s computer runs `build` as `svrngs` from its next start on, as
    /// an install of another release puts one in place; [`program`] again
    /// with none, as an upgrade to this build does.
    pub fn runs(&self, name: &str, build: Option<PathBuf>) {
        let mut builds = self.builds.lock().unwrap();
        match build {
            Some(build) => builds.insert(name.to_string(), build),
            None => builds.remove(name),
        };
    }

    /// The program `name`'s computer runs as `svrngs` ([`Scene::runs`]).
    fn program_of(&self, name: &str) -> PathBuf {
        self.pinned(name).unwrap_or_else(|| program().0)
    }

    fn pinned(&self, name: &str) -> Option<PathBuf> {
        let builds = self.builds.lock().unwrap();
        builds.get(name).cloned()
    }

    /// The scene not played, and why, in its place, where the gate's
    /// "scenes" step reads it as never-ran (scripts/check.sh).
    pub fn never_ran(&self, why: &str) {
        eprintln!("never ran: {why}");
        std::fs::write(self.dir.join("never-ran.txt"), why).unwrap();
    }

    /// `name`'s computer as the one install line leaves it: the page it came
    /// from kept in its data dir (web/install.sh, by `ORIGIN_FILE`).
    pub fn installs_from(&self, name: &str, page: &str) {
        let data = self.dir.join(name.to_lowercase()).join(".svrngs");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join(svrngs_node::invite::ORIGIN_FILE), page).unwrap();
    }

    /// Where its scratch goes, under its place.
    pub fn scratch(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// `name`'s computer makes `group`, as `svrngs new <group> --as <name>
    /// --relay <the scene's>` does, and runs on as that command does.
    pub async fn founds(&self, name: &str, group: &str) -> (Person, String) {
        let at = relay_url(&self.relay);
        let args = ["new", group, "--as", name, "--relay", &at];
        let person = self.start(name, &args).await;
        let id = person.group_named(group).await;
        (person, id)
    }

    /// `name`'s computer joins by `link`, as `svrngs join <link> --as
    /// <name>` does, and runs on; returned once it stands in `group`.
    pub async fn joins(&self, name: &str, link: &str, group: &str) -> Person {
        let person = self.start(name, &["join", link, "--as", name]).await;
        person.group_named(group).await;
        person
    }

    /// `who`'s svrngs stopped, then `svrngs <args>` there: a second group
    /// made, as `svrngs new` is refused while svrngs runs.
    pub async fn again(&self, who: Person, args: &[&str]) -> Person {
        let name = who.name.clone();
        who.stop().await;
        self.start(&name, args).await
    }

    /// `svrngs <args>` in `name`'s home with no svrngs running there, as a
    /// terminal runs one that exits (`join --no-run`): what it printed.
    pub async fn once(&self, name: &str, args: &[&str]) -> String {
        let home = self.dir.join(name.to_lowercase());
        std::fs::create_dir_all(&home).unwrap();
        let mut run = svrngs(&self.program_of(name), &home, name, args);
        let run = run.stdin(Stdio::null()).output();
        let out = tokio::time::timeout(crate::timing::HANG_GUARD, run);
        let out = out
            .await
            .expect("the command ends within the hang guard")
            .unwrap();
        let said = printed(&out.stdout);
        assert!(
            out.status.success(),
            "{name} `svrngs {args:?}` failed: {said}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        said
    }

    /// The page, built from this commit (harness.rs `site`) and served on
    /// `localhost` by web/tests/serve.mjs, as the Events run served it
    /// (demo/runs/events/2026-10-14/run.py): where a phone joins and opens
    /// what its group lends. Its address, and the server, killed on drop.
    pub async fn page(&self) -> (String, Child) {
        let mut served = Command::new("node")
            .arg(repo().join("web/tests/serve.mjs"))
            .arg(site())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node runs");
        let mut lines = tokio::io::BufReader::new(served.stdout.take().unwrap()).lines();
        let port = lines
            .next_line()
            .await
            .unwrap()
            .expect("serve.mjs prints its port");
        let port = port.strip_prefix("port ").expect("`port <n>`").to_string();
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        PAGES.lock().unwrap().push(port.clone());
        (format!("http://localhost:{port}/"), served)
    }

    /// `svrngs <args>` in `who`'s home beside the svrngs running there,
    /// `typed` on its stdin, as a terminal there runs it: what it printed,
    /// once it exits.
    pub async fn command(&self, who: &Person, args: &[&str], typed: &str) -> String {
        let mut run = svrngs(&self.program_of(&who.name), &who.home, &who.name, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = run.stdin.take().unwrap();
        stdin.write_all(typed.as_bytes()).await.unwrap();
        drop(stdin);
        let out = tokio::time::timeout(crate::timing::HANG_GUARD, run.wait_with_output());
        let out = out
            .await
            .expect("the command ends within the hang guard")
            .unwrap();
        let said = printed(&out.stdout);
        assert!(
            out.status.success(),
            "{} `svrngs {args:?}` failed: {said}{}",
            who.name,
            String::from_utf8_lossy(&out.stderr)
        );
        said
    }

    /// `svrngs <args>` in `name`'s home, returned once its API answers.
    pub async fn start(&self, name: &str, args: &[&str]) -> Person {
        let home = self.dir.join(name.to_lowercase());
        std::fs::create_dir_all(&home).unwrap();
        // Appended to, so a person started again keeps what it traced.
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(home.join("svrngs.log"))
            .unwrap();
        let build = self.pinned(name);
        let pinned = build.is_some();
        let build = build.unwrap_or_else(|| program().0);
        let child = svrngs(&build, &home, name, args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .expect("this build's svrngs runs");
        let mut child = child;
        // What it prints, drained so it never blocks on a full pipe.
        let out = child.stdout.take().unwrap();
        tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(out).lines();
            while let Ok(Some(_)) = lines.next_line().await {}
        });
        let api = tokio::time::timeout(crate::timing::HANG_GUARD, async {
            loop {
                let written = std::fs::read_to_string(home.join(".svrngs/api")).unwrap_or_default();
                let written = written
                    .trim()
                    .trim_start_matches("http://")
                    .trim_end_matches('/');
                if let Ok(api) = written.parse::<SocketAddr>() {
                    if tokio::net::TcpStream::connect(api).await.is_ok() {
                        break api;
                    }
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await;
        let Ok(api) = api else {
            let log = home.join("svrngs.log");
            panic!(
                "{name}'s svrngs did not answer within the hang guard; its log is {}",
                log.display()
            )
        };
        // A browser half `sees` runs on this computer is opened by it, as
        // `svrngs open` and its home page open one (give-session).
        let token = std::fs::read_to_string(home.join(".svrngs/token")).unwrap_or_default();
        crate::drive::opens_at(api.port(), &token);
        let page = format!("svrngs.localhost:{}", api.port());
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("svrngs.localhost", api)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        // The home page's key, as its browser holds it once opened: an
        // open redeemed from its own origin (home/session.js).
        let session = if pinned {
            let (status, answer) = asked_as_app(&home, "/v1/open", Some("{}".into())).await;
            assert_eq!(status, 200, "{name}'s /v1/open: {answer}");
            crate::common::redeemed_at(api, answer.as_bytes()).await
        } else {
            crate::common::opened_at(api, token.trim(), None).await
        };
        Person {
            name: name.into(),
            home,
            running: child,
            api,
            page,
            http,
            session,
            pinned,
        }
    }
}

/// The program a scene runs as `svrngs`, and the lines it prints before
/// svrngs's own. A consumer rehearsal pins the shipped product by
/// `SCENES_BINARY`, which prints nothing first: Cargo's test and ordinary
/// profiles otherwise replace the same target/debug executable. Else the
/// binary's own (`crate::svrngs`): in the scenes, this test binary run as
/// src/main.rs's `main` at a relay on 127.0.0.1 (scenes/main.rs), so no
/// person's svrngs meets n0 (bdd3bd51 did so for the CLI's tests).
pub fn program() -> (PathBuf, &'static [&'static str]) {
    match std::env::var_os("SCENES_BINARY") {
        Some(pinned) => (pinned.into(), &[]),
        None => crate::svrngs(),
    }
}

/// What a `svrngs` printed, `out`, past what its [`program`] prints
/// before it; anything else there fails, never skipped.
fn printed(out: &[u8]) -> String {
    let said = String::from_utf8_lossy(out);
    let first: String = program().1.iter().map(|l| format!("{l}\n")).collect();
    match said.strip_prefix(&first) {
        Some(own) => own.to_string(),
        None => panic!("svrngs's program says {first:?} first: {said}"),
    }
}

/// `svrngs <args>`, `program` ([`Scene::program_of`]), in `home`, with
/// nothing else of this computer's environment but its `PATH`.
fn svrngs(program: &std::path::Path, home: &std::path::Path, name: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args)
        .env_clear()
        .env("HOME", home)
        .env("USER", name.to_lowercase())
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("RUST_LOG", traced())
        .env("NO_COLOR", "1")
        .kill_on_drop(true);
    c
}

/// Apps ask either build. The current CLI's Rust client checks the build
/// in the proof; a scene's older node may not even name its build there.
pub(crate) async fn asked_as_app(
    home: &std::path::Path,
    path: &str,
    body: Option<String>,
) -> (u16, String) {
    let mut node = Command::new("node");
    node.current_dir(repo()).args([
        "--input-type=module",
        "-e",
        r#"
            import { svrngs } from './apps/client/svrngs.mjs';
            const [dir, path, body] = process.argv.slice(1);
            const options = body === undefined ? undefined : {
              method: 'POST', headers: { 'content-type': 'application/json' }, body,
            };
            const answer = await svrngs(dir).fetch(path, options);
            console.log(JSON.stringify([answer.status, await answer.text()]));
        "#,
        "--",
    ]);
    node.arg(home.join(".svrngs")).arg(path).args(body);
    let out = ended(path, node).await;
    assert!(
        out.status.success(),
        "{path} on {}: {}",
        home.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// One person's computer, its svrngs running until this is dropped or
/// [`Person::shut`].
pub struct Person {
    pub name: String,
    pub home: PathBuf,
    /// Its svrngs, killed when this is dropped.
    running: Child,
    api: SocketAddr,
    page: String,
    http: reqwest::Client,
    /// The home page's origin key, as its browser holds it once opened,
    /// with which each of its requests is proved (common/mod.rs `prove`).
    session: Vec<u8>,
    pinned: bool,
}

impl Person {
    /// The home page's address, as a browser opens it.
    pub fn home_page(&self) -> String {
        format!("http://{}/", self.page)
    }

    /// The page of the group `id` on the home page, where its things, its
    /// people, its shelf and leaving it are (grouped.js `address`): the
    /// overview at [`Person::home_page`] shows each group as a card alone.
    pub fn group_page(&self, id: &str) -> String {
        format!("http://{}/?group={id}", self.page)
    }

    /// Its svrngs stopped, and gone once this returns.
    pub async fn stop(mut self) {
        let _ = self.running.kill().await;
    }

    /// Its computer's lid closed, its svrngs stopped where it stands as a
    /// sleeping computer's is (`kill -STOP`), answering nothing and asking
    /// nothing; or opened again, going on from there (`kill -CONT`), its
    /// timers due as the time it slept passed.
    pub fn lid(&self, closed: bool) {
        let pid = self.running.id().expect("its svrngs runs").to_string();
        let signal = if closed { "-STOP" } else { "-CONT" };
        let sent = std::process::Command::new("kill")
            .args([signal, &pid])
            .status();
        assert!(sent.unwrap().success(), "kill {signal} {pid}");
    }

    /// Where its traces are.
    pub fn log(&self) -> PathBuf {
        self.home.join("svrngs.log")
    }

    /// The token its record's code is made with, from the file beside its
    /// `api` file, as a program on this computer reads it (give-token).
    fn token(&self) -> String {
        std::fs::read_to_string(self.home.join(".svrngs/token")).unwrap_or_default()
    }

    pub(crate) async fn asked(&self, path: &str, body: Option<String>) -> svrngs_node::api::Asked {
        if self.pinned {
            let (status, got) = asked_as_app(&self.home, path, body).await;
            return Ok((status, got.into_bytes()));
        }
        let at = format!("http://{}", self.api);
        svrngs_node::api::asked(&at, path, &self.token(), body).await
    }

    /// `GET <path>` of its record API, as a program on this computer asks,
    /// as you (svrngs-node api.rs `asked`).
    pub async fn get(&self, path: &str) -> Value {
        let got = self.asked(path, None).await;
        let got = got.map(|(_, got)| got).unwrap_or_default();
        serde_json::from_slice(&got).unwrap_or(Value::Null)
    }

    /// The actual folder selected for this group, not a path guessed from its
    /// display name. A pre-existing directory can make the node choose a suffix.
    pub async fn folder(&self, group: &str) -> PathBuf {
        for _ in 0..crate::people::tries(Duration::from_millis(500)) {
            let read = self.get("/v1/groups").await;
            let held = read["groups"]
                .as_array()
                .unwrap()
                .iter()
                .find(|g| g["id"] == group);
            if let Some(path) = held.and_then(|g| g["folders"][0].as_str()) {
                return path.into();
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!(
            "{}'s folder for {group} is unavailable within the hang guard",
            self.name
        )
    }

    /// `POST <path>` of `body` to its record API, as a program on this
    /// computer writes, as you: the status and the answer.
    pub async fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        let sent = self.asked(path, Some(body.to_string()));
        let (status, got) = sent.await.expect("svrngs proves itself and answers");
        (status, serde_json::from_slice(&got).unwrap_or(Value::Null))
    }

    /// `POST <path>` of `body` on its home page, as the page's own script
    /// sends it, from its exact origin (home.rs `only_itself`).
    pub async fn on_home_page(&self, path: &str, body: &Value) -> Value {
        let body = body.to_string();
        let proof = crate::common::prove(
            self.api,
            &self.session,
            "POST",
            &self.page,
            path,
            &body,
            false,
        );
        let proof = crate::common::headers(&proof.await);
        let sent = self.http.post(format!("http://{}{path}", self.page));
        let sent = sent
            .header("origin", format!("http://{}", self.page))
            .header("sec-fetch-site", "same-origin")
            .headers(proof)
            .header("content-type", "application/json")
            .body(body);
        let got = sent.send().await.unwrap();
        let status = got.status();
        let got = got.bytes().await.unwrap();
        assert!(
            status.is_success(),
            "{}'s home page answered {path} {status}: {}",
            self.name,
            String::from_utf8_lossy(&got)
        );
        serde_json::from_slice(&got).unwrap_or(Value::Null)
    }

    /// `POST <path>` of `body` at the lend whose origin here is `origin`, as
    /// that lend's own page sends it: its `Host`, and the browser's word that
    /// it came from that origin, which no page's script can set (origin.rs
    /// `fetch` and `app_of`), and that host's session, as its browser holds
    /// it once opened (give-session). What a scene writes before a person
    /// arrives, as Money's page would have written it. The xenia worlds'
    /// alone (tests/xenia/main.rs), so unused in the scenes' binary.
    #[allow(dead_code)]
    pub async fn on_lend(&self, origin: &str, path: &str, body: &Value) -> Value {
        let origin = origin.trim_end_matches('/');
        let host = origin.trim_start_matches("http://");
        let name = host.split(':').next().unwrap_or_default();
        let http = reqwest::Client::builder().no_proxy();
        let http = http.redirect(reqwest::redirect::Policy::none());
        let http = http.resolve(name, self.api).build().unwrap();
        let lend = name.strip_suffix(".localhost").expect("a lend's host");
        let key = crate::common::opened_at(self.api, self.token().trim(), Some(lend)).await;
        let body = body.to_string();
        let proof = crate::common::prove(self.api, &key, "POST", host, path, &body, false);
        let proof = crate::common::headers(&proof.await);
        let sent = http.post(format!("{origin}{path}"));
        let sent = sent
            .header("origin", origin)
            .header("sec-fetch-site", "same-origin")
            .headers(proof)
            .header("content-type", "application/json")
            .body(body);
        let got = sent.send().await.unwrap();
        let status = got.status();
        let got = got.bytes().await.unwrap();
        assert!(
            status.is_success(),
            "{}'s lend at {origin} answered {path} {status}: {}",
            self.name,
            String::from_utf8_lossy(&got)
        );
        serde_json::from_slice(&got).unwrap_or(Value::Null)
    }

    /// The link the home page makes to invite someone to `group`.
    pub async fn invites(&self, group: &str) -> String {
        let asked = json!({ "group": group, "device": false });
        self.on_home_page("/link", &asked).await["client"]
            .as_str()
            .expect("a link")
            .to_string()
    }

    /// The id of the group called `name` it stands in, within the hang guard.
    pub async fn group_named(&self, name: &str) -> String {
        for _ in 0..crate::people::tries(Duration::from_millis(200)) {
            let groups = self.get("/v1/groups").await;
            let held = groups["groups"].as_array().into_iter().flatten();
            let held = held
                .into_iter()
                .find(|g| g["name"] == name && g["person"].is_string());
            if let Some(g) = held {
                return g["id"].as_str().unwrap().to_string();
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let log = self.log();
        panic!(
            "{} does not stand in {name} within the hang guard; its log is {}",
            self.name,
            log.display()
        )
    }

    /// Where its browser opens the lend `name` of `person` in `group`,
    /// once it lists it, within the hang guard.
    pub async fn lent_by(&self, group: &str, person: &str, name: &str) -> String {
        for _ in 0..crate::people::tries(Duration::from_millis(500)) {
            let lends = self.get(&format!("/v1/lends?namespace={group}")).await;
            let listed = lends["lent"].as_array().into_iter().flatten();
            if let Some(l) = listed
                .into_iter()
                .find(|l| l["person"] == person && l["name"] == name)
            {
                return l["origin"].as_str().unwrap().to_string();
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let log = self.log();
        panic!(
            "{} does not list {person}'s {name} within the hang guard; its log is {}",
            self.name,
            log.display()
        )
    }

    /// Where its browser opens what the group carries or lends of `kind`
    /// in `group`, once it lists it, within the hang guard.
    pub async fn opens(&self, group: &str, kind: &str) -> String {
        for _ in 0..crate::people::tries(Duration::from_millis(500)) {
            let lends = self.get(&format!("/v1/lends?namespace={group}")).await;
            let listed = lends["lent"].as_array().into_iter().flatten();
            if let Some(l) = listed.into_iter().find(|l| l["kind"] == kind) {
                return l["origin"].as_str().unwrap().to_string();
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let log = self.log();
        panic!(
            "{} does not list {kind} within the hang guard; its log is {}",
            self.name,
            log.display()
        )
    }
}

/// The JSON line the browser half `script` printed, run in `engine`.
pub async fn sees(engine: Engine, script: &str, args: Value) -> Value {
    crate::drive::drive(engine, script, args, None).await
}

impl Browsers {
    /// Each address of a computer's in `command` that `who`'s browser was
    /// not opened at yet, opened first by that computer's svrngs: an
    /// address with a code for its host and path, as `svrngs open` and the
    /// home page's links give one (give-session). Its session is kept
    /// after, as a bookmark opens it. A poll, which loads its address
    /// again and again, is preceded by a step going there by the open.
    fn open_first(&mut self, who: &str, command: &mut Value) {
        match command {
            Value::Array(steps) => {
                let mut i = 0;
                while i < steps.len() {
                    let poll = steps[i]["poll"].as_str().map(String::from);
                    if let Some(open) = poll.and_then(|p| self.first(who, &p)) {
                        steps.insert(i, json!({ "goto": open }));
                        i += 1;
                    }
                    self.open_first(who, &mut steps[i]);
                    i += 1;
                }
            }
            Value::Object(fields) => {
                for (key, value) in fields.iter_mut() {
                    let at = value
                        .as_str()
                        .filter(|_| matches!(key.as_str(), "url" | "goto"));
                    match at.map(String::from) {
                        Some(at) => {
                            if let Some(open) = self.first(who, &at) {
                                *value = json!(open);
                            }
                        }
                        None => self.open_first(who, value),
                    }
                }
            }
            _ => {}
        }
    }

    /// The open for `url`, when it is a computer's, at a host `who`'s
    /// browser was not opened at yet.
    fn first(&mut self, who: &str, url: &str) -> Option<String> {
        let (host, open) = open_of(url)?;
        self.opened.insert((who.to_string(), host)).then_some(open)
    }
}

/// `url`, an address on a computer a scene started, opened by its svrngs:
/// its host, and an address with a code for that host at `url`'s path, as
/// `svrngs open` and the home page's links give one (give-session).
pub fn open_of(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = host.split_once(':')?;
    let name = name.strip_suffix(".localhost")?;
    let open = crate::drive::open_at(port.parse().ok()?, name, &format!("/{path}"))?;
    Some((host.to_string(), open))
}

/// Each page [`Scene::page`] serves, by port. `svrngs new --origin` checks
/// the page at `http://localhost:<port>/`, a name every name under which
/// this computer answers, and a browser reaches the same server at the
/// tests' page host over TLS (web/tests/page.mjs `PAGE_HOST`), where the
/// group's signer works, so each address of it a person is handed is told
/// to their browser at that host ([`Browsers::tell`]).
static PAGES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// `said` with each page [`Scene::page`] serves at the address a browser
/// reaches it by ([`PAGES`]).
pub fn at_page_host(mut said: String) -> String {
    for port in PAGES.lock().unwrap().iter() {
        let tls = format!("https://{}:{port}/", crate::harness::PAGE_HOST);
        said = said.replace(&format!("http://localhost:{port}/"), &tls);
    }
    said
}

/// Each person's browser, kept for the whole scene so what a phone keeps
/// stays: the recorded Events run's driver,
/// demo/runs/events/2026-10-14/people.mjs, one JSON command a line.
pub struct Browsers {
    run: Child,
    said: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    /// Each person's browser and each computer's host svrngs opened it at.
    opened: std::collections::BTreeSet<(String, String)>,
}

impl Browsers {
    /// people.mjs started, and each of `people` given a browser: a
    /// computer's Chromium, a phone's WebKit as an iPhone, or every one in
    /// `engine` when the scene is played in WebKit.
    pub async fn open(engine: Engine, people: &[(&str, Engine)]) -> Browsers {
        Browsers::driven("demo/runs/events/2026-10-14/people.mjs", engine, people).await
    }

    /// As [`Browsers::open`], with the recorded run's driver at `driver`
    /// in place of Events': House rules' (demo/runs/canon/2026-10-17-house/
    /// people.mjs) presses `steps` where Events' presses one button.
    pub async fn driven(driver: &str, engine: Engine, people: &[(&str, Engine)]) -> Browsers {
        // The doc run's people.mjs imports Playwright by `PLAYWRIGHT`, the
        // others by their path to web/tests/page.mjs.
        let playwright = repo().join("web/node_modules/playwright/index.mjs");
        let mut run = Command::new("node")
            .arg(repo().join(driver))
            .env("PLAYWRIGHT", playwright)
            .env("SVRNGS_BROWSERS", browsers())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node runs");
        let mut said = tokio::io::BufReader::new(run.stdout.take().unwrap()).lines();
        let ready = tokio::time::timeout(DRIVER_HUNG, said.next_line()).await;
        let ready = ready.unwrap_or_else(|_| panic!("{driver} hung before it said it was ready"));
        let ready = ready.unwrap().unwrap_or_default();
        assert!(ready.contains("ready"), "people.mjs did not start: {ready}");
        let opened = Default::default();
        let mut browsers = Browsers { run, said, opened };
        for (who, theirs) in people {
            let engine = match engine {
                Engine::Webkit => Engine::Webkit,
                Engine::Chromium => *theirs,
            };
            browsers
                .tell(json!({ "do": "open", "who": who, "engine": engine.as_str() }))
                .await;
        }
        browsers
    }

    /// One command, and its answer; an error the driver caught fails the
    /// scene, its words and the page's console with it.
    pub async fn tell(&mut self, mut command: Value) -> Value {
        command = serde_json::from_str(&at_page_host(command.to_string())).unwrap();
        let who = command["who"].as_str().unwrap_or_default().to_string();
        self.open_first(&who, &mut command);
        let stdin = self.run.stdin.as_mut().unwrap();
        stdin
            .write_all(format!("{command}\n").as_bytes())
            .await
            .unwrap();
        stdin.flush().await.unwrap();
        // A driver answers each command once its steps end, each step's
        // wait inside the hang guard; past DRIVER_HUNG it hung.
        let line = tokio::time::timeout(DRIVER_HUNG, self.said.next_line())
            .await
            .unwrap_or_else(|_| {
                panic!("the scene's driver hung: no answer to {command} within {DRIVER_HUNG:?}, thirty hang guards; its stderr is above")
            })
            .unwrap()
            .expect("people.mjs answers");
        let got: Value = serde_json::from_str(&line).unwrap();
        assert!(got.get("error").is_none(), "{command}: {got:#}");
        got
    }
}
