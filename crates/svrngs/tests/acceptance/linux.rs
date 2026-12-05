//! A Linux computer: a private D-Bus and `systemd --user` of its own, in a
//! cgroup of its own named as logind names a person's (`user@<uid>.service`,
//! which job.rs `unit_of` reads), handed every controller the gate's cgroup
//! has, with a home, runtime dir and so Podman storage of its own: what
//! crates/svrngs-node/tests/keeper_gate.py `user_manager` starts for each
//! case, in Rust, one per computer. Read only through the person's own
//! tools: `systemctl --user`, `ss`, `podman`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::computer::{Clocked, Job, Listener, Os, Tell, Unready};
use crate::timing::HANG_GUARD;

/// What every computer's processes trace, at debug where svrngs decides
/// what it keeps and lends (plan, home, door, uid).
const TRACED: &str = "info,plan=debug,home=debug,door=debug,uid=debug,cli=debug,transport=warn";

/// The gate's storage for a computer's podman (scripts/gate/storage.conf).
const STORAGE: &str = "/usr/lib/svrngs-gate/storage.conf";

pub struct Linux {
    home: PathBuf,
    runtime: PathBuf,
    /// `/sys/fs/cgroup/<this computer>`, its manager's `user@<uid>.service` below.
    top: PathBuf,
    env: Vec<(String, String)>,
    uid: u32,
    bus: Option<Child>,
    manager: Option<Child>,
}

impl Linux {
    /// The computer at `home` powered on, its person logged in: its
    /// manager running, or why it can't be here.
    pub fn boot(scenario: &str, home: &Path, bin: &Path) -> Result<Linux, Unready> {
        if !Path::new("/run/.containerenv").exists() {
            return Err(Unready::NeverRan(
                "each computer is a systemd user manager of its own, started only in the disposable svrngs-gate container (scripts/gate/README.md)".into(),
            ));
        }
        for (what, there) in [
            (
                "/run/systemd/system",
                Path::new("/run/systemd/system").is_dir(),
            ),
            ("systemd on PATH", on_path("systemd")),
            ("dbus-daemon on PATH", on_path("dbus-daemon")),
            ("ss on PATH", on_path("ss")),
        ] {
            if !there {
                return Err(Unready::NeverRan(format!(
                    "no {what} here: rebuild svrngs-gate from scripts/gate/Containerfile"
                )));
            }
        }
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self").unwrap().uid();
        let name = format!(
            "acceptance-{}-{scenario}-{}",
            std::process::id(),
            home.file_name().unwrap().to_string_lossy()
        );
        // Short, under /tmp, not the home: a socket's path holds 108 bytes,
        // and dbus-daemon refused a bus in the worktree's home ("Socket
        // name too long", the first run's manager.log).
        let runtime = Path::new("/tmp").join(&name);
        std::fs::create_dir_all(&runtime).unwrap();
        crate::computer::set_mode(&runtime, 0o700);
        std::fs::create_dir_all(home.join(".config/systemd/user")).unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        let user = std::env::var("USER").unwrap_or_else(|_| "gate".into());
        let env: Vec<(String, String)> = [
            ("HOME", home.display().to_string()),
            ("USER", user.clone()),
            ("LOGNAME", user),
            ("PATH", format!("{}:{path}", bin.display())),
            ("XDG_RUNTIME_DIR", runtime.display().to_string()),
            (
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/bus", runtime.display()),
            ),
            ("LANG", "C.UTF-8".into()),
            ("NO_COLOR", "1".into()),
            // Each node's runtime would start a worker a core, and the
            // gate's 32 cores times a scenario's computers ran out of tasks
            // (the verbs suite in a toolbox, 2026-11-17).
            ("TOKIO_WORKER_THREADS", "4".into()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .chain(
            // Its podman's images under its home, beside the gate's one
            // read-only store, which holds the stand-in (scripts/gate/
            // README.md, "A computer in the gate"), as keeper_gate.py:107
            // names it.
            Path::new(STORAGE)
                .is_file()
                .then(|| ("CONTAINERS_STORAGE_CONF".to_string(), STORAGE.to_string())),
        )
        .collect();
        let top = Path::new("/sys/fs/cgroup").join(name);
        let mut linux = Linux {
            home: home.into(),
            runtime,
            top,
            env,
            uid,
            bus: None,
            manager: None,
        };
        let made = std::fs::create_dir_all(linux.top.join(format!("user@{uid}.service")));
        if let Err(e) = made {
            return Err(Unready::NeverRan(format!(
                "this container's cgroup can't be written ({e}): run svrngs-gate as scripts/gate/README.md says, as root first so delegate.sh hands it to gate"
            )));
        }
        // Every controller the gate's cgroup has, handed on, as logind's
        // user@.service is delegated them (keeper_gate.py:75-86).
        let given =
            std::fs::read_to_string(linux.top.join("cgroup.controllers")).unwrap_or_default();
        let handed: Vec<String> = given.split_whitespace().map(|c| format!("+{c}")).collect();
        if !handed.is_empty() {
            std::fs::write(linux.top.join("cgroup.subtree_control"), handed.join(" ")).unwrap();
        }
        linux.power_on().map_err(Unready::NeverRan)?;
        Ok(linux)
    }

    /// Its D-Bus and manager started, the manager in the computer's own
    /// cgroup, and running.
    fn power_on(&mut self) -> Result<(), String> {
        let log = || {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.home.join("manager.log"))
                .unwrap()
        };
        let bus = Command::new("dbus-daemon")
            .args(["--session", "--nofork"])
            .arg(format!(
                "--address=unix:path={}/bus",
                self.runtime.display()
            ))
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdout(log())
            .stderr(log())
            .spawn()
            .map_err(|e| format!("dbus-daemon: {e}"))?;
        self.bus = Some(bus);
        // The manager moves itself into the computer's cgroup, then is
        // systemd, as a pre-exec would place it.
        let procs = self
            .top
            .join(format!("user@{}.service/cgroup.procs", self.uid));
        let manager = Command::new("sh")
            .args(["-c", r#"echo $$ >"$0" && exec systemd --user"#])
            .arg(&procs)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::null())
            .stdout(log())
            .stderr(log())
            .spawn()
            .map_err(|e| format!("systemd --user: {e}"))?;
        self.manager = Some(manager);
        let began = Instant::now();
        loop {
            if let Some(status) = self.manager.as_mut().unwrap().try_wait().unwrap() {
                return Err(format!(
                    "the private user manager exited {status}; its log is {}",
                    self.home.join("manager.log").display()
                ));
            }
            if self.runtime.join("systemd/private").exists() {
                let state = self.systemctl(&["is-system-running"]);
                let state = String::from_utf8_lossy(&state.stdout);
                if matches!(state.trim(), "running" | "degraded") {
                    break;
                }
            }
            if began.elapsed() > HANG_GUARD {
                return Err("the private user manager did not start within the hang guard".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        crate::timing::timing("private-manager-start", began.elapsed(), None);
        Ok(())
    }

    /// Every job stopped as a shutdown stops them, then the manager and its
    /// D-Bus gone, and anything left in its cgroup killed.
    fn power_off(&mut self) {
        if let Some(mut manager) = self.manager.take() {
            let _ = Command::new("kill")
                .args(["-TERM", &manager.id().to_string()])
                .stderr(Stdio::null())
                .status();
            let began = Instant::now();
            while manager.try_wait().unwrap().is_none() && began.elapsed() < HANG_GUARD {
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = std::fs::write(self.top.join("cgroup.kill"), "1");
            let _ = manager.kill();
            let _ = manager.wait();
        }
        if let Some(mut bus) = self.bus.take() {
            let _ = bus.kill();
            let _ = bus.wait();
        }
        self.pods_down();
        self.empty_cgroups();
    }

    /// Its person's containers ended at once, as the end of its manager
    /// ends them on a Linux login, where Podman makes their cgroups through
    /// systemd inside `user@<uid>.service`. Here Podman makes them itself
    /// (the gate's containers.d says cgroupfs), outside the computer's
    /// cgroup: under systemd, podman 4.9 looks for a pod's slice only
    /// below `/user.slice/user-<uid>.slice/user@<uid>.service`, where no
    /// computer of the gate's is, so it made each pod's slice again as it
    /// started the pod's first container, and systemd refused it, "Unit
    /// kept-libpod_pod_….slice was already loaded or has a fragment file":
    /// no pod ever started (the first whole run of give_start, give_crash).
    fn pods_down(&self) {
        let _ = Command::new("podman")
            .args(["kill", "--all"])
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    /// Every cgroup below the computer's own removed, once nothing is left
    /// in them: a manager started again in the old `user@<uid>.service`,
    /// which still enabled controllers for its children, could not move in
    /// (the first run's manager.log, "cgroup.procs: I/O error").
    fn empty_cgroups(&self) {
        let began = Instant::now();
        let populated = || {
            let events = std::fs::read_to_string(self.top.join("cgroup.events"));
            events.is_ok_and(|e| e.lines().any(|l| l == "populated 1"))
        };
        while populated() && began.elapsed() < HANG_GUARD {
            let _ = std::fs::write(self.top.join("cgroup.kill"), "1");
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut dirs = vec![];
        let mut stack = vec![self.top.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push(entry.path());
                    dirs.push(entry.path());
                }
            }
        }
        for dir in dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }

    fn systemctl(&self, args: &[&str]) -> std::process::Output {
        Command::new("systemctl")
            .arg("--user")
            .args(args)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::null())
            .output()
            .expect("systemctl runs")
    }
}

impl Os for Linux {
    fn env(&self) -> Vec<(String, String)> {
        self.env.clone()
    }

    fn keeps_svrngs(&self, program: &Path, root: &Path, log: &Path) -> Result<(), String> {
        svrngs::login::keep(&self.home, root, program)
            .map_err(|e| format!("svrngs's login unit: {e}"))?;
        // Its words where a scenario's reader finds them, with no journal in
        // the gate: svrngs's own unit only, never a kept program's.
        let drop_in = self.home.join(".config/systemd/user/svrngs.service.d");
        std::fs::create_dir_all(&drop_in).unwrap();
        let traced = format!(
            "[Service]\nEnvironment=RUST_LOG={TRACED}\nStandardOutput=append:{}\nStandardError=inherit\n",
            log.display()
        );
        std::fs::write(drop_in.join("acceptance.conf"), traced).unwrap();
        // As `svrngs restart` loads it (cli.rs `restart`).
        let out = self.systemctl(&["enable", "--now", "svrngs.service"]);
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "systemctl --user enable --now svrngs.service: {}",
                String::from_utf8_lossy(&out.stderr)
            )),
        }
    }

    fn listeners(&self, port: u16) -> Vec<Listener> {
        let out = Command::new("ss")
            .args(["-ltnpH", "--cgroup", "sport", "=", &format!(":{port}")])
            .output()
            .expect("ss runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let mut found: Vec<Listener> = Vec::new();
        for line in text.lines() {
            let pid = line
                .split("pid=")
                .nth(1)
                .and_then(|p| p.split([',', ')']).next()?.parse().ok());
            let cgroup = line
                .split_whitespace()
                .find_map(|w| w.strip_prefix("cgroup:"));
            let job = cgroup.and_then(|c| job_of(c, self.uid));
            if let Some(pid) = pid {
                let listener = Listener { pid, job };
                if !found.contains(&listener) {
                    found.push(listener);
                }
            }
        }
        found
    }

    fn job(&self, name: &str) -> Job {
        let out = self.systemctl(&["show", name]);
        let said: BTreeMap<String, String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let field = |k: &str| said.get(k).map(String::as_str).unwrap_or_default();
        Job {
            name: name.into(),
            running: field("ActiveState") == "active",
            run: Some(field("InvocationID").to_string()).filter(|i| !i.is_empty()),
            pid: field("MainPID").parse().ok().filter(|p| *p != 0),
            restarts: field("NRestarts").parse().unwrap_or(0),
            at_login: field("UnitFileState") == "enabled"
                && field("WantedBy")
                    .split_whitespace()
                    .any(|t| t == "default.target"),
            said,
        }
    }

    fn jobs(&self) -> Vec<String> {
        let units = self.systemctl(&[
            "list-units",
            "--all",
            "--plain",
            "--no-legend",
            "--no-pager",
        ]);
        let files = self.systemctl(&["list-unit-files", "--plain", "--no-legend", "--no-pager"]);
        let mut all: Vec<String> = [units.stdout, files.stdout]
            .iter()
            .flat_map(|out| {
                String::from_utf8_lossy(out)
                    .lines()
                    .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>()
            })
            .collect();
        all.sort();
        all
    }

    fn by_hand(&self, argv: &[&str], folder: &Path) -> Child {
        // A scope of the manager's, as a terminal's session is not a unit
        // svrngs could keep (job.rs `unit_of`: none for a scope).
        Command::new("systemd-run")
            .args(["--user", "--scope", "--quiet", "--"])
            .args(argv)
            .current_dir(folder)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("systemd-run runs")
    }

    fn keeps(
        &self,
        name: &str,
        run: &[String],
        env: &[(&str, String)],
        log: &Path,
    ) -> Result<(), String> {
        // As web/install.sh `keep` writes Give's (its run, hold and
        // Restart=on-failure), with its words where a scenario's reader
        // finds them. KillMode=process stands in for podman's own scopes:
        // on a computer, podman's systemd cgroup manager puts each
        // container's conmon in a scope of its own, outside the unit that
        // ran podman; here (cgroupfs, [`Linux::pods_down`]) conmon stays in
        // give.service, so the unit's end killed it, and with it the pod
        // Give keeps: a killed Give, started again, found its stand-in
        // exited 0 a second before (conmon's cgroup
        // `.../app.slice/give.service`, the stand-in's its own, in the
        // first runs of g_stop_03).
        let env: String = env
            .iter()
            .map(|(k, v)| format!("Environment={k}={v}\n"))
            .collect();
        let unit = format!(
            "[Unit]\nDescription={name}\n[Service]\nExecStart={}\n{env}Restart=on-failure\nKillMode=process\nTimeoutStopSec=infinity\nStandardOutput=append:{}\nStandardError=inherit\n[Install]\nWantedBy=default.target\n",
            run.join(" "),
            log.display()
        );
        let at = self
            .home
            .join(".config/systemd/user")
            .join(format!("{name}.service"));
        std::fs::write(&at, unit).map_err(|e| format!("{}: {e}", at.display()))?;
        let out = self.systemctl(&["enable", "--now", &format!("{name}.service")]);
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "systemctl --user enable --now {name}.service: {}",
                String::from_utf8_lossy(&out.stderr)
            )),
        }
    }

    fn cut_power(&mut self) {
        // Every process of the computer's ended at once, with no signal
        // it can answer: the kernel's own kill of the cgroup, its manager
        // among them, then its D-Bus and its containers ([`pods_down`]).
        let _ = std::fs::write(self.top.join("cgroup.kill"), "1");
        if let Some(mut manager) = self.manager.take() {
            let _ = manager.kill();
            let _ = manager.wait();
        }
        if let Some(mut bus) = self.bus.take() {
            let _ = bus.kill();
            let _ = bus.wait();
        }
        self.pods_down();
        self.empty_cgroups();
    }

    fn boot(&mut self) -> Result<(), String> {
        // What lives in the runtime dir does not outlive a boot.
        for entry in std::fs::read_dir(&self.runtime).unwrap().flatten() {
            let path = entry.path();
            let _ = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        }
        let manager = self.top.join(format!("user@{}.service", self.uid));
        std::fs::create_dir_all(&manager).map_err(|e| format!("{}: {e}", manager.display()))?;
        self.power_on()
    }

    fn restart(&mut self) -> Result<(), String> {
        self.power_off();
        self.boot()
    }

    fn cannot_bound(&self) -> Option<String> {
        let manager = self
            .top
            .join(format!("user@{}.service/cgroup.controllers", self.uid));
        let has = std::fs::read_to_string(manager).unwrap_or_default();
        let missing: Vec<&str> = ["cpu", "memory"]
            .into_iter()
            .filter(|c| !has.split_whitespace().any(|h| h == *c))
            .collect();
        (!missing.is_empty()).then(|| {
            format!(
                "no {} controller handed to this computer's manager, so no job's cores or memory can be bounded: run svrngs-gate as scripts/gate/README.md says, so delegate.sh hands the container's controllers on",
                missing.join(" or ")
            )
        })
    }

    fn clock_from(&self, file: &Path, program: &Path) -> Result<Clocked, Unready> {
        let loader = interpreter(program).ok_or_else(|| {
            Unready::NeverRan(format!(
                "{} is built static, so it loads no libfaketime and reads the wall's clock: build it for the system's own C library",
                program.display()
            ))
        })?;
        // libfaketime's thread-safe build, the gate image's (Containerfile),
        // wherever the system's multiarch folder puts it.
        let lib = std::fs::read_dir("/usr/lib")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("faketime/libfaketimeMT.so.1"))
            .find(|p| p.is_file())
            .ok_or_else(|| {
                Unready::NeverRan(
                    "no libfaketime here to move Give's realtime clock, whose RETRY and EARLY have no setting: rebuild svrngs-gate from scripts/gate/Containerfile".into(),
                )
            })?;
        // Preloaded by `program`'s own loader, run as the kernel runs it,
        // so the library is in its process and in nothing it runs: no
        // LD_PRELOAD for the svrngs and podman it starts to inherit. In
        // them libfaketime v0.9.10 broke the wall's clock it was asked to
        // leave alone (FAKETIME_ONLY_CMDS): it sets FT_NOOP and turns
        // faking off only on the thread that loaded it (`dont_fake` is
        // __thread, src/libfaketime.c:166, 2787-2791, 2929), so on another
        // thread fake_clock_gettime passes its check at :3033 and falls to
        // `default: ret = -1` (:3254-3256), and Rust's SystemTime::now
        // panicked (std time.rs:101) in every glibc svrngs Give ran on the
        // x86_64 gate; the arm64 runs had a static musl svrngs, which
        // loads no preload.
        // Its offset read from `file` at each look, no cache; the
        // monotonic clock left alone, as a suspend leaves it.
        let env = [
            ("FAKETIME_TIMESTAMP_FILE", file.display().to_string()),
            ("FAKETIME_NO_CACHE", "1".into()),
            ("FAKETIME_DONT_FAKE_MONOTONIC", "1".into()),
        ];
        Ok(Clocked {
            before: vec![
                loader.display().to_string(),
                "--preload".into(),
                lib.display().to_string(),
            ],
            env: env.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        })
    }

    fn tell(&self, name: &str, what: Tell) -> Result<(), String> {
        let verb = match what {
            Tell::Stop => "stop",
            Tell::Restart => "restart",
        };
        let out = self.systemctl(&[verb, name]);
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "systemctl --user {verb} {name}: {}",
                String::from_utf8_lossy(&out.stderr)
            )),
        }
    }

    fn clock_moves(&self, pid: u32) -> Result<(), String> {
        let maps = std::fs::read_to_string(format!("/proc/{pid}/maps")).unwrap_or_default();
        if !maps.contains("libfaketime") {
            return Err("no libfaketime in its process, so it reads the wall's clock".into());
        }
        // Judged here, not by the svrngs it runs: a static svrngs loads no
        // preload, and the arm64 runs' musl one passed with LD_PRELOAD
        // handed on (clock_from).
        let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        match environ
            .split(|b| *b == 0)
            .any(|v| v.starts_with(b"LD_PRELOAD="))
        {
            true => Err(
                "LD_PRELOAD in its environment, so every program it runs loads libfaketime too"
                    .into(),
            ),
            false => Ok(()),
        }
    }

    fn stop_for_good(&self, name: &str) {
        let out = self.systemctl(&["disable", "--now", name]);
        assert!(
            out.status.success(),
            "systemctl --user disable --now {name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

impl Drop for Linux {
    fn drop(&mut self) {
        // Its cgroups emptied and removed, its own last.
        self.power_off();
        let _ = std::fs::remove_dir(&self.top);
        let _ = std::fs::remove_dir_all(&self.runtime);
    }
}

/// The unit a cgroup path names, below a person's manager (as job.rs
/// `unit_of` reads it, scopes too): the first part that is no slice.
fn job_of(cgroup: &str, uid: u32) -> Option<String> {
    let (_, below) = cgroup.split_once(&format!("/user@{uid}.service/"))?;
    let unit = below.split('/').find(|c| !c.ends_with(".slice"))?;
    (unit.ends_with(".service") || unit.ends_with(".scope")).then(|| unit.to_string())
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// The loader `program` names to run it, as the kernel reads it (its ELF
/// PT_INTERP, from the headers at its start); none for a program built
/// static, whose own code reads the clock.
fn interpreter(program: &Path) -> Option<PathBuf> {
    use std::io::Read;
    use std::os::unix::ffi::OsStrExt;
    let mut head = Vec::new();
    let file = std::fs::File::open(program).ok()?;
    file.take(1 << 16).read_to_end(&mut head).ok()?;
    let at = |from: u64, n: u64| head.get(from as usize..(from + n) as usize);
    let int = |from, n| {
        Some(
            at(from, n)?
                .iter()
                .rev()
                .fold(0u64, |a, b| a << 8 | u64::from(*b)),
        )
    };
    // 64-bit, little-endian: where its program headers are, their size and count.
    (at(0, 6)? == b"\x7fELF\x02\x01").then_some(())?;
    let (headers, size, count) = (int(0x20, 8)?, int(0x36, 2)?, int(0x38, 2)?);
    (0..count).find_map(|i| {
        let header = headers + i * size;
        (int(header, 4)? == 3).then_some(())?; // PT_INTERP
        let path = at(int(header + 8, 8)?, int(header + 32, 8)?)?;
        let path = path.strip_suffix(b"\0").unwrap_or(path);
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(path)))
    })
}
