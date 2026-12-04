//! The runtime: one card, kept on one computer, in rootless podman. It
//! starts the app, says whether it is healthy, snapshots its state into a
//! directory, restores it from one, and stops it. It knows no group and
//! names no svrngs type (GIVE.md §7a, decision 1), so it changes when podman
//! does and is tested without a group.
//!
//! An app is one pod named for it, its door published on this computer's
//! loopback alone; each service is a container in that pod, and each named
//! volume `<name>-<volume>`. Services reach each other by name, as under
//! compose, through the pod's hosts file.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::card::{Ask, Card, HealthTest, Service};
use crate::kept::{self, Places};
use crate::podman::{Podman, PodmanError};
use crate::rules::{First, Rules};
use crate::systemd::SystemdUser;
#[cfg(any(target_os = "linux", test))]
use crate::{
    kept::KeptError,
    unit::{OOM_SCORE, SLICE, SLICE_WEIGHT},
};

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error(transparent)]
    Podman(#[from] PodmanError),
    #[error("{0} is not a name give runs an app under: lowercase letters, digits and -, at most 40")]
    Name(String),
    #[error("{0} runs a program installed on this computer: svrngs-keeper keeps it here, and give cannot run it")]
    Native(String),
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
    #[error("the pod named {0} does not belong to this setup; it was left alone")]
    ForeignPod(String),
    #[error("Podman did not return an object ID: {0}")]
    ObjectId(String),
    #[error("{service} stopped, exit {code}. Its last lines:\n{logs}")]
    Exited { service: String, code: i32, logs: String },
    #[error("{service} was not healthy within {after:?}. Its last lines:\n{logs}")]
    Unhealthy {
        service: String,
        after: Duration,
        logs: String,
    },
    #[error("{path}: {why}")]
    File { path: PathBuf, why: String },
    /// Its rules could not be read, or its card asks for more than they
    /// give, in the words of what refused (kept.rs `rules_of`, rules.rs
    /// `fits`): nothing was started.
    #[error("{0}")]
    Rules(String),
    #[error(
        "{snapshot}: another version of its card wrote it ({wrote}), and this is {runs}; a copy is started only by the version that wrote it"
    )]
    OtherCard {
        snapshot: PathBuf,
        wrote: String,
        runs: String,
    },
}

/// The name an app runs under: its pod, and the prefix of its containers
/// and volumes. Tests use `svrngs-test-*`.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// The yes of whoever runs the app to each of its card's asks: the
/// environment those yeses set. A game's terms bind the person who runs it,
/// so the keeper's program builds this only from that person's answer.
#[derive(Debug, Clone)]
pub struct Agreed(Vec<(String, String)>);

impl Agreed {
    pub fn to(asks: &[Ask]) -> Agreed {
        Agreed(asks.iter().flat_map(|a| a.sets.iter().cloned()).collect())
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

/// A snapshot on disk: `<dir>/<volume>.tar` for each state volume,
/// `<dir>/<volume>.root`, its own folder's owner and mode, `<dir>/card`,
/// the version of the card that wrote it ([`Card::version`]), and
/// `<dir>/compose.yaml`, that card's bytes ([`Card::text`]).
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
    /// The user manager the slice's file is put right through, and the
    /// places its rules are read from, when they are not this account's
    /// own ([`App::in_account`]).
    account: Option<(SystemdUser, Places)>,
}

const OWNER: &str = "org.svrngs.keeper.owner";

fn object_id(id: String) -> Result<String, RunError> {
    if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err(RunError::ObjectId(id))
    }
}

/// Why a pod is made where Podman puts it and not in the slice, a closed
/// set: its containers then do not step back for their person's own work,
/// which is said, and the start goes on as it always did.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Outside {
    /// Podman's cgroup manager is not systemd, by the name Podman gave
    /// (`cgroupfs`): it refuses a slice as a pod's parent.
    #[error("Podman's cgroup manager here is {0}, not systemd")]
    Manager(String),
    /// Podman could not be asked which it is, and why.
    #[error("Podman could not be asked for its cgroup manager ({0})")]
    Unasked(String),
    /// The slice's file could not be put right, and why: a slice with no
    /// file is systemd's own, at a weight that ranks nothing.
    #[error("the file of {slice} could not be put right ({0})", slice = SLICE)]
    Unwritten(String),
    /// The file is right and systemd has not given the slice its weight,
    /// by what it says after a reload ([`kept::slice_read`]): a pod in it
    /// would run at whatever weight that is, unsaid.
    #[error(
        "systemd has not given {slice} its weight, {weight}: it says {0}",
        slice = SLICE,
        weight = SLICE_WEIGHT
    )]
    Unweighted(String),
}

#[cfg(any(target_os = "linux", test))]
impl Outside {
    /// The one line `name`'s person reads of it.
    pub fn said(&self, name: &str) -> String {
        format!(
            "{name}: {self}, so its containers are not in {SLICE}: they will not step back for your own work on this computer."
        )
    }
}

impl<'a> App<'a> {
    pub fn new(podman: &'a Podman, card: &'a Card, name: Name) -> App<'a> {
        App {
            podman,
            card,
            name,
            account: None,
        }
    }

    /// The same app, its slice's file put right through `systemd` and its
    /// rules read from `places`, in place of this account's own: a test's
    /// stand-ins.
    pub fn in_account(mut self, systemd: SystemdUser, places: Places) -> App<'a> {
        self.account = Some((systemd, places));
        self
    }

    /// The rules its person set for the pod of this name, whoever starts
    /// it: a kept card's unit, Give for a group, an author's check. One
    /// reader, here, so nothing that starts a pod can forget them: the
    /// file beside a kept card's card, `<Keeper's folder>/<name>/rules.json`
    /// (kept.rs `rules_of`), which `svrngs-keeper rules <name>` writes for
    /// an app Keeper keeps no card for too. Keeper's folder is found as
    /// its command finds it, from this process's `HOME` and
    /// `XDG_DATA_HOME` ([`Places::here`]). No file is the defaults; one
    /// that cannot be read refuses the start. With no `HOME` there is no
    /// folder a rule could have been written in, and the defaults stand.
    ///
    /// Unix's: Keeper writes nothing on Windows yet (kept.rs `private`),
    /// so there are no rules to read there.
    fn rules(&self) -> Result<Rules, RunError> {
        let places = match &self.account {
            Some((_, places)) => Ok(places.clone()),
            None => Places::here(),
        };
        let rules = match places {
            Ok(places) if cfg!(unix) => kept::rules_of(&places, &self.name).and_then(|rules| {
                rules.fits(self.name.as_str(), self.card)?;
                Ok(rules)
            }),
            Ok(_) | Err(_) => Ok(Rules::default()),
        };
        tracing::debug!(
            app = self.name.as_str(),
            ?rules,
            "start: the rules its pod is made under"
        );
        rules.map_err(|why| RunError::Rules(why.to_string()))
    }

    /// The slice a pod started on this computer is made in, with every
    /// container in it, whatever starts it: a kept card, an app Give keeps
    /// for a group, an author's check. All that a person's computer runs
    /// for others steps back for their own work, and none of it is a
    /// setting. Left to Podman a pod ran in the user manager's
    /// `user.slice`, where a kept card's unit stepped back and its program
    /// did not. Fedora, Podman 6.2.1, rootless, the systemd cgroup manager,
    /// 2026-12-03, a container's `/proc/<pid>/cgroup`:
    ///
    /// ```text
    /// before: /user.slice/user-1000.slice/user@1000.service/user.slice/user-libpod_pod_<id>.slice/libpod-<id>.scope/container
    /// in it:  /user.slice/user-1000.slice/user@1000.service/kept.slice/kept-libpod_pod_<id>.slice/libpod-<id>.scope/container
    /// ```
    ///
    /// Only where Podman's cgroup manager is systemd, and with the slice's
    /// file put right and systemd saying its weight first
    /// ([`kept::slice_read`]), so the slice has its weight before the pod
    /// is in it. Elsewhere ([`Outside`]) the pod is
    /// made where Podman puts it, as before, which is said on stderr: this
    /// library's log is silent below error unless it is asked (main.rs).
    /// The start is never failed for it, since what ran before this starts
    /// through this too.
    ///
    /// Linux's alone: on a Mac the containers run in Podman's machine,
    /// which has no such slice. And only while its person is first
    /// (`first`, of its rules): turned off for this pod, it is made where
    /// Podman puts it, by their choice, and nothing is asked or said.
    #[cfg(any(target_os = "linux", test))]
    fn slice(&self, first: First) -> Option<&'static str> {
        if first == First::Off {
            tracing::debug!(app = self.name.as_str(), "start: its person is not first, so no slice");
            return None;
        }
        let asked = self.podman.run(&["info", "--format", "{{.Host.CgroupManager}}"]);
        let slice = match asked {
            Ok(said) if said == "systemd" => match &self.account {
                Some((systemd, places)) => kept::slice_read(systemd, places),
                None => kept::slice_here(),
            }
            .map_err(|why| match why {
                KeptError::Slice { said } => Outside::Unweighted(said),
                why => Outside::Unwritten(why.to_string()),
            }),
            Ok(said) => Err(Outside::Manager(said)),
            Err(why) => Err(Outside::Unasked(why.to_string())),
        };
        tracing::debug!(
            app = self.name.as_str(),
            ?slice,
            "start: whether the pod is made in the slice"
        );
        if let Err(outside) = &slice {
            eprintln!("{}", outside.said(self.name.as_str()));
        }
        slice.ok().map(|()| SLICE)
    }

    fn container(&self, service: &Service) -> String {
        format!("{}-{}", self.name.0, service.name)
    }

    fn volume(&self, volume: &str) -> String {
        format!("{}-{volume}", self.name.0)
    }

    /// Each image, by its digest, unless this computer has it already, in
    /// the build its card names if it names one.
    pub fn pull(&self) -> Result<(), RunError> {
        for s in &self.card.services {
            let image = s.image.as_str();
            let here = match self.podman.answers(&["image", "exists", image])? {
                false => None,
                true => Some(
                    self.podman
                        .run(&["image", "inspect", "--format", "{{.Os}}/{{.Architecture}}", image])?,
                ),
            };
            match (&here, &s.platform) {
                (Some(here), Some(wants)) if here != wants => {}
                (Some(here), _) => {
                    tracing::debug!(image, here, "already here");
                    continue;
                }
                (None, _) => {}
            }
            let mut pull = vec!["pull", "--quiet"];
            pull.extend(s.platform.iter().flat_map(|p| ["--platform", p.as_str()]));
            self.podman.run(&[pull.as_slice(), &[image]].concat())?;
            tracing::debug!(image, platform = s.platform, ?here, "pulled");
        }
        Ok(())
    }

    /// Start the app with its door on `127.0.0.1:<at>`. Its volumes are made
    /// if they are not here, and kept as they are if they are.
    pub fn start(&self, at: u16, agreed: &Agreed) -> Result<(), RunError> {
        self.launch(at, agreed, None).map(drop)
    }

    /// Keeper's start of a kept card: label at creation, then use that
    /// pod's ID for the detached launch. Return its container IDs for
    /// `podman wait`. Linux's alone, as `serve-card` is.
    #[cfg(any(target_os = "linux", test))]
    pub fn start_owned(&self, at: u16, owner: &str) -> Result<Vec<String>, RunError> {
        self.launch(at, &Agreed::to(&[]), Some(owner))
    }

    fn launch(&self, at: u16, agreed: &Agreed, owner: Option<&str>) -> Result<Vec<String>, RunError> {
        if self.card.native.is_some() {
            tracing::debug!(title = self.card.title, "refused: a native card is not run in podman");
            return Err(RunError::Native(self.card.title.clone()));
        }
        let (name, door) = (self.name.as_str(), self.card.door);
        // Before anything is made: rules that cannot be read start nothing,
        // and neither does Podman as root.
        let rules = self.rules()?;
        rootless(self.podman)?;
        for v in &self.card.volumes {
            let v = self.volume(v);
            if !self.podman.answers(&["volume", "exists", &v])? {
                self.podman.run(&["volume", "create", &v])?;
            }
        }
        let publish = format!("127.0.0.1:{at}:{}/{}", door.port, door.protocol.transport().as_str());
        let mut pod = vec![
            "pod".to_string(),
            "create".into(),
            "--name".into(),
            name.into(),
            "--publish".into(),
            publish,
        ];
        for s in &self.card.services {
            pod.extend(["--add-host".into(), format!("{}:127.0.0.1", s.name)]);
        }
        if let Some(owner) = owner {
            pod.extend(["--label".into(), format!("{OWNER}={owner}")]);
        }
        #[cfg(any(target_os = "linux", test))]
        if let Some(slice) = self.slice(rules.first) {
            pod.extend(["--cgroup-parent".into(), slice.into()]);
        }
        // The most the whole pod may take, where its person set one, on
        // any system: on a Mac it bounds the pod inside Podman's machine.
        // A pod's bounds are fixed when it is made, so a changed rule
        // reaches it at its next start. Memory with no swap, as a unit's
        // (unit.rs `settings`, with the run): Podman counts `--memory-swap` as
        // memory and swap together, so the same number leaves none.
        if let Some(cores) = rules.cores {
            pod.extend(["--cpus".into(), cores.to_string()]);
        }
        if let Some(memory) = rules.memory {
            let bytes = memory.bytes().to_string();
            pod.extend(["--memory".into(), bytes.clone(), "--memory-swap".into(), bytes]);
        }
        let id = self.podman.run(&pod.iter().map(String::as_str).collect::<Vec<_>>())?;
        let id = owner.map(|_| object_id(id)).transpose()?;
        let mut containers = Vec::new();
        for s in &self.card.services {
            let args = self.run_args(id.as_deref().unwrap_or(name), s, agreed, rules.first);
            let container = self.podman.run(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
            if owner.is_some() {
                containers.push(object_id(container)?);
            }
            tracing::debug!(service = s.name, app = name, "started");
        }
        Ok(containers)
    }

    #[cfg_attr(
        not(any(target_os = "linux", test)),
        expect(unused_variables, reason = "who is first reaches a container on Linux alone")
    )]
    fn run_args(&self, pod: &str, s: &Service, agreed: &Agreed, first: First) -> Vec<String> {
        let mut a: Vec<String> = ["run", "--detach", "--pod", pod, "--name", &self.container(s)]
            .map(String::from)
            .into();
        for (k, v) in s.environment.iter().chain(&agreed.0) {
            a.extend(["--env".into(), format!("{k}={v}")]);
        }
        for m in &s.mounts {
            let source = m
                .volume
                .as_ref()
                .map(|v| format!(",source={}", self.volume(v)))
                .unwrap_or_default();
            a.extend([
                "--mount".into(),
                format!(
                    "type=volume{source},destination={}{}",
                    m.target.as_str(),
                    if m.read_only { ",readonly" } else { "" }
                ),
            ]);
        }
        if let Some(h) = &s.health {
            let test = match &h.test {
                HealthTest::Exec(words) => serde_json::to_string(words).expect("a list of strings is JSON"),
                HealthTest::Shell(line) => line.clone(),
            };
            a.extend(["--health-cmd".into(), test]);
            for (flag, d) in [
                ("--health-interval", h.interval),
                ("--health-timeout", h.timeout),
                ("--health-start-period", h.start_period),
            ] {
                a.extend([flag.into(), format!("{}ms", d.as_millis())]);
            }
            a.extend(["--health-retries".into(), h.retries.to_string()]);
        }
        if let Some(bytes) = s.memory {
            a.extend(["--memory".into(), bytes.to_string()]);
        }
        // Its person first, in memory too: each container is given to the
        // kernel as its unit is (unit.rs `OOM_SCORE`, with the run it rests
        // on), since a container is no child of the unit's cgroup. Rootless
        // Podman takes it: one may always raise one's own score, and a
        // value below this process's is clamped to it, not refused
        // (podman-run(1), --oom-score-adj). The runtime writes it for the
        // container's process, so no cgroup manager has a say. Linux's
        // alone, as `slice` is: a Mac's containers run in Podman's machine,
        // whose kernel is not the one their person works on. And only
        // while its person is first, as its unit's lines are.
        #[cfg(any(target_os = "linux", test))]
        if first == First::On {
            a.extend(["--oom-score-adj".into(), OOM_SCORE.into()]);
        }
        if let Some(u) = &s.user {
            a.extend(["--user".into(), u.clone()]);
        }
        if let Some(w) = &s.working_dir {
            a.extend(["--workdir".into(), w.clone()]);
        }
        if let Some(e) = &s.entrypoint {
            a.extend([
                "--entrypoint".into(),
                serde_json::to_string(e).expect("a list of strings is JSON"),
            ]);
        }
        if let Some(p) = &s.platform {
            a.extend(["--platform".into(), p.clone()]);
        }
        a.extend(["--".into(), s.image.as_str().into()]);
        a.extend(s.command.iter().flatten().cloned());
        a
    }

    /// Whether each service is running and, where it has a healthcheck,
    /// passing it now. A service with no healthcheck, in its card or its
    /// image, is healthy while it runs.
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

    /// Wait until every service is healthy, for as long as compose would:
    /// its `start_period` and then `retries` intervals. Asked each second.
    #[expect(
        clippy::disallowed_methods,
        reason = "the runtime is podman's adapter: it waits on the clock"
    )]
    pub fn wait_healthy(&self) -> Result<(), RunError> {
        let patience = self
            .card
            .services
            .iter()
            .filter_map(|s| s.health.as_ref())
            .map(|h| h.start_period + h.interval * h.retries)
            .max()
            .unwrap_or_default();
        let began = Instant::now();
        loop {
            match self.health()? {
                Health::Healthy => return Ok(()),
                Health::Exited { service, code } => {
                    let logs = self.logs(&service);
                    return Err(RunError::Exited { service, code, logs });
                }
                Health::Starting { service } if began.elapsed() >= patience => {
                    let logs = self.logs(&service);
                    return Err(RunError::Unhealthy {
                        service,
                        after: patience,
                        logs,
                    });
                }
                Health::Starting { .. } => std::thread::sleep(Duration::from_secs(1)),
            }
        }
    }

    fn logs(&self, service: &str) -> String {
        let c = format!("{}-{service}", self.name.0);
        self.podman
            .run(&["logs", "--tail", "20", &c])
            .unwrap_or_else(|e| format!("(no logs: {e})"))
    }

    /// Snapshot the state volumes into a new directory under `into`, named
    /// by `stamp` when it is taken (the wall clock's milliseconds,
    /// [`stamp`], or a test's): the app paused, each volume copied inside
    /// podman's storage (a reflink where the filesystem has one), the app
    /// unpaused, then each copy written out as `<volume>.tar`. The
    /// directory appears whole or not at all. An app with no pod, stopped,
    /// or gone with a computer that lost power, has nothing writing its
    /// volumes, so they are copied with no pause.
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

    /// The owner and mode of a volume's own folder, `uid:gid:mode`, which
    /// `podman volume export` leaves out of its tar: an app that runs as a
    /// user of its own writes there only if they come back with the state.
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

    /// The app unpaused, if a snapshot's pause was left by a keeper program
    /// killed inside it: podman's `pod stop` leaves a paused container
    /// paused, exit 0, and `pod rm` refuses it ("container state
    /// improper", podman 6.0.1).
    ///
    /// Killed inside `pod pause` itself, it leaves some containers paused
    /// and the pod's own running, and the pod reads "Degraded", so each
    /// paused container is asked for and unpaused, whatever the pod's
    /// state says. Real podman is held to both in tests/check.rs
    /// `the_stand_in_keeps_its_state_across_a_restore`; this, over
    /// tests/fake, in `a_paused_app_is_unpaused_then_stopped_and_removed`.
    fn unpause(&self, target: &str, owned: bool) -> Result<(), RunError> {
        let pod = format!("pod={target}");
        let mut args = vec!["ps", "--all", "--filter", &pod, "--filter", "status=paused", "--format"];
        if owned {
            args.extend(["{{.ID}}", "--no-trunc"]);
        } else {
            args.push("{{.Names}}");
        }
        let paused = self.podman.run(&args)?;
        tracing::debug!(app = target, paused, "the pod's paused containers, unpaused");
        for c in paused.lines().filter(|c| !c.is_empty()) {
            self.podman.run(&["unpause", c])?;
        }
        Ok(())
    }

    /// Stop the app and remove its pod and containers. Its volumes stay.
    pub fn stop(&self) -> Result<(), RunError> {
        let name = self.name.as_str();
        if !self.podman.answers(&["pod", "exists", name])? {
            tracing::debug!(app = name, "not running, so nothing to stop");
            return Ok(());
        }
        self.stop_pod(name, false)
    }

    /// A name can be reused between inspect and stop. Never use it for
    /// keeper cleanup after the ownership check, even for the unpause step.
    pub fn stop_owned(&self, owner: &str) -> Result<(), RunError> {
        let name = self.name.as_str();
        if !self.podman.answers(&["pod", "exists", name])? {
            tracing::debug!(app = name, "no pod to reclaim");
            return Ok(());
        }
        let format = format!("{{{{.Id}}}} {{{{index .Labels \"{OWNER}\"}}}}");
        let view = self.podman.run(&["pod", "inspect", "--format", &format, name])?;
        let Some((id, _)) = view.split_once(' ').filter(|(_, label)| *label == owner) else {
            tracing::debug!(app = name, "refused cleanup: pod label did not match");
            return Err(RunError::ForeignPod(name.to_owned()));
        };
        let id = object_id(id.to_owned())?;
        tracing::debug!(app = name, %id, "reclaiming this setup's pod");
        self.stop_pod(&id, true)
    }

    fn stop_pod(&self, target: &str, owned: bool) -> Result<(), RunError> {
        self.unpause(target, owned)?;
        let grace = self
            .card
            .services
            .iter()
            .map(|s| s.stop_grace)
            .max()
            .unwrap_or_default();
        self.podman
            .run(&["pod", "stop", "--time", &grace.as_secs().to_string(), target])?;
        self.podman.run(&["pod", "rm", target])?;
        Ok(())
    }

    /// Replace each state volume with the snapshot's, its own folder's
    /// owner and mode included. The app is stopped. A snapshot another
    /// version of the card wrote is refused before any volume is touched.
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

    /// Where the state volumes differ from a snapshot, file by file: what
    /// each holds, its owner, mode and bytes. Empty when they match.
    pub fn differs(&self, snapshot: &Path, scratch: &Path) -> Result<Vec<String>, RunError> {
        let (shell, mut out) = (rootless(self.podman)?, Vec::new());
        for v in &self.card.state {
            let at = snapshot.join(format!("{v}.root"));
            let was = std::fs::read_to_string(&at).map_err(|e| file(&at, e))?;
            let is = self.root_of(&shell, &self.volume(v))?;
            if was.trim() != is {
                out.push(format!("{v}'s own folder was {} and is {is}", was.trim()));
            }
            let now = scratch.join(format!("{v}.now.tar"));
            self.podman
                .run(&["volume", "export", "--output", &now.to_string_lossy(), &self.volume(v)])?;
            let (was, is) = (contents(&snapshot.join(format!("{v}.tar")))?, contents(&now)?);
            let _ = std::fs::remove_file(&now);
            for path in was.keys().chain(is.keys()).collect::<std::collections::BTreeSet<_>>() {
                match (was.get(path), is.get(path)) {
                    (Some(a), Some(b)) if a == b => {}
                    (Some(_), Some(_)) => out.push(format!("{v}/{path} changed")),
                    (Some(_), None) => out.push(format!("{v}/{path} is missing")),
                    _ => out.push(format!("{v}/{path} was not in the snapshot")),
                }
            }
        }
        Ok(out)
    }

    /// Remove the app: its pod, containers and every volume, state included.
    pub fn remove(&self) -> Result<(), RunError> {
        let name = self.name.as_str();
        if self.podman.answers(&["pod", "exists", name])? {
            // Stopped, then removed: `pod rm --force` of a running pod exited
            // 125 here on netavark's teardown ("nft" did not return
            // successfully) and left the pod, where stop then rm went
            // cleanly (podman 6.0.1 on a Mac, 2026-10-26).
            self.unpause(name, false)?;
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

/// How a command runs as podman does in its storage, where the volumes
/// are: `podman unshare` here, or inside podman's machine on a Mac. Podman
/// as root is refused: the one judge of it, for a start, a snapshot, a
/// restore, Give's `ready` and Keeper's service alike.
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

/// What a snapshot's files sum to: each file's name, length and bytes, in
/// name order, hashed (blake3, hex). A move names it, so the computer it
/// goes to starts from exactly that snapshot and never from a copy the
/// group's folder is still carrying.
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

/// A volume's tar, read as path → kind, owner, mode and a hash of the bytes.
/// Times are left out: a restored directory is touched as it is made.
fn contents(tar: &Path) -> Result<BTreeMap<String, String>, RunError> {
    let f = std::fs::File::open(tar).map_err(|e| file(tar, e))?;
    let mut archive = tar::Archive::new(f);
    let mut out = BTreeMap::new();
    for entry in archive.entries().map_err(|e| file(tar, e))? {
        let mut entry = entry.map_err(|e| file(tar, e))?;
        let h = entry.header().clone();
        let path = entry
            .path()
            .map_err(|e| file(tar, e))?
            .to_string_lossy()
            .trim_start_matches("./")
            .to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| file(tar, e))?;
        let link = h
            .link_name()
            .ok()
            .flatten()
            .map(|l| l.to_string_lossy().into_owned())
            .unwrap_or_default();
        let seen = format!(
            "{:?} {} {} {:o} {link} {}",
            h.entry_type(),
            h.uid().unwrap_or(0),
            h.gid().unwrap_or(0),
            h.mode().unwrap_or(0),
            blake3::hash(&bytes)
        );
        if !path.is_empty() {
            out.insert(path, seen);
        }
    }
    Ok(out)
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
