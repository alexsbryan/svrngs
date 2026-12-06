// SPDX-License-Identifier: AGPL-3.0-or-later
//! An app's signature by its computer's key over `"svrngs-app:" || app || ":" || bytes` (DESIGN §3; ON_AIR.md §4.2),
//! checked by Ed25519 alone.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{sign_message, verify_hex, SigningKey};

/// An app's name, as it is signed under: 1 to 64 of `a`-`z`, `0`-`9` and
/// `-`. Parsed once, where it arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App(String);
crate::text_newtype!(App);

/// Why some text is not an [`App`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not an app's name: 1 to 64 of a-z, 0-9 and -")]
pub struct NotAnApp;

impl App {
    pub fn parse(raw: &str) -> Result<Self, NotAnApp> {
        let closed = (raw.bytes()).all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
        ((1..=64).contains(&raw.len()) && closed)
            .then(|| Self(raw.into()))
            .ok_or(NotAnApp)
    }

    /// What is signed for this app over `bytes`:
    /// `"svrngs-app:" || app || ":" || bytes`.
    pub fn message(&self, bytes: &[u8]) -> Vec<u8> {
        [crate::sig::APP_DOMAIN, self.0.as_bytes(), b":", bytes].concat()
    }

    /// `key`'s signature over `bytes` for this app, in hex.
    pub fn sign(&self, key: &SigningKey, bytes: &[u8]) -> String {
        sign_message(key, &self.message(bytes))
    }

    /// Whether `sig` is `key`'s, as the record spells an actor, over
    /// `bytes` for this app.
    pub fn check(&self, key: &str, bytes: &[u8], sig: &str) -> bool {
        verify_hex(key, &self.message(bytes), sig)
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
