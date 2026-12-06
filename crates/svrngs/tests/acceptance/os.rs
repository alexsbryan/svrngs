//! A computer's operating system as a scenario reaches it ([`Os`]), and
//! what its tools say: the one boundary between a scenario and a real
//! system, read by acceptance's computers (computer.rs) and, on Linux, by
//! the scenes' (scenes/people.rs). Moved whole from computer.rs.

use std::collections::BTreeMap;
use std::path::Path;

/// One computer's operating system, real: powered and read by the harness
/// as its person's own tools read it, and by nothing else. A scenario never
/// reaches it but through its computer (computer.rs `Computer`).
pub trait Os: Send + Sync {
    /// Every variable a program this computer's person starts is given:
    /// their `HOME`, `USER`, `PATH`, and the address of their own manager.
    fn env(&self) -> Vec<(String, String)>;

    /// svrngs at `program`, over the data dir `root`, kept running whenever
    /// its person logs in, as `svrngs` keeps itself (login.rs `keep`), and
    /// started now as `svrngs restart` starts it. Its words go to `log`,
    /// and `env` is set for it after the harness's own.
    fn keeps_svrngs(
        &self,
        program: &Path,
        root: &Path,
        log: &Path,
        env: &[(&str, String)],
    ) -> Result<(), String>;

    /// Each process listening on TCP `port` on loopback, and the job it
    /// runs in, as the OS's own tool says it (`ss --cgroup`; `lsof`).
    fn listeners(&self, port: u16) -> Vec<Listener>;

    /// The job `name` as the OS's own tool says it now: `systemctl --user
    /// show`; `launchctl print`.
    fn job(&self, name: &str) -> Job;

    /// Every job this person's manager knows, each with its state and
    /// whether it starts at login: two of these equal say nothing changed.
    fn jobs(&self) -> Vec<String>;

    /// `argv` started in `folder` as a person's terminal starts it: in no
    /// job of the person's manager that keeps it.
    fn by_hand(&self, argv: &[&str], folder: &Path) -> std::process::Child;

    /// The computer shut down cleanly and started again, and its person
    /// logged in: every job stopped as a shutdown stops it, the runtime
    /// state gone, and what starts at login started.
    fn restart(&mut self) -> Result<(), String>;

    /// `run` kept running whenever its person logs in, and started now,
    /// as an install keeps a program it puts beside svrngs (web/install.sh
    /// `keep`): `env` its own, its words to `log`, started again if it
    /// fails, and waited for as it stops.
    fn keeps(
        &self,
        name: &str,
        run: &[String],
        env: &[(&str, String)],
        log: &Path,
    ) -> Result<(), String>;

    /// The power cut: every process of the computer's gone at once, none
    /// told, its network with it.
    fn cut_power(&mut self);

    /// Powered on after [`Os::cut_power`], its person logged in: the
    /// runtime state gone, and what starts at login started.
    fn boot(&mut self) -> Result<(), String>;

    /// The job `name` stopped, and never started at login again, by the
    /// person's own tool.
    fn stop_for_good(&self, name: &str);

    /// Why this computer can't bound a job's cores and memory, if it can't:
    /// on Linux, no cpu or memory controller handed to its manager.
    fn cannot_bound(&self) -> Option<String>;

    /// The job `name` told `what`, as the person's own tool tells it
    /// (`systemctl --user`; `launchctl`): once it has, or why not.
    fn tell(&self, name: &str, what: Tell) -> Result<(), String>;
}

/// What a person's tool tells a job.
#[derive(Debug, Clone, Copy)]
pub enum Tell {
    Stop,
    Restart,
    /// Its manager reads the files it is made from again, its drop-ins too.
    Reload,
}

/// Why a scenario can't run here: on another system, could-not-judge
/// (check.sh says it apart); where this system can but lacks what it needs,
/// never-ran, with what is missing and how to get it (AGENTS.md 6).
pub enum Unready {
    #[cfg_attr(
        target_os = "linux",
        allow(dead_code, reason = "said off Linux, until a Mac's Os stands")
    )]
    CouldNotJudge(String),
    NeverRan(String),
}

/// A process listening on a port, and the job it runs in, if any: none
/// for a program started by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub pid: u32,
    pub job: Option<String>,
}

/// A job as the OS's own tool says it.
#[derive(Debug, Clone)]
pub struct Job {
    pub name: String,
    /// It runs now.
    pub running: bool,
    /// This run's id (systemd's InvocationID): a new one is a new start.
    pub run: Option<String>,
    pub pid: Option<u32>,
    /// How many times the OS started it again by itself.
    pub restarts: u32,
    /// It starts when its person logs in.
    pub at_login: bool,
    /// Everything the tool said of it, as it said it.
    pub said: BTreeMap<String, String>,
}

/// How often Give copies what it keeps into the group's folder, in
/// seconds: `GIVE_TEST_EVERY`, read by the node's custody and by a
/// release's Give program (its main.rs `run_keep`), a few of their 2 s
/// rounds, so a scenario's copies come in seconds, not Give's five minutes.
pub const GIVE_EVERY: u64 = 6;

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
