// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Give's own program left in `~/.give`, taken into custody's files
//! once, and lending switched on where it ran. Planted, each watched
//! failing: `place` sending `<app>.act` to `stopping/` (the held keeping
//! read as a stop); `take` with no `!ours` (custody's own held written
//! over by Give's); `take` leaving Give's file after the move (taken again
//! at the next start); `take_up` taking while Give's program may still run
//! (files moved under it); `take_up` switching lending on where Give was
//! not kept at login (its files alone); `take` writing no `yes/<app>` (the
//! app waiting for a yes Give's program already had, its pod gone).

use std::path::Path;

use super::*;
use crate::custody::run::lending;

/// `text` at `dir/file`, its folder made.
fn put(dir: &Path, file: &str, text: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(file), text).unwrap();
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

#[test]
fn each_of_give_s_files_has_one_place_in_custody_s_and_no_other_file_has_one() {
    assert_eq!(place("standin.act"), Some(("held", "standin")));
    assert_eq!(place("standin.stopping"), Some(("stopping", "standin")));
    for none in ["standin.log", "standin", "a/b.act", ".act"] {
        assert_eq!(place(none), None, "{none}");
    }
}

/// Give's held keeping and its stop written down, with its copy, read by
/// custody as Give wrote them, its person's yes to the keeping's card
/// carried by its act, from its file alone (Give's stop removed its pod); custody's own held of another app stays
/// its own, Give's of it left; a file of no app's, and one that names no
/// act, left. Taken once: a second take finds nothing to take.
#[test]
fn give_s_files_move_into_custody_s_once_and_custody_s_own_stay() {
    let (home, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (give, to) = (dir(home.path()), custody(data.path()));
    put(&give, "standin.act", "act-1\ngroup-1\n");
    put(
        &give,
        "standin.stopping",
        "stop-1\ngive/standin/k/stopped/7\nsum-7\n",
    );
    put(&give, "pad.act", "act-2\ngroup-1\n");
    put(&to.join("held"), "pad", "act-3\ngroup-1\ncopied\n");
    put(&give, "notes.txt", "mine\n");
    put(&give, "empty.act", "");

    assert_eq!(take(&give, &to), ["standin"]);
    let held = read_held(&to.join("held/standin")).unwrap();
    assert_eq!(
        (held.act.as_str(), held.group.as_str(), held.copied),
        ("act-1", "group-1", false)
    );
    let stop = read_stopping(&to.join("stopping/standin")).unwrap();
    let copy = ("give/standin/k/stopped/7".to_string(), "sum-7".to_string());
    assert_eq!(stop, ("stop-1".to_string(), Some(copy)));
    let yes = |app: &str| read(&to.join("yes").join(app));
    assert_eq!(
        yes("standin").as_deref(),
        Some("act-1\n"),
        "its yes carried"
    );
    assert_eq!(yes("pad"), None, "custody's own asks as it did");
    assert_eq!(
        read(&to.join("held/pad")).as_deref(),
        Some("act-3\ngroup-1\ncopied\n"),
        "custody's own stays"
    );
    for left in ["pad.act", "notes.txt", "empty.act"] {
        assert!(give.join(left).is_file(), "{left} left");
    }
    for taken in ["standin.act", "standin.stopping"] {
        assert!(!give.join(taken).exists(), "{taken} taken");
    }
    assert!(take(&give, &to).is_empty(), "nothing taken twice");
}

#[test]
fn give_s_folder_goes_once_all_of_it_is_taken() {
    let (home, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let give = dir(home.path());
    put(&give, "standin.act", "act-1\ngroup-1\ncopied\n");
    assert_eq!(take(&give, &custody(data.path())), ["standin"]);
    assert!(!give.exists());
}

/// Lending is switched on where Give's program was kept at login, and only
/// there: files a Give no longer kept left are taken up with lending off,
/// as its person left it. While it may still run, nothing is taken and
/// lending stays as it was.
#[test]
fn lending_is_switched_on_where_give_was_kept_and_nothing_is_taken_while_it_may_run() {
    let ran = |retired: Result<bool, String>, files: bool| {
        let (home, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let give = dir(home.path());
        if files {
            put(&give, "standin.act", "act-1\ngroup-1\n");
        }
        let taken = take_up(data.path(), Some(&give), retired);
        (
            taken,
            lending(data.path()),
            give.join("standin.act").exists(),
        )
    };
    assert_eq!(
        ran(Ok(false), false),
        (Some(vec![]), false, false),
        "no Give here"
    );
    assert_eq!(
        ran(Ok(true), false),
        (Some(vec![]), true, false),
        "its program, no files"
    );
    let taken = Some(vec!["standin".to_string()]);
    assert_eq!(
        ran(Ok(false), true),
        (taken.clone(), false, false),
        "its files alone"
    );
    assert_eq!(ran(Ok(true), true), (taken, true, false));
    let stuck = Err("systemctl --user stop give.service: refused".to_string());
    assert_eq!(ran(stuck, true), (None, false, true), "it may still run");
}
