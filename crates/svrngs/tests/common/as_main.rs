// SPDX-License-Identifier: AGPL-3.0-or-later
//! `svrngs` as a person runs it, meeting at a relay on 127.0.0.1 so no test leans on n0 (docs/CHECKS.md, harness 8);
//! the test binary re-run as [`main`].

#![allow(dead_code)]

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use svrngs::cli;
use svrngs_node::iroh::RelayConfig;

#[path = "fresh.rs"]
pub mod fresh;

/// The ignored test that runs [`main`].
pub const NAME: &str = "svrngs_here";
/// Where [`main`] reads the build's relay: set by [`svrngs`] and
/// [`installed`], never by a person.
const BUILD: &str = "SVRNGS_TEST_BUILD_RELAY";
/// What libtest says on stdout before [`main`] runs, in quiet mode: the
/// test's own lines follow it, and nothing after, since [`main`] exits.
pub const HEADER: [&str; 2] = ["", "running 1 test"];

/// This test binary's relay: plain HTTP on 127.0.0.1 as `svrngs relay --at` serves, started on first use and kept, so
/// every svrngs meets there, not n0.
pub fn build_relay() -> &'static str {
    static AT: OnceLock<String> = OnceLock::new();
    AT.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let mut config = iroh_relay::server::ServerConfig::default();
                config.relay = Some(iroh_relay::server::RelayConfig::new(([127, 0, 0, 1], 0)));
                let relay = iroh_relay::server::Server::spawn(config)
                    .await
                    .expect("the build's relay starts on 127.0.0.1");
                let at = relay.http_addr().expect("the relay serves HTTP");
                tx.send(format!("http://{at}/")).unwrap();
                std::future::pending::<()>().await;
            });
        });
        rx.recv().expect("the build's relay said where it is")
    })
}

/// `svrngs`, to which a test adds the arguments a person types: this
/// binary, running [`NAME`] alone, meeting at [`build_relay`].
pub fn svrngs() -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", "--ignored", "--nocapture", "--quiet", NAME, "--"])
        .env(BUILD, build_relay());
    c
}

/// A `svrngs` in `dir` that is [`svrngs`], relay and binary written in, for scripts that place and start it
/// (install.sh, a stub launchd).
pub fn installed(dir: &Path) -> PathBuf {
    installed_at(dir, build_relay())
}

/// [`installed`] meeting at `relay`: the scenes use the browser harness's relay behind its TLS front, so a phone's page
/// can reach it (scenes/main.rs).
pub fn installed_at(dir: &Path, relay: &str) -> PathBuf {
    installed_from(dir, &std::env::current_exe().unwrap(), relay)
}

/// [`installed_at`] of `exe`: another build's test binary naming its own [`main`] in an ignored [`NAME`], as v1.13.3's
/// do (scenes/mixed.rs).
pub fn installed_from(dir: &Path, exe: &Path, relay: &str) -> PathBuf {
    // Windows runs a batch file where Unix runs a shell script.
    if cfg!(windows) {
        let path = dir.join("svrngs.cmd");
        let script = format!(
            "@set \"{BUILD}={relay}\"\r\n@\"{}\" --exact --ignored --nocapture --quiet {NAME} -- %*\r\n",
            exe.display()
        );
        std::fs::write(&path, script).unwrap();
        return path;
    }
    let path = dir.join("svrngs");
    let script = format!(
        "#!/bin/sh\n{BUILD}='{relay}' exec '{}' --exact --ignored --nocapture --quiet {NAME} -- \"$@\"\n",
        exe.display()
    );
    // Written beside it, then moved in by `install`: a child forked meanwhile would inherit a write handle, and Linux
    // won't run it ("Text file busy").
    let source = dir.join("svrngs.in");
    std::fs::write(&source, script).unwrap();
    let put = std::process::Command::new("install")
        .args(["-m", "0755"])
        .arg(&source)
        .arg(&path)
        .status()
        .unwrap();
    assert!(put.success(), "install {}: {put}", path.display());
    path
}

/// libtest's [`HEADER`] read off a [`svrngs`]'s stdout, so what is read
/// next is svrngs's own; anything else there is a failure, never skipped.
pub fn past_header(out: &mut impl BufRead) {
    for expected in HEADER {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert_eq!(line.trim_end_matches('\n'), expected, "libtest's header");
    }
}

/// `svrngs relay --at <at> --open` of build `exe` ([`installed_from`]) over `dir`: the child, killed on drop, and its URL.
pub async fn relaying(exe: &Path, dir: &Path, at: &str) -> (tokio::process::Child, String) {
    use tokio::io::AsyncBufReadExt;
    std::fs::create_dir_all(dir).unwrap();
    // The relay reads no build relay, but `main` names one before any verb.
    let svrngs = installed_from(dir, exe, "http://127.0.0.1:9/");
    let log = std::fs::File::create(dir.join("relay.log")).unwrap();
    let mut child = tokio::process::Command::new(&svrngs)
        .args(["relay", "--at", at, "--open"])
        .current_dir(dir)
        .env_clear()
        .env("HOME", dir)
        .env("SVRNGS_DIR", dir.join(".svrngs"))
        .env("PATH", "/usr/bin:/bin")
        .env("RUST_LOG", "relay=debug,iroh_relay=debug")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(log)
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    // relay.rs `run` says where once it serves: "Relaying at <url> for ...".
    let said = async {
        while let Some(line) = lines.next_line().await.unwrap() {
            let url = line
                .strip_prefix("Relaying at ")
                .and_then(|l| l.split(' ').next());
            if let Some(url) = url {
                return Some(url.to_string());
            }
        }
        None
    };
    // A hang guard (timing.rs HANG_GUARD's 120 s), never the claim.
    let said = tokio::time::timeout(std::time::Duration::from_secs(120), said).await;
    let url = said.ok().flatten().unwrap_or_else(|| {
        let log = std::fs::read_to_string(dir.join("relay.log")).unwrap_or_default();
        panic!(
            "{} never said where it relays; its log:\n{log}",
            exe.display()
        )
    });
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    (child, url)
}

/// src/main.rs's `main` but for the build's relays, args after `--`, and an exit (so libtest says nothing after); a
/// restart starts this binary.
pub fn main() -> ! {
    let before = std::env::args().skip(1).take_while(|a| a != "--");
    let _ = cli::STARTS_AS.set(before.chain(["--".into()]).collect());
    let typed = std::env::args().skip_while(|a| a != "--").skip(1);
    let command = match cli::parse(std::iter::once("svrngs".to_string()).chain(typed)) {
        Ok(command) => command,
        Err(why) => {
            eprintln!("svrngs: {why}");
            eprintln!();
            eprintln!("{}", cli::USAGE);
            std::io::stdout().flush().unwrap();
            std::process::exit(1);
        }
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(match &command {
                    cli::Verb::Relay(_) => svrngs::relay::FILTER,
                    _ => "error",
                })
            }),
        )
        .with_writer(std::io::stderr)
        .init();
    let code = run(command);
    std::io::stdout().flush().unwrap();
    std::process::exit(code.into());
}

fn run(command: cli::Verb) -> u8 {
    let root = match cli::data_dir() {
        Ok(r) => r,
        Err(e) => return refuse(e),
    };
    use cli::Verb::{Join, New, Room, Run, Share};
    if matches!(
        command,
        Run | New { .. } | Join { .. } | Room(_) | Share(..)
    ) {
        fresh::free_choice(&root);
    }
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("svrngs: cannot start on this computer: {e}");
            return 3;
        }
    };
    let relay = RelayConfig {
        relay_urls: vec![std::env::var(BUILD).expect("the build's relay is named")],
        n0_services: false,
        loopback_only: false,
    };
    match runtime.block_on(cli::run(command, root, &relay)) {
        Ok(()) => 0,
        Err(e) => refuse(e),
    }
}

fn refuse(e: cli::Refusal) -> u8 {
    eprintln!("svrngs: {e}");
    e.exit_code()
}
