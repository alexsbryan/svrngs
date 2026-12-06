//! A computer's OS as a scenario reaches it ([`Os`]) and what its tools say: the one boundary to a real system, used by
//! computer.rs and scenes/people.rs.

use std::collections::BTreeMap;
use std::path::Path;

/// One real computer's OS, powered and read only as its person's own tools read it; a scenario reaches it only through
/// its `Computer`.
pub trait Os: Send + Sync {
    /// Every variable a program this computer's person starts is given:
    /// their `HOME`, `USER`, `PATH`, and the address of their own manager.
    fn env(&self) -> Vec<(String, String)>;

    /// svrngs at `program` over `root`, kept running at login (login.rs `keep`) and started now as `svrngs restart`
    /// does; words to `log`, `env` set last.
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

    /// Shut down cleanly and start again, the person logged in: every job stopped, the runtime state gone, and what
    /// starts at login started.
    fn restart(&mut self) -> Result<(), String>;

    /// `run` kept running at login and started now, as web/install.sh `keep` does: its own `env`, words to `log`,
    /// restarted on failure, waited for to stop.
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

/// Why a scenario can't run here: on another system, could-not-judge; on this one lacking what it needs, never-ran,
/// naming what's missing (AGENTS.md 6).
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

/// Seconds between Give's copies to the group's folder (`GIVE_TEST_EVERY`, read by custody and a release's Give):
/// seconds, not Give's five minutes.
pub const GIVE_EVERY: u64 = 6;

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
