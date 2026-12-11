//! A Linux computer: its own D-Bus, `systemd --user`, cgroup (`user@<uid>.service`), home and Podman storage, as
//! keeper_gate.py `user_manager` starts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::os::{Job, Listener, Os, Tell, Unready};
use crate::timing::HANG_GUARD;

/// What every computer's processes trace: debug where svrngs decides what to keep and lend, keeps for a group, asks
/// Podman, reads jobs, and controls.
const TRACED: &str =
    "info,plan=debug,home=debug,door=debug,uid=debug,cli=debug,custody=debug,svrngs_keeper=debug,job=debug,keep=debug,transport=warn";

/// The gate's storage for a computer's podman (scripts/gate/storage.conf).
const STORAGE: &str = "/usr/lib/svrngs-gate/storage.conf";

/// The file in a computer's runtime whose id svrngs reads as its boot's (uid.rs `TEST_BOOT`), new at each reboot ([`new_boot`]).
const BOOT_ID: &str = "boot_id";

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
        if let Some(why) = unready() {
            return Err(why);
        }
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self").unwrap().uid();
        let name = format!(
            "acceptance-{}-{scenario}-{}",
            std::process::id(),
            home.file_name().unwrap().to_string_lossy()
        );
        // Short, under /tmp, not the home: a socket path holds 108 bytes, and dbus-daemon refused one in the worktree's
        // home ("Socket name too long").
        let runtime = Path::new("/tmp").join(&name);
        std::fs::create_dir_all(&runtime).unwrap();
        crate::os::set_mode(&runtime, 0o700);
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
            // Its boot, not the kernel's, so a power cut here is a reboot to its svrngs (uid.rs `TEST_BOOT`).
            (
                "SVRNGS_TEST_BOOT",
                runtime.join(BOOT_ID).display().to_string(),
            ),
            // Each node's runtime would start a worker per core; 32 cores times a scenario's computers ran out of tasks
            // (verbs suite in a toolbox, 2026-11-17).
            ("TOKIO_WORKER_THREADS", "4".into()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .chain(
            // Podman's images under its home, beside the gate's one read-only store holding the stand-in
            // (scripts/gate/README.md; keeper_gate.py:107).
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
        new_boot(&linux.runtime, "boot_id");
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
        // Each program starts in the computer's home, as a login's would, so nothing written by a relative name lands
        // in the checkout (an `oom` once did).
        let bus = Command::new("dbus-daemon")
            .current_dir(&self.home)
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
            .current_dir(&self.home)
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

    /// End the person's containers, as a manager's end does at logout: podman here uses cgroupfs outside the computer's
    /// cgroup; under systemd no pod started.
    fn pods_down(&self) {
        let _ = crate::podman::podman()
            .args(["kill", "--all"])
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    /// Remove every empty cgroup below the computer's: a manager restarted in the old `user@<uid>.service` could not
    /// move in ("cgroup.procs: I/O error").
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
            .current_dir(&self.home)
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

    fn keeps_svrngs(
        &self,
        program: &Path,
        root: &Path,
        log: &Path,
        env: &[(&str, String)],
    ) -> Result<(), String> {
        svrngs::login::keep(&self.home, root, program)
            .map_err(|e| format!("svrngs's login unit: {e}"))?;
        // Its words where a scenario's reader finds them, with no journal in
        // the gate: svrngs's own unit only, never a kept program's.
        let drop_in = self.home.join(".config/systemd/user/svrngs.service.d");
        std::fs::create_dir_all(&drop_in).unwrap();
        let mut traced = format!(
            "[Service]\nEnvironment=RUST_LOG={TRACED}\nEnvironment=GIVE_TEST_EVERY={}\nStandardOutput=append:{}\nStandardError=inherit\n",
            crate::os::GIVE_EVERY,
            log.display()
        );
        // The caller's after these, so a later one of a name wins.
        for (k, v) in env {
            traced.push_str(&format!("Environment={k}={v}\n"));
        }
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
        // As web/install.sh `keep` writes Give's unit. KillMode=process: with cgroupfs conmon stays in give.service,
        // and the unit's end would kill Give's pod.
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
        // End every process of the computer at once, with no signal to answer: the kernel's cgroup kill, its manager
        // included, then D-Bus and containers.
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
        new_boot(&self.runtime, "uuid");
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

    fn tell(&self, name: &str, what: Tell) -> Result<(), String> {
        let asked = match what {
            Tell::Stop => vec!["stop", name],
            Tell::Restart => vec!["restart", name],
            Tell::Reload => vec!["daemon-reload"],
        };
        let out = self.systemctl(&asked);
        let verb = asked[0];
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "systemctl --user {verb} {name}: {}",
                String::from_utf8_lossy(&out.stderr)
            )),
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

/// Why no computer can be booted here, if none can: only in the gate
/// container, with what a manager of its own needs ([`Linux::boot`]).
pub fn unready() -> Option<Unready> {
    if !Path::new("/run/.containerenv").exists() {
        return Some(Unready::NeverRan(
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
            return Some(Unready::NeverRan(format!(
                "no {what} here: rebuild svrngs-gate from scripts/gate/Containerfile"
            )));
        }
    }
    None
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// Its boot id in [`BOOT_ID`]: the kernel's `boot_id` at first, which a last release that ignores it reads (K-UP-03); a
/// fresh `uuid` at each reboot.
fn new_boot(runtime: &Path, from: &str) {
    let id = std::fs::read_to_string(Path::new("/proc/sys/kernel/random").join(from)).unwrap();
    std::fs::write(runtime.join(BOOT_ID), id).unwrap();
}
