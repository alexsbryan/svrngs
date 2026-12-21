// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

fn apps() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps")
}

/// **The checkout's pack is apps/pack.txt's apps, in its order, each with its page, script, files and the kit.**
#[test]
fn the_checkout_s_pack_is_its_list_s_apps_each_with_the_kit() {
    let pack = made(&apps(), "0.0.1").unwrap();
    let names: Vec<_> = pack.apps.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Money", "Events", "Movie-Night", "Magnets"]);
    let money = &pack.apps[0];
    let kit = std::fs::read_to_string(apps().join("kit/kit.js")).unwrap();
    assert_eq!(money.file("kit.js"), Some(kit.as_str()));
    assert!(money.file("index.html").unwrap().contains("<title>"));
    assert_eq!(money.license, "AGPL-3.0-or-later");
}

/// A list line that is not four fields is refused by name, never read as fewer. Plant: a line of three.
#[test]
fn a_list_line_of_three_fields_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(LIST), "Money\texpenses\texpenses.js\n").unwrap();
    let refused = made(dir.path(), "0.0.1").unwrap_err();
    assert!(
        refused.contains("not a name, folder, license and files"),
        "{refused}"
    );
}

/// A pack naming a file that climbs out of its app's folder is refused as it is read. Plant: `../give/index.html`.
#[test]
fn a_pack_s_file_that_climbs_is_refused_as_read() {
    let pack = r#"{"version":"1","apps":[{"name":"Money","license":"x","files":[["../give/index.html","x"]]}]}"#;
    assert!(serde_json::from_str::<Pack>(pack).is_err());
    let named = r#"{"version":"1","apps":[{"name":"give/x","license":"x","files":[]}]}"#;
    assert!(
        serde_json::from_str::<Pack>(named).is_err(),
        "an app's name is one part"
    );
}

/// The SHA-256 of `files`' `SHA256SUMS`, by path, `source.json` apart, worked out here from docs/EXAMPLE_DISTRIBUTION.md.
fn summed(files: &AppFiles) -> String {
    let files: std::collections::BTreeMap<_, _> = files.iter().cloned().collect();
    let own = files.iter().filter(|(path, _)| *path != SOURCE);
    let sums: String = own
        .map(|(path, bytes)| format!("{}  {path}\n", update::hash(bytes)))
        .collect();
    update::hash(sums.as_bytes())
}

/// What `files` end with: their source.json, read.
fn source(files: &AppFiles) -> Value {
    let (last, text) = files.last().unwrap();
    assert_eq!(last, SOURCE);
    let named = files.iter().filter(|(path, _)| path == SOURCE);
    assert_eq!(named.count(), 1, "one source.json");
    serde_json::from_slice(text).unwrap()
}

/// **An install writes the app's files, look.css, then source.json.** Plant: `sourced` hashing before look.css joins.
#[test]
fn an_install_writes_the_files_then_where_they_came_from() {
    let pack = made(&apps(), "1.2.3").unwrap();
    let from = json!({ "pack": "https://page.invalid/get/", "key": "ab".repeat(32) });
    let held = (pack, from.clone());
    let written = installed(&held, "Money").unwrap();
    let said = json!({ "name": "Money", "version": "1.2.3", "license": "AGPL-3.0-or-later",
        "hash": summed(&written), "from": from });
    assert_eq!(source(&written), said);
    let money = &held.0.apps[0];
    assert_eq!(written.len(), money.files.len() + 2);
    assert!(written.contains(&look()), "svrngs's look.css among them");
    assert_eq!(installed(&held, "Nothing"), None);
}

/// **A copy keeps its origin, and its hash is its own.** Plants: the original's hash kept; source.json replaced whole.
#[test]
fn a_copy_keeps_where_an_app_came_from_and_says_who_copied_it() {
    let pack = made(&apps(), "1.2.3").unwrap();
    let from = json!({ "pack": "https://page.invalid/get/", "key": "ab".repeat(32) });
    let mut files = installed(&(pack, from.clone()), "Money").unwrap();
    // A member changed its script since, and said yes to it: the hash is of what is copied, not of what was installed.
    let script = files.iter_mut().find(|(p, _)| p == "index.js").unwrap();
    script.1 = "// changed\n".into();
    let by = json!({ "group": "g1", "by": "ana", "by_key": "k1" });
    let copy = copied(files, "Money", by.clone());
    let said = json!({ "name": "Money", "version": "1.2.3", "license": "AGPL-3.0-or-later",
        "hash": summed(&copy), "from": from, "copied": by });
    assert_eq!(source(&copy), said);

    // Copied on: the last copy's group and member, the first pack kept.
    let on = json!({ "group": "g2", "by": "bo", "by_key": "k2" });
    let again = copied(copy.clone(), "Money", on.clone());
    let mut said = source(&copy);
    said["copied"] = on;
    assert_eq!(source(&again), said);
}

/// **An app with no source.json that reads gets one, making nothing up.** Plant: `copied` writing none.
#[test]
fn a_copy_of_an_app_with_no_source_gets_one() {
    let by = json!({ "group": "g1", "by": "ana", "by_key": "k1" });
    for had in [None, Some("not json"), Some("[1]")] {
        let page = ("index.html".to_string(), Bytes::from("<title>x</title>"));
        let had = had.map(|text| (SOURCE.to_string(), Bytes::from(text)));
        let copy = copied(
            [page].into_iter().chain(had).collect(),
            "Recipes",
            by.clone(),
        );
        let said = json!({ "name": "Recipes", "hash": summed(&copy), "copied": by });
        assert_eq!(source(&copy), said);
    }
}
