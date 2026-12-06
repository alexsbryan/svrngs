// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test-only lend helpers behind `test-support`: a declaration written as given, where the product publishes at a
//! reviewed revision ([`super::publish`]).

use super::*;

/// Declares `lend` with an optional `secret` header; the secret is written first, then the declaration via rename, so
/// the door never reads half of one.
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
    write(data_dir, lend)?;
    tracing::debug!(target: "lend", lend = %lend.name, source = ?lend.source, kind = %lend.kind,
        limit = ?lend.terms.limit, refused = lend.terms.refused.len(), upload = ?lend.terms.upload.map(Upload::bps),
        secret = secret.is_some(), asks = lend.terms.asks.is_some(),
        "lend: declared");
    Ok(())
}
