// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-transport/src/identity.rs@e1a43bcd2
//! The device key: a 32-byte Ed25519 seed at `<data_dir>/identity`, also its iroh key. Unreadable or unwritable
//! refuses, never a silent new key (ARCH 6).

use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use svrngs_node::actor_of;

/// File name under the data dir: what a refusal names, so called what a person may read (DESIGN §1 keeps node and key
/// from them).
pub const NODE_KEY_FILE: &str = "identity";

fn load_key(path: &Path) -> std::io::Result<Option<SigningKey>> {
    match fs::read(path) {
        Ok(bytes) => {
            let seed: [u8; 32] = bytes.as_slice().try_into().map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("it is {} bytes long, not 32", bytes.len()),
                )
            })?;
            Ok(Some(SigningKey::from_bytes(&seed)))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Why this computer has no key to run as.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("cannot read {path}, which says who this computer is in its groups: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot save {path}, which says who this computer is in its groups: {source}")]
    Unsaved {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// This computer's key from `<data_dir>/identity`, or a fresh one written there first if absent. An unreadable file or
/// unwritable fresh key refuses.
#[expect(clippy::disallowed_methods, reason = "draws a device key")]
pub fn load_or_generate_node_key(data_dir: &Path) -> Result<SigningKey, KeyError> {
    let path = data_dir.join(NODE_KEY_FILE);
    match load_key(&path) {
        Ok(Some(key)) => {
            tracing::debug!(
                target: "identity",
                node_pubkey = %actor_of(&key),
                "node_key: loaded the persisted key"
            );
            Ok(key)
        }
        Ok(None) => {
            let mut seed = [0u8; 32];
            // getrandom failing is catastrophic enough that an
            // expect matches NodeId::generate's posture.
            getrandom::fill(&mut seed)
                .unwrap_or_else(|e| panic!("failed to generate node key entropy: {e}"));
            let fresh = SigningKey::from_bytes(&seed);
            let saved = svrngs_node::declared::write_secret(&path, &fresh.to_bytes());
            saved.map_err(|(_, source)| {
                tracing::debug!(
                    target: "identity",
                    error = %source,
                    "node_key: refused — a fresh key that cannot be kept is not this computer's"
                );
                KeyError::Unsaved { path, source }
            })?;
            tracing::info!(
                node_pubkey = %actor_of(&fresh),
                "node_key: generated + persisted identity key (first boot)"
            );
            Ok(fresh)
        }
        Err(source) => {
            tracing::debug!(
                target: "identity",
                error = %source,
                "node_key: refused — the persisted key cannot be read, and no new one is made"
            );
            Err(KeyError::Unreadable { path, source })
        }
    }
}

#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
