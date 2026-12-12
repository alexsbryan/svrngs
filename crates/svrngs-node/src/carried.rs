// SPDX-License-Identifier: AGPL-3.0-or-later
// `content_type`: ported from commonwealth-ai shared/crates/host-kit/src/shell/files.rs@c663d4004
// `FLOOR`'s policy: ported from commonwealth-ai shared/crates/sovereign-contracts/src/egress.rs@c663d4004 (`csp`)
//! An app the group carries (COMMUNITY_APPS §6-§7, V1_UI_BUILD §3.4): `apps/<kind>/` in a synced folder, lent by each
//! holder, served at pinned hashes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use iroh_blobs::Hash;
use serde_json::{json, Value};
use svrngs_core::{Admission, Append, AppendRefusal, Command, Files, Op, Placed};
use svrngs_core::{Device, RailAct, SignedOp, SyncPath};
use svrngs_db::{Db, Refused, Set, SqlWord, Took};
use tokio::sync::watch;

use super::{blob::People, dirs_of, Asker, Folders};
use crate::door::Kind::{self, Away, Closed, Fault, Path as Malformed, Unlent};
use crate::door::{refusal, refuse, refuse_with};
use crate::group::Seed;
use crate::iroh::Dialer;
use crate::lend::{AppName, Lend, Program, Source};
use crate::node::{Asking, Lending};
use crate::register::Standing;
use crate::surface::AppRoute;

/// Where a carried app's page asks and writes its own acts, and its own database in its group, at its own origin.
pub use svrngs_contract::route::{ACTS, SQL};

/// The most a carried app's write reads: an act's most, and its envelope.
const WRITE_MOST: usize = svrngs_core::MAX_PAYLOAD_BYTES + 1024;

/// The containment floor (COMMUNITY_APPS §6.2), on every answer a carried
/// app is given here.
const FLOOR: [(&str, &str); 3] = [
    ("content-security-policy", POLICY),
    (
        "permissions-policy",
        "camera=(), microphone=(), geolocation=()",
    ),
    ("x-dns-prefetch-control", "off"),
];
const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; \
    frame-src 'self'; worker-src 'self'";

/// `POST /v1/programs`: the agreed `programs/<word>.txt` and its writers, empty for none; or 409 with a JSON string, so
/// an older plain answer isn't one.
pub(super) async fn terms(State(f): State<Folders>, Json(at): Json<Asked>) -> Response {
    match f.agreed(&at.0, &at.1).await {
        Ok(said) => Json(said).into_response(),
        Err(why) => (StatusCode::CONFLICT, Json(why)).into_response(),
    }
}

/// What `/v1/programs` is asked: the ids of the groups a lend goes to, and
/// the word it goes under.
type Asked = (Vec<String>, Program);

/// The text of a group's programs file and who wrote it ([`Folders::terms`],
/// [`Folders::agreed`]), or why it can't be used, in words to act on.
pub(crate) type Said = Result<(String, String), String>;

/// Why the door answers a carried app's request itself: its kind, status
/// and words, said and traced once ([`Folders::open`]).
type Withheld = (Kind, &'static str);
const UNREAD: Withheld = (Fault, "its group cannot be read on this computer");
const NOT_HERE: Withheld = (Unlent, "nothing is here by that name");
const NOT_YET: Withheld = (Away, "this computer does not hold it yet");
const UNSTORED: Withheld = (Fault, "this computer cannot read it from its store");
const NOT_AN_ACT: Withheld = (Malformed, "an act is JSON, {op} or {corrects, op}");
const TOO_LARGE: Withheld = (Malformed, "the act is too large, or came cut short");
const NOT_ITS_OWN: Withheld = (Closed, "an app corrects only its own acts");
const NOT_ITS_GROUP: Withheld = (Closed, "this is its own group's alone");
const NOT_IN: Withheld = (Closed, "you can bring things only to a group you’re in");
/// svrngs's own route's, the shelf's, so said in its own status, 409 (svrn-docs INTERFACE §15.7).
const NO_FOLDER: &str = "this computer keeps no folder of that group";
const NO_SCHEMA: Withheld = (Unlent, "this app keeps no database: it has no schema.sql");
const UNWRITTEN: Withheld = (Fault, "your group’s folder can’t be written here");

/// svrngs's own answer for `refused`.
fn said((kind, why): Withheld) -> Response {
    refuse(kind, why)
}

/// `refused`, for `group`, its cause traced, which the asker is not told
/// (#163, #164).
fn traced(group: &str, refused: Withheld, why: &dyn std::fmt::Display) -> Withheld {
    tracing::warn!(target: "folder", group, %why, said = refused.1, "carried: refused, and the cause");
    refused
}

/// What the door asks of a carried app: the asking key, the path, its route parsed once, and the kernel's verdict on a
/// write as the app's class.
pub(crate) type Opened<'a> = (&'a str, &'a str, AppRoute, Wrote);

/// Whether the app may write what the group keeps (`app::writes`).
pub(crate) type Wrote = Result<(), eudoxia_community::app::Unwritten>;

/// A carried app's answer, or why the door gives its own.
type Given = Result<Response, Withheld>;

/// Who asks: the people standing in the group, and the key asking among
/// them.
type Who<'a> = (&'a People, &'a str);

/// A file of a carried app, none where its files have none, or why not.
type Held = Result<Option<axum::body::Bytes>, Withheld>;

/// Where a carried app declares the lend kinds it reads, beside its `index.html`: kinds apart by spaces or lines
/// (DESIGN §3).
pub const READS: &str = "reads.txt";
/// Where a carried app declares the lend kinds it sends to (CONTRACTS.md §2), apart from [`READS`], which older svrngs
/// read whole; each word is read too.
pub const SENDS: &str = "sends.txt";
const NOT_PROGRAMS: Withheld = (
    Fault,
    "a word in its reads.txt or sends.txt isn’t a program’s name",
);

/// The shelf (V1_UI_BUILD §3.4): svrngs's own reference apps, shipped with it, nothing a stranger's (COMMUNITY_APPS
/// §6.2); as src/shelf.txt lists them.
const SHELF: &[(&str, &[File])] = include!(concat!(env!("OUT_DIR"), "/shelf.rs"));

/// A file an app brings: its name in the app's folder, and its text.
type File = (&'static str, &'static str);

/// Whether the shelf brings `file` beside the app at `page` (its files, look.css, kit.js): `svrngs check` counts it
/// there; never for an unshelved page.
pub(crate) fn brings(page: &str, file: &str) -> bool {
    let shelved = SHELF
        .iter()
        .find(|(_, files)| files.contains(&("index.html", page)));
    shelved.is_some_and(|(_, files)| files.iter().any(|(f, _)| *f == file))
}

/// The shelf as pages list it: each app's name and its page's own one line ([`shelved`]), so shelf and app cell say the
/// same.
pub(crate) fn shelf() -> Value {
    let said = |(name, _): &(&str, &[File])| json!({ "name": name, "words": shelved(name) });
    SHELF.iter().map(said).collect()
}

/// The line the shelf's app `name` says of itself in its page ([`own`]);
/// none where the shelf holds no app by that name.
fn shelved(name: &str) -> Option<String> {
    own(shipped(name, "index.html")?).1
}

/// The file `file` the shelf's app `name` brings, as this build ships it.
pub(crate) fn shipped(name: &str, file: &str) -> Option<&'static str> {
    let (_, files) = SHELF.iter().find(|(n, _)| *n == name)?;
    (files.iter())
        .find(|(f, _)| *f == file)
        .map(|(_, text)| *text)
}

/// `text` as plain text of at most `most` chars, entities decoded, spaces collapsed; none if empty, too long, or with
/// `<`, a control or bidi override.
fn plain(text: Option<&str>, most: usize) -> Option<String> {
    let entities = [("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")];
    let text = (entities.iter()).fold(text?.to_string(), |t, (e, c)| t.replace(e, c));
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let odd = |c: char| {
        c == '<' || c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let fits = (1..=most).contains(&text.chars().count()) && !text.chars().any(odd);
    tracing::debug!(target: "folder", text, fits, most, "carried: an app's own words, shown as plain text where they fit, else not at all");
    fits.then_some(text)
}

/// The value of the attribute `name` in `tag`, a tag as written, quoted or
/// not; none where it names none.
pub(crate) fn attr<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let low = tag.to_ascii_lowercase();
    let named = |(i, _): &(usize, &str)| {
        low[..*i].ends_with(char::is_whitespace)
            && low[i + name.len()..].trim_start().starts_with('=')
    };
    let (at, _) = low.match_indices(name).find(named)?;
    let value = tag[at + name.len()..].trim_start()[1..].trim_start();
    match value.chars().next()? {
        q @ ('"' | '\'') => Some(value[1..].split_once(q)?.0),
        _ => value.split([' ', '>', '\n']).next(),
    }
}

/// What an app's page says of itself: its `<title>` (at most 32 chars) and `<meta name="description">` (at most 90),
/// each as [`plain`] reads it.
pub(crate) fn own(page: &str) -> (Option<String>, Option<String>) {
    let low = page.to_ascii_lowercase();
    let open = low
        .find("<title")
        .and_then(|s| low[s..].find('>').map(|e| s + e + 1));
    let title = open.and_then(|o| Some(&page[o..o + low[o..].find("</title")?]));
    let mut tags = low
        .match_indices("<meta")
        .map(|(s, _)| &page[s..low[s..].find('>').map_or(low.len(), |e| s + e)]);
    let about = |t: &&str| attr(t, "name").is_some_and(|n| n.eq_ignore_ascii_case("description"));
    let line = tags.find(about).and_then(|t| attr(t, "content"));
    (plain(title, 32), plain(line, 90))
}

/// What a page asks brought to a group's table: the group's id, and the
/// shelf's apps by name.
type Ticks = Json<(String, Vec<String>)>;

/// `POST /shelf`: the shelf's named apps brought into the group's folder here ([`brought`]), from the home page or a
/// group phone dialling it (`by`).
pub(crate) async fn bring(at: State<Asking>, by: Option<Extension<Dialer>>, a: Ticks) -> Response {
    let (State(at), Json((group, apps))) = (at, a);
    let asker = by.map_or(at.host.actor.to_string(), |Extension(d)| d.actor());
    let brought = brought(&at, &group, &asker, &apps);
    tracing::debug!(target: "folder", group, asker, ?apps, status = ?brought.as_ref().map(|b| b.status()), "shelf: the apps asked brought to the group, or why none");
    brought.unwrap_or_else(said)
}

/// Brings each of `apps` into `group`'s folder for `asker`, who stands in it, never over an existing folder; each said,
/// and whether it was there already.
fn brought(at: &Asking, group: &str, asker: &str, apps: &[String]) -> Given {
    let stands = at.host.rail.standing(group).is_ok_and(|s| s.names(asker));
    stands.then_some(()).ok_or(NOT_IN)?;
    let seed = crate::surface::seed_of(at, group);
    let dir = own_folder(&at.door.folders.data_dir, group, seed.as_ref());
    let Ok(Some(dir)) = dir.inspect_err(
        |e| tracing::warn!(target: "folder", group, %e, "shelf: no folder of its own"),
    ) else {
        return Ok(crate::ring_routes::err(StatusCode::CONFLICT, NO_FOLDER));
    };
    let root = super::confined::Root::open(&dir).map_err(|e| traced(group, UNWRITTEN, &e))?;
    let mut said = Vec::new();
    for (name, files) in SHELF.iter().filter(|(n, _)| apps.iter().any(|a| a == n)) {
        let at = Path::new("apps").join(name);
        let there = root.metadata(&at.join("index.html")).is_ok();
        let put = |(f, text): &(&str, &str)| root.write(&at.join(f), text.as_bytes());
        let wrote: Result<(), _> = files.iter().filter(|_| !there).try_for_each(put);
        wrote.map_err(|e| traced(group, UNWRITTEN, &e))?;
        said.push(json!({ "app": name, "already": there }));
    }
    Ok(Json(said).into_response())
}

/// `group`'s own folder under `data_dir`, the one its name places, never another it shares; none where it keeps none of
/// its own.
pub(super) fn own_folder(
    data_dir: &Path,
    group: &str,
    seed: Option<&Seed>,
) -> Result<Option<PathBuf>, String> {
    let dirs = dirs_of(data_dir, group)?;
    let own = seed.map(crate::group::folder_name);
    let dir = (dirs.iter()).find(|d| own.as_ref() == Some(&super::synced::folder_of(d, group)));
    tracing::debug!(target: "folder", group, ?own, ?dir, kept = dirs.len(), "shelf: brought into the group's own folder, never another it shares; refused when this computer keeps none of its own");
    Ok(dir.cloned())
}

/// Puts the card of `kind` on Give's shelf in `seed`'s group folder, as `svrngs card` does: its title, or why not in
/// its author's words.
#[cfg(not(unix))]
pub fn shelve(_: &Path, _: &Seed, _: &str, _: &str) -> Result<String, String> {
    Err("Give isn't on this system".into())
}
#[cfg(unix)]
pub fn shelve(data_dir: &Path, seed: &Seed, kind: &str, text: &str) -> Result<String, String> {
    let (group, name) = (seed.id(), seed.name());
    let dir = own_folder(data_dir, &group, Some(seed))?;
    let unbrought = format!("Give isn't in {name} on this computer: bring it from the shelf on your home page, then put the card on it");
    let root = super::confined::Root::open(&dir.ok_or(unbrought.clone())?);
    let root = root.map_err(|e| format!("your folder of {name} can't be opened here: {e}"))?;
    let given = root.metadata(Path::new("apps/give/index.html")).is_ok();
    tracing::debug!(target: "folder", %group, kind, given, "shelf: an author's card goes only where Give is in the group's own folder here");
    given.then_some(()).ok_or(unbrought)?;
    let at = Path::new(crate::custody::cards::SHELF);
    let had = match root.read(at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => b"[]".to_vec(),
        read => read.map_err(|e| format!("Give's shelf in {name} can't be read here: {e}"))?,
    };
    let (title, shelf) = crate::custody::cards::shelved(&had, kind, text)?;
    let wrote = root.write(at, &shelf);
    tracing::debug!(target: "folder", %group, kind, error = ?wrote.as_ref().err(), "shelf: an author's card put on Give's shelf in the group's own folder, or why not");
    wrote.map_err(|e| format!("Give's shelf in {name} can't be written here: {e}"))?;
    Ok(title)
}

/// What a page says yes to: the group's id, and the app by its kind.
type Yes = Json<(String, String)>;

/// svrngs's answer, or its refusal.
pub(crate) type Handled = Result<Response, Response>;

/// `POST /runs`: the asker's yes to a carried app's current version (canon-pin (c)), written as this person; a phone
/// gets the act to sign and carry back.
pub(crate) async fn yes(at: State<Asking>, by: Option<Extension<Dialer>>, a: Yes) -> Handled {
    let (State(at), Json((group, app))) = (at, a);
    let asker = (by.as_ref()).map_or(at.host.actor.to_string(), |Extension(d)| d.actor());
    let act = says(&at, (&group, &app), &asker);
    tracing::debug!(target: "folder", group, asker, app, phone = by.is_some(), refused = act.as_ref().err().map(|r| r.1), "carried: a yes to an app's files now, to write here or for a phone to sign, or why not");
    let act = act.map_err(said)?;
    if by.is_some() {
        return Ok(Json(json!({ "sign": act })).into_response());
    }
    Ok(crate::rail::append_act(&at.host.rail, &group, act, None).await)
}

/// The act that says `asker`'s yes to the files of `app` in `group` now.
fn says(at: &Asking, (group, app): (&str, &str), asker: &str) -> Result<Value, Withheld> {
    let unread = |e: &dyn std::fmt::Display| traced(group, UNREAD, e);
    let standing = at.host.rail.standing(group).map_err(|e| unread(&e))?;
    standing.member(asker).ok_or(NOT_IN)?;
    let read = at.door.folders.layout(group).map_err(|e| unread(&e))?;
    let act = svrngs_core::Runs::yes(app, now(&read.placed, app)).ok_or(NOT_HERE)?;
    Ok(json!(act))
}

/// The files of the app `kind` that `placed` places now, under its path.
fn now(placed: &[Placed], kind: &str) -> Files {
    let under = |p: &&Placed| !p.beside && p.path.as_str().starts_with(&format!("apps/{kind}/"));
    let file = |p: &Placed| (p.path.clone(), p.hash);
    placed.iter().filter(under).map(file).collect()
}

/// The app's files that run as `asker`: their last yes, else as brought; or its files now if only their devices changed
/// them (EXTENSION_POINT §7, G5).
fn runs_as(read: &super::Layout, (people, key): Who, app: &str) -> Option<Files> {
    let first = people.get(key)?.person_key.as_str();
    let (said, now) = (read.runs.of(app, first)?, now(&read.placed, app));
    let mine = |k: &String| people.get(k).is_some_and(|m| m.person_key == first);
    let new = |p: &&Placed| now.get(&p.path) == Some(&p.hash) && said.get(&p.path) != Some(&p.hash);
    let gone = said.keys().any(|path| !now.contains_key(path));
    let own = !gone && read.placed.iter().filter(new).all(|p| mine(&p.entry.key));
    tracing::debug!(target: "folder", app, first, own, "carried: the app's files now run as the person when every change since their yes is their own, else their yes");
    Some(if own { now } else { said.clone() })
}

/// Whether the file at `path` now is neither one the person of `asker`
/// said yes to nor one a device of theirs placed, as [`Folders::yes_at`]
/// reads it.
#[cfg(unix)]
fn unsaid(read: &super::Layout, (people, key): Who, path: &str) -> bool {
    let first = |k: &str| Some(people.get(k)?.person_key.as_str());
    let Some(now) = (read.placed.iter()).find(|p| p.path.as_str() == path && !p.beside) else {
        return false;
    };
    let app = path.strip_prefix("apps/").and_then(|p| p.split('/').next());
    let said = (first(key).zip(app))
        .and_then(|(me, app)| read.runs.said.get(&(app.into(), me.into())))
        .and_then(|files| files.get(&now.path));
    let own = first(&now.entry.key).is_some() && first(&now.entry.key) == first(key);
    tracing::debug!(target: "folder", path, said = said.is_some(), own, "carried: a file programs are kept by, said yes to as it is now by the asker, or placed by them");
    said != Some(&now.hash) && !own
}

/// The kind of the app whose page `placed` is, `apps/<kind>/index.html`;
/// none for any other file, or one beside it as a conflict.
fn app_of(placed: &Placed) -> Option<&str> {
    let kind = (placed.path.as_str().strip_prefix("apps/")?).strip_suffix("/index.html")?;
    (!placed.beside && !kind.contains('/')).then_some(kind)
}

impl Folders {
    /// Every app carried in a group this computer stands in and holds in step, once per group and kind, as a lend. An
    /// unreadable record carries none, warned.
    pub(crate) fn carried(&self) -> Vec<Lend> {
        let (me, groups) = (
            &self.host.actor,
            self.host.rail.standings().unwrap_or_default(),
        );
        let mut found = BTreeMap::new();
        let syncing = self.syncing.borrow().clone().unwrap_or_default();
        let holds = |group: &String| syncing.keys().any(|(g, _)| g == group);
        for (group, _) in (groups.iter()).filter(|(g, m)| m.contains_key(me) && holds(g)) {
            let read = self.layout(group).inspect_err(|why| tracing::warn!(target: "folder", namespace = group, %why, "carried: the group's record cannot be read, so it carries nothing here"));
            let apps = read.iter().flat_map(|r| r.placed.iter().filter_map(app_of));
            let lends = apps.filter_map(|kind| Lend::carried(kind, group));
            found.extend(lends.map(|l| (l.name.clone(), l)));
        }
        tracing::debug!(target: "folder", found = ?found.keys(), "carried: the apps the groups' folders carry here");
        found.into_values().collect()
    }

    /// The `programs/<word>.txt` `groups` agree on and who wrote it (CONTRACTS §2); empty for none. Refused naming the
    /// group if unreadable or rows differ.
    pub(crate) async fn agreed(&self, groups: &[String], word: &Program) -> Said {
        let held = crate::group::groups(&self.data_dir);
        let names: BTreeMap<_, _> = held
            .iter()
            .map(|s| (s.id(), s.name().to_string()))
            .collect();
        let named = |id: &String| names.get(id).unwrap_or(id).clone();
        let mut found = Vec::new();
        for group in groups {
            let read = self.terms(group, word).await;
            let (text, by) = read.map_err(|why| format!("In {}, {why}", named(group)))?;
            found.extend((!text.is_empty()).then(|| (named(group), text, by)));
        }
        let rows = |text| crate::share::rows_in(text).flatten();
        let differs = (found.iter()).find(|(_, t, _)| !rows(t).eq(rows(&found[0].1)));
        tracing::debug!(target: "folder", %word, groups = groups.len(), found = found.len(), differs = differs.is_some(), "carried: the terms a lend's groups agree on, or the two that differ");
        if let (Some((a, ..)), Some((b, ..))) = (found.first(), differs) {
            return Err(format!("{a} and {b} say different things in programs/{word}.txt, so svrngs can't tell which to keep: make them the same, or lend it to one of them at a time."));
        }
        let Some((name, text, by)) = found.into_iter().next() else {
            return Ok(Default::default());
        };
        let by = format!(", as {by} wrote in {name}'s programs/{word}.txt");
        Ok((text, by))
    }

    /// `programs/<word>.txt` in `group` and its writer, from the store or a member, never a directory, so half a sync
    /// isn't terms (CONTRACTS §2).
    async fn terms(&self, group: &str, word: &Program) -> Said {
        let path = format!("programs/{word}.txt");
        let read = self.layout(group).map_err(|e| e.to_string())?;
        let holders = self.holders(group).map_err(|e| e.to_string())?;
        let at = |p: &&Placed| p.entry.path.as_str() == path;
        let copies: Vec<&Placed> = read.placed.iter().filter(at).collect();
        let standing = copies.iter().all(|p| holders.contains(&p.entry.key));
        tracing::debug!(target: "folder", group, path, copies = copies.len(), standing, "carried: a group's programs file, as its record places it");
        let (hash, key) = match copies[..] {
            [] => return Ok(Default::default()),
            [_, _, ..] => return Err(format!("{path} has two copies in conflict. Keep the one you mean, delete the other, then try again.")),
            [_] if !standing => return Err(format!("{path} was last written by someone no longer in the group. Someone in it writes it again, or deletes it, then try again.")),
            [one] => (Hash::from(*one.hash.as_bytes()), &one.entry.key),
        };
        let named =
            (self.host.rail.standing(group)).map(|s| Some(s.member(key)?.person.to_string()));
        let fetched = self.hold(hash, &Vec::from_iter(holders)).await;
        let held = self.store.get_bytes(hash).await;
        tracing::debug!(target: "folder", group, path, %hash, ?fetched, why = ?held.as_ref().err(), "carried: a group's programs file from the store, or why not");
        let held = held.map_err(|_| format!("{path} isn't on this computer yet: it is still being fetched from the group. Wait a moment, then try again."))?;
        let text = String::from_utf8(held.to_vec()).map_err(|_| format!("{path} is not text."));
        let by = named.ok().flatten().unwrap_or_default();
        let fits = text.and_then(|t| crate::share::fits(word, &t).map(|()| (t, by)));
        fits.map_err(|why| format!("{path} can't be used: {why}. Change it, then try again."))
    }

    /// The kinds `lend` reads: a carried app's [`READS`] and [`SENDS`], so a version reading more does so only after
    /// its person's yes; a declared lend's own.
    pub(crate) async fn reads(&self, lend: &Lend) -> Result<Vec<Program>, Withheld> {
        if !matches!(lend.source, Source::Carried(..)) {
            return Ok(lend.terms.reads.clone());
        }
        let mut kinds = self.words(lend, READS).await?;
        kinds.extend(self.words(lend, SENDS).await?);
        Ok(kinds)
    }

    /// The kinds a carried lend names in `file`, as its files run as this person (CONTRACTS §7); none without one;
    /// refused if a word is not a kind (ARCH 6).
    pub(crate) async fn words(&self, lend: &Lend, file: &str) -> Result<Vec<Program>, Withheld> {
        let Source::Carried(app, group) = &lend.source else {
            return Ok(Vec::new());
        };
        let standing = (self.host.rail.standing(group)).map_err(|e| traced(group, UNREAD, &e))?;
        standing.member(&self.host.actor).ok_or(NOT_IN)?;
        let Standing::Members(people) = &standing else {
            return Err(NOT_IN);
        };
        let path = format!("apps/{app}/{file}");
        let text = self
            .runs_at(group, app, &path, (people, &self.host.actor))
            .await?;
        let words = String::from_utf8_lossy(text.as_deref().unwrap_or_default());
        let kinds = (words.split_whitespace())
            .map(Program::parse)
            .collect::<Result<_, _>>();
        tracing::debug!(target: "folder", lend = %lend.name, group, file, declared = text.is_some(), ?kinds, "carried: the kinds the app names in its file as it runs as this computer's person, none undeclared, or refused");
        kinds.map_err(|e| traced(group, NOT_PROGRAMS, &e))
    }

    /// Each carried app whose files now differ from what runs as `asker` (canon-pin (c)), with who changed it and when;
    /// `null` for an unreadable record.
    pub(crate) fn changed(&self, groups: &[(String, People)], asker: &str) -> Value {
        let mut out = Vec::new();
        for (group, people) in groups.iter().filter(|(_, p)| p.contains_key(asker)) {
            let Ok(read) = self.layout(group).map_err(|e| traced(group, UNREAD, &e)) else {
                return Value::Null;
            };
            // A file this computer keeps programs by waits for its
            // person's own yes, never runs as brought (custody/cards.rs).
            #[cfg(unix)]
            let waits = |k: &str| {
                k == crate::custody::APP
                    && crate::custody::run::lending(&self.data_dir)
                    && unsaid(&read, (people, asker), crate::custody::cards::SHELF)
            };
            #[cfg(not(unix))]
            let waits = |_: &str| false;
            let new = |k: &&str| {
                runs_as(&read, (people, asker), k) != Some(now(&read.placed, k)) || waits(k)
            };
            for kind in read.placed.iter().filter_map(app_of).filter(new) {
                let (key, by, at) = &read.runs.changed[kind];
                out.push(json!({ "group": group, "app": kind, "by": by, "by_key": key, "at": at }));
            }
        }
        tracing::debug!(target: "folder", asker, changed = out.len(), "carried: the apps whose files now are not those that run as the asker");
        Value::Array(out)
    }

    /// Each carried app's [`Card`] in `lent`, in its order, as the version that runs as `asker` says it (canon-pin);
    /// each app read once.
    pub(crate) async fn said<'a>(
        &self,
        lent: impl IntoIterator<Item = &'a Lending>,
        groups: &[(String, People)],
        asker: &str,
    ) -> Vec<Option<Card>> {
        let mut read: BTreeMap<(&str, &str), Option<Card>> = BTreeMap::new();
        let at = |l: &'a Lending| Some((l.offered.group.as_deref()?, l.offered.kind.as_str()));
        let lent: Vec<_> = lent.into_iter().map(at).collect();
        for &(group, kind) in lent.iter().flatten() {
            if read.contains_key(&(group, kind)) {
                continue;
            }
            let people = groups.iter().find(|(g, _)| g == group).map(|(_, p)| p);
            let (Some(people), Ok(app)) = (people, AppName::parse(kind)) else {
                read.insert((group, kind), None);
                continue;
            };
            let path = format!("apps/{kind}/index.html");
            let page = self.runs_at(group, &app, &path, (people, asker)).await;
            let text = page.as_ref().ok().and_then(Option::as_ref);
            let (title, about) = text
                .map(|p| own(&String::from_utf8_lossy(p)))
                .unwrap_or_default();
            // An app the shelf brought before its page said a line of
            // its own is said in the shelf's, as it was by its name.
            let about = about.or_else(|| shelved(kind));
            let by = (self.layout(group).ok()).and_then(|r| r.runs.brought_by.get(kind).cloned());
            let brought = by.map(|(by_key, _, at)| svrngs_contract::Brought { by_key, at });
            tracing::debug!(target: "folder", group, kind, asker, ?title, ?about, read = text.is_some(), ?brought, "carried: what an app says of itself in its page as it runs as the asker, and who brought it");
            let card = Card {
                title,
                about,
                brought,
            };
            read.insert((group, kind), Some(card));
        }
        lent.into_iter()
            .map(|at| read.get(&at?).cloned().flatten())
            .collect()
    }

    /// What `svrngs check` finds in app `kind` here, in words for its card, so a page the policy blanks is said before
    /// it opens (EXTENSION_POINT §6.3).
    pub(crate) fn checked(&self, group: &str, kind: &str) -> Option<String> {
        let dirs = dirs_of(&self.data_dir, group).unwrap_or_default();
        let mut apps = dirs.iter().map(|d| d.join("apps").join(kind));
        let app = apps.find(|d| d.join("index.html").is_file());
        let found = app
            .as_deref()
            .and_then(super::check::check)
            .unwrap_or_default();
        let words: BTreeSet<_> = found.iter().map(|(.., refused)| refused.words()).collect();
        tracing::debug!(target: "folder", group, kind, ?app, found = found.len(), "carried: what svrngs check finds in the app's folder here, for its card");
        (!words.is_empty()).then(|| words.into_iter().collect::<Vec<_>>().join(" "))
    }

    /// Answers `req` at a carried app's path for the door's key: refused unless the key stands in the group, else the
    /// route's or a file's, under [`FLOOR`].
    pub(crate) async fn open(&self, lend: &Lend, at: Opened<'_>, req: Request) -> Response {
        let (Source::Carried(app, group), (key, path, route, wrote)) = (&lend.source, at) else {
            return said(NOT_ITS_GROUP);
        };
        let answered = match self.host.rail.standing(group) {
            Ok(Standing::Members(people)) if people.contains_key(key) => match route {
                AppRoute::Acts => self.acts((app, group), (&people, key), req).await,
                AppRoute::Sql => self.sql((app, group), (&people, key, wrote), req).await,
                _ => self.file(group, app, path, (&people, key)).await,
            },
            Ok(_) => Err(NOT_ITS_GROUP),
            Err(e) => Err(traced(group, UNREAD, &e)),
        };
        let refused = answered.as_ref().err().map(|r| r.1);
        tracing::debug!(target: "folder", lend = %lend.name, group, key, path, ?refused, "carried: answered, or refused and why");
        let mut answer = answered.unwrap_or_else(said);
        let floor = FLOOR.map(|(n, v)| (HeaderName::from_static(n), HeaderValue::from_static(v)));
        answer.headers_mut().extend(floor);
        // So a phone, which hands a page its files as a computer gave them, tells it the contract too.
        crate::door::told(answer, true)
    }

    /// The file at `path` of a carried app (`index.html` for a directory) as it runs as `asker` ([`runs_as`]), from the
    /// store, else fetched from a member.
    async fn file(&self, group: &str, app: &AppName, path: &str, asker: Who<'_>) -> Given {
        let path = format!("apps/{app}{path}");
        let path = (path.strip_suffix('/')).map_or(path.clone(), |dir| format!("{dir}/index.html"));
        let held = self.runs_at(group, app, &path, asker).await?;
        let kind = content_type(Path::new(&path));
        Ok(([(header::CONTENT_TYPE, kind)], held.ok_or(NOT_HERE)?).into_response())
    }

    /// The bytes at `path` of a carried app as it runs as `asker` ([`runs_as`]); none when those files have nothing
    /// there.
    async fn runs_at(&self, group: &str, app: &AppName, path: &str, asker: Who<'_>) -> Held {
        let read = self.layout(group).map_err(|e| traced(group, UNREAD, &e))?;
        let files = runs_as(&read, asker, app.as_str());
        let at = (SyncPath::parse(path).ok()).and_then(|p| files?.get(&p).copied());
        let Some(at) = at else { return Ok(None) };
        self.bytes(group, path, at).await.map(Some)
    }

    /// The bytes at `path` as `key`'s person said yes to or their device placed; none else. Others' files run nothing
    /// before a yes (can-e71d529ac3eb).
    pub(crate) async fn yes_at(&self, group: &str, app: &str, path: &str, key: &str) -> Held {
        let read = self.layout(group).map_err(|e| traced(group, UNREAD, &e))?;
        let standings = self.host.rail.standings().unwrap_or_default();
        let people = standings.iter().find(|(g, _)| g == group).map(|(_, p)| p);
        let first = |k: &str| Some(people?.get(k)?.person_key.as_str());
        let me = first(key).ok_or(NOT_IN)?;
        let at = SyncPath::parse(path).map_err(|_| NOT_HERE)?;
        let said = (read.runs.said.get(&(app.into(), me.into()))).and_then(|f| f.get(&at));
        let mine = |p: &&Placed| p.path == at && !p.beside && first(&p.entry.key) == Some(me);
        let placed = read.placed.iter().find(mine).map(|p| &p.hash);
        tracing::debug!(target: "folder", group, app, path, said = said.is_some(), placed = placed.is_some(), "carried: the file as its person said yes to it or placed it, or none");
        // Their own placing is their yes to it as it is now.
        let Some(at) = placed.or(said) else {
            return Ok(None);
        };
        self.bytes(group, path, *at).await.map(Some)
    }

    /// The bytes `at` names, a file at `path` in `group`, from this
    /// computer's store, else fetched from a computer that stands in it.
    async fn bytes(
        &self,
        group: &str,
        path: &str,
        at: svrngs_core::ContentHash,
    ) -> Result<axum::body::Bytes, Withheld> {
        let hash = Hash::from(*at.as_bytes());
        let holders: Vec<_> = self.holders(group).into_iter().flatten().collect();
        let fetched = self.hold(hash, &holders).await;
        let held = self.store.get_bytes(hash).await;
        // Not held yet only when the store says it lacks the file; else it failed to read it.
        let lacks = held.is_err() && matches!(self.store.has(hash).await, Ok(false));
        tracing::debug!(target: "folder", path, %hash, lacks, ?fetched, why = ?held.as_ref().err(), "carried: the file as the app runs as the person, from the store, or why not");
        held.map_err(|_| if lacks { NOT_YET } else { UNSTORED })
    }

    /// The app `kind`'s route in `group`, for the key `key` of `people`:
    /// its own acts read, or one written as that key's person (the module
    /// docs).
    async fn acts(&self, app: (&AppName, &str), asker: (&People, &str), req: Request) -> Given {
        let ((app, group), (people, key)) = (app, asker);
        let (rail, person) = (&self.host.rail, &people[key].person);
        let admission = rail.admission(group).ok();
        let read = admission.as_ref().and_then(crate::rail::ops_json);
        let ops = read.as_ref().and_then(Value::as_array).ok_or(UNREAD)?;
        if req.method() == Method::GET {
            let all: BTreeSet<_> = people.values().map(|m| &m.person).collect();
            let ops = own_acts(ops, app.as_str());
            let spans = admission.as_ref().map(|a| a.membership().spans());
            tracing::debug!(target: "folder", group, %app, spans = ?spans.as_ref().map(Vec::len), "carried: each person's time in the group, or none when its record is unread");
            // The page the group's https links print on, as `link` prints
            // them, so Give names it in its install line (give-page-host).
            let page = (self.host.printed_page(group)).map(|p| p.map(|p| p.as_str().to_owned()));
            tracing::debug!(target: "folder", group, %app, ?page, "carried: the page the group's links print on, none, or why it cannot be read");
            // The link a member opens this app by, the group's page opening its label (MAGNETS_BUILD S7): a loopback
            // page can't name one a friend can open.
            let label = svrngs_core::pass::Label::carried(app.as_str(), group);
            let link = (page.clone()).map(|p| p.map(|p| format!("{p}#open={}", label.as_str())));
            let said = |p: Result<Option<String>, String>| {
                p.map_or_else(|why| json!({ "unread": why }), |p| json!(p))
            };
            let read = svrngs_contract::Acts {
                you: person,
                you_key: &people[key].person_key,
                group,
                page: said(page),
                link: said(link),
                people: all,
                spans,
                ops,
            };
            return Ok(Json(read).into_response());
        }
        // A write is its person's own device's (capability-signed): this computer signs only its own person's; a phone
        // signs its own and carries it (`/carry`).
        let elsewhere = key != self.host.actor;
        tracing::debug!(target: "folder", group, %app, %person, elsewhere, "carried: a write as the person, refused from any device but this computer");
        if elsewhere {
            let why = format!("Open {app} from your home page to write in it.");
            return Ok(refuse(Kind::Closed, why));
        }
        let body = (to_bytes(req.into_body(), WRITE_MOST).await).map_err(|_| TOO_LARGE)?;
        let act = app.act(&body).ok_or(NOT_AN_ACT)?;
        if (act.get("corrects")).is_some_and(|id| !of_kind(ops, app.as_str(), id)) {
            return Err(NOT_ITS_OWN);
        }
        let answer = crate::rail::append_act(rail, group, act, Some((app, key, 1))).await;
        tracing::debug!(target: "folder", group, %app, %person, status = answer.status().as_u16(), "carried: an act written as the person");
        Ok(answer)
    }
}

impl Folders {
    /// The app's database, opened from the `schema.sql` that runs as `who` and widened where it adds (APP_STATE §4,
    /// "Its schema"). Withheld with no schema.
    async fn database(
        &self,
        (app, group): (&AppName, &str),
        who: Who<'_>,
    ) -> Result<Result<Arc<Db>, Refused>, Withheld> {
        let schema = format!("apps/{app}/{}", svrngs_db::SCHEMA);
        let schema = self.runs_at(group, app, &schema, who).await?;
        tracing::debug!(target: "folder", group, %app, schema = schema.is_some(), "carried: an app's database asked; none without a schema.sql in the files that run as the person");
        let schema = String::from_utf8_lossy(&schema.ok_or(NO_SCHEMA)?).into_owned();
        // One found copied from another computer's is made again, restored
        // whole (svrngs-db `remake`): SQLite's work, off the runtime's threads.
        let (group, app) = (group.to_owned(), app.to_string());
        let opened = crate::ring_sync::off(&self.host.states, move |states| {
            let db = states.open(&group, &app, Some(&schema))?;
            match db.copied() {
                true => states.remake(&db),
                false => states.widen(&db, &schema),
            }
            .map(|()| db)
        });
        Ok((opened.await).unwrap_or_else(|| Err(Refused::Fault("its task ended".into()))))
    }

    /// Every app database kept here in `group` for the round: the yes is consent to the schema, so each yes-saying
    /// computer keeps the writes (APP_STATE).
    pub(crate) async fn kept(&self, group: &str) -> Vec<Arc<Db>> {
        let Ok(Standing::Members(people)) = self.host.rail.standing(group) else {
            return Vec::new();
        };
        let read = self.layout(group).inspect_err(|why| tracing::warn!(target: "folder", namespace = group, %why, "carried: the group's record cannot be read, so no app's database is opened for its yes"));
        let kinds: BTreeSet<&str> = read
            .iter()
            .flat_map(|r| r.placed.iter().filter_map(app_of))
            .collect();
        for app in kinds.into_iter().filter_map(|k| AppName::parse(k).ok()) {
            let kept = (self.database((&app, group), (&people, &self.host.actor))).await;
            tracing::debug!(target: "folder", group, %app, refused = ?kept.as_ref().map(|k| k.as_ref().err()).map_err(|w| w.1), "carried: an app's database kept here, as the files that run as this computer's person hold its schema; or why not");
            for key in people.keys().filter(|_| matches!(kept, Ok(Ok(_)))) {
                let wide = self.database((&app, group), (&people, key)).await;
                tracing::debug!(target: "folder", group, %app, key, refused = ?wide.as_ref().map(|k| k.as_ref().err()).map_err(|w| w.1), "carried: an app's database made wider by the version a member runs, where it adds to it; or why not");
            }
        }
        let group = group.to_owned();
        let held = crate::ring_sync::off(&self.host.states, move |s| s.held(&group));
        held.await.unwrap_or_default()
    }

    /// The app's database for `key` of `people`, opened from the `schema.sql` that runs as that person: a read, a write
    /// as them, or a subscription.
    async fn sql(&self, app: (&AppName, &str), who: (&People, &str, Wrote), req: Request) -> Given {
        let ((app, group), (people, key, wrote)) = (app, who);
        let asker: Asker = (
            group.into(),
            app.to_string(),
            people[key].person_key.clone(),
        );
        let db = match self.database((app, group), (people, key)).await? {
            Ok(db) => db,
            Err(r) => return Ok(refused(&r)),
        };
        // A copy is the group's once it has synced in full with one of the
        // group's other computers (svrn-docs APP_STATE §7, invariant 8).
        let others =
            (people.iter()).any(|(k, m)| *k != self.host.actor && m.device == Device::Computer);
        tracing::debug!(target: "folder", group, %app, others, "carried: an app's database, said syncing while another computer of the group stands and this copy isn’t the group’s yet");
        if req.method() == Method::GET {
            let query = form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes());
            let q = query
                .into_iter()
                .find_map(|(k, q)| (k == "q").then(|| q.into_owned()));
            let q = q.ok_or((Malformed, "a subscription asks ?q=<a SELECT>"))?;
            // Its end said only to a reader that asks: copies of Magnets and Saturday take any `data:` as rows.
            let ended = query.into_iter().any(|(k, _)| k == "ended");
            if let Some(wait) = self.read_refill(&asker, app) {
                return Ok(wait);
            }
            // Its place among the person's subscriptions to the app here, the
            // oldest ended once past the most ([`SUBSCRIPTIONS_MOST`]).
            let mut nth = 0;
            self.opened.send_modify(|o| {
                nth = *o.entry(asker.clone()).and_modify(|n| *n += 1).or_insert(1)
            });
            let (host, group, key) = (self.host.clone(), group.to_owned(), key.to_owned());
            let stands = move || matches!(host.rail.standing(&group), Ok(Standing::Members(p)) if p.contains_key(&key));
            let newer = (self.opened.subscribe(), asker, nth);
            return Ok(subscribed(db, (q, ended), (others, stands), newer).await);
        }
        // Past the most it reads, refused in the route's own shape and in words
        // of the database's, so a page says a pasted list too long for one write.
        let Ok(body) = to_bytes(req.into_body(), WRITE_MOST).await else {
            let words = format!("This is more than {} KiB, the most svrngs/sql takes at once, so nothing of it was kept. Send a long list in parts, a write of fewer rows each.", WRITE_MOST / 1024);
            return Ok(told(SqlWord::TooLarge, words));
        };
        let body = serde_json::from_slice(&body).unwrap_or_default();
        let asked = svrngs_db::asked(&body);
        // A phone's write is prepared here for its own signer (APP_STATE §4,
        // "Phones"), held to the same refusals and refill as a write.
        let prepare = matches!(asked, Ok(svrngs_db::Asked::Prepare(_)));
        let answered = match asked {
            Ok(svrngs_db::Asked::Read(sql, params)) => {
                if let Some(wait) = self.read_refill(&asker, app) {
                    return Ok(wait);
                }
                let read = read(&db, sql.into(), params.to_vec(), others).await;
                read.map(|r| Json(r).into_response())
            }
            Ok(svrngs_db::Asked::Write(ops) | svrngs_db::Asked::Prepare(ops)) => {
                let elsewhere = key != self.host.actor && !prepare;
                tracing::debug!(target: "folder", group, %app, elsewhere, prepare, ?wrote, "carried: a write to an app's database, or a phone's prepared, refused for an app that reads others' lends, and a write from any device but this computer");
                if wrote.is_err() {
                    let words = format!("{app} reads your friends’ apps, so it can’t write in your group’s database: what it read stays apart from what the group keeps.");
                    return Ok(told(SqlWord::Reads, words));
                }
                if elsewhere {
                    let words = format!("{app} writes only from your own computer for now, so this isn’t kept. Open {app} from your computer’s home page to write in it.");
                    return Ok(told(SqlWord::Elsewhere, words));
                }
                if let Some(wait) = self.write_refill(&asker, app, "sets") {
                    return Ok(wait);
                }
                // Its owned rows judged as the record binds this computer's
                // person, as every copy judges them again (svrngs-db `owned.rs`).
                let bound = crate::ring_sync::bound(&self.host.rail, group);
                let (db, ops, phone) = (db.clone(), ops.clone(), key.to_owned());
                // A phone's prepare seals nothing, and so wakes nothing.
                let wrote = tokio::task::spawn_blocking(move || match prepare {
                    true => (db.prepare(&ops, (&phone, &bound)))
                        .map(|a| (Json(a).into_response(), None)),
                    false => (db.write(&ops, &bound)).map(|(a, s)| (Json(a).into_response(), s)),
                });
                let wrote = wrote.await;
                let wrote = wrote.unwrap_or_else(|e| Err(Refused::Fault(e.to_string())));
                // A sealed set wakes the round, so members hold it within seconds on every platform (ring_sync.rs, the
                // nudge). A refused or empty write wakes nothing.
                let sealed = wrote.as_ref().ok().and_then(|(_, s)| *s);
                tracing::debug!(target: "folder", group, %app, sealed = ?sealed.map(|s| s.get()), "carried: a write that sealed a set wakes the round, or none");
                if sealed.is_some() {
                    self.nudge.notify_one();
                }
                wrote.map(|(answer, _)| answer)
            }
            // A carried phone set is counted like a write, in its own budget, so no device makes this computer check
            // sets faster than a person writes.
            Ok(svrngs_db::Asked::Carry(set)) => {
                if let Some(wait) = self.write_refill(&asker, app, "carries") {
                    return Ok(wait);
                }
                return Ok(self.set_carried(db, (group, app), set).await);
            }
            Err(r) => Err(r),
        };
        tracing::debug!(target: "folder", group, %app, refused = ?answered.as_ref().err(), "carried: an app's database answered a POST, or refused it and why");
        Ok(answered.unwrap_or_else(|r| refused(&r)))
    }
}

impl Folders {
    /// Applies a phone's carried set (APP_STATE §4, "Phones"), no mark past a gap: 200 kept, 422 never will be, 503
    /// carry again. One taken wakes the round.
    async fn set_carried(&self, db: Arc<Db>, (group, app): (&str, &AppName), set: Set) -> Response {
        let binds = crate::ring_sync::bound(&self.host.rail, group);
        let took = tokio::task::spawn_blocking(move || db.carry(set, &binds)).await;
        let took = took.unwrap_or_else(|e| Err(Refused::Fault(e.to_string())));
        tracing::debug!(target: "folder", group, %app, ?took, "carried: a set a phone signed, carried here, and how it ended");
        let took = took.unwrap_or(Took::Fault);
        let (status, words) = match took {
            Took::Taken | Took::Twin => return (self.nudge.notify_one(), Json(json!({ "took": took }))).1.into_response(),
            Took::Held => return Json(json!({ "took": took })).into_response(),
            Took::Refused => (422, "No computer of your group takes this write, so it isn’t kept."),
            Took::NotItsDevice => (422, "This write wasn’t signed as this phone, so no computer takes it."),
            Took::NotYet | Took::Fault | Took::Over => (503, "This computer couldn’t keep this write yet. It stays on this phone, and is sent again before your next write."),
        };
        // The phone's worker's alone, not an app's: its own shape and status, whose 422 a deployed page reads (web/lend.js).
        let said = json!({ "refused": took, "words": words });
        (StatusCode::from_u16(status).expect("a status"), Json(said)).into_response()
    }

    /// A write of `app` by `asker`, or a set carried, `kind`, in its
    /// person's budget of [`SETS_AN_HOUR`] for it; or the refusal that says
    /// how long it waits.
    fn write_refill(&self, asker: &Asker, app: &AppName, kind: &'static str) -> Option<Response> {
        let wait = self.refill(asker, (kind, SETS_AN_HOUR));
        let words = format!("{app} is writing faster than an app may here, about {} writes a minute, as every computer of your group takes each one. It can write again in {wait} seconds.", SETS_AN_HOUR / 60);
        let refused = [(header::RETRY_AFTER, wait.to_string())];
        (wait > 0).then(|| (refused, told(SqlWord::Limit, words)).into_response())
    }

    /// A read of `app` by `asker`, in its person's budget of reads; or the
    /// refusal that says how long it waits.
    fn read_refill(&self, asker: &Asker, app: &AppName) -> Option<Response> {
        let wait = self.refill(asker, ("reads", READS_AN_HOUR));
        let words = format!("{app} is reading faster than an app may here, about {} reads a minute. It can read again in {wait} seconds.", READS_AN_HOUR / 60);
        let refused = [(header::RETRY_AFTER, wait.to_string())];
        (wait > 0).then(|| (refused, told(SqlWord::Limit, words)).into_response())
    }

    /// Seconds until a write is in [`SETS_AN_HOUR`]'s budget, else 0 and counted at once. A write is one set, never its
    /// rows (app-fit.md N5). Memory only.
    fn refill(&self, asker: &Asker, (kind, per_hour): (&'static str, i64)) -> i64 {
        let now = crate::door::unix_now().unwrap_or(i64::MAX / 2);
        let (mut wait, at) = (0, (now, per_hour));
        let key = (asker.clone(), kind);
        self.sealed.send_if_modified(|due| {
            let was = due.get(&key).copied().unwrap_or(0);
            wait = wait_at(was, at);
            (wait == 0)
                .then(|| due.insert(key, due_after(was, now, at)))
                .is_some()
        });
        tracing::debug!(target: "folder", ?asker, kind, wait, "carried: a write or read of an app's database, counted in its person's budget an hour, or the seconds it waits");
        wait
    }
}

/// Change sets an app may seal per person here at once, and per hour: this number's one home. One per 2 s is xenia's
/// tap clock; stands until slice E.
pub(crate) const SETS_AN_HOUR: i64 = 1_800;

/// Reads of an app's database per person here at once, and per hour: this number's one home. Provisional: twice
/// [`SETS_AN_HOUR`] until a run sets it.
pub(crate) const READS_AN_HOUR: i64 = 3_600;

/// Subscriptions to an app one person keeps open here, the oldest ended past it: this number's one home. Provisional: a
/// page, a few tabs, a phone or two.
pub(crate) const SUBSCRIPTIONS_MOST: u64 = 8;

/// A carried app's card: what it says of itself, its page's `<title>` and line, as it runs as its asker, and who
/// brought it ([`Folders::said`]).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Card {
    pub(crate) title: Option<String>,
    pub(crate) about: Option<String>,
    pub(crate) brought: Option<svrngs_contract::Brought<String, i64>>,
}

/// A refusal of an app's database in the one shape: `word` under its `Kind`, and `words`, which its page reads, as
/// `error` too.
fn told(word: SqlWord, words: String) -> Response {
    let mut said = refusal(word.kind(), words.clone());
    (said.refused, said.words) = (Some(word.as_str()), Some(words));
    refuse_with(said)
}

/// Runs `sql` on `db` off the runtime's threads, with `syncing: true` while others stand and this copy isn't the
/// group's yet, so no fresh board shows.
async fn read(
    db: &Arc<Db>,
    sql: String,
    params: Vec<Value>,
    others: bool,
) -> Result<svrngs_db::Read, Refused> {
    let db = db.clone();
    let read =
        tokio::task::spawn_blocking(move || db.read(&sql, &params).map(|r| (r, db.syncing())));
    let (mut read, syncing) = read.await.map_err(|e| Refused::Fault(e.to_string()))??;
    read.syncing = (others && syncing).then_some(true);
    Ok(read)
}

/// `r`, svrngs-db's refusal, [`told`].
fn refused(r: &Refused) -> Response {
    told(r.said(), r.to_string())
}

/// `q`'s rows as an event stream, now and on each change; a first refusal in its place, a later end said in a last
/// `event: ended` where `ended` asks.
async fn subscribed(
    db: Arc<Db>,
    (q, ended): (String, bool),
    (others, stands): (bool, impl Fn() -> bool + Clone + Send + 'static),
    (newer, asker, nth): (watch::Receiver<BTreeMap<Asker, u64>>, Asker, u64),
) -> Response {
    let first = match read(&db, q.clone(), Vec::new(), others).await {
        Ok(first) => first,
        Err(r) => return refused(&r),
    };
    let rows = n0_future::stream::unfold(Some((db.watch(), newer, Some(first), None)), move |at| {
        let (db, q, stands, asker) = (db.clone(), q.clone(), stands.clone(), asker.clone());
        async move {
            let (mut changed, mut newer, mut now, last) = at?;
            let (kind, words) = loop {
                // One past its person's most here ends.
                let opened = newer.borrow().get(&asker).copied();
                if opened.is_some_and(|n| n - nth >= SUBSCRIPTIONS_MOST) {
                    break (Kind::Limit, format!("{} keeps at most {SUBSCRIPTIONS_MOST} subscriptions open for you on this computer, so this one, the oldest, ended. Close a tab, or subscribe to fewer queries.", db.app));
                }
                let rows = now.take().filter(|r| last.as_ref() != Some(r));
                if let Some(rows) = rows {
                    let event =
                        Ok::<_, std::convert::Infallible>(format!("data: {}\n\n", json!(rows)));
                    return Some((event, Some((changed, newer, None, Some(rows)))));
                }
                // A change, or a subscription the person opened since, which may make this one past the most; or the
                // door's sweep, so a removal ends it with no change.
                let swept = tokio::select! {
                    moved = changed.changed() => moved.ok().map(|()| false)?,
                    opened = newer.changed() => opened.ok().map(|()| false)?,
                    () = tokio::time::sleep(crate::door::udp::SWEEP) => true,
                };
                let stands = stands();
                if !(swept && stands) {
                    tracing::debug!(target: "folder", group = db.group, app = db.app, swept, stands, "carried: a subscription's asker still stands in the group as its database changes or the sweep asks, else the stream ends");
                }
                if !stands {
                    break (Closed, "You are no longer in this group.".into());
                }
                if swept {
                    continue;
                }
                let again = read(&db, q.clone(), Vec::new(), others).await;
                tracing::debug!(target: "folder", group = db.group, app = db.app, refused = ?again.as_ref().err(), "carried: a subscription read again as its database changed, its rows pushed if they differ, or it ends");
                match again {
                    Ok(rows) => now = Some(rows),
                    Err(r) => break (r.said().kind(), r.to_string()),
                }
            };
            tracing::debug!(target: "folder", group = db.group, app = db.app, kind = kind.as_str(), ended, "carried: a subscription ended, said in a last event where its reader asked");
            let said = json!(refusal(kind, words));
            ended.then(|| (Ok(format!("event: ended\ndata: {said}\n\n")), None))
        }
    });
    let kind = [(header::CONTENT_TYPE, "text/event-stream")];
    (kind, Body::from_stream(rows)).into_response()
}

/// The app's own acts among `ops`, kinds without `<app>/`, and each correction voiding one: what its page reads and
/// custody folds as Give's.
pub(crate) fn own_acts(ops: &[Value], app: &str) -> Vec<Value> {
    let prefix = format!("{app}/");
    let own = |o: &Value| Some((o["payload"]["kind"].as_str()?.strip_prefix(&prefix)?).to_string());
    let mine: BTreeSet<_> = (ops.iter().filter(|o| own(o).is_some()))
        .filter_map(|o| o["id"].as_str())
        .collect();
    let voids_mine = |o: &Value| o["corrects"].as_str().is_some_and(|id| mine.contains(id));
    let ops = (ops.iter().filter(|o| own(o).is_some() || voids_mine(o))).map(|o| {
        let mut o = o.clone();
        if let Some(kind) = own(&o) {
            o["payload"]["kind"] = kind.into();
        }
        o
    });
    ops.collect()
}

/// The part of the record `act` writes in, its kind's first segment, a correction's target's: one decider for the ways
/// to write (INTERFACE §15.7 row 7).
pub(crate) fn part_of<'a>(ops: &'a [Value], act: &'a Value) -> Option<&'a str> {
    let written = match act.get("corrects") {
        Some(id) => &ops.iter().find(|o| &o["id"] == id)?["payload"],
        None => &act["payload"],
    };
    Some(written["kind"].as_str()?.split_once('/')?.0)
}

/// Whether act `id` among `ops` is of app `kind`'s own part, `<kind>/…`: what an app's correction may void
/// (capability-signed).
pub(crate) fn of_kind(ops: &[Value], kind: &str, id: &Value) -> bool {
    let prefix = format!("{kind}/");
    let own = |o: &Value| (o["payload"]["kind"].as_str()).is_some_and(|k| k.starts_with(&prefix));
    ops.iter().any(|o| &o["id"] == id && own(o))
}

/// Entries an app may write per person at once, and per hour: this number's one home. Ten times the fastest on record;
/// members keep each for good (G1).
pub(crate) const WRITES_AN_HOUR: i64 = 200;

/// Seconds before `more` entries pass [`WRITES_AN_HOUR`], so an answer's acts fit whole or none: GCRA over the record.
/// A future stamp counts as now.
pub(crate) fn spent(read: &Admission, app: &str, key: &str, more: usize) -> i64 {
    let first = read.membership().person_of(key).map_or(key, |(f, _)| f);
    // An unreadable clock is said at warn (`unix_secs`) and lets the write
    // through, as the window did: read as far past every stamp, not as 0.
    let now = crate::door::unix_now().unwrap_or(i64::MAX / 2);
    let all = crate::rail::ops_json(read).unwrap_or_default();
    let ops = all.as_array().map(Vec::as_slice).unwrap_or_default();
    let own = |o: &&Value| of_kind(std::slice::from_ref(*o), app, &o["id"]);
    let voids = |o: &&Value| o.get("corrects").is_some_and(|c| of_kind(ops, app, c));
    let entry = |o: &&Value| o["person_key"] == first && (own(o) || voids(o));
    let entries = ops.iter().filter(entry);
    let stamps = entries.filter_map(|o| o["ts_unix"].as_i64());
    let wait = wait_after(stamps.chain(std::iter::repeat_n(now, more - 1)), now);
    tracing::debug!(target: "folder", app, key, more, wait, "carried: this app's entries as this person, and the seconds before it may write as many more");
    wait
}

/// Seconds before an entry after `stamps` is in budget at `now`. Token-written entries pass no budget; an empty budget
/// floors, so imports don't block.
pub(crate) fn wait_after(stamps: impl Iterator<Item = i64>, now: i64) -> i64 {
    let at = (now, WRITES_AN_HOUR);
    wait_at(stamps.fold(0, |due, ts| due_after(due, ts, at)), at)
}

/// GCRA's due time after `due` and an entry at `ts`, refilling `per_hour`; a future stamp counts as now, and an empty
/// budget floors ([`wait_after`]).
fn due_after(due: i64, ts: i64, (now, per_hour): (i64, i64)) -> i64 {
    let (each, ts) = (3600 / per_hour, ts.min(now));
    (due.max(ts) + each).min(ts + per_hour * each)
}

/// The seconds before an entry whose due time is `due` is in budget at `now`.
fn wait_at(due: i64, (now, per_hour): (i64, i64)) -> i64 {
    (due - now - (per_hour - 1) * (3600 / per_hour)).max(0)
}

/// The person told [`WRITES_AN_HOUR`] is spent, in words a developer can
/// act on, and `Retry-After`, since agents and fetch wrappers read that.
pub(crate) fn budget_refused(app: &str, wait: i64) -> Response {
    let words = format!("{app} is writing faster than an app may here, about {WRITES_AN_HOUR} entries an hour, because every member keeps each one for good. It can write again in {wait} seconds.");
    let refused = refuse(Kind::Limit, words);
    ([(header::RETRY_AFTER, wait.to_string())], refused).into_response()
}

/// A device-signed line taken at [`crate::rail::carry`] past its app's budget, the only door for a phone's lines. A
/// line already counted is never over.
pub(crate) fn line_spent(read: &Admission, line: &Op<SignedOp>) -> Option<Response> {
    let body = serde_json::to_value(line).ok()?;
    let part = |v: &Value| Some(v["kind"].as_str()?.split_once('/')?.0.to_string());
    let of_corrected = || {
        let id = body.get("corrects")?;
        let ops = crate::rail::ops_json(read)?;
        part(&ops.as_array()?.iter().find(|o| &o["id"] == id)?["payload"])
    };
    let stated = part(&body["payload"]).or_else(|| part(&body["replacement"]));
    let app = stated.or_else(of_corrected)?;
    let wait =
        (!read.membership().counts(&line.id)).then(|| spent(read, &app, line.stands_as(), 1));
    (wait.filter(|w| *w > 0)).map(|w| budget_refused(&app, w))
}

/// [`Append`] with an app's budget counted under the group's write lock, so concurrent writes can't pass it: the app,
/// the key, the acts still to write.
pub(crate) struct Budgeted<'a>(
    pub(crate) Append,
    pub(crate) &'a AppName,
    pub(crate) &'a str,
    pub(crate) usize,
);

impl Command for Budgeted<'_> {
    type Refusal = Result<AppendRefusal, i64>;

    fn decide(&self, before: &Admission) -> Result<Vec<RailAct>, Self::Refusal> {
        let wait = spent(before, self.1.as_str(), self.2, self.3);
        (wait == 0).then_some(()).ok_or(Err(wait))?;
        self.0.decide(before).map_err(Ok)
    }
}

fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
#[path = "carried_tests.rs"]
mod tests;
