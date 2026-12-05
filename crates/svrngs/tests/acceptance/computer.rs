//! A scenario's computers ([`World`], [`Computer`]): each a real computer's
//! operating system of its own ([`Os`]), svrngs of this build kept running
//! in it as a person's login keeps it, as an install puts it, and a person
//! at it, who runs `svrngs` in a terminal,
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

    /// How a job runs `program` so that it, and nothing it runs, reads its
    /// realtime clock moved by the offset `file` holds (`+61`, `-3600`, in
    /// seconds), its monotonic clock untouched, as a laptop's suspend
    /// moves only the first: on Linux, libfaketime. Or why this computer
    /// can't.
    fn clock_from(&self, file: &Path, program: &Path) -> Result<Clocked, Unready>;

    /// Once the process `pid` reads its clock as [`Os::clock_from`] moves
    /// it, and hands that clock to nothing it runs; else why not.
    fn clock_moves(&self, pid: u32) -> Result<(), String>;

    /// The job `name` told `what`, as the person's own tool tells it
    /// (`systemctl --user`; `launchctl`): once it has, or why not.
    fn tell(&self, name: &str, what: Tell) -> Result<(), String>;
}

/// What a person's tool tells a job.
#[derive(Debug, Clone, Copy)]
pub enum Tell {
    Stop,
    Restart,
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
        writable(&dir);
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!(
                "{}, left by an earlier run, could not be removed: {e}",
                dir.display()
            ),
            _ => std::fs::create_dir_all(&dir).unwrap(),
        }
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
        self.computer_of(name, None).await
    }

    /// [`World::computer`], running `release`'s svrngs and Give, where one
    /// is named, in place of this build's.
    pub async fn computer_of(&self, name: &str, release: Option<&Release>) -> Option<Computer> {
        match Computer::start(&self.name, &self.dir.join(name), name, release).await {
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
    /// The Give program an install puts beside svrngs here: this build's,
    /// or a release's ([`World::computer_of`]).
    give: PathBuf,
    /// Whether svrngs here is a release's, not this build's, until
    /// [`Computer::updated`].
    release: bool,
    /// What [`Computer::give_on`] keeps Give with beyond what an install
    /// gives it: a scenario's seams, [`Computer::give_clock`] and
    /// [`Computer::give_faults`].
    seams: std::sync::Mutex<Seams>,
}

/// A scenario's seams into the Give a computer keeps: its realtime clock's
/// offset from the wall's, in seconds, and how Give runs to read it; the
/// folder of the programs it runs through, faults planted there.
#[derive(Default)]
struct Seams {
    clock: Option<(i64, Clocked)>,
    faults: Option<PathBuf>,
}

/// How a job runs its program on a clock a file moves ([`Os::clock_from`]):
/// what runs it, before its own command, and what its environment adds.
pub struct Clocked {
    pub before: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Where a computer's seams keep their files, in its home.
const SEAMS: &str = ".svrngs-gate";

/// How often today's Give copies what it keeps into the group's folder, in
/// seconds: its own `GIVE_TEST_EVERY` (apps/give/src/main.rs `run_keep`),
/// a few of its 2 s rounds, so a scenario's copies come in seconds, not
/// Give's five minutes.
pub const GIVE_EVERY: u64 = 6;

/// A release's svrngs and Give, as `last-release.sh <tag>` and `<tag> give`
/// build them (crates/svrngs/tests/scenes/last-release.sh): its svrngs the
/// tag's `address` test binary, run as svrngs as this build's is
/// (as_main.rs `svrngs_here`); and its Keeper, as `<tag> keeper` builds it,
/// where the step named one: the program a release's svrngs keeps programs
/// through, which this build has none of.
pub struct Release {
    pub svrngs: PathBuf,
    pub give: PathBuf,
    pub keeper: Option<PathBuf>,
}

impl Release {
    /// The last release before this commit, as the acceptance step names it
    /// (acceptance/gate.sh: `SVRNGS_TEST_PREVIOUS`, `GIVE_TEST_PREVIOUS`);
    /// or why it isn't here.
    pub fn last() -> Result<Release, String> {
        let named = |var: &str| {
            let at = std::env::var_os(var).map(PathBuf::from);
            at.filter(|p| p.is_file()).ok_or_else(|| {
                format!("no {var} naming the last release's program: crates/svrngs/tests/acceptance/gate.sh builds it with crates/svrngs/tests/scenes/last-release.sh")
            })
        };
        Ok(Release {
            svrngs: named("SVRNGS_TEST_PREVIOUS")?,
            give: named("GIVE_TEST_PREVIOUS")?,
            keeper: named("KEEPER_TEST_PREVIOUS").ok(),
        })
    }
}

impl Computer {
    async fn start(
        scenario: &str,
        home: &Path,
        name: &str,
        release: Option<&Release>,
    ) -> Result<Computer, Unready> {
        std::fs::create_dir_all(home).unwrap();
        // svrngs, as an install puts it: this binary's own build, linked
        // into the computer's own folder, and the program named `svrngs`
        // there (as_main.rs).
        let exe = std::env::current_exe().unwrap();
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let here = bin.join("svrngs-acceptance");
        linked(&exe, &here);
        // A release's svrngs, where one is named, beside this build's, to
        // which [`Computer::updated`] moves the computer; and the release's
        // Keeper beside it, as its install put it, where one is named
        // ([`Release::keeper`]): this build has none.
        let run = match release {
            Some(release) => {
                let old = bin.join("svrngs-release");
                linked(&release.svrngs, &old);
                if let Some(keeper) = &release.keeper {
                    linked(keeper, &bin.join("svrngs-keeper"));
                }
                old
            }
            None => here,
        };
        let program = crate::as_main::installed_from(&bin, &run, crate::as_main::build_relay());
        let give = match release {
            Some(release) => release.give.clone(),
            None => exe.parent().and_then(Path::parent).unwrap().join("give"),
        };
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
            give,
            release: release.is_some(),
            seams: Default::default(),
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
        self.session = self.opened(None).await;
    }

    /// `route` of svrngs's API asked as a program here asks it, its answer:
    /// by this build's own client, which asks only a svrngs of its build
    /// (svrngs-node api.rs `proven`); on a computer still running a release
    /// ([`World::computer_of`]), by that release's `svrngs ask`.
    async fn asked(&self, route: &str, body: Option<String>) -> Option<Vec<u8>> {
        if self.release {
            let mut args = vec!["ask", route];
            args.extend(body.as_deref());
            let said = self.svrngs(&args).await;
            return (said.code == 0).then(|| said.out.into_bytes());
        }
        let at = format!("http://{}", self.api);
        let got = svrngs_node::api::asked(&at, route, &self.token, body).await;
        got.ok().map(|(_, got)| got)
    }

    /// The key an open enrolls at the home page, or at the lend `lend`'s
    /// origin (common/mod.rs `opened_at`), asked by [`Computer::asked`].
    async fn opened(&self, lend: Option<&str>) -> Vec<u8> {
        let body = lend.map_or(json!({}), |l| json!({ "lend": l }));
        let open = self.asked("/v1/open", Some(body.to_string())).await;
        let open = open.unwrap_or_else(|| panic!("{}'s svrngs answers /v1/open", self.name));
        crate::common::redeemed_at(self.api, &open).await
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
        let got = self.asked(path, None).await.unwrap_or_default();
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
        let key = self.opened(Some(label)).await;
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

    /// `podman <args>`, as this computer's person runs it: what it said.
    pub fn podman(&self, args: &[&str]) -> Said {
        let out = std::process::Command::new("podman")
            .args(args)
            .env_clear()
            .envs(self.os.env())
            .current_dir(&self.home)
            .output()
            .expect("podman runs");
        Said {
            code: out.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// `svrngs-keeper <args>`, the release's Keeper beside svrngs here
    /// ([`Release::keeper`]), as its person ran it in a terminal-less
    /// shell: what it said.
    pub fn keeper(&self, args: &[&str]) -> Said {
        let keeper = self.program.parent().unwrap().join("svrngs-keeper");
        let out = std::process::Command::new(&keeper)
            .args(args)
            .env_clear()
            .envs(self.os.env())
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|e| panic!("{} runs: {e}", keeper.display()));
        Said {
            code: out.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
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

    /// Give's program, this build's or the release's this computer runs,
    /// put beside svrngs here as an install puts it (web/install.sh `put`,
    /// --give).
    fn give_program(&self) -> PathBuf {
        let give = &self.give;
        assert!(
            give.is_file(),
            "no give at {}: cargo build -p give",
            give.display()
        );
        let here = self.program.parent().unwrap().join("give");
        if !here.is_file() {
            linked(give, &here);
        }
        here
    }

    /// This build put in place of the release this computer ran, as a
    /// package's update puts it, svrngs's program and Give's, and each
    /// started again as the update does, svrngs first; once svrngs
    /// answers. What either kept stays as it was.
    pub async fn updated(&mut self) {
        let bin = self.program.parent().unwrap().to_path_buf();
        let here = bin.join("svrngs-acceptance");
        self.program = crate::as_main::installed_from(&bin, &here, crate::as_main::build_relay());
        let built = std::env::current_exe().unwrap();
        self.give = built.parent().and_then(Path::parent).unwrap().join("give");
        self.release = false;
        // Removed, then put: the running Give keeps the old file open, as
        // a package's update leaves it.
        let at = bin.join("give");
        if at.is_file() {
            std::fs::remove_file(&at).unwrap();
            self.give_program();
        }
        for job in ["svrngs.service", "give.service"] {
            if job == "svrngs.service" || at.is_file() {
                self.os
                    .tell(job, Tell::Restart)
                    .unwrap_or_else(|why| panic!("{} did not update: {why}", self.name));
            }
        }
        self.answering().await;
    }

    /// The job `name` told `what` by the person's own tool
    /// (`systemctl --user stop` and the like).
    pub fn tell(&self, name: &str, what: Tell) {
        self.os
            .tell(name, what)
            .unwrap_or_else(|why| panic!("{} on {}: {why}", name, self.name));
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
        let seams = self.seams.lock().unwrap();
        let mut run: Vec<String> = seams
            .clock
            .iter()
            .flat_map(|(_, c)| c.before.clone())
            .collect();
        run.extend([give.display().to_string(), "keep".into()]);
        for card in cards {
            run.extend(["--card".into(), card.display().to_string()]);
        }
        // Its PATH its person's, as install.sh writes the shell's into the
        // unit: Give runs `svrngs` and `podman` by name (lend.rs `Svrngs`),
        // and without it could not run svrngs at all ("No such file or
        // directory", the second run of g_start_01).
        let path = self.os.env().into_iter().find(|(k, _)| k == "PATH");
        let mut path = path.map(|(_, v)| v).unwrap_or_default();
        // The scenario's seams, where it asked for them: the folder of the
        // programs Give runs through first on its PATH, and its clock.
        if let Some(faults) = &seams.faults {
            path = format!("{}:{path}", faults.join("bin").display());
        }
        let mut env = vec![
            (
                "SVRNGS_DIR",
                self.home.join(".svrngs").display().to_string(),
            ),
            ("PATH", path),
            ("GIVE_TEST_EVERY", GIVE_EVERY.to_string()),
            ("RUST_LOG", "give=debug".to_string()),
        ];
        let clock = seams.clock.iter().flat_map(|(_, c)| &c.env);
        env.extend(clock.map(|(k, v)| (k.as_str(), v.clone())));
        self.os
            .keeps("give", &run, &env, &self.home.join("give.log"))
            .unwrap_or_else(|why| panic!("Give on {}: {why}", self.name));
    }

    /// Give's realtime clock here read `offset` seconds from the wall's,
    /// then moved only as the scenario moves it ([`Computer::give_clock_moved`]),
    /// by an event and never a wait (can-831cdf60283f): Give's own minute,
    /// its RETRY and EARLY, has no setting (apps/give/src/keep.rs). Only
    /// Give's process, only its realtime clock, as a laptop's suspend
    /// moves it; svrngs, podman and the app keep the wall's. Asked before
    /// [`Computer::give_on`]; or why it can't be here, the scenario then
    /// never-ran.
    pub fn give_clock(&self, offset: i64) -> Result<(), Unready> {
        let file = self.home.join(SEAMS).join("give-clock");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let clocked = self.os.clock_from(&file, &self.give_program())?;
        clock_written(&file, offset);
        self.seams.lock().unwrap().clock = Some((offset, clocked));
        Ok(())
    }

    /// Give's realtime clock here moved on by `by` seconds, at once, as a
    /// laptop's clock jumps when it wakes; Give reads it at its next look.
    pub fn give_clock_moved(&self, by: i64) {
        let mut seams = self.seams.lock().unwrap();
        let (offset, _) = (seams.clock.as_mut())
            .unwrap_or_else(|| panic!("{}'s Give clock was not asked for first", self.name));
        *offset += by;
        clock_written(&self.home.join(SEAMS).join("give-clock"), *offset);
    }

    /// Once Give runs here reading its clock as [`Computer::give_clock`]
    /// sets it; else why not, since a scenario moving a clock Give does
    /// not read would judge nothing.
    pub async fn give_clock_taken(&self) -> Result<(), String> {
        let what = format!("Give runs on {}", self.name);
        let pid = until(&what, || async { self.os.job("give.service").pid }).await;
        (self.os.clock_moves(pid))
            .map_err(|why| format!("Give on {} (pid {pid}): {why}", self.name))
    }

    /// `podman` and `svrngs`, as Give runs them here, each a program in
    /// the folder put first on Give's PATH that runs the real one, but for
    /// a fault the scenario plants ([`Computer::fault`]): the smallest
    /// seam at the OS's own boundary, since Give runs both by name
    /// (svrngs-keeper's podman.rs `Podman::default`, give's lend.rs
    /// `Svrngs::default`). Only Give's: the person's own tools, svrngs
    /// included, run the real ones. Asked before [`Computer::give_on`].
    pub fn give_faults(&self) {
        let faults = self.home.join(SEAMS).join("faults");
        std::fs::create_dir_all(faults.join("bin")).unwrap();
        let podman = (self.os.env().into_iter())
            .find(|(k, _)| k == "PATH")
            .and_then(|(_, path)| {
                std::env::split_paths(&path)
                    .map(|dir| dir.join("podman"))
                    .find(|p| p.is_file())
            })
            .expect("podman on this computer's PATH");
        // As each fails: podman's own exit for its errors; svrngs's for a
        // command it could not judge (refusal.rs `exit_code`), never 1,
        // which Give reads as nothing lent by that name (keep.rs `halt`).
        for (name, real, code) in [
            ("podman", podman.as_path(), 125),
            ("svrngs", &self.program, 3),
        ] {
            let fault = faults.join(name);
            let hold = faults.join(format!("{name}.hold"));
            let script = format!(
                "#!/bin/sh\n# {name} as Give runs it here, failing or holding a command a scenario plants (acceptance computer.rs `fault`, `hold`):\n# while {fault} names its leading words, it fails, saying so, and runs not;\n# while {hold} names them, it waits, saying so in {hold}ing, then runs.\nif [ -s '{fault}' ]; then\n  words=$(head -n 1 '{fault}')\n  case \"$*\" in\n    \"$words\" | \"$words \"*) echo \"Error: $words: a fault the scenario planted\" >&2; exit {code} ;;\n  esac\nfi\nif [ -s '{hold}' ]; then\n  words=$(head -n 1 '{hold}')\n  case \"$*\" in\n    \"$words\" | \"$words \"*) : >'{hold}ing'; while [ -e '{hold}' ]; do sleep 0.2; done ;;\n  esac\nfi\nexec '{real}' \"$@\"\n",
                fault = fault.display(),
                hold = hold.display(),
                real = real.display(),
            );
            let at = faults.join("bin").join(name);
            std::fs::write(&at, script).unwrap();
            set_mode(&at, 0o755);
        }
        self.seams.lock().unwrap().faults = Some(faults);
    }

    /// `program` (`podman`, `svrngs`), as Give runs it here, failing each
    /// command that begins with `words` from now on; with none, the fault
    /// cleared. Seen by Give's next call.
    pub fn fault(&self, program: &str, words: Option<&str>) {
        let faults = self.faults();
        let at = faults.join(program);
        match words {
            Some(words) => {
                let next = faults.join(format!(".{program}"));
                std::fs::write(&next, format!("{words}\n")).unwrap();
                std::fs::rename(&next, &at).unwrap();
            }
            None => {
                let _ = std::fs::remove_file(&at);
            }
        }
    }

    /// `program` as Give runs it here, holding each command that begins
    /// with `words` from now until [`Computer::let_go`].
    pub fn hold(&self, program: &str, words: &str) {
        let hold = self.faults().join(format!("{program}.hold"));
        let next = hold.with_extension("next");
        std::fs::write(&next, format!("{words}\n")).unwrap();
        std::fs::rename(&next, &hold).unwrap();
    }

    /// Once Give calls what [`Computer::hold`] holds of `program`.
    pub async fn holding(&self, program: &str) {
        let holding = self.faults().join(format!("{program}.holding"));
        until(
            &format!("{}'s Give calls what is held", self.name),
            || async { holding.is_file().then_some(()) },
        )
        .await;
    }

    /// What [`Computer::hold`] holds of `program`, let run.
    pub fn let_go(&self, program: &str) {
        let hold = self.faults().join(format!("{program}.hold"));
        std::fs::remove_file(&hold).unwrap();
        let _ = std::fs::remove_file(hold.with_extension("holding"));
    }

    fn faults(&self) -> PathBuf {
        let seams = self.seams.lock().unwrap();
        (seams.faults.clone())
            .unwrap_or_else(|| panic!("{}'s Give faults were not asked for first", self.name))
    }

    /// The lines of what Give said here (its words to its person, and its
    /// traces) holding `text`: a person reads them in their journal.
    pub fn give_said(&self, text: &str) -> usize {
        let log = std::fs::read_to_string(self.home.join("give.log")).unwrap_or_default();
        log.lines().filter(|l| l.contains(text)).count()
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

/// The offset `offset`, in seconds, as libfaketime reads one (`+61`,
/// `-3600`), written whole, so a read never meets half of it.
fn clock_written(file: &Path, offset: i64) {
    let next = file.with_extension("next");
    std::fs::write(&next, format!("{offset:+}\n")).unwrap();
    std::fs::rename(&next, file).unwrap();
}

/// `from` at `to`, linked where both are on one disk, else copied: each
/// computer's own program files, as an install puts them. Never over a
/// file already at `to`: a copy onto a link of `from` truncates `from`
/// itself, as one left by an earlier run emptied the build's
/// svrngs-keeper for every computer after it.
fn linked(from: &Path, to: &Path) {
    match std::fs::hard_link(from, to) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            std::fs::copy(from, to).unwrap();
        }
        Err(e) => panic!("{} at {}: {e}", from.display(), to.display()),
    }
}

/// Every folder below `dir` writable by its owner, so an earlier run's
/// can be removed: a computer's podman (vfs) keeps an image's root at
/// 0555, which no one may empty (`.local/share/containers/storage/vfs/dir/
/// <layer>`, after one run of G-STOP-01 on the arm64 runner).
fn writable(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            let path = entry.path();
            if let Ok(meta) = entry.metadata() {
                let mode = meta.permissions().mode() | 0o700;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode));
            }
            writable(&path);
        }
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
