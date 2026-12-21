// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's seed kept on this computer: its salt drawn and kept on disk, beside its `origin` and relays (PLAN §4;
//! DESIGN §6; GROUP_RELAYS.md §7).

use std::path::{Path, PathBuf};

use crate::namespaces_in;
/// The seed, its id and the belief in an issuer's answer are svrngs-core's
/// since u4-5, so a browser's page reads a seed with this body.
pub use crate::seed::{answered, Seed};
/// A group's name and a person's share the core's one rule (u2-9).
pub use crate::Name;
use ed25519_dalek::VerifyingKey;

use std::collections::BTreeSet;

use crate::iroh::RelayUrl;
use crate::link::Origin;
use svrngs_core::relay::{Meeting, Url};

/// The one spelling of the seed's file name in a group's directory.
const SEED_FILE: &str = "seed.json";

// The one spelling of the kept origin's file name in a group's directory:
// the node's, which reads it for the home page too.
use crate::invite::{kept_page, ORIGIN_FILE};

/// The one spelling of the kept relay's file name in a group's directory.
const RELAY_FILE: &str = "relay";

/// A new group's seed: `founder` names `key`'s holder; 16 drawn bytes make a same-named group by the same person a
/// second group (EUDOXIA_JUDGE §2a).
#[expect(clippy::disallowed_methods, reason = "draws a group's salt")]
pub fn draw(name: Name, founder: Name, key: VerifyingKey) -> Seed {
    let mut salt = [0u8; 16];
    // As identity.rs: getrandom failing is a host with no entropy, and
    // no group can be made on it.
    getrandom::fill(&mut salt).expect("failed to draw a group's salt");
    Seed::from_parts(name, founder, key, salt)
}

/// Why a group's seed or origin could not be written or read.
#[derive(Debug, thiserror::Error)]
pub enum SeedError {
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot read {path}: {why}")]
    Read { path: PathBuf, why: String },
}

/// Write `seed` into `dir`, the group's directory, with the register's
/// seed beside it.
pub fn write_seed(dir: &Path, seed: &Seed) -> Result<(), SeedError> {
    keep(dir, dir.join(SEED_FILE), &seed.to_text())
}

/// Read the seed in `dir`, or `None` when the directory holds none.
pub fn read_seed(dir: &Path) -> Result<Option<Seed>, SeedError> {
    read_kept(&dir.join(SEED_FILE), Seed::from_text)
}

/// The file at `path` read by `parse`, or `None` when it is not there: how
/// the seed and the relay are read back.
fn read_kept<T, E: ToString>(
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Result<Option<T>, SeedError> {
    let Some(raw) = kept(path)? else {
        return Ok(None);
    };
    let why = |e: E| SeedError::Read {
        path: path.into(),
        why: e.to_string(),
    };
    parse(&raw).map(Some).map_err(why)
}

/// The seed in `dir` as written, or `None` when the directory holds none:
/// what the issuer's node answers a link's ask with
/// (`crate::redeem::SeedText`).
pub fn seed_text(dir: &Path) -> Result<Option<String>, String> {
    kept(&dir.join(SEED_FILE)).map_err(|e| e.to_string())
}

/// Keep `origin` in `dir`, the group's directory, as the page its links
/// print on from here.
pub fn write_origin(dir: &Path, origin: &Origin) -> Result<(), SeedError> {
    let path = dir.join(ORIGIN_FILE);
    tracing::debug!(target: "group", path = %path.display(), origin = origin.as_str(), "group: origin kept");
    keep(dir, path, origin.as_str())
}

/// Keep `relay` in `dir`, the group's directory, as where this computer
/// meets the group.
pub fn write_relay(dir: &Path, relay: &RelayUrl) -> Result<(), SeedError> {
    let path = dir.join(RELAY_FILE);
    tracing::debug!(target: "group", path = %path.display(), %relay, "group: relay kept");
    keep(dir, path, &relay.to_string())
}

/// Write `contents` to `path`, a file in `dir`, the group's directory,
/// making the directory first: how the seed and the origin are kept.
fn keep(dir: &Path, path: PathBuf, contents: &str) -> Result<(), SeedError> {
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&path, contents))
        .map_err(|source| SeedError::Write { path, source })
}

/// What `path` holds, `None` when there is no file; any other failure is a [`SeedError::Read`] naming the file, never
/// an absence (ARCH 6).
pub(crate) fn kept(path: &Path) -> Result<Option<String>, SeedError> {
    crate::declared::present(std::fs::read_to_string(path)).map_err(|e| SeedError::Read {
        path: path.to_path_buf(),
        why: e.to_string(),
    })
}

impl crate::node::Host {
    /// Keep `seed`'s group here: journal, seed, `origin`, roster and where it meets; what `new` and `join` both write
    /// in one order, so either gives the same.
    pub fn keep_group(
        &self,
        seed: &Seed,
        origin: Option<&Origin>,
        own: &[Url],
    ) -> Result<(), String> {
        let rail = &self.rail;
        let dir = rail.group_dir(&seed.id()).map_err(|e| e.to_string())?;
        let own: BTreeSet<Url> = own
            .iter()
            .filter(|r| !self.build.contains(r) && !self.emergency.contains(r))
            .cloned()
            .collect();
        let founds = seed.founder_actor() == self.actor;
        tracing::debug!(target: "group", group = %seed.id(), ?own, founds, "group: kept, where it meets in its record from its founder, else the link's relay in its file");
        let filed = own.first().filter(|_| !founds).cloned().map(RelayUrl::from);
        write_seed(&dir, seed)
            .and_then(|()| origin.map_or(Ok(()), |origin| write_origin(&dir, origin)))
            .and_then(|()| filed.map_or(Ok(()), |relay| write_relay(&dir, &relay)))
            .map_err(|e: SeedError| e.to_string())?;
        // One step, so a round's cut over never reads the group seeded and
        // not yet said to meet anywhere ([`crate::node::Host::meeting`]).
        let _meeting = (self.meeting.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        rail.set_seed(&seed.id(), &seed.roster())
            .map_err(|e| e.to_string())?;
        if founds {
            let said = rail.commit(&seed.id(), &svrngs_core::MeetsAt(own.clone()));
            said.map_err(|e| e.to_string())?
                .map_err(|why| format!("{why:?}"))?;
        }
        // Its record says where it meets from now on: a relay kept asked
        // here would outlast the keeper's taking it away (requirement 5).
        self.held
            .send_modify(|h| h.asked.retain(|r| !own.contains(r)));
        self.refresh();
        Ok(())
    }

    /// Where `group` meets, or the keeper's new relays: empty `relays` asks, any other replaces; only the keeper's act
    /// counts. Id, people, files untouched.
    pub fn meet(&self, group: &str, relays: &[RelayUrl]) -> Result<Vec<RelayUrl>, String> {
        let r = self.rail.register(group).map_err(|e| e.to_string())?;
        if relays.is_empty() {
            return Ok(r
                .meets
                .unwrap_or_default()
                .into_iter()
                .map(RelayUrl::from)
                .collect());
        }
        let only = || "only the group's keeper decides where it meets".to_string();
        if r.keeper.as_deref() != Some(self.actor.as_str()) {
            tracing::debug!(target: "group", group, keeper = ?r.keeper, "group: meet — refused, not the keeper");
            return Err(only());
        }
        let asked: BTreeSet<Url> = relays.iter().cloned().map(Into::into).collect();
        self.by_keeper(group, &svrngs_core::MeetsAt(asked), only())?;
        Ok(relays.to_vec())
    }

    /// The keeper lets each computer of `group` host `per_computer` visitors at once; only the keeper's act counts;
    /// past the profile's most is refused.
    pub fn slots(&self, group: &str, per_computer: u8) -> Result<(), String> {
        let most = eudoxia_community::GUESTS_MOST;
        tracing::debug!(target: "group", group, per_computer, most, "group: slots per computer, at most the profile's most");
        if per_computer > most {
            return Err(format!(
                "the guest limit is at most {most} at a time on each computer"
            ));
        }
        let only = "only the group's keeper sets the guest limit";
        self.by_keeper(group, &svrngs_core::SlotsAt(per_computer), only.into())
    }

    /// The keeper's `act` committed to `group`, then the node refreshed; refused with `only` when this computer isn't
    /// the keeper, else in the record's words.
    fn by_keeper<C>(&self, group: &str, act: &C, only: String) -> Result<(), String>
    where
        C: svrngs_core::Command<Refusal = svrngs_core::HandOnRefusal>,
    {
        let said = self.rail.commit_said(group, act);
        said.map_err(|e| e.to_string())?.map_err(|why| match why {
            svrngs_core::HandOnRefusal::NotKeeper => only,
            _ => format!("{why:?}"),
        })?;
        self.refresh();
        Ok(())
    }

    /// Where `group` meets ([`meeting`]), by this computer's build and the
    /// emergency behind it.
    pub(crate) fn meeting(&self, group: &str) -> Meeting {
        meeting(&self.rail, group, &self.build, &self.emergency)
    }
}

/// Where `group` meets (GROUP_RELAYS.md §7): its keeper's relays, else an old group's filed one, plus the build's and
/// emergency; unreadable, the build's.
pub(crate) fn meeting(
    rail: &crate::RingRail,
    group: &str,
    build: &[Url],
    emergency: &[Url],
) -> Meeting {
    let own = match rail.register(group).map(|r| r.meets) {
        Ok(Some(own)) => own,
        Ok(None) => filed(rail, group).into_iter().collect(),
        Err(e) => {
            tracing::warn!(target: "group", group, error = %e, "group: its register is unreadable, so it is met at the build's relays alone");
            BTreeSet::new()
        }
    };
    Meeting::of(own, build, emergency)
}

/// The relay an old group's file here keeps, not yet named in its record; none when it keeps none, or, said at warn,
/// when unreadable.
pub(crate) fn filed(rail: &crate::RingRail, group: &str) -> Option<Url> {
    let dir = rail.group_dir(group).map_err(|e| e.to_string());
    // Read dotless, `None` when it keeps none.
    let read = dir.and_then(|d| {
        read_kept(&d.join(RELAY_FILE), crate::relay::parse).map_err(|e| e.to_string())
    });
    let read = read.inspect_err(|e| tracing::warn!(target: "group", group, error = %e, "group: the relay its file keeps cannot be read, so it is met at the build's relays"));
    tracing::debug!(target: "group", group, ?read, "group: its keeper names no relays, so the relay its file keeps, an old group's");
    read.ok().flatten().map(Into::into)
}

/// `seed`'s group folder name, derived alike by every member so folders are one; `/`, `\`, `:` read as `-`, leading
/// dots dropped, else the id's start.
pub(crate) fn folder_name(seed: &Seed) -> String {
    let name = seed.name().as_str().replace(['/', '\\', ':'], "-");
    match name.trim_start_matches('.') {
        "" => seed.id()[..8].to_string(),
        name => name.to_string(),
    }
}

/// The suffix a group's folder takes when its place is taken: `-` and the id's start, which synced.rs `folder_of`
/// strips so names line up.
pub(crate) fn apart(id: &str) -> String {
    format!("-{}", id.get(..8).unwrap_or(id))
}

impl crate::folder::Folders {
    /// The group's folder at its [`folder_name`] in this node's `places`, as everyone's; or why not, said beside the
    /// join or `new`, which stands either way.
    pub fn place(&self, seed: &Seed) -> (PathBuf, Result<(), String>) {
        let Some(dir) = self.places.as_ref().map(|at| at.join(folder_name(seed))) else {
            tracing::debug!(target: "group", group = %seed.id(), "group: no $HOME, so no folder placed");
            let why = "this computer names no home folder ($HOME)".to_string();
            return (PathBuf::from("~/svrngs"), Err(why));
        };
        // A place another group's folder already holds, same name or case-only different, stays its: this one goes
        // beside it with its id's start (#138).
        let ours = crate::folder::dirs_of(&self.data_dir, &seed.id());
        let taken = dir.exists() && !ours.is_ok_and(|d| d.contains(&dir));
        let apart = PathBuf::from(format!("{}{}", dir.display(), apart(&seed.id())));
        let dir = if taken { apart } else { dir };
        let placed = std::fs::create_dir_all(&dir).map_err(|e| e.to_string());
        let kept = |()| (self.both_ways(dir.clone(), seed.id())).map_err(|e| e.to_string());
        let placed = placed.and_then(kept).map(drop);
        tracing::debug!(target: "group", group = %seed.id(), dir = %dir.display(), taken, ?placed, "group: the group's folder placed, beside another's if its place was taken, or why not");
        (dir, placed)
    }
}

impl crate::node::Asking {
    /// A group made for the home page as `svrngs new` makes one: founded by this computer's key as `person`, keeping
    /// its `origin` and current relay.
    pub(crate) fn found(&self, name: &str, person: &str) -> Result<Made, String> {
        let parse = |n: &str| Name::parse(n).map_err(|e| e.to_string());
        let (name, person, root) = (parse(name)?, parse(person)?, self.host.rail.root());
        let beside = namesakes(root, &name, &self.host.actor);
        // The founder is the key this computer signs and dials with.
        let seed = draw(name, person, self.host.rail.signer().verifying_key());
        let page = kept_page(root)?;
        let relay = self.host.made_at();
        self.host.keep_group(&seed, page.as_ref(), &relay)?;
        tracing::debug!(target: "group", group = %seed.id(), ?page, ?relay, "group: made for the home page");
        Ok((self.door.folders.place(&seed), seed, beside))
    }

    /// A group made for the command's `new`: founded by this key as asked, met at the asked relays or this computer's,
    /// its first link minted before others.
    pub(crate) async fn made(&self, asked: NewAsk) -> Result<NewMade, String> {
        let parse = |n: &str| Name::parse(n).map_err(|e| e.to_string());
        let (name, person) = (parse(&asked.name)?, parse(&asked.person)?);
        let page = (asked.origin.as_deref())
            .map(|o| Origin::parse(o).ok_or("not an http(s) address without a '#'"))
            .transpose()?;
        let host = &self.host;
        let beside = namesakes(host.rail.root(), &name, &host.actor);
        let seed = draw(name, person, host.rail.signer().verifying_key());
        let mut own: Vec<Url> = asked.relays.into_iter().map(Into::into).collect();
        host.meet_at(&own).await;
        let online = host.online().await;
        if own.is_empty() {
            own = host.made_at();
        }
        tracing::debug!(target: "group", group = %seed.id(), online, ?own, page = ?page.as_ref().map(Origin::as_str), "group: made for the command's `new` by the svrngs running here, met at the relays asked, else where this computer is met");
        let linked = (host.keep_linked(&seed, page.as_ref(), &own)?).map_err(|e| e.to_string())?;
        let (dir, placed) = self.door.folders.place(&seed);
        let https = (linked.page.as_ref()).map(|p| svrngs_core::link::https_link(p, &linked.token));
        Ok(NewMade {
            seed: seed.to_text(),
            client: svrngs_core::link::client_link(&linked.token),
            https,
            beside,
            dir: dir.display().to_string(),
            placed: placed.err(),
            online,
        })
    }
}

/// Where the command asks `new` of the svrngs running here, as it asks a join: [`crate::node::Asking::made`], behind
/// the record's checks.
pub const NEW_ROUTE: &str = "/v1/new";

/// What `svrngs new` asks of the svrngs running here: the group's name, its maker, the checked page its https links
/// print on, and its relays.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAsk {
    pub name: String,
    pub person: String,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub relays: Vec<RelayUrl>,
}

/// A group made for `new`, for the command to say: its seed, first link, namesakes, folder placement or why not, and
/// whether a relay was reached.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NewMade {
    pub seed: String,
    pub client: String,
    pub https: Option<String>,
    pub beside: Vec<Namesake>,
    pub dir: String,
    pub placed: Option<String>,
    pub online: bool,
}

/// A group made, after where its folder is and whether it was placed, and
/// the groups called so already.
type Made = ((PathBuf, Result<(), String>), Seed, Vec<Namesake>);

/// A group here, as two of one name are told apart (#138): its name, its maker (`None` if this key), and since when
/// held (`None` if unreadable).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Namesake {
    pub name: String,
    pub maker: Option<String>,
    pub since: Option<i64>,
}

impl Namesake {
    /// `seed`'s group as this computer, `me`, holds it under `root`.
    pub fn of(root: &Path, seed: &Seed, me: &str) -> Self {
        let file = crate::group_dir_in(root, &seed.id()).map(|d| d.join(SEED_FILE));
        let at = file
            .ok()
            .and_then(|f| std::fs::metadata(f).ok()?.modified().ok());
        let at = at.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        let since = at.and_then(|d| i64::try_from(d.as_secs()).ok());
        tracing::debug!(target: "group", group = %seed.id(), ?since, "group: since when this computer holds it, by its seed's time");
        let name = seed.name().as_str().into();
        let maker = (seed.founder_actor() != me).then(|| seed.founder().as_str().into());
        Self { name, maker, since }
    }
}

/// The one rule for a group's name (#138): a name already used here makes another group all the same, never refused;
/// each namesake is answered.
pub fn namesakes(root: &Path, name: &Name, me: &str) -> Vec<Namesake> {
    let mut held = groups(root);
    held.retain(|s| called(s, name.as_str()));
    tracing::debug!(target: "group", %name, held = held.len(), "group: a name's one rule — allowed, with the groups called so already");
    held.iter().map(|s| Namesake::of(root, s, me)).collect()
}

/// Whether `seed`'s group is called `name`, case aside: as [`named`] finds
/// a group by its name, and [`namesakes`] those a new one shares it with.
fn called(seed: &Seed, name: &str) -> bool {
    seed.name().as_str().to_lowercase() == name.trim().to_lowercase()
}

/// Every group this computer holds a seed for under `root`; one whose seed does not hash to its directory name is left
/// out, at warn.
pub fn groups(root: &Path) -> Vec<Seed> {
    let namespaces = namespaces_in(root).inspect_err(|e| {
        tracing::warn!(target: "group", error = %e, "group: cannot list the groups held");
    });
    let mut out = Vec::new();
    for ns in namespaces.unwrap_or_default() {
        // `namespaces_in` lists only names a journal opens, and opening
        // creates nothing: this is the rail's spelling of the directory.
        let Ok(dir) = crate::group_dir_in(root, &ns).inspect_err(|e| {
            tracing::warn!(target: "group", namespace = %ns, error = %e, "group: a directory the rail will not open, left out");
        }) else {
            continue;
        };
        match read_seed(&dir) {
            Ok(Some(seed)) if seed.id() == ns => out.push(seed),
            Ok(Some(seed)) => {
                tracing::warn!(target: "group", namespace = %ns, id = %seed.id(), "group: a seed that does not hash to its directory, left out")
            }
            Ok(None) => {
                tracing::debug!(target: "group", namespace = %ns, "group: a directory with no seed, left out")
            }
            Err(e) => {
                tracing::warn!(target: "group", namespace = %ns, error = %e, "group: an unreadable seed, left out")
            }
        }
    }
    out
}

/// The group `id` as a person reads it: its name where it is among `held`, else its id.
pub fn titled(held: &[Seed], id: &str) -> String {
    let seed = held.iter().find(|s| s.id() == id);
    seed.map_or(id.to_string(), |s| s.name().to_string())
}

/// The names of groups `ids` held under `root`, as a person reads them: "House and Lab"; empty where none is held.
pub fn names<'a>(root: &Path, ids: impl IntoIterator<Item = &'a String>) -> String {
    let held = groups(root);
    let named = ids.into_iter().filter_map(|id| {
        held.iter()
            .find(|s| s.id() == *id)
            .map(|s| s.name().to_string())
    });
    named.collect::<Vec<_>>().join(" and ")
}

/// Which groups `reference` names: a name, case-insensitive, or an id hex prefix of 8+, upstream's rule
/// (commonwealth-discovery membership.rs:62-68).
pub fn named<'a>(groups: &'a [Seed], reference: &str) -> Vec<&'a Seed> {
    let needle = reference.trim().to_lowercase();
    (groups.iter())
        .filter(|s| {
            !needle.is_empty()
                && (called(s, &needle) || (needle.len() >= 8 && s.id().starts_with(&needle)))
        })
        .collect()
}
