// SPDX-License-Identifier: AGPL-3.0-or-later
//! A borrow link, the key a group borrows one lend by (LENDING_CLUB_BORROW.md): the library lists the key's public
//! half, keeps no secret, takes no link.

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

/// Whether `words` are a typed name ([`svrngs_core::Name::parse`]) with no character that hides or reverses text, which
/// could make names read alike.
pub fn said(words: &str) -> bool {
    let hides = |c| matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let hides = |c: char| c.is_control() || hides(c);
    svrngs_core::Name::parse(words).is_ok() && !words.chars().any(hides)
}

impl Borrow {
    pub fn encode(&self) -> String {
        let said = |w: &str| form_urlencoded::byte_serialize(w.as_bytes()).collect::<String>();
        let (lend, from, to) = (said(self.lend.as_str()), said(&self.from), said(&self.to));
        let token = self.token.encode();
        format!("{PREFIX}{token}?lend={lend}&from={from}&to={to}")
    }

    /// The link [`Self::encode`] wrote, or `None`: another kind, cut short, or not naming a lend, a library and a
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

/// The words for a key's limit reached: one sentence, said at the library's door and, in the link's names, on the
/// member's computer.
pub fn said_busy(from: &str, to: &str, lend: &LendName) -> String {
    format!("Everyone {from} lets {to} have at once is using {lend}. Try again in a moment.")
}

/// The words for a pass the library refused while listing the link's key: most often the two clocks apart. Said on the
/// member's computer.
pub fn said_unvouched(from: &str, to: &str, lend: &LendName) -> String {
    format!("{from} did not take this computer's ask for {lend}, though it still lends it to {to}. Check that this computer sets its date and time automatically, then try again. If it goes on, tell {from}.")
}

/// Draws the link for `to` to borrow `name` from this computer, its key listed on that lend alone; refused if unlent,
/// not a page, or `to` already listed.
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

/// Where a member's computer keeps each pasted borrow link, one file per lend label, readable by its person alone, in
/// no group's record.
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

    /// Where this link is marked stopped: a file named by its key's public half, so a new link for that lend isn't
    /// stopped and the same link again is.
    fn mark(&self, root: &Path) -> std::path::PathBuf {
        root.join(KEPT)
            .join(format!("stopped-{}", crate::actor_of(&self.token.key())))
    }

    /// Whether this link's library stopped it, as [`Self::stop`] marked
    /// on the computer whose data is `root`, so it is asked under no more.
    pub fn stopped(&self, root: &Path) -> bool {
        self.mark(root).exists()
    }

    /// Marks this link stopped: its library refused a pass its key just signed. The library keeps nothing of a key it
    /// took away; this computer has the names.
    pub(crate) fn stop(&self, root: &Path) -> std::io::Result<()> {
        crate::declared::write_secret(&self.mark(root), b"").map_err(|(_, e)| e)
    }

    /// What a member is told of a link its library no longer takes; the names are the link's own, unvouched by the
    /// refusal, so said as what it claims.
    pub fn said_stopped(&self) -> String {
        let (from, to) = (&self.from, &self.to);
        format!("The library this link names, “{from}”, does not take it for “{to}”: it was stopped, or never lent. Ask them for a new link.")
    }
}

/// Keeps `link` by its lend's label; true if not kept already. The same link again changes nothing; a new link for that
/// lend replaces the old.
pub fn keep(root: &Path, link: &Borrow) -> std::io::Result<bool> {
    let (path, text) = (root.join(KEPT).join(link.label().as_str()), link.encode());
    let new = std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str());
    if new {
        crate::declared::write_secret(&path, text.as_bytes()).map_err(|(_, e)| e)?;
    }
    tracing::debug!(target: "borrow", lend = %link.lend, label = %link.label(), new, "borrow: a pasted link kept on this computer, or kept already");
    Ok(new)
}

/// The link kept for lend `label`: none where none was pasted, and a fault where the kept file does not read back as
/// that lend's link.
pub(crate) fn kept(root: &Path, label: &Label) -> std::io::Result<Option<Borrow>> {
    let text = match std::fs::read_to_string(root.join(KEPT).join(label.as_str())) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        text => text?,
    };
    let odd = || std::io::Error::other("not this lend's borrow link");
    let link = Borrow::parse(&text).filter(|b| b.label() == *label);
    link.map(Some).ok_or_else(odd)
}

/// Removes the link kept for `label`, its stopped mark first; true if one was kept. Its library is told nothing;
/// pasting it again keeps it as any.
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

/// Every link kept here by its lend's label: empty where none was pasted, and the first unreadable file's fault
/// ([`kept`]), never a list missing it.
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
        // A short address is looked up by the home page, which says what it opens, or, ended, the groups held here.
        (None, None)
            if raw
                .rsplit_once('/')
                .is_some_and(|(_, p)| crate::publication::issued_phrase(p.trim())) =>
        {
            return Err(Some("That’s a short address. Run `svrngs open` and paste it under “Join a group from a link”.".into()));
        }
        (None, None) => return Link::parse(raw).ok_or(None),
    };
    tracing::debug!(target: "borrow", why, "borrow: refused — a link of another kind given to join");
    Err(Some(format!("{why} It does not join a group.")))
}

#[cfg(test)]
#[path = "borrow_tests.rs"]
mod tests;
