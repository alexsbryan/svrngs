// SPDX-License-Identifier: AGPL-3.0-or-later
//! A lend's code, read from the lender's computer (source/served.rs) by the groups it reaches now, asked at each read.

use super::*;
use svrngs_node::source::{disk, Yes};

/// Plant: bo, in house alone, reads nothing once the lend reaches lab too, nor under a yes for lab alone.
#[tokio::test]
async fn a_lend_s_code_is_read_by_the_groups_it_reaches_alone() {
    let pair = Pair::new().await;
    let code = tempfile::tempdir().unwrap();
    std::fs::write(code.path().join("plotter.mjs"), "// plots\n").unwrap();
    pair.lend("plotter", 9, &[]);
    let name = LendName::parse("plotter").unwrap();
    let (root, id) = disk::root(code.path(), None).unwrap();
    let walked = disk::walk(code.path(), &root, None).unwrap();
    let yes_for = |groups: &[&str]| {
        let groups = groups.iter().map(|g| g.to_string()).collect();
        Yes::of(code.path().to_path_buf(), id, &walked, groups)
    };
    assert!(disk::keep(pair.dir.path(), &name, &yes_for(&["lab"]), 1).unwrap());
    let unasked = pair.get("/source/plotter?path=plotter.mjs", "").await;
    assert_eq!(unasked.status, 403, "{}", unasked.text);
    assert!(
        unasked.text.contains("plotter's code is shown to other groups only: ada can share it again at a terminal to show it to your group too."),
        "{}",
        unasked.text
    );
    assert!(disk::keep(pair.dir.path(), &name, &yes_for(&[NS]), 1).unwrap());
    let listed = pair.get("/source/plotter", "").await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert!(
        listed.text.contains(r#""path":"plotter.mjs""#),
        "{}",
        listed.text
    );
    let read = pair.get("/source/plotter?path=plotter.mjs", "").await;
    assert!(read.text.contains("// plots"), "{}", read.text);
    let unlisted = pair.get("/source/plotter?path=..%2Fplotter.mjs", "").await;
    assert_eq!(unlisted.status, 400, "{}", unlisted.text);
    lend::set_audience(pair.dir.path(), &name, vec!["elsewhere".into()]).unwrap();
    for asked in ["/source/plotter", "/source/plotter?path=plotter.mjs"] {
        let refused = pair.get(asked, "").await;
        assert_eq!(refused.status, 403, "{}", refused.text);
        assert!(
            refused
                .text
                .contains("You're not in a group ada lends plotter to"),
            "{}",
            refused.text
        );
        assert!(!refused.text.contains("plots"), "{}", refused.text);
    }
    pair.close().await;
}
