// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's tile: how its cell looks in its group's index (DESIGN §3, "the
//! index"; canon can-914cfff6861b), as data and never code. A color, by a
//! name of the set look.css draws, as a stripe on the cell's edge; a line
//! of at most 40 characters, quoted under its name; and a title of at most
//! 32, said in place of the lend's name, svrngs still saying whose. No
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
/// (the next commit's `worn`); a tile itself is only what is kept
/// ([`Says::tile`]).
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

#[cfg(test)]
mod tests;
