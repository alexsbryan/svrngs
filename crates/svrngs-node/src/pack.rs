// SPDX-License-Identifier: AGPL-3.0-or-later
//! The starter pack (docs/EXAMPLE_DISTRIBUTION.md): the release's examples in its signed `get/pack.json`, or a debug
//! build's checkout.

use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use svrngs_core::link::Origin;
use svrngs_core::SyncPath;
use tokio::sync::watch;

use crate::folder::carried::{look, AppFiles};
use crate::lend::AppName;
use crate::update::{self, Get, UpdateError};

/// The pack's file in a release's `get/`, beside its tarballs, named in its signed `SHA256SUMS`.
pub const FILE: &str = "pack.json";
/// Beside an installed app's own files: its name, version, license, the hash of its files and where it came from.
pub const SOURCE: &str = "source.json";
/// Where a source tree's `apps/` lists its pack: an app a line, its name, folder, license and files, apart by tabs.
pub const LIST: &str = "pack.txt";
/// The most a pack may be: the four examples were 160 KB at 34ec57bf0.
const MOST: usize = 4 * 1024 * 1024;
/// How long svrngs waits to ask again for a pack it could not read, and to read one it holds again.
const AGAIN: Duration = Duration::from_secs(60);
const FRESH: Duration = Duration::from_secs(60 * 60);
/// svrngs's page, where a computer keeping none (install.sh's `origin`) reads the pack, as with svrngs's relay.
pub const PAGE: &str = "https://group.svrnme.sh";
/// Said under Add an app before a release's first read of its pack ends.
const ASKING: &str = "svrngs is still asking for its examples; they show here once it has them.";

/// A pack: the svrngs release that made it, and its apps, in the order its list gives them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub version: String,
    pub apps: Vec<App>,
}

/// An app of a pack: its name in a group, its license, and its files by their path in its folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub name: AppName,
    pub license: String,
    pub files: Vec<(SyncPath, String)>,
}

impl App {
    /// The text of its file at `path`, if it has one.
    pub fn file(&self, path: &str) -> Option<&str> {
        let found = self.files.iter().find(|(p, _)| p.as_str() == path);
        found.map(|(_, text)| text.as_str())
    }
}

/// The pack as last read, and where from as `source.json` says it; or why none, in words for Add an app: what stopped,
/// why, and what to do.
pub type Held = Result<(Pack, Value), String>;

/// The first pack held: a debug build's checkout, read now, so its first page lists it; a release's, asked for after.
pub fn first() -> Held {
    let first = cfg!(debug_assertions).then(checkout);
    first.unwrap_or_else(|| Err(ASKING.into()))
}

/// A release's pack read into `held` each minute while it can't be, each hour once it is, never losing one held.
pub async fn kept(dir: PathBuf, held: watch::Sender<Held>) {
    loop {
        let read = signed(&dir, update::fetch, update::signed::RELEASE_KEYS).await;
        let wait = if read.is_ok() { FRESH } else { AGAIN };
        let take = read.is_ok() || held.borrow().is_err();
        tracing::debug!(target: "pack", take, wait = wait.as_secs(), why = read.as_ref().err(), "pack: read again, taken unless it failed over one held");
        take.then(|| held.send_replace(read));
        tokio::time::sleep(wait).await;
    }
}

/// The pack `dir`'s kept page, else [`PAGE`], offers in `get/`, its bytes named by sums signed by one of `keys` (update.rs `latest`).
pub async fn signed(dir: &Path, get: impl Get, keys: &[[u8; 32]]) -> Held {
    // A computer keeping no page, from a package or built from source, asks svrngs's, as it meets at svrngs's relay.
    let page = match update::page(dir) {
        Err(UpdateError::NoPage) => Origin::parse(PAGE).expect("svrngs's page is an address"),
        page => page.map_err(unread)?,
    };
    let latest = update::latest(dir, page, &get, keys, FILE).await;
    let latest = latest.map_err(unread)?;
    let bytes = latest.read(&get, MOST).await.map_err(unread)?;
    let pack =
        serde_json::from_slice(&bytes).map_err(|e| unread(UpdateError::Refused(e.to_string())));
    let from = json!({ "pack": latest.base, "key": hex::encode(latest.signed.key) });
    Ok((pack?, from))
}

/// Why the page's pack was not read, as Add an app says it.
fn unread(e: UpdateError) -> String {
    tracing::debug!(target: "pack", error = %e, "pack: the page's pack not read");
    let why = match e {
        UpdateError::Unsigned(_) | UpdateError::BadSignature(..) => "they aren't signed by the svrngs release key",
        UpdateError::Older(_) => "they are older than this svrngs, which never goes back",
        UpdateError::NotListed | UpdateError::Mismatch => "they aren't what its release's signed list names",
        UpdateError::Refused(e) => return format!("svrngs can't read the examples the page it came from offers ({e}). Whoever runs that page can put the release's own there."),
        e => return format!("svrngs can't reach the page it came from for its examples ({e}). It asks again every minute: check this computer's connection."),
    };
    format!("svrngs refused the examples the page it came from offers: {why}. Whoever runs that page can put the release's own there.")
}

/// A debug build's pack: its checkout's `apps/`, as `svrngs pack` makes a release's.
fn checkout() -> Held {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps");
    let unread = |e| format!("svrngs can't read its examples from this build's checkout: {e}");
    let made = made(&apps, env!("CARGO_PKG_VERSION")).map_err(unread)?;
    Ok((made, json!({ "checkout": apps })))
}

/// The text of the file `f` in `at`, or why not, naming it.
fn read(at: &Path, f: &str) -> Result<String, String> {
    let at = at.join(f);
    std::fs::read_to_string(&at).map_err(|e| format!("{}: {e}", at.display()))
}

/// The file `f` in `at`, by its path in an app's folder, and its text.
fn file(at: &Path, f: &str) -> Result<(SyncPath, String), String> {
    let path = SyncPath::parse(f).map_err(|e| e.to_string())?;
    Ok((path, read(at, f)?))
}

/// The pack `apps`, a source tree's folder, lists in [`LIST`]: each app's page, script, the files it names, and the kit.
pub fn made(apps: &Path, version: &str) -> Result<Pack, String> {
    let (mut listed, list) = (Vec::new(), read(apps, LIST)?);
    let app = |l: &&str| !l.starts_with('#') && !l.trim().is_empty();
    for line in list.lines().filter(app) {
        let fields: Result<[&str; 4], _> = line.split('\t').collect::<Vec<_>>().try_into();
        let unlisted =
            || format!("{LIST}: not a name, folder, license and files apart by tabs: {line}");
        let [name, folder, license, beside] = fields.map_err(|_| unlisted())?;
        let (mut files, beside) = (Vec::new(), beside.split(' '));
        for f in ["index.html", "index.js"].into_iter().chain(beside) {
            files.push(file(&apps.join(folder), f)?);
        }
        files.push(file(&apps.join("kit"), "kit.js")?);
        let name = AppName::parse(name).map_err(|e| e.to_string())?;
        listed.push(App {
            name,
            license: license.into(),
            files,
        });
    }
    tracing::debug!(target: "pack", apps = %apps.display(), listed = listed.len(), "pack: made from a source tree's list");
    let (version, apps) = (version.to_string(), listed);
    Ok(Pack { version, apps })
}

/// Whether the pack list beside the folder `dir`, as in a source tree's `apps/`, names it.
pub(crate) fn lists(dir: &Path) -> bool {
    let list = read(&dir.join(".."), LIST).unwrap_or_default();
    let at = dir.canonicalize().unwrap_or_default();
    (list.lines()).any(|l| l.split('\t').nth(1).is_some_and(|f| at.ends_with(f)))
}

/// What installing `name` from `held` writes: its files and svrngs's look.css, then [`SOURCE`].
pub fn installed((pack, from): &(Pack, Value), name: &str) -> Option<AppFiles> {
    let app = pack.apps.iter().find(|app| app.name.as_str() == name)?;
    let own = |(path, text): &(SyncPath, String)| (path.to_string(), text.clone().into());
    let source =
        json!({ "name": name, "version": pack.version, "license": app.license, "from": from });
    let mut files: AppFiles = app.files.iter().map(own).collect();
    files.push(look());
    Some(sourced(files, source))
}

/// What copying the app `name` writes: its `files`, then [`SOURCE`] as the original's said it, and in `copied` the
/// group it came from and who brought it.
pub fn copied(files: AppFiles, name: &str, by: Value) -> AppFiles {
    let had = files.iter().find(|(path, _)| path == SOURCE);
    let had = had.and_then(|(_, text)| serde_json::from_slice(text).ok());
    tracing::debug!(target: "pack", name, sourced = had.is_some(), "pack: a copy's source.json, the original's kept, or one made where it has none that reads");
    let mut source: Map<String, Value> = had.unwrap_or_default();
    source.entry("name").or_insert(name.into());
    source.insert("copied".into(), by);
    sourced(files, source.into())
}

/// `files`, then [`SOURCE`] last: `source`, and the hash of every other file's `SHA256SUMS` line, by path.
fn sourced(mut files: AppFiles, mut source: Value) -> AppFiles {
    files.retain(|(path, _)| path != SOURCE);
    files.sort();
    let sum = |(path, bytes): &(String, Bytes)| format!("{}  {path}\n", update::hash(bytes));
    let sums: String = files.iter().map(sum).collect();
    source["hash"] = update::hash(sums.as_bytes()).into();
    files.push((SOURCE.into(), format!("{source:#}\n").into()));
    files
}

#[cfg(test)]
mod tests;
