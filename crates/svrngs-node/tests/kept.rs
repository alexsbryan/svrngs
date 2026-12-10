//! A store keeps what it held across a stop (syp-4 d; the sy README §8): member processes stopped by SIGTERM and `kill
//! -9`, then asked for their files.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/computers.rs"]
mod computers;
#[path = "common/member.rs"]
mod member;
#[path = "common/on_wire.rs"]
mod on_wire;
#[path = "common/timing.rs"]
mod timing;

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;
use svrngs_node::iroh::Net as _;

use common::{loopback_sockets, noise};
use member::{signing, Addr};
use svrngs_node::iroh::{EndpointAddr, MemoryLookup, PublicKey, RelayConfig};
use svrngs_node::node::Node;

#[test]
#[ignore = "a process of its own: the member the test below starts"]
fn kept_member() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(member::node());
}

/// A member's process, killed when dropped, so a failing test leaves none
/// running.
struct Member(Child);

/// `member` stopped by `sig`: on Unix by `kill`; on Windows TERM is Ctrl-Break, which the node takes as SIGTERM, and
/// KILL is TerminateProcess.
fn stop(member: &mut Member, sig: &str) {
    #[cfg(windows)]
    if sig == "TERM" {
        use windows_sys::Win32::System::Console::{GenerateConsoleCtrlEvent, CTRL_BREAK_EVENT};
        // SAFETY: it takes no pointer; a refusal answers 0.
        let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, member.0.id()) };
        assert_ne!(sent, 0, "Ctrl-Break: {}", std::io::Error::last_os_error());
    } else {
        member.0.kill().unwrap();
    }
    #[cfg(not(windows))]
    {
        let pid = member.0.id().to_string();
        let kill = Command::new("kill")
            .args([&format!("-{sig}"), &pid])
            .status();
        assert!(kill.unwrap().success());
    }
}

impl Drop for Member {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// Cy: a node in this test's process over `dir`, on loopback, and its
/// address as the member processes are told it.
async fn cy_here(dir: &Path) -> (Node, Addr) {
    let relay = RelayConfig {
        relay_urls: Vec::new(),
        n0_services: false,
        loopback_only: true,
    };
    let cy = Node::start(
        dir.to_path_buf(),
        signing(2),
        &relay,
        member::seed_file,
        "127.0.0.1:0".parse().unwrap(),
    )
    .await
    .unwrap();
    let addr = Addr {
        me: 2,
        id: cy.endpoint().id().to_string(),
        sockets: loopback_sockets(cy.endpoint()),
        api: cy.api_addr(),
        token: cy.token(),
    };
    (cy, addr)
}

/// Member `me`'s process over `dir`, its log `dir/log`: its address once
/// up.
async fn spawn(dir: &Path, me: usize) -> (Member, Addr) {
    let addr = dir.join("addr.json");
    std::fs::remove_file(&addr).ok();
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("log"))
        .unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    // A process group of its own, so Ctrl-Break reaches it alone (`stop`).
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let child = Member(
        command
            .args(["--exact", "kept_member", "--ignored", "--nocapture"])
            .env("PERF_DIR", dir)
            .env("PERF_ME", me.to_string())
            .env("PERF_MEMBERS", "3")
            .env("PERF_PATH", "loopback")
            .env("RUST_LOG", "folder=debug,warn")
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap(),
    );
    let what = format!("member {me} comes up over {}", dir.display());
    let text = timing::until(&what, || async { std::fs::read(&addr) }).await;
    (child, serde_json::from_slice(&text).unwrap())
}

/// How many times member's process over `dir` has been told of its peers.
fn told(dir: &Path) -> usize {
    let log = std::fs::read_to_string(dir.join("log")).unwrap_or_default();
    log.matches("PERF told of").count()
}

/// Every member told where each other listens: each process by its
/// `peers.json`, read before this returns, Cy by her lookup.
async fn tell(addrs: &[&Addr], dirs: &[&Path], cy: &Node) {
    let text = serde_json::to_vec(addrs).unwrap();
    for dir in dirs {
        let (at, before) = (dir.join("peers.json"), told(dir));
        std::fs::write(at.with_extension("tmp"), &text).unwrap();
        std::fs::rename(at.with_extension("tmp"), &at).unwrap();
        let what = format!("the member over {} reads its peers.json", dir.display());
        timing::until(&what, || async {
            let now = told(dir);
            (now != before).then_some(()).ok_or(now)
        })
        .await;
    }
    let book = MemoryLookup::new();
    for a in addrs.iter().filter(|a| a.me != 2) {
        let key: PublicKey = a.id.parse().unwrap();
        let mut ea = EndpointAddr::new(key);
        for s in &a.sockets {
            ea = ea.with_ip_addr(*s);
        }
        book.add_endpoint_info(ea);
        cy.transport().add_known_peer(key, a.sockets.clone());
    }
    cy.endpoint().address_lookup().unwrap().add(book);
}

/// `who` asked to sync `dir` in the group, inside the hang guard
/// (common/timing.rs), until it stands there.
async fn sync(who: &Addr, dir: &Path, group: &str) {
    let (at, body) = (
        format!("http://{}", who.api),
        serde_json::json!({ "dir": dir, "group": group }),
    );
    let what = format!("member {} syncs {}", who.me, dir.display());
    timing::until(&what, || async {
        let asked = svrngs_node::api::asked(&at, "/v1/folders", &who.token, Some(body.to_string()));
        match asked.await {
            Ok((status, _)) if (200..300).contains(&status) => Ok(()),
            Ok((status, said)) => Err(format!("{status}: {}", String::from_utf8_lossy(&said))),
            Err(e) => Err(format!("{e:?}")),
        }
    })
    .await
}

/// Until `path` holds `bytes`, inside the hang guard (timing.rs `until`).
async fn holds(what: &str, path: &Path, bytes: &[u8]) {
    timing::until(what, || async {
        match std::fs::read(path) {
            Ok(held) if held == bytes => Ok(()),
            Ok(held) => Err(format!(
                "{} holds {} other bytes",
                path.display(),
                held.len()
            )),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    })
    .await
}

/// Until the kept state over `dir` names `name`, inside the hang guard: the step that wrote it into the directory is
/// done.
async fn kept(what: &str, dir: &Path, name: &str) {
    timing::until(what, || async {
        let files = std::fs::read_dir(dir).unwrap().flatten();
        let mut states = files.filter(|e| e.file_name().to_string_lossy().starts_with("synced-"));
        let named =
            states.any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(name)));
        named
            .then_some(())
            .ok_or_else(|| format!("no state in {} names {name}", dir.display()))
    })
    .await
}

/// Cy asks `holder`'s provider for `hash` whole, into a store under `dir`:
/// the payload's bytes, or why none came.
async fn get(
    cy: &Node,
    holder: &Addr,
    hash: iroh_blobs::Hash,
    dir: PathBuf,
) -> Result<u64, String> {
    let store = iroh_blobs::store::fs::FsStore::load(dir).await.unwrap();
    let key: PublicKey = holder.id.parse().unwrap();
    let conn = cy.endpoint().connect(key, b"/iroh-bytes/4").await;
    let conn = conn.map_err(|e| format!("the dial: {e}"))?;
    let get = store
        .remote()
        .execute_get(conn, iroh_blobs::protocol::GetRequest::blob(hash));
    let got = tokio::time::timeout(timing::HANG_GUARD, get).await;
    let got = got.map_err(|_| "no answer inside the hang guard".to_string())?;
    got.map(|s| s.payload_bytes_read)
        .map_err(|e| format!("{e:?}"))
}

/// **A store keeps what it held across a stop**: SIGTERM and `kill -9`. Red with the step's writes left to the store's
/// batch (commit up to 500 ms later).
#[tokio::test]
async fn a_store_keeps_what_it_held_across_a_stop() {
    let root = tempfile::tempdir().unwrap();
    let dir = |name: &str| {
        let d = root.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let (ana_dir, ben_dir, cy_dir) = (dir("ana"), dir("ben"), dir("cy"));
    let (ana_disk, ben_disk) = (dir("disk/ana/Shared"), dir("disk/ben/Shared"));
    let (cy, cy_addr) = cy_here(&cy_dir).await;
    let group = member::seed().id();
    let (mut ana, mut ana_addr) = spawn(&ana_dir, 0).await;
    let (ben, ben_addr) = spawn(&ben_dir, 1).await;
    tell(
        &[&ana_addr, &ben_addr, &cy_addr],
        &[&ana_dir, &ben_dir],
        &cy,
    )
    .await;
    sync(&ana_addr, &ana_disk, &group).await;
    // Ana's act nudges her round, which carries Ben's admission to him.
    let taken = noise(50_000, b"taken");
    std::fs::write(ana_disk.join("taken.bin"), &taken).unwrap();
    sync(&ben_addr, &ben_disk, &group).await;
    holds(
        "Ana's file reaches Ben",
        &ben_disk.join("taken.bin"),
        &taken,
    )
    .await;
    let fetched = noise(60_000, b"fetched");
    std::fs::write(ben_disk.join("fetched.bin"), &fetched).unwrap();
    holds(
        "Ben's file reaches Ana",
        &ana_disk.join("fetched.bin"),
        &fetched,
    )
    .await;
    kept("Ana's step holds it", &ana_dir, "fetched.bin").await;

    let mut said = Vec::new();
    for sig in ["TERM", "KILL"] {
        stop(&mut ana, sig);
        ana.0.wait().unwrap();
        (ana, ana_addr) = spawn(&ana_dir, 0).await;
        tell(
            &[&ana_addr, &ben_addr, &cy_addr],
            &[&ana_dir, &ben_dir],
            &cy,
        )
        .await;
        for (name, bytes) in [("taken", &taken), ("fetched", &fetched)] {
            let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(bytes).as_bytes());
            let into = root.path().join(format!("asked-{sig}-{name}"));
            said.push((sig, name, get(&cy, &ana_addr, hash, into).await));
        }
    }
    drop((ana, ben));
    cy.endpoint().close().await;
    let whole = |name: &str| if name == "taken" { 50_000 } else { 60_000 };
    assert!(
        said.iter().all(|(_, name, got)| got == &Ok(whole(name))),
        "Ana's provider gives Cy each file whole after each stop: {said:?}\n{}",
        std::fs::read_to_string(ana_dir.join("log")).unwrap_or_default()
    );
}

/// **A member restarted is answered at once** (syp-6 b); iroh's stale path idles out at 15 s, now a TIMING WARNING, not
/// a failure (syp rerun README §6).
#[tokio::test]
async fn a_member_restarted_is_answered_at_once() {
    let root = tempfile::tempdir().unwrap();
    let dir = |name: &str| {
        let d = root.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let (ana_dir, ben_dir, cy_dir) = (dir("ana"), dir("ben"), dir("cy"));
    let (ana_disk, cy_disk) = (dir("disk/ana/Shared"), dir("disk/cy/Shared"));
    let (cy, cy_addr) = cy_here(&cy_dir).await;
    // Cy holds the group's seed, as each member process does.
    let (group, _) = member::hold_seed(&cy);
    let (ana, ana_addr) = spawn(&ana_dir, 0).await;
    let (ben, ben_addr) = spawn(&ben_dir, 1).await;
    let dirs = [ana_dir.as_path(), ben_dir.as_path()];
    tell(&[&ana_addr, &ben_addr, &cy_addr], &dirs, &cy).await;
    sync(&ana_addr, &ana_disk, &group).await;
    // Cy's round takes Ana's admission of her, so she stands.
    tokio::time::timeout(timing::HANG_GUARD, cy.round())
        .await
        .expect("Cy's round finishes inside the hang guard");
    sync(&cy_addr, &cy_disk, &group).await;
    let cys = noise(20_000, b"Cy's");
    std::fs::write(cy_disk.join("c.bin"), &cys).unwrap();
    holds(
        "Ana's process fetches Cy's file",
        &ana_disk.join("c.bin"),
        &cys,
    )
    .await;
    let bytes = noise(40_000, b"restarted");
    std::fs::write(ana_disk.join("r.bin"), &bytes).unwrap();
    kept("Ana's step takes it", &ana_dir, "r.bin").await;
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());
    let tries = std::sync::atomic::AtomicUsize::new(0);
    let before = timing::until("Cy holds a path to Ana's first process", || {
        let k = tries.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        get(
            &cy,
            &ana_addr,
            hash,
            root.path().join(format!("before-{k}")),
        )
    })
    .await;
    assert_eq!(before, 40_000, "Cy holds a path to Ana's first process");

    let mut ana = ana;
    stop(&mut ana, "TERM");
    // Its own exit waited on, as syp-5's driver waits (sy run.py:39):
    // dropped now, it is killed outright, mid-close.
    ana.0.wait().unwrap();
    drop(ana);
    let (ana, ana_addr) = spawn(&ana_dir, 0).await;
    tell(&[&ana_addr, &ben_addr, &cy_addr], &dirs, &cy).await;
    let t0 = std::time::Instant::now();
    // Answered is the claim, inside the hang guard; how soon a reading against ANSWER_WITHIN, past which a page takes
    // her as asleep (common/timing.rs).
    let within = svrngs_node::node::ANSWER_WITHIN;
    let asked = get(&cy, &ana_addr, hash, root.path().join("after"));
    let after = tokio::time::timeout(timing::HANG_GUARD, asked).await;
    let took = t0.elapsed();
    timing::timing("restarted-answered", took, Some(within));
    let key: PublicKey = ana_addr.id.parse().unwrap();
    let known: Vec<String> = cy
        .endpoint()
        .remote_info(key)
        .await
        .iter()
        .flat_map(|i| i.addrs())
        .map(|a| format!("{:?} {:?}", a.addr(), a.usage()))
        .collect();
    drop((ana, ben));
    cy.endpoint().close().await;
    assert_eq!(
        after,
        Ok(Ok(40_000)),
        "Ana's process, started again on {:?}, answers Cy (took {took:?}, its line {within:?}); \
         Cy's iroh holding for her {known:?}",
        ana_addr.sockets
    );
}

/// `who` asked, on the wire, to sync `dir` in the group, inside the hang
/// guard (common/timing.rs), until it stands there.
async fn synced(who: &Node, dir: &Path, group: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let body = serde_json::json!({ "dir": dir, "group": group }).to_string();
    let what = format!("{} syncs {}", who.net().id(), dir.display());
    timing::until(&what, || async {
        let asked = on_wire::http()
            .post(format!("http://{}/v1/folders", who.api_addr()))
            .asked_as_you()
            .header("content-type", "application/json")
            .body(body.clone())
            .send()
            .await;
        match asked {
            Ok(a) if a.status().is_success() => Ok(()),
            Ok(a) => Err(format!("{}", a.status())),
            Err(e) => Err(format!("{e}")),
        }
    })
    .await
}

/// **A restart resumes a synced directory unasked** (syp-4 e), and **a change made while stopped is found at the
/// start** (perf-2 f). Red (sy-1): unkept.
#[tokio::test]
async fn a_restart_resumes_a_synced_directory_unasked() {
    let root = tempfile::tempdir().unwrap();
    let dir = |name: &str| {
        let d = root.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let (ana_dir, ben_dir, cy_dir) = (dir("ana"), dir("ben"), dir("cy"));
    let (ana_disk, ben_disk) = (dir("disk/ana/Shared"), dir("disk/ben/Shared"));
    let ana = on_wire::start(1, &ana_dir).await;
    let ben = on_wire::start(2, &ben_dir).await;
    let cy = on_wire::start(3, &cy_dir).await;
    let group = computers::found("films", 9, &ana, &[(&ben, 2), (&cy, 3)]);
    for node in [&ben, &cy, &ana] {
        computers::round(node).await;
    }
    synced(&ana, &ana_disk, &group).await;
    let first = noise(30_000, b"before the stop");
    std::fs::write(ana_disk.join("first.bin"), &first).unwrap();
    synced(&ben, &ben_disk, &group).await;
    holds(
        "Ana's file reaches Ben",
        &ben_disk.join("first.bin"),
        &first,
    )
    .await;

    ana.net().close().await;
    drop(ana);
    let edited = noise(30_500, b"edited while stopped");
    std::fs::write(ana_disk.join("first.bin"), &edited).unwrap();
    let ana = tokio::time::timeout(timing::HANG_GUARD, on_wire::start(1, &ana_dir));
    let ana = ana
        .await
        .expect("Ana's computer starts again over her data dir, inside the hang guard");
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&edited).as_bytes());
    let (tries, swept_by) = (
        std::sync::atomic::AtomicUsize::new(0),
        "Ana's edit while stopped is found at her start's sweep and placed",
    );
    let swept = timing::until(swept_by, || async {
        let k = tries.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        on_wire::get(&cy, &ana, hash, &root.path().join(format!("cy-{k}"))).await
    })
    .await;
    assert_eq!(swept, 30_500, "{swept_by}");
    let after = noise(31_000, b"after the start");
    std::fs::write(ben_disk.join("after.bin"), &after).unwrap();
    kept("Ben's step sends it", &ben_dir, "after.bin").await;
    std::fs::write(ana_disk.join("mine.bin"), noise(32_000, b"mine")).unwrap();
    let unasked = "Ben's file reaches Ana's directory after her start, unasked";
    holds(unasked, &ana_disk.join("after.bin"), &after).await;
    for node in [&ana, &ben, &cy] {
        node.net().close().await;
    }
}

/// What the `folder` target traces on this test's thread, kept to be read:
/// a dropped node's tasks run on it, as every task of a `#[tokio::test]`.
#[derive(Clone, Default)]
struct Traced(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Traced {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// **A node dropped leaves nothing of its folders running** (node.rs `Stop`): the `folder` target says only its loop's
/// end. Red: `Host::stopping` uncancelled.
#[tokio::test]
async fn a_node_dropped_leaves_no_task_of_its_folders_running() {
    let root = tempfile::tempdir().unwrap();
    let (ana_dir, ana_disk) = (root.path().join("ana"), root.path().join("disk/Shared"));
    std::fs::create_dir_all(&ana_dir).unwrap();
    let ana = on_wire::start(1, &ana_dir).await;
    let group = computers::found("films", 9, &ana, &[]);
    synced(&ana, &ana_disk, &group).await;
    std::fs::write(ana_disk.join("first.bin"), noise(10_000, b"first")).unwrap();
    kept("Ana's step takes it", &ana_dir, "first.bin").await;
    let acts = || {
        let rail = svrngs_node::RingRail::new(&ana_dir, std::sync::Arc::new(computers::signing(1)));
        svrngs_core::tests_support::wire_ops(&rail.admission(&group).unwrap()).len()
    };
    let before = acts();

    ana.net().close().await;
    let traced = Traced::default();
    let writer = traced.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("folder=debug"))
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _on_this_thread = tracing::subscriber::set_default(subscriber);
    drop(ana);
    std::fs::write(ana_disk.join("first.bin"), noise(10_500, b"edited after")).unwrap();
    tokio::time::sleep(Duration::from_millis(3_500)).await;
    let said = String::from_utf8(traced.0.lock().unwrap().clone()).unwrap();
    assert_eq!(
        acts(),
        before,
        "no act written through the dropped node's rail"
    );
    // Its loop says once that it ends between steps (synced.rs `keep_in_step`); any other line is a step or a sweep.
    let ran: Vec<&str> = said
        .lines()
        .filter(|l| !l.contains("synced: the loop ends between steps"))
        .collect();
    assert!(
        ran.is_empty() && said.lines().count() <= 1,
        "nothing of the dropped node's folders runs, no step and no sweep's ask: {said}"
    );
}
