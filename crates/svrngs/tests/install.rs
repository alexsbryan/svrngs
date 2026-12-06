//! A computer gets svrngs from the group's link via `curl ... install.sh | sh` from a 127.0.0.1 page host, with stubbed
//! `launchctl`/`open` (DESIGN §7).
// install.sh is a Unix shell installer; Windows has its own (issue #6, step 3).
#![cfg(unix)]
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
mod common;

#[path = "common/made.rs"]
mod made;
// A claim not judged: harness.rs's, which includes it.
use harness::unjudged;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use svrngs::group::Name;
use svrngs_node::invite::ORIGIN_FILE;
use svrngs_node::job::{LOGIN_AGENT, LOGIN_UNIT};
use svrngs_node::link::Origin;
use svrngs_node::update::RELEASE_FILE;
use svrngs_node::RailAct;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// This computer's tarball, as install.sh names it from `uname`.
fn tarball() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("svrngs-{os}-{}.tar.gz", std::env::consts::ARCH)
}

// A rehearsal may pin the payload to its browser world's artifact; else svrngs is as_main.rs's, meeting at a 127.0.0.1
// relay, so nothing reaches n0.
fn binary() -> PathBuf {
    static MADE: std::sync::OnceLock<(tempfile::TempDir, PathBuf)> = std::sync::OnceLock::new();
    std::env::var_os("SCENES_BINARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let (_, svrngs) = MADE.get_or_init(|| {
                let dir = tempfile::tempdir().unwrap();
                let svrngs = as_main::installed(dir.path());
                (dir, svrngs)
            });
            svrngs.clone()
        })
}

#[path = "common/as_main.rs"]
mod as_main;

/// svrngs itself, as install.sh places and starts it (common/as_main.rs).
#[test]
#[ignore = "a process of its own: install.sh's svrngs runs it as svrngs"]
fn svrngs_here() {
    as_main::main()
}

/// A page host: `site`'s files at their paths on 127.0.0.1, 404 else.
async fn host(site: PathBuf) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let site = site.clone();
            tokio::spawn(async move {
                let mut head = vec![0u8; 8192];
                let n = sock.read(&mut head).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&head[..n]);
                let path = head.split(' ').nth(1).unwrap_or("/");
                let path = path
                    .split(['?', '#'])
                    .next()
                    .unwrap()
                    .trim_start_matches('/');
                let file = (!path.contains("..")).then(|| site.join(path));
                let reply = match file.and_then(|f| std::fs::read(f).ok()) {
                    Some(body) => {
                        let mut r = format!(
                            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                            body.len()
                        )
                        .into_bytes();
                        r.extend(body);
                        r
                    }
                    None => {
                        b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                            .to_vec()
                    }
                };
                let _ = sock.write_all(&reply).await;
            });
        }
    });
    port
}

/// The site: install.sh at its root, and under get/ this build's svrngs
/// alone in its tarball, beside `sums`, or their true SHA256SUMS.
fn site(sums: Option<&str>) -> tempfile::TempDir {
    site_of(None, sums)
}

/// [`site`], its svrngs `stand_in`, a script by that name, where one is
/// given, else this build's.
#[cfg(unix)]
fn site_of(stand_in: Option<&str>, sums: Option<&str>) -> tempfile::TempDir {
    let svrngs = |site: &Path| match stand_in {
        None => binary(),
        Some(script) => {
            let bin = site.join("svrngs");
            std::fs::write(&bin, script).unwrap();
            let exec = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(&bin, exec).unwrap();
            bin
        }
    };
    site_from(svrngs, sums)
}

/// [`site`], its svrngs the file named `svrngs` that `svrngs` gives, which
/// may make it in the site's folder.
fn site_from(svrngs: impl FnOnce(&Path) -> PathBuf, sums: Option<&str>) -> tempfile::TempDir {
    let site = tempfile::tempdir().unwrap();
    std::fs::copy(
        harness::repo().join("web/install.sh"),
        site.path().join("install.sh"),
    )
    .unwrap();
    let get = site.path().join("get");
    std::fs::create_dir(&get).unwrap();
    std::fs::copy(site.path().join("install.sh"), get.join("install.sh")).unwrap();
    for name in [
        "SHA256SUMS.sig",
        "SHA256SUMS.sshsig",
        "svrngs-release-key.asc",
    ] {
        std::fs::write(get.join(name), "fixture").unwrap();
    }
    let bin = svrngs(site.path());
    let made = std::process::Command::new("tar")
        .arg("-czf")
        .arg(get.join(tarball()))
        .arg("-C")
        .arg(bin.parent().unwrap())
        .arg("svrngs")
        .status()
        .unwrap();
    assert!(made.success());
    // Summed as install.sh sums (web/install.sh:92): sha256sum, else shasum, which a Mac has and Linux may not; both
    // write `<sum> <file>`.
    let tarballs = [tarball(), "install.sh".into()];
    let summed = std::process::Command::new("sha256sum")
        .args(&tarballs)
        .current_dir(&get)
        .output()
        .or_else(|_| {
            std::process::Command::new("shasum")
                .args(["-a", "256"])
                .args(&tarballs)
                .current_dir(&get)
                .output()
        })
        .unwrap();
    assert!(summed.status.success(), "the tarballs were not summed");
    let truth = String::from_utf8(summed.stdout).unwrap();
    let published = sums.map_or_else(
        || truth.clone(),
        |lines| format!("{lines}{}  install.sh\n", sum_of(&get.join("install.sh"))),
    );
    std::fs::write(get.join("SHA256SUMS"), published).unwrap();
    site
}

/// Stubs: `launchctl` as launchd (`bootout` returns at once, `bootstrap` fails 5 until gone), `open` keeps the address,
/// `uname` fakes, `sh` is dash.
#[cfg(unix)]
fn stubs(home: &Path, uname: Option<&str>) -> PathBuf {
    let stubs = home.join("stubs");
    std::fs::create_dir_all(&stubs).unwrap();
    let launchctl = r#"#!/bin/sh
echo "launchctl $*" >>"$HOME/stubs/said"
case "$1" in
  bootstrap)
    if [ -e "$HOME/stubs/leaving" ]; then echo "Bootstrap failed: 5: Input/output error" >&2; exit 5; fi
    grep -q '<string>relay</string>' "$3" && exit 0
    run=$(sed -n 's:.*<array><string>\(.*\)</string></array>.*:\1:p' "$3")
    dir=$(sed -n 's:.*<key>SVRNGS_DIR</key><string>\(.*\)</string>.*:\1:p' "$3")
    # An agent svrngs wrote itself is this build's, asked for and never run.
    [ -n "$run" ] || exit 0
    SVRNGS_DIR="$dir" "$run" >>"$dir/svrngs.log" 2>&1 &
    echo $! >"$HOME/stubs/pid" ;;
  bootout)
    # Give's agent, which an earlier release's line kept: never run here.
    case "$2" in */sh.svrnme.give) exit 0 ;; esac
    [ -f "$HOME/stubs/pid" ] || exit 3
    pid=$(cat "$HOME/stubs/pid"); rm "$HOME/stubs/pid"; kill "$pid"
    touch "$HOME/stubs/leaving"
    (while kill -0 "$pid" 2>/dev/null; do sleep 0.1; done; sleep 0.3; rm -f "$HOME/stubs/leaving") >/dev/null 2>&1 & ;;
  print)
    pid=none; [ ! -f "$HOME/stubs/pid" ] || read -r pid <"$HOME/stubs/pid"
    case "$2" in */sh.svrnme.svrngs) kill -0 "$pid" 2>/dev/null && printf '\tstate = running\n\tpid = %s\n' "$pid" || printf '\tstate = not running\n\tlast exit code = 1\n' ;; esac
    [ -e "$HOME/stubs/leaving" ] ;;
  # As launchd holds an agent whose program is gone (spawn scheduled, its
  # last exit 78): a kickstart never returns (macOS 27.2, 2026-12-05).
  kickstart) [ ! -e "$HOME/stubs/spawn-failed" ] || exec sleep 600; [ -f "$HOME/stubs/pid" ] ;;
esac
"#;
    let open = "#!/bin/sh\necho \"$*\" >>\"$HOME/stubs/opened\"\n";
    // As systemd --user would: its unit's ExecStart run on `enable --now`,
    // stopped on `stop`, active while it runs (start-group (d)).
    let systemctl = r#"#!/bin/sh
echo "systemctl $*" >>"$HOME/stubs/said"
unit="$HOME/.config/systemd/user/svrngs.service"
case "$*" in
  "--user enable --now svrngs.service")
    run=$(sed -n 's/^ExecStart=//p' "$unit")
    dir=$(sed -n 's/^Environment=SVRNGS_DIR=//p' "$unit")
    SVRNGS_DIR="$dir" $run >>"$dir/svrngs.log" 2>&1 &
    echo $! >"$HOME/stubs/pid" ;;
  "--user cat svrngs.service") cat "$unit" 2>/dev/null ;;
  "--user is-active --quiet svrngs.service") [ -f "$HOME/stubs/pid" ] ;;
  "--user is-active svrngs.service")
    pid=none; [ ! -f "$HOME/stubs/pid" ] || read -r pid <"$HOME/stubs/pid"
    if kill -0 "$pid" 2>/dev/null; then echo active; else echo failed; fi ;;
  "--user restart svrngs.service") [ -f "$HOME/stubs/pid" ] ;;
  "--user stop svrngs.service")
    pid=$(cat "$HOME/stubs/pid"); rm "$HOME/stubs/pid"; kill "$pid"
    while kill -0 "$pid" 2>/dev/null; do sleep 0.1; done ;;
esac
"#;
    let mut files = vec![
        ("launchctl", launchctl.to_string()),
        ("open", open.into()),
        ("xdg-open", open.into()),
        ("systemctl", systemctl.into()),
    ];
    if let Some(u) = uname {
        let (s, m) = u.split_once(' ').unwrap();
        files.push((
            "uname",
            format!("#!/bin/sh\ncase \"$1\" in -m) echo {m} ;; *) echo {s} ;; esac\n"),
        ));
    }
    for (name, body) in files {
        let f = stubs.join(name);
        std::fs::write(&f, body).unwrap();
        let exec = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&f, exec).unwrap();
    }
    if Path::new("/bin/dash").exists() && !stubs.join("sh").exists() {
        std::os::unix::fs::symlink("/bin/dash", stubs.join("sh")).unwrap();
    }
    stubs
}

/// The page's line, as a person pastes it, run in `home`.
async fn paste(port: u16, link: &str, home: &Path, uname: Option<&str>) -> Output {
    paste_more(port, link, "", home, uname).await
}

/// The line with `more` after the link.
async fn paste_more(port: u16, link: &str, more: &str, home: &Path, uname: Option<&str>) -> Output {
    let line = format!("curl -fsSL http://127.0.0.1:{port}/install.sh | sh -s -- '{link}'{more}");
    let stubs = stubs(home, uname);
    publisher_key(&stubs, true);
    executable(
        &stubs.join("curl"),
        &format!(
            r#"#!/bin/sh
n=$#
while [ "$n" -gt 0 ]; do
  case "$1" in
    --proto|--proto-redir) shift 2; n=$((n - 2)); continue ;;
    {PUBLISHER}*) set -- "$@" "http://127.0.0.1:{port}/get/${{1#{PUBLISHER}}}" ;;
    *) set -- "$@" "$1" ;;
  esac
  shift; n=$((n - 1))
done
exec /usr/bin/curl "$@"
"#
        ),
    );
    let path = format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", stubs.display());
    let mut sh = tokio::process::Command::new("/bin/sh");
    sh.args(["-c", &line])
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .env("USER", "Alex");
    let out = sh.output();
    let out = tokio::time::timeout(Duration::from_secs(120), out)
        .await
        .expect("the line ends within two minutes")
        .unwrap();
    eprintln!(
        "--- the line, in {}:\n{}{}",
        home.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

/// svrngs as the stub launchd started it, or as `svrngs open` started it
/// by hand over this home's data dir, stopped when the test ends.
struct Started(PathBuf);
impl Drop for Started {
    fn drop(&mut self) {
        let kept = std::fs::read_to_string(self.0.join("stubs/pid")).unwrap_or_default();
        for pid in [kept.trim(), &holding(&self.0)] {
            if !pid.is_empty() {
                let _ = std::process::Command::new("kill").arg(pid).status();
            }
        }
    }
}

/// The pid of the svrngs holding `home`'s data dir, or none (`lsof`).
fn holding(home: &Path) -> String {
    let lsof = std::process::Command::new("lsof")
        .arg("-t")
        .arg(home.join(".svrngs/lock"))
        .output();
    String::from_utf8_lossy(&lsof.unwrap().stdout).trim().into()
}

/// svrngs kept at login in `home` as older install.sh did: a LaunchAgent or systemd unit naming `~/.local/bin/svrngs`
/// over `~/.svrngs`, started by stub.
fn kept_at_login(home: &Path, linux: bool) {
    kept_at_login_as(home, linux, &home.join(".local/bin/svrngs"));
}

/// [`kept_at_login`] with the program its entry names, `run`: a build that
/// is gone is what an entry left by a checkout names.
fn kept_at_login_as(home: &Path, linux: bool, run: &Path) {
    let dir = home.join(".svrngs");
    let (run, dir) = (run.display(), dir.display());
    let (kept, text, load) = match linux {
        false => (
            home.join("Library/LaunchAgents/sh.svrnme.svrngs.plist"),
            format!("<plist version=\"1.0\"><dict>\n  <key>Label</key><string>sh.svrnme.svrngs</string>\n  <key>ProgramArguments</key><array><string>{run}</string></array>\n  <key>EnvironmentVariables</key><dict><key>SVRNGS_DIR</key><string>{dir}</string></dict>\n</dict></plist>\n"),
            vec!["launchctl", "bootstrap", "gui/0"],
        ),
        true => (
            home.join(".config/systemd/user/svrngs.service"),
            format!("[Unit]\nDescription=svrngs\n[Service]\nExecStart={run}\nEnvironment=SVRNGS_DIR={dir}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n"),
            vec!["systemctl", "--user", "enable", "--now", "svrngs.service"],
        ),
    };
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, text).unwrap();
    let started = std::process::Command::new(home.join("stubs").join(load[0]))
        .args(&load[1..])
        .args((!linux).then_some(&kept))
        .env("HOME", home)
        .status();
    assert!(
        started.unwrap().success(),
        "the stub started {}",
        kept.display()
    );
}

/// Planted failure: a join refused after the installer stopped an existing installation; both service-manager paths
/// must restart it.
#[test]
fn a_refused_join_restarts_the_existing_installation() {
    let site = stand_in_site(None);
    as_linux(site.path());
    let mac = cfg!(target_os = "macos").then_some(None);
    for uname in mac.into_iter().chain([Some("Linux x86_64")]) {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let installed = line(site.path(), PAGE, "", home.path(), uname, None);
        assert!(installed.status.success());
        kept_at_login(home.path(), uname.is_some());
        let link = format!("{PAGE}#not-a-link");
        let refused = line(site.path(), &link, "", home.path(), uname, None);
        assert!(
            !refused.status.success(),
            "the planted invalid link is refused"
        );
        let said = String::from_utf8_lossy(&refused.stdout);
        assert!(said.contains("Stopped svrngs, to update it."), "{said}");
        let launched = std::fs::read_to_string(home.path().join("stubs/said")).unwrap();
        let start = match uname {
            None => "launchctl bootstrap",
            Some(_) => "systemctl --user enable --now svrngs.service",
        };
        assert_eq!(
            launched.matches(start).count(),
            2,
            "restarted after refusal: {launched}"
        );
        assert!(
            home.path().join("stubs/pid").exists(),
            "no service left stopped"
        );
    }
}

/// A hand-started svrngs, which no service manager can stop and older than the join route (2020f28e), is stopped by the
/// line and replaced.
#[tokio::test(flavor = "multi_thread")]
async fn a_svrngs_started_by_hand_is_stopped_by_the_line() {
    let site = site(None);
    let port = host(site.path().to_path_buf()).await;
    let page = format!("http://127.0.0.1:{port}/");
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    assert!(paste(port, &page, home.path(), None).await.status.success());
    let by_hand = holding(home.path());
    assert!(!by_hand.is_empty(), "svrngs runs, started by hand");
    let asked = std::fs::read_to_string(home.path().join("stubs/said")).unwrap_or_default();
    assert!(
        !asked.contains("bootstrap") && !asked.contains("enable"),
        "the test binary keeps nothing at login: {asked}"
    );

    let line = paste(port, &page, home.path(), None).await;
    assert!(line.status.success());
    let out = String::from_utf8_lossy(&line.stdout);
    assert!(
        out.contains("Stopped the svrngs running here"),
        "the stop is said: {out}"
    );
    let now = holding(home.path());
    assert!(
        !now.is_empty() && now != by_hand,
        "svrngs runs in its place: {by_hand}, then {now}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn native_arrival_retries_one_identity_and_opens_the_exact_group() {
    let site = site(None);
    let port = host(site.path().to_path_buf()).await;
    // A Sam of its own key: sharing a relay with another test's joiners, one's ask was handed to the other and refused
    // NoInvite (2 of 12 runs).
    let (_relay, _, _dir, sam) = common::sams_computer(3).await;
    let page = Origin::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
    let (seed, printed) = made::new_group(
        &sam,
        Name::parse("house").unwrap(),
        Name::parse("Sam").unwrap(),
        Some(&page),
        &[],
    )
    .await
    .unwrap();
    let link = printed.https.unwrap();
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    let destination = format!("/#group-{}", seed.id());
    let more = format!(" --at '{destination}' --as 'Bo O'\\''Brien'");
    let mut identity = None;
    for _ in 0..2 {
        let out = paste_more(port, &link, &more, home.path(), None).await;
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let key = std::fs::read(home.path().join(".svrngs/identity")).unwrap();
        assert_eq!(identity.get_or_insert(key.clone()), &key);
        let opened = std::fs::read_to_string(home.path().join("stubs/opened")).unwrap();
        let url = opened.lines().last().unwrap();
        let url = reqwest::Url::parse(url).unwrap();
        let reply: serde_json::Value = reqwest::Client::new()
            .post(format!(
                "http://127.0.0.1:{}{}?{}",
                url.port().unwrap(),
                url.path(),
                url.query().unwrap()
            ))
            .header("Host", format!("svrngs.localhost:{}", url.port().unwrap()))
            .header("Origin", url.origin().ascii_serialization())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(
            reply["at"], destination,
            "the bootstrap redeems to the group, not home"
        );
        assert_eq!(
            std::fs::read_to_string(home.path().join(".svrngs/origin")).unwrap(),
            page.as_str()
        );
    }
    let file = sam
        .rail()
        .group_dir(&seed.id())
        .unwrap()
        .join("ring_oplog.jsonl");
    let admits = std::fs::read_to_string(file).unwrap().lines()
        .filter_map(|line| serde_json::from_str::<svrngs_node::Op<svrngs_node::SignedOp>>(line).ok())
        .filter(|op| matches!(&op.kind.act, RailAct::Admit { person, .. } if person.as_str() == "Bo O'Brien"))
        .count();
    assert_eq!(admits, 1);
    sam.endpoint().close().await;
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn the_line_run_twice_installs_opens_home_and_joins_once() {
    let site = site(None);
    let port = host(site.path().to_path_buf()).await;
    let (_relay, _, _dir, sam) = common::sams_computer(1).await;
    let page = Origin::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
    let (seed, printed) = made::new_group(
        &sam,
        Name::parse("house").unwrap(),
        Name::parse("Sam").unwrap(),
        Some(&page),
        &[],
    )
    .await
    .expect("Sam makes house");
    let link = printed.https.expect("a link on the page's address");
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());

    let first = paste(port, &link, home.path(), None).await;
    let said = String::from_utf8_lossy(&first.stdout);
    assert!(
        first.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let bin = home.path().join(".local/bin");
    for line in [
        format!(
            "Checked: {} is the one the release lists, unchanged on its way here.",
            tarball()
        ),
        format!("Installed svrngs in {}.", bin.display()),
        format!(
            "To run svrngs yourself, type {}/svrngs: your terminal does not look in {}.",
            bin.display(),
            bin.display()
        ),
        "You're in house, as Alex.".to_string(),
    ] {
        assert!(said.contains(&line), "not said: {line}\n{said}");
    }
    let api = std::fs::read_to_string(home.path().join(".svrngs/api")).unwrap();
    let port_home = api.trim().rsplit(':').next().unwrap().to_string();
    let opened = std::fs::read_to_string(home.path().join("stubs/opened")).unwrap();
    let address = format!("http://svrngs.localhost:{port_home}/");
    assert!(
        opened.starts_with(&format!("{address}svrngs-open?code=")),
        "{opened}"
    );
    // As the command and the home page say it, and the same the second time
    // (start-address (b)).
    let address = format!(
        "Your home page, the same address each time svrngs starts: http://svrngs.localhost:{port_home}/"
    );
    assert!(said.contains(&address), "not said: {address}\n{said}");

    // Keep the installed svrngs at login under a gone path: the second line must rewrite the entry to the program it
    // put here, or launchd says 78.
    let _ = std::process::Command::new("kill")
        .arg(holding(home.path()))
        .status();
    kept_at_login_as(home.path(), false, &home.path().join(".local/bin/gone"));

    let again = paste(port, &link, home.path(), None).await;
    let said = String::from_utf8_lossy(&again.stdout);
    assert!(
        again.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&again.stderr)
    );
    for line in [
        "Stopped svrngs, to update it.".to_string(),
        format!("Updated svrngs in {}.", bin.display()),
        "You're in house already, on this computer.".to_string(),
        address,
    ] {
        assert!(said.contains(&line), "not said again: {line}\n{said}");
    }
    let kept = std::fs::read_to_string(
        home.path()
            .join("Library/LaunchAgents/sh.svrnme.svrngs.plist"),
    )
    .unwrap();
    assert!(
        kept.contains(&format!("<string>{}/svrngs</string>", bin.display())),
        "the entry still names another program: {kept}"
    );
    // The changelog's picture of it (install-pictures.sh): the line as a
    // terminal shows it, this run's HOME said as `~`.
    if let Some(pictures) = std::env::var_os("SVRNGS_PICTURES") {
        let shown = format!(
            "$ curl -fsSL http://127.0.0.1:{port}/install.sh | sh -s -- '{link}'\n{said}{}",
            String::from_utf8_lossy(&again.stderr)
        );
        let shown = shown.replace(&home.path().display().to_string(), "~");
        // Not the line's words: the stand-ins' test harness ("running 1 test") and the archive this test hands in
        // ("Using svrngs from ...").
        let shown: String = (shown.lines())
            .filter(|l| *l != "running 1 test" && !l.starts_with("Using svrngs from "))
            .map(|l| format!("{l}\n"))
            .collect();
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(std::path::Path::new(&pictures).join("again.txt"), shown).unwrap();
    }

    let id = seed.id();
    let file = sam.rail().group_dir(&id).unwrap().join("ring_oplog.jsonl");
    let admits = std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<svrngs_node::Op<svrngs_node::SignedOp>>(l).unwrap())
        .filter(
            |op| matches!(&op.kind.act, RailAct::Admit { person, .. } if person.as_str() == "Alex"),
        )
        .count();
    assert_eq!(admits, 1, "run twice, the line joined {admits} times");
    sam.endpoint().close().await;
}

/// This build's binary under Linux's name too, beside this computer's, for
/// a run whose `uname` says Linux: the Linux path is run with it here.
fn as_linux(site: &Path) {
    // On Linux x86_64 this computer's tarball is that one, summed by `site`.
    if tarball() == "svrngs-linux-x86_64.tar.gz" {
        return;
    }
    let get = site.join("get");
    let mut summed = vec!["-a".to_string(), "256".into(), "install.sh".into()];
    let linux = "svrngs-linux-x86_64.tar.gz".to_string();
    std::fs::copy(get.join(tarball()), get.join(&linux)).unwrap();
    summed.extend([tarball(), linux]);
    let sums = std::process::Command::new("shasum")
        .args(&summed)
        .current_dir(&get)
        .output()
        .unwrap();
    std::fs::write(get.join("SHA256SUMS"), sums.stdout).unwrap();
}

/// A founder's line, the page in the link's place, installs and starts svrngs, joins nothing, keeps the page, opens
/// home. Plant: a136f60's install.sh.
#[tokio::test(flavor = "multi_thread")]
async fn a_founder_s_line_installs_starts_svrngs_and_opens_the_home_page() {
    let site = site(None);
    as_linux(site.path());
    let port = host(site.path().to_path_buf()).await;
    let page = format!("http://127.0.0.1:{port}/");
    let mac = cfg!(target_os = "macos").then_some(None);
    for uname in mac.into_iter().chain([Some("Linux x86_64")]) {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let out = paste(port, &page, home.path(), uname).await;
        let said = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{uname:?}: {said}{err}");
        let bin = home.path().join(".local/bin");
        assert!(
            said.contains(&format!("Installed svrngs in {}.", bin.display())),
            "{said}"
        );
        assert!(
            !said.contains("You're in"),
            "a founder joins nothing: {said}"
        );
        assert!(!holding(home.path()).is_empty(), "svrngs runs: {said}");
        let data = home.path().join(".svrngs");
        let api = std::fs::read_to_string(data.join("api")).unwrap();
        let address = format!(
            "http://svrngs.localhost:{}/",
            api.trim().rsplit(':').next().unwrap()
        );
        let named = format!("Your home page, the same address each time svrngs starts: {address}");
        assert!(said.contains(&named), "{said}");
        the_line_opens_the_home_page_with_a_session(home.path(), &address).await;
        // Where the node reads it for a group made on the home page:
        // install.sh spells the file in shell, so it is pinned here.
        let origin = std::fs::read_to_string(data.join(ORIGIN_FILE)).unwrap();
        assert_eq!(origin, page, "the page svrngs came from, kept");
        // What the home page’s update reads: the hash install.sh checked.
        let sums = std::fs::read_to_string(site.path().join("get/SHA256SUMS")).unwrap();
        let name = tarball();
        let want = sums
            .lines()
            .find(|line| line.ends_with(&name))
            .and_then(|line| line.split_whitespace().next())
            .unwrap();
        let release = std::fs::read_to_string(data.join(RELEASE_FILE)).unwrap();
        assert_eq!(release, want, "what this computer installed, kept");
    }
}

/// svrngs's answer to the open `url` redeemed as a browser does, by POST from its own origin (home/session.js): status,
/// and whether it gave the key.
async fn redeemed(url: &str) -> (u16, bool) {
    let (host, path) = url
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let port = host.rsplit(':').next().unwrap();
    let mut sock = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}"))
        .await
        .unwrap();
    let ask = format!("POST /{path} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    sock.write_all(ask.as_bytes()).await.unwrap();
    let mut reply = String::new();
    sock.read_to_string(&mut reply).await.unwrap();
    let set = reply.contains("\"key\":");
    (reply[9..12].parse().unwrap(), set)
}

/// install.sh opens the home page with a session (give-session): the open's code, redeemed, sets the session once. Red:
/// the bare address is refused.
async fn the_line_opens_the_home_page_with_a_session(home: &Path, address: &str) {
    let opened = std::fs::read_to_string(home.join("stubs/opened")).unwrap();
    let first = opened.lines().next().unwrap_or_default();
    assert!(
        first.starts_with(&format!("{address}svrngs-open?code=")),
        "{opened}"
    );
    assert_eq!(
        redeemed(first).await,
        (200, true),
        "install.sh's open sets the session"
    );
    assert_ne!(redeemed(first).await.0, 200, "a replayed open is refused");
}

/// `svrngs new trip` makes and names the group's folder at `~/svrngs/trip`, as join does, and `/v1/groups` names it
/// (bash-first-minute (d)).
#[tokio::test(flavor = "multi_thread")]
async fn new_places_the_groups_folder() {
    use tokio::io::AsyncBufReadExt;
    let home = tempfile::tempdir().unwrap();
    let mut new = tokio::process::Command::new(binary())
        .args(["new", "trip", "--as", "Sam"])
        .env_clear()
        .env("HOME", home.path())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut out = tokio::io::BufReader::new(new.stdout.take().unwrap()).lines();
    let mut said = String::new();
    let printed = tokio::time::timeout(std::time::Duration::from_secs(60), async {
        while let Ok(Some(line)) = out.next_line().await {
            said.push_str(&line);
            said.push('\n');
            if line.starts_with("Leave this running") {
                return true;
            }
        }
        false
    })
    .await;
    eprintln!("{said}");
    assert_eq!(printed, Ok(true), "new printed all it says: {said}");
    let place = home.path().join("svrngs/trip");
    assert!(
        said.contains(&format!(
            "trip's folder is {}: what anyone in trip puts there reaches this computer",
            place.display()
        )),
        "{said}"
    );
    assert!(place.is_dir(), "{} not made", place.display());
    let api = std::fs::read_to_string(home.path().join(".svrngs/api")).unwrap();
    let token = std::fs::read_to_string(home.path().join(".svrngs/token")).unwrap();
    let (_, groups) = svrngs_node::api::asked(&api, "/v1/groups", &token, None)
        .await
        .unwrap();
    let groups: serde_json::Value = serde_json::from_slice(&groups).unwrap();
    assert_eq!(
        groups["groups"][0]["folders"],
        serde_json::json!([place]),
        "{groups:#}"
    );
    new.kill().await.unwrap();
}

/// `svrngs join --no-run` puts the group's folder at `~/svrngs/<group>` and `/v1/groups` names it; file arrival is
/// measured in demo/runs/onboarding/.
#[tokio::test(flavor = "multi_thread")]
async fn joining_places_the_groups_folder() {
    let (_relay, _, _dir, sam) = common::sams_computer(2).await;
    let (_, printed) = made::new_group(
        &sam,
        Name::parse("trip").unwrap(),
        Name::parse("Sam").unwrap(),
        None,
        &[],
    )
    .await
    .expect("Sam makes trip");

    let home = tempfile::tempdir().unwrap();
    let svrngs = |args: &[&str]| {
        let mut c = tokio::process::Command::new(binary());
        c.args(args)
            .env_clear()
            .env("HOME", home.path())
            .env("USER", "Alex")
            .kill_on_drop(true);
        c
    };
    let joined = svrngs(&["join", &printed.client, "--no-run"])
        .output()
        .await
        .unwrap();
    let said = String::from_utf8_lossy(&joined.stdout);
    eprintln!("{said}{}", String::from_utf8_lossy(&joined.stderr));
    assert!(joined.status.success());
    let place = home.path().join("svrngs/trip");
    assert!(
        said.contains(&format!(
            "trip's folder is {}: what anyone in trip puts there reaches this computer",
            place.display()
        )),
        "{said}"
    );
    assert!(place.is_dir(), "{} not made", place.display());

    let mut running = svrngs(&[]).spawn().unwrap();
    let groups = tokio::time::timeout(common::timing::HANG_GUARD, async {
        loop {
            let api = std::fs::read_to_string(home.path().join(".svrngs/api")).unwrap_or_default();
            let token =
                std::fs::read_to_string(home.path().join(".svrngs/token")).unwrap_or_default();
            let asked = svrngs_node::api::asked(&api, "/v1/groups", &token, None).await;
            if let Ok((_, answer)) = asked {
                break serde_json::from_slice::<serde_json::Value>(&answer).unwrap();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("svrngs answers at the API it wrote, within the hang guard");
    eprintln!("/v1/groups: {groups}");
    assert_eq!(
        groups["groups"][0]["folders"],
        serde_json::json!([place]),
        "{groups:#}"
    );
    running.kill().await.unwrap();
    sam.endpoint().close().await;
}

// install.sh's own claims with no listener: it fetches only by `curl -fsSL` (web/install.sh:90, 98), so a stub answers;
// svrngs is a no-node stand-in.

/// The page these lines name. Never resolved: the `curl` stub answers it.
const PAGE: &str = "http://127.0.0.1:4000/";
const PUBLISHER: &str = "https://github.com/alexsbryan/svrngs/releases/latest/download/";

#[cfg(unix)]
fn executable(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

fn publisher_key(stubs: &Path, accepted: bool) {
    let fingerprint = if accepted {
        "46B4D67C5E6621093BB1AB2B057BF9082AA03CFB"
    } else {
        "0000000000000000000000000000000000000000"
    };
    executable(&stubs.join("gpg"), &format!("#!/bin/sh\ncase \" $* \" in *' --verify '*) echo '[GNUPG:] VALIDSIG {fingerprint}' ;; esac\n"));
    // A stand-in for the checker install.sh takes first: accepts the manifest or refuses it as ssh-keygen does; says it
    // verifies, as OpenSSH 8.1+ does.
    let verdict = if accepted { 0 } else { 255 };
    executable(
        &stubs.join("ssh-keygen"),
        &format!("#!/bin/sh\n[ \"$1\" != '-?' ] || {{ echo 'ssh-keygen -Y verify' >&2; exit 1; }}\nexit {verdict}\n"),
    );
}

/// An `ssh-keygen` from before OpenSSH 8.1, with no `-Y`: whatever it is asked, it prints usage and fails.
const OLD_SSH_KEYGEN: &str = "#!/bin/sh\necho 'usage: ssh-keygen [-q] [-b bits] [-t dsa | ecdsa | ed25519 | rsa] [-f output_keyfile]' >&2\nexit 1\n";

/// svrngs's stand-in: run bare it waits to be stopped; `open` writes svrngs's api file and says what svrngs says;
/// anything else is refused.
const STAND_IN: &str = r#"#!/bin/sh
case "${1:-}" in
  "") exec sleep 600 ;;
  open) printf 'http://127.0.0.1:4000' >"$SVRNGS_DIR/api" && echo "Your home page is open in your browser." ;;
  *) echo "svrngs: the stand-in does not $1" >&2; exit 1 ;;
esac
"#;

/// The site of [`site`], its svrngs [`STAND_IN`].
fn stand_in_site(sums: Option<&str>) -> tempfile::TempDir {
    site_of(Some(STAND_IN), sums)
}

/// The line run in `home` with stubs and a `curl` serving [`PAGE`] from `site`, logged to `stubs/fetched`: 22 for a
/// missing file, 6 for other hosts.
fn line(
    site: &Path,
    link: &str,
    more: &str,
    home: &Path,
    uname: Option<&str>,
    shell: Option<&str>,
) -> Output {
    line_on(site, link, more, home, (uname, shell), None)
}

/// [`line`] with `tools` after the stubs on `PATH` in place of this computer's folders, and no checker stand-in:
/// `tools` ([`stock`]) checks the release.
#[cfg(unix)]
fn line_on(
    site: &Path,
    link: &str,
    more: &str,
    home: &Path,
    (uname, shell): (Option<&str>, Option<&str>),
    tools: Option<&Path>,
) -> Output {
    let stubs = stubs(home, uname);
    let curl = format!(
        r#"#!/bin/sh
url="" out=""
while [ $# -gt 0 ]; do
  case "$1" in -o) out="$2"; shift 2 ;; -*) shift ;; *) url="$1"; shift ;; esac
done
echo "$url" >>"$HOME/stubs/fetched"
case "$url" in
    {PAGE}*) file="{0}/${{url#{PAGE}}}" ;;
    {PUBLISHER}*) file="{0}/get/${{url#{PUBLISHER}}}" ;;
    *) exit 6 ;;
esac
[ -f "$file" ] || exit 22
if [ -n "$out" ]; then cp "$file" "$out"; else cat "$file"; fi
"#,
        site.display()
    );
    std::fs::write(stubs.join("curl"), curl).unwrap();
    let exec = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(stubs.join("curl"), exec).unwrap();
    let line = format!("curl -fsSL {PAGE}install.sh | sh -s -- '{link}'{more}");
    let own = "/usr/bin:/bin:/usr/sbin:/sbin".to_string();
    let after = tools.map_or(own, |t| t.display().to_string());
    let path = format!("{}:{after}", stubs.display());
    let mut sh = std::process::Command::new("/bin/sh");
    sh.args(["-c", &line])
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .env("USER", "Alex");
    if tools.is_none() && !stubs.join("gpg").exists() {
        publisher_key(&stubs, true);
    }
    if let Some(shell) = shell {
        sh.env("SHELL", shell);
    }
    let out = sh.output().unwrap();
    eprintln!(
        "--- the line, in {}:\n{}{}",
        home.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

#[test]
fn install_sh_refuses_a_tarball_off_its_sum_by_name() {
    let wrong = format!("{}  {}\n", "0".repeat(64), tarball());
    let site = stand_in_site(Some(&wrong));
    let home = tempfile::tempdir().unwrap();
    let out = line(
        site.path(),
        &format!("{PAGE}#x"),
        "",
        home.path(),
        None,
        None,
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains(&format!(
            "{} is not the one the release lists, so it was refused",
            tarball()
        )),
        "{err}"
    );
    assert!(
        !home.path().join(".local/bin/svrngs").exists(),
        "installed anyway"
    );
}

/// Refused before any fetch: the line's own install.sh is the one url asked.
#[test]
fn install_sh_refuses_a_platform_svrngs_is_not_built_for_before_any_fetch() {
    let site = stand_in_site(None);
    let home = tempfile::tempdir().unwrap();
    let link = format!("{PAGE}#x");
    let out = line(
        site.path(),
        &link,
        "",
        home.path(),
        Some("FreeBSD riscv64"),
        None,
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains("svrngs runs on Mac and Linux computers, Intel or ARM; this one is FreeBSD on riscv64, so nothing was installed."),
        "{err}"
    );
    assert!(!home.path().join(".local/bin/svrngs").exists());
    let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
    assert_eq!(fetched, format!("{PAGE}install.sh\n"));
}

/// A refused `svrngs open` is said at once in svrngs's own words, never retried for 30 s and called a start that did
/// not come.
#[test]
fn install_sh_says_a_refused_open_in_svrngs_s_words() {
    let opens = "open) printf 'http://127.0.0.1:4000' >\"$SVRNGS_DIR/api\" && echo \"Your home page is open in your browser.\" ;;";
    let refuses =
        "open) echo 'svrngs: your home page was not opened: the stand-in refuses' >&2; exit 1 ;;";
    assert!(STAND_IN.contains(opens));
    let site = site_of(Some(&STAND_IN.replace(opens, refuses)), None);
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    let out = line(site.path(), PAGE, "", home.path(), None, None);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    let words = "svrngs: your home page was not opened: the stand-in refuses";
    assert!(err.contains(words), "not said: {words}\n{err}");
    assert!(!err.contains("did not start"), "{err}");
}

/// A tarball in `dir`: a release someone checked, as they give it to the line.
fn checked(dir: &Path, program: &str, members: &[(&str, &str)]) -> PathBuf {
    let made = dir.join(program);
    std::fs::create_dir_all(&made).unwrap();
    for (name, script) in members {
        std::fs::write(made.join(name), script).unwrap();
    }
    let tarball = dir.join(format!("checked {program}.tar.gz"));
    let tar = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&tarball)
        .arg("-C")
        .arg(&made)
        .args(members.iter().map(|(name, _)| name))
        .status();
    assert!(tar.unwrap().success());
    tarball
}

/// `file`'s SHA-256, as install.sh keeps it in the release record.
fn sum_of(file: &Path) -> String {
    let bytes = std::fs::read(file).unwrap();
    hex::encode(ring::digest::digest(&ring::digest::SHA256, &bytes))
}

#[test]
fn default_install_takes_the_installer_and_archive_from_the_publisher_manifest() {
    let site = stand_in_site(None);
    let archive = tarball();
    for accepted in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        publisher_key(&stubs(home.path(), None), accepted);
        let out = line(site.path(), PAGE, "", home.path(), None, None);
        assert_eq!(out.status.success(), accepted, "{out:?}");
        if !accepted {
            assert!(String::from_utf8_lossy(&out.stderr)
                .contains("not signed by the svrngs release key"));
        }
        let bin = home.path().join(".local/bin");
        assert_eq!(bin.join("svrngs").is_file(), accepted);
        assert!(!bin.join("svrngs-keeper").exists());
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(
            fetched
                .lines()
                .skip(1)
                .all(|url| url.starts_with(PUBLISHER)),
            "{fetched}"
        );
        assert_eq!(fetched.contains(&format!("{PUBLISHER}{archive}")), accepted);
    }
}

/// What a target system ships: links in `dir` to this computer's programs but `without`, so a test says which checker a
/// newcomer's computer has.
#[cfg(unix)]
fn stock(dir: &Path, without: &[&str]) {
    for folder in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
        for tool in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = tool.file_name();
            if !without.iter().any(|w| *w == name) && !dir.join(&name).exists() {
                std::os::unix::fs::symlink(tool.path(), dir.join(&name)).unwrap();
            }
        }
    }
}

/// `ssh-keygen <args>`, this computer's own, with `input` on its stdin:
/// what it wrote.
fn ssh_keygen(args: &[&str], input: &[u8]) -> Output {
    use std::io::Write;
    let mut run = std::process::Command::new("ssh-keygen")
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    run.stdin.take().unwrap().write_all(input).unwrap();
    run.wait_with_output().unwrap()
}

/// The pinned line of install.sh that names the release key to ssh-keygen.
fn pinned(installer: &str) -> &str {
    let line = installer
        .lines()
        .find(|l| l.contains("echo 'svrngs-release ssh-ed25519 "));
    let line = line.expect("install.sh pins the release key for ssh-keygen");
    line.split('\'').nth(1).unwrap()
}

/// The line installs with stock tools and no GnuPG, checking with the system's `ssh-keygen` against install.sh's pinned
/// key (operator, 2026-11-29).
#[test]
fn the_line_checks_a_release_with_the_system_s_ssh_keygen_and_no_gpg() {
    let can_sign = std::process::Command::new("ssh-keygen").arg("-?").output();
    if can_sign.is_err() {
        unjudged::never_ran("install.rs: this computer has no ssh-keygen to sign a test release with; install OpenSSH's client (the gate image carries it)");
        return;
    }
    let keys = tempfile::tempdir().unwrap();
    let key = keys.path().join("key");
    let key = key.to_str().unwrap();
    let made = ssh_keygen(&["-q", "-t", "ed25519", "-N", "", "-f", key], b"");
    assert!(made.status.success(), "{made:?}");
    let public = std::fs::read_to_string(format!("{key}.pub")).unwrap();
    let public: Vec<&str> = public.split(' ').take(2).collect();
    let tools = tempfile::tempdir().unwrap();
    stock(tools.path(), &["gpg", "gpg2"]);
    assert!(!tools.path().join("gpg").exists());

    let shipped = std::fs::read_to_string(harness::repo().join("web/install.sh")).unwrap();
    let theirs = pinned(&shipped).to_string();
    let ours = format!("svrngs-release {}", public.join(" "));
    // Each case: whose key the installer pins, what the signature is
    // over (none for a release with no such file), and why it is refused.
    let cases = [
        (&ours, Some(""), None),
        (
            &ours,
            Some("changed\n"),
            Some("not signed by the svrngs release key"),
        ),
        (&ours, None, Some("Could not download SHA256SUMS.sshsig")),
        (
            &theirs,
            Some(""),
            Some("not signed by the svrngs release key"),
        ),
    ];
    for (pin, over, refused) in cases {
        let site = stand_in_site(None);
        let installer = shipped.replace(&theirs, pin);
        std::fs::write(site.path().join("install.sh"), installer).unwrap();
        let get = site.path().join("get");
        std::fs::remove_file(get.join("SHA256SUMS.sshsig")).unwrap();
        if let Some(more) = over {
            let mut sums = std::fs::read(get.join("SHA256SUMS")).unwrap();
            sums.extend(more.as_bytes());
            let signed = ssh_keygen(&["-Y", "sign", "-f", key, "-n", "svrngs-release"], &sums);
            assert!(signed.status.success(), "{signed:?}");
            std::fs::write(get.join("SHA256SUMS.sshsig"), signed.stdout).unwrap();
        }
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let out = line_on(
            site.path(),
            PAGE,
            "",
            home.path(),
            (None, None),
            Some(tools.path()),
        );
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(
            out.status.success(),
            refused.is_none(),
            "{pin} {over:?}: {out:?}"
        );
        let installed = home.path().join(".local/bin/svrngs").is_file();
        assert_eq!(installed, refused.is_none(), "{pin} {over:?}");
        let keeper = home.path().join(".local/bin/svrngs-keeper");
        assert!(!keeper.exists(), "{pin} {over:?}");
        if let Some(why) = refused {
            assert!(said.contains(why), "{pin} {over:?}: {said}");
        }
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(
            !fetched.contains(".asc") && !fetched.contains("SHA256SUMS.sig"),
            "{fetched}"
        );
    }
}

/// With no `ssh-keygen` the line checks with `gpg`; with neither it fetches and installs nothing and says what to
/// install.
#[test]
fn the_line_checks_with_gpg_where_there_is_no_ssh_keygen_and_refuses_with_neither() {
    let site = stand_in_site(None);
    for gpg in [true, false] {
        let tools = tempfile::tempdir().unwrap();
        stock(tools.path(), &["ssh-keygen", "gpg", "gpg2"]);
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        if gpg {
            publisher_key(&stubs(home.path(), None), true);
            std::fs::remove_file(home.path().join("stubs/ssh-keygen")).unwrap();
        }
        let out = line_on(
            site.path(),
            PAGE,
            "",
            home.path(),
            (None, None),
            Some(tools.path()),
        );
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.success(), gpg, "{out:?}");
        assert_eq!(home.path().join(".local/bin/svrngs").is_file(), gpg);
        assert!(!home.path().join(".local/bin/svrngs-keeper").exists());
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(!fetched.contains("sshsig"), "{fetched}");
        assert_eq!(fetched.contains("SHA256SUMS.sig"), gpg, "{fetched}");
        if !gpg {
            let why = NEITHER;
            assert!(said.contains(why), "{said}");
            assert_eq!(fetched.lines().count(), 1, "{fetched}");
        }
    }
}

/// What the line says where nothing on the computer can check a release.
const NEITHER: &str = "svrngs checks a release before it installs it, with ssh-keygen from OpenSSH 8.1 or later, or with gpg, and this computer has neither. Install or update OpenSSH, then run this line again: on Debian or Ubuntu, sudo apt install openssh-client";

/// An `ssh-keygen` too old to verify (pre-OpenSSH 8.1) is passed over for `gpg`, never read as a bad signature; with no
/// `gpg` either, it refuses.
#[test]
fn the_line_checks_with_gpg_where_ssh_keygen_is_too_old_to_verify() {
    let site = stand_in_site(None);
    for gpg in [true, false] {
        let tools = tempfile::tempdir().unwrap();
        stock(tools.path(), &["ssh-keygen", "gpg", "gpg2"]);
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let stubs = stubs(home.path(), None);
        if gpg {
            publisher_key(&stubs, true);
        }
        executable(&stubs.join("ssh-keygen"), OLD_SSH_KEYGEN);
        let out = line_on(
            site.path(),
            PAGE,
            "",
            home.path(),
            (None, None),
            Some(tools.path()),
        );
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.success(), gpg, "{out:?}");
        assert_eq!(home.path().join(".local/bin/svrngs").is_file(), gpg);
        assert!(!home.path().join(".local/bin/svrngs-keeper").exists());
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(!fetched.contains("sshsig"), "{fetched}");
        assert_eq!(fetched.contains("SHA256SUMS.sig"), gpg, "{fetched}");
        if !gpg {
            assert!(said.contains(NEITHER), "{said}");
            assert_eq!(fetched.lines().count(), 1, "{fetched}");
        }
    }
}

/// With `--archive`, the given svrngs is installed byte for byte and the page only joins; nothing under `get/` fetched
/// (MARKETPLACE_REVIEW_SVRNGS.md §1).
#[test]
fn install_sh_installs_the_archive_it_is_given_and_never_the_page_s() {
    let site = site_of(Some(&format!("{STAND_IN}# the page's\n")), None);
    let given = tempfile::tempdir().unwrap();
    let ours = format!("{STAND_IN}# the release you checked\n");
    let archive = checked(given.path(), "svrngs", &[("svrngs", &ours)]);
    let a = archive.display();
    let after = format!(" --archive '{a}' --give");
    // Before the link, as a caller that checked the release writes it.
    let before = format!(" '{a}' '{PAGE}'");
    for (link, more, gave) in [(PAGE, after.as_str(), true), ("--archive", &before, false)] {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let out = line(site.path(), link, more, home.path(), None, None);
        let said = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{more}: {said}{err}");
        let bin = home.path().join(".local/bin");
        assert_eq!(std::fs::read_to_string(bin.join("svrngs")).unwrap(), ours);
        assert!(!bin.join("svrngs-keeper").exists(), "{more}: {said}");
        let used = format!("Using svrngs from {a}, the file you gave, in place of the page's.");
        assert!(said.contains(&used), "not said: {used}\n{said}");
        assert!(!bin.join("give").exists(), "{more}: {said}");
        assert_eq!(said.contains(LEND_FROM_HERE), gave, "{more}: {said}");
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert_eq!(
            fetched,
            format!("{PAGE}install.sh\n"),
            "the page's get/ asked"
        );
        let data = home.path().join(".svrngs");
        let release = std::fs::read_to_string(data.join(RELEASE_FILE)).unwrap();
        assert_eq!(
            release,
            sum_of(&archive),
            "the release kept is the file given"
        );
        let origin = std::fs::read_to_string(data.join(ORIGIN_FILE)).unwrap();
        assert_eq!(origin, PAGE, "the page is still kept, for links");
    }

    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    let out = line(site.path(), PAGE, "", home.path(), None, None);
    assert!(out.status.success(), "{out:?}");
    let installed = home.path().join(".local/bin/svrngs");
    assert!(std::fs::read_to_string(installed)
        .unwrap()
        .ends_with("# the page's\n"));
    let sums = std::fs::read_to_string(site.path().join("get/SHA256SUMS")).unwrap();
    let release = std::fs::read_to_string(home.path().join(".svrngs").join(RELEASE_FILE));
    assert!(
        sums.starts_with(&release.unwrap()),
        "the page's sum kept: {sums}"
    );
    let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
    assert!(
        fetched.contains(&format!("{PUBLISHER}SHA256SUMS")),
        "{fetched}"
    );
}

/// An archive the line can't use (missing, no file given, no svrngs in it, `--give-archive`) is refused before anything
/// is fetched or installed.
#[test]
fn install_sh_refuses_an_archive_it_cannot_use_and_installs_nothing() {
    let site = stand_in_site(None);
    let given = tempfile::tempdir().unwrap();
    let junk = given.path().join("junk.tar.gz");
    std::fs::write(&junk, "not a tarball").unwrap();
    let give = checked(given.path(), "give", &[("give", "#!/bin/sh\n")]);
    // A tarball holding another program and no svrngs.
    let missing_svrngs = checked(given.path(), "svrngs", &[("svrngs-keeper", STAND_IN)]);
    let gone = given.path().join("gone.tar.gz");
    let refusals = [
        (format!(" --archive '{}'", gone.display()), format!("{} is not a file you can read, so nothing was installed: give --archive the release you checked.", gone.display())),
        (" --archive".into(), "--archive wants the file of the release you checked, as svrngs-linux-x86_64.tar.gz is.".into()),
        (format!(" --archive '{}'", junk.display()), format!("{} must hold svrngs. Nothing was installed.", junk.display())),
        (format!(" --archive '{}'", missing_svrngs.display()), format!("{} must hold svrngs. Nothing was installed.", missing_svrngs.display())),
        (format!(" --give --give-archive '{}'", give.display()), "Give is part of svrngs now, so there is no Give archive to install: run the line again without --give-archive and its file.".into()),
    ];
    for (more, words) in refusals {
        let home = tempfile::tempdir().unwrap();
        let out = line(site.path(), PAGE, &more, home.path(), None, None);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{more}: {err}");
        assert!(err.contains(&words), "{more}: not said: {words}\n{err}");
        assert!(
            !home.path().join(".local/bin/svrngs").exists(),
            "{more}: installed anyway"
        );
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(
            !fetched.contains("get/"),
            "{more}: the page's get/ asked: {fetched}"
        );
    }
}

/// `--relay <name> --open` on macOS: a LaunchAgent of its own running
/// `svrngs relay <name> --open`, bootstrapped once, svrngs's own untouched.
#[cfg(target_os = "macos")]
#[test]
fn install_sh_keeps_a_relay_running_beside_svrngs_on_a_mac() {
    let site = stand_in_site(None);
    let home = tempfile::tempdir().unwrap();
    let more = " --relay relay.example.org --open";
    let out = line(site.path(), PAGE, more, home.path(), None, None);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bin = home.path().join(".local/bin");
    assert!(
        said.contains(&format!("Installed svrngs in {}.", bin.display())),
        "{said}"
    );
    assert!(
        said.contains("svrngs-relay runs now, and whenever you log in"),
        "{said}"
    );
    assert!(!said.contains("You're in"), "a relay joins nothing: {said}");
    let agents = home.path().join("Library/LaunchAgents");
    let plist = std::fs::read_to_string(agents.join("sh.svrnme.svrngs.relay.plist")).unwrap();
    let run = format!(
        "<array><string>{}/svrngs</string><string>relay</string><string>relay.example.org</string><string>--open</string></array>",
        bin.display()
    );
    assert!(plist.contains(&run), "{plist}");
    assert!(plist.contains("svrngs-relay.log"), "{plist}");
    assert!(
        !agents.join("sh.svrnme.svrngs.plist").exists(),
        "svrngs's own agent is not touched"
    );
    let launched = std::fs::read_to_string(home.path().join("stubs/said")).unwrap();
    assert_eq!(
        launched.matches("launchctl bootstrap").count(),
        1,
        "{launched}"
    );
}

/// `--relay` on Linux: the system unit printed, none installed, nothing
/// asked of systemd; `--as` beside it refused.
#[test]
fn install_sh_prints_a_relay_s_system_unit_on_linux_and_installs_none() {
    let site = stand_in_site(None);
    as_linux(site.path());
    let home = tempfile::tempdir().unwrap();
    let linux = Some("Linux x86_64");
    let more = " --relay relay.example.org";
    let out = line(site.path(), PAGE, more, home.path(), linux, None);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bin = home.path().join(".local/bin");
    for line in [
        "As root, put this in /etc/systemd/system/svrngs-relay.service, then run systemctl enable --now svrngs-relay:".to_string(),
        format!("ExecStart={}/svrngs relay relay.example.org", bin.display()),
        "AmbientCapabilities=CAP_NET_BIND_SERVICE".to_string(),
        "WantedBy=multi-user.target".to_string(),
    ] {
        assert!(said.contains(&line), "not said: {line}\n{said}");
    }
    assert!(
        !home.path().join("stubs/said").exists(),
        "nothing asked of systemd"
    );
    assert!(
        !home.path().join(".config/systemd").exists(),
        "no unit installed"
    );

    let more = " --relay relay.example.org --as x";
    let wrong = line(site.path(), PAGE, more, home.path(), linux, None);
    let err = String::from_utf8_lossy(&wrong.stderr);
    assert_eq!(wrong.status.code(), Some(1), "{err}");
    assert!(
        err.contains("a relay takes --open and nothing else, not --as."),
        "{err}"
    );
}

/// install.sh puts svrngs on the login shell's PATH once: `~/.zshrc`; `~/.bashrc` on Linux, `~/.bash_profile` on macOS;
/// what was there kept.
#[test]
fn install_sh_puts_svrngs_on_the_login_shell_s_path_once() {
    let site = stand_in_site(None);
    as_linux(site.path());
    let mac = cfg!(target_os = "macos");
    let mut runs = vec![("/bin/bash", Some("Linux x86_64"), ".bashrc")];
    if mac {
        runs.push(("/bin/zsh", None, ".zshrc"));
        runs.push(("/bin/bash", None, ".bash_profile"));
    } else {
        runs.push(("/usr/bin/zsh", Some("Linux x86_64"), ".zshrc"));
    }
    for (shell, uname, file) in runs {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let profile = home.path().join(file);
        std::fs::write(&profile, "alias ll='ls -l'\n").unwrap();
        let bin = home.path().join(".local/bin");
        let export = format!("export PATH=\"{}:$PATH\"", bin.display());
        let first = line(site.path(), PAGE, "", home.path(), uname, Some(shell));
        let said = String::from_utf8_lossy(&first.stdout);
        assert!(first.status.success(), "{shell} {uname:?}: {said}");
        let added = format!(
            "Added {} to where your terminal looks for programs, in {}. Open a new terminal window, and svrngs runs there by name.",
            bin.display(),
            profile.display()
        );
        assert!(
            said.contains(&added),
            "{shell} {uname:?}: not said: {added}\n{said}"
        );
        let again = line(site.path(), PAGE, "", home.path(), uname, Some(shell));
        let said = String::from_utf8_lossy(&again.stdout);
        assert!(again.status.success(), "{shell} {uname:?}: {said}");
        let there = format!(
            "{} already adds {} to where your terminal looks for programs. Open a new terminal window, and svrngs runs there by name.",
            profile.display(),
            bin.display()
        );
        assert!(
            said.contains(&there),
            "{shell} {uname:?}: not said: {there}\n{said}"
        );
        let held = std::fs::read_to_string(&profile).unwrap();
        assert!(held.starts_with("alias ll='ls -l'\n"), "{held}");
        assert_eq!(
            held.matches(&export).count(),
            1,
            "{shell} {uname:?}: {held}"
        );
    }
}

/// What the line says to `--give`, the line an old Give page gives.
const LEND_FROM_HERE: &str = "Give is part of svrngs now. To keep apps your groups give you, switch on Lend from this computer on your home page.";

/// An old Give page's line (`--give`) installs svrngs alone, since svrngs keeps Give's apps, and says where lending is
/// switched on. Plant: Give download.
#[test]
fn install_sh_given_give_installs_svrngs_alone_and_says_where_lending_is() {
    let site = stand_in_site(None);
    as_linux(site.path());
    let mac = cfg!(target_os = "macos").then_some(None);
    for uname in mac.into_iter().chain([Some("Linux x86_64")]) {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let bin = home.path().join(".local/bin");
        let agent = match uname {
            None => home
                .path()
                .join("Library/LaunchAgents/sh.svrnme.give.plist"),
            Some(_) => home.path().join(".config/systemd/user/give.service"),
        };
        for more in ["", " --give"] {
            let out = line(site.path(), PAGE, more, home.path(), uname, None);
            let said = String::from_utf8_lossy(&out.stdout);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{uname:?} {more}: {said}{err}");
            assert!(bin.join("svrngs").is_file(), "{uname:?} {more}: {said}");
            assert!(!bin.join("give").exists(), "{uname:?} {more}: {said}");
            assert!(!agent.exists(), "{uname:?} {more}: Give kept: {said}");
            let told = said.contains(LEND_FROM_HERE);
            assert_eq!(told, !more.is_empty(), "{uname:?} {more}: {said}");
        }
        let fetched = std::fs::read_to_string(home.path().join("stubs/fetched")).unwrap();
        assert!(!fetched.contains("give-"), "{uname:?}: {fetched}");
    }
}

/// `--uninstall` removes what the line put here and keeps the data dir and PATH line, each said; trailing arguments are
/// refused first. Plant: 94413a92.
#[test]
fn install_sh_uninstalls_what_it_put_here_and_keeps_the_data() {
    let site = stand_in_site(None);
    as_linux(site.path());
    let mac = cfg!(target_os = "macos").then_some(None);
    for uname in mac.into_iter().chain([Some("Linux x86_64")]) {
        let home = tempfile::tempdir().unwrap();
        let _started = Started(home.path().to_path_buf());
        let h = home.path();
        let zsh = Some("/bin/zsh");
        let installed = line(site.path(), PAGE, "", h, uname, zsh);
        let err = String::from_utf8_lossy(&installed.stderr);
        assert!(installed.status.success(), "{uname:?}: {err}");
        // What svrngs puts here itself, put here for the stand-in.
        kept_at_login(h, uname.is_some());
        let bin = h.join(".local/bin");
        let (agents, opener) = match uname {
            None => (
                h.join("Library/LaunchAgents"),
                h.join("Applications/svrngs.app"),
            ),
            Some(_) => (
                h.join(".config/systemd/user"),
                h.join(".local/share/applications/svrngs.desktop"),
            ),
        };
        let kept: Vec<PathBuf> = match uname {
            None => vec![
                agents.join("sh.svrnme.svrngs.plist"),
                agents.join("sh.svrnme.give.plist"),
            ],
            Some(_) => vec![agents.join("svrngs.service"), agents.join("give.service")],
        };
        // svrngs-keeper and Give's program and agent, which only an earlier release's line put here: --uninstall still
        // removes them.
        let old_keeper = bin.join("svrngs-keeper");
        assert!(
            !old_keeper.exists(),
            "{uname:?}: the line put svrngs-keeper"
        );
        for old in [&old_keeper, &bin.join("give"), &kept[1]] {
            std::fs::write(old, "#!/bin/sh\nexit 0\n").unwrap();
        }
        let placed: Vec<PathBuf> = (kept.into_iter())
            .chain([
                bin.join("svrngs"),
                old_keeper,
                bin.join("give"),
                opener.clone(),
            ])
            .collect();
        std::fs::create_dir_all(opener.parent().unwrap()).unwrap();
        match uname {
            None => std::fs::create_dir(&opener).unwrap(),
            Some(_) => std::fs::write(&opener, "[Desktop Entry]\n").unwrap(),
        }
        for p in &placed {
            assert!(p.exists(), "{uname:?}: not installed: {}", p.display());
        }
        assert!(h.join(".svrngs").join(RELEASE_FILE).exists(), "{uname:?}");

        for (more, words) in [
            (" --give", "--uninstall takes nothing after it, not --give."),
            (
                " --archive svrngs-linux-x86_64.tar.gz",
                "--uninstall installs nothing, so it takes no --archive.",
            ),
        ] {
            let more = line(site.path(), "--uninstall", more, h, uname, zsh);
            let err = String::from_utf8_lossy(&more.stderr);
            assert_eq!(more.status.code(), Some(1), "{uname:?}: {err}");
            assert!(err.contains(words), "{err}");
            for p in &placed {
                assert!(p.exists(), "{uname:?}: taken by a refusal: {}", p.display());
            }
        }

        let fetched = h.join("stubs/fetched");
        let before = std::fs::read_to_string(&fetched).unwrap();
        let out = line(site.path(), "--uninstall", "", h, uname, zsh);
        let said = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{uname:?}: {said}{err}");
        let stop = "To stop an app, open your home page and choose Stop before uninstalling.";
        let (while_installed, after_remove) = said.split_once("Stopped svrngs,").unwrap();
        assert!(while_installed.contains(stop), "{said}");
        assert!(!after_remove.contains("choose Stop"), "{said}");
        assert!(!said.contains("svrngs-keeper"), "{said}");
        for p in &placed {
            assert!(!p.exists(), "{uname:?}: left: {}", p.display());
        }
        assert!(
            !h.join("stubs/pid").exists(),
            "{uname:?}: svrngs still runs"
        );
        let data = h.join(".svrngs");
        assert!(data.join(ORIGIN_FILE).exists(), "{uname:?}: data taken");
        // No longer installed, so a svrngs run by hand over the data kept
        // is not taken for the line's, and keeps nothing at login.
        assert!(!data.join(RELEASE_FILE).exists(), "{uname:?}: its record");
        for words in [
            "Stopped svrngs, and took it off what runs when you log in".to_string(),
            "Stopped give, and took it off what runs when you log in".into(),
            format!("Removed svrngs from {}.", bin.display()),
            format!("Removed give from {}.", bin.display()),
            "Uninstalling svrngs does not stop your apps or remove their setup or files.".into(),
            "Native apps may still start.".into(),
            "Managed Linux containers need svrngs installed to start and stop.".into(),
            "If you've already uninstalled, reinstall svrngs to manage your apps again.".into(),
            format!("Removed the svrngs opener, {}.", opener.display()),
            format!(".zshrc still adds {}", bin.display()),
            format!("Kept {}: your key and your groups' copies.", data.display()),
            "svrngs is uninstalled.".into(),
        ] {
            assert!(
                said.contains(&words),
                "{uname:?}, not said: {words}\n{said}"
            );
        }
        let now = std::fs::read_to_string(&fetched).unwrap();
        assert_eq!(&now[before.len()..], format!("{PAGE}install.sh\n"));
        if uname.is_some() {
            let asked = std::fs::read_to_string(h.join("stubs/said")).unwrap();
            for unit in ["svrngs", "give"] {
                let disabled = format!("systemctl --user disable --quiet {unit}.service");
                assert!(asked.contains(&disabled), "{asked}");
            }
        }

        let again = line(site.path(), "--uninstall", "", h, uname, zsh);
        let said = String::from_utf8_lossy(&again.stdout);
        assert!(again.status.success(), "{uname:?}: {said}");
        assert!(
            !said.contains("Removed") && !said.contains("Stopped"),
            "{said}"
        );
        assert!(said.contains("svrngs is uninstalled."), "{said}");
        assert!(!said.contains("choose Stop"), "{said}");
        assert!(
            said.contains("reinstall svrngs to manage your apps again."),
            "{said}"
        );
    }
}

/// This build's svrngs, as a person gets it: only it keeps itself running at login (cli.rs `restart`); the test binary
/// and stand-ins keep nothing.
const BUILT: &str = env!("CARGO_BIN_EXE_svrngs");

/// An unreadable key in `home`'s data dir, so this build's svrngs stops before meeting anyone: it would meet at
/// svrngs's own relay, off this computer.
fn starts_no_node(home: &Path) {
    std::fs::create_dir_all(home.join(".svrngs/identity")).unwrap();
}

/// What keeps svrngs at login in `home`, from its LaunchAgent or systemd unit: the program, data dir and `PATH`; and
/// what the opener runs.
fn kept_as(home: &Path) -> ([String; 3], String) {
    #[cfg(target_os = "macos")]
    let (kept, opener) = {
        let agent = home.join(format!("Library/LaunchAgents/{LOGIN_AGENT}.plist"));
        let agent: serde_json::Value = plist::from_file(agent).expect("a LaunchAgent");
        let vars = &agent["EnvironmentVariables"];
        // The program, by the line that runs it only while it is there.
        let run = agent["ProgramArguments"].as_array().unwrap();
        assert_eq!(run[..3], ["/bin/sh", "-c", WHILE_THERE], "{agent}");
        assert_eq!(run.len(), 4, "{agent}");
        assert_eq!(agent["Label"], LOGIN_AGENT, "{agent}");
        assert_eq!(agent["RunAtLoad"], true, "{agent}");
        let again = serde_json::json!({ "SuccessfulExit": false });
        assert_eq!(agent["KeepAlive"], again, "{agent}");
        let kept = [&run[3], &vars["SVRNGS_DIR"], &vars["PATH"]];
        let app = home.join("Applications/svrngs.app/Contents");
        assert!(app.join("Info.plist").is_file(), "the app's Info.plist");
        (
            kept.map(|k| k.as_str().unwrap().to_string()),
            app.join("MacOS/svrngs"),
        )
    };
    #[cfg(not(target_os = "macos"))]
    let (kept, opener) = {
        let unit = home.join(".config/systemd/user").join(LOGIN_UNIT);
        let unit = std::fs::read_to_string(unit).expect("a systemd unit");
        let line = |key: &str| {
            unit.lines()
                .find_map(|l| l.strip_prefix(key))
                .unwrap_or_default()
                .to_string()
        };
        assert!(
            unit.contains("Restart=on-failure\n") && unit.contains("WantedBy=default.target\n")
        );
        let kept = ["ExecStart=", "Environment=SVRNGS_DIR=", "Environment=PATH="].map(line);
        (kept, home.join(".local/share/applications/svrngs.desktop"))
    };
    (kept, std::fs::read_to_string(opener).expect("an opener"))
}

/// The line a LaunchAgent svrngs wrote runs by `/bin/sh -c`, its program
/// after it (login.rs `WHILE_THERE`).
#[cfg(target_os = "macos")]
const WHILE_THERE: &str = r#"[ -x "$0" ] || exit 0; exec "$0""#;

/// The opener in `home` for `program` over `dir`: macOS entry and src/opener.sh; Linux's menu entry with `TryExec`, so
/// it shows only while installed.
fn opens(program: &Path, dir: &Path, home: &Path) -> String {
    let (program, dir) = (program.display(), dir.display());
    let entry = svrngs::login::file(home);
    match cfg!(target_os = "macos") {
        true => format!(
            "#!/bin/sh\nrun=\"{program}\" dir=\"{dir}\" entry=\"{}\" label={LOGIN_AGENT}\n{}",
            entry.display(),
            include_str!("../src/opener.sh")
        ),
        false => format!("[Desktop Entry]\nType=Application\nName=svrngs\nTryExec={program}\nExec=env \"SVRNGS_DIR={dir}\" \"{program}\" open\n"),
    }
}

/// What launchd or systemd says, by the stubs, of an entry whose svrngs
/// is not running, as `svrngs` says it (login.rs `stopped`).
const ENTRY_STOPPED: &str = match cfg!(target_os = "macos") {
    true => "launchd says it is not running, its last exit code 1",
    false => "systemd says it is failed",
};

/// How this build's svrngs, started by hand over a key it cannot read,
/// ended: its own exit for what it could not judge.
const BY_HAND_STOPPED: &str = "exit status: 3";

/// What asks launchd or systemd to load svrngs's entry, so it runs now and
/// at each login, as the stubs keep it.
const LOADED: &str = match cfg!(target_os = "macos") {
    true => "launchctl bootstrap gui/",
    false => "systemctl --user enable --now svrngs.service",
};

/// The line's svrngs keeps itself at login and puts its opener in place; install.sh writes neither
/// (docs/DISTRIBUTION_SCOPE.md). Plant: `Installed::of`.
#[test]
fn the_line_s_svrngs_keeps_itself_at_login_and_puts_its_opener_in_place() {
    let site = site_from(|_| BUILT.into(), None);
    as_linux(site.path());
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    starts_no_node(home.path());
    let uname = cfg!(not(target_os = "macos")).then_some("Linux x86_64");
    let out = line(site.path(), PAGE, "", home.path(), uname, None);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    // svrngs's own wait is the line's: said as it goes, and why it ended.
    assert!(err.contains("svrngs is starting (0 s)."), "{err}");
    assert!(
        err.contains("svrngs couldn't start here: it stopped as it started"),
        "{err}"
    );
    let (bin, data) = (home.path().join(".local/bin"), home.path().join(".svrngs"));
    let (kept, opener) = kept_as(home.path());
    let text = |p: &Path| p.display().to_string();
    assert_eq!(kept[..2], [text(&bin.join("svrngs")), text(&data)]);
    assert!(
        kept[2].starts_with(&format!("{}:/opt/podman/bin:", bin.display())),
        "{kept:?}"
    );
    assert_eq!(opener, opens(&bin.join("svrngs"), &data, home.path()));
    let asked = std::fs::read_to_string(home.path().join("stubs/said")).unwrap();
    assert_eq!(asked.matches(LOADED).count(), 1, "{asked}");
}

/// This build's svrngs as a package manager installs it under `prefix`, `bin/svrngs` linking a versioned folder, with
/// Homebrew's marker if `marker`.
fn packaged(prefix: &Path, marker: bool) -> PathBuf {
    let version = prefix.join("Cellar/svrngs/1.15.0");
    for dir in [
        version.join("bin"),
        version.join("lib/svrngs"),
        prefix.join("bin"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::copy(BUILT, version.join("bin/svrngs")).unwrap();
    if marker {
        std::fs::write(
            version.join("lib/svrngs/updated-by"),
            "Update svrngs with its package.\n",
        )
        .unwrap();
    }
    std::os::unix::fs::symlink(version.join("lib"), prefix.join("lib")).unwrap();
    std::os::unix::fs::symlink(version.join("bin/svrngs"), prefix.join("bin/svrngs")).unwrap();
    prefix.join("bin/svrngs")
}

/// `svrngs open --print` in `home` as a first run off PATH, stubs first and no node started: what it said and what it
/// asked of launchd or systemd.
fn first_run(svrngs: &Path, home: &Path, stopped: &str) -> (String, String) {
    let stubs = stubs(home, None);
    starts_no_node(home);
    let bin = svrngs.parent().unwrap();
    let path = format!(
        "{}:{}:/usr/bin:/bin:/usr/sbin:/sbin",
        stubs.display(),
        bin.display()
    );
    let out = std::process::Command::new(svrngs)
        .args(["open", "--print"])
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let log = home.join(".svrngs/svrngs.log");
    let told = "svrngs is starting (0 s).";
    let why = format!(
        "svrngs: svrngs couldn't start here: it stopped as it started ({stopped}). {} ends:\n",
        log.display()
    );
    assert!(err.starts_with(told) && err.contains(&why), "{err}");
    let logged = std::fs::read_to_string(&log).unwrap_or_default();
    let last = logged.lines().last().unwrap_or_default();
    assert!(err.trim_end().ends_with(last), "the log's end: {err}");
    let asked = std::fs::read_to_string(stubs.join("said")).unwrap_or_default();
    (String::from_utf8_lossy(&out.stdout).into(), asked)
}

/// A package's svrngs keeps itself at login on first run, naming the program by its PATH link, never the versioned
/// file; run again it only starts it.
#[test]
fn a_package_s_svrngs_keeps_itself_at_login_the_first_time_it_runs() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), true);
    let (said, asked) = first_run(&svrngs, home.path(), ENTRY_STOPPED);
    let data = home.path().join(".svrngs");
    let (kept, opener) = kept_as(home.path());
    let text = |p: &Path| p.display().to_string();
    let fixed = "/opt/podman/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";
    let path = format!("{}:{fixed}", prefix.path().join("bin").display());
    assert_eq!(kept, [text(&svrngs), text(&data), path]);
    assert_eq!(opener, opens(&svrngs, &data, home.path()));
    assert_eq!(asked.matches(LOADED).count(), 1, "{asked}");
    let entry = svrngs::login::file(home.path());
    let menu = match cfg!(target_os = "macos") {
        true => "Applications",
        false => "applications menu",
    };
    let words = format!(
        "svrngs runs now, and whenever you log in ({}).\nTo open your home page again, open svrngs from your {menu}.\n",
        entry.display()
    );
    assert_eq!(said, words);

    let wrote = std::fs::read(&entry).unwrap();
    let (said, asked) = first_run(&svrngs, home.path(), ENTRY_STOPPED);
    // Its own entry asked to start it: launchd by a kickstart, systemd by
    // the same ask as the first run's, so twice by now.
    let kickstart = format!("launchctl kickstart gui/{}/{LOGIN_AGENT}\n", uid());
    let started = match cfg!(target_os = "macos") {
        true => asked.contains(&kickstart),
        false => asked.matches(LOADED).count() == 2,
    };
    assert!(started, "its own entry asked to start it: {asked}");
    assert_eq!(said, "", "nothing more to say");
    assert_eq!(std::fs::read(&entry).unwrap(), wrote, "written once");
}

/// A LaunchAgent runs svrngs only while it is there (exit 0 when gone, so launchd stops); the opener removes leftovers
/// only on "Remove" (login.rs).
#[cfg(target_os = "macos")]
#[test]
fn with_its_program_gone_the_agent_stops_and_the_opener_offers_to_remove_what_is_left() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), true);
    first_run(&svrngs, home.path(), ENTRY_STOPPED);
    let entry = svrngs::login::file(home.path());
    let agent: serde_json::Value = plist::from_file(&entry).unwrap();
    let line: Vec<&str> = agent["ProgramArguments"].as_array().unwrap()[..3]
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    let stubs = home.path().join("stubs");
    let there = stubs.join("there");
    executable(&there, "#!/bin/sh\necho the program\n");
    let run = |program: &Path| {
        let ran = std::process::Command::new(line[0])
            .args(&line[1..])
            .arg(program)
            .output();
        let ran = ran.unwrap();
        (
            ran.status.code(),
            String::from_utf8_lossy(&ran.stdout).into_owned(),
        )
    };
    assert_eq!(run(&there), (Some(0), "the program\n".into()));
    assert_eq!(run(&stubs.join("gone")), (Some(0), String::new()));

    std::fs::remove_file(&svrngs).unwrap();
    executable(&stubs.join("osascript"), "#!/bin/sh\necho \"osascript $2\" >>\"$HOME/stubs/said\"\n[ -z \"$ANSWER\" ] && exit 1\necho \"button returned:$ANSWER\"\n");
    let app = home.path().join("Applications/svrngs.app");
    let open = |answer: &str| {
        let opened = std::process::Command::new(app.join("Contents/MacOS/svrngs"))
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", format!("{}:/usr/bin:/bin", stubs.display()))
            .env("ANSWER", answer)
            .status();
        assert!(opened.unwrap().success(), "the opener, answered {answer:?}");
        std::fs::read_to_string(stubs.join("said")).unwrap()
    };
    for kept in ["Leave it", ""] {
        let asked = open(kept);
        assert!(
            asked.contains("osascript display dialog \"svrngs is not on this Mac any more"),
            "{asked}"
        );
        assert!(entry.exists() && app.exists(), "kept, answered {kept:?}");
        assert!(!asked.contains("bootout"), "{asked}");
    }
    let asked = open("Remove");
    assert!(!entry.exists() && !app.exists(), "removed");
    let let_go = format!("launchctl bootout gui/{}/{LOGIN_AGENT}\n", uid());
    assert!(asked.ends_with(&let_go), "{asked}");
}

/// This account's id, as launchd names its domain.
fn uid() -> String {
    let id = std::process::Command::new("id").arg("-u").output().unwrap();
    String::from_utf8_lossy(&id.stdout).trim().to_string()
}

/// A svrngs nothing installed (no package marker, no line record) writes no login entry or opener and starts itself.
/// Plant: `step` (login.rs).
#[test]
fn a_svrngs_nothing_installed_keeps_nothing_at_login() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), false);
    let (said, asked) = first_run(&svrngs, home.path(), BY_HAND_STOPPED);
    assert_eq!(said, "");
    assert!(!asked.contains(LOADED), "{asked}");
    assert!(!svrngs::login::file(home.path()).exists(), "an entry");
    for opener in ["Applications", ".local/share/applications"] {
        assert!(!home.path().join(opener).exists(), "an opener in {opener}");
    }
    let log = std::fs::read_to_string(home.path().join(".svrngs/svrngs.log"));
    assert!(log.is_ok_and(|log| !log.is_empty()), "started by hand");
}

/// A login entry running svrngs over another data dir is never written over, nor loaded; svrngs starts itself. Plant:
/// `step` over `Entry::Elsewhere`.
#[test]
fn an_entry_for_another_data_dir_is_left_as_it_is() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), true);
    let other = prefix.path().join("other-data");
    std::fs::create_dir_all(&other).unwrap();
    let entry = svrngs::login::file(home.path());
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    let theirs = match cfg!(target_os = "macos") {
        true => format!("<plist version=\"1.0\"><dict>\n  <key>EnvironmentVariables</key><dict><key>SVRNGS_DIR</key><string>{}</string></dict>\n</dict></plist>\n", other.display()),
        false => format!("[Service]\nExecStart=/usr/bin/svrngs\nEnvironment=SVRNGS_DIR={}\n", other.display()),
    };
    std::fs::write(&entry, &theirs).unwrap();
    let (said, asked) = first_run(&svrngs, home.path(), BY_HAND_STOPPED);
    assert_eq!(std::fs::read_to_string(&entry).unwrap(), theirs);
    assert_eq!(said, "");
    for ask in ["bootstrap", "kickstart", "enable", "restart"] {
        assert!(!asked.contains(ask), "{ask} asked: {asked}");
    }
    for opener in ["Applications", ".local/share/applications"] {
        assert!(!home.path().join(opener).exists(), "an opener in {opener}");
    }
}

/// An entry whose program is gone is rewritten for this svrngs, never kickstarted: launchd never starts it, so a
/// kickstart hangs (`Entry::Gone`).
#[test]
fn an_entry_whose_program_is_gone_is_written_again_for_this_svrngs() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), true);
    let linux = cfg!(not(target_os = "macos"));
    let gone = home.path().join("dev/svrngs/target/dev/svrngs");
    stubs(home.path(), None);
    starts_no_node(home.path());
    kept_at_login_as(home.path(), linux, &gone);
    std::fs::write(home.path().join("stubs/spawn-failed"), "").unwrap();
    let (said, asked) = first_run(&svrngs, home.path(), ENTRY_STOPPED);
    let data = home.path().join(".svrngs");
    let (kept, opener) = kept_as(home.path());
    let text = |p: &Path| p.display().to_string();
    assert_eq!(kept[..2], [text(&svrngs), text(&data)]);
    assert_eq!(opener, opens(&svrngs, &data, home.path()));
    assert!(!asked.contains("kickstart"), "{asked}");
    let let_go = match linux {
        true => "systemctl --user daemon-reload\n".to_string(),
        false => format!("launchctl bootout gui/{}/{LOGIN_AGENT}\n", uid()),
    };
    let (out, loaded) = (asked.find(&let_go), asked.rfind(LOADED));
    assert!(
        out.is_some() && out < loaded,
        "let go, then loaded: {asked}"
    );
    let entry = svrngs::login::file(home.path());
    let words = format!(
        "The login entry ran {}, which is gone. svrngs runs now, and whenever you log in ({}).\nTo open your home page again, open svrngs from your {}.\n",
        gone.display(),
        entry.display(),
        if linux { "applications menu" } else { "Applications" }
    );
    assert_eq!(said, words);
}

/// An older-form entry whose program exists is rewritten in today's `/bin/sh -c` form, still naming that program
/// (`Entry::Older`). Plant: `Load`.
#[cfg(target_os = "macos")]
#[test]
fn an_older_entry_is_put_in_today_s_form_for_the_program_it_runs() {
    let (prefix, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let svrngs = packaged(prefix.path(), true);
    let theirs = home.path().join("dev/svrngs/target/dev/svrngs");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::copy(BUILT, &theirs).unwrap();
    stubs(home.path(), None);
    starts_no_node(home.path());
    kept_at_login_as(home.path(), false, &theirs);
    let (said, asked) = first_run(&svrngs, home.path(), ENTRY_STOPPED);
    let (kept, _) = kept_as(home.path());
    let data = home.path().join(".svrngs");
    let text = |p: &Path| p.display().to_string();
    assert_eq!(kept[..2], [text(&theirs), text(&data)]);
    assert!(!asked.contains("kickstart"), "{asked}");
    let let_go = format!("launchctl bootout gui/{}/{LOGIN_AGENT}\n", uid());
    let (out, loaded) = (asked.find(&let_go), asked.rfind(LOADED));
    assert!(
        out.is_some() && out < loaded,
        "let go, then loaded: {asked}"
    );
    let entry = svrngs::login::file(home.path()).display().to_string();
    assert_eq!(said, format!("svrngs runs now, and whenever you log in ({entry}).\nTo open your home page again, open svrngs from your Applications.\n"));
}

/// One name each for what keeps svrngs at login (job.rs `LOGIN_AGENT`, `LOGIN_UNIT`), spelled alike by install.sh and
/// the Arch package.
#[test]
fn install_sh_and_the_arch_package_name_what_keeps_svrngs_as_svrngs_does() {
    let repo = harness::repo();
    let read = |file: &str| std::fs::read_to_string(repo.join(file)).unwrap();
    let unit = LOGIN_UNIT.strip_suffix(".service").unwrap();
    let shell = format!("label=\"{LOGIN_AGENT}\"\nunit={unit}\n");
    assert!(read("web/install.sh").contains(&shell), "not {shell}");
    let shipped = format!("packaging/arch/{LOGIN_UNIT}");
    assert!(repo.join(&shipped).is_file(), "no {shipped}");
    let placed =
        format!("install -Dm644 {LOGIN_UNIT} \"$pkgdir/usr/lib/systemd/user/{LOGIN_UNIT}\"");
    assert!(
        read("packaging/arch/PKGBUILD").contains(&placed),
        "{placed}"
    );
}

/// The commit whose packaging/arch is the last release's pacman packages as
/// people built them: its release's own commit ("v1.18.0: record the
/// signed release and update the Arch package"), since the tag's PKGBUILD
/// still names the release before it (`git show v1.18.0:packaging/arch/PKGBUILD`
/// says pkgver=1.17.1).
const LAST_ARCH_PACKAGE: &str = "bf17aed76";

/// **An Arch computer on the last release's packages updates to this
/// build's by the package's own steps, with no step more**
/// (packaging/arch/README.md, "Update"): in an archlinux container booted
/// by systemd, under podman, a person builds and installs the last
/// release's `svrngs-bin` and `svrngs-give-bin` from its signed download
/// ([`LAST_ARCH_PACKAGE`]), keeps svrngs and Give running at login, and
/// makes a group; then builds and installs this checkout's packages, their
/// source this build's svrngs (tests/arch-update.sh), with pacman's own
/// answers, and runs `svrngs restart`. pacman asks nothing; svrngs runs
/// throughout, by its user unit, which stays enabled; this build answers
/// after the restart with the same group and the same keys;
/// `svrngs-give-bin`, now empty, holds no file, and Give's program and
/// service and `svrngs-keeper` are gone; nothing in the person's units
/// points at a file the update took away (the node retires a give.service
/// left enabled). Plant: svrngs-bin's `conflicts` and `replaces` naming
/// `svrngs-give-bin` again, which brings back pacman's "Remove
/// svrngs-give-bin? [y/N]", whose own answer refuses the update; watched on
/// stand-in packages shaped as these, archlinux:latest under podman,
/// 2026-12-06.
#[test]
#[ignore = "run by name by scripts/check.sh: linux host, in the gate image"]
fn an_arch_computer_on_the_last_release_s_packages_updates_to_this_one() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        unjudged::unjudged("install.rs: an archlinux container runs this build's svrngs, which is Linux x86_64's: the gate image judges it");
        return;
    }
    let podman = std::process::Command::new("podman")
        .arg("--version")
        .output();
    if !podman.is_ok_and(|p| p.status.success()) {
        unjudged::never_ran("install.rs: no podman on PATH to run an archlinux container; the gate image carries it");
        return;
    }
    let repo = harness::repo();
    let world = tempfile::tempdir().unwrap();
    let at = world.path();
    let old = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!(
            "mkdir -p '{0}/old' && git -C '{1}' archive {LAST_ARCH_PACKAGE} packaging/arch | tar -x -C '{0}/old' --strip-components=2",
            at.display(),
            repo.display()
        ))
        .status()
        .unwrap();
    assert!(
        old.success(),
        "the last release's packaging/arch from {LAST_ARCH_PACKAGE}"
    );
    let new = at.join("new");
    std::fs::create_dir(&new).unwrap();
    for file in std::fs::read_dir(repo.join("packaging/arch")).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), new.join(file.file_name())).unwrap();
    }
    std::fs::copy(BUILT, at.join("svrngs")).unwrap();
    std::fs::copy(repo.join("svrngs-release-key.asc"), at.join("key.asc")).unwrap();
    std::fs::copy(
        repo.join("crates/svrngs/tests/arch-update.sh"),
        at.join("arch-update.sh"),
    )
    .unwrap();

    // Booted as an Arch computer boots, systemd first; removed at the end.
    struct Container(String);
    impl Drop for Container {
        fn drop(&mut self) {
            let _ = std::process::Command::new("podman")
                .args(["rm", "-f", &self.0])
                .output();
        }
    }
    let name = format!("svrngs-arch-update-{}", std::process::id());
    let volume = format!("{}:/w:Z", at.display());
    // The image's /etc/machine-id is empty, which a computer's install
    // fills; without one D-Bus's broker exits (sd_id128_get_machine's
    // ENOPKG, "Package not installed"), and logind, linger and the user's
    // bus with it, in the gate image's nested Podman. One of its own.
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::fs::write(at.join("machine-id"), format!("{id:032x}\n")).unwrap();
    let machine = format!("{}:/etc/machine-id:Z", at.join("machine-id").display());
    let booted = std::process::Command::new("podman")
        .args(["run", "-d", "--name", &name, "--systemd=always"])
        .args(["--platform", "linux/amd64", "-v", &volume, "-v", &machine])
        .args([
            "docker.io/library/archlinux:latest",
            "/usr/lib/systemd/systemd",
        ])
        .output()
        .unwrap();
    let container = Container(name);
    if !booted.status.success() {
        unjudged::never_ran(&format!(
            "install.rs: podman did not start an archlinux container booted by systemd: {}",
            String::from_utf8_lossy(&booted.stderr).trim()
        ));
        return;
    }
    let exec = |args: &[&str]| {
        std::process::Command::new("podman")
            .args(["exec", &container.0])
            .args(args)
            .output()
            .unwrap()
    };
    // systemd makes its bus a moment after `podman run -d` returns, and
    // `systemctl` asked before then can't reach it: asked again each second
    // while the container runs, the wait said every ten; one that stopped
    // says why from its log.
    let mut waited = 0;
    let up = loop {
        let up = exec(&["systemctl", "is-system-running", "--wait"]);
        let bus = !String::from_utf8_lossy(&up.stderr).contains("Failed to connect");
        let inspect = ["inspect", "-f", "{{.State.Running}}", &container.0];
        let runs = std::process::Command::new("podman")
            .args(inspect)
            .output()
            .unwrap();
        if bus || runs.stdout != b"true\n" {
            break up;
        }
        waited += 1;
        if waited % 10 == 0 {
            eprintln!("install.rs: waited {waited} s for the archlinux container's systemd to make its bus");
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let state = String::from_utf8_lossy(&up.stdout).trim().to_string();
    if !matches!(state.as_str(), "running" | "degraded") {
        let log = std::process::Command::new("podman")
            .args(["logs", "--tail", "20", &container.0])
            .output()
            .unwrap();
        unjudged::never_ran(&format!(
            "install.rs: the archlinux container's systemd says {state:?}: {up:?}; its log: {}{}",
            String::from_utf8_lossy(&log.stdout),
            String::from_utf8_lossy(&log.stderr)
        ));
        return;
    }
    let ran = exec(&["bash", "/w/arch-update.sh"]);
    let out = String::from_utf8_lossy(&ran.stdout);
    let err = String::from_utf8_lossy(&ran.stderr);
    eprintln!("{out}\n{err}");
    let said: std::collections::BTreeMap<&str, &str> = out
        .lines()
        .filter_map(|l| l.strip_prefix("said: ")?.split_once('='))
        .collect();
    if let Some(why) = said.get("never-ran") {
        unjudged::never_ran(&format!("install.rs: {why}"));
        return;
    }
    assert!(ran.status.success(), "the update in the container: {ran:?}");
    let ours = std::process::Command::new(BUILT)
        .arg("version")
        .output()
        .unwrap();
    let ours = String::from_utf8_lossy(&ours.stdout);
    let said = |key: &str| said.get(key).copied().unwrap_or_default();
    assert_eq!(
        [
            said("running_after_update"),
            said("running"),
            said("enabled")
        ],
        ["active", "active", "enabled"],
        "svrngs runs throughout, by its user unit, at login still"
    );
    assert_eq!(
        said("version_after"),
        ours.lines().next().unwrap_or_default(),
        "this build answers after `svrngs restart`"
    );
    assert!(
        !said("group_before").is_empty(),
        "the last release made the group"
    );
    assert_eq!(
        [said("group_after"), said("identity_after")],
        [said("group_before"), said("identity_before")],
        "the same group and the same keys"
    );
    assert_eq!(
        [said("give_files").trim(), said("left").trim()],
        ["", ""],
        "svrngs-give-bin holds no file, and Give's and svrngs-keeper are gone"
    );
    assert_eq!(
        said("dangling").trim(),
        "",
        "a unit of the person's points at a file the update took away"
    );
    assert_eq!(
        said("asked"),
        "none",
        "pacman asked, and its own answer refuses"
    );
}

/// `svrngs restart` asks the service manager to restart svrngs; where none keeps it and none runs, it starts this one
/// itself. Plant: 0ba18ef9.
#[test]
fn restart_asks_launchd_or_systemd_and_starts_svrngs_where_neither_keeps_it() {
    let site = stand_in_site(None);
    let home = tempfile::tempdir().unwrap();
    let _started = Started(home.path().to_path_buf());
    assert!(line(site.path(), PAGE, "", home.path(), None, None)
        .status
        .success());
    kept_at_login(home.path(), cfg!(not(target_os = "macos")));
    let program = tempfile::tempdir().unwrap();
    let svrngs = as_main::installed_at(program.path(), "http://relay.test/");
    let restart = || {
        std::process::Command::new(&svrngs)
            .arg("restart")
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", home.path().join("stubs"))
            .output()
            .unwrap()
    };
    let running = format!("svrngs {} is running.\n", svrngs_node::api::build());
    // The stand-in kept at login has stopped, and stays so when asked to
    // start: said at once, with what launchd or systemd says and the log.
    let pid = std::fs::read_to_string(home.path().join("stubs/pid")).unwrap();
    let stopped = std::process::Command::new("kill").arg(pid.trim()).status();
    assert!(stopped.unwrap().success());
    let kept = restart();
    let said = std::fs::read_to_string(home.path().join("stubs/said")).unwrap();
    let asked = match cfg!(target_os = "macos") {
        true => "launchctl kickstart -k gui/",
        false => "systemctl --user restart svrngs.service",
    };
    assert!(said.contains(asked), "{said}");
    let log = home.path().join(".svrngs/svrngs.log");
    let why = String::from_utf8_lossy(&kept.stderr);
    let says = ENTRY_STOPPED;
    let words = format!(
        "svrngs couldn't start here: it stopped as it started ({says}). {} ends:",
        log.display()
    );
    assert!(why.contains(&words), "{why}");

    std::fs::remove_file(home.path().join("stubs/pid")).unwrap();
    let dir = home.path().join(".svrngs");
    while svrngs::cli::claim(&dir).is_err() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let started = restart();
    let holder = std::process::Command::new("lsof")
        .arg("-t")
        .arg(dir.join("lock"))
        .output()
        .unwrap();
    let holder = String::from_utf8_lossy(&holder.stdout).trim().to_string();
    let _ = std::process::Command::new("kill").arg(&holder).status();
    let told = String::from_utf8_lossy(&started.stdout);
    assert!(started.status.success(), "{started:?}");
    assert!(told.ends_with(&running), "{told}");
    assert!(!holder.is_empty(), "no svrngs holds the data dir");
}
