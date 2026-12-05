// SPDX-License-Identifier: AGPL-3.0-or-later
//! login.rs's own claims, each over a folder of its own: no `$HOME`, no
//! launchd or systemd. [`entry`] is asked here only where an entry's file
//! is, so on Linux it never asks systemd for a package's unit.

use super::*;

/// **Only an installed svrngs keeps itself at login, only where nothing
/// keeps another, and an entry whose program is gone is written again only
/// by this install**: every triple of how svrngs was installed, whether the
/// person's PATH names it `svrngs`, and what keeps it. An older entry is
/// put in today's form by any installed svrngs, for the program it runs; a
/// gone one is written again by a package's svrngs or the line's on the
/// PATH, never by a build run by its own path over the line's data dir, as
/// a developer's checkout is. Planted, watched failing: `step` writing over
/// `Entry::Elsewhere`, an entry for another data dir; `step` rewriting a
/// gone entry for the line's svrngs by its own path, which named a
/// developer's build where a deleted one was.
#[test]
fn only_an_installed_svrngs_with_no_entry_writes_one() {
    use Installed::{Line, Package};
    let (older, gone) = (
        Entry::Older("/bin/svrngs".into()),
        Entry::Gone("/gone/svrngs".into()),
    );
    for on_path in [true, false] {
        for (installed, entry, does) in [
            (Some(Package), Entry::None, Step::Write),
            (Some(Line), Entry::None, Step::Write),
            (Some(Package), Entry::Here, Step::Load),
            (Some(Line), Entry::Here, Step::Load),
            (Some(Package), older.clone(), Step::Rewrite),
            (Some(Line), older.clone(), Step::Rewrite),
            (Some(Package), gone.clone(), Step::Rewrite),
            (Some(Package), Entry::Elsewhere, Step::ByHand),
            (Some(Line), Entry::Elsewhere, Step::ByHand),
            (None, Entry::None, Step::ByHand),
            (None, Entry::Here, Step::ByHand),
            (None, older.clone(), Step::ByHand),
            (None, gone.clone(), Step::ByHand),
            (None, Entry::Elsewhere, Step::ByHand),
        ] {
            let said = format!("{installed:?}, {on_path}, {entry:?}");
            assert_eq!(step(installed, on_path, &entry), does, "{said}");
        }
    }
    assert_eq!(step(Some(Line), true, &gone), Step::Rewrite);
    assert_eq!(step(Some(Line), false, &gone), Step::ByHand);
}

/// **How svrngs was installed is read from its marker, else the pasted
/// line's record, else it was not** (`Installed::of`): a package's marker
/// beside the program wins over a record in the data dir, as on a computer
/// that moved from the line to a package. Planted, watched failing: `of`
/// answering `Line` with no record, which kept a build run by hand.
#[test]
fn installed_is_a_package_s_marker_else_the_line_s_record() {
    let (prefix, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let exe = prefix.path().join("bin/svrngs");
    assert_eq!(Installed::of(&exe, root.path()), None);
    std::fs::write(root.path().join(update::RELEASE_FILE), "0").unwrap();
    assert_eq!(Installed::of(&exe, root.path()), Some(Installed::Line));
    let marker = prefix.path().join("bin").join(update::UPDATED_BY);
    std::fs::create_dir_all(prefix.path().join("bin")).unwrap();
    std::fs::create_dir_all(prefix.path().join("lib/svrngs")).unwrap();
    std::fs::write(marker, "A package updates this svrngs.\n").unwrap();
    assert_eq!(Installed::of(&exe, root.path()), Some(Installed::Package));
}

/// **A login entry names svrngs as the PATH has it** (`stable`): over a
/// package manager's layout, `<prefix>/bin/svrngs` a link to one version's
/// file, the entry names the link, which the manager moves to each new
/// version; a folder earlier on the PATH whose `svrngs` is another program,
/// and one that is not a whole path, are passed over; with no PATH name
/// for it, the program's own file. Planted, watched failing: `stable`
/// taking the first `svrngs` there is, which named the other program.
// A package manager's link is a Unix symlink; Windows keeps no login entry.
#[cfg(unix)]
#[test]
fn an_entry_names_the_path_s_link_to_this_program_not_one_version_s_file() {
    let prefix = tempfile::tempdir().unwrap();
    let cellar = prefix.path().join("Cellar/svrngs/1.15.0/bin");
    let (bin, other) = (prefix.path().join("bin"), prefix.path().join("other"));
    for dir in [&cellar, &bin, &other] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(cellar.join("svrngs"), "this program").unwrap();
    std::fs::write(other.join("svrngs"), "another program").unwrap();
    std::os::unix::fs::symlink(cellar.join("svrngs"), bin.join("svrngs")).unwrap();
    let path = std::env::join_paths([Path::new("relative"), &other, &bin, &cellar]).unwrap();
    assert_eq!(stable(&cellar.join("svrngs"), &path), bin.join("svrngs"));
    assert_eq!(stable(&bin.join("svrngs"), &path), bin.join("svrngs"));
    let elsewhere = std::env::join_paths([&other]).unwrap();
    let own = cellar.join("svrngs");
    assert_eq!(stable(&own, &elsewhere), own, "no PATH name for it");
}

/// **An entry the pasted line wrote is read as svrngs's own** (`entry`):
/// what web/install.sh wrote before svrngs kept itself, as computers that
/// ran it still have it, reads as keeping svrngs over the data dir it
/// names, and over no other; one that names none keeps it over `~/.svrngs`;
/// and one svrngs cannot read is another's, never none, so it is never
/// written over. (What svrngs writes reading back as its own is
/// tests/install.rs's, where `keep` runs in a home of its own.) Planted,
/// watched failing: `entry` reading the data dir by `SVRNGS_DATA`, which
/// took the line's entry for one over `~/.svrngs`.
#[test]
fn an_entry_the_line_wrote_reads_as_keeping_its_data_dir() {
    let home = tempfile::tempdir().unwrap();
    let (root, other) = (home.path().join("data"), home.path().join("other"));
    let default = home.path().join(".svrngs");
    for dir in [&root, &other, &default] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let at = file(home.path());
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let wrote = |vars: &str| {
        match cfg!(target_os = "macos") {
        true => format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n  <key>Label</key><string>sh.svrnme.svrngs</string>\n  <key>ProgramArguments</key><array><string>/bin/sh</string></array>\n  <key>EnvironmentVariables</key><dict><key>PATH</key><string>/usr/bin</string>{vars}</dict>\n  <key>RunAtLoad</key><true/>\n  <key>KeepAlive</key><true/>\n</dict></plist>\n"),
        false => format!("[Unit]\nDescription=svrngs\n[Service]\nExecStart=/bin/sh\n{vars}Environment=PATH=/usr/bin\nRestart=on-failure\n"),
    }
    };
    let names = match cfg!(target_os = "macos") {
        true => format!("<key>SVRNGS_DIR</key><string>{}</string>", root.display()),
        false => format!("Environment=SVRNGS_DIR={}\n", root.display()),
    };
    // The line's LaunchAgent is in the older form; a unit's form is one.
    let line_s = match cfg!(target_os = "macos") {
        true => Entry::Older("/bin/sh".into()),
        false => Entry::Here,
    };
    std::fs::write(&at, wrote(&names)).unwrap();
    assert_eq!(entry(home.path(), &root), line_s);
    assert_eq!(entry(home.path(), &other), Entry::Elsewhere);
    std::fs::write(&at, wrote("")).unwrap();
    assert_eq!(entry(home.path(), &default), line_s, "~/.svrngs");
    assert_eq!(entry(home.path(), &root), Entry::Elsewhere);
    std::fs::write(&at, "<plist><dict><key>Label").unwrap();
    std::fs::remove_dir(&default).unwrap();
    assert_eq!(entry(home.path(), &root), Entry::Elsewhere, "unread");
}

/// **An entry whose program is gone is not svrngs's to start, and one in
/// the older form is told apart** (`entry`): over this data dir, the
/// program read where each form runs it, last after today's `/bin/sh -c`
/// line ([`keep`]'s own entry), first in the older form (the entry left on
/// a Mac on 2026-12-05, naming a deleted development build, which launchd
/// held as `spawn scheduled` and on whose `kickstart` `svrngs open` waited
/// with no end); on Linux, ExecStart's first word. Here while the program
/// is there, Older in the older form, Gone once it is not. Planted, watched
/// failing: `entry` reading the program as the first argument always, which
/// read today's entry with its program gone as `/bin/sh`, there.
// Windows keeps no login entry.
#[cfg(unix)]
#[test]
fn an_entry_whose_program_is_gone_is_told_apart() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".svrngs");
    std::fs::create_dir_all(&root).unwrap();
    let program = home.path().join("bin/svrngs");
    keep(home.path(), &root, &program).unwrap();
    assert_eq!(
        entry(home.path(), &root),
        Entry::Gone(program.clone()),
        "today's, gone"
    );
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    assert_eq!(entry(home.path(), &root), Entry::Here, "today's, there");
    if cfg!(target_os = "macos") {
        let older = |run: &Path| {
            format!("<plist version=\"1.0\"><dict>\n  <key>Label</key><string>sh.svrnme.svrngs</string>\n  <key>ProgramArguments</key><array><string>{}</string></array>\n  <key>KeepAlive</key><true/>\n</dict></plist>\n", run.display())
        };
        std::fs::write(file(home.path()), older(&program)).unwrap();
        assert_eq!(entry(home.path(), &root), Entry::Older(program.clone()));
        let gone = home.path().join("target/dev/svrngs");
        std::fs::write(file(home.path()), older(&gone)).unwrap();
        assert_eq!(entry(home.path(), &root), Entry::Gone(gone), "older, gone");
    }
}

/// **What launchd or systemd says of the entry ends a start's wait only
/// once its svrngs has stopped** (`stopped`): on macOS what `launchctl
/// print` says of an agent, as launchd said it on macOS 27.2 of one
/// running, one loaded and yet to run, one that exited, one it will try
/// again, and one it does not have; on Linux what `systemctl is-active`
/// says. Planted, watched failing: an agent yet to run taken for stopped
/// (no `(never exited)`), which ended the wait on a svrngs just loaded;
/// a unit between its restarts taken for stopped, which ended it on one
/// systemd was starting again.
#[test]
fn an_entry_s_svrngs_has_stopped_only_when_what_keeps_it_says_so() {
    let agent = |lines: &[&str]| {
        format!(
            "gui/502/sh.svrnme.svrngs = {{\n\t{}\n}}\n",
            lines.join("\n\t")
        )
    };
    let cases: &[(String, Option<&str>)] = match cfg!(target_os = "macos") {
        true => &[
            (
                agent(&[
                    "state = running",
                    "runs = 1",
                    "pid = 71782",
                    "last exit code = (never exited)",
                ]),
                None,
            ),
            (
                agent(&["state = spawn scheduled", "last exit code = (never exited)"]),
                None,
            ),
            (
                agent(&[
                    "state = running",
                    "pid = 71790",
                    "last exit code = 75: EX_TEMPFAIL",
                ]),
                None,
            ),
            (
                agent(&["state = not running", "last exit code = 0"]),
                Some("launchd says it is not running, its last exit code 0"),
            ),
            (
                agent(&["state = spawn scheduled", "last exit code = 1"]),
                Some("launchd says it is spawn scheduled, its last exit code 1"),
            ),
            (
                String::new(),
                Some("launchd says it is not loaded, its last exit code unknown"),
            ),
        ],
        false => &[
            ("active\n".into(), None),
            ("activating\n".into(), None),
            (String::new(), None),
            ("failed\n".into(), Some("systemd says it is failed")),
            ("inactive\n".into(), Some("systemd says it is inactive")),
        ],
    };
    for (said, stopped_as) in cases {
        assert_eq!(stopped(said).as_deref(), *stopped_as, "{said}");
    }
}
