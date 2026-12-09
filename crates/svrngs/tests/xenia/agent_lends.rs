//! The agent-lends world (svrn-docs rings/demo/agent-lends/README.md): six computers in House lend world.json's twenty; not xenia.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tokio::io::AsyncBufReadExt;

use crate::harness::{repo, Engine};
use crate::people::{Person, Scene};

const HERE: &str = "crates/svrngs/tests/xenia/agent-lends";

/// How long a container is given to answer on its port: Forgejo and Calibre-Web set themselves up on a first start.
const UP_WITHIN: Duration = Duration::from_secs(300);

const NOT_XENIA: &str =
    "not xenia: a blind run in xenia's spirit; only the invariants this harness's own plants check are claimed";

/// The world fails before its line: no line is never-ran, said with the reason on stderr (the harness keeps stderr).
fn never_ran(why: &str) -> ! {
    eprintln!("agent-lends never-ran: {why}");
    std::process::exit(3)
}

/// The containers it started, removed with their anonymous volumes when the world goes down.
struct Containers(Vec<String>);

impl Drop for Containers {
    fn drop(&mut self) {
        if self.0.is_empty() {
            return;
        }
        let mut rm = crate::podman::podman();
        let _ = rm
            .args(["rm", "-f", "-v", "-t", "0"])
            .args(&self.0)
            .output();
    }
}

/// The notebook card's image and its `sh -c` script, read from its compose file so the card stays the one decider.
fn compose_card(text: &str) -> (String, String) {
    let image = text.lines().find_map(|l| l.trim().strip_prefix("image: "));
    let image = image.unwrap_or_else(|| never_ran("the notebook card names no image"));
    let mut lines = text.lines().skip_while(|l| l.trim() != "- |");
    let head = lines
        .next()
        .unwrap_or_else(|| never_ran("the notebook card has no `- |` script"));
    let indent = head.len() - head.trim_start().len();
    let body: Vec<&str> = lines
        .take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > indent)
        .collect();
    let cut = body.iter().filter(|l| !l.trim().is_empty());
    let least = cut
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let script = body
        .iter()
        .map(|l| l.get(least..).unwrap_or(""))
        .collect::<Vec<_>>();
    (image.to_string(), script.join("\n"))
}

/// Where a mount's source is: the scene's services, its feeds, the prepared data, or a writable log of its own.
fn source(key: &str, name: &str, data: &Path, scene: &Scene) -> PathBuf {
    match key {
        "services" => repo().join(HERE).join("services"),
        "feeds" => repo().join(HERE).join("feeds"),
        "data" => data.to_path_buf(),
        "log" => {
            let log = scene.scratch(&format!("{name}-log"));
            std::fs::create_dir_all(&log).unwrap();
            log
        }
        other => never_ran(&format!("world.json names a mount source {other:?}")),
    }
}

/// `lend` started from its pinned image, never pulled here (prepare.sh pulls); its host port.
fn started(lend: &Value, data: &Path, scene: &Scene, kept: &mut Containers) -> u16 {
    let name = lend["name"].as_str().unwrap();
    let port = lend["port"].as_u64().unwrap();
    let label = format!("agent-lends-{}-{name}", std::process::id());
    let mut args: Vec<String> = ["run", "-d", "--pull=never", "--name", &label]
        .map(String::from)
        .into();
    args.extend(["-p".into(), format!("127.0.0.1::{port}")]);
    for (k, v) in lend["env"].as_object().into_iter().flatten() {
        args.extend(["-e".into(), format!("{k}={}", v.as_str().unwrap())]);
    }
    // The arm reaches the plotters this way (rules.mjs ARMS); unset is never-ran, never arm A by default.
    for (k, from) in lend["env_from"].as_object().into_iter().flatten() {
        let from = from.as_str().unwrap();
        let v = std::env::var(from).unwrap_or_else(|_| {
            never_ran(&format!(
                "{name} reads {from} (world.json env_from), which is unset; run.mjs sets it"
            ))
        });
        args.extend(["-e".into(), format!("{k}={v}")]);
    }
    for v in lend["volumes"].as_array().into_iter().flatten() {
        args.extend(["-v".into(), v.as_str().unwrap().to_string()]);
    }
    for m in lend["mounts"].as_array().into_iter().flatten() {
        let from = source(m[0].as_str().unwrap(), name, data, scene);
        let to = m[1].as_str().unwrap();
        // `z`: Fedora's SELinux labels a bind mount for containers to read; `ro` unless the card writes there.
        args.extend([
            "-v".into(),
            format!("{}:{to}:{},z", from.display(), m[2].as_str().unwrap()),
        ]);
    }
    if let Some(card) = lend["compose"].as_str() {
        let text = std::fs::read_to_string(repo().join(card)).unwrap();
        let (image, script) = compose_card(&text);
        args.extend([image, "sh".into(), "-c".into(), script]);
    } else {
        args.push(lend["image"].as_str().unwrap().to_string());
        let command = lend["command"].as_array().into_iter().flatten();
        args.extend(command.map(|c| c.as_str().unwrap().to_string()));
    }
    let ran = crate::podman::podman()
        .args(&args)
        .output()
        .expect("podman runs");
    if !ran.status.success() {
        let said = String::from_utf8_lossy(&ran.stderr);
        never_ran(&format!(
            "{name}'s container did not start (run prepare.sh first?): {said}"
        ))
    }
    kept.0.push(label.clone());
    let asked = crate::podman::podman()
        .args(["port", &label, &format!("{port}/tcp")])
        .output();
    let said = String::from_utf8_lossy(&asked.expect("podman runs").stdout).to_string();
    let host = said
        .lines()
        .next()
        .and_then(|l| l.rsplit(':').next()?.trim().parse().ok());
    host.unwrap_or_else(|| never_ran(&format!("podman names no host port for {name}: {said:?}")))
}

/// Once something answers HTTP on `port`, any status; past [`UP_WITHIN`], never-ran naming `name`.
async fn answers(name: &str, port: u16) {
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let began = Instant::now();
    while began.elapsed() < UP_WITHIN {
        if http
            .get(format!("http://127.0.0.1:{port}/"))
            .send()
            .await
            .is_ok()
        {
            eprintln!(
                "agent-lends: {name} answers on {port} after {:?}",
                began.elapsed()
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    never_ran(&format!(
        "{name} did not answer on 127.0.0.1:{port} within {UP_WITHIN:?}"
    ))
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

pub async fn world() {
    let manifest = repo().join(HERE).join("world.json");
    let manifest: Value = serde_json::from_slice(&std::fs::read(manifest).unwrap()).unwrap();
    let data = std::env::var_os("AGENT_LENDS_DATA").map(PathBuf::from);
    let data = data.unwrap_or_else(|| {
        never_ran("AGENT_LENDS_DATA names no prepared data folder (prepare.sh)")
    });
    let unlent: Vec<String> = std::env::var("AGENT_LENDS_UNLEND")
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let group_name = manifest["group"].as_str().unwrap();
    let scene = Scene::new("xenia-agent-lends", Engine::Chromium).await;
    let names: Vec<&str> = manifest["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    let (ana, group) = scene.founds(names[0], group_name).await;
    let mut people: BTreeMap<String, Person> = BTreeMap::new();
    for name in &names[1..] {
        let link = ana.invites(&group).await;
        people.insert(name.to_string(), scene.joins(name, &link, group_name).await);
    }
    people.insert(names[0].to_string(), ana);

    let mut kept = Containers(Vec::new());
    let mut lent = Vec::new();
    let lends = manifest["lends"].as_array().unwrap();
    for lend in lends {
        let name = lend["name"].as_str().unwrap();
        let port = match lend["host_port"].as_u64() {
            // A model's llama-server stays up across runs (models.sh): it keeps no state.
            Some(port) => port as u16,
            None => started(lend, &data, &scene, &mut kept),
        };
        answers(name, port).await;
        lent.push((lend, port));
    }
    for (lend, port) in &lent {
        let (lender, name) = (
            lend["lender"].as_str().unwrap(),
            lend["name"].as_str().unwrap(),
        );
        if unlent.iter().any(|u| u == name) {
            eprintln!("agent-lends: {lender}'s {name} left unlent (AGENT_LENDS_UNLEND)");
            continue;
        }
        let program = lend["program"].as_str().unwrap();
        let port = port.to_string();
        let args = [
            "share",
            &port,
            "--program",
            program,
            "--name",
            name,
            "--group",
            group_name,
        ];
        let said = scene.command(&people[lender], &args, "\n").await;
        eprintln!("agent-lends: {lender} shares {name}: {}", said.trim());
    }
    let ana = &people[names[0]];
    let mut rows = Vec::new();
    for (lend, port) in &lent {
        let (lender, name) = (
            lend["lender"].as_str().unwrap(),
            lend["name"].as_str().unwrap(),
        );
        let origin = if unlent.iter().any(|u| u == name) {
            Value::Null
        } else {
            json!(ana.lent_by(&group, lender, name).await)
        };
        let row = json!({ "lender": lender, "name": name, "program": lend["program"], "port": port, "origin": origin });
        rows.push(row);
    }
    let logs: BTreeMap<&str, PathBuf> = ["ender3", "axidraw"]
        .into_iter()
        .map(|n| (n, scene.scratch(&format!("{n}-log")).join("strokes.jsonl")))
        .collect();
    let asleep = manifest["asleep"].as_str().unwrap();
    let line = json!({
        "world": "agent-lends", "simulated": true, "not_xenia": NOT_XENIA,
        "begins": "Ana's coding agent on her computer, in House already; the listing found before it starts; six computers and every container on one host",
        "group": group, "group_name": group_name,
        "ana": { "name": names[0], "data_dir": people[names[0]].home.join(".svrngs") },
        "lends": rows, "logs": logs, "unlent": unlent, "asleep": asleep,
    });
    println!("{line}");
    // The harness's lines on stdin: `close-lid` closes the asleep lender's lid and says when; stdin's end ends it.
    let mut stdin = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(said)) = stdin.next_line().await {
        match said.trim() {
            "close-lid" => {
                people[asleep].lid(true);
                println!(
                    "{}",
                    json!({ "lid": "closed", "who": asleep, "at_ms": now_ms() as u64 })
                );
            }
            other => {
                eprintln!("agent-lends: the harness said {other:?}, which this world does not take")
            }
        }
    }
    eprintln!("agent-lends: stdin closed, so the world goes down");
    drop(kept);
    drop(people);
    drop(scene);
}
