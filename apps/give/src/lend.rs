//! Lending an app's door through svrngs: `svrngs share` and `svrngs
//! unshare`, the commands a person runs (CHARTER fence 4). Give stores no
//! lend of its own: the svrngs running here lends it from the moment
//! `share` returns, keeps it across its own restarts, and stops when
//! `unshare` does (GIVE.md §7a).

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;

use crate::card::Protocol;

#[derive(Debug, thiserror::Error)]
pub enum LendError {
    #[error("svrngs's command could not be run as {program}: {why}")]
    Spawn { program: String, why: String },
    #[error("svrngs {args} exited {code}: {said}")]
    Failed { args: String, code: i32, said: String },
}

/// What runs svrngs's command: the program a person runs, or a test's
/// stand-in that answers as it does (apps/give/tests/fake).
pub trait Runs: std::fmt::Debug + Send + Sync {
    /// `svrngs <args>`, an empty line on its input: its exit code, none
    /// where a signal ended it, and what it said, its output then its
    /// errors.
    fn run(&self, args: &[&str]) -> Result<(Option<i32>, String), LendError>;
}

/// svrngs's program.
#[derive(Debug)]
struct Program(OsString);

impl Runs for Program {
    fn run(&self, args: &[&str]) -> Result<(Option<i32>, String), LendError> {
        let spawn = |e: std::io::Error| LendError::Spawn {
            program: self.0.to_string_lossy().to_string(),
            why: e.to_string(),
        };
        let mut child = (Command::new(&self.0).args(args))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(spawn)?;
        // `share` asks for the password a service takes, if any: an app give
        // keeps takes none from svrngs, so the answer is an empty line.
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"\n");
        }
        let out = child.wait_with_output().map_err(spawn)?;
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Ok((out.status.code(), said))
    }
}

/// Whether the lend svrngs names as made from a port is Give's own to move.
pub type Ours<'a> = &'a dyn Fn(u16) -> bool;

/// svrngs's command: `svrngs` on the PATH, as a person runs it, or what a
/// test gives it.
#[derive(Debug, Clone)]
pub struct Svrngs {
    runs: Arc<dyn Runs>,
}

impl Default for Svrngs {
    fn default() -> Svrngs {
        Svrngs::by(Arc::new(Program("svrngs".into())))
    }
}

impl Svrngs {
    /// The svrngs command `runs` answers for.
    pub fn by(runs: Arc<dyn Runs>) -> Svrngs {
        Svrngs { runs }
    }

    fn run(&self, args: &[&str]) -> Result<String, LendError> {
        let (code, said) = self.runs.run(args)?;
        tracing::debug!(?args, code, said, "svrngs: ran");
        if code != Some(0) {
            return Err(LendError::Failed {
                args: args.join(" "),
                code: code.unwrap_or(-1),
                said: said.trim().to_string(),
            });
        }
        Ok(said)
    }

    /// Lend what listens on this computer's `port` as `name` to `group`, by
    /// its id, the one group that keeps it: a page for an HTTP door, a port
    /// as it is for a TCP or UDP one. svrngs refusing the name as lent from
    /// another port of the same kind, which svrngs names (crates/svrngs-node/
    /// src/share.rs `Taken`), the lend is moved here with `--replace` only
    /// where `ours` says that port's lend is Give's own (keep.rs `start`).
    /// Any other stays refused: it may be the person's.
    pub fn share(&self, port: u16, name: &str, door: Protocol, group: &str, ours: Ours) -> Result<(), LendError> {
        let port = port.to_string();
        let mut args = vec![
            "share",
            port.as_str(),
            "--name",
            name,
            "--program",
            name,
            "--group",
            group,
        ];
        let (kind, flag) = match door {
            Protocol::Http => ("", None),
            Protocol::Tcp => ("TCP ", Some("--tcp")),
            Protocol::Udp => ("UDP ", Some("--udp")),
        };
        args.extend(flag);
        let lent = self.run(&args);
        let Err(LendError::Failed { code: 1, said, .. }) = &lent else {
            return lent.map(drop);
        };
        let from = format!("{name} is already shared from {kind}port ");
        let at = said.split_once(&from).and_then(|(_, rest)| rest.split_once(": "));
        let at = at.and_then(|(at, _)| at.parse::<u16>().ok());
        let mine = at.is_some_and(ours);
        tracing::debug!(name, ?at, mine, "svrngs: refused; moved only if Give's own");
        if mine {
            args.push("--replace");
            return self.run(&args).map(drop);
        }
        lent.map(drop)
    }

    /// Stop lending `name`.
    pub fn unshare(&self, name: &str) -> Result<(), LendError> {
        self.run(&["unshare", name]).map(drop)
    }
}
