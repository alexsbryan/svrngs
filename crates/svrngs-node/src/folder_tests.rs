// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a folder decides alone: what Run is told, a walked path's name.

use super::*;

/// Run is told every synced directory, each group's (synced.rs `syncing_in`); an unreadable list refuses. Planted: one
/// group's directories alone.
#[test]
fn run_is_told_every_synced_directory_or_refuses() {
    let data = tempfile::tempdir().unwrap();
    assert_eq!(synced(data.path()), Ok(vec![]));
    let asks = [("/home/ada/svrngs/house", "g1"), ("/srv/shared", "g2")];
    let asks: Vec<_> = (asks.iter())
        .map(|(dir, group)| FolderAsk {
            dir: dir.into(),
            group: group.to_string(),
        })
        .collect();
    std::fs::write(
        data.path().join("synced.json"),
        serde_json::to_vec(&asks).unwrap(),
    )
    .unwrap();
    let mut said = synced(data.path()).unwrap();
    said.sort();
    assert_eq!(said, ["/home/ada/svrngs/house", "/srv/shared"]);
    std::fs::write(data.path().join("synced.json"), "not a list").unwrap();
    let refused = synced(data.path()).unwrap_err();
    assert!(
        refused.starts_with("svrngs can't read which folders it syncs, so nothing was kept ("),
        "{refused}"
    );
}

/// An app says its name and a line from `<title>` and `<meta name="description">`, plain text in bounds. Planted: first
/// `<meta>` read; no length bound.
#[test]
fn an_app_says_its_own_name_and_line_as_plain_text_in_bounds() {
    use super::carried::{own, shelf};
    let page = "<!doctype html><TITLE>Fridge  &amp; words</TITLE>\n<meta charset=utf-8>\n\
        <META content='A fridge of &quot;word&quot; magnets.' NAME=Description>";
    let said = (
        Some("Fridge & words".into()),
        Some("A fridge of \"word\" magnets.".into()),
    );
    assert_eq!(own(page), said);
    let line = |n: usize| format!("<meta name=description content=\"{}\">", "a".repeat(n));
    assert_eq!(own(&line(90)).1.map(|l| l.len()), Some(90));
    assert_eq!(own(&line(91)).1, None, "past 90 characters");
    assert_eq!(own(&format!("<title>{}</title>", "b".repeat(33))).0, None);
    let markup = "<meta name=\"description\" content=\"&lt;b&gt;bold\">";
    assert_eq!(own(&markup.replace("&lt;", "<")).1, None, "markup");
    assert_eq!(
        own("<title>Ana\u{202e}sdrawkcab</title>").0,
        None,
        "an override"
    );
    assert_eq!(
        own("<title> </title><meta name=viewport content=width>"),
        (None, None)
    );
    let money = shelf().as_array().unwrap()[0].clone();
    let words = "Who owes whom in your group, and for what.";
    assert_eq!(
        money,
        serde_json::json!({ "name": "Money", "words": words, "title": "Money" })
    );
}

/// A shelf app is seen by its page's title, its kind kept for records: House-rules reads "Group rules". Planted:
/// `shelf` without `title`.
#[test]
fn a_shelf_app_is_seen_by_its_title_its_kind_kept() {
    let says_house =
        |t: &str| (t.split_whitespace()).any(|w| w.to_lowercase().starts_with("house"));
    assert!(says_house("House rules"), "the test itself finds one");
    let shelf = shelf();
    let shelf = shelf.as_array().unwrap();
    let kind = env!("SVRNGS_HOUSE_RULES_KIND");
    let rules = shelf.iter().find(|a| a["name"] == kind).unwrap();
    assert_eq!(
        (kind, &rules["title"]),
        ("House-rules", &serde_json::json!("Group rules"))
    );
    let titles: Vec<&str> = shelf.iter().map(|a| a["title"].as_str().unwrap()).collect();
    assert_eq!(titles.len(), 6, "every app titled: {shelf:#?}");
    assert!(!titles.iter().any(|t| says_house(t)), "{titles:?}");
}

/// A path the walk finds is named by `/` on every system: on Windows the
/// join below is `apps\Board\app.js`, which no folder carries.
#[test]
fn a_walked_path_is_named_by_slashes_everywhere() {
    let rel = Path::new("apps").join("Board").join("app.js");
    assert_eq!(as_synced(&rel), "apps/Board/app.js");
    assert!(svrngs_core::SyncPath::parse(&as_synced(&rel)).is_ok());
}

/// A directory notify left unwatched is watched once its parent is said made. Planted: `watch_made` watching nothing.
#[test]
#[cfg(target_os = "linux")]
fn a_directory_notify_left_unwatched_is_watched_once_made() {
    use notify::Watcher as _;
    let root = tempfile::tempdir().unwrap();
    let (made, under) = (root.path().join("a"), root.path().join("a/b"));
    std::fs::create_dir_all(&under).unwrap();
    let (tx, told) = std::sync::mpsc::channel();
    let mut w = notify::recommended_watcher(move |e| drop(tx.send(e))).unwrap();
    w.watch(root.path(), notify::RecursiveMode::Recursive)
        .unwrap();
    // The race's end, planted: `a` watched, `b` under it not, so a change in `b` is never told.
    w.unwatch(&under).unwrap();
    let _w = synced::watch_made(w, vec![made]);
    let file = under.join("f");
    std::fs::write(&file, b"changed").unwrap();
    let wait = std::time::Duration::from_secs(10);
    let told = loop {
        match told.recv_timeout(wait) {
            Ok(Ok(e)) if e.paths.contains(&file) => break true,
            Ok(_) => continue,
            Err(_) => break false,
        }
    };
    assert!(told, "a change in {} was never told", under.display());
}

/// A path the OS names through a linked directory is not the folder's, as in the walk; its scope still is. Planted:
/// `look_at` reading through a link.
#[test]
#[cfg(unix)]
fn a_path_named_through_a_link_is_never_the_folder_s() {
    let root = tempfile::tempdir().unwrap();
    let (dir, outside) = (root.path().join("Shared"), root.path().join("outside"));
    std::fs::create_dir_all(dir.join("own")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
    std::fs::write(dir.join("own/kept.txt"), b"kept").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("notes")).unwrap();
    let paths = ["notes/secret.txt", "notes", "own/kept.txt"]
        .map(|p| dir.join(p))
        .into();
    let (found, scopes) = Folders::look_at(&dir, &paths).unwrap();
    let found: Vec<&str> = found.iter().map(|(rel, ..)| rel.as_str()).collect();
    assert_eq!(
        found,
        ["own/kept.txt"],
        "only the file reached through the folder's own directories"
    );
    assert_eq!(scopes, ["notes", "notes/secret.txt", "own/kept.txt"]);
}
