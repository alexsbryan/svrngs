//! `cargo dev`: this checkout's svrngs as a node over its own lasting data, ~/.svrngs-dev, built again and restarted
//! on each save.
#![allow(
    clippy::disallowed_methods,
    reason = "a dev tool is an edge: it times its waits and dials the node it runs"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::dev::{cargo, status};

/// The dev node's data folder under home: never under target/, which `cargo clean` and disk cleanups empty.
pub const DATA: &str = ".svrngs-dev";

/// The prefix of every launchd name the dev node registers (svrngs-node job.rs `label`), as a test's computers take.
pub const LABELS: &str = "dev-";

/// The route that stops a node as Ctrl-C does, asked by the build it runs (svrngs-node surface.rs `STOP_ROUTE`).
const STOP: &str = "/v1/stop";

/// How often the sources are looked at; an mtime poll needs no watcher installed on any system.
const LOOK: Duration = Duration::from_millis(500);

/// How long a stopping node is waited on, saying so every 5 s, before it is killed and that said.
const STOPS_WITHIN: Duration = Duration::from_secs(60);

/// The dev data folder for `home` (`$HOME`, or `%USERPROFILE%` on Windows), or why there is none.
pub fn data_dir(home: Option<OsString>) -> Result<PathBuf, String> {
    let home = home
        .filter(|h| !h.is_empty())
        .ok_or("no home folder is set ($HOME), so there is no ~/.svrngs-dev")?;
    Ok(PathBuf::from(home).join(DATA))
}

/// Whether a change at `path` (relative, `/`-separated) can change the svrngs binary: the workspace, its manifests,
/// and the files it includes.
pub fn watched(path: &str) -> bool {
    const UNDER: [&str; 5] = ["crates/", "apps/", "web/", "vendor/", "docs/brand/"];
    const FILES: [&str; 4] = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml"];
    UNDER.iter().any(|dir| path.starts_with(dir)) || FILES.contains(&path)
}

/// Each watched file's modification time and size, by path; `None` for one listed but gone.
pub type Seen = BTreeMap<String, Option<(SystemTime, u64)>>;

/// The paths whose entry differs between `was` and `now`, added and removed ones included, in order.
pub fn changed(was: &Seen, now: &Seen) -> Vec<String> {
    let mut paths: Vec<String> = now
        .iter()
        .filter(|(p, s)| was.get(*p) != Some(s))
        .map(|(p, _)| p.clone())
        .collect();
    paths.extend(was.keys().filter(|p| !now.contains_key(*p)).cloned());
    paths.sort();
    paths
}

/// `paths` as one line: the first three, then how many more.
pub fn said(paths: &[String]) -> String {
    let shown = paths.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    match paths.len() {
        n if n > 3 => format!("{shown} and {} more", n - 3),
        _ => shown,
    }
}

/// The address a node's `api` file names, as svrngs-node api.rs `write_address` writes it: `http://127.0.0.1:<port>`.
pub fn address(api: &str) -> Option<std::net::SocketAddr> {
    api.trim().strip_prefix("http://")?.parse().ok()
}

/// Whether the build at `built` is other than the one the node runs, copied when the build stood at `running`.
pub fn fresh(running: Option<SystemTime>, built: Option<SystemTime>) -> bool {
    built.is_some() && built != running
}

/// What `cargo dev` says, each line marked as its own and not the node's.
fn say(what: &str) {
    println!("dev: {what}");
}

/// The binary `cargo build -p svrngs` makes.
fn build_of(root: &Path) -> PathBuf {
    root.join("target/debug")
        .join(format!("svrngs{}", std::env::consts::EXE_SUFFIX))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Every watched file git knows, tracked or new and not ignored, as it stands now.
fn look(root: &Path) -> Result<Seen, String> {
    let mut git = Command::new("git");
    git.args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .current_dir(root);
    let out = git.output().map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let paths = out.stdout.split(|b| *b == 0).map(String::from_utf8_lossy);
    let stat = |p: &str| {
        std::fs::metadata(root.join(p))
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())))
    };
    Ok(paths
        .filter(|p| watched(p))
        .map(|p| (p.to_string(), stat(&p)))
        .collect())
}

/// A node this loop started, and the build it runs.
struct Node {
    child: Child,
    bin: PathBuf,
}

impl Node {
    /// The node over `dir`, run by `bin`, apart from the person's own: its data folder and launchd names are the dev's.
    fn start(bin: &Path, dir: &Path) -> Result<Node, String> {
        // No terminal on its input, so bare `svrngs` runs the node right here, as login runs it (cli.rs `answer`).
        let child = Command::new(bin)
            .env("SVRNGS_DIR", dir)
            .env("SVRNGS_TEST_LABELS", LABELS)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("{}: {e}", bin.display()))?;
        say(&format!("started the node (process {})", child.id()));
        Ok(Node {
            child,
            bin: bin.to_path_buf(),
        })
    }

    /// `svrngs <args>` of this node's own build, over its data folder.
    fn svrngs(&self, dir: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.bin);
        cmd.args(args)
            .env("SVRNGS_DIR", dir)
            .env("SVRNGS_TEST_LABELS", LABELS)
            .stdin(Stdio::null());
        cmd
    }

    /// Whether it still runs; once it has stopped, how, said.
    fn running(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(None) => true,
            Ok(Some(how)) => {
                say(&format!(
                    "the node stopped by itself ({how}); it starts again on the next change"
                ));
                false
            }
            Err(e) => {
                say(&format!(
                    "the node can't be read ({e}); it starts again on the next change"
                ));
                false
            }
        }
    }

    /// Whether it answers at the address it keeps in `dir`, waited on while it runs, saying so every 5 s.
    fn up(&mut self, dir: &Path) -> bool {
        let began = Instant::now();
        let mut told = 0;
        loop {
            if !self.running() {
                return false;
            }
            let api = std::fs::read_to_string(dir.join("api")).ok();
            let api = api.as_deref().and_then(address);
            let answers = api.is_some_and(|a| std::net::TcpStream::connect_timeout(&a, LOOK).is_ok());
            if answers && dir.join("token").exists() {
                return true;
            }
            let waited = began.elapsed().as_secs();
            if waited >= told + 5 {
                told = waited;
                say(&format!("the node is starting ({waited} s)"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Asked to stop as Ctrl-C stops it, then waited on; killed only past [`STOPS_WITHIN`], said.
    fn stop(mut self, dir: &Path) {
        say("asking the node to stop");
        let asked = self.svrngs(dir, &["ask", STOP, "{}"]).output();
        let asked = asked.map(|o| (o.status, String::from_utf8_lossy(&o.stderr).trim().to_string()));
        let began = Instant::now();
        let mut told = 0;
        loop {
            match self.child.try_wait() {
                Ok(Some(how)) => return say(&format!("the node stopped ({how})")),
                Ok(None) => {}
                Err(e) => return say(&format!("the node can't be read ({e}), so it is taken as stopped")),
            }
            let waited = began.elapsed();
            if waited >= STOPS_WITHIN {
                say(&format!(
                    "the node had not stopped after {} s (asked: {asked:?}), so it is killed",
                    waited.as_secs()
                ));
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            if waited.as_secs() >= told + 5 {
                told = waited.as_secs();
                say(&format!("waiting for the node to stop ({told} s)"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// The build copied to target/dev-node, which another build never swaps, as a new file: macOS kills a signed binary
/// rewritten in place.
fn install(root: &Path) -> Result<(PathBuf, Option<SystemTime>), String> {
    let (built, at) = (build_of(root), root.join("target/dev-node"));
    std::fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    let (fresh, bin) = (at.join(".svrngs.new"), at.join(built.file_name().unwrap_or_default()));
    std::fs::copy(&built, &fresh).map_err(|e| format!("{}: {e}", built.display()))?;
    std::fs::rename(&fresh, &bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    Ok((bin, modified(&built)))
}

/// `cargo build -p svrngs`, its progress and errors on this terminal; whether it built.
fn build(root: &Path) -> bool {
    say("building svrngs (cargo build -p svrngs)");
    let built = status(cargo().args(["build", "-p", "svrngs"]).current_dir(root)).is_ok();
    if !built {
        say("the build failed, its errors above; fix it and save, and it builds again");
    }
    built
}

/// A dev folder naming no port gets a free one, kept: at 7876 (api.rs `DEFAULT`) it would take your own svrngs's place.
fn chosen_apart(dir: &Path) -> Result<(), String> {
    let (chosen, api) = (dir.join("port"), dir.join("api"));
    if chosen.exists() || api.exists() {
        return Ok(());
    }
    let free = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr());
    let free = free.map_err(|e| format!("no free port for the dev node: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&chosen, format!("http://{free}\n")).map_err(|e| format!("{}: {e}", chosen.display()))?;
    say(&format!(
        "the dev node keeps port {}, apart from your own svrngs's",
        free.port()
    ));
    Ok(())
}

/// `cargo dev`: build, run and open the dev node, then on each change build again and restart it; Ctrl-C ends both.
pub fn dev(root: &Path) -> Result<bool, String> {
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let dir = data_dir(std::env::var_os(home))?;
    let kept = if dir.exists() { "kept from before" } else { "new" };
    say(&format!(
        "this checkout's svrngs runs over its own data folder, {} ({kept})",
        dir.display()
    ));
    chosen_apart(&dir)?;
    match cfg!(target_os = "macos") {
        true => say(&format!(
            "what it registers with launchd is named {LABELS}..., apart from your own svrngs"
        )),
        // Linux and Windows read no label: a program it keeps shares the name space your svrngs's would.
        false => say("a program you keep through it is named as your own svrngs would name it: use names of its own"),
    }
    if let Some(theirs) = std::env::var_os("SVRNGS_DIR") {
        say(&format!(
            "SVRNGS_DIR is set here ({}); the dev node runs over {} all the same",
            theirs.to_string_lossy(),
            dir.display()
        ));
    }
    let mut seen = look(root)?;
    let (mut node, mut runs, mut opened) = (None::<Node>, None, false);
    let mut built = build(root);
    loop {
        if built && fresh(runs, modified(&build_of(root))) {
            if let Some(old) = node.take() {
                old.stop(&dir);
            }
            let (bin, from) = install(root)?;
            runs = from;
            let mut started = Node::start(&bin, &dir)?;
            if started.up(&dir) {
                say("the node answers (its home page address is above)");
                if !opened {
                    let open = status(&mut started.svrngs(&dir, &["open"]));
                    if let Err(why) = &open {
                        say(&format!(
                            "the home page was not opened ({why}); `svrngs open` above names why"
                        ));
                    }
                    opened = open.is_ok();
                }
                node = Some(started);
            }
        } else if built {
            say("svrngs's binary is the same as the one running, so the node keeps running");
        } else if node.is_some() {
            say("the node from the last good build keeps running");
        }
        let count = seen.len();
        say(&format!(
            "watching {count} files for changes; Ctrl-C stops the node and cargo dev"
        ));
        let changes = loop {
            std::thread::sleep(LOOK);
            if node.as_mut().is_some_and(|n| !n.running()) {
                node = None;
            }
            let now = look(root)?;
            let changes = changed(&seen, &now);
            if !changes.is_empty() {
                break settle(root, &mut seen, now, changes)?;
            }
        };
        say(&format!("changed: {}", said(&changes)));
        built = build(root);
        if built && node.is_none() {
            runs = None;
        }
    }
}

/// `changes` and any more made within a moment of them, as an editor saves in steps: looked again until a look finds
/// none, up to 3 s.
fn settle(root: &Path, seen: &mut Seen, mut now: Seen, mut changes: Vec<String>) -> Result<Vec<String>, String> {
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(300));
        let again = look(root)?;
        let more = changed(&now, &again);
        if more.is_empty() {
            break;
        }
        changes.extend(more);
        now = again;
    }
    changes.sort();
    changes.dedup();
    *seen = now;
    Ok(changes)
}
