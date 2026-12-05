// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A Run kept says so and when it comes back, the keeper's words (the
/// command ends the line itself); one refused says the keeper's why and nothing else. Planted,
/// watched failing: `back` left out of the line.
#[test]
fn a_run_says_it_runs_and_when_it_comes_back_or_why_not() {
    let verified =
        r#"{"kind":"verified","unit":"coder.service","port":8101,"back":"when you log in"}"#;
    let page = started(
        "coder",
        RunView::Page,
        serde_json::from_str(verified).unwrap(),
    );
    assert_eq!(
        page.unwrap(),
        "svrngs runs coder now. It comes back when you log in."
    );
    let refused = r#"{"kind":"refused","why":"Port 8101 is in use by python3."}"#;
    let said = started(
        "coder",
        RunView::Page,
        serde_json::from_str(refused).unwrap(),
    );
    assert_eq!(said.unwrap_err(), "Port 8101 is in use by python3.");
}

/// A program svrngs runs is one row of the page's Apps on this computer,
/// its button its action and its name: Stop while it runs or starts,
/// Start once stopped or failed. Planted, watched failing: the button said
/// by `Action::verb`, "stop coder".
#[test]
fn a_run_row_s_button_names_its_action_and_the_program() {
    let row = |running: &str| {
        let kept = format!(r#"{{"name":"coder","port":8101,"status":{{"running":{running}}}}}"#);
        owned(serde_json::from_str(&kept).unwrap())
    };
    let said = |v: serde_json::Value| (v["text"].clone(), v["action"].clone(), v["button"].clone());
    use serde_json::json;
    assert_eq!(
        said(row(r#"{"since":"9:00"}"#)),
        (
            json!("Run by svrngs, since 9:00."),
            json!("stop"),
            json!("Stop coder")
        )
    );
    assert_eq!(
        said(row(r#""starting""#)),
        (json!("Starting…"), json!("stop"), json!("Stop coder"))
    );
    assert_eq!(
        said(row(r#""stopped""#)),
        (json!("Stopped."), json!("start"), json!("Start coder"))
    );
}

/// One row of Apps on this computer, of what the keeper's `list --json`
/// says of a program: its `status`, and the `rest` of its row.
fn row(status: &str, rest: &str) -> serde_json::Value {
    let kept = format!(r#"{{"name":"coder","port":8101,"status":{status}{rest}}}"#);
    owned(serde_json::from_str(&kept).unwrap())
}

/// A row says each rule set for its program after whether it runs, in the
/// keeper's own word for each: the most cores, one core said as one, the
/// most memory, and that it does not step back, only when its person
/// turned that off. With nothing set it says none of them. It carries the
/// rules and which can be set, as the keeper gave them, for its Rules; a
/// keeper that says neither gives none. Planted, watched failing: the
/// cores' sentence left out of `owned`'s `set`.
#[test]
fn a_run_row_says_each_rule_set_and_carries_what_can_be_set() {
    use serde_json::json;
    let running = r#"{"running":{"since":"9:00"}}"#;
    let can = r#""can":["first","cores","memory"]"#;
    let plain = row(running, "");
    assert_eq!(plain["text"], "Run by svrngs, since 9:00.");
    assert_eq!((&plain["rules"], &plain["can"]), (&json!({}), &json!([])));
    let set = row(
        running,
        &format!(r#","typed":{{"cores":"2","memory":"4g"}},{can}"#),
    );
    assert_eq!(
        set["text"],
        "Run by svrngs, since 9:00. At most 2 cores. At most 4g of memory."
    );
    assert_eq!(set["rules"], json!({ "cores": "2", "memory": "4g" }));
    assert_eq!(set["can"], json!(["first", "cores", "memory"]));
    let one = row(
        r#"{"running":"stopped"}"#,
        r#","typed":{"first":"off","cores":"1"}"#,
    );
    assert_eq!(
        one["text"],
        "Stopped. It does not step back for your own work. At most 1 core."
    );
    let on = row(running, r#","typed":{"first":"on","cores":"0.5"}"#);
    assert_eq!(on["text"], "Run by svrngs, since 9:00. At most 0.5 cores.");
    // A rule the keeper does not name is not read as one.
    let unknown =
        format!(r#"{{"name":"coder","port":1,"status":{running},"typed":{{"gpu":"1"}}}}"#);
    assert!(serde_json::from_str::<Kept>(&unknown).is_err());
}

/// A program whose last stop was for memory says so while it runs again.
/// One left stopped for memory says which it was and what to do: more
/// than the size its person gave it, to allow it more under Rules and
/// start it; or this computer short, with what is kept for others going
/// first, unless its person turned that off, to start it when there is
/// room. One left stopped for another reason says it keeps stopping.
/// systemd's word for left stopped reaches no row. Planted, watched
/// failing: the arm for a size set taken out, so the row said the
/// computer ran short.
#[test]
fn a_run_row_says_a_stop_for_memory_and_what_to_do() {
    let text = |status: &str, typed: &str| {
        let row = row(status, &format!(r#","typed":{typed}"#));
        assert_eq!(row["action"], "start", "{row}");
        let text = row["text"].as_str().unwrap().to_string();
        assert!(!text.contains("start-limit-hit"), "{text}");
        text
    };
    let again = row(r#"{"running":{"since":"9:00"},"stopped":"memory"}"#, "");
    assert_eq!(
        again["text"],
        "Run by svrngs, since 9:00. Its last stop was for memory."
    );
    let starting = row(r#"{"running":"starting","stopped":"memory"}"#, "");
    assert_eq!(starting["text"], "Starting… Its last stop was for memory.");
    let left = r#"{"running":{"failed":"start-limit-hit"},"stopped":"memory"}"#;
    assert_eq!(
        text(left, r#"{"memory":"64m"}"#),
        "coder kept needing more than the 64m of memory you gave it, so it was left stopped. Allow it more under Rules, then press Start coder. At most 64m of memory."
    );
    assert_eq!(
        text(left, "{}"),
        "This computer ran short of memory, and what you keep for others goes first, so coder was left stopped. Press Start coder when there is room."
    );
    assert_eq!(
        text(left, r#"{"first":"off"}"#),
        "This computer ran short of memory, so coder was left stopped. Press Start coder when there is room. It does not step back for your own work."
    );
    assert_eq!(
        text(
            r#"{"running":{"failed":"oom-kill"},"stopped":"memory"}"#,
            "{}"
        ),
        "coder was stopped for memory."
    );
    assert_eq!(
        text(r#"{"running":{"failed":"start-limit-hit"}}"#, "{}"),
        "coder keeps stopping, so it was left stopped. Check it from your terminal, then press Start coder."
    );
    assert_eq!(
        text(r#"{"running":{"failed":"exit-code"}}"#, "{}"),
        format!("coder stopped (exit-code). {RUN_UNREAD}")
    );
}

/// What the keeper answers of a program's rules is said in its words: in a
/// terminal the rules as its command prints them and the line under them,
/// or its JSON where that was asked; on the page that line alone, which
/// says what the change did. A refusal is its why, in a terminal and on
/// the page, and an answer that is neither is not read as one. Planted,
/// watched failing: the page given `said` in place of `after`.
#[test]
fn rules_are_said_in_the_keepers_words_and_a_refusal_is_its_why() {
    let rules = r#"{"kind":"rules","unit":"svrngs-keeper-coder.service","rules":{"cores":2},"restarted":false,"said":"Rules for coder:\n  cores: 2. It may use that many cores at most.","after":"coder was not restarted: it took them as it runs."}
"#;
    let said = |view, json, out: &str| ruled("coder", view, json, out.as_bytes());
    assert_eq!(
        said(RunView::Terminal, false, rules).unwrap(),
        "Rules for coder:\n  cores: 2. It may use that many cores at most.\ncoder was not restarted: it took them as it runs."
    );
    assert_eq!(
        said(RunView::Page, false, rules).unwrap(),
        "coder was not restarted: it took them as it runs."
    );
    assert_eq!(
        said(RunView::Terminal, true, rules).unwrap(),
        rules.trim_end()
    );
    let mac = r#"{"kind":"not_available","unit":"svrngs-keeper-coder","why":"not available","said":"Rules for coder:\n  first: not available","after":"To have it out of your way while you work: stop it."}"#;
    assert_eq!(
        said(RunView::Terminal, false, mac).unwrap(),
        "Rules for coder:\n  first: not available\nTo have it out of your way while you work: stop it."
    );
    let refused = r#"{"kind":"refused","why":"--cores takes a number above 0, such as 2 or 0.5 (tenths at most), or none; not 0"}"#;
    for view in [RunView::Terminal, RunView::Page] {
        assert_eq!(
            said(view, false, refused).unwrap_err(),
            "--cores takes a number above 0, such as 2 or 0.5 (tenths at most), or none; not 0"
        );
    }
    assert_eq!(said(RunView::Terminal, true, refused).unwrap(), refused);
    assert_eq!(
        said(RunView::Page, false, r#"{"kind":"kept"}"#).unwrap_err(),
        RUN_UNREAD
    );
}
