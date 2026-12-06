// SPDX-License-Identifier: AGPL-3.0-or-later
// `content_type`: ported from commonwealth-ai shared/crates/host-kit/src/shell/files.rs@c663d4004
// `FLOOR`'s policy: ported from commonwealth-ai shared/crates/sovereign-contracts/src/egress.rs@c663d4004 (`csp`)
//! An app the group carries (v1ui-shelf (a); svrn-docs
//! `rings/current/COMMUNITY_APPS.md` §6-§7, as `V1_UI_BUILD.md` §3.4
//! narrows it): a folder `apps/<kind>/` holding an `index.html`, in a
//! synced folder of one group, which already puts its files on every
//! member's computer by hash. Each computer holding it lends it as its own,
//! to that group alone ([`Folders::carried`], a [`crate::lend::Source::Carried`] lend), so
//! it opens while any of them is on; the door answers it here
//! ([`Folders::open`]), where a port's is carried to its service:
//!
//! - a file, `index.html` for a directory's, by the hash the app was
//!   brought with at its path ([`svrngs_core::Runs`]; canon-pin), never by
//!   what a member's later change placed there: from the store, else
//!   fetched from a member's;
//! - [`ACTS`], the app's route: `GET` its own acts — each whose `kind`
//!   begins `<kind>/`, the prefix taken off, and each correction of one —
//!   as `ops`, in the record's order and the shape `/v1/rail/log` gives
//!   them, voided ones too, so an app's fold reads them as it reads the
//!   record; with who asks, `you`, and their first key, `you_key`, which
//!   the fold keeps them by (keys-names), the people in the group now, and
//!   `spans`, each person's time in it, `{person, joined, left,
//!   person_key}`, from svrngs-core's membership (canon-spans), null while
//!   who stands is unsettled (#124); and `page`, the page the group's https
//!   links print on (`Host::printed_page`), null where none is kept and
//!   `{unread}` where it cannot be read (give-page-host), and `link`, the
//!   link a member opens the app by, `<page>#open=<label>`, null and
//!   `{unread}` as `page` is (MAGNETS_BUILD S7);
//!   `POST {op}` records an act, and `{corrects, op}` corrects one of its
//!   own, `op` null to void it, and absent never (#165): the prefix put on its kind
//!   ([`svrngs_core::grant::app_act`]), signed by this computer as its own
//!   person, and refused for any other device's, which signs its own and
//!   carries it (`/carry`, capability-signed).
//!
//! - [`SQL`], the app's own database in its group (svrngs-db), opened from
//!   the `schema.sql` that runs as the person asking: `POST {sql, params}`
//!   one read, answered `{rows, more}`, with `syncing: true` while another
//!   computer of the group stands and this copy hasn't synced with one in
//!   full, or a set faulted here since; `POST {write: [op, ...]}` a write by
//!   key, answered `{count}`, as this computer's person alone and never as
//!   an app that reads others' lends; `GET ?q=` the read's rows as an event
//!   stream, now and again each time they change. A refusal is
//!   `{refused, words}`, as `apps/magnets/tests/standin.mjs` pins the route.
//!
//! The route answers every act each time, from no cursor: a round may
//! place another computer's act before one already read, and a correction
//! voids an act read before, so the app asks again and folds them all.
//! Every answer carries [`FLOOR`], so a carried page loads nothing from
//! elsewhere (COMMUNITY_APPS §6.2). Upstream's policy, changed: its
//! connect-src is the page's own origin, `base-uri` none, a form posts and
//! a frame and a worker load only there.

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
use svrngs_db::{Db, Refused, Set, Took};
use tokio::sync::watch;

use super::{blob::People, dirs_of, Asker, Folders};
use crate::door::LendRefusal::{self, Away, Closed, Fault, Path as Malformed, Unlent};
use crate::group::Seed;
use crate::iroh::Dialer;
use crate::lend::{AppName, Lend, Program, Source};
use crate::node::Asking;
use crate::register::Standing;
use crate::surface::AppRoute;

/// Where a carried app's page asks its own acts, and writes one, at its
/// own origin.
pub const ACTS: &str = "/svrngs/acts";

/// Where a carried app's page asks its own database in its group, and
/// writes it, at its own origin.
pub const SQL: &str = "/svrngs/sql";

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

/// `POST /v1/programs`, `[groups, word]`: the text of `programs/<word>.txt`
/// the groups agree on and who wrote it where ([`Folders::agreed`]), both
/// empty for none; or, 409, why not, a JSON string, so an older svrngs's
/// plain answer to an ask it can't read is not taken for one.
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
type Withheld = (LendRefusal, u16, &'static str);
const UNREAD: Withheld = (Fault, 500, "its group cannot be read on this computer");
const NOT_HERE: Withheld = (Unlent, 404, "nothing is here by that name");
const NOT_YET: Withheld = (Away, 503, "this computer does not hold it yet");
const UNSTORED: Withheld = (Fault, 500, "this computer cannot read it from its store");
const NOT_AN_ACT: Withheld = (Malformed, 422, "an act is JSON, {op} or {corrects, op}");
const TOO_LARGE: Withheld = (Malformed, 413, "the act is too large, or came cut short");
const NOT_ITS_OWN: Withheld = (Closed, 403, "an app corrects only its own acts");
const NOT_ITS_GROUP: Withheld = (Closed, 403, "this is its own group's alone");
const NOT_IN: Withheld = (
    Closed,
    403,
    "you can bring things only to a group you’re in",
);
const NO_FOLDER: Withheld = (Closed, 409, "this computer keeps no folder of that group");
const NO_SCHEMA: Withheld = (
    Unlent,
    404,
    "this app keeps no database: it has no schema.sql",
);
const UNWRITTEN: Withheld = (Fault, 500, "your group’s folder can’t be written here");

/// svrngs's own answer for `refused`.
fn said((kind, status, why): Withheld) -> Response {
    kind.say(StatusCode::from_u16(status).expect("a status"), why)
}

/// `refused`, for `group`, its cause traced, which the asker is not told
/// (#163, #164).
fn traced(group: &str, refused: Withheld, why: &dyn std::fmt::Display) -> Withheld {
    tracing::warn!(target: "folder", group, %why, said = refused.2, "carried: refused, and the cause");
    refused
}

/// What the door asks of a carried app: the key asking, the path asked,
/// the route that path names, parsed once by the door, and the kernel's
/// verdict on a write as the app's class, asked by the door on a non-GET of
/// the record's route, which it refuses there, and of the database's.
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

/// Where a carried app declares the kinds of lend it reads, beside its
/// `index.html`: each a kind, apart by spaces or lines (DESIGN §3, "Or a
/// folder the group carries").
pub const READS: &str = "reads.txt";
/// Where a carried app declares the kinds of lend it sends to, the same way
/// (svrn-docs `rings/current/CONTRACTS.md` §2, "App side"): apart from
/// [`READS`], whose every word an older svrngs reads as a kind. Each word
/// is read too, so a send never needs a kind the open won't show.
pub const SENDS: &str = "sends.txt";
const NOT_PROGRAMS: Withheld = (
    Fault,
    500,
    "a word in its reads.txt or sends.txt isn’t a program’s name",
);

/// The shelf (V1_UI_BUILD §3.4; v1ui-shelf (c)): svrngs's own reference
/// apps, which ship with it, and nothing else — nothing on it is a
/// stranger's (COMMUNITY_APPS §6.2). Each its name and its files, as
/// `src/shelf.txt` lists them and build.rs embeds them.
const SHELF: &[(&str, &[File])] = include!(concat!(env!("OUT_DIR"), "/shelf.rs"));

/// A file an app brings: its name in the app's folder, and its text.
type File = (&'static str, &'static str);

/// Whether the shelf brings a file named `file` beside the app whose
/// `index.html` is `page`, as it places that app (`brought`): its own files
/// and svrngs's look.css, so `svrngs check` counts them present in the
/// app's source folder too; never for a page the shelf doesn't hold.
pub(crate) fn brings(page: &str, file: &str) -> bool {
    let shelved = SHELF
        .iter()
        .find(|(_, files)| files.contains(&("index.html", page)));
    shelved.is_some_and(|(_, files)| files.iter().any(|(f, _)| *f == file))
}

/// The shelf as the pages list it, beside what a group's people lend: each
/// app by its name, and what it is in its own page's words ([`shelved`]),
/// so the shelf and the app's cell say the one line its page declares.
pub(crate) fn shelf() -> Value {
    let said = |(name, _): &(&str, &[File])| json!({ "name": name, "words": shelved(name) });
    SHELF.iter().map(said).collect()
}

/// The line the shelf's app `name` says of itself in its page ([`own`]);
/// none where the shelf holds no app by that name.
fn shelved(name: &str) -> Option<String> {
    let (_, files) = SHELF.iter().find(|(n, _)| *n == name)?;
    own(files.iter().find(|(f, _)| *f == "index.html")?.1).1
}

/// What `text` says as plain text, at most `most` characters: the
/// entities a page writes in words decoded, its spaces made one, and none for empty,
/// too long, or holding a `<`, a control or a direction override, which
/// could make one name read as another. Drawn as text, never markup, and
/// as the app's own words.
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
fn attr<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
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

/// What an app's page `page` says of itself, as every web page declares
/// it: its name, its `<title>`, at most 32 characters, and its one line,
/// its `<meta name="description">`, at most 90, each as [`plain`] reads it.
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

/// `POST /shelf`: the shelf's apps a page names brought into its group's
/// folder on this computer ([`brought`]), from the home page or from a
/// phone of the group's dialling it (`by`).
pub(crate) async fn bring(at: State<Asking>, by: Option<Extension<Dialer>>, a: Ticks) -> Response {
    let (State(at), Json((group, apps))) = (at, a);
    let asker = by.map_or(at.host.actor.to_string(), |Extension(d)| d.actor());
    let brought = brought(&at, &group, &asker, &apps);
    tracing::debug!(target: "folder", group, asker, ?apps, status = ?brought.as_ref().map(|b| b.status()), "shelf: the apps asked brought to the group, or why none");
    brought.unwrap_or_else(said)
}

/// Each of `apps` on the shelf brought into `group`'s folder here for
/// `asker`, who stands in it: a folder `apps/<name>/` of its files, never
/// over one there already, which the folder then carries to the group as
/// it carries any file. Each said, and whether it was there already.
fn brought(at: &Asking, group: &str, asker: &str, apps: &[String]) -> Given {
    let stands = at.host.rail.standing(group).is_ok_and(|s| s.names(asker));
    stands.then_some(()).ok_or(NOT_IN)?;
    let seed = crate::surface::seed_of(at, group);
    let dir = own_folder(&at.door.folders.data_dir, group, seed.as_ref());
    let dir = dir
        .map_err(|e| traced(group, NO_FOLDER, &e))?
        .ok_or(NO_FOLDER)?;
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

/// `group`'s own folder of those this computer keeps in step with it under
/// `data_dir`: the one its name (`seed`'s) places, never another folder it
/// shares; none where it keeps none of its own.
fn own_folder(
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

/// The card of `kind` whose compose file is `text` put on Give's shelf in
/// the group `seed` names, in its own folder here ([`own_folder`]), as its
/// author puts one (`svrngs card`; custody/cards.rs `shelved`): its title,
/// or why not, in its author's words. The folder then carries it to the
/// group as it carries any file.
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

/// `POST /runs`: the asker's yes to the version of an app carried in their
/// group that its files now are (canon-pin (c)), from the home page,
/// written as this computer's person; or, to a phone of the group's
/// dialling it (`by`), the act for the phone to sign with its own key and
/// carry back ([`crate::rail::carry`]): Decide is the person's own devices
/// alone (capability-signed).
pub(crate) async fn yes(at: State<Asking>, by: Option<Extension<Dialer>>, a: Yes) -> Handled {
    let (State(at), Json((group, app))) = (at, a);
    let asker = (by.as_ref()).map_or(at.host.actor.to_string(), |Extension(d)| d.actor());
    let act = says(&at, (&group, &app), &asker);
    tracing::debug!(target: "folder", group, asker, app, phone = by.is_some(), refused = act.as_ref().err().map(|r| r.2), "carried: a yes to an app's files now, to write here or for a phone to sign, or why not");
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
    let files = now(&read.placed, app);
    (!files.is_empty()).then_some(()).ok_or(NOT_HERE)?;
    Ok(json!({ "op": "runs", "app": app, "files": files }))
}

/// The files of the app `kind` that `placed` places now, under its path.
fn now(placed: &[Placed], kind: &str) -> Files {
    let under = |p: &&Placed| !p.beside && p.path.as_str().starts_with(&format!("apps/{kind}/"));
    let file = |p: &Placed| (p.path.clone(), p.hash);
    placed.iter().filter(under).map(file).collect()
}

/// The files of the app `app` that run as `asker`, the person of `people`
/// whose first key it is: those they last said yes to, else those it was
/// brought with ([`svrngs_core::Runs::of`]); or its files now, when every
/// file that differs from those is one a device of theirs placed, and none
/// is gone (svrn-docs `rings/current/EXTENSION_POINT.md` §7, G5). So an
/// author's own change runs for them at once, as an agent editing and
/// retrying needs, and anyone else's change still runs for them only after
/// their yes: rule 2 is untouched, and so is everyone else's yes.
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
    /// Every app carried in a group this computer stands in and keeps a
    /// folder of in step, so holds its files, each once by its group and
    /// kind, wherever the group's layout places its page, as a lend
    /// ([`Lend::carried`]). A group whose record cannot be read carries
    /// nothing here, said at warn.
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

    /// The text of `programs/<word>.txt` that `groups`, by id, agree on
    /// ([`Self::terms`]), the one reader of a lend's groups' own terms, the
    /// command's and the home page's; and who wrote it where, said after
    /// their `accounts:` or `header:` words: ", as Sam wrote in Lab's
    /// programs/tea.txt" (CONTRACTS §2: those are that person's). Both empty
    /// for none. Refused, never read as no terms, naming the group: one that
    /// can't be read, or two whose rows differ, comments aside.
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

    /// The text of `programs/<word>.txt` in `group` where its record places
    /// it, and the name of who wrote it, from this computer's store, else fetched from a computer that
    /// stands in the group, never read from a directory, so half a sync is
    /// never read as terms (CONTRACTS §2, "Reading a contract"); empty when
    /// it places none. Refused, never read as no terms, and said with what to
    /// do: two copies in conflict, a writer who no longer stands in the
    /// group, bytes not here yet, or terms a group's file can't hold
    /// ([`crate::share::fits`]).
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

    /// The kinds `lend` reads: a carried app's from its [`READS`] and
    /// [`SENDS`] ([`Self::words`]), so a version that reads more reads it
    /// only once its person said yes to it (canon-pin). A declared lend's,
    /// its own.
    pub(crate) async fn reads(&self, lend: &Lend) -> Result<Vec<Program>, Withheld> {
        if !matches!(lend.source, Source::Carried(..)) {
            return Ok(lend.terms.reads.clone());
        }
        let mut kinds = self.words(lend, READS).await?;
        kinds.extend(self.words(lend, SENDS).await?);
        Ok(kinds)
    }

    /// The kinds a carried `lend` names in its `file`, [`READS`] or
    /// [`SENDS`], as its files run as this computer's person, never as
    /// another computer lists them (CONTRACTS §7); none without one, as the
    /// shelf's apps have, and none for a declared lend; refused, never read
    /// as fewer, when a word in it is not a kind (ARCH 6). The one reader of
    /// both.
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

    /// Each app carried in `groups` whose files now are not those that run
    /// as the person of the key `asker` there (canon-pin (c)): its group,
    /// its kind, who changed its files last, by name and first key, and
    /// when, and its files now,
    /// which a yes names; `null` when a group's record cannot be read here,
    /// said at warn, never as nothing changed.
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

    /// Each carried app of `lent`, a group's lends as a page is given them,
    /// with what it says of itself, `title` and `about` ([`own`]), from its
    /// page as it runs as the person of the key `asker` (canon-pin), so the
    /// words are the version they would open, a page that says no line
    /// said in the shelf's for an app of its name; and `brought`, who first
    /// placed its files and when, by first key, which the page names. Each
    /// app read once, however many computers lend a copy of it.
    pub(crate) async fn said(&self, lent: &mut [Value], groups: &[(String, People)], asker: &str) {
        let mut read: BTreeMap<(String, String), Value> = BTreeMap::new();
        for shown in lent.iter_mut() {
            let (Some(group), Some(kind)) = (shown["group"].as_str(), shown["kind"].as_str())
            else {
                continue;
            };
            let at = (group.to_string(), kind.to_string());
            let people = groups.iter().find(|(g, _)| *g == at.0).map(|(_, p)| p);
            let (Some(people), Ok(app)) = (people, AppName::parse(kind)) else {
                continue;
            };
            if !read.contains_key(&at) {
                let path = format!("apps/{kind}/index.html");
                let page = self.runs_at(&at.0, &app, &path, (people, asker)).await;
                let text = page.as_ref().ok().and_then(Option::as_ref);
                let (title, about) = text
                    .map(|p| own(&String::from_utf8_lossy(p)))
                    .unwrap_or_default();
                // An app the shelf brought before its page said a line of
                // its own is said in the shelf's, as it was by its name.
                let about = about.or_else(|| shelved(kind));
                let by =
                    (self.layout(&at.0).ok()).and_then(|r| r.runs.brought_by.get(kind).cloned());
                let brought = by.map(|(key, _, when)| json!({ "by_key": key, "at": when }));
                tracing::debug!(target: "folder", group, kind, asker, ?title, ?about, read = text.is_some(), ?brought, "carried: what an app says of itself in its page as it runs as the asker, and who brought it");
                let said = json!({ "title": title, "about": about, "brought": brought });
                read.insert(at.clone(), said);
            }
            for field in ["title", "about", "brought"] {
                shown[field] = read[&at][field].clone();
            }
        }
    }

    /// What `svrngs check` finds in the app `kind` in a folder of `group`
    /// here, in words for its card, so a page the policy blanks is told so
    /// before anyone opens it (svrn-docs `rings/current/EXTENSION_POINT.md`
    /// §6.3); none when it finds nothing, or no folder here holds its page.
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

    /// `req`, asked at `path` of the app `lend` carried in `group` by the
    /// key `key` (the door's), the route it names `route`: refused unless
    /// that key stands in the group, else the route's answer or a file's;
    /// each under [`FLOOR`].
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
        let refused = answered.as_ref().err().map(|r| r.2);
        tracing::debug!(target: "folder", lend = %lend.name, group, key, path, ?refused, "carried: answered, or refused and why");
        let mut answer = answered.unwrap_or_else(said);
        let floor = FLOOR.map(|(n, v)| (HeaderName::from_static(n), HeaderValue::from_static(v)));
        answer.headers_mut().extend(floor);
        answer
    }

    /// The file at `path` of the app `kind` carried in `group`, `index.html`
    /// for a directory's, as the app runs as `asker`'s person
    /// ([`runs_as`]), from this computer's store, else fetched from a
    /// computer that stands in the group.
    async fn file(&self, group: &str, app: &AppName, path: &str, asker: Who<'_>) -> Given {
        let path = format!("apps/{app}{path}");
        let path = (path.strip_suffix('/')).map_or(path.clone(), |dir| format!("{dir}/index.html"));
        let held = self.runs_at(group, app, &path, asker).await?;
        let kind = content_type(Path::new(&path));
        Ok(([(header::CONTENT_TYPE, kind)], held.ok_or(NOT_HERE)?).into_response())
    }

    /// The bytes at `path` of the app `kind` carried in `group` as it runs
    /// as `asker`, the person of `people` whose first key it is ([`runs_as`]);
    /// none when those files have nothing there.
    async fn runs_at(&self, group: &str, app: &AppName, path: &str, asker: Who<'_>) -> Held {
        let read = self.layout(group).map_err(|e| traced(group, UNREAD, &e))?;
        let files = runs_as(&read, asker, app.as_str());
        let at = (SyncPath::parse(path).ok()).and_then(|p| files?.get(&p).copied());
        let Some(at) = at else { return Ok(None) };
        self.bytes(group, path, at).await.map(Some)
    }

    /// The bytes at `path` of the app `app` carried in `group` as the
    /// person whose key `key` is here said yes to them, or as a device of
    /// theirs placed them; none where neither. Unlike a page's, a file
    /// brought by someone else runs nothing here until its yes
    /// (can-e71d529ac3eb), so a kept app's card is read this way.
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
            // The link a member opens this app by, the group's page opening
            // its label (svrn-docs MAGNETS_BUILD S7), as an app's own label
            // is a lend's (`crate::door::LABEL_HEADER`): a page on a computer
            // is at loopback, so it can't name one a friend can open.
            let label = svrngs_core::pass::Label::carried(app.as_str(), group);
            let link = (page.clone()).map(|p| p.map(|p| format!("{p}#open={}", label.as_str())));
            let said = |p: Result<Option<String>, String>| {
                p.map_or_else(|why| json!({ "unread": why }), |p| json!(p))
            };
            let read = json!({ "you": person, "you_key": people[key].person_key, "group": group, "page": said(page), "link": said(link), "people": all, "spans": spans, "ops": ops });
            return Ok(Json(read).into_response());
        }
        // A write is its person's own device's (capability-signed): this
        // computer signs only its own person's, and a phone signs its own
        // and carries it (`/carry`).
        let elsewhere = key != self.host.actor;
        tracing::debug!(target: "folder", group, %app, %person, elsewhere, "carried: a write as the person, refused from any device but this computer");
        if elsewhere {
            let why = format!("Open {app} from your home page to write in it.");
            return Ok(LendRefusal::closed(why));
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
    /// The app `app`'s database in `group`, opened from the `schema.sql`
    /// that runs as `who`'s person ([`runs_as`]): their yes, else the
    /// version it was brought with, which runs as everyone; and made wider
    /// by it where it adds to the copy here, as every computer takes the
    /// widest version a member runs (svrn-docs APP_STATE §4, "Its schema");
    /// or svrngs-db's refusal. Withheld where those files hold no
    /// `schema.sql`.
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

    /// Every app database this computer keeps in `group`, as the round
    /// syncs them: each carried app whose files that run as this computer's
    /// person hold a `schema.sql`, opened here from it whether or not a page
    /// opened it, and each already on this disk. The seat's decision
    /// (svrn-docs APP_STATE Decisions, 2026-11-22): the yes is the consent to
    /// the app's schema, so every computer whose person said yes keeps the
    /// app's writes, and a lid closing on one strands none of them while
    /// another is awake; a computer none of whose people runs a version with
    /// a schema holds none. Each one kept is then made wider by the version
    /// each member runs, an author's own change among them ([`runs_as`]),
    /// so a member's newer version reaches this copy at the next round, and
    /// a column a draft adds stays for good. None while this computer stands
    /// in no group here.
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
            tracing::debug!(target: "folder", group, %app, refused = ?kept.as_ref().map(|k| k.as_ref().err()).map_err(|w| w.2), "carried: an app's database kept here, as the files that run as this computer's person hold its schema; or why not");
            for key in people.keys().filter(|_| matches!(kept, Ok(Ok(_)))) {
                let wide = self.database((&app, group), (&people, key)).await;
                tracing::debug!(target: "folder", group, %app, key, refused = ?wide.as_ref().map(|k| k.as_ref().err()).map_err(|w| w.2), "carried: an app's database made wider by the version a member runs, where it adds to it; or why not");
            }
        }
        let group = group.to_owned();
        let held = crate::ring_sync::off(&self.host.states, move |s| s.held(&group));
        held.await.unwrap_or_default()
    }

    /// The app `kind`'s database in `group`, for the key `key` of `people`,
    /// opened from the `schema.sql` that runs as that key's person: a read,
    /// a write as them, or a subscription (the module docs).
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
            let q = q.ok_or((Malformed, 422, "a subscription asks ?q=<a SELECT>"))?;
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
            return Ok(subscribed(db, q, (others, stands), newer).await);
        }
        // Past the most it reads, refused in the route's own shape and in words
        // of the database's, so a page says a pasted list too long for one write.
        let Ok(body) = to_bytes(req.into_body(), WRITE_MOST).await else {
            let words = format!("This is more than {} KiB, the most svrngs/sql takes at once, so nothing of it was kept. Send a long list in parts, a write of fewer rows each.", WRITE_MOST / 1024);
            return Ok(told(413, "too-large", words));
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
                read(&db, sql.into(), params.to_vec(), others).await
            }
            Ok(svrngs_db::Asked::Write(ops) | svrngs_db::Asked::Prepare(ops)) => {
                let elsewhere = key != self.host.actor && !prepare;
                tracing::debug!(target: "folder", group, %app, elsewhere, prepare, ?wrote, "carried: a write to an app's database, or a phone's prepared, refused for an app that reads others' lends, and a write from any device but this computer");
                if wrote.is_err() {
                    let words = format!("{app} reads your friends’ apps, so it can’t write in your group’s database: what it read stays apart from what the group keeps.");
                    return Ok(told(403, "reads", words));
                }
                if elsewhere {
                    let words = format!("{app} writes only from your own computer for now, so this isn’t kept. Open {app} from your computer’s home page to write in it.");
                    return Ok(told(403, "elsewhere", words));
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
                    true => db
                        .prepare(&ops, (&phone, &bound))
                        .map(|answer| (answer, None)),
                    false => db.write(&ops, &bound),
                });
                let wrote = wrote.await;
                let wrote = wrote.unwrap_or_else(|e| Err(Refused::Fault(e.to_string())));
                // A write that sealed a set wakes the round, so a member holds
                // it within the round's own seconds, not its minute, on every
                // platform (ring_sync.rs, the nudge), and a lid that closes
                // after strands nothing. A write refused, or one that changed
                // nothing, sealed none and wakes nothing.
                let sealed = wrote.as_ref().ok().and_then(|(_, s)| *s);
                tracing::debug!(target: "folder", group, %app, sealed = ?sealed.map(|s| s.get()), "carried: a write that sealed a set wakes the round, or none");
                if sealed.is_some() {
                    self.nudge.notify_one();
                }
                wrote.map(|(answer, _)| answer)
            }
            // A phone's set carried here is counted as a write is, in a
            // budget of its own beside its prepare's, so no device has this
            // computer check sets faster than a person writes, and a carry
            // never spends a write.
            Ok(svrngs_db::Asked::Carry(set)) => {
                if let Some(wait) = self.write_refill(&asker, app, "carries") {
                    return Ok(wait);
                }
                return Ok(self.set_carried(db, (group, app), set).await);
            }
            Err(r) => Err(r),
        };
        tracing::debug!(target: "folder", group, %app, refused = ?answered.as_ref().err(), "carried: an app's database answered a POST, or refused it and why");
        Ok(answered.map_or_else(|r| refused(&r), |a| Json(a).into_response()))
    }
}

impl Folders {
    /// `set`, signed by a phone and carried here by it (svrn-docs APP_STATE
    /// §4, "Phones", step 3): applied as any set a member sends, never
    /// moving a mark past a gap ([`Db::carry`]), and how it ended told, so
    /// the phone's worker forgets the set once a computer keeps it, 200, or
    /// none ever will, 422, and carries it again with its next write after a
    /// 503: a fault, the phone past its share here, or a phone this
    /// computer's record doesn't bind yet. One taken wakes the round.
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
        let took = json!(took);
        told(status, took.as_str().unwrap_or_default(), words.into())
    }

    /// A write of `app` by `asker`, or a set carried, `kind`, in its
    /// person's budget of [`SETS_AN_HOUR`] for it; or the refusal that says
    /// how long it waits.
    fn write_refill(&self, asker: &Asker, app: &AppName, kind: &'static str) -> Option<Response> {
        let wait = self.refill(asker, (kind, SETS_AN_HOUR));
        let words = format!("{app} is writing faster than an app may here, about {} writes a minute, as every computer of your group takes each one. It can write again in {wait} seconds.", SETS_AN_HOUR / 60);
        let refused = [(header::RETRY_AFTER, wait.to_string())];
        (wait > 0).then(|| (refused, told(429, "limit", words)).into_response())
    }

    /// A read of `app` by `asker`, in its person's budget of reads; or the
    /// refusal that says how long it waits.
    fn read_refill(&self, asker: &Asker, app: &AppName) -> Option<Response> {
        let wait = self.refill(asker, ("reads", READS_AN_HOUR));
        let words = format!("{app} is reading faster than an app may here, about {} reads a minute. It can read again in {wait} seconds.", READS_AN_HOUR / 60);
        let refused = [(header::RETRY_AFTER, wait.to_string())];
        (wait > 0).then(|| (refused, told(429, "limit", words)).into_response())
    }

    /// The seconds before a write of the app `app` in `group` by the person
    /// whose first key is `person` is in [`SETS_AN_HOUR`]'s budget; none if
    /// it is now, and then counted, so writes in flight at once can't pass
    /// it between count and write. Each write is counted as the one set it
    /// seals at most, never by its ops or rows, so a paste of 300 is one
    /// (svrn-docs `app-state-diligence/app-fit.md`, N5). Kept in memory, so a
    /// restart refills it; the acts' refill reads the record (`spent`).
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

/// How many change sets an app may seal as one person on this computer at
/// once, and, one refilling every `3600 / SETS_AN_HOUR` seconds, in an hour:
/// this number's one home. One every 2 s is xenia's clock for a tap
/// (`demo/runs/magnets/2026-11-17-xenia-ten/README.md:90`), so a person
/// tapping that fast for good never waits, and an hour's worth fit at once;
/// a page writing as fast as it can stops within seconds. The app-state
/// spike kept no refill (svrn-docs `app-state-spike/README.md:251`), so
/// this stands until slice E sets it from Magnets' recorded taps and a page
/// writing for 60 seconds (APP_STATE §4, "What SQL may do").
pub(crate) const SETS_AN_HOUR: i64 = 1_800;

/// How many reads of an app's database, a read or a subscription opened,
/// one person may make on this computer at once, and, one refilling every
/// `3600 / READS_AN_HOUR` seconds, in an hour: this number's one home.
/// Provisional: twice [`SETS_AN_HOUR`], as a page reads once as it opens and
/// a subscription brings the rest, until a read loop's recorded run sets it.
pub(crate) const READS_AN_HOUR: i64 = 3_600;

/// How many subscriptions to an app one person keeps open on this computer,
/// the oldest ended past it: this number's one home. Provisional: a page
/// keeps one, and a person a few tabs and a phone or two.
pub(crate) const SUBSCRIPTIONS_MOST: u64 = 8;

/// A refusal of an app's database, as its page reads one: `{refused,
/// words}`, its short name and what to do.
fn told(status: u16, refused: &str, words: String) -> Response {
    let status = StatusCode::from_u16(status).expect("a status");
    (status, Json(json!({ "refused": refused, "words": words }))).into_response()
}

/// `sql` read on `db`, off the runtime's threads, and `syncing: true` beside
/// its rows while `others`, the group's other computers, stand and this copy
/// isn't the group's yet, so a page shows no fresh board for one.
async fn read(
    db: &Arc<Db>,
    sql: String,
    params: Vec<Value>,
    others: bool,
) -> Result<Value, Refused> {
    let db = db.clone();
    let read =
        tokio::task::spawn_blocking(move || db.read(&sql, &params).map(|r| (r, db.syncing())));
    let (mut read, syncing) = read.await.map_err(|e| Refused::Fault(e.to_string()))??;
    if others && syncing {
        read["syncing"] = true.into();
    }
    Ok(read)
}

/// `r`, svrngs-db's refusal, [`told`].
fn refused(r: &Refused) -> Response {
    let (status, name) = r.said();
    told(status, name, r.to_string())
}

/// `q`'s rows on `db` as an event stream, each event one `data:` line of
/// the read's answer: now, then each time they differ after the database
/// changes. Refused once, the query is answered as any refusal, in place of
/// the stream; refused later, or once its asker `stands` no more, the
/// stream ends, and the page's next ask is told why: a removed device
/// reaches the group no more (svrn-docs APP_STATE §4, "A removed device").
async fn subscribed(
    db: Arc<Db>,
    q: String,
    (others, stands): (bool, impl Fn() -> bool + Clone + Send + 'static),
    (newer, asker, nth): (watch::Receiver<BTreeMap<Asker, u64>>, Asker, u64),
) -> Response {
    let first = match read(&db, q.clone(), Vec::new(), others).await {
        Ok(first) => first,
        Err(r) => return refused(&r),
    };
    let rows = n0_future::stream::unfold((db.watch(), newer, Some(first), None), move |at| {
        let (db, q, stands, asker) = (db.clone(), q.clone(), stands.clone(), asker.clone());
        async move {
            let (mut changed, mut newer, mut now, last) = at;
            loop {
                // One past its person's most here ends.
                let opened = newer.borrow().get(&asker).copied();
                opened
                    .is_none_or(|n| n - nth < SUBSCRIPTIONS_MOST)
                    .then_some(())?;
                let rows = now.take().filter(|r| last.as_ref() != Some(r));
                if let Some(rows) = rows {
                    let event = Ok::<_, std::convert::Infallible>(format!("data: {rows}\n\n"));
                    return Some((event, (changed, newer, None, Some(rows))));
                }
                // A change, or a subscription the person opened since, which
                // may make this one past the most.
                tokio::select! {
                    moved = changed.changed() => moved.ok()?,
                    opened = newer.changed() => opened.ok()?,
                }
                let stands = stands();
                tracing::debug!(target: "folder", group = db.group, app = db.app, stands, "carried: a subscription's asker still stands in the group as its database changes, else the stream ends");
                stands.then_some(())?;
                let again = read(&db, q.clone(), Vec::new(), others).await;
                tracing::debug!(target: "folder", group = db.group, app = db.app, refused = ?again.as_ref().err(), "carried: a subscription read again as its database changed, its rows pushed if they differ, or it ends");
                now = Some(again.ok()?);
            }
        }
    });
    let kind = [(header::CONTENT_TYPE, "text/event-stream")];
    (kind, Body::from_stream(rows)).into_response()
}

/// The acts of the app `app`'s own part among `ops`, a group's acts as
/// the wire spells them, each kind without its `<app>/`, and each
/// correction that voids one: what its carried page reads, and what
/// custody folds as Give's ([`crate::custody`]).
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

/// Whether the act `id` among `ops`, a group's acts as the wire spells
/// them, is of the app `kind`'s own part, `<kind>/…`: what an app's
/// correction may void, at a carried app's route and in a lent app's
/// answer alike (capability-signed).
pub(crate) fn of_kind(ops: &[Value], kind: &str, id: &Value) -> bool {
    let prefix = format!("{kind}/");
    let own = |o: &Value| (o["payload"]["kind"].as_str()).is_some_and(|k| k.starts_with(&prefix));
    ops.iter().any(|o| &o["id"] == id && own(o))
}

/// How many entries an app may write as one person at once, and, since one
/// refills every `3600 / WRITES_AN_HOUR` seconds, in an hour: this number's
/// one home. Ten times the fastest use on record, 20 in a minute by a
/// driven browser settling up in Money
/// (`demo/runs/v1ui/2026-10-15-helper/data/summary.json`). A person's
/// burst never reaches it; a loop's stops here, since every member keeps
/// each entry for good (svrn-docs `rings/current/EXTENSION_POINT.md` §7, G1).
pub(crate) const WRITES_AN_HOUR: i64 = 200;

/// How many seconds before `more` entries of the app `app` from the key
/// `key` pass [`WRITES_AN_HOUR`], none if they do now, so one answer's acts
/// fit whole or none is written: a refill, read
/// from the record so a restart forgets nothing, walking its person's
/// entries of that app in time order as GCRA does in integers. An entry
/// is one under `<app>/` or, since each is kept by every member for good, a
/// correction that only voids one of those ([`of_kind`] on what it voids).
/// A stamp ahead of this computer's clock counts as now: `stamp` looks only
/// at `on_behalf_of` and `/carry` only at the signature and standing
/// (rail.rs), so a phone's fast clock reaches this walk, and must not lock
/// its person out.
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

/// The seconds before an entry after `stamps`, in time order, is in budget
/// at `now`. Entries a program wrote with the token are the person's and
/// pass no budget, so they can overdraw it; an empty budget is as far as it
/// goes, or a bulk import would hold the app's page back for days.
pub(crate) fn wait_after(stamps: impl Iterator<Item = i64>, now: i64) -> i64 {
    let at = (now, WRITES_AN_HOUR);
    wait_at(stamps.fold(0, |due, ts| due_after(due, ts, at)), at)
}

/// GCRA's due time after `due` and an entry at `ts`, read at `now`, of a
/// budget refilling `per_hour` an hour, one every `3600 / per_hour` seconds,
/// a stamp ahead of `now` counted as now, and an empty budget as far as it
/// goes ([`wait_after`]).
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
    let refused = LendRefusal::Limit.say(StatusCode::TOO_MANY_REQUESTS, words);
    ([(header::RETRY_AFTER, wait.to_string())], refused).into_response()
}

/// A line a device signed, taken at [`crate::rail::carry`], past its app's
/// budget: a phone's own lines reach the record only there. A line this
/// copy already counts is not new, so never over.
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

/// [`Append`] under the group's write lock, an app's budget counted there
/// so writes in flight at once cannot pass it between count and commit:
/// the app, the key, and how many of one answer's acts are still to be
/// written, this one and those after it ([`spent`]'s `more`).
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
