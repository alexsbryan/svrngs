//! A held group name said in one wording by `svrngs new` and the home page (#157); the page's make and join are tested
//! in verbs/home.rs, home.test.mjs.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;

use serde_json::json;
use svrngs::cli;

/// `svrngs new` and the home page say a held name in the same words to the letter, apostrophe and date included (#157).
/// Plant: "Sam's" vs "Sam’s".
#[test]
fn the_command_and_the_page_say_a_name_held_already_in_one_wording() {
    use svrngs::group::Namesake;
    let trip = |name: &str, maker: Option<&str>, since| Namesake {
        name: name.into(),
        maker: maker.map(Into::into),
        since,
    };
    let source = harness::repo().join("crates/svrngs-node/src/home/question.js");
    let script = format!(
        "const q = await import({:?}); const [n, name] = JSON.parse(process.argv[1]); console.log(q.namesakes(n, name, 'This is'));",
        format!("file://{}", source.display())
    );
    let one = vec![trip("Trip", Some("sam"), Some(1_791_000_000))];
    let two = vec![one[0].clone(), trip("trip", None, Some(1_759_500_000))];
    for beside in [one, two] {
        let out = std::process::Command::new("node")
            .args(["--input-type=module", "-e", &script])
            .arg(json!([beside, "TRIP"]).to_string())
            .output()
            .expect("node runs");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let page = String::from_utf8_lossy(&out.stdout).trim().to_string();
        assert_eq!(cli::namesakes_said(&beside, "TRIP"), page);
    }
}
