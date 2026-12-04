//! What `svrngs-keeper` does: keep a native card in a systemd user unit, and
//! list, stop, start and remove what it keeps (ralph/next/keeper/STATE.md,
//! "The user flow"). It supervises nothing: the OS starts the unit at boot
//! and again after a crash (`unit.rs`), and this only writes the unit and
//! asks systemd.
//!
//! A kept card lives in `<data>/svrngs-keeper/<name>/compose.yaml`, with the
//! card it replaced beside it as `previous.yaml`, for a later "go back".
//! Removing a card stops its unit and deletes the unit file; the card and
//! the program's folder stay. Every file here can hold the command, and a
//! command can hold a key, so each is its person's alone ([`private`]).

use std::path::{Path, PathBuf};

use crate::card::{Card, Refused};
use crate::podman::Podman;
use crate::rules::{Change, First, Memory, Refusal, Rule, Rules, Typed, Under};
use crate::runtime::{Name, RunError};
use crate::systemd::SystemdUser;
use crate::unit::{self, SLICE, SLICE_FILE, SLICE_WEIGHT, native, unit_name};

#[derive(Debug, thiserror::Error)]
pub enum KeptError {
    #[error("{0}")]
    Card(#[from] Refused),
    #[error(
        "{0} runs services from images, and svrngs-keeper keeps only a native card today (x-svrngs.native); give runs a card of images"
    )]
    NotNative(String),
    #[error("{0}; name it with --name")]
    Name(#[from] RunError),
    #[error("svrngs-keeper keeps no card named {0} here (svrngs-keeper list shows them)")]
    NotKept(String),
    #[error("{path}: {why}")]
    File { path: PathBuf, why: String },
    #[error("{0}")]
    Systemd(String),
    /// The slice does not have its weight, by systemd's own answer after a
    /// reload: what is started in it would not step back, so nothing is.
    #[error(
        "{slice} should have {weight}, and after reading its file again systemd says {said}, so nothing was started: \
         what is kept would not step back for your own work. See what else sets it with: systemctl --user cat {slice}",
        slice = SLICE,
        weight = SLICE_WEIGHT
    )]
    Slice { said: String },
    #[error("{0}")]
    Rule(#[from] Refusal),
    /// A rules file that is there and not read is never the defaults.
    #[error(
        "{path} holds {name}'s rules and could not be read ({why}), so nothing was started or changed: \
         rules are never guessed. Put the file right, or delete it to go back to the defaults."
    )]
    Rules { name: String, path: PathBuf, why: String },
    #[error(
        "svrngs-keeper keeps no program named {0} here, and Podman runs no app under that name, so there are no \
         rules to read or set. svrngs-keeper list shows what is kept; an app given to a group can have rules \
         once it has started."
    )]
    Unknown(String),
    #[error(
        "svrngs-keeper keeps no program named {name} here, and Podman could not be asked whether it runs an app \
         under that name ({why}), so nothing was read or set."
    )]
    Unasked { name: String, why: String },
    #[error("HOME is not set, so Keeper's folders are not known")]
    NoHome,
    #[cfg(target_os = "macos")]
    #[error("{0}")]
    Manager(String),
}

fn file(path: &Path) -> impl FnOnce(std::io::Error) -> KeptError + '_ {
    move |e| KeptError::File {
        path: path.to_path_buf(),
        why: e.to_string(),
    }
}

/// Where kept cards and their units live.
#[derive(Debug, Clone)]
pub struct Places {
    /// `$XDG_DATA_HOME/svrngs-keeper`, or `~/.local/share/svrngs-keeper`.
    pub data: PathBuf,
    /// `$XDG_CONFIG_HOME/systemd/user`, or `~/.config/systemd/user`: where
    /// the user's manager reads units.
    pub units: PathBuf,
}

impl Places {
    /// From `HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` as the caller read
    /// them; an empty XDG value is unset, as the XDG spec has it.
    pub fn of(home: &Path, data_home: Option<&str>, config_home: Option<&str>) -> Places {
        let or = |v: Option<&str>, default: &str| {
            v.filter(|v| !v.is_empty())
                .map_or_else(|| home.join(default), PathBuf::from)
        };
        Places {
            data: or(data_home, ".local/share").join("svrngs-keeper"),
            units: or(config_home, ".config").join("systemd/user"),
        }
    }

    /// For whoever runs this, from their environment: where the command
    /// keeps its cards, and where a pod started by anything that links
    /// this library (Give, for a group) finds the same folders.
    pub fn here() -> Result<Places, KeptError> {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or(KeptError::NoHome)?;
        let var = |k: &str| std::env::var(k).ok();
        let places = Places::of(
            &home,
            var("XDG_DATA_HOME").as_deref(),
            var("XDG_CONFIG_HOME").as_deref(),
        );
        #[cfg(target_os = "macos")]
        let places = Places {
            units: home.join("Library/LaunchAgents"),
            ..places
        };
        Ok(places)
    }

    /// The folder a card kept under `name` lives in.
    pub fn card_dir(&self, name: &Name) -> PathBuf {
        self.data.join(name.as_str())
    }

    fn card_path(&self, name: &Name) -> PathBuf {
        self.card_dir(name).join("compose.yaml")
    }

    /// The rules of the program or pod named `name`, beside its card if
    /// Keeper keeps one: only what its person set ([`rules_of`]).
    pub fn rules_path(&self, name: &Name) -> PathBuf {
        self.card_dir(name).join(RULES)
    }

    pub fn unit_path(&self, name: &Name) -> PathBuf {
        self.units.join(unit_name(name))
    }

    #[cfg(target_os = "macos")]
    pub fn agent(&self, name: &Name) -> Result<crate::launchd::Agent, KeptError> {
        crate::launchd::Agent::new(&self.units, name, self.card_path(name)).map_err(KeptError::Manager)
    }

    #[cfg(target_os = "macos")]
    pub fn install_agent(&self, card: &Card, name: &Name) -> Result<Stored, KeptError> {
        let native = card
            .native
            .as_ref()
            .ok_or_else(|| KeptError::NotNative(card.title.clone()))?;
        let agent = self.agent(name)?;
        agent.require_new().map_err(KeptError::Manager)?;
        let stored = store(self, card, name)?;
        agent.install(native).map_err(KeptError::Manager)?;
        Ok(stored)
    }

    /// Undo what a Run's `store` did once its program was not verified:
    /// a card kept here new goes, with its folder; one that replaced
    /// another gives that one back. Its unit or agent is the caller's to
    /// remove first. Rules set under the name before this Run stay, with
    /// the folder that holds them: they were its person's, not the Run's.
    pub fn forget(&self, name: &Name, stored: &Stored) -> Result<(), KeptError> {
        let dir = self.card_dir(name);
        let rules = regular_text(&self.rules_path(name))?;
        tracing::debug!(
            name = name.as_str(),
            ?stored,
            rules = rules.is_some(),
            "kept: an unverified Run's card undone"
        );
        match stored {
            Stored::New => {
                std::fs::remove_dir_all(&dir).map_err(file(&dir))?;
                match rules {
                    Some(rules) => rules_write(self, name, &rules),
                    None => Ok(()),
                }
            }
            Stored::Changed { previous, .. } => std::fs::rename(previous, self.card_path(name)).map_err(file(previous)),
            Stored::Same => Ok(()),
        }
    }
}

/// Write `bytes` at `path` for its owner alone, whole or not at all: they
/// go to a new file beside it, made 0600 so no other account ever reads
/// what it holds, which is on the disk before it takes `path`'s name. So
/// whoever reads `path`, and whenever this stops, finds every byte of
/// the file before or every byte of this one, never some of each and
/// never an empty file. The new file's name holds this process's id, so
/// two commands writing one path never share it; one a stopped command
/// left under that name is not this write's, and goes first.
#[cfg(unix)]
pub fn private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let no_folder = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let (dir, name) = (
        path.parent().ok_or_else(no_folder)?,
        path.file_name().ok_or_else(no_folder)?,
    );
    let mut new = name.to_owned();
    new.push(format!(".{}.new", std::process::id()));
    let new = dir.join(new);
    let _ = std::fs::remove_file(&new);
    let written = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&new, path)?;
        // The folder holds the name: on the disk too, or a power cut
        // could give the old file back after this returned.
        std::fs::File::open(dir)?.sync_all()
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}

/// Make `dir` and any folder above it that is missing 0700, and `dir`
/// itself so if it was there already: a folder of Keeper's own.
#[cfg(unix)]
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// Keeper keeps nothing on Windows yet (issue #6): no file is written there
/// for its owner alone until it is, so [`private`] and [`private_dir`] refuse.
#[cfg(not(unix))]
fn not_here() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, "Keeper keeps nothing on Windows yet")
}

#[cfg(not(unix))]
pub fn private(_path: &Path, _bytes: &[u8]) -> std::io::Result<()> {
    Err(not_here())
}

#[cfg(not(unix))]
pub fn private_dir(_dir: &Path) -> std::io::Result<()> {
    Err(not_here())
}

/// The file a program's rules are kept in ([`Places::rules_path`]).
const RULES: &str = "rules.json";

/// What `keep` did with the card it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    /// Kept here for the first time.
    New,
    /// The same card was kept already: nothing changed or restarted.
    Same,
    /// It replaced another card, now `previous.yaml`, and the unit started
    /// again from the new one if its unit changed.
    Changed { previous: PathBuf, restarted: bool },
}

/// A card `keep` kept.
#[derive(Debug, Clone)]
pub struct Kept {
    pub name: Name,
    pub unit: String,
    pub port: u16,
    pub stored: Stored,
}

/// The name a card is kept under when none is given: its title, lowercased,
/// each run of anything but a letter or digit one `-`.
pub fn name_of(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The question `keep` asks before it lets this account run with nobody
/// logged in (ralph/next/keeper/STATE.md, "The user flow").
pub const LINGER_ASK: &str = "Start it when this computer starts, even before you log in? That lets your account run programs while nobody is logged in.";

/// When a kept card will start, as the answer to [`LINGER_ASK`] left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boot {
    /// The account lingers already, so nothing was asked.
    Lingers,
    /// Asked, and yes: `keep` turns linger on (`SystemdUser::ensure_linger`).
    TurnOn,
    /// Asked and no, or no terminal to ask: it starts at login. `unread` is
    /// why whether the account lingers could not be read, if it could not.
    Login { unread: Option<String> },
}

impl Boot {
    /// What linger reads now, without asking: for the line after a keep.
    pub fn read(lingers: Result<bool, String>) -> Boot {
        match lingers {
            Ok(true) => Boot::Lingers,
            Ok(false) => Boot::Login { unread: None },
            Err(why) => Boot::Login { unread: Some(why) },
        }
    }

    /// The plan's "It starts …", ending in a comma for what follows.
    pub fn starts(&self) -> &'static str {
        match self {
            Boot::Lingers | Boot::TurnOn => "It starts when this computer starts, before anyone logs in,",
            Boot::Login { unread: None } => "It starts when you log in,",
            Boot::Login { unread: Some(_) } => "It starts when you log in at least,",
        }
    }

    /// When a program kept by Run comes back, for the line after it.
    pub fn back(&self) -> &'static str {
        match self {
            Boot::Lingers | Boot::TurnOn => "when this computer starts, even before you log in",
            Boot::Login { .. } => "when you log in",
        }
    }
}

/// Ask [`LINGER_ASK`] only while this account doesn't linger. `ask` is the
/// terminal: `None` when there is none to ask in, and a yes or a no.
pub fn boot(systemd: &SystemdUser, ask: impl FnOnce(&str) -> Option<bool>) -> Boot {
    let unread = match systemd.lingers() {
        Ok(true) => {
            tracing::debug!("lingers already: not asked");
            return Boot::Lingers;
        }
        Ok(false) => None,
        Err(why) => {
            tracing::debug!(why, "whether it lingers was not read, so it is asked");
            Some(why)
        }
    };
    match ask(LINGER_ASK) {
        Some(true) => {
            tracing::debug!("linger: yes");
            Boot::TurnOn
        }
        answer => {
            tracing::debug!(terminal = answer.is_some(), "linger: no, so it starts at login");
            Boot::Login { unread }
        }
    }
}

/// Keep the card `text` under `name` (or its title's): store it, write its
/// unit, and have systemd enable and start it, then turn linger on if
/// `boot` says to. `boot` is asked only once the card is read, so a card
/// refused asks nothing. The same card again resets nothing.
pub fn keep(
    systemd: &SystemdUser,
    places: &Places,
    text: &str,
    name: Option<&str>,
    boot: impl FnOnce() -> Boot,
) -> Result<Kept, KeptError> {
    let card = Card::parse(text)?;
    let name = Name::new(&name.map_or_else(|| name_of(&card.title), str::to_string))?;
    keep_card(systemd, places, &card, name, boot)
}

pub fn keep_card(
    systemd: &SystemdUser,
    places: &Places,
    card: &Card,
    name: Name,
    boot: impl FnOnce() -> Boot,
) -> Result<Kept, KeptError> {
    let Some(program) = &card.native else {
        tracing::debug!(title = card.title, "refused: not a native card");
        return Err(KeptError::NotNative(card.title.clone()));
    };
    // A card kept again, its author's next, keeps the rules its person set.
    let rules = rules_of(places, &name)?;
    let content = native(&name, card, program, &rules);
    install(systemd, places, card, name, boot, &content, rules.first)
}

/// Store `card`, write its unit, `content`, with its seal ([`sealed`]),
/// and enable and start it. `content` is rendered from the card and its
/// rules; `first` is those rules' own, which says
/// whether the unit runs in the slice.
pub fn install(
    systemd: &SystemdUser,
    places: &Places,
    card: &Card,
    name: Name,
    boot: impl FnOnce() -> Boot,
    content: &str,
    first: First,
) -> Result<Kept, KeptError> {
    let (unit, unit_path) = (unit_name(&name), places.unit_path(&name));
    let unit_before = regular_text(&unit_path)?;
    let mut active = String::new();
    if let Some(before) = &unit_before {
        saved_unit(places, &name, before)?;
        active = systemd.owns(&unit, &unit_path).map_err(KeptError::Systemd)?;
    } else if systemd.show(&unit, &["LoadState"]).map_err(KeptError::Systemd)?.trim() != "LoadState=not-found" {
        return Err(KeptError::Systemd(format!(
            "{unit} already belongs to a different setup"
        )));
    }
    // Before anything is asked of its person or written of the card: a
    // slice without its weight keeps nothing that would run in it.
    slice_for(systemd, places, &name, first)?;
    let boot = boot();
    let stored = store(places, card, &name)?;
    // `enable --now` leaves a running unit as it is, so a changed unit runs
    // only once it starts again, a start noted as owed before it is written
    // ([`owe`]). The unit names its card's version, so any new card changes it.
    let restart = unit_before.as_deref().is_some_and(|b| b != content);
    if restart {
        owe(systemd, places, &name, &active)?;
    }
    sealed(places, &name, unit_before.as_deref(), content)?;
    systemd.enable(&unit, &unit_path, true).map_err(KeptError::Systemd)?;
    if boot == Boot::TurnOn {
        systemd.ensure_linger("svrngs-keeper", "programs it keeps");
    }
    tracing::debug!(unit, restart, "unit installed");
    if restart {
        systemd.ctl(&["--user", "restart", &unit]).map_err(KeptError::Systemd)?;
    }
    let stored = match stored {
        Stored::Changed { previous, .. } => Stored::Changed {
            previous,
            restarted: restart,
        },
        s => s,
    };
    Ok(Kept {
        name,
        unit,
        port: card.door.port,
        stored,
    })
}

/// The file of the seal on a unit Keeper wrote, beside its card: the
/// names of the texts that unit may hold and be Keeper's own
/// ([`saved_unit`]), a line each. One name, but while the unit is being
/// changed ([`sealed`]).
const SEAL: &str = "unit.hash";

/// The name a seal gives a unit's text: its hash.
fn sealed_as(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

/// One of the writes a kept unit's text is changed by ([`WRITES`]), a
/// closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    /// The seal names the text the unit holds and the one it is to hold.
    Both,
    /// The unit's file takes its new text.
    Unit,
    /// The seal names the new text alone.
    One,
}

/// The order a kept unit and its seal are written in, every write whole
/// or not at all ([`private`]). The seal is what makes a unit Keeper's
/// own, and two files cannot change at one instant, so between the two
/// the seal names both texts: whichever the unit's file holds when a
/// command stops, at any point, is one the seal names. The program is
/// still Keeper's, running what it ran or what it was about to run, and
/// no verb refuses it for a change that did not finish. Not the unit
/// first, which would be a text no seal names; and not the new name
/// alone first, which would disown the unit still on the disk.
const WRITES: [Write; 3] = [Write::Both, Write::Unit, Write::One];

/// Write the unit kept as `name`, `after`, and seal it; `before` is its
/// text now, none where there is no unit yet. The one place a unit and
/// its seal are written, by a keep, a rule and a refresh ([`WRITES`]).
/// Asked with the text a unit already holds, it writes only a seal that
/// does not yet name that text alone: how a change that stopped between
/// its writes is finished by the next.
fn sealed(places: &Places, name: &Name, before: Option<&str>, after: &str) -> Result<(), KeptError> {
    let each = |step| write(places, name, before, after, step);
    WRITES.into_iter().try_for_each(each)?;
    // An older Keeper's unit and seal, open to every account, are made
    // their person's alone though nothing of them was written.
    owner_only(&places.unit_path(name))?;
    owner_only(&places.card_dir(name).join(SEAL))
}

/// `at`, a file Keeper keeps, made its person's alone.
fn owner_only(at: &Path) -> Result<(), KeptError> {
    #[cfg(unix)]
    let made = std::fs::set_permissions(at, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    #[cfg(not(unix))]
    let made = Err(not_here());
    made.map_err(file(at))
}

/// One of [`WRITES`], or nothing where it has nothing to change.
fn write(places: &Places, name: &Name, before: Option<&str>, after: &str, step: Write) -> Result<(), KeptError> {
    let (path, seal) = (places.unit_path(name), places.card_dir(name).join(SEAL));
    let names = regular_text(&seal)?;
    let (one, changes) = (sealed_as(after), before != Some(after));
    let both = || before.map(sealed_as).into_iter().chain([one.clone()]);
    let (at, text) = match step {
        Write::Both if changes => (&seal, both().collect::<Vec<_>>().join("\n")),
        Write::Unit if changes => (&path, after.to_string()),
        Write::One if names.as_deref() != Some(one.as_str()) => (&seal, one.clone()),
        _ => {
            tracing::debug!(
                name = name.as_str(),
                ?step,
                "kept: a write of a unit and its seal with nothing to change"
            );
            return Ok(());
        }
    };
    tracing::debug!(name = name.as_str(), ?step, at = %at.display(), "kept: a write of a unit and its seal");
    if step == Write::Unit {
        std::fs::create_dir_all(&places.units).map_err(file(&places.units))?;
    }
    private(at, text.as_bytes()).map_err(file(at))
}

fn store(places: &Places, card: &Card, name: &Name) -> Result<Stored, KeptError> {
    let dir = places.card_dir(name);
    let (path, previous) = (places.card_path(name), dir.join("previous.yaml"));
    let before = regular_text(&path)?;
    let text = &card.text;
    let stored = match &before {
        None => Stored::New,
        Some(b) if b == text => Stored::Same,
        Some(_) => Stored::Changed {
            previous: previous.clone(),
            restarted: false,
        },
    };
    tracing::debug!(name = name.as_str(), ?stored, "card read");
    // An older Keeper's card and folders, readable by everyone, are made
    // private whatever this keep writes; the same card is left as it was.
    private_dir(&places.data).map_err(file(&places.data))?;
    private_dir(&dir).map_err(file(&dir))?;
    if regular_text(&previous)?.is_some() {
        owner_only(&previous)?;
    }
    match &before {
        Some(_) if stored == Stored::Same => owner_only(&path)?,
        Some(before) => private(&previous, before.as_bytes()).map_err(file(&previous))?,
        None => {}
    }
    if stored != Stored::Same {
        private(&path, text.as_bytes()).map_err(file(&path))?;
    }
    Ok(stored)
}

/// The file of the slice every kept unit names, as Keeper writes it, before
/// anything is started in it: one gone or changed is written again. With
/// no file systemd makes the slice all the same, at its default weight,
/// and says nothing: what is kept would step back no longer (Fedora,
/// systemd 262, 2026-12-03: the file deleted, `restart` exited 0 with the
/// unit active in `kept.slice` and `CPUWeight=[not set]`).
fn slice_file(places: &Places) -> Result<(), KeptError> {
    let slice = places.units.join(SLICE);
    let written = regular_text(&slice)?.as_deref() != Some(SLICE_FILE);
    tracing::debug!(slice = %slice.display(), written, "kept: the slice every kept unit runs in");
    if written {
        std::fs::create_dir_all(&places.units).map_err(file(&places.units))?;
        private(&slice, SLICE_FILE.as_bytes()).map_err(file(&slice))?;
    }
    Ok(())
}

/// The slice at its weight before anything starts in it, judged by what
/// systemd says and not by the file: [`slice_file`], then the manager is
/// asked the slice's weight, told to read its files again when the answer
/// is not [`SLICE_WEIGHT`], and asked once more. A file written whose
/// reload then failed, or one the manager never read, is caught by the
/// answer, where "reload if this wrote it" would pass it for good. Still
/// wrong after a reload is a refusal ([`KeptError::Slice`]): something
/// else sets it, and a start would put what is kept beside its person's
/// own work, unsaid. A reload is enough, with nothing kept started again
/// for it: a weight changed in the file showed on the running slice after
/// one (`CPUWeight=50`, the same Fedora run).
pub fn slice_read(systemd: &SystemdUser, places: &Places) -> Result<(), KeptError> {
    slice_file(places)?;
    for reloaded in [false, true] {
        let said = systemd.show(SLICE, &["CPUWeight"]).map_err(KeptError::Systemd)?;
        let (said, right) = (said.trim(), said.trim() == SLICE_WEIGHT);
        tracing::debug!(said, right, reloaded, "kept: the slice's weight, as systemd says it");
        if right {
            return Ok(());
        }
        if reloaded {
            let said = if said.is_empty() { "nothing" } else { said }.to_string();
            return Err(KeptError::Slice { said });
        }
        systemd.ctl(&["--user", "daemon-reload"]).map_err(KeptError::Systemd)?;
    }
    unreachable!("the second answer returns")
}

/// [`slice_read`] for a program whose person is first, which is every one
/// with nothing set; none for one whose person turned that off, since its
/// unit names no slice and a slice out of order is no reason to refuse it.
fn slice_for(systemd: &SystemdUser, places: &Places, name: &Name, first: First) -> Result<(), KeptError> {
    tracing::debug!(name = name.as_str(), ?first, "kept: whether it runs in the slice");
    match first {
        First::On => slice_read(systemd, places),
        First::Off => Ok(()),
    }
}

/// [`slice_read`] for whoever runs this, through their own user manager
/// and the units folder their environment names. A kept container card
/// asks it each time its unit starts (`serve-card`), since systemd starts
/// that at a boot and after a crash with no verb of Keeper's before it;
/// and every start of a pod asks it before the pod is made in the slice
/// (runtime.rs `slice`), Give's too, which keeps no unit of its own.
pub fn slice_here() -> Result<(), KeptError> {
    slice_read(&SystemdUser::system(), &Places::here()?)
}

/// The rules of the program or pod named `name`. No file is the defaults:
/// nothing was set. A file that is there and cannot be read, or says a
/// word that is no rule, is a refusal, never the defaults: its person set
/// something, and a guess could give the program more than they did.
pub fn rules_of(places: &Places, name: &Name) -> Result<Rules, KeptError> {
    let path = places.rules_path(name);
    let read = match regular_text(&path) {
        Ok(None) => Ok(Rules::default()),
        Ok(Some(text)) => Rules::read(&text),
        Err(KeptError::File { why, .. }) => Err(why),
        Err(other) => Err(other.to_string()),
    };
    tracing::debug!(name = name.as_str(), path = %path.display(), ?read, "kept: its rules, as kept");
    read.map_err(|why| KeptError::Rules {
        name: name.as_str().into(),
        path,
        why,
    })
}

fn rules_write(places: &Places, name: &Name, rules: &str) -> Result<(), KeptError> {
    let (dir, path) = (places.card_dir(name), places.rules_path(name));
    private_dir(&places.data).map_err(file(&places.data))?;
    private_dir(&dir).map_err(file(&dir))?;
    private(&path, rules.as_bytes()).map_err(file(&path))
}

/// How a change of rules reached its program, a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    /// Nothing was asked to change: its rules, as they are.
    Read,
    /// What was asked is what they were already, its unit holds them and
    /// owes no start ([`owed`]): nothing was written.
    Same,
    /// It was running and was started again to take them.
    Restarted,
    /// It was running and held more than the most memory just set, this
    /// size: it was started again, so the size holds from its start.
    Over(Memory),
    /// It was running and took them as it runs, the same process.
    Running,
    /// It was running and took them as it runs, and what it holds beside
    /// the most memory just set, this size, could not be read: nothing was
    /// started again, and the size holds fully only from its next start.
    Unmeasured(Memory),
    /// It was not running, or is not Keeper's to start: at its next start.
    NextStart,
}

/// What a running program holds beside a memory size, by its owner's
/// answer: a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    Over,
    Within,
    /// The owner gave no number: never read as either.
    Untold,
}

/// What a running native unit holds now, beside the most memory its person
/// just set or lowered, asked of systemd once it has read the new size
/// (`systemctl --user show <unit> -P MemoryCurrent`). The kernel takes a
/// size under what a program already holds and leaves the program above it.
/// Fedora, 2026-12-03 (systemd 262, kernel 7.3.6, rootless), a kept program
/// holding 72 MB, then `rules <name> --memory 32m`, no restart:
///
///   memory.current 72 MB, memory.max 33554432, swap.current 0 MB, swap.max 0, events: low 0 high 0 max 0 oom 0 oom_kill 0
///   unit active, restarts 0
///
/// It was stopped only at its next start, at once (`result oom-kill`). So a
/// program over the size is started again by [`rules_kept`], and the size
/// is true from then. `[not set]`, no answer, or anything that is no count
/// of bytes is [`Holds::Untold`]: no guess starts or spares a program.
fn holds(systemd: &SystemdUser, unit: &str, most: Memory) -> Holds {
    let said = systemd.value(unit, "MemoryCurrent");
    // Older systemd prints the most a u64 holds for "not set".
    let held = said.as_ref().ok().and_then(|s| s.parse::<u64>().ok());
    let holds = match held.filter(|held| *held != u64::MAX) {
        Some(held) if held > most.bytes() => Holds::Over,
        Some(_) => Holds::Within,
        None => Holds::Untold,
    };
    tracing::debug!(
        unit,
        ?said,
        most = most.bytes(),
        ?holds,
        "rules: what it holds now, beside the most memory just set"
    );
    holds
}

/// What `rules` did for one name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruled {
    pub name: Name,
    /// The unit of a program Keeper keeps; none for an app it does not.
    pub unit: Option<String>,
    pub rules: Rules,
    pub took: Took,
}

/// Read, or change, the rules of a program Keeper keeps under `name`;
/// `None` when it keeps none by that name ([`rules_given`] is next).
///
/// A change is written beside the card, then the unit is written again
/// and sealed with only the lines its rules decide changed ([`ruled`]):
/// the unit as it is, never its card, is what they are put into, so what
/// it runs is as its person kept it. The card is read for one thing,
/// whether each of its services fits in a memory size asked for
/// (`Rules::fits`), which can refuse the change and writes nothing.
/// Whether it is started again
/// follows what can take the change running: a native unit's cores and
/// memory are read by systemd on its reload, the process left as it is
/// (unit.rs `settings`, with the run); a change of who is first moves it
/// between slices, which only a start does; and a container card's pod
/// has its bounds from when it is made. One more start: a native program
/// that holds more than a memory size just set or lowered, by systemd's
/// answer after that reload ([`holds`]), since the kernel leaves it above
/// the size until then. A program that is not running is never started for
/// a rule. A start that may follow is noted as owed before anything is
/// written ([`owe`]), so the same rules asked again after a change that
/// stopped short finish it, never "already set".
pub fn rules_kept(
    systemd: &SystemdUser,
    places: &Places,
    name: &str,
    change: &Change,
) -> Result<Option<Ruled>, KeptError> {
    let Ok(name) = Name::new(name) else {
        return Ok(None);
    };
    let path = places.unit_path(&name);
    let Some(text) = regular_text(&path)? else {
        tracing::debug!(name = name.as_str(), "rules: no unit of Keeper's by that name");
        return Ok(None);
    };
    saved_unit(places, &name, &text)?;
    let unit = unit_name(&name);
    let active = systemd.owns(&unit, &path).map_err(KeptError::Systemd)?;
    let card_path = places.card_path(&name);
    let card = Card::parse(&std::fs::read_to_string(&card_path).map_err(file(&card_path))?)?;
    let before = rules_of(places, &name)?;
    let done = |rules, took| {
        tracing::debug!(name = name.as_str(), ?rules, ?took, "rules: a kept program's");
        Ok(Some(Ruled {
            name: name.clone(),
            unit: Some(unit.clone()),
            rules,
            took,
        }))
    };
    if change.is_empty() {
        return done(before, Took::Read);
    }
    // How it runs its card is the unit's own to say, as what is written is.
    let runs = unit::runs(&text).ok_or_else(|| unplaced(&name))?;
    let direct = runs == Under::Unit;
    let after = before.changed(change, name.as_str(), runs)?;
    after.fits(name.as_str(), &card)?;
    // The same rules are set already only once a change to them is done:
    // one that stopped after its rules were written, before its unit was
    // or before the start it owed, is finished here.
    let content = ruled(&name, &text, &after)?;
    let owed = owed(systemd, places, &name, &active)?;
    if after == before && content == text && !owed {
        return done(before, Took::Same);
    }
    let running = running(&active);
    let again = after.first != before.first || !direct || owed;
    // A native program's most memory, set or lowered: the one change it
    // may be over as it runs ([`holds`]), so the one that may start it
    // again though it takes the rule running.
    let sized = after
        .memory
        .filter(|new| direct && before.memory.is_none_or(|old| *new < old));
    tracing::debug!(
        unit,
        active,
        running,
        again,
        owed,
        ?sized,
        "rules: whether it is started again to take them"
    );
    // Only a start here needs the slice, and it is asked before anything
    // is written: a refusal leaves the rules and the unit as they were. A
    // size that may start it again asks too, before it is known whether it
    // will: what it holds is read only after the reload. And the start is
    // noted as owed before anything is written ([`owe`]).
    if running && (again || sized.is_some()) {
        slice_for(systemd, places, &name, after.first)?;
        owe(systemd, places, &name, &active)?;
    }
    rules_write(places, &name, &after.text())?;
    sealed(places, &name, Some(&text), &content)?;
    systemd.ctl(&["--user", "daemon-reload"]).map_err(KeptError::Systemd)?;
    systemd.owns(&unit, &path).map_err(KeptError::Systemd)?;
    let restart = || {
        systemd
            .ctl(&["--user", "try-restart", &unit])
            .map_err(KeptError::Systemd)
    };
    let took = match (running, again, sized) {
        (false, ..) => Took::NextStart,
        (true, false, None) => Took::Running,
        (true, true, _) => {
            restart()?;
            Took::Restarted
        }
        (true, false, Some(most)) => match holds(systemd, &unit, most) {
            Holds::Over => {
                restart()?;
                Took::Over(most)
            }
            // Taken as it runs: the start noted for it is not owed.
            Holds::Within => paid(places, &name).map(|()| Took::Running)?,
            Holds::Untold => paid(places, &name).map(|()| Took::Unmeasured(most))?,
        },
    };
    done(after, took)
}

/// The file beside a card that notes a start owed to its program: the run
/// of its unit (systemd's `InvocationID`) that was running when Keeper
/// wrote it a unit only a start takes. Written before that unit is, so a
/// command that stops before the start, or a start that fails, leaves it
/// for the next ([`owed`]): a unit as its rules ask is not current while
/// the run from before it still runs.
const OWED: &str = "start.owed";

/// Note a start owed to the program kept as `name`, its unit `active`
/// (systemd's `ActiveState`), before Keeper writes it a unit only a start
/// takes: the run it is now. One not running owes none, and none is noted.
fn owe(systemd: &SystemdUser, places: &Places, name: &Name, active: &str) -> Result<(), KeptError> {
    if !running(active) {
        return Ok(());
    }
    let run = systemd
        .value(&unit_name(name), "InvocationID")
        .map_err(KeptError::Systemd)?;
    let path = places.card_dir(name).join(OWED);
    tracing::debug!(
        name = name.as_str(),
        run,
        "kept: a start owed, noted before the unit it is for is written"
    );
    private(&path, run.as_bytes()).map_err(file(&path))
}

/// Whether a start noted for the program kept as `name` ([`owe`]) is still
/// owed: its unit, `active`, still runs as the run noted. systemd's word
/// that none runs, or another, settles it, and the note is taken away; so
/// does a run it gives no id for, so no program is started again for good.
fn owed(systemd: &SystemdUser, places: &Places, name: &Name, active: &str) -> Result<bool, KeptError> {
    let Some(noted) = regular_text(&places.card_dir(name).join(OWED))? else {
        return Ok(false);
    };
    let run = match running(active) {
        true => systemd
            .value(&unit_name(name), "InvocationID")
            .map_err(KeptError::Systemd)?,
        false => String::new(),
    };
    let owed = !run.is_empty() && run == noted;
    tracing::debug!(
        name = name.as_str(),
        noted,
        run,
        owed,
        "kept: whether a start noted is still owed"
    );
    if !owed {
        paid(places, name)?;
    }
    Ok(owed)
}

/// The note of a start owed to the program kept as `name` taken away.
fn paid(places: &Places, name: &Name) -> Result<(), KeptError> {
    let path = places.card_dir(name).join(OWED);
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(file(&path)(e)),
        _ => Ok(()),
    }
}

/// A kept program's unit, `text`, under `rules`: the one write behind a
/// change of rule and a refresh (unit.rs `ruled`). The unit Keeper sealed
/// is taken as it is, the lines its rules decide are taken out and
/// today's put in, and nothing else is read: not its card, so a card's
/// file changed since it was kept changes nothing written here, and not
/// what this build would render, so a unit another build wrote keeps
/// every other line of that build's.
fn ruled(name: &Name, text: &str, rules: &Rules) -> Result<String, KeptError> {
    let again = unit::ruled(text, rules);
    tracing::debug!(
        name = name.as_str(),
        placed = again.is_some(),
        changed = again.as_deref().is_some_and(|again| again != text),
        "kept: a unit under its rules, by its own lines"
    );
    again.ok_or_else(|| unplaced(name))
}

/// Why a unit Keeper sealed takes no rule: it has no place for one as
/// Keeper lays a unit out, so nothing of it is changed.
fn unplaced(name: &Name) -> KeptError {
    KeptError::Systemd(format!(
        "{} is not laid out as svrngs-keeper writes a unit, so it was left as it is: keep or run its card again",
        unit_name(name)
    ))
}

/// What `refresh` did with one program kept here, a closed set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refreshed {
    /// Its unit holds the lines its rules ask for today, its manager has
    /// read it, and no run from before it was written still runs ([`owed`]):
    /// nothing was written or restarted.
    Current,
    /// Its unit was written again with those lines and sealed, or held
    /// them already and its manager had not read it or a start it owed was
    /// not made; `restarted` when it was running, so it was started again
    /// to take its unit. One not running is not started.
    Rendered { restarted: bool },
    /// Left as it is, and why.
    Left(String),
}

/// Bring every program kept here under its rules: how one kept by an
/// older Keeper comes under them with no step for its person. Each unit
/// Keeper sealed is taken as it is and written again with the lines its
/// rules ask for today, as a change of rule writes one ([`ruled`]) and
/// sealed the same way, so only those lines change and never what it
/// runs: its card is not read. Then systemd reads its files once, and
/// each unit written again that was running is asked to start again,
/// since a unit changes slices only at a start; `--no-block`, so one slow
/// stop holds up no other.
///
/// A unit that holds those lines already is left alone, whichever build
/// of Keeper wrote the rest of it: asked again, this changes nothing and
/// restarts nothing, and two builds with the same rules agree on every
/// unit. One program that cannot be brought under them is left as it is
/// and said, and the others go on: a unit that is not the one Keeper
/// sealed (its person changed it), one its manager loads from elsewhere
/// or with overrides, rules that cannot be read, a slice without its
/// weight, or a name another command holds (`hold`, the command's lock
/// for a name, kept until this ends).
///
/// A unit Keeper sealed that its manager has not read yet
/// (`NeedDaemonReload`) is what a pass stopped between its write and its
/// reload leaves: it is read now and counted as rendered again. So is one
/// still running the run noted before its unit was written ([`owe`]),
/// which a pass stopped before the start leaves, or a start that failed:
/// it is started again now. And one whose change stopped between its
/// writes ([`WRITES`]) is finished here: a unit still as it was is
/// written as any other, and a seal that still names two texts is made
/// the unit's own alone.
pub fn refresh<L>(
    systemd: &SystemdUser,
    places: &Places,
    mut hold: impl FnMut(&Name) -> Result<L, String>,
) -> Result<Vec<(Name, Refreshed)>, KeptError> {
    let (mut did, mut held) = (Vec::new(), Vec::new());
    for name in names(places)? {
        let Ok(name) = Name::new(&name) else {
            tracing::debug!(
                name,
                "refresh: a folder whose name no program is kept under is passed over"
            );
            continue;
        };
        let one = match hold(&name) {
            Ok(lock) => {
                held.push(lock);
                again(systemd, places, &name)
            }
            Err(why) => Err(KeptError::Systemd(why)),
        };
        tracing::debug!(name = name.as_str(), ?one, "refresh: one program kept here");
        match one {
            Ok(None) => {}
            Ok(Some(one)) => did.push((name, one)),
            Err(why) => did.push((name, Refreshed::Left(why.to_string()))),
        }
    }
    let rendered = |r: &Refreshed| matches!(r, Refreshed::Rendered { .. });
    if did.iter().any(|(_, r)| rendered(r)) {
        systemd.ctl(&["--user", "daemon-reload"]).map_err(KeptError::Systemd)?;
    }
    for (name, one) in did.iter_mut().filter(|(_, r)| rendered(r)) {
        let (unit, path) = (unit_name(name), places.unit_path(name));
        let restarted = systemd.owns(&unit, &path).and_then(|active| {
            let running = running(&active);
            tracing::debug!(
                unit,
                active,
                running,
                "refresh: whether it is started again to take its unit"
            );
            if running {
                systemd.ctl(&["--user", "try-restart", "--no-block", &unit])?;
            }
            Ok(running)
        });
        *one = match restarted {
            Ok(restarted) => Refreshed::Rendered { restarted },
            Err(why) => Refreshed::Left(format!(
                "its unit was rendered again, and it was not started again: {why}"
            )),
        };
    }
    Ok(did)
}

/// `refresh --json`'s answer: the names whose unit was rendered again,
/// those of them started again, and each one left with why. A program
/// already current is in none of the three.
pub fn refresh_reply(did: &[(Name, Refreshed)]) -> serde_json::Value {
    let names = |pick: fn(&Refreshed) -> bool| -> Vec<&str> {
        let picked = did.iter().filter(|(_, one)| pick(one));
        picked.map(|(name, _)| name.as_str()).collect()
    };
    let left = did.iter().filter_map(|(name, one)| match one {
        Refreshed::Left(why) => Some(serde_json::json!({ "name": name.as_str(), "why": why })),
        _ => None,
    });
    serde_json::json!({
        "kind": "refreshed",
        "rendered": names(|one| matches!(one, Refreshed::Rendered { .. })),
        "restarted": names(|one| matches!(one, Refreshed::Rendered { restarted: true })),
        "left": left.collect::<Vec<_>>(),
    })
}

/// [`refresh`] for the program kept as `name`: its unit given the lines
/// its rules ask for, and whether its manager has it to read. None for a
/// card that stays with no unit: it is not kept here now.
fn again(systemd: &SystemdUser, places: &Places, name: &Name) -> Result<Option<Refreshed>, KeptError> {
    let (unit, path) = (unit_name(name), places.unit_path(name));
    let Some(text) = regular_text(&path)? else {
        tracing::debug!(
            name = name.as_str(),
            "refresh: a card with no unit is not kept here now"
        );
        return Ok(None);
    };
    saved_unit(places, name, &text)?;
    let rules = rules_of(places, name)?;
    let content = ruled(name, &text, &rules)?;
    let said = systemd
        .show(&unit, &["NeedDaemonReload", "ActiveState"])
        .map_err(KeptError::Systemd)?;
    let field = |key: &str| said.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    let (same, unread) = (content == text, field("NeedDaemonReload") == Some("yes"));
    let active = field("ActiveState").unwrap_or_default();
    let owed = owed(systemd, places, name, active)?;
    tracing::debug!(
        unit,
        same,
        unread,
        owed,
        "refresh: whether its unit holds the lines its rules ask for, is read, and owes no start"
    );
    if same {
        // A seal that names two texts, as a change stopped after the
        // unit's write leaves it, is made this text's alone.
        sealed(places, name, Some(&text), &text)?;
        let read = if unread || owed {
            Refreshed::Rendered { restarted: false }
        } else {
            Refreshed::Current
        };
        return Ok(Some(read));
    }
    // Before anything is written: its manager runs this file and no
    // override of it, and the slice it will name has its weight. A unit
    // not read yet cannot be asked the first, and is asked after the reload.
    if !unread {
        systemd.owns(&unit, &path).map_err(KeptError::Systemd)?;
    }
    slice_for(systemd, places, name, rules.first)?;
    owe(systemd, places, name, active)?;
    sealed(places, name, Some(&text), &content)?;
    Ok(Some(Refreshed::Rendered { restarted: false }))
}

/// Whether a unit in `active`, systemd's `ActiveState`, is running or on
/// its way up: what a restart is for.
fn running(active: &str) -> bool {
    matches!(active, "active" | "activating" | "reloading")
}

/// Read, or change, the rules of an app Keeper keeps no card for: one
/// something else starts through this library's runtime (Give, for a
/// group), which reads the same file by the pod's name when it makes the
/// pod (runtime.rs `launch`). Nothing is restarted: the app is not
/// Keeper's to start, and takes them at its next start. A name that has
/// neither rules here already nor a pod Podman knows is refused: a typo
/// would otherwise write rules nothing reads. `runs` is how a pod runs on
/// this computer ([`Under::Pod`], or [`Under::MachinePod`] on a Mac).
pub fn rules_given(
    podman: &Podman,
    places: &Places,
    name: &str,
    change: &Change,
    runs: Under,
) -> Result<Ruled, KeptError> {
    let name = Name::new(name).map_err(|_| KeptError::Unknown(name.into()))?;
    let set = regular_text(&places.rules_path(&name))?.is_some();
    let pod = if set {
        Ok(true)
    } else {
        podman.answers(&["pod", "exists", name.as_str()])
    };
    tracing::debug!(
        name = name.as_str(),
        set,
        ?pod,
        "rules: an app Keeper keeps no card for"
    );
    match pod {
        Ok(true) => {}
        Ok(false) => return Err(KeptError::Unknown(name.as_str().into())),
        Err(why) => {
            return Err(KeptError::Unasked {
                name: name.as_str().into(),
                why: why.to_string(),
            });
        }
    }
    let before = rules_of(places, &name)?;
    let done = |rules, took| {
        tracing::debug!(name = name.as_str(), ?rules, ?took, "rules: a given app's");
        Ok(Ruled {
            name: name.clone(),
            unit: None,
            rules,
            took,
        })
    };
    if change.is_empty() {
        return done(before, Took::Read);
    }
    let after = before.changed(change, name.as_str(), runs)?;
    if after == before {
        return done(before, Took::Same);
    }
    rules_write(places, &name, &after.text())?;
    done(after, Took::NextStart)
}

fn regular_text(path: &Path) -> Result<Option<String>, KeptError> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => std::fs::read_to_string(path).map(Some).map_err(file(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(file(path)(e)),
        Ok(_) => Err(KeptError::File {
            path: path.into(),
            why: "expected a regular file".into(),
        }),
    }
}

fn saved_unit(places: &Places, name: &Name, text: &str) -> Result<(), KeptError> {
    let seal = regular_text(&places.card_dir(name).join(SEAL))?;
    let card = regular_text(&places.card_path(name))?;
    let ours = match seal.as_deref() {
        // One of the texts its seal names: the one, or either of the two
        // of a change in the writing ([`WRITES`]).
        Some(seal) => card.is_some() && seal.lines().any(|named| named == sealed_as(text)),
        // An older native card can prove its exact generated fragment, as
        // Keeper wrote it then: before the seal, so before the slice, what
        // goes first for memory and any rule, which is how a unit whose
        // person is not first reads today.
        None => card.and_then(|c| Card::parse(&c).ok()).is_some_and(|c| {
            let then = Rules {
                first: First::Off,
                ..Rules::default()
            };
            let older = |n| native(name, &c, n, &then) == text;
            c.native.as_ref().is_some_and(older)
        }),
    };
    tracing::debug!(name = name.as_str(), ours, "kept: unit compared with the saved setup");
    ours.then_some(()).ok_or_else(|| {
        KeptError::Systemd(format!(
            "{} does not match a saved setup; review it in your service manager",
            name.as_str()
        ))
    })
}

/// A kept card and its verified registration, by name.
fn kept(systemd: &SystemdUser, places: &Places, name: &str) -> Result<(Name, String, String), KeptError> {
    let name = Name::new(name).map_err(|_| KeptError::NotKept(name.to_string()))?;
    let path = places.unit_path(&name);
    let text = regular_text(&path)?.ok_or_else(|| KeptError::NotKept(name.as_str().into()))?;
    saved_unit(places, &name, &text)?;
    let unit = unit_name(&name);
    let active = systemd.owns(&unit, &path).map_err(KeptError::Systemd)?;
    Ok((name, unit, active))
}

/// Stop it until it is started again: `disable --now`, so a boot does not
/// start it either.
pub fn stop(systemd: &SystemdUser, places: &Places, name: &str) -> Result<Name, KeptError> {
    let (name, unit, _) = kept(systemd, places, name)?;
    systemd
        .ctl(&["--user", "disable", "--now", &unit])
        .map_err(KeptError::Systemd)?;
    Ok(name)
}

/// Start it, and at each boot again: `enable --now`.
pub fn start(systemd: &SystemdUser, places: &Places, name: &str) -> Result<Name, KeptError> {
    let (name, unit, active) = kept(systemd, places, name)?;
    slice_for(systemd, places, &name, rules_of(places, &name)?.first)?;
    if active == "failed" {
        tracing::debug!(unit, "kept:start_reset_failed");
        systemd
            .ctl(&["--user", "reset-failed", &unit])
            .map_err(KeptError::Systemd)?;
    } else {
        tracing::debug!(unit, state = active.trim(), "kept:start_without_reset");
    }
    systemd
        .ctl(&["--user", "enable", "--now", &unit])
        .map_err(KeptError::Systemd)?;
    Ok(name)
}

/// Restart a running unit. Only an explicit `start` undoes a stop.
pub fn restart(systemd: &SystemdUser, places: &Places, name: &str) -> Result<Name, KeptError> {
    let (name, unit, _) = kept(systemd, places, name)?;
    slice_for(systemd, places, &name, rules_of(places, &name)?.first)?;
    systemd
        .ctl(&["--user", "try-restart", &unit])
        .map_err(KeptError::Systemd)?;
    Ok(name)
}

/// Run it here no longer: its unit is stopped and deleted. Its card stays,
/// in the folder this returns, and so does the program's own folder.
pub fn remove(systemd: &SystemdUser, places: &Places, name: &str) -> Result<PathBuf, KeptError> {
    let (name, unit, _) = kept(systemd, places, name)?;
    systemd
        .uninstall(&unit, &places.unit_path(&name))
        .map_err(KeptError::Systemd)?;
    Ok(places.card_dir(&name))
}

/// Whether a kept card's unit runs, as systemd answered.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Running {
    /// `active`, since the time systemd gave (`HH:MM`), if it gave one.
    Since(Option<String>),
    /// `activating`, or `reloading`: on its way up.
    Starting,
    /// `inactive` or `deactivating`: stopped, as asked.
    Stopped,
    /// `failed`, with systemd's `Result` (`exit-code`, `start-limit-hit`, …).
    Failed(String),
}

/// When a kept card's unit starts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Starts {
    /// Enabled, and the user's manager lingers: at boot, before login.
    AtBoot,
    /// Enabled, without linger: when its user logs in.
    AtLogin,
    /// Enabled, and whether it lingers could not be read (why).
    Enabled(String),
    /// Not enabled: only when someone starts it.
    ByHand,
}

/// Why a kept card's unit last stopped, where its owner says: a closed
/// set, and absent where the owner keeps no account (launchd) or its
/// account could not be read. Never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    /// systemd's result `oom-kill`, in the unit's `Result` or, where that
    /// says something later, in its journal ([`last_stop`]): the kernel
    /// stopped it for memory, this computer short of it or the program
    /// past the most its person set.
    Memory,
}

/// A kept card's unit, as `systemctl --user show` reads it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    pub running: Running,
    pub starts: Starts,
    pub restarts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
}

/// What `list` shows of one card in the data folder.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Row {
    Kept {
        name: String,
        port: u16,
        status: Status,
        /// Only what its person set ([`Rules`]).
        rules: Rules,
        /// The same, each in the word `rules` takes for it ([`Typed`]).
        typed: Typed,
        /// The rules its person can set for it on this computer, by how it
        /// is run ([`Under::can`]): what `rules` refuses is not among them.
        can: &'static [Rule],
    },
    /// Its card stays and its unit was removed.
    Removed { name: String, dir: PathBuf },
    /// Its card or its state could not be read, and why: no guess is shown.
    Unread { name: String, why: String },
}

/// The properties `status` reads.
pub const SHOWN: [&str; 5] = ["LoadState", "ActiveState", "Result", "NRestarts", "UnitFileState"];

/// Read `systemctl --user show -p` output for [`SHOWN`] and
/// `ActiveEnterTimestamp`, beside whether the manager lingers.
pub fn status(show: &str, lingers: Result<bool, String>) -> Result<Status, String> {
    let get = |key: &str| {
        show.lines()
            .find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
            .map(str::trim)
    };
    if get("LoadState") != Some("loaded") {
        return Err(format!(
            "its unit is not loaded ({})",
            get("LoadState").unwrap_or("no LoadState")
        ));
    }
    let running = match get("ActiveState") {
        Some("active") => Running::Since(
            // `Sun 2026-11-22 09:14:03 PST`: its time, to the minute.
            get("ActiveEnterTimestamp")
                .and_then(|t| t.split_whitespace().nth(2))
                .and_then(|t| t.get(..5))
                .map(str::to_string),
        ),
        Some("activating" | "reloading") => Running::Starting,
        Some("inactive" | "deactivating") => Running::Stopped,
        Some("failed") => Running::Failed(get("Result").unwrap_or("").to_string()),
        other => return Err(format!("ActiveState {other:?} is not one svrngs-keeper reads")),
    };
    let starts = match get("UnitFileState") {
        Some("enabled" | "enabled-runtime" | "linked" | "linked-runtime" | "alias") => match lingers {
            Ok(true) => Starts::AtBoot,
            Ok(false) => Starts::AtLogin,
            Err(why) => Starts::Enabled(why),
        },
        Some(_) => Starts::ByHand,
        None => return Err("systemd gave no UnitFileState".into()),
    };
    let restarts = get("NRestarts")
        .and_then(|n| n.parse().ok())
        .ok_or("systemd gave no NRestarts")?;
    let stopped = (get("Result") == Some("oom-kill")).then_some(Stopped::Memory);
    Ok(Status {
        running,
        starts,
        restarts,
        stopped,
    })
}

/// When the unit last became active, as `--since` takes it
/// (`2026-12-03 11:20:05`), from the `ActiveEnterTimestamp` in `show`
/// (`Thu 2026-12-03 11:20:05 PST`); none where systemd gave none in that
/// shape, as for a unit that never ran.
fn active_since(show: &str) -> Option<String> {
    let at = show.lines().find_map(|l| l.strip_prefix("ActiveEnterTimestamp="))?;
    let mut words = at.split_whitespace().skip(1);
    let (day, time) = (words.next()?, words.next()?);
    let shaped =
        |word: &str, len, between| word.len() == len && word.bytes().all(|b| b.is_ascii_digit() || b == between);
    (shaped(day, 10, b'-') && shaped(time, 8, b':')).then(|| format!("{day} {time}"))
}

/// Why a unit last stopped, where its `Result` does not say, from the
/// journal systemd keeps ([`SystemdUser::results`]). `Result` holds only
/// the last result, and systemd starts a kept unit again after a failure
/// (`Restart=on-failure`, four starts a minute), so a program stopped for
/// memory says `oom-kill` there for the two seconds before each restart
/// and `start-limit-hit` once it is left stopped. Fedora, 2026-12-03
/// (systemd 262, kernel 7.3.6, rootless), a growing program held to 64m,
/// seconds after its start, with nothing saying memory was why:
///
///   unit failed/failed result start-limit-hit restarts 4 | budgetprobe4   keeps stopping, so it was left stopped · starts when this computer starts · 4 restarts · port 18481 · at most 64m of memory
///
/// while the journal held, for the same unit:
///
///   "UNIT_RESULT":"oom-kill" "UNIT_RESULT":"oom-kill" "UNIT_RESULT":"oom-kill" "UNIT_RESULT":"oom-kill" "UNIT_RESULT":"start-limit-hit"
///
/// So it is asked of two states, and the last result that is not
/// `start-limit-hit` decides, `oom-kill` being memory:
///
/// - left stopped (`failed`, `start-limit-hit`): of what was written
///   since the unit last became active, the run that ended it. A unit
///   restarted by hand too often is left stopped too, and a stop for
///   memory from days before is no part of that.
/// - running or starting, with restarts: of its last entries. No time
///   systemd gives bounds them, since the stop came before this run; but
///   each restart counted follows a failure, whose result is the newest
///   the journal holds.
///
/// Any other failure's `Result` is its own last result, and a unit that
/// has not been restarted has no stop to explain: neither asks. A journal
/// that cannot be read, or holds no result, is not known: `None`.
fn last_stop(systemd: &SystemdUser, unit: &str, status: &Status, show: &str) -> Option<Stopped> {
    let since = match &status.running {
        Running::Failed(result) if result == "start-limit-hit" => active_since(show),
        Running::Since(_) | Running::Starting if status.restarts > 0 => None,
        Running::Failed(_) | Running::Since(_) | Running::Starting | Running::Stopped => {
            tracing::debug!(unit, running = ?status.running, restarts = status.restarts, "kept: why it last stopped is not asked of the journal");
            return None;
        }
    };
    let results = match systemd.results(unit, since.as_deref()) {
        Ok(results) => results,
        Err(why) => {
            tracing::debug!(
                unit,
                ?since,
                why,
                "kept: the journal could not be read, so why it last stopped is not known"
            );
            return None;
        }
    };
    let last = results.iter().rfind(|result| *result != "start-limit-hit");
    let stopped = (last.map(String::as_str) == Some("oom-kill")).then_some(Stopped::Memory);
    tracing::debug!(
        unit,
        ?since,
        ?results,
        ?last,
        ?stopped,
        "kept: why it last stopped, by the journal's last result"
    );
    stopped
}

/// How systemd runs a kept card: directly, or in a pod of its own.
fn under(card: &Card) -> Under {
    if card.native.is_some() { Under::Unit } else { Under::Pod }
}

/// Every card kept here, in name order.
pub fn list(systemd: &SystemdUser, places: &Places) -> Result<Vec<Row>, KeptError> {
    let lingers = systemd.lingers();
    listed(places, under, |name| {
        let path = places.unit_path(name);
        let Some(text) = regular_text(&path).map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        saved_unit(places, name, &text).map_err(|e| e.to_string())?;
        systemd.owns(&unit_name(name), &path)?;
        let mut properties = SHOWN.to_vec();
        properties.push("ActiveEnterTimestamp");
        let show = systemd.show(&unit_name(name), &properties)?;
        let mut status = status(&show, lingers.clone())?;
        // `Result` first; where it says something later, the journal.
        status.stopped = match status.stopped {
            Some(by_result) => {
                tracing::debug!(
                    name = name.as_str(),
                    ?by_result,
                    "kept: why it last stopped, by its Result"
                );
                Some(by_result)
            }
            None => last_stop(systemd, &unit_name(name), &status, &show),
        };
        Ok(Some(status))
    })
}

/// Each card in the data folder, in name order: `runs` says how what
/// keeps a card here runs it, and `observe` what that says of it now.
pub fn listed(
    places: &Places,
    runs: impl Fn(&Card) -> Under,
    observe: impl Fn(&Name) -> Result<Option<Status>, String>,
) -> Result<Vec<Row>, KeptError> {
    let row = |name| row(places, name, &runs, &observe);
    Ok(names(places)?.into_iter().map(row).collect())
}

/// The folder of each card kept here, by name, in name order.
fn names(places: &Places) -> Result<Vec<String>, KeptError> {
    let mut names = match std::fs::read_dir(&places.data) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.path().join("compose.yaml").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(file(&places.data)(e)),
    };
    names.sort();
    Ok(names)
}

fn row(
    places: &Places,
    name: String,
    runs: &impl Fn(&Card) -> Under,
    observe: &impl Fn(&Name) -> Result<Option<Status>, String>,
) -> Row {
    let unread = |why: String| {
        tracing::debug!(name, why, "could not read");
        Row::Unread {
            name: name.clone(),
            why,
        }
    };
    let Ok(n) = Name::new(&name) else {
        return unread("not a name svrngs-keeper keeps a card under".into());
    };
    let dir = places.card_dir(&n);
    let card = match std::fs::read_to_string(places.card_path(&n)).map(|t| Card::parse(&t)) {
        Ok(Ok(card)) => card,
        Ok(Err(why)) => return unread(why.to_string()),
        Err(why) => return unread(why.to_string()),
    };
    let rules = match rules_of(places, &n) {
        Ok(rules) => rules,
        Err(why) => return unread(why.to_string()),
    };
    match observe(&n) {
        Ok(Some(status)) => Row::Kept {
            name,
            port: card.door.port,
            status,
            rules,
            typed: rules.typed(),
            can: runs(&card).can(),
        },
        Ok(None) => Row::Removed { name, dir },
        Err(why) => unread(why),
    }
}

impl std::fmt::Display for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Row::Kept {
                name,
                port,
                status,
                rules,
                ..
            } => {
                let short = match (rules.first, rules.memory) {
                    (_, Some(most)) => {
                        format!("it ran out of memory, at the {most} you set or with this computer short")
                    }
                    (First::On, None) => "this computer ran short of memory, and what you share goes first".into(),
                    (First::Off, None) => "this computer ran short of memory".into(),
                };
                let for_memory = status.stopped == Some(Stopped::Memory);
                // Left stopped after its restarts, each stop for memory:
                // what to do about it is a line of its own, below.
                let left = for_memory && matches!(&status.running, Running::Failed(r) if r == "start-limit-hit");
                let running = match &status.running {
                    Running::Since(Some(at)) => format!("running since {at}"),
                    Running::Since(None) => "running".into(),
                    Running::Starting => "starting".into(),
                    Running::Stopped => "stopped".into(),
                    Running::Failed(_) if left => match (rules.memory, rules.first) {
                        (Some(most), _) => {
                            format!("kept needing more than the {most} of memory you gave it, so it was left stopped")
                        }
                        (None, First::On) => "this computer ran short of memory, and what you keep for others goes \
                                              first, so it was left stopped"
                            .into(),
                        (None, First::Off) => "this computer ran short of memory, so it was left stopped".into(),
                    },
                    Running::Failed(_) if status.stopped == Some(Stopped::Memory) => format!("stopped: {short}"),
                    Running::Failed(r) if r == "start-limit-hit" => "keeps stopping, so it was left stopped".into(),
                    Running::Failed(r) => format!("stopped: it failed ({r})"),
                };
                let starts = match &status.starts {
                    Starts::AtBoot => "starts when this computer starts".into(),
                    Starts::AtLogin => "starts when you log in".into(),
                    Starts::Enabled(why) => {
                        format!("starts when you log in, or at boot if your account runs then ({why})")
                    }
                    Starts::ByHand => format!("starts only when you start it (svrngs-keeper start {name})"),
                };
                // Running again after a stop for memory: said by its count.
                let again = for_memory && matches!(&status.running, Running::Since(_) | Running::Starting);
                write!(
                    f,
                    "{name}   {running} · {starts} · {} restart{}{} · port {port}",
                    status.restarts,
                    if status.restarts == 1 { "" } else { "s" },
                    if again { ", the last for memory" } else { "" }
                )?;
                if rules.first == First::Off {
                    write!(f, " · not behind your own work")?;
                }
                if let Some(cores) = rules.cores {
                    write!(f, " · at most {cores} cores")?;
                }
                if let Some(memory) = rules.memory {
                    write!(f, " · at most {memory} of memory")?;
                }
                match (left, rules.memory) {
                    (false, _) => Ok(()),
                    (true, Some(_)) => write!(
                        f,
                        "\n    To give it more: svrngs-keeper rules {name} --memory <size>, or none for no limit. \
                         Then start it: svrngs-keeper start {name}"
                    ),
                    (true, None) => write!(
                        f,
                        "\n    Start it again when this computer has room: svrngs-keeper start {name}"
                    ),
                }
            }
            Row::Removed { name, dir } => write!(
                f,
                "{name}   not run here · its card is in {} (svrngs-keeper keep {} runs it again)",
                dir.display(),
                dir.display()
            ),
            Row::Unread { name, why } => write!(f, "{name}   could not be read: {why}"),
        }
    }
}

#[cfg(test)]
#[path = "kept/tests.rs"]
mod tests;
