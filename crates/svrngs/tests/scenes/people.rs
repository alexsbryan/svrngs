//! A scene's people: each a real `svrngs` with its own HOME, at a relay on 127.0.0.1, never one off this host
//! (docs/CHECKS.md, seam R).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use iroh_relay::server::Server;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

use crate::harness::{browsers, relay, relay_url, repo, site, Engine};

use crate::fresh;

/// The traces each person's svrngs keeps in `svrngs.log` in its HOME, at debug; the canonical gate reads which relay
/// tier it met (`at_n0`).
const TRACED: &str =
    "info,door=debug,uid=debug,origin=debug,folder=debug,state=debug,home=debug,removal=debug,tiers=debug,svrngs_node::ring_sync=debug,custody=debug,keep=debug,carriage=debug,transport=warn";

/// [`TRACED`], and the filters `SCENES_TRACED` names after it, as a run
/// that reads iroh's path choices adds `iroh::_events=debug` (give-redial).
fn traced() -> String {
    match std::env::var("SCENES_TRACED") {
        Ok(more) => format!("{TRACED},{more}"),
        Err(_) => TRACED.to_string(),
    }
}

/// How long a driver may run before it is said hung, never a claim; the longest makes under 20 guarded waits
/// (2026-11-30), so 30 guards suffice.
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

/// Reads `every` apart enough to fill the hang guard (common/timing.rs), so load only makes a read later, never the
/// wait shorter.
pub fn tries(every: Duration) -> u32 {
    (crate::timing::HANG_GUARD.as_millis() / every.as_millis()) as u32
}

/// A scene's place: its relay on 127.0.0.1 and its people's homes under `target/scenes/`, kept after a failure so each
/// `svrngs.log` can be read.
pub struct Scene {
    pub relay: Server,
    dir: PathBuf,
    /// The program each person whose computer runs another build runs as
    /// `svrngs` ([`Scene::runs`]); everyone else runs [`program`].
    builds: std::sync::Mutex<std::collections::BTreeMap<String, PathBuf>>,
    /// What each person's svrngs is given beyond the scene's own
    /// ([`Scene::sets`]).
    sets: std::sync::Mutex<std::collections::BTreeMap<String, Env>>,
    /// Whether its people's computers keep a group's apps, and what each
    /// one's svrngs is given for it ([`Scene::keeps_apps`]).
    keeping: Option<Env>,
    /// This scene's place among this process's, which a Mac's labels name.
    nth: usize,
}

/// Variables a program is given, by name.
type Env = Vec<(String, String)>;

/// `dir` gone with all an earlier run left, or the scene fails. Podman (vfs) keeps image roots at 0555, so dirs are
/// made writable first.
fn emptied(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
                let (path, is_dir) = (entry.path(), entry.file_type().is_ok_and(|t| t.is_dir()));
                if is_dir {
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700));
                    stack.push(path);
                }
            }
        }
    }
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            panic!(
                "{}, left by an earlier run, could not be removed: {e}",
                dir.display()
            )
        }
        _ => {}
    }
}

static SCENES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Scene {
    /// The scene `name` in `engine`, its place emptied first.
    pub async fn new(name: &str, engine: Engine) -> Scene {
        let dir = repo().join(format!("target/scenes/{name}-{}", engine.as_str()));
        emptied(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Homes with no `..` in their path, as acceptance's (computer.rs `repo`): through `..`, `systemctl --user
        // enable` of svrngs.service failed (2026-12-05).
        let dir = dir.canonicalize().unwrap();
        Scene {
            relay: relay().await,
            dir,
            builds: Default::default(),
            sets: Default::default(),
            keeping: None,
            nth: SCENES.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }

    /// Each person's computer keeps a group's apps from now on, as an install does; or why none can here, for the scene
    /// to say never-ran.
    pub fn keeps_apps(&mut self) -> Result<(), String> {
        self.keeping = Some(keeping()?);
        Ok(())
    }

    /// `name`'s svrngs given `key` as `value`, from its next start on.
    pub fn sets(&self, name: &str, key: &str, value: &str) {
        let mut sets = self.sets.lock().unwrap();
        let env = sets.entry(name.to_string()).or_default();
        env.push((key.into(), value.into()));
    }

    /// `name`'s computer runs `build` as `svrngs` from its next start, as another release's install does; `None`
    /// returns it to [`program`].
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
        let mut run = svrngs(&self.program_of(name), &home, name, args, &Vec::new());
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

    /// The page built from this commit (harness.rs `site`), served on `localhost` by web/tests/serve.mjs, where a phone
    /// joins; killed on drop.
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
        let mut run = svrngs(
            &self.program_of(&who.name),
            &who.home,
            &who.name,
            args,
            &who.env,
        )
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

    /// `svrngs <args>` in `name`'s home, returned once its API answers. Where people keep apps on Linux, its computer
    /// boots first, `args` beside it.
    pub async fn start(&self, name: &str, args: &[&str]) -> Person {
        let home = self.dir.join(name.to_lowercase());
        std::fs::create_dir_all(&home).unwrap();
        let build = self.pinned(name);
        let pinned = build.is_some();
        let build = build.unwrap_or_else(|| program().0);
        let mut env = (self.sets.lock().unwrap().get(name).cloned()).unwrap_or_default();
        #[cfg(target_os = "linux")]
        if self.keeping.is_some() {
            return self.computer(name, home, build, args, env).await;
        }
        let mut labels = String::new();
        if let Some(keeping) = &self.keeping {
            // A Mac's: what it keeps named apart from every other
            // computer's in this person's one launchd and Podman machine.
            labels = format!(
                "st{}-{}-{}-",
                std::process::id(),
                self.nth,
                name.to_lowercase()
            );
            env.push(("SVRNGS_TEST_LABELS".into(), labels.clone()));
            env.extend(keeping.iter().cloned());
            machine_in(&home);
        }
        let runs = Runs::Process(spawned(&build, &home, name, args, &env));
        let mut person = Person::of(name, home, runs, build, env, labels, pinned);
        person.answering().await;
        person
    }

    /// `name`'s computer booted and logged in, svrngs kept running as login keeps it (acceptance's linux.rs); then
    /// `svrngs <args>` beside it.
    #[cfg(target_os = "linux")]
    async fn computer(
        &self,
        name: &str,
        home: PathBuf,
        build: PathBuf,
        args: &[&str],
        env: Env,
    ) -> Person {
        use crate::os::Os as _;
        let scene = self.dir.file_name().unwrap().to_string_lossy().into_owned();
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let os = crate::linux::Linux::boot(&scene, &home, &bin).unwrap_or_else(|why| {
            let (crate::os::Unready::NeverRan(why) | crate::os::Unready::CouldNotJudge(why)) = why;
            panic!("{name}'s computer did not boot: {why}")
        });
        let traced = traced();
        let mut given = vec![("RUST_LOG", traced), ("NO_COLOR", "1".to_string())];
        given.extend(env.iter().map(|(k, v)| (k.as_str(), v.clone())));
        let (root, log) = (home.join(".svrngs"), home.join("svrngs.log"));
        // This build's, not a pinned older one's, which reads no choice and would leave one its upgrade then takes.
        if build == program().0 {
            fresh::free_choice(&root);
        }
        let kept = os.keeps_svrngs(&build, &root, &log, &given);
        kept.unwrap_or_else(|why| panic!("{name}'s computer keeps no svrngs: {why}"));
        let env = os.env();
        let runs = Runs::Computer(os);
        let mut person = Person::of(name, home, runs, build, env, String::new(), false);
        person.answering().await;
        if !args.is_empty() {
            self.command(&person, args, "").await;
        }
        person
    }
}

/// What a person's svrngs is given where it keeps a group's apps, or why none can be kept here; on Linux nothing, its
/// computer its own.
#[cfg(target_os = "linux")]
fn keeping() -> Result<Env, String> {
    match crate::linux::unready() {
        Some(crate::os::Unready::NeverRan(why) | crate::os::Unready::CouldNotJudge(why)) => {
            Err(why)
        }
        None => Ok(Vec::new()),
    }
}

/// [`keeping`] on a Mac: in a scene's HOME Podman finds no machine, so svrngs is given the machine's socket (svrngs-keeper keep/os.rs
/// `podman_runs`).
#[cfg(target_os = "macos")]
fn keeping() -> Result<Env, String> {
    let asked = crate::podman::podman()
        .args([
            "machine",
            "inspect",
            "--format",
            "{{.ConnectionInfo.PodmanSocket.Path}}",
        ])
        .output();
    let socket = asked
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    let socket = socket.ok_or(
        "no Podman machine answers here, and a Mac keeps a group's apps in one: `podman machine init --now`",
    )?;
    Ok(vec![("CONTAINER_HOST".into(), format!("unix://{socket}"))])
}

/// Links Podman's config and data from the person's real home into `home`: `podman machine ssh` finds the machine only
/// there. Linked, never copied.
fn machine_in(home: &Path) {
    let Some(mine) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    for at in [".config/containers", ".local/share/containers"] {
        let (theirs, here) = (mine.join(at), home.join(at));
        std::fs::create_dir_all(here.parent().unwrap()).unwrap();
        if theirs.is_dir() && !here.exists() {
            std::os::unix::fs::symlink(&theirs, &here).unwrap();
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn keeping() -> Result<Env, String> {
    Err("a scene's computer keeps a group's apps on Linux and on a Mac".into())
}

/// `svrngs <args>` started in `home` with `env`, its traces appended to
/// its `svrngs.log`, so a person started again keeps what it traced.
fn spawned(program: &Path, home: &Path, name: &str, args: &[&str], env: &Env) -> Child {
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join("svrngs.log"))
        .unwrap();
    let mut child = svrngs(program, home, name, args, env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log)
        .spawn()
        .expect("this build's svrngs runs");
    // What it prints, drained so it never blocks on a full pipe.
    let out = child.stdout.take().unwrap();
    tokio::spawn(async move {
        let mut lines = tokio::io::BufReader::new(out).lines();
        while let Ok(Some(_)) = lines.next_line().await {}
    });
    child
}

impl Person {
    /// `name`'s computer at `home`, before its API is read
    /// ([`Person::answering`]).
    fn of(
        name: &str,
        home: PathBuf,
        runs: Runs,
        program: PathBuf,
        env: Env,
        labels: String,
        pinned: bool,
    ) -> Person {
        Person {
            name: name.into(),
            home,
            runs,
            program,
            env,
            labels,
            api: SocketAddr::from(([127, 0, 0, 1], 0)),
            page: String::new(),
            http: reqwest::Client::new(),
            session: Vec::new(),
            pinned,
        }
    }

    /// Once its svrngs answers where it says it does, the home page opened
    /// as its browser opens it.
    async fn answering(&mut self) {
        let (home, name, pinned) = (&self.home, &self.name, self.pinned);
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
            let (status, answer) = asked_as_app(home, "/v1/open", Some("{}".into())).await;
            assert_eq!(status, 200, "{name}'s /v1/open: {answer}");
            crate::common::redeemed_at(api, answer.as_bytes()).await
        } else {
            crate::common::opened_at(api, token.trim(), None).await
        };
        (self.api, self.page, self.http, self.session) = (api, page, http, session);
    }
}

/// The program run as `svrngs`, and the lines it prints first: `SCENES_BINARY` pins a shipped build; else this test
/// binary at a local relay.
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
/// nothing else of this computer's environment but its `PATH`, and `env`
/// after those.
fn svrngs(program: &Path, home: &Path, name: &str, args: &[&str], env: &Env) -> Command {
    // As in `computer`: this build only.
    if program == self::program().0 {
        fresh::free_choice(&home.join(".svrngs"));
    }
    let mut c = match elsewhere(name) {
        Some((by, given)) => {
            let mut c = Command::new(by);
            c.args(given).arg(program);
            c
        }
        None => Command::new(program),
    };
    // In its home, as a terminal's there: a podman it starts in the checkout leaves `oom` there (scripts/check.sh `step`).
    c.args(args)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("USER", name.to_lowercase())
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("RUST_LOG", traced())
        .env("NO_COLOR", "1")
        .envs(env.iter().cloned())
        .kill_on_drop(true);
    c
}

/// `SCENES_REMOTE=<name> <command> [<arg>…]`: `name`'s svrngs run by that command, the program and args after, as on
/// another computer.
fn elsewhere(name: &str) -> Option<(String, Vec<String>)> {
    let set = std::env::var("SCENES_REMOTE").ok()?;
    let mut words = set.split_whitespace().map(String::from);
    let (who, by) = (words.next()?, words.next()?);
    who.eq_ignore_ascii_case(name)
        .then(|| (by, words.collect()))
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
/// [`Person::stop`].
pub struct Person {
    pub name: String,
    pub home: PathBuf,
    /// What runs its svrngs, stopped when this is dropped.
    runs: Runs,
    /// The program it runs as `svrngs`, and what each program its person
    /// starts is given beyond its home: a computer's own, or its scene's.
    program: PathBuf,
    env: Env,
    /// What the programs its svrngs keeps are named after, before their
    /// own names: a Mac's in a scene that keeps apps, else none.
    pub labels: String,
    api: SocketAddr,
    page: String,
    http: reqwest::Client,
    /// The home page's origin key, as its browser holds it once opened,
    /// with which each of its requests is proved (common/mod.rs `prove`).
    session: Vec<u8>,
    pinned: bool,
}

/// What runs a person's svrngs: a process of this host's, or a computer of
/// its own (the module's head).
enum Runs {
    Process(Child),
    #[cfg(target_os = "linux")]
    Computer(crate::linux::Linux),
}

impl Person {
    /// The home page's address, as a browser opens it.
    pub fn home_page(&self) -> String {
        format!("http://{}/", self.page)
    }

    /// The group `id`'s page: its things, people, shelf and leaving (grouped.js `address`); [`Person::home_page`] shows
    /// each group only as a card.
    pub fn group_page(&self, id: &str) -> String {
        format!("http://{}/?group={id}", self.page)
    }

    /// Its svrngs stopped, and gone once this returns.
    pub async fn stop(mut self) {
        match &mut self.runs {
            Runs::Process(child) => drop(child.kill().await),
            // Powered off as it is dropped (acceptance's linux.rs).
            #[cfg(target_os = "linux")]
            Runs::Computer(_) => {}
        }
    }

    /// Its computer's power cut: its svrngs and every program it keeps gone
    /// at once, none told, what they wrote kept.
    pub async fn cut_power(&mut self) {
        match &mut self.runs {
            Runs::Process(child) => {
                let _ = child.kill().await;
                unkept(&self.labels, false);
            }
            #[cfg(target_os = "linux")]
            Runs::Computer(os) => crate::os::Os::cut_power(os),
        }
    }

    /// Its computer powered on after [`Person::cut_power`], its person logged in, svrngs answering; what starts at
    /// login started (on a Mac, svrngs alone).
    pub async fn boots(&mut self) {
        match &mut self.runs {
            Runs::Process(child) => {
                *child = spawned(&self.program, &self.home, &self.name, &[], &self.env);
            }
            #[cfg(target_os = "linux")]
            Runs::Computer(os) => {
                let booted = crate::os::Os::boot(os);
                booted.unwrap_or_else(|why| panic!("{} did not boot: {why}", self.name));
            }
        }
        self.answering().await;
    }

    /// `podman <args>` as its computer's person runs it: what it said.
    pub fn podman(&self, args: &[&str]) -> std::process::Output {
        let mut podman = crate::podman::podman();
        #[cfg(target_os = "linux")]
        if let Runs::Computer(_) = &self.runs {
            podman.env_clear();
        }
        let ran = podman.args(args).envs(self.env.iter().cloned()).output();
        ran.expect("podman runs")
    }

    /// The pid of its svrngs, while it runs.
    fn pid(&self) -> u32 {
        match &self.runs {
            Runs::Process(child) => child.id(),
            #[cfg(target_os = "linux")]
            Runs::Computer(os) => crate::os::Os::job(os, "svrngs.service").pid,
        }
        .expect("its svrngs runs")
    }

    /// Its svrngs sent SIGTERM as at shutdown, gone once this returns, killed past the hang guard; how a canonical
    /// fixture is made (canonical/walk.rs).
    pub async fn quits(mut self) {
        let pid = self.pid().to_string();
        let sent = std::process::Command::new("kill")
            .args(["-TERM", &pid])
            .status();
        assert!(sent.unwrap().success(), "kill -TERM {pid}");
        match &mut self.runs {
            Runs::Process(child) => {
                let ended = tokio::time::timeout(crate::timing::HANG_GUARD, child.wait());
                if ended.await.is_err() {
                    eprintln!(
                        "{}'s svrngs did not end within the hang guard of a SIGTERM: killed",
                        self.name
                    );
                    let _ = child.kill().await;
                }
            }
            #[cfg(target_os = "linux")]
            Runs::Computer(_) => panic!(
                "{}'s svrngs is a computer's own, which quits by its power",
                self.name
            ),
        }
    }

    /// Lid closed: svrngs stopped in place (`kill -STOP`), answering and asking nothing; opened (`kill -CONT`), its
    /// timers due for the time slept.
    pub fn lid(&self, closed: bool) {
        let pid = self.pid().to_string();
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

    /// `GET` on this person's home page with the proof its page sends.
    pub async fn on_home_get(&self, path: &str) -> Value {
        let proof =
            crate::common::prove(self.api, &self.session, "GET", &self.page, path, "", false);
        let proof = crate::common::headers(&proof.await);
        let got = self
            .http
            .get(format!("http://{}{path}", self.page))
            .header("origin", format!("http://{}", self.page))
            .header("sec-fetch-site", "same-origin")
            .headers(proof)
            .send()
            .await
            .unwrap();
        let status = got.status();
        let body = got.bytes().await.unwrap();
        assert!(
            status.is_success(),
            "{}'s home page answered {path} {status}: {}",
            self.name,
            String::from_utf8_lossy(&body)
        );
        serde_json::from_slice(&body).unwrap()
    }

    /// A ranged film GET through this computer's lend, as its signed-in Jellyfin client asks.
    pub async fn on_lend_get(&self, url: &str, token: &str) -> (u16, Vec<u8>) {
        let url = reqwest::Url::parse(url).unwrap();
        let name = url.host_str().expect("a lend host");
        let host = format!("{name}:{}", url.port_or_known_default().unwrap());
        let lend = name.strip_suffix(".localhost").expect("a lend's host");
        let path = url
            .query()
            .map_or_else(|| url.path().to_string(), |q| format!("{}?{q}", url.path()));
        let key = crate::common::opened_at(self.api, self.token().trim(), Some(lend)).await;
        let proof = crate::common::prove(self.api, &key, "GET", &host, &path, "", false);
        let proof = crate::common::headers(&proof.await);
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve(name, self.api)
            .build()
            .unwrap();
        let got = http.get(url)
            .header("origin", format!("http://{host}"))
            .header("sec-fetch-site", "same-origin")
            .header("range", "bytes=0-65535")
            .header("x-emby-authorization", format!("MediaBrowser Client=\"svrngs usage\", Device=\"Alex computer\", DeviceId=\"svrngs-usage\", Version=\"1\", Token=\"{token}\""))
            .headers(proof).send().await.unwrap();
        let status = got.status().as_u16();
        (status, got.bytes().await.unwrap().to_vec())
    }

    /// A GET of `url` through its lend, counted as it streams, never kept: status, refusal mark, the service's body bytes.
    pub async fn on_lend_stream(&self, url: &str, most: u64) -> (u16, Option<String>, u64) {
        let url = reqwest::Url::parse(url).unwrap();
        let name = url.host_str().expect("a lend host").to_string();
        let host = format!("{name}:{}", url.port_or_known_default().unwrap());
        let lend = name.strip_suffix(".localhost").expect("a lend's host");
        let key = crate::common::opened_at(self.api, self.token().trim(), Some(lend)).await;
        let proof = crate::common::prove(self.api, &key, "GET", &host, url.path(), "", false);
        let proof = crate::common::headers(&proof.await);
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve(&name, self.api)
            .build()
            .unwrap();
        let got = http
            .get(url)
            .header("origin", format!("http://{host}"))
            .header("sec-fetch-site", "same-origin");
        let mut got = got.headers(proof).send().await.unwrap();
        let status = got.status().as_u16();
        let refused = got
            .headers()
            .get("x-svrngs-refused")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let mut read = 0u64;
        if !(200..300).contains(&status) {
            return (status, refused, read);
        }
        while let Ok(Some(chunk)) = got.chunk().await {
            read += chunk.len() as u64;
            if read >= most {
                break;
            }
        }
        (status, refused, read)
    }

    /// `POST <path>` of `body` at the lend at `origin`, as its own page sends it: Host, Origin and session (origin.rs
    /// `fetch`). Only the xenia worlds use it.
    #[allow(dead_code)]
    pub async fn on_lend(&self, origin: &str, path: &str, body: &Value) -> Value {
        let (status, got) = self.on_lend_response(origin, path, body).await;
        assert!(
            (200..300).contains(&status),
            "{}'s lend at {origin} answered {path} {status}: {got}",
            self.name,
        );
        got
    }

    /// The answer including a temporary `away`, for a friend's redial after its lender restarts.
    pub async fn on_lend_response(&self, origin: &str, path: &str, body: &Value) -> (u16, Value) {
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
        let status = got.status().as_u16();
        let got = got.bytes().await.unwrap();
        (status, serde_json::from_slice(&got).unwrap_or(Value::Null))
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

impl Drop for Person {
    fn drop(&mut self) {
        if std::thread::panicking() {
            said_on_failure(&self.name, &self.log());
        }
        unkept(&self.labels, true);
    }
}

/// A person's svrngs's last [`SAID`] warnings and errors, and where its log is, printed as its scene fails: a failure
/// says what each computer saw.
fn said_on_failure(name: &str, log: &Path) {
    const SAID: usize = 20;
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let warned: Vec<&str> = (text.lines())
        .filter(|l| l.contains(" WARN ") || l.contains(" ERROR "))
        .collect();
    let last = &warned[warned.len().saturating_sub(SAID)..];
    eprintln!(
        "{name}'s svrngs warned {} times; the last {} (all of it in {}):\n{}",
        warned.len(),
        last.len(),
        log.display(),
        last.join("\n")
    );
}

/// What a Mac's svrngs kept under `labels` (empty: nothing) removed: agents booted out, containers and, with `volumes`,
/// volumes. A power cut keeps them.
fn unkept(labels: &str, volumes: bool) {
    if labels.is_empty() {
        return;
    }
    let said = |mut program: std::process::Command, args: &[&str]| {
        let out = program.args(args).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let uid = said(std::process::Command::new("id"), &["-u"]);
    let agents = said(std::process::Command::new("launchctl"), &["list"]);
    let ours = agents.lines().filter_map(|l| l.split_whitespace().nth(2));
    for agent in ours.filter(|a| a.contains(labels)) {
        said(
            std::process::Command::new("launchctl"),
            &["bootout", &format!("gui/{}/{agent}", uid.trim())],
        );
    }
    let names = said(
        crate::podman::podman(),
        &["ps", "--all", "--format", "{{.Names}}"],
    );
    for name in names.lines().filter(|n| n.starts_with(labels)) {
        said(
            crate::podman::podman(),
            &["rm", "--force", "--time", "0", name],
        );
    }
    if volumes {
        let names = said(
            crate::podman::podman(),
            &["volume", "ls", "--format", "{{.Name}}"],
        );
        for name in names.lines().filter(|n| n.starts_with(labels)) {
            said(crate::podman::podman(), &["volume", "rm", "--force", name]);
        }
    }
}

/// The JSON line the browser half `script` printed, run in `engine`.
pub async fn sees(engine: Engine, script: &str, args: Value) -> Value {
    crate::drive::drive(engine, script, args, None).await
}

impl Browsers {
    /// Each address in `command` that `who`'s browser has not opened, opened first by its computer's svrngs
    /// (give-session); a poll gets a step there first.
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

/// `url`, on a computer a scene started, as its svrngs opens it: its host, and an address with a code for that host at
/// `url`'s path (give-session).
pub fn open_of(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = host.split_once(':')?;
    let name = name.strip_suffix(".localhost")?;
    let open = crate::drive::open_at(port.parse().ok()?, name, &format!("/{path}"))?;
    Some((host.to_string(), open))
}

/// Each page [`Scene::page`] serves, by port; an address of one handed to a person is told to their browser at the TLS
/// page host (page.mjs `PAGE_HOST`).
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

/// Each person's browser, kept the whole scene so what a phone keeps stays; run by
/// crates/svrngs/tests/scenes/drivers/events.mjs, a JSON command a line.
pub struct Browsers {
    run: Child,
    said: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    /// Each person's browser and each computer's host svrngs opened it at.
    opened: std::collections::BTreeSet<(String, String)>,
}

impl Browsers {
    /// people.mjs started, each of `people` given a browser: Chromium for a computer, WebKit as an iPhone for a phone,
    /// or all `engine` when played in WebKit.
    pub async fn open(engine: Engine, people: &[(&str, Engine)]) -> Browsers {
        Browsers::driven(
            "crates/svrngs/tests/scenes/drivers/events.mjs",
            engine,
            people,
        )
        .await
    }

    /// As [`Browsers::open`], with the driver at `driver`: House rules' (crates/svrngs/tests/scenes/drivers/house.mjs)
    /// presses `steps`, not one button.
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

/// A port nothing listens on now among those Lend apps offers (share.rs `OFFERED`, 1024 to 49151), past 20000.
pub fn offered_port() -> u16 {
    let from = 20_000 + (std::process::id() % 20_000) as u16;
    (from..=49_151)
        .find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .expect("a free port Lend apps offers")
}
