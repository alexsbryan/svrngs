// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai mesh-join-vocab/src/deep_link.rs@e1a43bcd2
//! A group's link: one short opaque base64url [`Token`] (issuer key, secret, relay) as `svrngs://join/` or `<origin>#`.
//! Parsed here; no iroh, no dial.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ed25519_dalek::{SigningKey, VerifyingKey as PublicKey};
use url::Url as RelayUrl;

/// The client's link's prefix, before the token.
pub const CLIENT_PREFIX: &str = "svrngs://join/";

/// The words DESIGN §1 keeps from people. The command's `mint` draws a
/// link's secret again while its token spells one, in any case.
pub const KEPT_WORDS: [&str; 7] = ["ring", "member", "key", "sync", "journal", "node", "relay"];

/// BLAKE3 `derive_key` context for a link's signing key from its secret.
const LINK_KEY_CONTEXT: &str = "svrngs 2026-10-04 link signing key from its secret";

/// A link's secret: 128 bits.
pub const SECRET_LEN: usize = 16;

/// What a token's bytes after its format byte hold: a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The issuer's key and the secret: from an issuer that reached no
    /// relay, or, before relay-park (c), one run with address lookup.
    Bare,
    /// The issuer's key, the secret and its relay's URL.
    Relayed,
    /// The issuer's key, the secret and two group relays, home first, split by a space no URL holds unescaped (relay
    /// fallbacks); older builds refuse it.
    Met,
}

impl Format {
    /// Each format, at the number of relays it carries.
    const BY_RELAYS: [Format; 3] = [Format::Bare, Format::Relayed, Format::Met];

    const fn byte(self) -> u8 {
        match self {
            Format::Bare => 1,
            Format::Relayed => 2,
            Format::Met => 3,
        }
    }

    fn of(byte: u8) -> Option<Self> {
        (Self::BY_RELAYS.into_iter()).find(|f| f.byte() == byte)
    }
}

/// A link's one token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The issuer's computer: the one that redeems this link.
    pub issuer: PublicKey,
    /// The secret the link's signing key is derived from.
    pub secret: [u8; SECRET_LEN],
    /// The group's relays the link carries, at most two, issuer's home first ([`crate::relay::Meeting::carried`]);
    /// decoded without hosts' trailing dots.
    pub relays: Vec<RelayUrl>,
}

impl Token {
    /// The link's signing key. Its public half is the key the issuer's
    /// `Invite` names; it is in no record.
    pub fn key(&self) -> SigningKey {
        SigningKey::from_bytes(&blake3::derive_key(LINK_KEY_CONTEXT, &self.secret))
    }

    /// `format || issuer[32] || secret[16] || relays`, the first two
    /// relays apart by a space, base64url unpadded.
    pub fn encode(&self) -> String {
        let relays: Vec<String> = self
            .relays
            .iter()
            .take(2)
            .map(ToString::to_string)
            .collect();
        let format = Format::BY_RELAYS[relays.len()];
        let mut bytes = vec![format.byte()];
        bytes.extend_from_slice(self.issuer.as_bytes());
        bytes.extend_from_slice(&self.secret);
        bytes.extend_from_slice(relays.join(" ").as_bytes());
        URL_SAFE_NO_PAD.encode(bytes)
    }

    /// The token [`Self::encode`] wrote, or `None`: not base64url, an
    /// unknown format byte, cut short, a key that is no key, or a relay
    /// that is no URL.
    pub fn decode(text: &str) -> Option<Self> {
        let Ok(bytes) = URL_SAFE_NO_PAD.decode(text.trim()) else {
            tracing::debug!(target: "link", "link: refused — the token is not base64url");
            return None;
        };
        let Some(format) = bytes.first().copied().and_then(Format::of) else {
            tracing::debug!(target: "link", first = ?bytes.first(), "link: refused — no format byte this build reads");
            return None;
        };
        const FIXED: usize = 1 + 32 + SECRET_LEN;
        let rest = bytes.get(FIXED..);
        // As many relays as the format says, each read without the root's dot, as WebKit reaches it (crate::relay);
        // earlier builds carried n0's relay dotted.
        let said: Vec<&str> = match rest.map(core::str::from_utf8) {
            Some(Ok("")) => Vec::new(),
            Some(Ok(raw)) => raw.split(' ').collect(),
            _ => Vec::from([""]),
        };
        let relays: Vec<RelayUrl> = said
            .iter()
            .filter_map(|r| crate::relay::parse(r).ok())
            .collect();
        if relays.len() != said.len() || Format::BY_RELAYS.get(said.len()) != Some(&format) {
            tracing::debug!(target: "link", ?format, len = bytes.len(), relays = said.len(), "link: refused — the token is not its format's length, or a relay it carries is not a URL");
            return None;
        }
        let issuer: [u8; 32] = bytes[1..33].try_into().expect("checked above");
        let Ok(issuer) = PublicKey::from_bytes(&issuer) else {
            tracing::debug!(target: "link", "link: refused — the issuer's key is no key");
            return None;
        };
        Some(Self {
            issuer,
            secret: bytes[33..FIXED].try_into().expect("checked above"),
            relays,
        })
    }

    /// Whether the token spells a word DESIGN §1 keeps from people.
    pub fn spells_a_kept_word(&self) -> bool {
        let lower = self.encode().to_lowercase();
        KEPT_WORDS.iter().any(|w| lower.contains(w))
    }
}

/// A link's base: an http(s) address with no fragment of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin(String);

impl Origin {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let ok = (raw.starts_with("https://") || raw.starts_with("http://")) && !raw.contains('#');
        if !ok {
            tracing::debug!(target: "link", origin = raw, "link: not an origin — not http(s), or carrying a '#'");
        }
        ok.then(|| Self(raw.to_string()))
    }
}
crate::text_newtype!(Origin);

/// A parsed link: its token, and the origin it was printed on when it was
/// given in the https form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub token: Token,
    pub origin: Option<Origin>,
}

impl Link {
    /// A link in any of three forms: `svrngs://join/<token>`, `<origin>#<token>` (left of `#` read only for the
    /// origin), or the bare token.
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let (origin, token) = match (raw.strip_prefix(CLIENT_PREFIX), raw.split_once('#')) {
            (Some(token), _) => (None, token),
            (None, Some((base, token))) => (Some(Origin::parse(base)?), token),
            (None, None) => (None, raw),
        };
        let token = Token::decode(token)?;
        tracing::debug!(target: "link", https = origin.is_some(), "link: parsed");
        Some(Self { token, origin })
    }
}

/// The client's link to `token`.
pub fn client_link(token: &Token) -> String {
    format!("{CLIENT_PREFIX}{}", token.encode())
}

/// The https link to `token` on `origin`: the token in the fragment.
pub fn https_link(origin: &Origin, token: &Token) -> String {
    format!("{}#{}", origin.as_str(), token.encode())
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
