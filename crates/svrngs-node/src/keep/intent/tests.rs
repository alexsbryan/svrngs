// SPDX-License-Identifier: AGPL-3.0-or-later
//! A program saved is the program read back, its person's alone; a file
//! that is no program is said, never read as none.

use super::super::tests::{images, name, native, RUN};
use super::super::{Copy, Want};
use super::*;

#[test]
fn a_program_saved_is_read_back_whole_and_its_person_s_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("intent");
    let mut given = images(Want::Stopped);
    if let Source::Images { when_stopped, .. } = &mut given.source {
        *when_stopped = Some(Copy {
            id: "act-1".into(),
            path: "/copies/1".into(),
        });
    }
    let kept = native(RUN);
    save(&at, &name("a"), &kept).unwrap();
    save(&at, &name("b"), &given).unwrap();
    let (intent, unread) = load(&at).unwrap();
    assert!(unread.is_empty(), "{unread:?}");
    assert_eq!(intent.get(&name("a")), Some(&kept));
    assert_eq!(intent.get(&name("b")), Some(&given));
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&at.join("a.json")), 0o600);
    assert_eq!(mode(&at), 0o700);
    forget(&at, &name("a")).unwrap();
    forget(&at, &name("a")).unwrap();
    assert_eq!(load(&at).unwrap().0.len(), 1);
}

#[test]
fn a_file_that_is_no_program_is_said_and_held() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &name("a"), &native(RUN)).unwrap();
    let broken = r#"{"runs":{"kind":"native","card":"x: ["}}"#;
    std::fs::write(dir.path().join("b.json"), broken).unwrap();
    let (intent, unread) = load(dir.path()).unwrap();
    assert_eq!(intent.len(), 1);
    assert!(unread.contains_key(&name("b")), "{unread:?}");
}
