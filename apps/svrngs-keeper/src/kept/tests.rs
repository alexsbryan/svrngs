//! The one write of a file: whole, or not at all.
#![cfg(unix)]

use std::os::unix::fs::MetadataExt;

use super::*;

/// Every file under `dir`, by its path from there.
fn files(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).unwrap().map(Result::unwrap) {
            match entry.file_type().unwrap().is_dir() {
                true => stack.push(entry.path()),
                false => found.push(entry.path().strip_prefix(dir).unwrap().display().to_string()),
            }
        }
    }
    found.sort();
    found
}

/// **A file is written whole or not at all**: the bytes go to a new file
/// that takes the old one's name, so a reader that had the old file open
/// reads every byte of it and none of the new, a reader after reads the
/// new, the file is its person's alone, and nothing is left beside it. A
/// write that cannot be made leaves the file before as it was. Planted,
/// watched failing: the bytes written into the file in place (the reader
/// of the old file read the new one's).
#[test]
fn a_file_is_written_whole_or_not_at_all() {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("unit.hash");
    private(&path, b"the text before").unwrap();
    let mut reader = std::fs::File::open(&path).unwrap();
    let was = std::fs::metadata(&path).unwrap().ino();
    private(&path, b"new").unwrap();
    let mut read = String::new();
    reader.read_to_string(&mut read).unwrap();
    assert_eq!(read, "the text before", "the file a reader had open is whole");
    let now = std::fs::metadata(&path).unwrap();
    assert_ne!(now.ino(), was, "a new file took its name");
    assert_eq!(now.permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert_eq!(files(dir.path()), ["unit.hash"]);

    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    assert!(private(&path, b"never").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(files(dir.path()), ["unit.hash"]);
}
