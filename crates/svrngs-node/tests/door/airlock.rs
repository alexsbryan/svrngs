// SPDX-License-Identifier: AGPL-3.0-or-later
//! Demo 3 at the door (HOUSE_ACCESS_RIGOR.md §3): only the exact declared command reaches apps/airlock-sim, whose log
//! records each effect.

use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use octavia::canon_core;
use svrngs_core::alpn::Alpn;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{origins, pass, World, NS};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Every app-defined name a run uses (APP_CONTRACT's overfitting check 1): its meaning, approvals and thresholds fixed.
struct Names {
    /// The lend, and the resource it declares.
    resource: &'static str,
    /// Another resource of the same lender's, outside every grant (overfitting check 2).
    outside: &'static str,
    /// The command with a key, and the one without.
    set: &'static str,
    list: &'static str,
    /// A verb it never declares.
    undeclared: &'static str,
    /// The key's name, its unit and another unit.
    key: &'static str,
    unit: &'static str,
    other_unit: &'static str,
    /// The read that stays open.
    read: &'static str,
    /// Whether apps/airlock-sim stands behind it: its own names, its interlock.
    sim: bool,
}

const FAMILIAR: Names = Names {
    resource: "printer",
    outside: "laser",
    set: "set_temperature",
    list: "list_files",
    undeclared: "eject",
    key: "celsius",
    unit: "celsius",
    other_unit: "fahrenheit",
    read: "/status",
    sim: true,
};
const UNFAMILIAR: Names = Names {
    resource: "quorl-7",
    outside: "ombu-2",
    set: "tamp_glow",
    list: "enum_reels",
    undeclared: "plosh",
    key: "vesk",
    unit: "dask",
    other_unit: "brin",
    read: "/gauge",
    sim: false,
};

impl Names {
    /// The command with a key, asked of `lend`.
    fn set_on(&self, lend: &str) -> String {
        format!("/lend/{lend}/ops/v1/{}", self.set)
    }

    /// Its body, the key at `n`.
    fn at(&self, n: i64) -> String {
        serde_json::json!({ self.key: n }).to_string()
    }

    fn read_path(&self) -> String {
        format!("/lend/{}{}", self.resource, self.read)
    }
}

/// The resource's own declaration, as its lender wrote it in the lend's Head.
fn declared(names: &Names, resource: &str, port: u16, groups: &[&str]) -> serde_json::Value {
    serde_json::json!({ "port": port, "kind": "airlock", "refused": [], "groups": groups,
        "governed": { "v": 1, "resource": resource, "reads": [names.read], "commands": [
            { "verb": names.set, "key": { "name": names.key, "unit": names.unit, "min": 0, "max": 260, "step": 5, "may_lower": false } },
            { "verb": names.list } ] } })
}

/// Another app's stand-in: each command logged as airlock-sim logs one that ran. No interlock: that is the app's.
async fn recorder(dir: &std::path::Path, read: &'static str) -> (u16, std::path::PathBuf) {
    holding(dir, read, Answers::Now).await
}

/// When a stand-in answers a command it has logged.
#[derive(Clone)]
enum Answers {
    Now,
    /// Once notified.
    Later(std::sync::Arc<tokio::sync::Notify>),
    /// Never: it closes the connection unanswered.
    Never,
}

/// [`recorder`], each command's answer given after its receipt is logged as `answers` says.
async fn holding(
    dir: &std::path::Path,
    read: &'static str,
    answers: Answers,
) -> (u16, std::path::PathBuf) {
    let log = dir.join(format!("effects-{}.jsonl", rand_suffix()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let kept = log.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let (kept, answers) = (kept.clone(), answers.clone());
            tokio::spawn(async move {
                let mut got = Vec::new();
                let (head, body) = loop {
                    let mut chunk = [0u8; 4096];
                    let n = sock.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    got.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&got).into_owned();
                    let Some(split) = text.find("\r\n\r\n") else {
                        continue;
                    };
                    let length = super::header_values(&text[..split], "content-length")
                        .first()
                        .and_then(|l| l.parse().ok())
                        .unwrap_or(0);
                    if got.len() >= split + 4 + length {
                        break (text[..split].to_string(), text[split + 4..].to_string());
                    }
                };
                let mut words = head.split_whitespace();
                let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
                let (status, said) = match (method, path.strip_prefix("/ops/v1/")) {
                    ("POST", Some(verb)) => {
                        let asked: serde_json::Value =
                            serde_json::from_str(&body).unwrap_or_default();
                        let line = serde_json::json!({ "ran": verb, "asked": asked });
                        let mut file = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(&kept)
                            .unwrap();
                        std::io::Write::write_all(&mut file, format!("{line}\n").as_bytes())
                            .unwrap();
                        match &answers {
                            Answers::Now => {}
                            Answers::Later(hold) => hold.notified().await,
                            Answers::Never => return,
                        }
                        ("200 OK", serde_json::json!({ "ran": verb }))
                    }
                    ("GET", None) if path == read => {
                        ("200 OK", serde_json::json!({ "read": read }))
                    }
                    _ => (
                        "404 Not Found",
                        serde_json::json!({ "error": "no such command" }),
                    ),
                };
                let said = said.to_string();
                let answer = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
                    said.len()
                );
                let _ = sock.write_all(answer.as_bytes()).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    (port, log)
}

/// A distinct log name for each stand-in in one directory.
fn rand_suffix() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The app behind `names`: the simulator (its sensor) or the stand-in; its port and log, and what keeps it running.
async fn app(
    dir: &std::path::Path,
    names: &Names,
) -> (
    Option<tokio::process::Child>,
    u16,
    Option<std::path::PathBuf>,
    std::path::PathBuf,
) {
    if names.sim {
        let (child, port, sensor, log) = printer(dir).await;
        return (Some(child), port, Some(sensor), log);
    }
    let (port, log) = recorder(dir, names.read).await;
    (None, port, None, log)
}

/// The simulator, built and started on a port of its own: its sensor file and its log.
async fn printer(
    dir: &std::path::Path,
) -> (
    tokio::process::Child,
    u16,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    printer_with(dir, &[]).await
}

/// [`printer`], started with `more` arguments too.
async fn printer_with(
    dir: &std::path::Path,
    more: &[&std::ffi::OsStr],
) -> (
    tokio::process::Child,
    u16,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = std::process::Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "airlock-sim"])
        .current_dir(&root)
        .status();
    assert!(built.is_ok_and(|s| s.success()), "airlock-sim builds");
    let (sensor, log) = (dir.join("sensor"), dir.join("effects.jsonl"));
    std::fs::write(&sensor, format!("200 {}", now())).unwrap();
    // Port 0: the simulator binds one of its own and names it in its ready line, so no other test can take it first.
    let mut child = tokio::process::Command::new(root.join("target/debug/airlock-sim"))
        .args(["--listen", "0"])
        .arg("--sensor")
        .arg(&sensor)
        .arg("--log")
        .arg(&log)
        .args(more)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let port = ready(&mut child).await;
    (child, port, sensor, log)
}

/// The port the simulator `child` says it listens on, once it says so; it exiting or staying silent fails the test.
async fn ready(child: &mut tokio::process::Child) -> u16 {
    use tokio::io::AsyncBufReadExt;
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut seen = Vec::new();
    let wait = async {
        while let Ok(Some(line)) = lines.next_line().await {
            let port = line.strip_prefix("airlock-sim: on ");
            if let Some(port) = port.and_then(|a| a.rsplit(':').next()?.parse().ok()) {
                return Some(port);
            }
            seen.push(line);
        }
        None
    };
    // Generous for a loaded machine: the simulator binds and says so before anything else.
    let said = tokio::time::timeout(Duration::from_secs(60), wait).await;
    if let Ok(Some(port)) = said {
        return port;
    }
    let _ = child.start_kill();
    let status = child.wait().await;
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err).await;
    }
    let why = match said {
        Err(_) => "said nothing of being ready in 60 s",
        Ok(_) => "exited before saying it was ready",
    };
    panic!("airlock-sim {why}: {status:?}; its output {seen:?}; its errors {err:?}");
}

/// Each line the simulator logged: a command that ran, or one it dropped.
fn effects(log: &std::path::Path) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// One request on an open connection `sock` to the door, its answer read whole by its length: status and body.
async fn on(
    sock: &mut tokio::net::TcpStream,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> (u16, String) {
    let ask = format!(
        "{method} {path} HTTP/1.1\r\nHost: local\r\n{headers}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut got = Vec::new();
    loop {
        let mut chunk = [0u8; 4096];
        let n = tokio::time::timeout(Duration::from_secs(10), sock.read(&mut chunk))
            .await
            .unwrap()
            .unwrap();
        assert!(
            n > 0,
            "the door closed the connection: {}",
            String::from_utf8_lossy(&got)
        );
        got.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&got).into_owned();
        if let Some(split) = text.find("\r\n\r\n") {
            let length = super::header_values(&text[..split], "content-length")
                .first()
                .and_then(|l| l.parse().ok())
                .unwrap_or(0);
            if got.len() >= split + 4 + length {
                let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
                return (status, text[split + 4..].to_string());
            }
        }
    }
}

const JSON: &str = "Content-Type: application/json\r\n";

/// Owner's approval alone: permitted, one effect; withdrawn, none, on an open connection too; hot or stale, dropped,
/// never replayed.
#[tokio::test(flavor = "multi_thread")]
async fn the_printer_takes_one_exact_command_while_permitted_and_drops_it_when_hot() {
    owner_alone(FAMILIAR).await;
}

/// APP_CONTRACT's overfitting checks 1 and 2: every app-defined name unfamiliar, the same decisions;
/// a resource outside the grant hears nothing.
#[tokio::test(flavor = "multi_thread")]
async fn under_unfamiliar_names_the_owner_alone_decides_the_same() {
    owner_alone(UNFAMILIAR).await;
}

async fn owner_alone(names: Names) {
    let world = World::new(|_| {}).await;
    let dir = tempfile::tempdir().unwrap();
    let (_app, port, sensor, log) = app(dir.path(), &names).await;
    let lend = names.resource;
    world.lend(lend, declared(&names, lend, port, &[NS]));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let ran = |log: &std::path::Path| effects(log).iter().filter(|e| e["ran"].is_string()).count();
    let set = names.set_on(lend);
    let (ok, hot, twice) = (
        names.at(240),
        names.at(300),
        format!(r#"{{"{0}":240,"{0}":260}}"#, names.key),
    );

    // Permitted and under the cutoff: one command, one effect.
    let (status, said) = on(&mut sock, "POST", &set, JSON, &ok).await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(ran(&log), 1, "one effect at the printer");
    // The same request in any other form reaches nothing.
    let undeclared = format!("/lend/{lend}/ops/v1/{}", names.undeclared);
    for (path, headers, body) in [
        (format!("{set}?{}=300", names.key), JSON, ok.as_str()),
        (set.clone(), JSON, hot.as_str()),
        (set.clone(), JSON, twice.as_str()),
        (undeclared, JSON, "{}"),
        (set.clone(), "Content-Type: text/plain\r\n", ok.as_str()),
    ] {
        let (status, said) = on(&mut sock, "POST", &path, headers, body).await;
        assert!(
            (400..500).contains(&status),
            "{path} {body}: {status} {said}"
        );
    }
    assert_eq!(effects(&log).len(), 1, "nothing else reached the printer");
    let (status, said) = on(&mut sock, "GET", &names.read_path(), "", "").await;
    assert_eq!(status, 200, "{said}");
    if names.sim {
        let read: serde_json::Value = serde_json::from_str(&said).unwrap();
        assert_eq!(
            (
                read["measured_celsius"].as_f64(),
                read["target_celsius"].as_i64()
            ),
            (Some(200.0), Some(240)),
            "measured, apart from what was asked"
        );
    }

    // The same permitted command, its target alone another resource of its lender's that no grant names: no handoff.
    let (other, other_log) = recorder(dir.path(), names.read).await;
    world.lend(names.outside, declared(&names, names.outside, other, &[]));
    let (status, said) = on(&mut sock, "POST", &names.set_on(names.outside), JSON, &ok).await;
    assert!(
        (400..500).contains(&status),
        "outside the grant: {status} {said}"
    );
    assert_eq!(
        effects(&other_log).len(),
        0,
        "outside the grant: nothing handed off"
    );

    // Its owner withdraws: the next command on this open connection is refused before the printer.
    world.lend(lend, declared(&names, lend, port, &[]));
    let (status, _) = on(&mut sock, "POST", &set, JSON, &ok).await;
    assert!((400..500).contains(&status), "withdrawn: {status}");
    assert_eq!(effects(&log).len(), 1, "withdrawn: nothing sent");
    world.lend(lend, declared(&names, lend, port, &[NS]));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    assert_eq!(
        on(&mut sock, "POST", &set, JSON, &ok).await.0,
        200,
        "restored"
    );

    // The interlock is the simulator's own, apart from the door: it holds only where the simulator stands.
    let Some(sensor) = sensor else {
        return;
    };
    let cool = names.at(100);
    // At 260 °C measured, or no fresh reading, the printer drops it itself, permitted or not; cooling replays nothing.
    std::fs::write(&sensor, format!("260 {}", now())).unwrap();
    assert_eq!(
        on(&mut sock, "POST", &set, JSON, &cool).await.0,
        409,
        "dropped at 260 though 100 was asked"
    );
    std::fs::write(&sensor, format!("150 {}", now() - 60)).unwrap();
    assert_eq!(
        on(&mut sock, "POST", &set, JSON, &cool).await.0,
        409,
        "dropped without a fresh reading"
    );
    std::fs::write(&sensor, format!("150 {}", now())).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(ran(&log), 2, "cooling replayed nothing");
    assert_eq!(
        on(&mut sock, "POST", &set, JSON, &cool).await.0,
        200,
        "a fresh request runs"
    );
    assert_eq!(ran(&log), 3);
    assert_eq!(
        on(&mut sock, "GET", &names.read_path(), "", "").await.0,
        200,
        "status reads go on"
    );
    let _ = origins::byte_at(0);
}

/// The makerspace: a group of its own on Ada's computer, House rules' acts written as each member's own device does.
const MAKER: &str = "maker";

/// A group's record as House rules writes it: each act its writer's device's, minted as canon mints it, so a test names
/// the page's ids.
struct Record {
    group: &'static str,
    last: std::collections::BTreeMap<u8, svrngs_core::Op<svrngs_core::SignedOp>>,
    at: i64,
}

impl Record {
    fn new() -> Self {
        Record::of(MAKER)
    }

    fn of(group: &'static str) -> Self {
        let at = now() as i64 - 1_000;
        Record {
            group,
            last: Default::default(),
            at,
        }
    }

    /// `kind`, written by `person` with key `seed`; canon's id for it.
    fn write(
        &mut self,
        world: &World,
        (seed, person): (u8, &str),
        kind: canon_core::ActKind,
    ) -> canon_core::ActId {
        let (key, ts) = (super::signing(seed), self.at);
        self.at += 1;
        let id = canon_core::Act::new(kind.clone(), ts, format!("human:{person}")).id;
        let entry = serde_json::json!({ "kind": "act", "app": "canon", "act": kind });
        let act = svrngs_node::RailAct::from_json(serde_json::json!({ "op": "record",
            "payload": { "kind": "House-rules/act", "app": "canon", "act": entry["act"] } }))
        .unwrap();
        let op = match self.last.get(&seed) {
            None => svrngs_core::tests_support::signed_in(self.group, &key, ts, 0, act),
            Some(prev) => svrngs_core::tests_support::after_in(self.group, &key, prev, ts, act),
        };
        assert_eq!(
            world
                .a
                .rail()
                .ingest_all(self.group, &[op.clone()])
                .unwrap(),
            1,
            "{person}'s act held"
        );
        self.last.insert(seed, op);
        id
    }

    /// [`Record::write`], in the same second as the act written before it.
    fn beside(
        &mut self,
        world: &World,
        who: (u8, &str),
        kind: canon_core::ActKind,
    ) -> canon_core::ActId {
        self.at -= 1;
        self.write(world, who, kind)
    }
}

const CY: (u8, &str) = (3, "cy");
const DEE: (u8, &str) = (4, "dee");
const ADA: (u8, &str) = (1, "ada");

/// The makerspace's room for command approvals, under House rules' own `house`.
fn house() -> canon_core::Scope {
    canon_core::Scope::new("house.commands").unwrap()
}

/// The exact approval: `people` may send on Ada's `resource` the keyed command of `names`, or else its keyless one.
fn approval(names: &Names, resource: &str, keyed: bool, people: &[u8]) -> canon_core::ActKind {
    let people: Vec<_> = people
        .iter()
        .map(|k| svrngs_node::actor_of(&super::signing(*k)))
        .collect();
    let (verb, key) = match keyed {
        true => (
            names.set,
            Some(
                serde_json::json!({ "name": names.key, "unit": names.unit, "min": 0, "max": 260 }),
            ),
        ),
        false => (names.list, None),
    };
    let text = serde_json::json!({ "svrngs.command": { "v": 1, "lender": svrngs_node::actor_of(&super::signing(1)),
        "resource": resource, "verb": verb, "key": key, "people": people } });
    canon_core::ActKind::Assert {
        text: text.to_string(),
        from: None,
        source: None,
    }
}

fn placed(id: &canon_core::ActId) -> canon_core::ActKind {
    canon_core::ActKind::Scoped {
        commitment: id.clone(),
        scope: house(),
    }
}

fn yes(id: &canon_core::ActId) -> canon_core::ActKind {
    canon_core::ActKind::Position {
        about: id.to_string(),
        citing: None,
        pull: canon_core::Pull::Toward,
        because: String::new(),
    }
}

/// The makerspace agrees as well as its owner (HOUSE_ACCESS_RIGOR §3): nothing is sent until its room adopts the
/// exact approval, nor once withdrawn.
#[tokio::test(flavor = "multi_thread")]
async fn the_printer_takes_a_command_only_while_the_makerspace_has_adopted_its_approval() {
    makerspace(false, FAMILIAR).await;
}

/// The same, Dee's lone undoing of the room's rule written after her yes, not before the proposal (house-review's
/// second ordering): still one yes short.
#[tokio::test(flavor = "multi_thread")]
async fn a_lone_undoing_after_the_first_yes_still_leaves_the_approval_one_yes_short() {
    makerspace(true, FAMILIAR).await;
}

/// Overfitting checks 1 and 2 with the makerspace: unfamiliar names, the same decisions; its approval reaches no
/// other resource.
#[tokio::test(flavor = "multi_thread")]
async fn under_unfamiliar_names_the_makerspace_decides_the_same() {
    makerspace(false, UNFAMILIAR).await;
}

async fn makerspace(late: bool, names: Names) {
    let world = World::new(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::signing(1)));
        let people = [("ada", 1), ("cy", 3), ("dee", 4)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![svrngs_node::actor_of(&super::signing(k))],
            )
        });
        rail.set_seed(
            MAKER,
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (_app, port, _sensor, log) = app(dir.path(), &names).await;
    let res = names.resource;
    let governed = |resource: &str, port: u16, groups: &[&str], requires: serde_json::Value| {
        let mut lend = declared(&names, resource, port, groups);
        lend["governed"]["requires"] = requires;
        lend
    };
    world.lend(res, governed(res, port, &[NS], serde_json::json!([MAKER])));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let ran = |log: &std::path::Path| effects(log).iter().filter(|e| e["ran"].is_string()).count();
    let (set, ok, read) = (names.set_on(res), names.at(240), names.read_path());
    // Each command runs (`want` one more) or the door refuses it as closed, nothing at the app, drops counted;
    // reads go on.
    let sends = async |sock: &mut tokio::net::TcpStream, why: &str, want: usize| {
        let (before, had) = (effects(&log).len(), ran(&log));
        let (status, said) = on(sock, "POST", &set, JSON, &ok).await;
        let (got, _) = on(sock, "GET", &read, "", "").await;
        assert_eq!(got, 200, "{why}: reads go on");
        assert_eq!(ran(&log), want, "{why}: {status} {said}");
        match want > had {
            true => assert_eq!(status, 200, "{why}: {said}"),
            false => {
                assert_eq!(
                    (status, effects(&log).len()),
                    (403, before),
                    "{why}: the door refuses, nothing sent: {said}"
                );
                assert!(said.contains("closed"), "{why}: {said}");
            }
        }
    };

    // The house decides by most of it, and adopts everyone's agreement for its room by that rule.
    let mut rec = Record::new();
    let most = canon_core::ActKind::Ratification {
        text: "Most of you agree.".into(),
        rule: canon_core::Ratify::Majority,
        scope: None,
        governs: None,
        personal: None,
    };
    rec.write(&world, CY, most);
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    sends(&mut sock, "no decision", 0).await;
    // Dee alone undoes the room's rule: under the fold alone, the house's majority would decide the room again.
    let undo = canon_core::ActKind::Revert {
        targets: vec![room.clone()],
        rationale: "out".into(),
    };
    if !late {
        rec.write(&world, DEE, undo.clone());
    }

    // Placed in the house's own room and adopted there by most of it: not the commands' room.
    let outside = rec.write(&world, ADA, approval(&names, res, true, &[2]));
    let root = canon_core::Scope::new("house").unwrap();
    let scoped = canon_core::ActKind::Scoped {
        commitment: outside.clone(),
        scope: root,
    };
    rec.write(&world, ADA, scoped);
    rec.write(&world, DEE, yes(&outside));
    sends(&mut sock, "adopted outside the room", 0).await;

    // Proposed in the room; then one yes short of everyone, most of the house (the fold alone would say yes).
    let grant = rec.write(&world, ADA, approval(&names, res, true, &[2]));
    rec.write(&world, ADA, placed(&grant));
    sends(&mut sock, "proposed only", 0).await;
    rec.write(&world, DEE, yes(&grant));
    if late {
        rec.write(&world, DEE, undo);
    }
    sends(&mut sock, "one yes short, the room's rule undone by one", 0).await;

    // Dee alone adds a verb: never heard.
    let added = rec.write(&world, DEE, approval(&names, res, false, &[2]));
    rec.write(&world, DEE, placed(&added));
    let list = format!("/lend/{res}/ops/v1/{}", names.list);
    let (status, said) = on(&mut sock, "POST", &list, JSON, "{}").await;
    assert_eq!(status, 403, "a lone addition: {said}");
    assert_eq!(effects(&log).len(), 0, "a lone addition: nothing sent");

    // Everyone agrees: one command, one effect. Dee alone replacing it changes nothing.
    rec.write(&world, CY, yes(&grant));
    sends(&mut sock, "adopted", 1).await;
    // Overfitting check 2: the same command, only its target another resource lent the same way.
    // The approval names the first, so nothing is handed off.
    let (other, other_log) = recorder(dir.path(), names.read).await;
    world.lend(
        names.outside,
        governed(names.outside, other, &[NS], serde_json::json!([MAKER])),
    );
    let (status, said) = on(&mut sock, "POST", &names.set_on(names.outside), JSON, &ok).await;
    assert_eq!(status, 403, "outside the grant: {said}");
    assert!(said.contains("closed"), "outside the grant: {said}");
    assert_eq!(
        effects(&other_log).len(),
        0,
        "outside the grant: nothing handed off"
    );
    let instead = canon_core::ActKind::Supersede {
        text: "Only Cy.".into(),
        old: vec![grant.clone()],
        rationale: String::new(),
    };
    rec.write(&world, DEE, instead);
    sends(&mut sock, "a lone replacement", 2).await;

    // A removal proposed changes nothing; adopted, the next command on this connection is never sent.
    let out = canon_core::ActKind::Retract {
        target: grant.clone(),
        rationale: "withdrawn".into(),
    };
    let out = rec.write(&world, CY, out);
    sends(&mut sock, "a removal proposed", 3).await;
    rec.write(&world, DEE, yes(&out));
    rec.write(&world, ADA, yes(&out));
    sends(&mut sock, "withdrawn", 3).await;

    // Approved again by everyone: heard again.
    let again = rec.write(&world, ADA, approval(&names, res, true, &[2]));
    rec.write(&world, ADA, placed(&again));
    rec.write(&world, DEE, yes(&again));
    rec.write(&world, CY, yes(&again));
    sends(&mut sock, "approved again", 4).await;

    // Its owner withdraws, the house's approval standing: the same command on the same connection is never sent.
    world.lend(res, declared(&names, res, port, &[]));
    let (status, said) = on(&mut sock, "POST", &set, JSON, &ok).await;
    assert_eq!(
        (status, effects(&log).len()),
        (403, 4),
        "the owner's withdrawal: {said}"
    );
    // Restored, with a second house required that has decided nothing: its silence is a no, never a yes.
    world.lend(
        res,
        governed(res, port, &[NS], serde_json::json!([MAKER, "yard"])),
    );
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    sends(&mut sock, "a second house silent", 4).await;

    // The same verb re-declared in another unit: the vote for the first is not its.
    let mut lend = governed(res, port, &[NS], serde_json::json!([MAKER]));
    lend["governed"]["commands"][0]["key"]["unit"] = names.other_unit.into();
    world.lend(res, lend);
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    sends(&mut sock, "another unit", 4).await;
}

/// An approval placed in the commands room and another in one second is in no one room: nothing sent. In one, it runs.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_placed_in_two_rooms_at_once_is_never_sent() {
    let names = FAMILIAR;
    let world = World::new(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::signing(1)));
        let people = [("ada", 1), ("cy", 3), ("dee", 4)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![svrngs_node::actor_of(&super::signing(k))],
            )
        });
        rail.set_seed(
            MAKER,
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, _sensor, log) = printer(dir.path()).await;
    let res = names.resource;
    let mut lend = declared(&names, res, port, &[NS]);
    lend["governed"]["requires"] = serde_json::json!([MAKER]);
    world.lend(res, lend);
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let (set, ok) = (names.set_on(res), names.at(240));
    let mut rec = Record::new();
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    // Which of two same-second placings a reader would pick turns on the ids, so each of several other rooms is tried.
    for other in [
        "house", "house.a", "house.b", "house.c", "house.d", "house.e", "house.f", "house.g",
        "house.h",
    ] {
        let grant = rec.write(&world, ADA, approval(&names, res, true, &[2]));
        rec.write(&world, ADA, placed(&grant));
        let elsewhere = canon_core::ActKind::Scoped {
            commitment: grant.clone(),
            scope: canon_core::Scope::new(other).unwrap(),
        };
        rec.beside(&world, ADA, elsewhere);
        rec.write(&world, DEE, yes(&grant));
        rec.write(&world, CY, yes(&grant));
        let (status, said) = on(&mut sock, "POST", &set, JSON, &ok).await;
        assert_eq!(
            (status, effects(&log).len()),
            (403, 0),
            "placed in house.commands and {other} at once: {said}"
        );
        assert!(said.contains("closed"), "{other}: {said}");
    }

    // The same approval placed in the commands room alone, agreed by everyone: one command, one effect.
    let grant = rec.write(&world, ADA, approval(&names, res, true, &[2]));
    rec.write(&world, ADA, placed(&grant));
    rec.write(&world, DEE, yes(&grant));
    rec.write(&world, CY, yes(&grant));
    let (status, said) = on(&mut sock, "POST", &set, JSON, &ok).await;
    assert_eq!((status, effects(&log).len()), (200, 1), "one room: {said}");
}

/// A listed key's holder names no person, so a governed lend takes no command of theirs: closed, nothing at the printer.
#[tokio::test(flavor = "multi_thread")]
async fn a_listed_keys_holder_sends_a_governed_lend_no_command() {
    let names = FAMILIAR;
    let world = World::new(|_| {}).await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, _sensor, log) = printer(dir.path()).await;
    let mut lend = declared(&names, names.resource, port, &[NS]);
    let key = svrngs_node::actor_of(&super::signing(30));
    lend["keys"] =
        serde_json::json!([{ "key": key, "name": "Film Club", "longest": 120, "since": 1 }]);
    world.lend(names.resource, lend);
    let label = world.label(names.resource);
    let nora = world.as_key(20, Alpn::Lend).await;
    let held = pass(30, 20, &label, &[], now() as i64 + 60);
    let mut sock = tokio::net::TcpStream::connect(nora).await.unwrap();
    let path = format!("/lend/{label}/ops/v1/{}", names.set);
    let (status, said) = on(
        &mut sock,
        "POST",
        &path,
        &format!("{held}{JSON}"),
        &names.at(240),
    )
    .await;
    assert_eq!(status, 403, "{said}");
    assert!(said.contains("closed"), "{said}");
    assert_eq!(effects(&log).len(), 0, "nothing reached the printer");
}

/// house-review's stall: a command admitted, then held at its handoff while an approval is withdrawn, is never sent.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_held_at_its_handoff_is_never_sent_once_an_approval_is_withdrawn() {
    let names = Names {
        resource: "kiln",
        ..FAMILIAR
    };
    let world = World::new(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::signing(1)));
        let people = [("ada", 1), ("cy", 3), ("dee", 4)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![svrngs_node::actor_of(&super::signing(k))],
            )
        });
        rail.set_seed(
            MAKER,
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (_sim, port, _sensor, log) = printer(dir.path()).await;
    let res = names.resource;
    let governed = |groups: &[&str]| {
        let mut lend = declared(&names, res, port, groups);
        lend["governed"]["requires"] = serde_json::json!([MAKER]);
        lend
    };
    world.lend(res, governed(&[NS]));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let (set, ok) = (names.set_on(res), names.at(240));
    let mut rec = Record::new();
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    let adopt = |rec: &mut Record| {
        let grant = rec.write(&world, ADA, approval(&names, res, true, &[2]));
        rec.write(&world, ADA, placed(&grant));
        rec.write(&world, DEE, yes(&grant));
        rec.write(&world, CY, yes(&grant));
        grant
    };
    let grant = adopt(&mut rec);
    // One command admitted on `sock` and held at its handoff, `change` run while it waits; its answer once let go.
    let held = async |sock: &mut tokio::net::TcpStream, change: &mut dyn FnMut()| {
        let stall = svrngs_node::door::stall::Stall::at_handoff(world.dir.path(), res);
        let ask = on(sock, "POST", &set, JSON, &ok);
        let hold = async {
            tokio::time::timeout(Duration::from_secs(10), stall.reached())
                .await
                .expect("admitted, then held");
            change();
            stall.release();
        };
        tokio::join!(ask, hold).0
    };
    // Its answer is `want`, and the app has `effects` in all; a refusal is the door's, before dispatch.
    let sends = |(status, said): (u16, String), want: u16, ran: usize, why: &str| {
        assert_eq!((status, effects(&log).len()), (want, ran), "{why}: {said}");
        if status != 200 {
            assert!(
                said.contains("closed"),
                "{why}: refused before dispatch: {said}"
            );
        }
    };

    // Let go unchanged: sent, one effect. The same connection, reused, carries each held command after it.
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    sends(held(&mut sock, &mut || {}).await, 200, 1, "unchanged");

    // The house withdraws while it waits: never sent, refused as closed.
    let withdrawn = held(&mut sock, &mut || {
        let out = rec.write(
            &world,
            CY,
            canon_core::ActKind::Retract {
                target: grant.clone(),
                rationale: "out".into(),
            },
        );
        rec.write(&world, DEE, yes(&out));
        rec.write(&world, ADA, yes(&out));
    })
    .await;
    sends(
        withdrawn,
        403,
        1,
        "the house withdrew at the handoff, on a reused connection",
    );

    // Approved again: its declaration changed while it waits (its range narrowed), then its target (another port).
    adopt(&mut rec);
    sends(held(&mut sock, &mut || {}).await, 200, 2, "approved again");
    let narrowed = held(&mut sock, &mut || {
        let mut lend = governed(&[NS]);
        lend["governed"]["commands"][0]["key"]["max"] = 250.into();
        world.lend(res, lend);
    })
    .await;
    sends(narrowed, 403, 2, "the declaration changed at the handoff");
    world.lend(res, governed(&[NS]));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let (moved, moved_log) = recorder(dir.path(), names.read).await;
    let elsewhere = held(&mut sock, &mut || {
        let mut lend = governed(&[NS]);
        lend["port"] = moved.into();
        world.lend(res, lend);
    })
    .await;
    sends(elsewhere, 403, 2, "the target moved at the handoff");
    assert_eq!(
        effects(&moved_log).len(),
        0,
        "nothing at the new target either"
    );

    // Its owner withdraws while it waits: never sent.
    world.lend(res, governed(&[NS]));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let owner = held(&mut sock, &mut || world.lend(res, governed(&[]))).await;
    sends(owner, 403, 2, "its owner withdrew at the handoff");

    // Its owner adds a second house that has decided nothing while it waits: that silence is a no.
    world.lend(res, governed(&[NS]));
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let silent = held(&mut sock, &mut || {
        let mut lend = governed(&[NS]);
        lend["governed"]["requires"] = serde_json::json!([MAKER, "yard"]);
        world.lend(res, lend);
    })
    .await;
    sends(silent, 403, 2, "a silent house required at the handoff");
}

/// A command handed off whose service never answers: its outcome unknown, said so, never "not answering, try again".
#[tokio::test(flavor = "multi_thread")]
async fn a_command_handed_off_and_never_answered_is_said_to_be_of_unknown_outcome() {
    let names = Names {
        resource: "quorl-11",
        ..UNFAMILIAR
    };
    let world = World::new(|_| {}).await;
    let dir = tempfile::tempdir().unwrap();
    let (port, log) = holding(dir.path(), names.read, Answers::Never).await;
    let res = names.resource;
    world.lend(res, declared(&names, res, port, &[NS]));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let (status, said) = on(&mut sock, "POST", &names.set_on(res), JSON, &names.at(240)).await;
    assert_eq!(effects(&log).len(), 1, "received");
    assert_eq!(status, 502, "{said}");
    assert!(said.contains("may have run"), "outcome unknown: {said}");
}

/// A command already handed off when its owner withdraws: received, and the door says it was sent, never "not sent".
#[tokio::test(flavor = "multi_thread")]
async fn a_command_withdrawn_after_its_handoff_is_said_to_have_been_sent() {
    let names = Names {
        resource: "quorl-9",
        ..UNFAMILIAR
    };
    let world = World::new(|_| {}).await;
    let dir = tempfile::tempdir().unwrap();
    let hold = std::sync::Arc::new(tokio::sync::Notify::new());
    let (port, log) = holding(dir.path(), names.read, Answers::Later(hold.clone())).await;
    let res = names.resource;
    world.lend(res, declared(&names, res, port, &[NS]));
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let (set, ok) = (names.set_on(res), names.at(240));
    let ask = tokio::spawn(async move {
        let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
        on(&mut sock, "POST", &set, JSON, &ok).await
    });
    for _ in 0..200 {
        if !effects(&log).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(effects(&log).len(), 1, "handed off and received");
    world.lend(res, declared(&names, res, port, &[]));
    let (status, said) = ask.await.unwrap();
    hold.notify_one();
    assert_eq!(status, 403, "{said}");
    assert!(
        said.contains("before it was withdrawn"),
        "said to have been sent: {said}"
    );
}

/// A house's withdrawal timed past the door's clock (#188), held through the ring's ingest: the next command is refused.
/// Planted: the clock alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawal_timed_past_the_clock_refuses_the_next_command_once_held() {
    timed_past(false).await;
}

/// The same for an approval: timed past the door's clock and held, the next command is let in, never refused.
/// Planted: the clock alone.
#[tokio::test(flavor = "multi_thread")]
async fn an_approval_timed_past_the_clock_lets_the_next_command_in_once_held() {
    timed_past(true).await;
}

/// An approval, its withdrawal, the approval again, each asked of at once; from `first` on, each timed 200 s past the
/// clock.
async fn timed_past(first: bool) {
    let names = Names {
        resource: "oven",
        ..FAMILIAR
    };
    let world = World::new(|dir| {
        let rail = svrngs_runtime::RingRail::new(dir, std::sync::Arc::new(super::signing(1)));
        let people = [("ada", 1), ("cy", 3), ("dee", 4)].map(|(p, k)| {
            (
                svrngs_node::Person::parse(p).unwrap(),
                vec![svrngs_node::actor_of(&super::signing(k))],
            )
        });
        rail.set_seed(
            MAKER,
            &svrngs_node::Roster::new(people.into_iter().collect()),
        )
        .unwrap();
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (port, log) = recorder(dir.path(), names.read).await;
    let res = names.resource;
    let mut lend = declared(&names, res, port, &[NS]);
    lend["governed"]["requires"] = serde_json::json!([MAKER]);
    world.lend(res, lend);
    let bo: SocketAddr = world.as_key(2, Alpn::Member).await;
    let mut sock = tokio::net::TcpStream::connect(bo).await.unwrap();
    let (set, ok) = (names.set_on(res), names.at(240));
    // The next command's answer is `want`, and the app has `ran` effects in all.
    let sends = async |sock: &mut tokio::net::TcpStream, want: u16, ran: usize, why: &str| {
        let (status, said) = on(sock, "POST", &set, JSON, &ok).await;
        assert_eq!((status, effects(&log).len()), (want, ran), "{why}: {said}");
    };
    let mut rec = Record::new();
    let room = canon_core::ActKind::Ratification {
        text: "Everyone agrees.".into(),
        rule: canon_core::Ratify::Unanimous,
        scope: Some(house()),
        governs: Some(canon_core::Governs::All),
        personal: None,
    };
    let room = rec.write(&world, CY, room);
    rec.write(&world, DEE, yes(&room));
    rec.write(&world, ADA, yes(&room));
    let adopt = |rec: &mut Record| {
        let grant = rec.write(&world, ADA, approval(&names, res, true, &[2]));
        rec.write(&world, ADA, placed(&grant));
        rec.write(&world, DEE, yes(&grant));
        rec.write(&world, CY, yes(&grant));
        grant
    };
    let ahead = |rec: &mut Record| rec.at = rec.at.max(now() as i64 + 200);
    if first {
        ahead(&mut rec);
    }
    let grant = adopt(&mut rec);
    sends(&mut sock, 200, 1, "approved and held: let in").await;
    ahead(&mut rec);
    let out = canon_core::ActKind::Retract {
        target: grant,
        rationale: "out".into(),
    };
    let out = rec.write(&world, CY, out);
    rec.write(&world, DEE, yes(&out));
    rec.write(&world, ADA, yes(&out));
    sends(
        &mut sock,
        403,
        1,
        "withdrawn and held: refused, nothing sent",
    )
    .await;
    adopt(&mut rec);
    sends(&mut sock, 200, 2, "approved again and held: let in").await;
}

mod steps;
