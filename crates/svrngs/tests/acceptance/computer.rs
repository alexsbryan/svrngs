//! A scenario's computers ([`World`], [`Computer`]): each a real computer's
//! operating system of its own ([`Os`]), svrngs of this build kept running
//! in it as a person's login keeps it, with `svrngs-keeper` beside it as an
//! install puts it, and a person at it, who runs `svrngs` in a terminal,
//! presses what the home page offers, and reads what their own tools say.
//!
//! [`Os`] is the one boundary between the scenarios and an operating
//! system: Linux's private systemd user manager ([`crate::linux`]) today;
//! a Mac's launchd, with a scratch home and labels of the scenario's own,
//! behind the same trait next. Nothing above it names systemd or launchd.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::timing::HANG_GUARD;

/// One computer's operating system, real: powered and read by the harness
/// as its person's own tools read it, and by nothing else. A scenario never
/// reaches it but through [`Computer`].
pub trait Os: Send + Sync {
    /// Every variable a program this computer's person starts is given:
    /// their `HOME`, `USER`, `PATH`, and the address of their own manager.
    fn env(&self) -> Vec<(String, String)>;

    /// svrngs at `program`, over the data dir `root`, kept running whenever
    /// its person logs in, as `svrngs` keeps itself (login.rs `keep`), and
    /// started now as `svrngs restart` starts it. Its words go to `log`.
    fn keeps_svrngs(&self, program: &Path, root: &Path, log: &Path) -> Result<(), String>;

    /// Each process listening on TCP `port` on loopback, and the job it
    /// runs in, as the OS's own tool says it (`ss --cgroup`; `lsof`).
    fn listeners(&self, port: u16) -> Vec<Listener>;

    /// The job `name` as the OS's own tool says it now: `systemctl --user
    /// show`; `launchctl print`.
    fn job(&self, name: &str) -> Job;

    /// Every job this person's manager knows, each with its state and
    /// whether it starts at login: two of these equal say nothing changed.
    fn jobs(&self) -> Vec<String>;

    /// `argv` started in `folder` as a person's terminal starts it: in no
    /// job of the person's manager that keeps it.
    fn by_hand(&self, argv: &[&str], folder: &Path) -> std::process::Child;

    /// The computer shut down cleanly and started again, and its person
    /// logged in: every job stopped as a shutdown stops it, the runtime
    /// state gone, and what starts at login started.
    fn restart(&mut self) -> Result<(), String>;

    /// `run` kept running whenever its person logs in, and started now,
    /// as an install keeps a program it puts beside svrngs (web/install.sh
    /// `keep`): `env` its own, its words to `log`, started again if it
    /// fails, and waited for as it stops.
    fn keeps(
        &self,
        name: &str,
        run: &[String],
        env: &[(&str, String)],
        log: &Path,
    ) -> Result<(), String>;

    /// The power cut: every process of the computer's gone at once, none
    /// told, its network with it.
    fn cut_power(&mut self);

    /// Powered on after [`Os::cut_power`], its person logged in: the
    /// runtime state gone, and what starts at login started.
    fn boot(&mut self) -> Result<(), String>;

    /// The job `name` stopped, and never started at login again, by the
    /// person's own tool.
    fn stop_for_good(&self, name: &str);

    /// Why this computer can't bound a job's cores and memory, if it can't:
    /// on Linux, no cpu or memory controller handed to its manager.
    fn cannot_bound(&self) -> Option<String>;
}

/// Why a scenario can't run here: on another system, could-not-judge
/// (check.sh says it apart); where this system can but lacks what it needs,
/// never-ran, with what is missing and how to get it (AGENTS.md 6).
pub enum Unready {
    #[cfg_attr(
        target_os = "linux",
        allow(dead_code, reason = "said off Linux, until a Mac's Os stands")
    )]
    CouldNotJudge(String),
    NeverRan(String),
}

/// What a computer's manager knows and what listens on some ports
/// ([`Computer::world`]).
pub type Seen = (Vec<String>, Vec<Vec<Listener>>);

/// A process listening on a port, and the job it runs in, if any: none
/// for a program started by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub pid: u32,
    pub job: Option<String>,
}

/// A job as the OS's own tool says it.
#[derive(Debug, Clone)]
pub struct Job {
    pub name: String,
    /// It runs now.
    pub running: bool,
    /// This run's id (systemd's InvocationID): a new one is a new start.
    pub run: Option<String>,
    pub pid: Option<u32>,
    /// How many times the OS started it again by itself.
    pub restarts: u32,
    /// It starts when its person logs in.
    pub at_login: bool,
    /// Everything the tool said of it, as it said it.
    pub said: BTreeMap<String, String>,
}

/// What a command printed, and how it ended.
#[derive(Debug)]
pub struct Said {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Said {
    /// Both streams, as a terminal shows them.
    pub fn text(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

/// A scenario: its place under `target/acceptance/<name>`, emptied first and
/// kept after, so each computer's logs can be read; its time said as it
/// ends (timing.rs: a reading, never a claim).
pub struct World {
    name: String,
    dir: PathBuf,
    began: Instant,
}

/// Where this checkout is.
/// The checkout, as a plain path: systemd refused to enable a unit whose
/// path held `..` (the first run's `enable --now`).
pub fn repo() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    dir.canonicalize().unwrap_or(dir)
}

impl World {
    pub fn new(name: &str) -> World {
        let dir = repo().join("target/acceptance").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        World {
            name: name.into(),
            dir,
            began: Instant::now(),
        }
    }

    /// The scenario's name, as its place under `target/acceptance` says it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The computer `name` of this scenario, svrngs running there; or none,
    /// with why said (could-not-judge or never-ran), and the scenario ends.
    pub async fn computer(&self, name: &str) -> Option<Computer> {
        match Computer::start(&self.name, &self.dir.join(name), name).await {
            Ok(c) => Some(c),
            Err(Unready::CouldNotJudge(why)) => {
                crate::unjudged::unjudged(&format!("{}: {why}", self.name));
                None
            }
            Err(Unready::NeverRan(why)) => {
                crate::unjudged::never_ran(&format!("{}: {why}", self.name));
                None
            }
        }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        crate::timing::timing(
            &format!("scenario-{}", self.name),
            self.began.elapsed(),
            None,
        );
    }
}

/// The next block of ports a computer's programs listen on: each computer
/// its own, so no scenario fixes a port another holds.
static PORTS: AtomicU16 = AtomicU16::new(21000);
const BLOCK: u16 = 20;

/// One computer of a scenario, svrngs running there, and its person.
pub struct Computer {
    pub name: String,
    pub home: PathBuf,
    os: Box<dyn Os>,
    program: PathBuf,
    api: SocketAddr,
    token: String,
    session: Vec<u8>,
    ports: std::sync::Mutex<std::ops::Range<u16>>,
}

/// How often today's Give copies what it keeps into the group's folder, in
/// seconds: its own `GIVE_TEST_EVERY` (apps/give/src/main.rs `run_keep`),
/// a few of its 2 s rounds, so a scenario's copies come in seconds, not
/// Give's five minutes.
pub const GIVE_EVERY: u64 = 6;

impl Computer {
    async fn start(scenario: &str, home: &Path, name: &str) -> Result<Computer, Unready> {
        std::fs::create_dir_all(home).unwrap();
        // svrngs, and Keeper beside it as an install puts it (plan/run.rs
        // `keeper`): this binary's own build, linked into the computer's own
        // folder, and the program named `svrngs` there (as_main.rs).
        let exe = std::env::current_exe().unwrap();
        let built = exe.parent().and_then(Path::parent).unwrap();
        let keeper = built.join("svrngs-keeper");
        if !keeper.is_file() {
            return Err(Unready::NeverRan(format!(
                "no svrngs-keeper beside this build at {}: cargo build -p svrngs-keeper first",
                keeper.display()
            )));
        }
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let here = bin.join("svrngs-acceptance");
        linked(&exe, &here);
        linked(&keeper, &bin.join("svrngs-keeper"));
        let program = crate::as_main::installed_from(&bin, &here, crate::as_main::build_relay());
        let os = boot(scenario, home, &bin)?;
        let root = home.join(".svrngs");
        os.keeps_svrngs(&program, &root, &home.join("svrngs.log"))
            .map_err(Unready::NeverRan)?;
        let first = PORTS.fetch_add(BLOCK, Ordering::Relaxed);
        let mut computer = Computer {
            name: name.into(),
            home: home.into(),
            os,
            program,
            api: SocketAddr::from(([127, 0, 0, 1], 0)),
            token: String::new(),
            session: Vec::new(),
            ports: std::sync::Mutex::new(first..first + BLOCK),
        };
        computer.answering().await;
        Ok(computer)
    }

    /// Once svrngs answers here, where it says it does (`<data dir>/api`),
    /// the home page opened as its browser opens it.
    async fn answering(&mut self) {
        let root = self.home.join(".svrngs");
        let api = until("svrngs answers at its api address", || async {
            let written = std::fs::read_to_string(root.join("api")).ok()?;
            let at = written
                .trim()
                .trim_start_matches("http://")
                .trim_end_matches('/');
            let api: SocketAddr = at.parse().ok()?;
            tokio::net::TcpStream::connect(api).await.ok().map(|_| api)
        })
        .await;
        self.api = api;
        self.token = std::fs::read_to_string(root.join("token"))
            .unwrap()
            .trim()
            .into();
        self.session = crate::common::opened_at(api, &self.token, None).await;
    }

    /// A port of this computer's own block nothing listens on now.
    pub fn port(&self) -> u16 {
        let mut ports = self.ports.lock().unwrap();
        for port in ports.by_ref() {
            if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
                return port;
            }
        }
        panic!("{}'s block of ports is used up", self.name)
    }

    /// The stand-in program a person keeps (standin.py), copied into a
    /// folder of `folder`'s name in their home, and that folder.
    pub fn standin(&self, folder: &str) -> (PathBuf, PathBuf) {
        let folder = self.home.join("programs").join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("standin.py");
        std::fs::write(&program, include_str!("standin.py")).unwrap();
        set_mode(&program, 0o755);
        (program, folder)
    }

    /// `svrngs <args>` in a terminal-less shell of this person: what it said.
    pub async fn svrngs(&self, args: &[&str]) -> Said {
        let mut run = tokio::process::Command::new(&self.program);
        run.args(args)
            .env_clear()
            .envs(self.os.env())
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let out = tokio::time::timeout(HANG_GUARD, run.output()).await;
        let out = out
            .unwrap_or_else(|_| panic!("`svrngs {args:?}` hung"))
            .unwrap();
        Said {
            code: out.status.code().unwrap_or(-1),
            out: past_header(&out.stdout),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// `svrngs <args>` in a terminal of this person's, in `folder`, which a
    /// scenario reads and types into ([`Terminal`]). The terminal is
    /// Python's `pty`, which the gate image has.
    pub fn terminal(&self, args: &[&str], folder: &Path) -> Terminal {
        let spawn = "import pty, sys; sys.exit(pty.spawn(sys.argv[1:]) >> 8)";
        let mut run = tokio::process::Command::new("python3");
        run.args(["-c", spawn])
            .arg(&self.program)
            .args(args)
            .env_clear()
            .envs(self.os.env())
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = run.spawn().expect("python3 runs");
        let out = child.stdout.take().unwrap();
        let keys = child.stdin.take();
        Terminal {
            child,
            out,
            keys,
            shown: Vec::new(),
        }
    }

    /// `method <path>` on the home page, `body` as its script sends it,
    /// from its exact origin with its session's proof (home.rs
    /// `only_itself`): the status and the answer.
    pub async fn home_page(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let page = format!("svrngs.localhost:{}", self.api.port());
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        let proof =
            crate::common::prove(self.api, &self.session, method, &page, path, &body, false).await;
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("svrngs.localhost", self.api)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let sent = http
            .request(method.parse().unwrap(), format!("http://{page}{path}"))
            .header("origin", format!("http://{page}"))
            .header("sec-fetch-site", "same-origin")
            .header("sec-fetch-mode", "cors")
            .headers(crate::common::headers(&proof))
            .header("content-type", "application/json")
            .body(body);
        let got = tokio::time::timeout(HANG_GUARD, sent.send())
            .await
            .unwrap_or_else(|_| {
                panic!(
                    "{}'s home page did not answer {path} within the hang guard",
                    self.name
                )
            })
            .unwrap();
        let status = got.status().as_u16();
        let got = got.bytes().await.unwrap();
        let answer = serde_json::from_slice(&got)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&got).into_owned()));
        (status, answer)
    }

    /// `method <path>` sent to the home page's address by another page,
    /// from `origin`, or by a program with no page (no origin), neither
    /// holding the home page's session: the status.
    pub async fn home_page_from(
        &self,
        origin: Option<&str>,
        method: &str,
        path: &str,
        body: Value,
    ) -> u16 {
        let page = format!("svrngs.localhost:{}", self.api.port());
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("svrngs.localhost", self.api)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let mut sent = http
            .request(method.parse().unwrap(), format!("http://{page}{path}"))
            .header("content-type", "application/json")
            .body(body.to_string());
        if let Some(origin) = origin {
            sent = sent
                .header("origin", origin)
                .header("sec-fetch-site", "cross-site");
        }
        let got = tokio::time::timeout(HANG_GUARD, sent.send()).await;
        got.expect("the home page answers within the hang guard")
            .unwrap()
            .status()
            .as_u16()
    }

    /// `GET <path>` of the record API, as a program on this computer asks.
    pub async fn record(&self, path: &str) -> Value {
        let at = format!("http://{}", self.api);
        let got = svrngs_node::api::asked(&at, path, &self.token, None).await;
        let got = got.map(|(_, got)| got).unwrap_or_default();
        serde_json::from_slice(&got).unwrap_or(Value::Null)
    }

    /// The group `name` made here, as `svrngs new <name> --as <person>`
    /// makes it while svrngs runs: its id.
    pub async fn founds(&self, group: &str) -> String {
        let said = self.svrngs(&["new", group, "--as", &self.name]).await;
        assert_eq!(said.code, 0, "{} made no {group}: {said:?}", self.name);
        self.group(group).await
    }

    /// The id of the group called `name` this computer stands in.
    pub async fn group(&self, name: &str) -> String {
        until(&format!("{} stands in {name}", self.name), || async {
            let groups = self.record("/v1/groups").await;
            let held = groups["groups"]
                .as_array()?
                .iter()
                .find(|g| g["name"] == name && g["person"].is_string())?;
            Some(held["id"].as_str()?.to_string())
        })
        .await
    }

    /// The folder this computer syncs for the group `id`.
    pub async fn folder(&self, id: &str) -> PathBuf {
        until(&format!("{}'s folder for {id}", self.name), || async {
            let groups = self.record("/v1/groups").await;
            let held = groups["groups"]
                .as_array()?
                .iter()
                .find(|g| g["id"] == id)?;
            Some(PathBuf::from(held["folders"][0].as_str()?))
        })
        .await
    }

    /// The link the home page makes to invite someone to the group `id`.
    pub async fn invites(&self, id: &str) -> String {
        let (status, made) = self
            .home_page(
                "POST",
                "/link",
                Some(json!({ "group": id, "device": false })),
            )
            .await;
        assert_eq!(status, 200, "{}'s link: {made}", self.name);
        made["client"].as_str().expect("a link").into()
    }

    /// In the group `name` by `link`, as `svrngs join <link> --as <person>`
    /// joins while svrngs runs: its id.
    pub async fn joins(&self, link: &str, name: &str) -> String {
        let said = self.svrngs(&["join", link, "--as", &self.name]).await;
        assert_eq!(said.code, 0, "{} did not join: {said:?}", self.name);
        self.group(name).await
    }

    /// Where this computer's browser opens `person`'s lend `name` in the
    /// group `id`, once it lists it.
    pub async fn lend_of(&self, id: &str, person: &str, name: &str) -> String {
        until(
            &format!("{} lists {person}'s {name}", self.name),
            || async {
                let lends = self.record(&format!("/v1/lends?namespace={id}")).await;
                let lend = lends["lent"]
                    .as_array()?
                    .iter()
                    .find(|l| l["person"] == person && l["name"] == name)?;
                Some(lend["origin"].as_str()?.to_string())
            },
        )
        .await
    }

    /// `GET <path>` of the lend at `origin`, as this computer's browser
    /// fetches it from that lend's own page: the status and the body.
    pub async fn opens(&self, origin: &str, path: &str) -> (u16, String) {
        self.at_origin(origin, "GET", path, None).await
    }

    /// `method <path>` at `origin`, a lend's or a carried app's, `body` as
    /// its page's script sends it, as this computer's browser sends it from
    /// that origin's own page: the status and the body.
    pub async fn at_origin(
        &self,
        origin: &str,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> (u16, String) {
        let origin = origin.trim_end_matches('/');
        let host = origin.trim_start_matches("http://");
        let label = host.split('.').next().unwrap();
        let body = body.map(Value::to_string).unwrap_or_default();
        let key = crate::common::opened_at(self.api, &self.token, Some(label)).await;
        let proof = crate::common::prove(self.api, &key, method, host, path, &body, false).await;
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve(host.split(':').next().unwrap(), self.api)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let mut sent = http
            .request(method.parse().unwrap(), format!("{origin}{path}"))
            .header("origin", origin)
            .header("sec-fetch-site", "same-origin")
            .header("sec-fetch-mode", "cors")
            .headers(crate::common::headers(&proof));
        if !body.is_empty() {
            sent = sent.header("content-type", "application/json").body(body);
        }
        let got = tokio::time::timeout(HANG_GUARD, sent.send())
            .await
            .expect("the lend answers within the hang guard");
        let got = got.unwrap();
        let status = got.status().as_u16();
        (status, got.text().await.unwrap_or_default())
    }

    /// This computer's key, as its svrngs says it (`/v1/groups`), the one
    /// the group's record names it by.
    pub async fn key(&self) -> String {
        until(&format!("{}'s key", self.name), || async {
            Some(self.record("/v1/groups").await["key"].as_str()?.to_string())
        })
        .await
    }

    /// The containers this computer's podman holds of `image`, running or
    /// not, as `podman ps -a` says each to its person.
    pub fn containers(&self, image: &str) -> Vec<Value> {
        let out = std::process::Command::new("podman")
            .args(["ps", "-a", "--format", "json", "--filter"])
            .arg(format!("ancestor={image}"))
            .env_clear()
            .envs(self.os.env())
            .current_dir(&self.home)
            .output()
            .expect("podman runs");
        assert!(
            out.status.success(),
            "podman ps on {}: {}",
            self.name,
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Vec<Value>>(&out.stdout).unwrap_or_default()
    }

    /// Those of [`Computer::containers`] running now.
    pub fn running(&self, image: &str) -> Vec<Value> {
        let all = self.containers(image);
        all.into_iter()
            .filter(|c| c["State"] == "running")
            .collect()
    }

    /// Each process listening on `port` here, and its job.
    pub fn listeners(&self, port: u16) -> Vec<Listener> {
        self.os.listeners(port)
    }

    /// What listens on `port`, once something does.
    pub async fn listening(&self, port: u16) -> Vec<Listener> {
        let what = format!("something listens on {port} on {}", self.name);
        until(&what, || async {
            Some(self.os.listeners(port)).filter(|l| !l.is_empty())
        })
        .await
    }

    /// The one job whose processes are all that listens on `port`, as the
    /// person's tools say it; none while nothing does, or something
    /// outside a job does.
    pub fn holder(&self, port: u16) -> Option<Job> {
        let listening = self.os.listeners(port);
        let first = listening.first()?.job.clone()?;
        listening
            .iter()
            .all(|l| l.job.as_deref() == Some(first.as_str()))
            .then(|| self.os.job(&first))
    }

    /// The job holding `port`, once one holds it and `ready` says it is as
    /// awaited.
    pub async fn held(&self, port: u16, what: &str, ready: impl Fn(&Job) -> bool) -> Job {
        until(what, || async { self.holder(port).filter(|j| ready(j)) }).await
    }

    /// The job `name`, as the person's tools say it now.
    pub fn job(&self, name: &str) -> Job {
        self.os.job(name)
    }

    /// What this computer's manager knows, and what listens on each of
    /// `ports`: equal before and after, nothing changed.
    pub fn world(&self, ports: &[u16]) -> Seen {
        (
            self.os.jobs(),
            ports.iter().map(|p| self.os.listeners(*p)).collect(),
        )
    }

    /// `argv` started by hand in `folder`, as the person's terminal starts
    /// it; stopped when dropped.
    pub fn by_hand(&self, argv: &[&str], folder: &Path) -> ByHand {
        ByHand(self.os.by_hand(argv, folder))
    }

    /// `kill -<signal> <pid>`, as the person's terminal sends it.
    pub fn kill(&self, signal: &str, pid: u32) {
        let sent = std::process::Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string())
            .status();
        assert!(sent.unwrap().success(), "kill -{signal} {pid}");
    }

    /// The computer shut down and started again and its person logged in;
    /// once svrngs answers again where `svrngs` says it comes back.
    pub async fn restart(&mut self, svrngs: bool) {
        self.os
            .restart()
            .unwrap_or_else(|why| panic!("{} did not start again: {why}", self.name));
        if svrngs {
            self.answering().await;
        }
    }

    /// The job `name` stopped and never started at login again, as the
    /// person's own tool does it (`systemctl --user disable --now`).
    pub fn stops_for_good(&self, name: &str) {
        self.os.stop_for_good(name);
    }

    /// Why this computer can't bound a job's cores and memory, if it can't.
    pub fn cannot_bound(&self) -> Option<String> {
        self.os.cannot_bound()
    }

    /// The port svrngs's own API answers on here.
    pub fn api_port(&self) -> u16 {
        self.api.port()
    }

    /// The power cut here: every process gone at once, svrngs and what it
    /// keeps among them, none told.
    pub fn cut_power(&mut self) {
        self.os.cut_power();
    }

    /// Powered on again after [`Computer::cut_power`], its person logged
    /// in; once svrngs answers again, where svrngs is kept at login.
    pub async fn boots(&mut self) {
        self.os
            .boot()
            .unwrap_or_else(|why| panic!("{} did not start again: {why}", self.name));
        self.answering().await;
    }

    /// Give's program of this build, put beside svrngs here as an install
    /// puts it (web/install.sh `put`, --give).
    fn give_program(&self) -> PathBuf {
        let built = std::env::current_exe().unwrap();
        let give = built.parent().and_then(Path::parent).unwrap().join("give");
        assert!(
            give.is_file(),
            "no give beside this build at {}: cargo build -p give",
            give.display()
        );
        let here = self.program.parent().unwrap().join("give");
        if !here.is_file() {
            linked(&give, &here);
        }
        here
    }

    /// Give turned on here for its person (the catalog's adapter seam 1,
    /// `give_enabled`): today `give keep --card <card>...` kept running beside
    /// svrngs at login, as `install.sh --give` keeps it (web/install.sh
    /// `keep`: started again on failure, waited for as it stops), copying
    /// every [`GIVE_EVERY`] seconds; after the rewrite, svrngs keeps what
    /// the group gives itself, and this starts nothing.
    pub fn give_on(&self, cards: &[&Path], impl_: Give) {
        if let Give::Node = impl_ {
            return;
        }
        let give = self.give_program();
        let mut run = vec![give.display().to_string(), "keep".into()];
        for card in cards {
            run.extend(["--card".into(), card.display().to_string()]);
        }
        // Its PATH its person's, as install.sh writes the shell's into the
        // unit: Give runs `svrngs` and `podman` by name (lend.rs `Svrngs`),
        // and without it could not run svrngs at all ("No such file or
        // directory", the second run of g_start_01).
        let path = self.os.env().into_iter().find(|(k, _)| k == "PATH");
        let env = [
            (
                "SVRNGS_DIR",
                self.home.join(".svrngs").display().to_string(),
            ),
            ("PATH", path.map(|(_, v)| v).unwrap_or_default()),
            ("GIVE_TEST_EVERY", GIVE_EVERY.to_string()),
            ("RUST_LOG", "give=debug".to_string()),
        ];
        self.os
            .keeps("give", &run, &env, &self.home.join("give.log"))
            .unwrap_or_else(|why| panic!("Give on {}: {why}", self.name));
    }

    /// Give brought to the group `name` from here, with `card` on its
    /// shelf (the catalog's adapter seam 1, `give_brought`): today `give
    /// page <group> --card <card>`, as Give's README says anyone does once;
    /// after the rewrite, whatever brings Give's page to a group.
    pub async fn give_brought(&self, name: &str, cards: &[&Path], impl_: Give) {
        if let Give::Node = impl_ {
            return;
        }
        let mut run = tokio::process::Command::new(self.give_program());
        run.args(["page", name]);
        for card in cards {
            run.arg("--card").arg(card);
        }
        run.env_clear()
            .envs(self.os.env())
            .env("SVRNGS_DIR", self.home.join(".svrngs"))
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let out = tokio::time::timeout(HANG_GUARD, run.output()).await;
        let out = out.expect("give page within the hang guard").unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && said.contains(&format!("Give is in {name}")),
            "{} brings Give to {name}: {said}{}",
            self.name,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Give's controller here killed, `kill -9`, as a crash ends it, and
    /// left to what keeps it running to start again (the catalog's
    /// `kill(c, controller, -9)`): today `give keep`, as the job it is
    /// kept in says it; after the rewrite, svrngs, the job holding its own
    /// API's port.
    pub fn controller_killed(&self, impl_: Give) {
        let job = match impl_ {
            Give::Today => self.os.job("give.service"),
            Give::Node => self
                .holder(self.api.port())
                .expect("svrngs holds its API's port"),
        };
        let pid = job
            .pid
            .unwrap_or_else(|| panic!("Give's controller runs on {}: {job:?}", self.name));
        self.kill("KILL", pid);
    }

    /// Whether Give's controller here runs now, a new run since `was`, as
    /// what keeps it says (see [`Computer::controller_killed`]).
    pub fn controller(&self, impl_: Give) -> Job {
        match impl_ {
            Give::Today => self.os.job("give.service"),
            Give::Node => self
                .holder(self.api.port())
                .expect("svrngs holds its API's port"),
        }
    }
}

/// Which Give a scenario runs against: today's program beside svrngs, or
/// the controller inside svrngs after the rewrite.
#[allow(dead_code, reason = "the rewrite's arm is chosen once it lands")]
pub enum Give {
    Today,
    Node,
}

/// A terminal a command runs in: what it shows, and keys typed into it.
pub struct Terminal {
    child: tokio::process::Child,
    out: tokio::process::ChildStdout,
    keys: Option<tokio::process::ChildStdin>,
    shown: Vec<u8>,
}

impl Terminal {
    /// What it showed so far.
    pub fn shown(&self) -> String {
        String::from_utf8_lossy(&self.shown).replace("\r\n", "\n")
    }

    /// Once it shows `text`; false if the command ended first.
    pub async fn shows(&mut self, text: &str) -> bool {
        let read = tokio::time::timeout(HANG_GUARD, async {
            let mut chunk = [0u8; 4096];
            while !self.shown().contains(text) {
                match self.out.read(&mut chunk).await.unwrap_or(0) {
                    0 => return false,
                    n => self.shown.extend_from_slice(&chunk[..n]),
                }
            }
            true
        });
        read.await
            .unwrap_or_else(|_| panic!("no {text:?} within the hang guard: {}", self.shown()))
    }

    /// `line` typed, then Enter.
    pub async fn types(&mut self, line: &str) {
        let keys = self.keys.as_mut().expect("the terminal takes keys");
        keys.write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
        keys.flush().await.unwrap();
    }

    /// What it showed once the command ended, and how it ended.
    pub async fn ends(mut self) -> Said {
        self.keys.take();
        let mut rest = Vec::new();
        let so_far = self.shown();
        let (mut out, child) = (self.out, self.child);
        let ended = tokio::time::timeout(HANG_GUARD, async {
            let _ = out.read_to_end(&mut rest).await;
            child.wait_with_output().await.unwrap()
        });
        let ended = ended
            .await
            .unwrap_or_else(|_| panic!("the terminal did not end within the hang guard: {so_far}"));
        Said {
            code: ended.status.code().unwrap_or(-1),
            out: so_far + &String::from_utf8_lossy(&rest).replace("\r\n", "\n"),
            err: String::from_utf8_lossy(&ended.stderr).into_owned(),
        }
    }
}

/// A program the person started by hand, stopped when this is dropped.
pub struct ByHand(std::process::Child);

impl ByHand {
    /// Whether it still runs.
    pub fn runs(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }

    /// Stopped, as Ctrl+C in its terminal stops it, and gone.
    pub fn stop(mut self) {
        let _ = std::process::Command::new("kill")
            .args(["-INT", &self.0.id().to_string()])
            .status();
        let _ = self.0.wait();
    }
}

impl Drop for ByHand {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `read` again every tenth of a second until it gives a value, within the
/// hang guard: a guard on a hang, never the claim.
pub async fn until<T, F: std::future::Future<Output = Option<T>>>(
    what: &str,
    mut read: impl FnMut() -> F,
) -> T {
    let began = Instant::now();
    loop {
        if let Some(got) = read().await {
            return got;
        }
        assert!(
            began.elapsed() < HANG_GUARD,
            "{what}: not within the hang guard"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What answers `GET /` on 127.0.0.1:`port`, as a person's own browser on
/// that computer gets it; none while nothing does.
pub async fn fetch(port: u16) -> Option<String> {
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let got = http
        .get(format!("http://127.0.0.1:{port}/"))
        .send()
        .await
        .ok()?;
    got.status().is_success().then_some(())?;
    got.text().await.ok()
}

/// What a [`crate::as_main::svrngs`] printed past libtest's header.
fn past_header(out: &[u8]) -> String {
    let said = String::from_utf8_lossy(out);
    let first: String = crate::as_main::HEADER
        .iter()
        .map(|l| format!("{l}\n"))
        .collect();
    said.strip_prefix(&first).unwrap_or(&said).to_string()
}

/// `from` at `to`, linked where both are on one disk, else copied: each
/// computer's own program files, as an install puts them.
fn linked(from: &Path, to: &Path) {
    if std::fs::hard_link(from, to).is_err() {
        std::fs::copy(from, to).unwrap();
    }
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// This system's [`Os`], booted for the computer at `home`.
#[cfg(target_os = "linux")]
fn boot(scenario: &str, home: &Path, bin: &Path) -> Result<Box<dyn Os>, Unready> {
    Ok(Box::new(crate::linux::Linux::boot(scenario, home, bin)?))
}

#[cfg(not(target_os = "linux"))]
fn boot(_: &str, _: &Path, _: &Path) -> Result<Box<dyn Os>, Unready> {
    Err(Unready::CouldNotJudge(
        "a computer here is a systemd user manager of its own, which is Linux's: the gate image judges it (scripts/gate/README.md); a Mac's launchd tier is not built yet".into(),
    ))
}
