//! The writes a kept unit and its seal are changed by, stopped after
//! each, and the one write of a file: whole, or not at all. What the
//! verbs then do with a unit left so is in tests/kept.rs.
#![cfg(unix)]

use std::os::unix::fs::MetadataExt;

use super::*;

const BEFORE: &str = "[Service]\nNice=10\nExecStart=/usr/bin/recipes\n";
const AFTER: &str = "[Service]\nNice=10\nSlice=kept.slice\nExecStart=/usr/bin/recipes\n";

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

/// **A change stopped after any of its writes leaves a unit that is
/// still Keeper's own, and the next write finishes it**: a kept unit's
/// text is changed by three writes in one order ([`WRITES`]), and a
/// command can stop before the first, between any two, or after the
/// last. At each of the four, the unit's file holds the text before or
/// the text after, whole; its seal names that text, so every verb still
/// knows the unit as its own ([`saved_unit`]); a text it names neither
/// way is still refused; no other file is left; and the same change
/// asked again from what is on the disk ends with the new text and a
/// seal that names it alone. Planted, each watched failing: the unit
/// written before its seal names it ([`WRITES`] begun with the unit:
/// stopped after one write, the unit is no saved setup); the seal given
/// the new name alone first (stopped after one write, the unit still on
/// the disk is disowned); a seal read as one name ([`saved_unit`]
/// comparing it whole: refused between the writes).
#[test]
fn a_change_stopped_after_any_of_its_writes_leaves_a_unit_that_is_keeper_s_own() {
    let (before, after) = (sealed_as(BEFORE), sealed_as(AFTER));
    let both = format!("{before}\n{after}");
    let at_each = [
        (BEFORE, before.as_str()),
        (BEFORE, both.as_str()),
        (AFTER, both.as_str()),
        (AFTER, after.as_str()),
    ];
    for (stopped_after, (unit, seal)) in at_each.into_iter().enumerate() {
        let dir = tempfile::tempdir().unwrap();
        let places = Places::of(dir.path(), None, None);
        let name = Name::new("recipes").unwrap();
        let (unit_path, seal_path) = (places.unit_path(&name), places.card_dir(&name).join(SEAL));
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        private_dir(&places.card_dir(&name)).unwrap();
        private(&places.card_path(&name), b"its card").unwrap();
        sealed(&places, &name, None, BEFORE).unwrap();
        assert_eq!((read(&unit_path), read(&seal_path)), (BEFORE.into(), before.clone()));

        for step in &WRITES[..stopped_after] {
            write(&places, &name, Some(BEFORE), AFTER, *step).unwrap();
        }
        let on_disk = (read(&unit_path), read(&seal_path));
        assert_eq!(on_disk, (unit.into(), seal.into()), "stopped after {stopped_after}");
        saved_unit(&places, &name, &on_disk.0).expect("still Keeper's own");
        assert!(saved_unit(&places, &name, "[Service]\nExecStart=/usr/bin/other\n").is_err());
        let kept = [
            ".config/systemd/user/svrngs-keeper-recipes.service",
            ".local/share/svrngs-keeper/recipes/compose.yaml",
            ".local/share/svrngs-keeper/recipes/unit.hash",
        ];
        assert_eq!(files(dir.path()), kept, "no other file is left");

        sealed(&places, &name, Some(&on_disk.0), AFTER).unwrap();
        assert_eq!((read(&unit_path), read(&seal_path)), (AFTER.into(), after.clone()));
        assert_eq!(files(dir.path()), kept);
    }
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
