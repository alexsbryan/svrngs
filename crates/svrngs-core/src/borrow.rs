// SPDX-License-Identifier: AGPL-3.0-or-later
//! A borrow link (svrn-docs LENDING_CLUB_BORROW.md): its token, the lend it opens, the library's and the group's
//! names, read alike by computer and phone.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::link::Token;
use crate::pass::Label;

/// A borrow link's prefix, before its token.
pub const PREFIX: &str = "svrngs://borrow/";

/// Whether `words` are a typed name ([`crate::Name::parse`]) with no character that hides or reverses text, which
/// could make names read alike.
pub fn said(words: &str) -> bool {
    let hides = |c| matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let hides = |c: char| c.is_control() || hides(c);
    crate::Name::parse(words).is_ok() && !words.chars().any(hides)
}

/// A borrow link, as made and as read back; its lend's name is a header name ([`crate::header_name`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub token: Token,
    pub lend: String,
    pub from: String,
    pub to: String,
}

impl Link {
    pub fn encode(&self) -> String {
        let said = |w: &str| form_urlencoded::byte_serialize(w.as_bytes()).collect::<String>();
        let (lend, from, to) = (said(&self.lend), said(&self.from), said(&self.to));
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
        let token = Token::decode(token)?;
        if !crate::header_name(lend) {
            tracing::debug!(target: "borrow", lend, "borrow: refused — a link naming no lend's name");
            return None;
        }
        tracing::debug!(target: "borrow", lend, "borrow: a link read");
        let (lend, from, to) = (lend.to_string(), from.to_string(), to.to_string());
        Some(Self {
            token,
            lend,
            from,
            to,
        })
    }

    /// The label of the lend this link opens, as its library's door names it.
    pub fn label(&self) -> Label {
        Label::of(self.token.issuer.as_bytes(), &self.lend)
    }
}
