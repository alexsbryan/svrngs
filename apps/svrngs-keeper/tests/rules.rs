//! `svrngs-keeper rules`, the command itself: what it prints and what
//! `--json` answers, for an app Keeper keeps no card for (a stand-in
//! Podman knows its pod, tests/podman.sh) and, on a Mac, for a program run
//! directly. What a kept program's rule does to its unit is held through
//! the library in tests/kept.rs, and a pod's in src/runtime/tests.rs.
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Output};

/// The command in a home of its own, Podman the stand-in.
fn keeper(home: &Path, args: &[&str]) -> Output {
    let bin = home.join("bin");
    if !bin.exists() {
        std::fs::create_dir_all(&bin).unwrap();
        let stand_in = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/podman.sh");
        std::os::unix::fs::symlink(stand_in, bin.join("podman")).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_svrngs-keeper"))
        .env_clear()
        .env("HOME", home)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .args(args)
        .output()
        .unwrap()
}

fn json(out: &Output) -> serde_json::Value {
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)))
}

/// A `--json` answer less its words, and those as the same command prints
/// them without `--json`: `said`, then `after`, a line each.
fn less_words(mut answer: serde_json::Value) -> (serde_json::Value, String) {
    let mut word = |key| match answer.as_object_mut().unwrap().remove(key) {
        Some(serde_json::Value::String(word)) => word,
        other => panic!("{key}: {other:?}"),
    };
    let printed = format!("{}\n{}\n", word("said"), word("after"));
    (answer, printed)
}

/// An app this computer runs for a group: its rules are read and set by
/// its name, each said in a line with its default, nothing is restarted,
/// and the change is said to wait for its next start. `--json` carries the
/// rules now and `restarted`, no unit, since Keeper keeps none for it, and
/// the words the command prints without it, for `svrngs rules` and the
/// home page to say. Planted, watched failing: `after` given empty in the
/// outcome (rules_verb.rs `ruled`, its last `Outcome::Rules`).
#[test]
fn a_given_app_s_rules_are_read_and_set_by_its_name() {
    let home = tempfile::tempdir().unwrap();
    let rules = home.path().join(".local/share/svrngs-keeper/recipes/rules.json");
    let read = keeper(home.path(), &["rules", "recipes"]);
    assert!(read.status.success(), "{}", String::from_utf8_lossy(&read.stderr));
    assert_eq!(
        String::from_utf8_lossy(&read.stdout),
        "Rules for recipes:\n  \
         first: on, the default. It steps back for your own work on this computer, and it is the first to stop if memory runs short.\n  \
         cores: none, the default. It may use every core nothing else is using.\n  \
         memory: none, the default. It may use what memory is free.\n\
         Change one with: svrngs-keeper rules recipes --first on|off --cores <n>|none --memory <size>|none\n"
    );
    assert!(!rules.exists(), "reading writes nothing");

    let set = keeper(home.path(), &["rules", "recipes", "--cores", "0.5", "--memory", "2g"]);
    assert!(set.status.success(), "{}", String::from_utf8_lossy(&set.stderr));
    assert_eq!(
        String::from_utf8_lossy(&set.stdout),
        "Rules for recipes:\n  \
         first: on, the default. It steps back for your own work on this computer, and it is the first to stop if memory runs short.\n  \
         cores: 0.5. It may use that many cores at most.\n  \
         memory: 2g. It is stopped if it takes more, and it uses no swap.\n\
         Nothing was restarted: this takes effect the next time recipes starts.\n"
    );
    assert_eq!(
        std::fs::read_to_string(&rules).unwrap(),
        "{\"cores\":0.5,\"memory\":2147483648}\n"
    );
    let (read, printed) = less_words(json(&keeper(home.path(), &["rules", "recipes", "--json"])));
    assert_eq!(
        read,
        serde_json::json!({"kind": "rules", "rules": {"cores": 0.5, "memory": 2147483648u64}, "restarted": false})
    );
    let plain = keeper(home.path(), &["rules", "recipes"]);
    assert_eq!(printed, String::from_utf8_lossy(&plain.stdout));
    let (set, printed) = less_words(json(&keeper(
        home.path(),
        &["rules", "recipes", "--json", "--cores", "none"],
    )));
    assert_eq!(
        set,
        serde_json::json!({"kind": "rules", "rules": {"memory": 2147483648u64}, "restarted": false})
    );
    assert!(
        printed.ends_with("\nNothing was restarted: this takes effect the next time recipes starts.\n"),
        "{printed}"
    );
    let same = keeper(home.path(), &["rules", "recipes", "--memory", "2048m"]);
    assert!(
        String::from_utf8_lossy(&same.stdout)
            .ends_with("These were the rules for recipes already. Nothing was changed or restarted.\n")
    );
}

/// Each refusal is in words, with `--json` as an answer the home page can
/// say, as `run --json` refuses, and without it on stderr with exit 2: a
/// rule's word that is none, a name that is neither kept nor a pod, and a
/// rules file that cannot be read. None of them writes.
#[test]
fn a_refusal_is_said_in_words_and_changes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join(".local/share/svrngs-keeper");
    let refused = |args: &[&str]| {
        let plain = keeper(home.path(), args);
        assert_eq!(plain.status.code(), Some(2), "{args:?}");
        let said = json(&keeper(home.path(), &[args, &["--json"]].concat()));
        assert_eq!(said["kind"], "refused", "{args:?}: {said}");
        let why = said["why"].as_str().unwrap().to_string();
        let stderr = String::from_utf8_lossy(&plain.stderr).into_owned();
        assert!(stderr.starts_with(&format!("svrngs-keeper: {why}")), "{stderr}");
        why
    };
    assert_eq!(
        refused(&["rules", "recipes", "--cores", "0"]),
        "--cores takes a number above 0, such as 2 or 0.5 (tenths at most), or none; not 0"
    );
    assert_eq!(
        refused(&["rules", "recipes", "--memory", "lots"]),
        "--memory takes a size above 0, such as 512m or 2g, or none; not lots"
    );
    assert_eq!(
        refused(&["rules", "recipes", "--first", "maybe"]),
        "--first takes on or off, not maybe"
    );
    assert!(
        refused(&["rules", "recipies", "--cores", "2"])
            .starts_with("svrngs-keeper keeps no program named recipies here, and Podman runs no app under that name")
    );
    assert!(!data.join("recipes").exists() && !data.join("recipies").exists());
    // A word that is no rule of this command is its usage, not a refusal.
    let unknown = keeper(home.path(), &["rules", "recipes", "--json", "--gpu", "1"]);
    assert_eq!(unknown.status.code(), Some(2));
    let said = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        said.starts_with("svrngs-keeper: unexpected rules option: --gpu")
            && said.contains(
                "svrngs-keeper rules <name> [--first on|off] [--cores <n>|none] [--memory <size>|none] [--json]"
            ),
        "{said}"
    );
    std::fs::create_dir_all(data.join("recipes")).unwrap();
    std::fs::write(data.join("recipes/rules.json"), "{\"gpu\":1}").unwrap();
    for args in [&["rules", "recipes"][..], &["rules", "recipes", "--cores", "2"]] {
        let why = refused(args);
        assert!(
            why.contains("rules.json holds recipes's rules and could not be read (unknown field `gpu`")
                && why.ends_with("Put the file right, or delete it to go back to the defaults."),
            "{why}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(data.join("recipes/rules.json")).unwrap(),
        "{\"gpu\":1}"
    );
}

/// Who is first can be turned off for a pod on Linux, where its person
/// works beside it. On a Mac the pod is inside Podman's machine, and the
/// rule is refused with what can be set.
#[test]
fn who_is_first_is_a_pod_s_rule_on_linux_and_not_on_a_mac() {
    let home = tempfile::tempdir().unwrap();
    let said = json(&keeper(home.path(), &["rules", "recipes", "--first", "off", "--json"]));
    if cfg!(target_os = "macos") {
        assert_eq!(said["kind"], "refused");
        let why = said["why"].as_str().unwrap();
        assert!(
            why.starts_with("recipes runs inside Podman's machine on this Mac")
                && why.ends_with("--cores and --memory can be set."),
            "{why}"
        );
    } else {
        assert_eq!(
            less_words(said).0,
            serde_json::json!({"kind": "rules", "rules": {"first": "off"}, "restarted": false})
        );
    }
}

/// A program run directly on a Mac has no rule it can be held to: each is
/// said as not available, and a set is refused with what its person can
/// do, nothing written.
#[cfg(target_os = "macos")]
#[test]
fn on_a_mac_a_program_run_directly_has_no_rules() {
    let home = tempfile::tempdir().unwrap();
    let agents = home.path().join("Library/LaunchAgents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(agents.join("svrngs-keeper-coder.plist"), "").unwrap();
    let read = keeper(home.path(), &["rules", "coder"]);
    assert!(read.status.success(), "{}", String::from_utf8_lossy(&read.stderr));
    let na = "not available on a Mac for a program run directly";
    let said = format!("Rules for coder:\n  first: {na}\n  cores: {na}\n  memory: {na}");
    let after =
        "To have it out of your way while you work: svrngs-keeper stop coder, and svrngs-keeper start coder after.";
    assert_eq!(
        json(&keeper(home.path(), &["rules", "coder", "--json"])),
        serde_json::json!({"kind": "not_available", "unit": "svrngs-keeper-coder", "why": na, "said": said, "after": after})
    );
    assert_eq!(String::from_utf8_lossy(&read.stdout), format!("{said}\n{after}\n"));
    for set in [["--cores", "2"], ["--memory", "2g"], ["--first", "off"]] {
        let plain = keeper(home.path(), &[&["rules", "coder"], &set[..]].concat());
        assert_eq!(plain.status.code(), Some(2));
        let said = json(&keeper(
            home.path(),
            &[&["rules", "coder", "--json"], &set[..]].concat(),
        ));
        let why = said["why"].as_str().unwrap();
        assert_eq!(said["kind"], "refused");
        assert!(
            why.starts_with("coder is run directly on this Mac, and its rules are not available there")
                && why.ends_with("svrngs-keeper stop coder, and svrngs-keeper start coder after."),
            "{why}"
        );
    }
    assert!(!home.path().join(".local/share/svrngs-keeper/coder").exists());
}
