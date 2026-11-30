// SPDX-License-Identifier: AGPL-3.0-or-later
//! What `svrngs update` says when it stops, and whether that is a refusal
//! or could-not-judge: update.rs's, moved whole to a file of its own, so a
//! change to these words or verdicts is a change to this file and not to
//! the updater's.

use super::signed;

/// Why an update was not judged, or was refused. The words are a person's
/// (DESIGN §1); what is behind each is traced where it is raised.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("this computer does not know the page svrngs came from, so it cannot update: run the install line from your group’s page once")]
    NoPage,
    #[error("this computer is not one the release is built for, so nothing changed")]
    Platform,
    #[error("the page lists no svrngs for this computer, so nothing changed")]
    NotListed,
    #[error("the new svrngs does not match the page’s checksum, so nothing changed")]
    Mismatch,
    #[error("an update is running already")]
    Busy,
    /// The page has no such file, as [`super::fetch`] reads a 404.
    #[error("the page answered 404 Not Found")]
    Missing,
    #[error("No update: {0} offers a new svrngs without the svrngs release key’s signature (get/SHA256SUMS.sig), so it can’t be told from anyone’s. Whoever runs that page can add the signature from the release.")]
    Unsigned(String),
    #[error("No update: {0} offers a new svrngs whose signature (get/SHA256SUMS.sig) is not the svrngs release key’s ({1}), so it can’t be told from anyone’s. Whoever runs that page can put the release’s own signature there.")]
    BadSignature(String, signed::Refusal),
    #[error("No update: {0} offers a svrngs older than the one this computer runs, and svrngs never goes back, so nothing changed. Whoever runs that page can put the newest release there.")]
    Older(String),
    #[error("{0}")]
    CouldNotJudge(String),
    #[error("{0}")]
    Refused(String),
}

impl UpdateError {
    /// Whether the update ran and refused, rather than being unable to
    /// judge the page (the command's exit 1, against exit 3).
    pub fn judged(&self) -> bool {
        matches!(
            self,
            Self::Mismatch
                | Self::Busy
                | Self::Refused(_)
                | Self::Unsigned(_)
                | Self::BadSignature(..)
                | Self::Older(_)
        )
    }
}
