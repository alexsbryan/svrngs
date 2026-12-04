//! `svrngs-keeper refresh`, the command itself: what it answers where
//! there is nothing to render again, which is every Mac. What it does to
//! the units of programs an older Keeper kept is held through the library
//! in tests/kept.rs, with its answer in JSON.
#![cfg(unix)]

use std::process::Command;

/// With nothing kept, and on a Mac whatever is kept, refresh writes
/// nothing, asks no service manager (none is on its `PATH` here), and
/// answers so: in JSON three empty lists, which svrngs reads at each
/// start, and in words a line. A Mac says why at debug: a launch agent
/// holds no line of a program's rules, so there is none to write again.
#[test]
fn refresh_with_nothing_to_render_again_answers_so_and_asks_nothing() {
    let home = tempfile::tempdir().unwrap();
    let keeper = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_svrngs-keeper"))
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", home.path())
            .env("RUST_LOG", "debug")
            .args(args)
            .output()
            .unwrap();
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        assert!(out.status.success(), "{}", said(&out.stderr));
        (said(&out.stdout), said(&out.stderr))
    };
    let (answer, traced) = keeper(&["refresh", "--json"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&answer).unwrap(),
        serde_json::json!({"kind": "refreshed", "rendered": [], "restarted": [], "left": []})
    );
    let (words, _) = keeper(&["refresh"]);
    if cfg!(target_os = "macos") {
        assert!(traced.contains("refresh: nothing to write again on a Mac"), "{traced}");
        assert_eq!(
            words,
            "Nothing to write again on a Mac: what is kept here has no rules in its setup.\n"
        );
    } else {
        assert_eq!(
            words,
            "Every program kept here is as this svrngs-keeper writes it: nothing was changed.\n"
        );
    }
}
