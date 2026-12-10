// SPDX-License-Identifier: AGPL-3.0-or-later
// ported from commonwealth-ai commonwealth/crates/commonwealth-media/src/declared.rs@e1a43bcd2
//! The lender's credential headers the door adds to requests for its own service: 0600 files under secrets/lends/,
//! never logged, never in the record.

use std::path::{Path, PathBuf};
#[cfg(unix)]
const SECRET_MODE: u32 = 0o600;
const DIRECTORY_MODE: u32 = 0o700;

/// A header name the wire carries and no path escapes, as the core reads one (a borrow link's lend is read there too).
pub use svrngs_core::header_name as valid_header_name;

/// Every declared header, as the member door adds them; empty when the directory is absent, the common case. Sorted by
/// name so a head is reproducible.
pub fn read_declared_in(dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    // A directory holds secrets of its own (`crate::lend::readers_dir`).
    for entry in entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
    {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !valid_header_name(&name) {
            tracing::warn!(
                target: "media",
                file = %name,
                "declared-header: SKIPPED — not a usable header name (letters, digits, - and _ only)"
            );
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(entry.path()) else {
            tracing::warn!(target: "media", header = %name, "declared-header: unreadable, skipped");
            continue;
        };
        let value = raw.trim().to_string();
        if value.is_empty() {
            continue;
        }
        // The value is a secret: log that one is set, never what. At debug, since the door reads the store on every
        // request and info would drown the log.
        tracing::debug!(
            target: "media",
            header = %name,
            "declared-header: this node will add its own credential to requests reaching its origin"
        );
        out.push((name, value));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What a file's read, open or removal gave, `None` where no file was there: the one reading of an absence as none;
/// any other failure stays the error.
pub(crate) fn present<T>(done: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match done {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        done => done.map(Some),
    }
}

/// `path` removed: true if it was there, false if it wasn't; any other failure is the error.
pub(crate) fn gone(path: impl AsRef<Path>) -> std::io::Result<bool> {
    present(std::fs::remove_file(path)).map(|removed| removed.is_some())
}

/// Stores a declared header's value in `dir`, hardening file and directory. An empty value deletes it, so unpublish or
/// a wrong key leaves no stale secret
pub fn write_declared_in(dir: &Path, name: &str, value: &str) -> std::io::Result<()> {
    let name = name.to_ascii_lowercase();
    if !valid_header_name(&name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{name:?} is not a usable header name (letters, digits, - and _ only)"),
        ));
    }
    let path = dir.join(&name);
    if value.trim().is_empty() {
        return gone(&path).map(drop);
    }
    // A failed hardening fails the write (ARCH 6). The file is made owner-only, so the value never sits in a wider
    // file; a wider existing one is narrowed.
    secret_dir(dir)?;
    write_secret(&path, value.trim().as_bytes()).map_err(|(_, e)| e)
}

/// Make private directories from their first creation. Existing owner rights
/// are never broadened: an operator's read-only directory stays read-only.
pub fn secret_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, DIRECTORY_MODE);
    builder.create(dir)?;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    let mode = std::fs::metadata(dir)?.permissions().mode() & DIRECTORY_MODE;
    #[cfg(not(unix))]
    let mode = DIRECTORY_MODE;
    tracing::debug!(target: "media", dir = %dir.display(), mode = format!("{mode:o}"), "secret-dir: kept to its owner, the owner's rights never widened");
    // Narrowed where the system has modes; elsewhere nothing.
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

/// Writes `bytes` owner-only and whole: a fresh 0600 partial, synced, renamed in, in a private parent; the node's one
/// secret writer. Errors name a file.
#[expect(
    clippy::disallowed_methods,
    reason = "the secret-file adapter draws a fresh partial name, never reusing a readable inode"
)]
pub fn write_secret(path: &Path, bytes: &[u8]) -> Result<(), (PathBuf, std::io::Error)> {
    let written = (|| {
        secret_dir(path.parent().unwrap_or(Path::new("."))).map_err(|e| (path.to_path_buf(), e))?;
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|e| (path.to_path_buf(), std::io::Error::other(e)))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let partial = path.with_file_name(format!(".{name}.{}.partial", hex::encode(nonce)));
        write_owner_only(&partial, bytes).map_err(|e| (partial.clone(), e))?;
        std::fs::rename(&partial, path).map_err(|e| (path.to_path_buf(), e))
    })();
    // The value is a secret: the file that failed and why, never what it holds.
    if let Err((file, why)) = &written {
        tracing::debug!(target: "media", path = %path.display(), failed = %file.display(), %why, "secret: refused — not written owner-only and whole, so nothing is reported stored");
    }
    written
}

/// Writes `value` at `path`, the file created owner-only (0600) where the system has modes.
fn write_owner_only(path: &Path, value: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, SECRET_MODE);
    let mut file = open.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(SECRET_MODE))?;
    }
    file.write_all(value)?;
    file.sync_all()
}

/// Writes `bytes` whole: a `.<name>.partial` renamed into place, so no reader sees half; the node's one whole-file
/// writer (#107). Errors name the file.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), (PathBuf, std::io::Error)> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let partial = path.with_file_name(format!(".{name}.partial"));
    std::fs::write(&partial, bytes).map_err(|e| (partial.clone(), e))?;
    std::fs::rename(&partial, path).map_err(|e| (path.to_path_buf(), e))
}

/// The JSON at `path`, or `None` when no file is there: the one reader of files [`write_whole`] keeps. Unreadable or
/// unparsable is an error, never none.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let read = present(std::fs::read(path)).map_err(|e| e.to_string())?;
    let parsed = read.map(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()));
    parsed.transpose()
}

#[cfg(test)]
mod tests;
