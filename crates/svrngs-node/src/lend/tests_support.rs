// SPDX-License-Identifier: AGPL-3.0-or-later
//! What only a test asks of a lend, behind `test-support` as
//! node/tests_support.rs is: a declaration written as given, its `since`
//! and keys too, where the product publishes one at a reviewed revision
//! ([`super::publish`]). No path of the product reaches it.

use super::*;

/// Declare `lend` on this computer, with `secret` — a header and its value
/// — as what the door adds to each request it carries to the service, or
/// none. The secret is written first, into [`crate::declared`]'s store,
/// then the declaration, through a file renamed into place, so the door
/// never reads half of one, nor a new one before its secret. A lend
/// declared again replaces the last, its secret too: none given removes
/// the one kept.
pub fn declare(
    data_dir: &Path,
    lend: &Lend,
    secret: Option<(&str, &str)>,
) -> Result<(), LendError> {
    let _held = lock_lend(data_dir, &lend.name, true)?;
    let slot = lock_path(data_dir, &lend.name, "rev");
    advance(&slot, revision_at(&slot)?)?;
    // Declared where none was, it is a new lend: a hold left from one of
    // its name before is not its lender's now (LENDER_HOLD §3.1).
    let name = &lend.name;
    let new = !lends_dir(data_dir).join(format!("{name}.json")).exists();
    mine::forget_if(data_dir, name, new)?;
    replace_secret(data_dir, lend, secret)?;
    write(data_dir, By::Test, lend)?;
    tracing::debug!(target: "lend", lend = %lend.name, source = ?lend.source, kind = %lend.kind,
        limit = ?lend.terms.limit, refused = lend.terms.refused.len(), upload = ?lend.terms.upload.map(Upload::bps),
        secret = secret.is_some(), asks = lend.terms.asks.is_some(),
        "lend: declared");
    Ok(())
}
