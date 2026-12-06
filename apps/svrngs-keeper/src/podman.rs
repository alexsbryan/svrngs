//! podman's command line, give's only way to podman (GIVE.md §9). Each call is one short command with empty input, so
//! it never waits on a terminal.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum PodmanError {
    #[error("Podman is not installed on this computer ({0})")]
    Missing(String),
    #[error("`podman {command}` exited {status}: {stderr}")]
    Failed {
        command: String,
        status: i32,
        stderr: String,
    },
}

/// What runs podman's command line: podman itself or a test's stand-in (tests/fake); the one place a podman command
/// leaves the runtime.
pub trait Runs: std::fmt::Debug + Send + Sync {
    /// `podman <args>`, with `env` added to its environment: its exit
    /// status, its output and its errors, or why it could not be run.
    fn run(&self, args: &[&str], env: &[(OsString, OsString)]) -> Result<(i32, String, String), String>;
}

/// A podman program, run with nothing on its input, in `dir`: a conmon writes `oom` where podman started, once wherever
/// svrngs was.
#[derive(Debug)]
struct Program(OsString, bool, PathBuf);

impl Runs for Program {
    fn run(&self, args: &[&str], env: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
        let mut process = Command::new(&self.0);
        if self.1 {
            process.arg("--remote=false");
        }
        let out = process
            .current_dir(&self.2)
            .args(args)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{} in {}: {e}", self.0.to_string_lossy(), self.2.display()))?;
        let status = out.status.code().unwrap_or(-1);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        );
        Ok((status, stdout, stderr))
    }
}

/// The podman give runs: `podman` on the PATH, another program, or what
/// a test gives it, with what it adds to podman's environment.
#[derive(Debug, Clone)]
pub struct Podman {
    runs: Arc<dyn Runs>,
    env: Vec<(OsString, OsString)>,
}

impl Podman {
    /// `program`, each call run in `dir`.
    pub fn at(program: impl Into<OsString>, dir: &Path) -> Podman {
        Podman::by(Arc::new(Program(program.into(), false, dir.into())))
    }

    /// The service's sockets must belong to this machine, not a remote engine. Each call runs in `dir`.
    pub fn local(dir: &Path) -> Podman {
        Podman::by(Arc::new(Program("/usr/bin/podman".into(), true, dir.into())))
    }

    /// The podman `runs` answers for.
    pub fn by(runs: Arc<dyn Runs>) -> Podman {
        Podman { runs, env: Vec::new() }
    }

    /// The same podman, run with `key` set to `value`.
    pub fn with(&self, key: &str, value: impl Into<OsString>) -> Podman {
        let mut with = self.clone();
        with.env.push((key.into(), value.into()));
        with
    }

    /// Run it; its output, trimmed, when it exits 0.
    pub fn run(&self, args: &[&str]) -> Result<String, PodmanError> {
        let (status, out, err) = self.exec(args)?;
        if status != 0 {
            return Err(PodmanError::Failed {
                command: args.join(" "),
                status,
                stderr: err.trim().to_string(),
            });
        }
        Ok(out.trim().to_string())
    }

    /// For podman's yes-or-no verbs (`exists`, `healthcheck run`): exit 0 is
    /// yes and 1 is no; anything else is a failure, never a no.
    pub fn answers(&self, args: &[&str]) -> Result<bool, PodmanError> {
        match self.exec(args)? {
            (0, ..) => Ok(true),
            (1, ..) => Ok(false),
            (status, _, err) => Err(PodmanError::Failed {
                command: args.join(" "),
                status,
                stderr: err.trim().to_string(),
            }),
        }
    }

    fn exec(&self, args: &[&str]) -> Result<(i32, String, String), PodmanError> {
        let (status, stdout, stderr) = self.runs.run(args, &self.env).map_err(PodmanError::Missing)?;
        tracing::debug!(command = args.join(" "), runs = ?self.runs, status, stderr = stderr.trim(), "podman");
        Ok((status, stdout, stderr))
    }
}
