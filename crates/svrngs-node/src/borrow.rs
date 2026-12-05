// SPDX-License-Identifier: AGPL-3.0-or-later
//! A borrow link (svrn-docs rings/current/LENDING_CLUB_BORROW.md, "The
//! model"): the key a group borrows one lend by. The library draws a link
//! as it draws any ([`crate::invite::draw`]), lists the key the link's
//! secret derives ([`Token::key`]) on that one lend under the name its
//! librarian typed ([`lend::trust`]), and keeps nothing of the secret:
//! the lend's list holds the key's public half, as it holds any key's. No
//! route takes the link at the library; whoever holds it signs passes
//! with its key.
//!
//! `svrngs://borrow/<token>?lend=&from=&to=` says what it is, and carries
//! the lend's label, the library's name and the group's, so the
//! borrower's computer asks nobody what it is for. A member's computer
//! keeps a pasted link ([`keep`]) and its origin opens the lend with it
//! (`crate::origin`'s `Serving::Borrowed`).

use std::path::Path;

use crate::iroh::Contact;
use crate::lend::{self, LendError, LendName, Trusting};
use svrngs_core::link::{Link, Token};
use svrngs_core::pass::Label;

/// A borrow link's prefix, before its token.
pub const PREFIX: &str = "svrngs://borrow/";

/// A borrow link, as made and as read back: its token, the lend it
/// opens, and the names the librarian typed, the library's and the group's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Borrow {
    pub token: Token,
    pub lend: LendName,
    pub from: String,
    pub to: String,
}

/// Whether `words` are a name a person typed, as a name is anywhere here
/// ([`svrngs_core::Name::parse`]: something, at most 64 bytes, and no
/// control character, which would break the line it is said on), with no
/// character that [`hides`] text.
pub fn said(words: &str) -> bool {
    svrngs_core::Name::parse(words).is_ok() && !words.chars().any(hides)
}

/// Whether `c` hides text or turns it around, which could make one name
/// read as another, or say what a person never sees but a program reading
/// the page does. One set, so whatever is held to it is held to the same.
/// U+FE0F, which makes ❤ an emoji, is none of these; U+200D, the joiner,
/// is, so an emoji joined of several is refused.
pub(crate) fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            // A line or paragraph separator, which breaks the line it is said on.
            '\u{2028}' | '\u{2029}'
            // A mark that turns what is around it: ALM, LRM and RLM, an embedding or override, an isolate.
            | '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            // Drawn as nothing: zero-width ones and the BOM; a soft hyphen; the combining grapheme joiner; the
            // Mongolian vowel separator; invisible operators and deprecated format controls; interlinear
            // annotation marks; tags; and blank letters, the Hangul fillers and the blank Braille pattern.
            | '\u{200b}'..='\u{200d}' | '\u{2060}'..='\u{2065}' | '\u{feff}' | '\u{ad}' | '\u{34f}' | '\u{180e}'
            | '\u{206a}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}'
            | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' | '\u{2800}'
            // Drawn as nothing too: variation selectors but U+FE0F, the Mongolian free variation
            // selectors, the musical format controls and the Khmer inherent vowels.
            | '\u{fe00}'..='\u{fe0e}' | '\u{e0100}'..='\u{e01ef}' | '\u{180b}'..='\u{180d}' | '\u{180f}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{17b4}' | '\u{17b5}'
        )
}

impl Borrow {
    pub fn encode(&self) -> String {
        let said = |w: &str| form_urlencoded::byte_serialize(w.as_bytes()).collect::<String>();
        let (lend, from, to) = (said(self.lend.as_str()), said(&self.from), said(&self.to));
        let token = self.token.encode();
        format!("{PREFIX}{token}?lend={lend}&from={from}&to={to}")
    }

    /// The link [`Self::encode`] wrote, or `None`: another kind of link,
    /// one cut short, or one naming other than a lend, a library and a
    /// group, in that order.
    pub fn parse(raw: &str) -> Option<Self> {
        let (token, query) = raw.trim().strip_prefix(PREFIX)?.split_once('?')?;
        let named: Vec<_> = form_urlencoded::parse(query.as_bytes()).collect();
        let named: Vec<(&str, &str)> = named.iter().map(|(k, v)| (&**k, &**v)).collect();
        let (lend, from, to) = match named[..] {
            [("lend", l), ("from", f), ("to", t)] if said(f) && said(t) => (l, f, t),
            _ => {
                tracing::debug!(target: "borrow", "borrow: refused — a link naming other than a lend, a library and a group");
                return None;
            }
        };
        let (token, lend) = (Token::decode(token)?, LendName::parse(lend).ok()?);
        tracing::debug!(target: "borrow", %lend, "borrow: a link read");
        let (from, to) = (from.to_string(), to.to_string());
        Some(Self {
            token,
            lend,
            from,
            to,
        })
    }
}

/// The words for a key's limit reached, `from` the library, `to` the
/// group: one sentence, said at the library's door and, in the link's
/// names, on the member's computer.
pub fn said_busy(from: &str, to: &str, lend: &LendName) -> String {
    format!("Everyone {from} lets {to} have at once is using {lend}. Try again in a moment.")
}

/// The words for a pass the library `from` refused while it lists the
/// key the link for `to` carries: most often the two computers' clocks
/// apart. Said on the member's computer, in the link's names.
pub fn said_unvouched(from: &str, to: &str, lend: &LendName) -> String {
    format!("{from} did not take this computer's ask for {lend}, though it still lends it to {to}. Check that this computer sets its date and time automatically, then try again. If it goes on, tell {from}.")
}

/// The link for `to` to borrow `name` from `from`, this computer, at
/// `issuer` and `relays`: drawn, and its key listed on that lend alone in
/// `to`'s name. The lend's refusal when it lists nothing new: unlent here,
/// not a page, or a key in `to`'s name listed already.
pub fn lend_to(
    data_dir: &std::path::Path,
    (issuer, relays): (crate::iroh::PublicKey, Vec<svrngs_core::relay::Url>),
    name: &LendName,
    to: String,
    from: String,
) -> Result<Result<Borrow, Trusting>, LendError> {
    let token = crate::invite::draw(issuer, relays.into_iter().take(2).collect());
    let key = lend::Signer::parse(&crate::actor_of(&token.key()))?;
    let found = lend::trust(data_dir, name, key, to.clone())?;
    tracing::debug!(target: "borrow", lend = %name, ?found, "borrow: a link made, or why not");
    let lend = name.clone();
    let made = Borrow {
        token,
        lend,
        from,
        to,
    };
    Ok(Some(made).filter(|_| found == Trusting::Added).ok_or(found))
}

/// Where a member's computer keeps each borrow link pasted on it, one
/// file a lend's label: the link whole, readable by this computer's
/// person alone ([`crate::declared::write_secret`]), in no group's record.
const KEPT: &str = "borrowed";

impl Borrow {
    /// The label of the lend this link opens, as its library's door names it.
    pub fn label(&self) -> Label {
        Label::of(self.token.issuer.as_bytes(), self.lend.as_str())
    }

    /// The library, dialled by its key at the relays the link carries.
    pub(crate) fn lender(&self) -> Contact {
        let meets = svrngs_core::relay::Meeting::of(self.token.relays.clone(), &[], &[]);
        Contact::named(crate::join::key(&self.token), &meets, None)
    }

    /// Where the computer whose data is `root` marks this link stopped:
    /// a file named by the public half of its key, so a new link for that
    /// lend is not, and the same link pasted again still is.
    fn mark(&self, root: &Path) -> std::path::PathBuf {
        root.join(KEPT)
            .join(format!("stopped-{}", crate::actor_of(&self.token.key())))
    }

    /// Whether this link's library stopped it, as [`Self::stop`] marked
    /// on the computer whose data is `root`, so it is asked under no more.
    pub fn stopped(&self, root: &Path) -> bool {
        self.mark(root).exists()
    }

    /// This link marked stopped on the computer whose data is `root`: its
    /// library refused a pass its key had just signed. The library's door
    /// keeps nothing of a key it took away; this computer knows the names.
    pub(crate) fn stop(&self, root: &Path) -> std::io::Result<()> {
        crate::declared::write_secret(&self.mark(root), b"").map_err(|(_, e)| e)
    }

    /// What a member is told of a link its library no longer takes. The
    /// names are the link's own, which the library's refusal does not
    /// vouch for: said as what the link claims.
    pub fn said_stopped(&self) -> String {
        let (from, to) = (&self.from, &self.to);
        format!("The library this link names, “{from}”, does not take it for “{to}”: it was stopped, or never lent. Ask them for a new link.")
    }
}

/// `link` kept on the computer whose data is `root`, by the label of the
/// lend it opens: whether it was not kept already. The same link again
/// changes nothing; a new link for that lend takes the old one's place.
pub fn keep(root: &Path, link: &Borrow) -> std::io::Result<bool> {
    let (path, text) = (root.join(KEPT).join(link.label().as_str()), link.encode());
    let new = std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str());
    if new {
        crate::declared::write_secret(&path, text.as_bytes()).map_err(|(_, e)| e)?;
    }
    tracing::debug!(target: "borrow", lend = %link.lend, label = %link.label(), new, "borrow: a pasted link kept on this computer, or kept already");
    Ok(new)
}

/// The link kept on the computer whose data is `root` for the lend
/// `label`: none where none was pasted, and the fault where the file kept
/// there does not read back as that lend's link.
pub(crate) fn kept(root: &Path, label: &Label) -> std::io::Result<Option<Borrow>> {
    let text = match std::fs::read_to_string(root.join(KEPT).join(label.as_str())) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        text => text?,
    };
    let odd = || std::io::Error::other("not this lend's borrow link");
    let link = Borrow::parse(&text).filter(|b| b.label() == *label);
    link.map(Some).ok_or_else(odd)
}

/// The link kept for the lend `label` taken off the computer whose data is
/// `root`, its stopped mark first: whether one was kept. Nothing is told
/// to its library, and the same link pasted again is kept as any is.
pub fn remove(root: &Path, label: &Label) -> std::io::Result<bool> {
    let gone = |path: std::path::PathBuf| match std::fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    };
    let link = kept(root, label)?;
    if let Some(link) = &link {
        gone(link.mark(root))?;
        gone(root.join(KEPT).join(label.as_str()))?;
    }
    tracing::debug!(target: "borrow", %label, kept = link.is_some(), "borrow: a kept link removed from this computer, or none was kept");
    Ok(link.is_some())
}

/// Every link kept on the computer whose data is `root`, by its lend's
/// label: none where none was pasted, and the fault of the first kept
/// file that does not read back ([`kept`]), never a list missing it.
pub fn all(root: &Path) -> std::io::Result<Vec<Borrow>> {
    let files = match std::fs::read_dir(root.join(KEPT)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    // A stopped mark's name or a partial write's is no label.
    let label = |f: std::fs::DirEntry| Label::parse(&f.file_name().to_string_lossy());
    let labels = files.filter_map(|f| f.map(label).transpose());
    labels
        .filter_map(|l| l.and_then(|l| kept(root, &l)).transpose())
        .collect()
}

/// The group's link in `raw`, for joining; else the words for a link of
/// another kind, a borrow link or a guest's, and `None` for no whole link.
pub fn joining(raw: &str) -> Result<Link, Option<String>> {
    let visit = Link::parse(&raw.replacen("#visit=", "#", 1)).filter(|_| raw.contains("#visit="));
    let why = match (Borrow::parse(raw), visit) {
        (Some(Borrow { lend, from, to, .. }), _) => {
            format!("That link says it lends {lend} to “{to}” from “{from}”.")
        }
        (None, Some(_)) => "That link is for a visit: open it in a browser.".into(),
        (None, None) => return Link::parse(raw).ok_or(None),
    };
    tracing::debug!(target: "borrow", why, "borrow: refused — a link of another kind given to join");
    Err(Some(format!("{why} It does not join a group.")))
}

#[cfg(test)]
#[path = "borrow_tests.rs"]
mod tests;
