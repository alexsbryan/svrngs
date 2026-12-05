// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's tile: how its cell looks in its group's index (DESIGN §3, "the
//! index"; canon can-914cfff6861b), as data and never code. A color, by a
//! name of the set look.css draws, as a stripe on the cell's edge; a line
//! of at most 40 characters, quoted under its name; and a title of at most
//! 32, said in its cell in place of the lend's name, svrngs still saying
//! whose; everywhere svrngs speaks for itself it names the lend by its name
//! and kind (home/question.js `named` and `cellNamed`). No
//! time, history, sort or notification; a person has none, only a lend's
//! cell does. No markup, style, script, address, image or font from anyone
//! reaches a page: a color is a name the set holds, a line and a title
//! plain text, each parsed here, by [`of`] alone.
//!
//! Each place a tile comes from says it in one text, plain UTF-8 of at
//! most [`TEXT_MOST`] bytes, a `key value` a line ([`read`]):
//!
//! ```text
//!   # how its cell looks in friends' groups
//!   color papayawhip
//!   line now playing: Stereolab, Dots and Loops
//!   title record shop
//! ```
//!
//! A lend wears what its lender's file (`<data dir>/tile/<lend>`) says of
//! each key it says, none among them, and what its program answers at
//! `/.well-known/svrngs-tile` of the rest ([`worn`]), and only where a list
//! of lends is drawn ([`wear`]).

use std::io::Read;
use std::path::{Path, PathBuf};

use axum::body::{Body, Bytes};
use axum::http::{header, Request, StatusCode};
use http_body_util::{BodyExt, Limited};
use serde::Deserialize;

use super::{bound, send_to, Door, ANSWER_WAIT};
use crate::lend::{self, LendName, Offered};
use crate::origin::essence;

/// The most bytes a tile's text may be; past it, none of it is read.
const TEXT_MOST: usize = 1024;

/// The colors a tile may wear, their one home: a `[data-tile="<name>"]`
/// rule each, which tile/tests.rs holds to the set's rule.
const LOOK: &str = include_str!("../home/look.css");

/// What a lend's cell wears in its group's index: a color, a line and a
/// title, each held only as [`of`] read it, so each is one it takes.
/// On the wire an object of those it wears.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Tile {
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

/// What a text says of a tile's three keys, each as [`of`] read it: `None`
/// for a key it doesn't say; for one it says, what svrngs takes of it,
/// which is `Some(None)` for a key said twice or with a value it can't
/// draw, an empty one among them. So a lender's file can say a key is none
/// ([`worn`]); a tile itself is only what is kept ([`Says::tile`]).
#[derive(Debug, Default)]
struct Says {
    color: Option<Option<String>>,
    line: Option<Option<String>>,
    title: Option<Option<String>>,
}

impl Says {
    /// The tile it makes: what it keeps of each key, none where it keeps
    /// nothing.
    fn tile(self) -> Option<Tile> {
        let (color, line) = (self.color.flatten(), self.line.flatten());
        let title = self.title.flatten();
        Some(Tile { color, line, title }).filter(|tile| *tile != Tile::default())
    }
}

/// What `said`, its `(key, value)` pairs, says, whoever said it: `colour`
/// read as `color`, as svrngs's own CSS spells it; a key it doesn't know
/// passed over, so the format grows without breaking an svrngs from
/// before; a key said twice dropped, whichever was meant; and a value that
/// isn't one dropped whole, never cut to fit. Each key traced, kept,
/// dropped or not said.
fn of<'a>(said: impl Iterator<Item = (&'a str, &'a str)>) -> Says {
    let said: Vec<_> = said.collect();
    tracing::debug!(target: "lend", ?said, "tile: what was said, key by key; a key it doesn't know is passed over");
    let one = |keys: &[&str], parse: fn(&str) -> Option<String>| {
        let values: Vec<_> = said.iter().filter(|(key, _)| keys.contains(key)).collect();
        let kept = match values[..] {
            [] => None,
            [(_, value)] => Some(parse(value.trim())),
            _ => Some(None),
        };
        tracing::debug!(target: "lend", ?keys, ?values, ?kept, "tile: a key kept; dropped, said twice or with a value it doesn't take; or not said");
        kept
    };
    let color = one(&["color", "colour"], color);
    let line = one(&["line"], |line| words(line, 40));
    let title = one(&["title"], |title| words(title, 32));
    Says { color, line, title }
}

/// `value` as a color a tile may wear, in any case, as CSS reads one: a
/// name of letters alone that look.css draws (`[data-tile="<name>"]`),
/// named as its rule names it.
fn color(value: &str) -> Option<String> {
    let name = value.to_ascii_lowercase();
    let drawn = name.bytes().all(|b| b.is_ascii_lowercase())
        && LOOK.contains(&format!("[data-tile=\"{name}\"]"));
    drawn.then_some(name)
}

/// `value` as a line or a title: 1 to `most` characters, none of which
/// hides text or turns it around ([`crate::borrow::hides`], the set a name
/// is held to); never cut to fit.
fn words(value: &str, most: usize) -> Option<String> {
    let fits =
        (1..=most).contains(&value.chars().count()) && !value.chars().any(crate::borrow::hides);
    fits.then(|| value.to_owned())
}

/// What a text, `bytes` as its lender's file or its program says it, says:
/// nothing past [`TEXT_MOST`] or not UTF-8; a byte-order mark before its
/// first key passed over, as Windows PowerShell 5.1 writes one (security
/// read N3); then a `key value` a line, its key before the first space or
/// tab, a blank line and a `#` one passed over ([`of`]).
fn text(bytes: &[u8]) -> Option<Says> {
    let text = std::str::from_utf8(bytes).ok();
    let text = text.filter(|_| bytes.len() <= TEXT_MOST);
    tracing::debug!(target: "lend", bytes = bytes.len(), text = text.is_some(), "tile: a text, or none of it: past 1 KiB, or not UTF-8");
    let lines = text?.trim_start_matches('\u{feff}').lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    let said = lines.map(|line| line.split_once([' ', '\t']).unwrap_or((line, "")));
    Some(of(said))
}

/// The tile a text makes ([`text`], [`Says::tile`]).
pub fn read(bytes: &[u8]) -> Option<Tile> {
    text(bytes)?.tile()
}

/// A tile as another computer's answer carries it, read `from` it as this
/// computer reads its own ([`of`]), whatever that computer is or says: a
/// key that isn't one is left out and the rest kept, and a tile that is no
/// object is none, never a refusal of the answer it came in.
pub(crate) fn lenient<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Tile>, D::Error> {
    let said = serde_json::Value::deserialize(from)?;
    let said = said.as_object().into_iter().flatten();
    let said = said.filter_map(|(key, value)| Some((key.as_str(), value.as_str()?)));
    Ok(of(said).tile())
}

/// The tile a lend wears, key by key, its lender's word first (the
/// operator's call on SN9 of svrn-docs
/// rings/current/TILE_LOOKS_SMALL_SECURITY_REVIEW.md): each key its
/// lender's `file` says is the file's, none where the file says one svrngs
/// can't draw, never its program's then; each key the file doesn't say is
/// its `program`'s. Each key's branch traced.
fn worn(file: Option<Says>, program: Option<Tile>) -> Option<Tile> {
    let (file, program) = (file.unwrap_or_default(), program.unwrap_or_default());
    let key = |key: &str, file: Option<Option<String>>, program: Option<String>| {
        let by = file.as_ref().map_or("its program", |_| "its lender's file");
        tracing::debug!(target: "lend", key, by, "tile: a key its lender's file says is the file's, none among them; one it doesn't say, its program's");
        file.unwrap_or(program)
    };
    let color = key("color", file.color, program.color);
    let line = key("line", file.line, program.line);
    let title = key("title", file.title, program.title);
    Some(Tile { color, line, title }).filter(|tile| *tile != Tile::default())
}

/// What the lender of the lend `name` says in its file
/// ([`lend::tile_path`]): read only when it is a plain file, so a FIFO or a
/// device there never holds a listing (the security read, L3), and never
/// past one byte more than [`TEXT_MOST`], so [`text`] still knows one too
/// long.
fn kept(dir: &Path, name: &LendName) -> Option<Vec<u8>> {
    let (path, mut bytes) = (lend::tile_path(dir, name), Vec::new());
    let plain = std::fs::metadata(&path).is_ok_and(|kept| kept.is_file());
    let opened = plain.then(|| std::fs::File::open(&path));
    let read = opened.map(|file| file?.take(TEXT_MOST as u64 + 1).read_to_end(&mut bytes));
    tracing::debug!(target: "lend", lend = %name, plain, ?read, "tile: its lender's file, or why none: none there, not a plain file, or unreadable");
    read?.ok().map(|_| bytes)
}

/// The tile the lender of the lend `name` says in its file, its program
/// unasked: what its row on their home page renames ([`retitle`]).
pub(crate) fn filed(dir: &Path, name: &LendName) -> Option<Tile> {
    kept(dir, name).and_then(|bytes| read(&bytes))
}

/// Each declared lend of `offered` wears its tile ([`worn`]): its lender's
/// file over what its program says, each program asked at once, for at
/// most [`ANSWER_WAIT`]. Called only by a route that draws tiles, on the
/// lends it lists, after its own filter of what its asker may see (the
/// security read, L5), so a program is never asked for an asker who
/// can't see it, nor for a list that draws none.
pub(crate) async fn wear(door: &Door, offered: impl IntoIterator<Item = &mut Offered>) {
    let each = offered.into_iter().filter(|o| o.group.is_none()).map(|o| async move {
        let asked = tokio::time::timeout(ANSWER_WAIT, said(door, o)).await;
        let program = asked.unwrap_or(Err("it didn't answer in time"));
        tracing::debug!(target: "lend", lend = %o.name, why = program.as_ref().err(), "tile: what its program says, or why none");
        let file = kept(&door.data_dir, &o.name).and_then(|bytes| text(&bytes));
        o.tile = worn(file, program.ok().and_then(|bytes| read(&bytes)));
    });
    n0_future::join_all(each).await;
}

/// What the program answering for `offered` says of its look, asked as
/// nobody: a `GET /.well-known/svrngs-tile` with a `Host` alone, naming
/// the address its approval names (the security read, N5), and no
/// `x-svrngs-` header, so it learns nothing of who is looking. Its
/// connection is checked as any use of the lend is ([`send_to`],
/// [`bound::bound`]), so a held lend's program is never asked; a redirect
/// isn't followed; only a 200 `text/plain` answer is read, and never past
/// [`TEXT_MOST`]. A raw port's program, and one not running, isn't asked.
async fn said(door: &Door, offered: &Offered) -> Result<Bytes, &'static str> {
    let lend = lend::read(&door.data_dir, &offered.name).ok().flatten();
    let lend = lend.filter(|_| offered.raw.is_none() && offered.answering == Some(true));
    let lend = lend.ok_or("not asked: none declared, a raw port's, or not running")?;
    let at = bound::reached(&lend).map_err(|_| "no address approved")?;
    let asked = Request::get("/.well-known/svrngs-tile").header(header::HOST, at.to_string());
    let asked = asked.body(Body::empty()).map_err(|_| "unasked")?;
    let answer = send_to((door, &lend), asked).await;
    let answer = answer.map_err(|_| "held, or it didn't answer")?;
    let kind = answer.headers().get(header::CONTENT_TYPE).map(essence);
    tracing::debug!(target: "lend", lend = %lend.name, status = %answer.status(), ?kind, "tile: its program answered");
    if answer.status() != StatusCode::OK || kind.as_deref() != Some("text/plain") {
        return Err("not a 200 text/plain answer");
    }
    let body = Limited::new(answer.into_body(), TEXT_MOST).collect().await;
    Ok(body.map_err(|_| "past 1 KiB, or cut short")?.to_bytes())
}

/// A rename its lender asked for that svrngs didn't make, said on the
/// lend's row (home.rs `change`): what to change in the title, or why its
/// file can't be renamed from the page; or why the lend can't be changed
/// now, said as for any change to it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Unrenamed {
    #[error("A name in your groups’ lists is at most 32 characters. Shorten it, then Rename.")]
    Long,
    #[error("A name in your groups’ lists can’t hold a line break, a joined emoji, or a character that hides or turns text around. Take it out, then Rename.")]
    Unshown,
    #[error("{} isn’t a file of text svrngs can read, so renaming it here would lose what it says. Change the title in it yourself, or remove it, then Rename.", .0.display())]
    Unread(PathBuf),
    #[error(transparent)]
    Lend(#[from] lend::LendError),
}

/// The lend `name` renamed by its lender, on its row on their home page
/// (home.rs `change`), under the lend's lock, so a Stop or another change
/// never meets it halfway ([`lend::lock_lend`]). `title`, trimmed, is held
/// to what a title may be ([`words`], as [`of`] reads one) and refused in
/// words that say what to change, never written to be dropped; then said in
/// its file's `title` line, every other line kept as it was, a script's
/// among them. An empty one takes the `title` line away, so its cell says
/// what it did before it was renamed ([`worn`]). A file that [`written`]
/// can't keep is refused, never replaced; a lend this computer doesn't
/// declare is `Ok(false)`, nothing written.
pub(crate) fn retitle(dir: &Path, name: &LendName, title: &str) -> Result<bool, Unrenamed> {
    let title = title.trim();
    let said = match (title.is_empty(), words(title, 32)) {
        (true, _) => None,
        (false, Some(title)) => Some(title),
        (false, None) if title.chars().count() > 32 => return Err(Unrenamed::Long),
        (false, None) => return Err(Unrenamed::Unshown),
    };
    tracing::debug!(target: "lend", lend = %name, ?said, "tile: its lender renames it, or takes its title away (none)");
    let _held = lend::lock_lend(dir, name, true)?;
    if lend::read(dir, name)?.is_none() {
        tracing::debug!(target: "lend", lend = %name, "tile: not renamed, as this computer declares no lend by that name");
        return Ok(false);
    }
    let path = lend::tile_path(dir, name);
    let had = written(&path)?;
    let titled = |line: &&str| line.trim().split([' ', '\t']).next() == Some("title");
    let lines = had.trim_start_matches('\u{feff}').lines();
    let kept = lines.filter(|line| !titled(line));
    let mut text: String = kept.map(|line| format!("{line}\n")).collect();
    text.extend(said.map(|title| format!("title {title}\n")));
    let folder = path.parent().unwrap_or(dir);
    let made = std::fs::create_dir_all(folder).map_err(|e| (folder.to_owned(), e));
    let wrote = made.and_then(|()| crate::declared::write_whole(&path, text.as_bytes()));
    wrote.map_err(|(path, source)| lend::LendError::Unwritable { path, source })?;
    Ok(true)
}

/// What the tile's file at `path` says, for [`retitle`] to keep: nothing
/// where there is none yet. Refused where what is there isn't a plain file,
/// so a symlink or a FIFO a script keeps there is never replaced by one
/// (`write_whole` renames over it), or isn't UTF-8 of at most
/// [`TEXT_MOST`] bytes, so no text its lender wrote is lost to a rename.
fn written(path: &Path) -> Result<String, Unrenamed> {
    let plain = match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(target: "lend", path = %path.display(), "tile: no file yet, so a rename starts one");
            return Ok(String::new());
        }
        found => found.is_ok_and(|kept| kept.is_file()),
    };
    let mut bytes = Vec::new();
    let read = plain.then(|| {
        let file = std::fs::File::open(path)?;
        file.take(TEXT_MOST as u64 + 1).read_to_end(&mut bytes)
    });
    let read = read.and_then(Result::ok);
    let text = read.and_then(|_| String::from_utf8(bytes).ok());
    let text = text.filter(|text| text.len() <= TEXT_MOST);
    tracing::debug!(target: "lend", path = %path.display(), plain, text = text.is_some(), "tile: its file, kept by a rename; or refused: not a plain file, unreadable, not UTF-8, or past 1 KiB");
    text.ok_or_else(|| Unrenamed::Unread(path.to_owned()))
}

#[cfg(test)]
mod tests;
