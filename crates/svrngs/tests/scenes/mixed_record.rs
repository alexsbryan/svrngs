//! **Mixed record**: one group whose computers run this build and v1.17.1
//! agrees on who stands after the keeper's cuts, whichever build passed
//! them on, and whatever `v` a cut's line stated on its way.
//!
//! A line's `v` is in neither its id nor its signature, so a member's
//! computer can pass another's act on stating any `v`. v1.17.1 reads `v`:
//! a line above what it understands it skips (at the tag,
//! crates/svrngs-runtime/src/oplog.rs:308), and an act below its kind's
//! version it holds and does not count (crates/svrngs-core/src/authority/
//! evidence.rs:157; Eudoxia's `SourceFault::Version`). This build reads the
//! act whatever `v` its line states, and keeps and sends it at the version
//! its author stamped (`Op`, crates/svrngs-core/src/op.rs).
//!
//! Ana's computer makes Fridge and keeps it; Bo's runs v1.17.1; Cy's,
//! Dee's, Eve's and Fay's run this build. Each one's line reaches every
//! other, and all six stand on every copy. Bo's and Fay's computers stop.
//! Ana removes Dee and Eve, and Cy's copy counts both cuts. Ana's, Dee's,
//! Eve's and Cy's computers stop, and Cy's journal holds each cut as a line
//! stating another `v`, as a member's computer that rewrote it would have
//! passed it on: Dee's one below a removal's version, which v1.17.1 would
//! hold and not count, Eve's one above what v1.17.1 understands, which it
//! would skip. Cy's computer starts and stands as before. Bo's starts, and
//! can hear the cuts from Cy's alone: it stands as Cy's does, neither Dee
//! nor Eve, and skipped no line as newer. Then Cy's stops and Fay's starts,
//! and can hear the cuts from Bo's alone: Fay's copy stands as Bo's.
//!
//! The invariant it relies on: **a line is read by what its signature
//! covers, and every copy passes it on as its author stamped it**, so two
//! builds in one group agree on who stands.
//!
//! v1.17.1 runs as mixed.rs runs its last release: its own test binary as
//! its src/main.rs's `main`, made by `sh crates/svrngs/tests/scenes/
//! last-release.sh v1.17.1`, at the scenes' build relay on 127.0.0.1
//! (mixed.rs `last_release`). The scene runs by name in the whole check's
//! `mixed releases` step (`mixed_record::chromium`, scripts/check.sh).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use svrngs_core::{Journaled, SignedOp, REMOVAL_LINE_VERSION};

use crate::harness::Engine;
use crate::mixed::{hold, keys, last_release, writes};
use crate::people::{tries, Person, Scene};

/// The release this build's record must agree with.
const RELEASE: &str = "v1.17.1";

/// The highest line version v1.17.1 reads (at the tag,
/// crates/svrngs-core/src/lib.rs:789, `GUESTS_LINE_VERSION`): a line
/// stating more it skips.
const RELEASE_UNDERSTANDS: u64 = 16;

/// The names `who`'s copy of `group` says stand, and the whole read:
/// `/v1/rail/log`'s `people`, the register's (crates/svrngs-node/src/rail.rs
/// `log`, unchanged since v1.17.1).
async fn standing(who: &Person, group: &str) -> (BTreeSet<String>, Value) {
    let log = who.get(&format!("/v1/rail/log?namespace={group}")).await;
    let people = log["people"].as_array().into_iter().flatten();
    let names = people.filter_map(|p| p["person"].as_str().map(str::to_string));
    (names.collect(), log)
}

/// Within the hang guard, `who`'s copy of `group` stands as `want`; else
/// the scene fails, saying what it stands, its gaps, and where its log is.
async fn stands(who: &Person, group: &str, want: &[&str]) {
    let want: BTreeSet<String> = want.iter().map(|n| n.to_string()).collect();
    let mut seen = (BTreeSet::new(), Value::Null);
    for _ in 0..tries(Duration::from_millis(500)) {
        seen = standing(who, group).await;
        if seen.0 == want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{}'s copy of the record stands {:?}, not {want:?}; its gaps {:#}; its log is {}",
        who.name,
        seen.0,
        seen.1["gaps"],
        who.log().display()
    );
}

/// Each `remove` line in `home`'s journal of `group` whose key `restated`
/// names, rewritten to state the `v` it maps to, every other line kept as
/// it was: the cut as a member's computer that rewrote its `v` passed it
/// on, kept as it came. Its svrngs is stopped. How many lines it rewrote.
fn restate(home: &Path, group: &str, restated: &BTreeMap<String, u64>) -> usize {
    let dir = svrngs_node::group_dir_in(&home.join(".svrngs"), group).unwrap();
    let path = dir.join(SignedOp::FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    let mut rewrote = 0;
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut line: Value = serde_json::from_str(raw).unwrap();
        let named = line["key"].as_str().and_then(|k| restated.get(k)).copied();
        match named.filter(|_| line["op"] == "remove") {
            Some(v) => {
                line["v"] = v.into();
                lines.push(line.to_string());
                rewrote += 1;
            }
            None => lines.push(raw.to_string()),
        }
    }
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    rewrote
}

/// The scene played as mixed.rs plays its own, in its place
/// `target/scenes/mixed_record-chromium`, ignored: a release's recorded
/// run (docs/DESIGN.md §7), by name with `--ignored`.
///
/// Planted, to be watched failing: this commit's parent, whose `Op` kept the
/// `v` a line arrived with, so Cy's computer sends Dee's cut at 6 and Eve's
/// at 17, and Bo's copy, holding the one and skipping the other, stands
/// all six.
#[expect(
    clippy::module_inception,
    reason = "named as scene! names a scene's test, <file>::<scene>::<engine>, which docs/seams.tsv and the gate's step read"
)]
mod mixed_record {
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "run by name by scripts/check.sh: mixed releases, after last-release.sh v1.17.1"]
    async fn chromium() {
        super::mixed_record(crate::harness::Engine::Chromium).await
    }
}

async fn mixed_record(engine: Engine) {
    let scene = Scene::new("mixed_record", engine).await;
    let Some(release) = last_release(&scene, RELEASE) else {
        return;
    };
    scene.runs("Bo", Some(release));

    // Fridge forms: Ana's computer makes it and keeps it; Bo's (v1.17.1),
    // Cy's, Dee's, Eve's and Fay's join by her links. Each one's line
    // reaches every other, and all six stand on every copy.
    let (ana, fridge) = scene.founds("Ana", "Fridge").await;
    let mut joined = Vec::new();
    for name in ["Bo", "Cy", "Dee", "Eve", "Fay"] {
        let link = ana.invites(&fridge).await;
        joined.push(scene.joins(name, &link, "Fridge").await);
    }
    let Ok([bo, cy, dee, eve, fay]) = <[Person; 5]>::try_from(joined) else {
        unreachable!("five joined")
    };
    let everyone = [&ana, &bo, &cy, &dee, &eve, &fay];
    let marks: Vec<String> = everyone
        .iter()
        .map(|p| format!("{} joined", p.name))
        .collect();
    for (who, mark) in everyone.iter().zip(&marks) {
        writes(who, &fridge, mark).await;
    }
    hold(&everyone, &fridge, &marks).await;
    for who in everyone {
        stands(who, &fridge, &["Ana", "Bo", "Cy", "Dee", "Eve", "Fay"]).await;
    }
    let (dee_key, dee_person) = keys(&ana, &fridge, "Dee").await;
    let (eve_key, eve_person) = keys(&ana, &fridge, "Eve").await;

    // Bo's and Fay's computers stop, so the cuts reach them later.
    bo.stop().await;
    fay.stop().await;

    // Ana removes Dee and Eve, and Cy's copy counts both cuts.
    for name in ["Dee", "Eve"] {
        let said = (scene.command(&ana, &["remove", name, "--group", "Fridge"], "\n")).await;
        assert!(
            said.contains(&format!("{name} is no longer in Fridge.")),
            "{said}"
        );
    }
    let after = ["Ana", "Bo", "Cy", "Fay"];
    stands(&cy, &fridge, &after).await;

    // Ana's, Dee's, Eve's and Cy's computers stop, and Cy's journal holds
    // each cut stating another `v`: Dee's one below a removal's, which
    // v1.17.1 holds and does not count, Eve's one above what v1.17.1
    // understands, which it skips.
    let cy_home = cy.home.clone();
    for who in [ana, dee, eve, cy] {
        who.stop().await;
    }
    let lowered = u64::from(REMOVAL_LINE_VERSION) - 1;
    let raised = RELEASE_UNDERSTANDS + 1;
    let restated = BTreeMap::from([
        (dee_key, lowered),
        (dee_person, lowered),
        (eve_key, raised),
        (eve_person, raised),
    ]);
    let rewrote = restate(&cy_home, &fridge, &restated);
    assert_eq!(rewrote, 2, "Cy's journal holds both cuts, one line each");

    // Cy's computer starts, and reads each cut as the act it is. Bo's
    // starts, and can hear the cuts from Cy's alone: it stands as Cy's
    // does, and skipped no line as newer (v1.17.1's words for a line above
    // what it understands, its oplog.rs:314).
    let cy = scene.start("Cy", &[]).await;
    stands(&cy, &fridge, &after).await;
    let bo = scene.start("Bo", &[]).await;
    stands(&bo, &fridge, &after).await;
    let traced = std::fs::read_to_string(bo.log()).unwrap();
    assert!(
        !traced.contains("skipping op from a newer format version"),
        "Bo's {RELEASE} skipped a line as newer; its log is {}",
        bo.log().display()
    );

    // Cy's computer stops and Fay's starts, and can hear the cuts from
    // Bo's alone: Fay's copy stands as Bo's.
    cy.stop().await;
    let fay = scene.start("Fay", &[]).await;
    stands(&fay, &fridge, &after).await;
    stands(&bo, &fridge, &after).await;
    drop((bo, fay));
}
