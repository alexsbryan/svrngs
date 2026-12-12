// SPDX-License-Identifier: AGPL-3.0-or-later
//! Each piece contract/svrngs.yaml marks deprecated is a row of the guide's "What's going", its day and migration word
//! for word.

use svrngs_contract::DEPRECATED;

#[test]
fn each_deprecated_piece_is_in_the_guide_with_its_day_and_migration() {
    let guide = include_str!("../../../docs/guide/build.md");
    let going = guide.split("\n### What's going\n").nth(1);
    let table = going.expect("the guide says what's going").split("\n#").next();
    let rows: Vec<&str> = (table.unwrap().lines()).filter(|l| l.starts_with("| `")).collect();
    for (piece, since, migration) in DEPRECATED {
        let row = format!("| `{piece}` | {since} | {migration} |");
        assert!(
            rows.contains(&row.as_str()),
            "the guide's row:\n{row}\nits rows:\n{rows:#?}"
        );
    }
    assert_eq!(
        rows.len(),
        DEPRECATED.len(),
        "a row the document marks none of: {rows:#?}"
    );
}
