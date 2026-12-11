//! The last release's `svrngs relay` (iroh 1.4.2) and this build's (1.6.0) each carry both builds' computers, and a
//! stopped relay mutes neither.
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::Value;
use tokio::io::AsyncBufReadExt;
use tokio::process::{Child, Command};

use super::as_main;
use crate::journey::previous;
use crate::timing;

/// Which svrngs a computer or relay runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Build {
    /// The last release's test binary (scenes/last-release.sh, by gate.sh).
    Last,
    /// This test binary.
    This,
}

impl Build {
    fn exe(self) -> PathBuf {
        match self {
            Build::Last => previous(),
            Build::This => std::env::current_exe().unwrap(),
        }
    }
}

/// A `svrngs relay --open` of `build`, at an address it keeps across a restart.
struct Relay {
    build: Build,
    dir: PathBuf,
    child: Child,
    url: String,
}

impl Relay {
    async fn start(build: Build, dir: &Path) -> Relay {
        let (child, url) = as_main::relaying(&build.exe(), dir, "127.0.0.1:0").await;
        let dir = dir.to_path_buf();
        Relay {
            build,
            dir,
            child,
            url,
        }
    }

    /// Stopped dead, then started again at its own address, as a host's reboot does.
    async fn restart(&mut self) {
        self.child.kill().await.unwrap();
        let at = self.url.trim_start_matches("http://").trim_end_matches('/');
        let (child, url) = as_main::relaying(&self.build.exe(), &self.dir, at).await;
        assert_eq!(url, self.url, "the relay is back at its address");
        self.child = child;
    }
}

/// A person's computer running `build`'s svrngs in its own home, meeting every group at `relay`.
struct Computer {
    name: &'static str,
    home: PathBuf,
    svrngs: PathBuf,
    running: Option<Child>,
}

impl Computer {
    fn new(world: &Path, name: &'static str, build: Build, relay: &str) -> Computer {
        let home = world.join(name);
        let launcher = home.join("launcher");
        std::fs::create_dir_all(&launcher).unwrap();
        let svrngs = as_main::installed_from(&launcher, &build.exe(), relay);
        Computer {
            name,
            home,
            svrngs,
            running: None,
        }
    }

    /// `svrngs <args>` here, with nothing of this computer's environment but its `PATH`.
    fn svrngs(&self, args: &[&str]) -> Command {
        let mut c = Command::new(&self.svrngs);
        c.args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("HOME", &self.home)
            .env("USER", self.name)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("NO_COLOR", "1")
            .env(
                "RUST_LOG",
                "cli=debug,node=debug,transport=debug,svrngs_node::ring_sync=debug",
            )
            .stdin(Stdio::null())
            .kill_on_drop(true);
        c
    }

    fn log(&self) -> PathBuf {
        self.home.join("svrngs.log")
    }

    /// `svrngs <args>` left running, as a terminal runs it; the lines it printed until `until` says one is enough.
    async fn runs(&mut self, args: &[&str], until: impl Fn(&str) -> bool) -> Vec<String> {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log())
            .unwrap();
        let mut child = self.svrngs(args);
        let mut child = child.stdout(Stdio::piped()).stderr(log).spawn().unwrap();
        let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
        let mut said = Vec::new();
        let read = async {
            while let Some(line) = lines.next_line().await.unwrap() {
                let enough = until(&line);
                said.push(line);
                if enough {
                    return true;
                }
            }
            false
        };
        let read = tokio::time::timeout(timing::HANG_GUARD, read).await;
        assert!(
            read == Ok(true),
            "{}'s `svrngs {args:?}` said {said:?}; its log is {}",
            self.name,
            self.log().display()
        );
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        self.running = Some(child);
        said
    }

    /// `svrngs ask <route> [<body>]` beside the svrngs running here: its answer, or why not.
    async fn ask(&self, route: &str, body: Option<&str>) -> Result<Value, String> {
        let mut c = self.svrngs(&["ask", route]);
        c.args(body);
        let out = c.output().await.map_err(|e| e.to_string())?;
        let said = String::from_utf8_lossy(&out.stdout);
        // What libtest says before `main` runs (as_main.rs HEADER), then svrngs's own.
        let own = said.trim_start_matches("\nrunning 1 test\n");
        match out.status.success() {
            true => serde_json::from_str(own).map_err(|e| format!("{e}: {own}")),
            false => Err(format!("{own}{}", String::from_utf8_lossy(&out.stderr))),
        }
    }

    /// The id of `group`, once this computer stands in it.
    async fn stands_in(&self, group: &str) -> String {
        timing::until(&format!("{} stands in {group}", self.name), || async {
            let groups = self.ask("/v1/groups", None).await?;
            let held = groups["groups"].as_array().into_iter().flatten();
            let mut held = held.filter(|g| g["name"] == group && g["person"].is_string());
            let id = held.next().and_then(|g| g["id"].as_str());
            id.map(str::to_string).ok_or(groups.to_string())
        })
        .await
    }

    /// `mark` written to this computer's copy of `group`'s record, as a program on it writes.
    async fn writes(&self, group: &str, mark: &str) {
        let route = format!("/v1/rail/append?namespace={group}");
        let act = serde_json::json!({ "op": "record", "payload": { "relays": mark } });
        let wrote = self.ask(&route, Some(&act.to_string())).await;
        wrote.unwrap_or_else(|why| panic!("{}'s record takes {mark}: {why}", self.name));
    }

    /// Once this computer's copy of `group` holds `mark`.
    async fn holds(&self, group: &str, mark: &str) {
        let route = format!("/v1/rail/log?namespace={group}");
        let what = format!(
            "{}'s copy holds {mark} (log {})",
            self.name,
            self.log().display()
        );
        timing::until(&what, || async {
            let log = self.ask(&route, None).await?;
            let ops = log["ops"].to_string();
            ops.contains(&format!("\"{mark}\""))
                .then_some(())
                .ok_or(ops)
        })
        .await;
    }

    async fn stop(&mut self) {
        if let Some(mut child) = self.running.take() {
            child.kill().await.unwrap();
        }
    }
}

/// `writer`'s `mark` reaches `reader`.
async fn crosses(writer: &Computer, reader: &Computer, group: &str, mark: &str) {
    writer.writes(group, mark).await;
    reader.holds(group, mark).await;
}

/// Sam on `host` makes a group at `relay`'s relay, Bo on the other build joins; a write crosses each way, and again
/// after a restart.
async fn a_group_meets_at(relay: Build, host: Build) {
    let joiner = match host {
        Build::Last => Build::This,
        Build::This => Build::Last,
    };
    let world = tempfile::tempdir().unwrap();
    let mut at = Relay::start(relay, &world.path().join("relay")).await;
    let mut sam = Computer::new(world.path(), "sam", host, &at.url);
    let mut bo = Computer::new(world.path(), "bo", joiner, &at.url);

    let said = sam
        .runs(&["new", "house", "--as", "sam"], |l| {
            l.trim_start().starts_with("svrngs://join/")
        })
        .await;
    let link = said.last().unwrap().trim().to_owned();
    let house = sam.stands_in("house").await;
    bo.runs(&["join", &link, "--as", "bo"], |l| {
        l.starts_with("Leave this running")
    })
    .await;
    assert_eq!(
        bo.stands_in("house").await,
        house,
        "Bo stands in Sam's house"
    );
    crosses(&sam, &bo, &house, "sam before").await;
    crosses(&bo, &sam, &house, "bo before").await;

    // Bo starts again: a member is dialled at relays, no address (iroh.rs `Contact::named`), so via the restarted one.
    at.restart().await;
    bo.stop().await;
    bo.runs(&[], |l| l.starts_with("Leave this running")).await;
    crosses(&sam, &bo, &house, "sam after").await;
    crosses(&bo, &sam, &house, "bo after").await;
    sam.stop().await;
    bo.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_release_s_relay_carries_a_group_the_last_release_made() {
    a_group_meets_at(Build::Last, Build::Last).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_release_s_relay_carries_a_group_this_build_made() {
    a_group_meets_at(Build::Last, Build::This).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn this_build_s_relay_carries_a_group_the_last_release_made() {
    a_group_meets_at(Build::This, Build::Last).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn this_build_s_relay_carries_a_group_this_build_made() {
    a_group_meets_at(Build::This, Build::This).await;
}

/// Sam dialling forty members at a stopped relay, a joiner reaches it over `live`'s relay within LINK_WITHIN
/// (relay_fallback.rs).
async fn a_dead_relay_mutes_one_of(live: Build) {
    use svrngs_node::iroh::{
        build_relayed_endpoint, EndpointAddr, RelayConfig, RelayUrl, SecretKey,
    };
    let world = tempfile::tempdir().unwrap();
    let live = Relay::start(live, &world.path().join("relay")).await;
    let any: SocketAddr = "127.0.0.1:0".parse().unwrap();
    // A stopped relay: bound and held, never listening, so a dial is refused at once and its sends are never drained.
    let stopped = tokio::net::TcpSocket::new_v4().unwrap();
    stopped.bind(any).unwrap();
    let dead: RelayUrl = format!("http://{}/", stopped.local_addr().unwrap())
        .parse()
        .unwrap();
    let alpn = b"svrngs/test/0";
    let endpoint = |seed: u8| {
        let at = RelayConfig {
            relay_urls: vec![live.url.clone()],
            n0_services: false,
            loopback_only: true,
        };
        async move {
            let key = SecretKey::from_bytes(&[seed; 32]);
            let endpoint = build_relayed_endpoint(key, vec![alpn.to_vec()], &at).await;
            let endpoint = endpoint.expect("an endpoint on the live relay");
            endpoint.online().await;
            endpoint
        }
    };
    let sam = endpoint(1).await;
    let answering = sam.clone();
    let _answers = tokio::spawn(async move {
        while let Some(incoming) = answering.accept().await {
            tokio::spawn(async move {
                if let Ok(conn) = incoming.await {
                    conn.closed().await;
                }
            });
        }
    });
    // Members only the stopped relay reaches, dialled on as rounds do: past iroh 1.4.2's 64-deep queue.
    let dialling: Vec<_> = (100..140u8)
        .map(|seed| {
            let (sam, dead) = (sam.clone(), dead.clone());
            tokio::spawn(async move {
                let member = SecretKey::from_bytes(&[seed; 32]).public();
                loop {
                    let at = EndpointAddr::new(member).with_relay_url(dead.clone());
                    drop(sam.connect(at, alpn).await);
                }
            })
        })
        .collect();

    let bo = endpoint(4).await;
    let at = EndpointAddr::new(sam.id()).with_relay_url(live.url.parse().unwrap());
    let reached = tokio::time::timeout(svrngs_node::dial::LINK_WITHIN, bo.connect(at, alpn)).await;
    assert!(
        matches!(reached, Ok(Ok(_))),
        "a joiner reaches Sam over {:?}'s relay within a link's wait, its dials at the stopped one going on: {reached:?}",
        live.build
    );
    dialling.iter().for_each(tokio::task::JoinHandle::abort);
    bo.close().await;
    sam.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_relay_mutes_no_other_beside_the_last_release_s_relay() {
    a_dead_relay_mutes_one_of(Build::Last).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_relay_mutes_no_other_beside_this_build_s_relay() {
    a_dead_relay_mutes_one_of(Build::This).await;
}
