// SPDX-License-Identifier: AGPL-3.0-or-later
use super::disk::{self, Unread};
use super::served;
use super::*;

fn path(raw: &str) -> SourcePath {
    SourcePath::parse(raw).unwrap()
}

/// Plant: `..`, a path from the root, an empty name, a backslash, a NUL and a drive, each refused before any lookup.
#[test]
fn a_path_is_names_in_the_folder_alone() {
    for raw in [
        "..",
        "../x",
        "a/../b",
        "/etc/passwd",
        "a//b",
        ".",
        "./a",
        "a/",
        "a\\b",
        "a\0b",
        "C:/x",
        "",
    ] {
        assert!(SourcePath::parse(raw).is_err(), "{raw:?} is refused");
    }
    assert!(SourcePath::parse(&"a".repeat(1025)).is_err());
    assert!(SourcePath::parse(&["a"; 33].join("/")).is_err());
    assert_eq!(
        path("lib/gcode.mjs").names().collect::<Vec<_>>(),
        ["lib", "gcode.mjs"]
    );
    assert_eq!(path("lib/gcode.mjs").top(), "lib");
}

/// Plant: each name the doc holds back, a Mac's case aside; and code that only looks near one is shown.
#[test]
fn names_held_back_are_the_closed_set() {
    let secret = [
        ".env",
        ".env.local",
        ".ENV",
        "id_rsa",
        "id_ed25519.pub",
        "x.pem",
        "tls.key",
        "a.p12",
        "credentials.json",
        "secrets.yaml",
        "my-service-account-1.json",
        ".npmrc",
        ".git-credentials",
        ".ssh",
        "vault.kdbx",
    ];
    for name in secret {
        assert_eq!(by_name(name), Some(Held::Secret), "{name}");
    }
    assert_eq!(by_name(".git"), Some(Held::History));
    assert_eq!(by_name("node_modules"), Some(Held::Installed));
    assert_eq!(by_name("app.sqlite3"), Some(Held::Data));
    for name in [
        "server.log",
        "events.jsonl",
        "feed.ndjson",
        "people.csv",
        "seed.SQL",
        "pg.dump",
        "config.bak",
        "app.db-wal",
        "app.db-journal",
        "app.sqlite-shm",
    ] {
        assert_eq!(by_name(name), Some(Held::Data), "{name}");
    }
    for name in [
        "README.md",
        "environment.mjs",
        "keys.md",
        "monkey.js",
        "service.json",
        "db.mjs",
    ] {
        assert_eq!(by_name(name), None, "{name}");
    }
}

/// Plant: a second name, a byte past 1 MiB, a NUL and bytes not UTF-8 each hold a file back; a character cut by the
/// head's end does not.
#[test]
fn an_opened_file_is_held_to_text_one_name_and_a_size() {
    assert_eq!(of_file(2, 10, b"code"), Some(Held::OtherName));
    assert_eq!(
        of_file(1, MOST_BYTES + 1, b"code"),
        Some(Held::TooBig(MOST_BYTES + 1))
    );
    assert_eq!(of_file(1, 4, b"a\0bc"), Some(Held::Binary));
    assert_eq!(of_file(1, 2, &[0xff, 0xfe]), Some(Held::Binary));
    assert_eq!(of_file(1, 100, "é".as_bytes().split_at(1).0), None);
    assert_eq!(
        of_file(1, 1, "é".as_bytes().split_at(1).0),
        Some(Held::Binary)
    );
    assert_eq!(of_file(1, 4, b"code"), None);
}

/// Plant: each place directly in home, by any name, never suggested as a program's folder; a project deeper, or elsewhere, is.
#[test]
fn a_person_s_own_places_are_never_suggested() {
    let home = Some(Path::new("/home/dee"));
    for folder in [
        "/home/dee/Documents",
        "/home/dee/Desktop",
        "/home/dee/Dokumente",
        "/home/dee/.config",
    ] {
        assert!(personal(Path::new(folder), home), "{folder}");
    }
    for folder in [
        "/home/dee/Documents/plotter",
        "/home/dee/dev/plotter",
        "/srv/app",
    ] {
        assert!(!personal(Path::new(folder), home), "{folder}");
    }
}

/// Plant: the home folder and above it, svrngs's own, a group's folder either way, and a key folder in the path.
#[test]
fn folders_never_shown_are_refused_at_the_yes() {
    let (home, data) = (Path::new("/home/dee"), Path::new("/home/dee/.svrngs"));
    let groups = [("House".to_string(), PathBuf::from("/home/dee/svrngs/House"))];
    let refused = |f: &str| refused(Path::new(f), Some(home), data, &groups);
    assert_eq!(refused("/home/dee"), Some(Refused::Home));
    assert_eq!(refused("/home"), Some(Refused::Home));
    assert_eq!(refused("/home/dee/.svrngs/lends"), Some(Refused::Svrngs));
    assert_eq!(
        refused("/home/dee/svrngs"),
        Some(Refused::Group("House".into()))
    );
    assert_eq!(
        refused("/home/dee/svrngs/House/apps"),
        Some(Refused::Group("House".into()))
    );
    assert_eq!(
        refused("/home/dee/.ssh/tools"),
        Some(Refused::Keys(".ssh".into()))
    );
    assert_eq!(refused("/home/dee/dev/plotter"), None);
}

/// A folder with code, what svrngs holds back, and nothing else: plotter's, in a test's own folder.
#[cfg(unix)]
fn plotter() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p);
    for folder in ["lib", "out", "node_modules/x", ".git"] {
        std::fs::create_dir_all(at(folder)).unwrap();
    }
    for (file, text) in [
        ("plotter.mjs", "// The plotter's server\n"),
        ("README.md", "# Plotter\n"),
        ("lib/gcode.mjs", "export {};\n"),
        (".gitignore", "out/\n"),
        ("out/1.svg", "<svg/>"),
        (".env", "TOKEN=1"),
        ("node_modules/x/i.js", ""),
        (".git/config", ""),
    ] {
        std::fs::write(at(file), text).unwrap();
    }
    std::fs::write(at("logo.png"), [0x89, b'P', b'N', b'G', 0, 0]).unwrap();
    dir
}

/// The yes to what a walk of `dir` shows, as the share question gives it.
#[cfg(unix)]
fn yes_to(dir: &Path) -> Yes {
    let (root, id) = disk::root(dir, None).unwrap();
    let walked = disk::walk(dir, &root, None).unwrap();
    Yes::of(dir.to_path_buf(), id, &walked, ["house".into()].into())
}

/// The list a borrower is given of `yes` now.
#[cfg(unix)]
fn list(yes: &Yes) -> (Vec<Entry>, usize) {
    let (root, _) = disk::root(&yes.folder, Some((yes.dev, yes.ino))).unwrap();
    listed(yes, &disk::walk(&yes.folder, &root, None).unwrap())
}

/// A walk shows what the rules reach and holds back the rest, named at the top for its lender, never followed in.
#[cfg(unix)]
#[test]
fn a_walk_shows_code_and_holds_back_the_rest() {
    let dir = plotter();
    let (root, _) = disk::root(dir.path(), None).unwrap();
    let walked = disk::walk(dir.path(), &root, None).unwrap();
    let shown: Vec<&str> = walked.shown().0.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        shown,
        [".gitignore", "README.md", "lib/gcode.mjs", "plotter.mjs"]
    );
    let name = LendName::parse("plotter").unwrap();
    let told = told(&walked, &name);
    for line in [
        "Shown: 4 files",
        "lib/                 1 file",
        "logo.png             a picture or other binary file",
        ".env                 named like a secrets file",
        "out/                 in .gitignore",
        ".git/                its history",
        "node_modules/        installed, not written here",
        "To see every file shown, open Code beside plotter in your group on your home page.",
    ] {
        assert!(told.contains(line), "{line:?} in\n{told}");
    }
    assert_eq!(fits(&walked), Ok(()));
}

/// Plant: a file named to move the cursor and rewrite a line reaches its lender's terminal escaped, in `told` and `every`.
#[test]
fn a_file_s_name_reaches_the_terminal_inert() {
    let found = |raw: &str| Found {
        path: path(raw),
        bytes: 1,
        changed: 0,
        held: None,
    };
    let walked = Walked {
        files: vec![
            found("a\u{1b}[1A\r0 files added since.mjs"),
            found("lib/b\n.mjs"),
        ],
        held: vec![("\u{9b}2K.env".into(), false, Held::Secret)],
    };
    let said = told(&walked, &LendName::parse("plotter").unwrap()) + &every(&walked);
    assert!(!said.contains(['\u{1b}', '\r', '\u{9b}']), "{said:?}");
    assert_eq!(said.matches('\n').count(), said.lines().count() - 1);
    assert!(
        said.contains(r"a\u{1b}[1A\r0 files added since.mjs"),
        "{said}"
    );
    assert!(said.contains(r"lib/b\n.mjs"), "{said}");
}

/// Plant: a file added after the yes waits, counted, and isn't read; `.env` renamed in is neither listed nor counted.
#[cfg(unix)]
#[test]
fn files_added_after_the_yes_wait_for_one() {
    let dir = plotter();
    let yes = yes_to(dir.path());
    std::fs::write(dir.path().join("notes.txt"), "later").unwrap();
    std::fs::rename(dir.path().join("README.md"), dir.path().join(".env.old")).unwrap();
    let (files, waiting) = list(&yes);
    assert_eq!(waiting, 1, "notes.txt waits; .env.old is never counted");
    assert!(files
        .iter()
        .all(|f| !f.path.as_str().contains("env") && f.path.as_str() != "README.md"));
    assert_eq!(disk::read(&yes, &path("notes.txt")), Err(Unread::NotListed));
    assert_eq!(disk::read(&yes, &path(".env.old")), Err(Unread::NotListed));
    assert_eq!(
        disk::read(&yes, &path("plotter.mjs")).unwrap().text,
        "// The plotter's server\n"
    );
}

/// Plant: a listed folder swapped for a link out of the folder after the yes, and a listed file for a link; neither
/// read, the second listed as a link.
#[cfg(unix)]
#[test]
fn a_link_swapped_in_after_the_yes_is_never_followed() {
    let (dir, outside) = (plotter(), tempfile::tempdir().unwrap());
    let yes = yes_to(dir.path());
    std::fs::write(outside.path().join("gcode.mjs"), "secret").unwrap();
    std::fs::remove_dir_all(dir.path().join("lib")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("lib")).unwrap();
    assert_eq!(
        disk::read(&yes, &path("lib/gcode.mjs")),
        Err(Unread::NotListed)
    );
    std::fs::remove_file(dir.path().join("plotter.mjs")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("gcode.mjs"),
        dir.path().join("plotter.mjs"),
    )
    .unwrap();
    assert_eq!(
        disk::read(&yes, &path("plotter.mjs")),
        Err(Unread::Held(Held::Link))
    );
    let (files, _) = list(&yes);
    let linked = files
        .iter()
        .find(|f| f.path.as_str() == "plotter.mjs")
        .unwrap();
    assert_eq!((linked.shown, linked.why), (false, Some(Why::Link)));
}

/// Plant: a file swapped for a hard link to one outside the folder after the yes is held back, its bytes never read.
#[cfg(unix)]
#[test]
fn a_hard_link_to_a_file_outside_is_held_back() {
    let (dir, outside) = (plotter(), tempfile::tempdir().unwrap());
    let yes = yes_to(dir.path());
    std::fs::write(outside.path().join("key"), "secret").unwrap();
    std::fs::remove_file(dir.path().join("README.md")).unwrap();
    std::fs::hard_link(outside.path().join("key"), dir.path().join("README.md")).unwrap();
    assert_eq!(
        disk::read(&yes, &path("README.md")),
        Err(Unread::Held(Held::OtherName))
    );
}

/// Plant: another folder at the shown folder's path is refused, files and names the same.
#[cfg(unix)]
#[test]
fn a_folder_replaced_at_its_path_is_refused() {
    let dir = plotter();
    let yes = yes_to(dir.path());
    let moved = tempfile::tempdir().unwrap();
    std::fs::rename(dir.path(), moved.path().join("was")).unwrap();
    std::fs::create_dir(dir.path()).unwrap();
    std::fs::write(dir.path().join("plotter.mjs"), "// The plotter's server\n").unwrap();
    assert_eq!(
        disk::read(&yes, &path("plotter.mjs")),
        Err(Unread::Folder(Refused::Replaced))
    );
}

/// Plant: a listed file grown past 1 MiB, one turned binary, and one ignored since the yes are each not read.
#[cfg(unix)]
#[test]
fn a_listed_file_changed_past_the_rules_is_not_read() {
    let dir = plotter();
    let yes = yes_to(dir.path());
    std::fs::write(
        dir.path().join("plotter.mjs"),
        "x".repeat(MOST_BYTES as usize + 1),
    )
    .unwrap();
    assert_eq!(
        disk::read(&yes, &path("plotter.mjs")),
        Err(Unread::Held(Held::TooBig(MOST_BYTES + 1)))
    );
    std::fs::write(dir.path().join("README.md"), "a\0b").unwrap();
    assert_eq!(
        disk::read(&yes, &path("README.md")),
        Err(Unread::Held(Held::Binary))
    );
    std::fs::write(dir.path().join(".gitignore"), "out/\nlib/\n").unwrap();
    assert_eq!(
        disk::read(&yes, &path("lib/gcode.mjs")),
        Err(Unread::NotListed)
    );
}

/// Plant: a pipe named like code at the walk's start is never opened: its writer, waiting for a reader, still waits.
#[cfg(unix)]
#[test]
fn a_pipe_in_the_folder_is_never_opened() {
    let dir = plotter();
    let pipe = dir.path().join("pipe.mjs");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let (opened, told) = std::sync::mpsc::channel();
    let writer = pipe.clone();
    std::thread::spawn(move || {
        let _ = std::fs::OpenOptions::new().write(true).open(writer);
        let _ = opened.send(());
    });
    // Time for the writer to wait in its open; too little only lets a broken walk pass, never fails a sound one.
    std::thread::sleep(std::time::Duration::from_millis(200));
    let (root, _) = disk::root(dir.path(), None).unwrap();
    let walked = disk::walk(dir.path(), &root, None).unwrap();
    assert!(walked.files.iter().all(|f| f.path.as_str() != "pipe.mjs"));
    let waited = told.recv_timeout(std::time::Duration::from_millis(300));
    assert!(waited.is_err(), "the walk opened the pipe");
    use std::os::unix::fs::OpenOptionsExt;
    let reader = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(&pipe);
    drop(reader);
}

/// Plant: a read whose request is dropped keeps its turn until its walk ends, so dropped requests can't run past
/// the limit.
#[tokio::test]
async fn a_dropped_read_keeps_its_turn_until_its_walk_ends() {
    let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
    let (walking, release) = std::sync::mpsc::channel::<()>();
    let (began, started) = tokio::sync::oneshot::channel();
    let read = tokio::spawn({
        let gate = gate.clone();
        async move {
            served::at_once(&gate, move || {
                let _ = began.send(());
                let _ = release.recv();
            })
            .await
        }
    });
    started.await.unwrap();
    read.abort();
    let _ = read.await;
    assert_eq!(
        gate.available_permits(),
        1,
        "the dropped read's walk still holds its turn"
    );
    walking.send(()).unwrap();
    let freed = gate.acquire_many(2).await.unwrap();
    drop(freed);
}

/// Plant: a lender's page, a kind outside the set, a list naming its own routes; none passed on. Red: routes kept.
#[test]
fn a_lender_s_answer_is_parsed_never_passed_on() {
    use axum::http::StatusCode;
    use served::{relayed, Answer};
    let fault = |r: Result<Answer, axum::response::Response>| r.err().map(|r| r.status());
    assert_eq!(
        fault(relayed(StatusCode::OK, b"<script>x</script>", true, "Dee")),
        Some(StatusCode::INTERNAL_SERVER_ERROR)
    );
    let odd = br#"{"error":"<script>x</script>","kind":"page"}"#;
    assert_eq!(
        fault(relayed(StatusCode::FORBIDDEN, odd, false, "Dee")),
        Some(StatusCode::INTERNAL_SERVER_ERROR)
    );
    let closed = br#"{"error":"You're not in a group Dee lends plotter to.","kind":"closed"}"#;
    assert_eq!(
        fault(relayed(StatusCode::FORBIDDEN, closed, false, "Dee")),
        Some(StatusCode::FORBIDDEN)
    );
    // A lender's 401 would tell the page its own session ended: the status is the kind's alone.
    assert_eq!(
        fault(relayed(StatusCode::UNAUTHORIZED, closed, false, "Dee")),
        Some(StatusCode::FORBIDDEN)
    );
    let routed = br#"{"name":"plotter","read_at":1,"waiting":0,"files":[{"path":"a.png","bytes":1,"changed":1,"shown":false,"why":"binary","read":"javascript:x"}]}"#;
    let Ok(Answer::List(listed)) = relayed(StatusCode::OK, routed, false, "Dee") else {
        panic!("a list")
    };
    assert_eq!(listed.files[0].read, None);
}
