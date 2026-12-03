#![cfg(target_os = "linux")]

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    process::Command,
    time::Duration,
};

#[path = "../../../crates/svrngs-node/tests/common/timing.rs"]
mod timing;

#[test]
fn refuses_every_listen_address_before_writing() {
    for addr in ["0.0.0.0:0", "127.0.0.1:0", "[::1]:0"] {
        let listener = TcpListener::bind(addr).unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let scratch = tempfile::tempdir().unwrap();
        let got = Command::new(env!("CARGO_BIN_EXE_svrngs-keeper"))
            .env("XDG_DATA_HOME", scratch.path())
            .env("XDG_CONFIG_HOME", scratch.path())
            .args(["run", "test-busy", "--port", &port, "--", "/bin/false"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&got.stderr);
        assert!(
            !got.status.success()
                && said.contains(&format!("Port {port} is in use by "))
                && said.contains("the copy you started: stop it, then run this again."),
            "{addr}: {said}"
        );
        assert_eq!(scratch.path().read_dir().unwrap().count(), 0);
        assert!(listener.local_addr().is_ok());
        eprintln!("{addr}: {}", said.lines().next().unwrap());
    }
}

#[test]
fn readiness_needs_an_answer_and_llama_must_finish_loading() {
    use svrngs_keeper::host::wait_for_answer;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert!(
        !wait_for_answer(port, false, Duration::from_millis(100)),
        "an open but silent socket is not an HTTP answer"
    );
    drop(listener);

    for (status, ready) in [(503, false), (200, true)] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let serving = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(timing::HANG_GUARD)).unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            assert!(line.starts_with("GET /health "));
            // Closing with unread request bytes can reset the connection.
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            write!(stream, "HTTP/1.0 {status} test\r\nContent-Length: 0\r\n\r\n").unwrap();
        });
        // Ready is waited for inside the hang guard, as load only makes the
        // answer later; not ready is the 503's answer, read in 500 ms.
        let within = if ready {
            timing::HANG_GUARD
        } else {
            Duration::from_millis(500)
        };
        assert_eq!(wait_for_answer(port, true, within), ready, "llama health {status}");
        serving.join().unwrap();
    }
}

#[test]
#[expect(clippy::disallowed_methods, reason = "bound the test fixture's rendezvous")]
fn a_foreign_answer_after_the_busy_check_does_not_verify_run() {
    use std::{
        fs,
        io::{BufRead, BufReader},
        os::unix::fs::PermissionsExt,
        time::Instant,
    };

    for (state, group) in [("failed", ""), ("active", "/svrngs-keeper-test-foreign.service")] {
        let scratch = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        for (name, body) in [
            ("loginctl", "#!/bin/sh\necho Linger=yes\n".to_owned()),
            (
                "systemctl",
                format!(
                    "#!/bin/sh\necho \"$@\" >> calls\ncase \"$2\" in
                show) case \"$5\" in
                    CPUWeight) echo CPUWeight=1 ;;
                    LoadState) echo LoadState=not-found ;;
                    LoadState,FragmentPath,DropInPaths,NeedDaemonReload,ActiveState)
                        printf '%s\\n' LoadState=loaded \"FragmentPath=$XDG_CONFIG_HOME/systemd/user/$3\" NeedDaemonReload=no ;;
                    *) echo ActiveState={state}; echo ControlGroup={group}
                       echo ExecMainCode=1; echo ExecMainStatus=3 ;;
                esac ;;
                enable) touch starting; for i in $(seq {tries}); do
                    if test -f bound; then exit 0; fi; sleep .02
                done; exit 1 ;;
            esac\n",
                    // The stand-in waits for the fixture's bind inside the
                    // hang guard, 20 ms a look.
                    tries = timing::HANG_GUARD.as_millis() / 20,
                ),
            ),
        ] {
            let path = scratch.path().join(name);
            fs::write(&path, body).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let dir = scratch.path().to_owned();
        let serving = std::thread::spawn(move || {
            let end = Instant::now() + timing::HANG_GUARD;
            while !dir.join("starting").exists() {
                assert!(
                    Instant::now() < end,
                    "the stand-in manager did not start the unit within the hang guard"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            let listener = TcpListener::bind(addr).unwrap();
            fs::write(dir.join("bound"), "").unwrap();
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(timing::HANG_GUARD)).unwrap();
            let mut reader = BufReader::new(&mut stream);
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            write!(stream, "HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
            listener
        });
        let got = Command::new(env!("CARGO_BIN_EXE_svrngs-keeper"))
            .current_dir(scratch.path())
            .env("HOME", scratch.path())
            .env("XDG_DATA_HOME", scratch.path())
            .env("XDG_CONFIG_HOME", scratch.path())
            .env("PATH", format!("{}:/usr/bin:/bin", scratch.path().display()))
            .args([
                "run",
                "test-foreign",
                "--json",
                "--port",
                &addr.port().to_string(),
                "--folder",
                &scratch.path().display().to_string(),
                "--command",
                "/bin/false",
            ])
            .output()
            .unwrap();
        assert!(got.status.success(), "{}", String::from_utf8_lossy(&got.stderr));
        let _foreign = serving.join().unwrap();
        let said: serde_json::Value = serde_json::from_slice(&got.stdout).unwrap();
        eprintln!("manager={state}, foreign HTTP 200: {said}");
        assert_eq!(said["kind"], "refused");
        let why = said["why"].as_str().unwrap();
        assert!(
            why.starts_with(&format!(
                "Something answered on port {}, but not the copy svrngs started, and it stopped with exit status 3, so nothing was kept.",
                addr.port()
            )),
            "{why}"
        );
        // Nothing unverified stays to start at boot: its unit and its card
        // are gone, the unit disabled first.
        let unit = scratch.path().join("systemd/user/svrngs-keeper-test-foreign.service");
        assert!(!unit.exists(), "the unverified unit stays");
        assert!(
            !scratch.path().join("svrngs-keeper/test-foreign").exists(),
            "its card stays"
        );
        let calls = fs::read_to_string(scratch.path().join("calls")).unwrap();
        assert!(
            calls.contains("disable --now svrngs-keeper-test-foreign.service"),
            "{calls}"
        );
    }
}
