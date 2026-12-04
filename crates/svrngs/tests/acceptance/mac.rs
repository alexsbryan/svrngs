//! A Mac computer: agents in this account's own launchd domain
//! (`gui/<uid>`), the real launchd, with a home of its own under
//! `target/acceptance`. That domain is the person's who runs the suite,
//! beside their real svrngs (`sh.svrnme.svrngs`) and their real agents,
//! and no Mac gives an account a launchd of its own. So a computer is
//! named apart, never walled apart: every label of its own begins with its
//! [`Mac::labels`], `svrngs-acceptance.<pid>.<scenario>.<computer>.`,
//! which svrngs and Keeper put before each label they name
//! (`SVRNGS_TEST_LABELS`, svrngs-node job.rs `label`, svrngs-keeper
//! launchd.rs `label`), and every launchctl command the harness gives goes
//! through [`Mac::launchctl`], which refuses any label or plist not its
//! computer's own.
//!
//! The tier runs only when asked (`SVRNGS_ACCEPTANCE_MAC`): `run` loads
//! agents, `dry-run` writes each computer's plist into its own home and
//! prints every label, plist and launchctl command a run gives, loading
//! nothing. Unset, a scenario is could-not-judge: a check never loads an
//! agent into the account of whoever runs it.
//!
//! Read only through the person's own tools: `launchctl print`, `lsof`,
//! `ps`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::computer::{repo, Job, Listener, Os, Unready, TRACED};
use crate::timing::HANG_GUARD;

/// What the suite asks for the Mac's tier, by `SVRNGS_ACCEPTANCE_MAC`.
const ASKED: &str = "SVRNGS_ACCEPTANCE_MAC";
/// What svrngs and Keeper put before each launchd label they name (svrngs-node
/// job.rs `label`).
const LABELS: &str = "SVRNGS_TEST_LABELS";
/// What every label of every computer of this suite begins with.
const SUITE: &str = "svrngs-acceptance.";
/// launchctl's exit when no such service is loaded (`launchctl print`).
const NOT_LOADED: i32 = 113;

/// How the tier was asked to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Agents loaded and read.
    Run,
    /// Every command a run gives, printed; only `print` given.
    DryRun,
}

pub struct Mac {
    name: String,
    home: PathBuf,
    /// `<home>/Library/LaunchAgents`, where this computer's agents are.
    agents: PathBuf,
    /// What each label of this computer's begins with.
    labels: String,
    /// `gui/<uid>`, this account's own launchd domain.
    domain: String,
    env: Vec<(String, String)>,
    mode: Mode,
}

impl Mac {
    /// The computer at `home`, its person logged in, nothing of it loaded
    /// yet: or why it can't be here.
    pub fn boot(scenario: &str, home: &Path, bin: &Path) -> Result<Mac, Unready> {
        let mode = match std::env::var(ASKED).as_deref() {
            Ok("run") => Mode::Run,
            Ok("dry-run") => Mode::DryRun,
            Ok(other) => {
                return Err(Unready::NeverRan(format!(
                    "{ASKED} is run or dry-run, not {other:?}"
                )))
            }
            Err(_) => return Err(Unready::CouldNotJudge(format!(
                "a Mac's computers are agents in this account's own launchd, beside its real svrngs: they run only when asked, {ASKED}=run, as check.sh's acceptance mac step asks (or dry-run, which loads nothing; crates/svrngs/tests/acceptance/mac.rs)"
            ))),
        };
        for (tool, there) in [
            ("/bin/launchctl", Path::new("/bin/launchctl").is_file()),
            ("/usr/sbin/lsof", Path::new("/usr/sbin/lsof").is_file()),
            ("python3 on PATH, a terminal's pty", on_path("python3")),
        ] {
            if !there {
                return Err(Unready::NeverRan(format!("no {tool} here")));
            }
        }
        let id = Command::new("/usr/bin/id").arg("-u").output();
        let uid: u32 = id
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
            .ok_or_else(|| Unready::NeverRan("`id -u` said no account id".into()))?;
        let computer = home.file_name().unwrap().to_string_lossy().into_owned();
        let labels = format!("{SUITE}{}.{scenario}.{computer}.", std::process::id());
        let fit = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        let ours = repo().join("target/acceptance");
        let real = std::env::var_os("HOME").map(PathBuf::from);
        // The refusals: nothing of this computer's may be a real one.
        if !labels.chars().all(fit) {
            return Err(Unready::NeverRan(format!(
                "{labels} is no label launchd takes plainly"
            )));
        }
        if !home.starts_with(&ours) || real.as_deref() == Some(home) {
            return Err(Unready::NeverRan(format!(
                "{} is not a scratch home under {}: never a person's own",
                home.display(),
                ours.display()
            )));
        }
        // Keeper names its agents by this build's seam, or it is not this
        // build's: a Keeper built before it would name `svrngs-keeper-<name>`
        // in the person's own namespace.
        let keeper = std::fs::read(bin.join("svrngs-keeper")).unwrap_or_default();
        if !keeper.windows(LABELS.len()).any(|w| w == LABELS.as_bytes()) {
            return Err(Unready::NeverRan(format!(
                "the svrngs-keeper beside this build reads no {LABELS}, so it would name its agents as a person's: build it, cargo build -p svrngs-keeper, from a tree whose launchd.rs `label` reads it"
            )));
        }
        let path = std::env::var("PATH").unwrap_or_default();
        let user = std::env::var("USER").unwrap_or_default();
        let mut env: Vec<(String, String)> = [
            ("HOME", home.display().to_string()),
            ("USER", user.clone()),
            ("LOGNAME", user),
            ("PATH", format!("{}:{path}", bin.display())),
            ("LANG", "C.UTF-8".into()),
            ("NO_COLOR", "1".into()),
            ("TOKIO_WORKER_THREADS", "4".into()),
            (LABELS, labels.clone()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        env.extend(std::env::var("TMPDIR").ok().map(|t| ("TMPDIR".into(), t)));
        let mac = Mac {
            name: format!("{scenario}/{computer}"),
            home: home.into(),
            agents: home.join("Library/LaunchAgents"),
            labels,
            domain: format!("gui/{uid}"),
            env,
            mode,
        };
        std::fs::create_dir_all(&mac.agents).unwrap();
        mac.said(&format!(
            "labels {}* in {}, plists in {}",
            mac.labels,
            mac.domain,
            mac.agents.display()
        ));
        sweep(&mac);
        let loaded = mac.loaded(&mac.labels);
        if !loaded.is_empty() {
            return Err(Unready::NeverRan(format!(
                "{} already has agents loaded before it started: {loaded:?}",
                mac.labels
            )));
        }
        Ok(mac)
    }

    /// `line` said on stderr, and kept in the computer's `launchctl.log`.
    fn said(&self, line: &str) {
        let mode = match self.mode {
            Mode::Run => "",
            Mode::DryRun => " (dry run)",
        };
        let line = format!("acceptance mac{mode} {}: {line}", self.name);
        eprintln!("{line}");
        use std::io::Write;
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.home.join("launchctl.log"));
        let _ = log.and_then(|mut f| writeln!(f, "{line}"));
    }

    /// `launchctl <args>`, the one way this harness reaches launchd. A
    /// `print` reads, and may name anything. Any other names this
    /// computer's own alone: a label of its [`Mac::labels`] or a plist in
    /// its LaunchAgents; or, to boot out what an earlier run left
    /// ([`sweep`]), a label of this suite's. In a dry run only `print` is
    /// given; the rest is said.
    fn launchctl(&self, args: &[&str]) -> Option<std::process::Output> {
        let reads = args[0].starts_with("print");
        let labelled = |word: &str, prefix: &str| {
            let label = word.strip_prefix(&format!("{}/", self.domain));
            label.is_some_and(|l| l.starts_with(prefix))
        };
        let own = args[1..].iter().all(|word| {
            *word == self.domain
                || labelled(word, &self.labels)
                || (word.ends_with(".plist") && Path::new(word).starts_with(&self.agents))
        });
        let swept = args[0] == "bootout" && args.len() == 2 && labelled(args[1], SUITE);
        assert!(
            reads || (own && args.len() > 1) || swept,
            "{}: launchctl {args:?} names something not this computer's own: refused",
            self.name
        );
        if !reads {
            self.said(&format!("launchctl {}", args.join(" ")));
        }
        if self.mode == Mode::DryRun && !reads {
            return None;
        }
        Some(
            Command::new("/bin/launchctl")
                .args(args)
                .stdin(Stdio::null())
                .output()
                .expect("launchctl runs"),
        )
    }

    /// What `launchctl print <domain>/<label>` says, or none where launchd
    /// has no such service.
    fn print(&self, label: &str) -> Option<String> {
        let out = self.launchctl(&["print", &format!("{}/{label}", self.domain)])?;
        match out.status.code() {
            Some(0) => Some(String::from_utf8_lossy(&out.stdout).into_owned()),
            Some(NOT_LOADED) => None,
            _ => panic!(
                "launchctl print {label}: {}",
                String::from_utf8_lossy(&out.stderr)
            ),
        }
    }

    /// Each service loaded in this account's domain whose label begins
    /// with `prefix`: its label, its pid (0 when it runs not), its last
    /// status, as `launchctl print <domain>` lists them.
    fn services(&self, prefix: &str) -> Vec<(String, u32, String)> {
        let out = self
            .launchctl(&["print", &self.domain])
            .expect("print is given in a dry run too");
        let text = String::from_utf8_lossy(&out.stdout);
        block(&text, "services")
            .iter()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let (pid, status, label) = (words.next()?, words.next()?, words.next()?);
                let pid = pid.parse().ok()?;
                label
                    .starts_with(prefix)
                    .then(|| (label.to_string(), pid, status.to_string()))
            })
            .collect()
    }

    /// The labels loaded that begin with `prefix`.
    fn loaded(&self, prefix: &str) -> Vec<String> {
        self.services(prefix).into_iter().map(|(l, ..)| l).collect()
    }

    /// The agent `label` booted out, once its plist is shown to be one in
    /// this computer's home; none left of it in launchd after.
    fn bootout(&self, label: &str) {
        let Some(shown) = self.print(label) else {
            return;
        };
        let path = field(&shown, "path = ").map(PathBuf::from);
        if !path.as_ref().is_some_and(|p| p.starts_with(&self.home)) {
            self.said(&format!(
                "{label}'s plist {path:?} is not in this computer's home: never booted out"
            ));
            return;
        }
        let Some(out) = self.launchctl(&["bootout", &format!("{}/{label}", self.domain)]) else {
            return;
        };
        if !out.status.success() {
            self.said(&format!(
                "bootout {label}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        // launchctl can return while the teardown is still under way
        // (svrngs-keeper launchd.rs `bootout`).
        let began = Instant::now();
        while self.print(label).is_some() && began.elapsed() < HANG_GUARD {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Every agent of this computer's loaded, booted out, each said first,
    /// as a shutdown stops a person's agents.
    fn power_off(&self) {
        let loaded = self.loaded(&self.labels);
        self.said(&format!("booting out {loaded:?}"));
        for label in loaded {
            self.bootout(&label);
        }
    }

    /// Each agent of this computer's that its person's login loads: every
    /// plist of its labels in its LaunchAgents, loaded as launchd loads a
    /// person's own there at login. A plist there of another label was
    /// written past the seam, and is never loaded.
    fn log_in(&self) -> Result<(), String> {
        let mut plists: Vec<PathBuf> = std::fs::read_dir(&self.agents)
            .map_err(|e| format!("{}: {e}", self.agents.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "plist"))
            .collect();
        plists.sort();
        for plist in plists {
            let stem = plist.file_stem().unwrap().to_string_lossy();
            if !stem.starts_with(&self.labels) {
                return Err(format!(
                    "{} is not of this computer's labels ({}): never loaded",
                    plist.display(),
                    self.labels
                ));
            }
            self.load(&plist)?;
        }
        Ok(())
    }

    /// `launchctl bootstrap <domain> <plist>`, as `svrngs restart` loads
    /// its agent (cli.rs `restart`).
    fn load(&self, plist: &Path) -> Result<(), String> {
        let Some(out) = self.launchctl(&["bootstrap", &self.domain, plist.to_str().unwrap()])
        else {
            return Ok(());
        };
        match out.status.success() {
            true => Ok(()),
            false => Err(format!(
                "launchctl bootstrap {}: {}",
                plist.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        }
    }

    /// The plist svrngs keeps itself at login by, written by svrngs's own
    /// code in a process of its own, where its labels are read as svrngs
    /// reads them (main.rs `keeps_svrngs_here`): its path.
    fn written(&self, program: &Path, root: &Path) -> Result<PathBuf, String> {
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "--ignored",
                "--nocapture",
                "--quiet",
                "keeps_svrngs_here",
                "--",
            ])
            .arg(program)
            .arg(root)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        let said = String::from_utf8_lossy(&out.stdout);
        let entry = said.lines().find_map(|l| l.strip_prefix("entry="));
        entry.map(PathBuf::from).ok_or_else(|| {
            format!(
                "svrngs wrote no login agent: {said}{}",
                String::from_utf8_lossy(&out.stderr)
            )
        })
    }
}

impl Os for Mac {
    fn env(&self) -> Vec<(String, String)> {
        self.env.clone()
    }

    fn keeps_svrngs(&self, program: &Path, root: &Path, log: &Path) -> Result<(), Unready> {
        let plist = self.written(program, root).map_err(Unready::NeverRan)?;
        let mut agent =
            plist::Value::from_file(&plist).map_err(|e| Unready::NeverRan(e.to_string()))?;
        let dict = agent
            .as_dictionary_mut()
            .expect("a plist's top is a dictionary");
        let label = dict
            .get("Label")
            .and_then(|l| l.as_string())
            .unwrap_or_default()
            .to_string();
        // The refusal: svrngs's agent is this computer's own, or none is
        // loaded (svrngs-node job.rs `label`).
        let stem = plist.file_stem().map(|s| s.to_string_lossy().into_owned());
        if !label.starts_with(&self.labels)
            || stem.as_deref() != Some(&label)
            || !plist.starts_with(&self.agents)
        {
            return Err(Unready::NeverRan(format!(
                "svrngs named its login agent {label:?} at {}, not of this computer's labels {} in {}: never loaded",
                plist.display(),
                self.labels,
                self.agents.display()
            )));
        }
        // What its person's launchd gives it: their home, here this
        // computer's; and as on Linux, its words traced at debug into the
        // scenario's log (linux.rs `keeps_svrngs`).
        let vars = dict
            .get_mut("EnvironmentVariables")
            .and_then(|v| v.as_dictionary_mut())
            .expect("svrngs's agent names its variables");
        for (k, v) in self
            .env
            .iter()
            .filter(|(k, _)| ["HOME", LABELS, "TOKIO_WORKER_THREADS"].contains(&k.as_str()))
        {
            vars.insert(k.clone(), v.clone().into());
        }
        vars.insert("RUST_LOG".into(), TRACED.into());
        let log = log.display().to_string();
        dict.insert("StandardOutPath".into(), log.clone().into());
        dict.insert("StandardErrorPath".into(), log.into());
        agent
            .to_file_xml(&plist)
            .map_err(|e| Unready::NeverRan(e.to_string()))?;
        self.said(&format!("svrngs's agent {label} at {}", plist.display()));
        if self.mode == Mode::DryRun {
            self.said(&format!(
                "Keeper's agents, as svrngs asks it: {}svrngs-keeper-<name> at {}/{}svrngs-keeper-<name>.plist, each loaded, booted out and kickstarted by Keeper itself (svrngs-keeper launchd.rs), only where launchd says its plist is that one",
                self.labels,
                self.agents.display(),
                self.labels
            ));
            let _ = self.load(&plist);
            self.power_off();
            return Err(Unready::CouldNotJudge(format!(
                "{ASKED}=dry-run: nothing loaded; {}'s plan is in {}",
                self.name,
                self.home.join("launchctl.log").display()
            )));
        }
        self.load(&plist).map_err(Unready::NeverRan)?;
        // launchd gave it this computer's home and labels, or it is booted
        // out before it reads anything of the person's.
        let shown = self.print(&label).unwrap_or_default();
        let given = block(&shown, "environment");
        let has = |k: &str, v: &str| given.iter().any(|l| l.trim() == format!("{k} => {v}"));
        if !has("HOME", &self.home.display().to_string()) || !has(LABELS, &self.labels) {
            self.bootout(&label);
            return Err(Unready::NeverRan(format!(
                "launchd gave {label} not this computer's HOME and {LABELS}: {given:?}"
            )));
        }
        Ok(())
    }

    fn listeners(&self, port: u16) -> Vec<Listener> {
        let out = Command::new("/usr/sbin/lsof")
            .args(["-nP", "-a", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fp"])
            .output()
            .expect("lsof runs");
        let services = self.services(&self.labels);
        let mut found: Vec<Listener> = Vec::new();
        let pids = String::from_utf8_lossy(&out.stdout);
        for pid in pids
            .lines()
            .filter_map(|l| l.strip_prefix('p')?.parse::<u32>().ok())
        {
            // The agent whose process it is, or one it descends from.
            let line = lineage(pid);
            let job = services
                .iter()
                .find(|(_, root, _)| *root != 0 && line.contains(root))
                .map(|(label, ..)| label.clone());
            let listener = Listener { pid, job };
            if !found.contains(&listener) {
                found.push(listener);
            }
        }
        found
    }

    fn job(&self, name: &str) -> Job {
        assert!(
            name.starts_with(&self.labels),
            "{name} is not {}'s",
            self.name
        );
        let shown = self.print(name).unwrap_or_default();
        let said: BTreeMap<String, String> = shown
            .lines()
            .filter_map(|l| l.strip_prefix('\t')?.split_once(" = "))
            .filter(|(k, _)| !k.starts_with(['\t', ' ']))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let field = |k: &str| said.get(k).map(String::as_str).unwrap_or_default();
        let pid = field("pid").parse().ok().filter(|p| *p != 0);
        let running = field("state") == "running" && pid.is_some();
        // This run: its process, by its pid and the time it started.
        let run = pid.filter(|_| running).map(|pid: u32| {
            let started = Command::new("/bin/ps")
                .args(["-o", "lstart=", "-p", &pid.to_string()])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            format!("{pid} {started}")
        });
        Job {
            name: name.into(),
            running,
            run,
            pid,
            // launchd counts each start; the first is none again.
            restarts: field("runs").parse::<u32>().unwrap_or(0).saturating_sub(1),
            at_login: self.at_login(name),
            said,
        }
    }

    fn jobs(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .services(&self.labels)
            .into_iter()
            .map(|(label, pid, status)| {
                format!(
                    "{label} {} {status}",
                    if pid == 0 { "stopped" } else { "running" }
                )
            })
            .collect();
        for file in std::fs::read_dir(&self.agents)
            .into_iter()
            .flatten()
            .flatten()
        {
            all.push(format!("file {}", file.file_name().to_string_lossy()));
        }
        all.sort();
        all
    }

    fn by_hand(&self, argv: &[&str], folder: &Path) -> Child {
        // A terminal's process, which no agent of the person's keeps.
        Command::new(argv[0])
            .args(&argv[1..])
            .current_dir(folder)
            .env_clear()
            .envs(self.env.iter().cloned())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the program runs")
    }

    fn restart(&mut self) -> Result<(), String> {
        self.power_off();
        self.log_in()
    }

    fn stop_for_good(&self, name: &str) {
        assert!(
            name.starts_with(&self.labels),
            "{name} is not {}'s",
            self.name
        );
        // As its person does: booted out, and its plist taken away.
        self.bootout(name);
        let plist = self.agents.join(format!("{name}.plist"));
        self.said(&format!("removing {}", plist.display()));
        std::fs::remove_file(&plist).unwrap_or_else(|e| panic!("{}: {e}", plist.display()));
    }

    fn cannot_bound(&self) -> Option<String> {
        Some("launchd bounds no program's cores or memory, and Keeper says so (svrngs-keeper rules.rs `Under::Agent`)".into())
    }
}

impl Mac {
    /// Whether its person's login starts `label`: its plist in their
    /// LaunchAgents, to be loaded and run there, and not disabled.
    fn at_login(&self, label: &str) -> bool {
        let plist = self.agents.join(format!("{label}.plist"));
        let runs = plist::Value::from_file(&plist).ok().and_then(|p| {
            let p = p.into_dictionary()?;
            p.get("RunAtLoad")?.as_boolean()
        });
        let out = self.launchctl(&["print-disabled", &self.domain]);
        let disabled = out.is_some_and(|o| {
            let key = format!("\"{label}\" => disabled");
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim() == key)
        });
        runs == Some(true) && !disabled
    }
}

impl Drop for Mac {
    fn drop(&mut self) {
        // Only its own, each said first.
        self.power_off();
    }
}

/// Once each run: the agents an earlier run of this suite left loaded,
/// its process gone (a test killed, not ended), booted out, each said
/// first: a label of this suite's, of a run whose process is gone, its
/// plist under `target/acceptance`. A dry run says them only.
fn sweep(mac: &Mac) {
    static SWEPT: OnceLock<()> = OnceLock::new();
    SWEPT.get_or_init(|| {
        let ours = repo().join("target/acceptance");
        for label in mac.loaded(SUITE) {
            let run = label[SUITE.len()..]
                .split('.')
                .next()
                .and_then(|p| p.parse::<u32>().ok());
            let alive = run.is_some_and(|pid| {
                let ps = Command::new("/bin/ps")
                    .args(["-p", &pid.to_string()])
                    .output();
                ps.is_ok_and(|o| o.status.success())
            });
            let shown = mac.print(&label).unwrap_or_default();
            let path = field(&shown, "path = ").map(PathBuf::from);
            if alive || !path.as_ref().is_some_and(|p| p.starts_with(&ours)) {
                continue;
            }
            mac.said(&format!(
                "left by an earlier run: {label}, its plist {path:?}"
            ));
            if let Some(out) = mac.launchctl(&["bootout", &format!("{}/{label}", mac.domain)]) {
                mac.said(&format!("bootout {label}: {}", out.status));
            }
        }
    });
}

/// `pid` and each process it descends from, as `ps` says them.
fn lineage(pid: u32) -> Vec<u32> {
    let mut line = vec![pid];
    while line.len() < 64 {
        let out = Command::new("/bin/ps")
            .args(["-o", "ppid=", "-p", &line.last().unwrap().to_string()])
            .output();
        match out
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        {
            Some(parent) if parent > 1 => line.push(parent),
            _ => break,
        }
    }
    line
}

/// The lines of `launchctl print`'s block `name` (`\tname = {` to its `\t}`).
fn block<'a>(shown: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("\t{name} = {{");
    shown
        .lines()
        .skip_while(|l| *l != open)
        .skip(1)
        .take_while(|l| *l != "\t}")
        .collect()
}

/// A top-level property of a `launchctl print`.
fn field<'a>(shown: &'a str, key: &str) -> Option<&'a str> {
    shown
        .lines()
        .find_map(|l| l.strip_prefix('\t')?.strip_prefix(key))
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// svrngs's [`crate::svrngs_here`] on a Mac, first: an svrngs of this
/// suite's (its labels set) runs only in a home under `target/acceptance`,
/// so one launchd started with the person's own home ends before it reads
/// anything there.
pub fn guard() {
    let labelled = std::env::var(LABELS).is_ok_and(|l| l.starts_with(SUITE));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if labelled
        && !home
            .as_ref()
            .is_some_and(|h| h.starts_with(repo().join("target/acceptance")))
    {
        eprintln!("svrngs-acceptance: HOME {home:?} is no scratch home of this suite's: ended before it read anything");
        std::process::exit(0);
    }
}

/// What `svrngs` writes to keep itself running at login (login.rs `keep`),
/// over the data dir and program given after `--`, in this process's
/// home and by its labels: where it wrote it, said as `entry=<path>`.
pub fn keeps_svrngs_here() -> ! {
    guard();
    let mut given = std::env::args().skip_while(|a| a != "--").skip(1);
    let (program, root) = (
        given.next().expect("a program"),
        given.next().expect("a data dir"),
    );
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    match svrngs::login::keep(&home, Path::new(&root), Path::new(&program)) {
        Ok(_) => println!("entry={}", svrngs::login::file(&home).display()),
        Err(e) => {
            eprintln!("svrngs's login agent: {e}");
            std::process::exit(1)
        }
    }
    std::process::exit(0)
}

/// A computer of this suite's that only says what it would load, for
/// [`Mac::launchctl`]'s refusals: it is refused before launchctl runs.
#[cfg(test)]
fn said_only() -> Mac {
    let home = repo().join("target/acceptance/launchctl_refuses/ana");
    std::fs::create_dir_all(&home).unwrap();
    Mac {
        name: "launchctl_refuses/ana".into(),
        agents: home.join("Library/LaunchAgents"),
        home,
        labels: format!("{SUITE}1.launchctl_refuses.ana."),
        domain: "gui/502".into(),
        env: Vec::new(),
        mode: Mode::DryRun,
    }
}

/// launchctl is never asked to boot out a person's own svrngs.
#[test]
#[should_panic(expected = "names something not this computer's own: refused")]
fn launchctl_refuses_a_person_s_own_svrngs() {
    said_only().launchctl(&["bootout", "gui/502/sh.svrnme.svrngs"]);
}

/// Nor to load a plist outside the computer's own LaunchAgents, even of
/// its own label: a person's own, by its path.
#[test]
#[should_panic(expected = "names something not this computer's own: refused")]
fn launchctl_refuses_a_plist_not_in_its_home() {
    let mac = said_only();
    let real = format!(
        "/Users/sam/Library/LaunchAgents/{}sh.svrnme.svrngs.plist",
        mac.labels
    );
    mac.launchctl(&["bootstrap", "gui/502", &real]);
}

/// What is its own it gives, and in a dry run only says.
#[test]
fn launchctl_says_its_own_in_a_dry_run() {
    let mac = said_only();
    let label = format!("gui/502/{}sh.svrnme.svrngs", mac.labels);
    assert!(mac.launchctl(&["bootout", &label]).is_none());
    let plist = mac
        .agents
        .join(format!("{}sh.svrnme.svrngs.plist", mac.labels));
    assert!(mac
        .launchctl(&["bootstrap", "gui/502", plist.to_str().unwrap()])
        .is_none());
    let log = std::fs::read_to_string(mac.home.join("launchctl.log")).unwrap();
    assert!(log.contains(&format!("launchctl bootout {label}")), "{log}");
}
