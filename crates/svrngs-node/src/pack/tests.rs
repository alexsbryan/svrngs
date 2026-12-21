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

/// **An install writes the app's files, then source.json: name, version, license, its files' sums' SHA-256, and
/// where from.**
#[test]
fn an_install_writes_the_files_then_where_they_came_from() {
    let pack = made(&apps(), "1.2.3").unwrap();
    let from = serde_json::json!({ "pack": "https://page.invalid/get/", "key": "ab".repeat(32) });
    let held = (pack, from.clone());
    let written = installed(&held, "Money").unwrap();
    let (last, source) = written.last().unwrap();
    assert_eq!(last, SOURCE);
    let source: serde_json::Value = serde_json::from_str(source).unwrap();
    let money = &held.0.apps[0];
    let sums: String = (money.files.iter())
        .map(|(p, t)| format!("{}  {p}\n", update::hash(t.as_bytes())))
        .collect();
    let hash = update::hash(sums.as_bytes());
    let said = serde_json::json!({ "name": "Money", "version": "1.2.3", "license": "AGPL-3.0-or-later",
        "hash": hash, "from": from });
    assert_eq!(source, said);
    assert_eq!(written.len(), money.files.len() + 1);
    assert_eq!(installed(&held, "Nothing"), None);
}
