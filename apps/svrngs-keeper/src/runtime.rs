//! One card's app in rootless podman: health, snapshot, restore, remove. No group or svrngs type (GIVE.md §7a, decision
//! 1); svrngs starts and stops it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::card::{Card, Service, Transport};
use crate::podman::{Podman, PodmanError};

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error(transparent)]
    Podman(#[from] PodmanError),
    #[error("{0} is not a name give runs an app under: lowercase letters, digits and -, at most 40")]
    Name(String),
    /// Podman runs as root on this computer, or in its machine on a Mac
    /// (`RootfulMachine`): nothing is started, copied or restored there
    /// ([`rootless`]).
    #[error(
        "Podman runs as root here, and apps are kept only in rootless Podman. Run it as your own user, not as root or with sudo."
    )]
    Rootful,
    #[error(
        "Podman's machine runs as root, and apps are kept only in rootless Podman. Make it rootless: podman machine stop, then podman machine set --rootful=false, then podman machine start."
    )]
    RootfulMachine,
    #[error("{path}: {why}")]
    File { path: PathBuf, why: String },
    #[error(
        "{snapshot}: another version of its card wrote it ({wrote}), and this is {runs}; a copy is started only by the version that wrote it"
    )]
    OtherCard {
        snapshot: PathBuf,
        wrote: String,
        runs: String,
    },
}

/// The name an app runs under: its pod and the prefix of its containers and volumes (tests use `svrngs-test-*`).
/// Ordered, so a keep map holds each once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    pub fn new(name: &str) -> Result<Name, RunError> {
        let ok = (1..=40).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !name.starts_with('-');
        if ok {
            Ok(Name(name.to_string()))
        } else {
            Err(RunError::Name(name.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How a snapshot's copy was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// The filesystem shares the blocks: milliseconds, whatever the size.
    Reflink,
    /// The filesystem has no reflink (ext4), so the app stays paused as
    /// long as the copy takes.
    Plain,
}

/// A snapshot on disk: `<volume>.tar` per state volume, `<volume>.root` (owner, mode), `card` ([`Card::version`]),
/// `compose.yaml` ([`Card::text`]).
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub dir: PathBuf,
    pub copies: Vec<(String, Made)>,
    /// How long the app was paused.
    pub paused: Duration,
}

/// What an app is doing now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    Healthy,
    /// Running, and its healthcheck has not passed yet.
    Starting {
        service: String,
    },
    Exited {
        service: String,
        code: i32,
    },
}

/// One card, kept under one name.
pub struct App<'a> {
    podman: &'a Podman,
    card: &'a Card,
    name: Name,
}

impl<'a> App<'a> {
    pub fn new(podman: &'a Podman, card: &'a Card, name: Name) -> App<'a> {
        App { podman, card, name }
    }

    fn container(&self, service: &Service) -> String {
        format!("{}-{}", self.name.0, service.name)
    }

    fn volume(&self, volume: &str) -> String {
        format!("{}-{volume}", self.name.0)
    }

    /// Whether each service runs and passes its healthcheck now; one with no healthcheck, in its card or its image, is
    /// healthy while it runs.
    pub fn health(&self) -> Result<Health, RunError> {
        for s in &self.card.services {
            let c = self.container(s);
            let state = self.podman.run(&[
                "container",
                "inspect",
                "--format",
                "{{.State.Status}} {{.State.ExitCode}}",
                &c,
            ])?;
            let (status, code) = state.split_once(' ').unwrap_or((&state, "0"));
            if matches!(status, "exited" | "stopped" | "dead") {
                tracing::debug!(service = s.name, status, code, "not running");
                return Ok(Health::Exited {
                    service: s.name.clone(),
                    code: code.parse().unwrap_or(-1),
                });
            }
            if status != "running" {
                tracing::debug!(service = s.name, status, "not running yet");
                return Ok(Health::Starting {
                    service: s.name.clone(),
                });
            }
            if self
                .podman
                .run(&["container", "inspect", "--format", "{{json .Config.Healthcheck}}", &c])?
                == "null"
            {
                tracing::debug!(service = s.name, "no healthcheck, so running is healthy");
                continue;
            }
            if !self.podman.answers(&["healthcheck", "run", &c])? {
                tracing::debug!(service = s.name, "its healthcheck has not passed");
                return Ok(Health::Starting {
                    service: s.name.clone(),
                });
            }
        }
        Ok(Health::Healthy)
    }

    /// Snapshots state volumes into a new dir under `into`, named by `stamp`; a running pod is paused only while podman
    /// copies. The dir is whole or absent.
    #[expect(clippy::disallowed_methods, reason = "a snapshot times its pause")]
    pub fn snapshot_at(&self, into: &Path, stamp: fn() -> u128) -> Result<Snapshot, RunError> {
        let shell = rootless(self.podman)?;
        let stamp = stamp();
        let partial = into.join(format!(".{stamp}.partial"));
        std::fs::create_dir_all(&partial).map_err(|e| file(&partial, e))?;
        let name = self.name.as_str();
        let paused = Instant::now();
        let live = self.podman.answers(&["pod", "exists", name])?;
        tracing::debug!(app = name, live, "a pod to pause while it is copied, or none");
        if live {
            self.podman.run(&["pod", "pause", name])?;
        }
        let copies: Result<Vec<_>, RunError> = self
            .card
            .state
            .iter()
            .map(|v| Ok((v.clone(), self.copy(&shell, v)?, self.root_of(&shell, &self.volume(v))?)))
            .collect();
        let unpaused = if live {
            self.podman.run(&["pod", "unpause", name]).map(drop)
        } else {
            Ok(())
        };
        let paused = paused.elapsed();
        let copies = copies?;
        unpaused?;
        tracing::debug!(app = name, ?paused, ?copies, "paused for the copy");
        for (v, _, root) in &copies {
            let at = partial.join(format!("{v}.root"));
            std::fs::write(&at, root).map_err(|e| file(&at, e))?;
        }
        let at = partial.join("card");
        std::fs::write(&at, &self.card.version).map_err(|e| file(&at, e))?;
        let at = partial.join(CARD);
        std::fs::write(&at, &self.card.text).map_err(|e| file(&at, e))?;
        let copies = copies.into_iter().map(|(v, copy, _)| (v, copy)).collect();
        for v in &self.card.state {
            let tar = partial.join(format!("{v}.tar"));
            let copy = format!("{}-snapshot", self.volume(v));
            self.podman
                .run(&["volume", "export", "--output", &tar.to_string_lossy(), &copy])?;
            self.podman.run(&["volume", "rm", &copy])?;
        }
        let dir = into.join(stamp.to_string());
        std::fs::rename(&partial, &dir).map_err(|e| file(&dir, e))?;
        tracing::debug!(app = name, dir = %dir.display(), "snapshot written");
        Ok(Snapshot { dir, copies, paused })
    }

    fn mountpoint(&self, volume: &str) -> Result<String, RunError> {
        Ok(self
            .podman
            .run(&["volume", "inspect", "--format", "{{.Mountpoint}}", volume])?)
    }

    /// A volume folder's `uid:gid:mode`, which `podman volume export` omits from its tar: an app running as its own
    /// user writes there only if restored.
    fn root_of(&self, shell: &[&str], volume: &str) -> Result<String, RunError> {
        let mount = self.mountpoint(volume)?;
        let args: Vec<&str> = shell
            .iter()
            .copied()
            .chain(["stat", "-c", "%u:%g:%a", &mount])
            .collect();
        Ok(self.podman.run(&args)?)
    }

    /// Copy one volume to `<volume>-snapshot`: a reflink if the filesystem
    /// takes one, else a plain copy into a fresh volume.
    fn copy(&self, shell: &[&str], volume: &str) -> Result<Made, RunError> {
        let (from, to) = (self.volume(volume), format!("{}-snapshot", self.volume(volume)));
        let from = self.mountpoint(&from)?;
        for (copy, flag) in [(Made::Reflink, "--reflink=always"), (Made::Plain, "--reflink=never")] {
            if self.podman.answers(&["volume", "exists", &to])? {
                self.podman.run(&["volume", "rm", &to])?;
            }
            self.podman.run(&["volume", "create", &to])?;
            let into = self.mountpoint(&to)?;
            let (src, dst) = (format!("{from}/."), format!("{into}/"));
            let args: Vec<&str> = shell.iter().copied().chain(["cp", "-a", flag, &src, &dst]).collect();
            match (copy, self.podman.run(&args)) {
                (_, Ok(_)) => return Ok(copy),
                (Made::Reflink, Err(why)) => tracing::debug!(volume, %why, "no reflink here, so a plain copy"),
                (Made::Plain, Err(why)) => return Err(why.into()),
            }
        }
        unreachable!("the plain copy returns")
    }

    /// Unpauses containers a killed snapshot left paused, whatever the pod's state: `pod stop` keeps them paused, `pod
    /// rm` refuses (podman 6.0.1).
    fn unpause(&self, target: &str) -> Result<(), RunError> {
        let pod = format!("pod={target}");
        let args = [
            "ps",
            "--all",
            "--filter",
            &pod,
            "--filter",
            "status=paused",
            "--format",
            "{{.Names}}",
        ];
        let paused = self.podman.run(&args)?;
        tracing::debug!(app = target, paused, "the pod's paused containers, unpaused");
        for c in paused.lines().filter(|c| !c.is_empty()) {
            self.podman.run(&["unpause", c])?;
        }
        Ok(())
    }

    /// Replace each state volume with the snapshot's, folder owner and mode included; the app is stopped. Another card
    /// version's snapshot is refused first.
    pub fn restore(&self, snapshot: &Path) -> Result<(), RunError> {
        let at = snapshot.join("card");
        let wrote = std::fs::read_to_string(&at).map_err(|e| file(&at, e))?;
        if wrote != self.card.version {
            tracing::debug!(snapshot = %snapshot.display(), wrote, runs = self.card.version, "refused: another version of the card wrote the snapshot");
            return Err(RunError::OtherCard {
                snapshot: snapshot.to_path_buf(),
                wrote,
                runs: self.card.version.clone(),
            });
        }
        let shell = rootless(self.podman)?;
        for v in &self.card.state {
            let (tar, root) = (snapshot.join(format!("{v}.tar")), snapshot.join(format!("{v}.root")));
            let owner = std::fs::read_to_string(&root).map_err(|e| file(&root, e))?;
            let parts: Vec<&str> = owner.trim().split(':').collect();
            let digits = (parts.iter()).all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            let ([uid, gid, mode], true) = (parts.as_slice(), digits) else {
                return Err(RunError::File {
                    path: root,
                    why: format!("{owner} is not uid:gid:mode"),
                });
            };
            if !tar.is_file() {
                return Err(RunError::File {
                    path: tar,
                    why: format!("the snapshot has no copy of {v}"),
                });
            }
            let volume = self.volume(v);
            if self.podman.answers(&["volume", "exists", &volume])? {
                self.podman.run(&["volume", "rm", &volume])?;
            }
            self.podman.run(&["volume", "create", &volume])?;
            self.podman
                .run(&["volume", "import", &volume, &tar.to_string_lossy()])?;
            let mount = self.mountpoint(&volume)?;
            let owner = format!("{uid}:{gid}");
            for change in [["chown", owner.as_str(), &mount], ["chmod", mode, &mount]] {
                self.podman
                    .run(&shell.iter().copied().chain(change).collect::<Vec<_>>())?;
            }
            tracing::debug!(volume, snapshot = %snapshot.display(), "restored");
        }
        Ok(())
    }

    /// Remove the app: its pod, containers and every volume, state included.
    pub fn remove(&self) -> Result<(), RunError> {
        let name = self.name.as_str();
        if self.podman.answers(&["pod", "exists", name])? {
            // Stop then rm: `pod rm --force` on a running pod exited 125 in netavark teardown and left the pod (podman
            // 6.0.1, Mac, 2026-10-26).
            self.unpause(name)?;
            self.podman.run(&["pod", "stop", "--time", "0", name])?;
            self.podman.run(&["pod", "rm", name])?;
        }
        for v in &self.card.volumes {
            for v in [self.volume(v), format!("{}-snapshot", self.volume(v))] {
                if self.podman.answers(&["volume", "exists", &v])? {
                    self.podman.run(&["volume", "rm", "--force", &v])?;
                }
            }
        }
        Ok(())
    }
}

/// A port nothing on this computer's loopback holds now, for a door.
pub fn free_port(transport: Transport) -> std::io::Result<u16> {
    match transport {
        Transport::Tcp => std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()
            .map(|a| a.port()),
        Transport::Udp => std::net::UdpSocket::bind("127.0.0.1:0")?.local_addr().map(|a| a.port()),
    }
}

/// How a command runs in podman's storage: `podman unshare`, or inside the Mac machine. Podman as root is refused: the
/// one judge for every caller.
pub fn rootless(podman: &Podman) -> Result<Vec<&'static str>, RunError> {
    let info = podman.run(&[
        "info",
        "--format",
        "{{.Host.ServiceIsRemote}} {{.Host.Security.Rootless}}",
    ])?;
    match info.as_str() {
        "false true" => Ok(vec!["unshare"]),
        "true true" => Ok(vec!["machine", "ssh", "--", "podman", "unshare"]),
        _ => {
            tracing::debug!(info, "refused: podman runs as root");
            Err(if info.starts_with("true") {
                RunError::RootfulMachine
            } else {
                RunError::Rootful
            })
        }
    }
}

/// When a snapshot is taken, in milliseconds since the epoch: its name.
#[expect(clippy::disallowed_methods, reason = "a snapshot is named for when it was taken")]
pub fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Where a snapshot keeps the bytes of the card that wrote it, inside what
/// its sum covers.
pub const CARD: &str = "compose.yaml";

/// A snapshot's sum: each file's name, length and bytes in name order, blake3 hex. A move names it, so the receiver
/// starts from exactly that snapshot.
pub fn sum(snapshot: &Path) -> Result<String, RunError> {
    let mut files: Vec<PathBuf> = (std::fs::read_dir(snapshot).map_err(|e| file(snapshot, e))?)
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let mut hasher = blake3::Hasher::new();
    for at in files {
        let name = at.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut f = std::fs::File::open(&at).map_err(|e| file(&at, e))?;
        let len = f.metadata().map_err(|e| file(&at, e))?.len();
        hasher.update(name.as_bytes()).update(&[0]).update(&len.to_le_bytes());
        std::io::copy(&mut f, &mut hasher).map_err(|e| file(&at, e))?;
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// A file's failure, named by its path: `{path}: {why}`.
pub fn file(path: &Path, e: std::io::Error) -> RunError {
    RunError::File {
        path: path.to_path_buf(),
        why: e.to_string(),
    }
}

#[cfg(all(test, unix))]
#[path = "runtime/tests.rs"]
mod tests;
