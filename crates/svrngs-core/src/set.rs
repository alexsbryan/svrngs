// SPDX-License-Identifier: AGPL-3.0-or-later
//! A device's signed change set for an app database (APP_STATE.md §4); its site is derived from group, app, key and
//! nonce, never claimed. Pure.

use alloc::string::String;
use alloc::vec::Vec;

use crate::sig::{PREPARED_DOMAIN, SCHEMA_DOMAIN, SET_DOMAIN, SITE_DOMAIN};
use crate::{field, sign_message, ContentHash, SigningKey};

/// What a device makes with each database it keeps, so the database's site
/// is its own ([`site`]).
pub type Nonce = [u8; 16];

/// A database's site, as cr-sqlite names the writes made there.
pub type Site = [u8; 16];

/// A set's place, all signed: group, app, device key, its database's nonce, its seq (cr-sqlite `db_version`), and its
/// `schema.sql` hash ([`schema`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At<'a> {
    pub group: &'a str,
    pub app: &'a str,
    pub device: &'a str,
    pub nonce: &'a Nonce,
    pub seq: u64,
    pub schema: &'a [u8; 32],
}

impl At<'_> {
    /// What is signed: the domain, then each part, the variable ones
    /// framed, and last the hash of the set's changes ([`changes`]).
    pub fn message(&self, changes: &[u8; 32]) -> Vec<u8> {
        let mut msg = SET_DOMAIN.to_vec();
        for part in [self.group, self.app, self.device] {
            field(&mut msg, part.as_bytes());
        }
        msg.extend_from_slice(self.nonce);
        msg.extend_from_slice(&self.seq.to_be_bytes());
        msg.extend_from_slice(self.schema);
        msg.extend_from_slice(changes);
        msg
    }

    /// `key`'s signature over the set and its `changes`' hash, in hex: the
    /// set's own device's, where `device` is `key`'s.
    pub fn sign(&self, key: &SigningKey, changes: &[u8; 32]) -> String {
        sign_message(key, &self.message(changes))
    }
}

/// The site of the database `device` made with `nonce` for `app` in
/// `group`: the first 16 bytes of their hash.
pub fn site(group: &str, app: &str, device: &str, nonce: &Nonce) -> Site {
    let mut bytes = SITE_DOMAIN.to_vec();
    for part in [group.as_bytes(), app.as_bytes(), device.as_bytes(), nonce] {
        field(&mut bytes, part);
    }
    let hash = ContentHash::of(&bytes);
    hash.as_bytes()[..16].try_into().expect("a hash is longer")
}

/// What a computer preparing a phone's write to `app` in `group` signs (APP_STATE.md §4), so the phone takes changes
/// from the group, never the page.
pub fn prepared(group: &str, app: &str, text: &str) -> Vec<u8> {
    let mut msg = PREPARED_DOMAIN.to_vec();
    for part in [group, app, text] {
        field(&mut msg, part.as_bytes());
    }
    msg
}

/// The hash of a set's changes, as its head signs them.
pub fn changes(bytes: &[u8]) -> [u8; 32] {
    *ContentHash::of(bytes).as_bytes()
}

/// The hash of a `schema.sql`'s text, as each set written under it carries it.
pub fn schema(text: &str) -> [u8; 32] {
    *ContentHash::of(&[SCHEMA_DOMAIN, text.as_bytes()].concat()).as_bytes()
}

#[cfg(test)]
#[path = "set_tests.rs"]
mod tests;
