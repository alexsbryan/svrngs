//! A folder synced both ways (sy-1; PLAN §2): each member's change reaches the others' disks, bytes served to members
//! alone; on one wire but the Q test.
// What only the Unix-only tests here use is unused on Windows (issue #6).
#![cfg_attr(
    windows,
    allow(dead_code, unused_imports, unused_variables, unused_mut)
)]
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod common;
#[path = "common/computers.rs"]
mod computers;
#[path = "common/on_wire.rs"]
mod on_wire;
#[path = "common/timing.rs"]
mod timing;
use common::{heard, noise};
use computers::{found, round, seed, signing, start as start_quic, until_on, until_seen};
use on_wire::{get, http, start};

use std::path::Path;
use std::time::Duration;

use svrngs_node::lend::LendName;
use svrngs_node::node::Node;
use svrngs_node::{actor_of, RailAct};

/// Ana's group `films`, Ben and Cy admitted, each computer knowing where
/// the others listen, for the round and for a dial by key alike.
struct Group {
    ana: Node,
    ben: Node,
    cy: Node,
    _dirs: Vec<tempfile::TempDir>,
}

impl Group {
    async fn new() -> Self {
        let group = Group::computers().await;
        found("films", 9, &group.ana, &[(&group.ben, 2), (&group.cy, 3)]);
        group.settle().await;
        group
    }

    /// A round on each computer, so each holds what Ana's record says of
    /// who stands where: a folder is synced only where one stands.
    async fn settle(&self) {
        for node in [&self.ben, &self.cy, &self.ana] {
            round(node).await;
        }
    }

    /// [`Self::new`] over QUIC on loopback: Q's contained test.
    async fn over_quic() -> Self {
        let group = Group::computers_over_quic().await;
        found("films", 9, &group.ana, &[(&group.ben, 2), (&group.cy, 3)]);
        group.settle().await;
        group
    }

    /// [`Self::computers`] over QUIC on loopback, each knowing where the others listen.
    async fn computers_over_quic() -> Self {
        let dirs: Vec<_> = (0..3).map(|_| unpaced()).collect();
        let ana = start_quic(1, dirs[0].path()).await;
        let ben = start_quic(2, dirs[1].path()).await;
        let cy = start_quic(3, dirs[2].path()).await;
        computers::known(&[&ana, &ben, &cy]);
        for node in [&ana, &ben, &cy] {
            on_wire::served(node);
        }
        Group {
            ana,
            ben,
            cy,
            _dirs: dirs,
        }
    }

    /// [`Self::new`] at the bounds a computer ships with, a path's window of a minute ([`WINDOW`]).
    async fn as_shipped() -> Self {
        let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
        let ana = start(1, dirs[0].path()).await;
        let ben = start(2, dirs[1].path()).await;
        let cy = start(3, dirs[2].path()).await;
        let group = Group {
            ana,
            ben,
            cy,
            _dirs: dirs,
        };
        found("films", 9, &group.ana, &[(&group.ben, 2), (&group.cy, 3)]);
        group.settle().await;
        group
    }

    /// Ana's, Ben's and Cy's computers, in no group yet.
    async fn computers() -> Self {
        let dirs: Vec<_> = (0..3).map(|_| unpaced()).collect();
        let ana = start(1, dirs[0].path()).await;
        let ben = start(2, dirs[1].path()).await;
        let cy = start(3, dirs[2].path()).await;
        Group {
            ana,
            ben,
            cy,
            _dirs: dirs,
        }
    }

    async fn close(self) {
        for node in [self.ana, self.ben, self.cy] {
            node.net().close().await;
        }
    }
}

/// A data dir whose `bounds.json` sets no path window: these tests edit a path more than once a minute; pacing.rs tests
/// the window.
fn unpaced() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bounds.json"), r#"{"path_window_secs": 0}"#).unwrap();
    dir
}

/// `node`'s record API asked what the command asks it: its status and
/// its answer's text.
async fn ask(node: &Node, body: serde_json::Value) -> (u16, String) {
    let answer = http()
        .post(format!("http://{}/v1/folders", node.api_addr()))
        .asked_as_you()
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    let (status, text) = (answer.status().as_u16(), answer.text().await.unwrap());
    let read = serde_json::from_str::<(String, String)>(&text);
    (status, read.map_or(text, |(text, _)| text))
}

// ── A folder synced both ways (sy-1, the mesh-Dropbox spike) ──────────

/// `who` syncs a directory of its own named `Shared` in `films`, as
/// `share --folder <dir> --group films` asks: the directory.
async fn both_ways(who: &Node, root: &Path) -> std::path::PathBuf {
    synced_in(who, root, &seed("films", 9).id()).await
}

/// `who` syncs a directory of its own named `Shared` under `root`, in the
/// group whose id is `group`: the directory.
async fn synced_in(who: &Node, root: &Path, group: &str) -> std::path::PathBuf {
    let dir = root.join("Shared");
    std::fs::create_dir_all(&dir).unwrap();
    let said = ask(who, serde_json::json!({ "dir": dir, "group": group })).await;
    assert_eq!(said.0, 200, "{}", said.1);
    assert!(said.1.contains("\"Shared\""), "{}", said.1);
    dir
}

/// Rounds run on every node until `done`, inside the hang guard (computers.rs `until_on`).
async fn until(what: &str, group: &Group, done: impl Fn() -> bool) {
    until_on(what, &[&group.ana, &group.ben, &group.cy], done).await
}

/// [`until`], `look`'s last `Err` said (computers.rs `until_seen`).
async fn seen<S: std::fmt::Display>(what: &str, group: &Group, look: impl Fn() -> Result<(), S>) {
    until_seen(what, &[&group.ana, &group.ben, &group.cy], look).await
}

/// The contents of every file in `dir`, each once.
fn contents(dir: &Path) -> std::collections::BTreeSet<Vec<u8>> {
    let files = std::fs::read_dir(dir).unwrap().flatten();
    files.filter_map(|e| std::fs::read(e.path()).ok()).collect()
}

/// **A change by any member reaches another's directory**: write, edit, delete. Red with the node's apply out. Over
/// QUIC: the Q seam's test (CHECKS.md).
#[tokio::test]
async fn a_change_by_any_member_reaches_another_s_directory() {
    let group = Group::over_quic().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let first = noise(70_000, b"first");
    std::fs::write(ana.join("a.bin"), &first).unwrap();
    let at_ben = || std::fs::read(ben.join("a.bin")).ok();
    until("Ana's file reaches Ben", &group, || {
        at_ben().as_ref() == Some(&first)
    })
    .await;

    let edit = noise(1 << 20, b"edit");
    std::fs::write(ben.join("a.bin"), &edit).unwrap();
    let at_ana = || std::fs::read(ana.join("a.bin")).ok();
    until("Ben's edit reaches Ana", &group, || {
        at_ana().as_ref() == Some(&edit)
    })
    .await;

    std::fs::remove_file(ben.join("a.bin")).unwrap();
    until("Ben's delete reaches Ana", &group, || at_ana().is_none()).await;
    group.close().await;
}

/// **A file of many parts reaches two members whole over QUIC**, each part paced and asked of who holds it. Red:
/// the pace's tick never runs.
#[tokio::test]
async fn a_file_of_many_parts_reaches_two_members_whole() {
    let group = Group::over_quic().await;
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let ana = both_ways(&group.ana, roots[0].path()).await;
    let (ben, cy) = (
        both_ways(&group.ben, roots[1].path()).await,
        both_ways(&group.cy, roots[2].path()).await,
    );
    let bytes = noise(3 << 20, b"many parts");
    std::fs::write(ana.join("big.bin"), &bytes).unwrap();
    let at = |d: &Path| std::fs::read(d.join("big.bin")).ok().as_ref() == Some(&bytes);
    until("Ana's six parts reach Ben and Cy", &group, || {
        at(&ben) && at(&cy)
    })
    .await;
    group.close().await;
}

/// **A synced file is served by a member who did not write it, and to no one outside the group.** Red: provider asking
/// own folders only; an open gate.
#[tokio::test]
async fn a_synced_file_is_served_by_a_member_who_did_not_write_it_and_to_no_one_outside() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let bytes = noise(50_000, b"served");
    std::fs::write(ana.join("b.bin"), &bytes).unwrap();
    let held = || std::fs::read(ben.join("b.bin")).ok() == Some(bytes.clone());
    until("Ana's file reaches Ben", &group, held).await;
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());

    let cy_dir = tempfile::tempdir().unwrap().keep();
    let cy = get(&group.cy, &group.ben, hash, &cy_dir).await;
    assert_eq!(cy, Ok(50_000), "Ben serves Cy what Ana wrote");

    let dee_dir = tempfile::tempdir().unwrap();
    let dee = start(4, dee_dir.path()).await;
    let refused = get(&dee, &group.ben, hash, &dee_dir.path().join("asked")).await;
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("not admitted")),
        "Dee, in no group, is closed at the accept: {refused:?}"
    );
    dee.net().close().await;
    group.close().await;
}

/// **A link in a synced directory is not followed** (group folders' B7). Red with the walk following links: the target
/// reaches Ben as `link.bin`.
#[cfg(unix)]
#[tokio::test]
async fn a_link_in_a_synced_directory_is_not_followed() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let outside = noise(30_000, b"outside");
    std::fs::write(ra.path().join("outside.bin"), &outside).unwrap();
    std::os::unix::fs::symlink(ra.path().join("outside.bin"), ana.join("link.bin")).unwrap();
    let own = noise(20_000, b"own");
    std::fs::write(ana.join("z.bin"), &own).unwrap();
    let held = || std::fs::read(ben.join("z.bin")).ok().as_ref() == Some(&own);
    until("Ana's own file reaches Ben", &group, held).await;
    // Placed in path order, the link's version is written before `z.bin`.
    assert!(
        !contents(&ben).contains(&outside),
        "the link's target never reaches Ben: {:?}",
        std::fs::read_dir(&ben)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect::<Vec<_>>()
    );
    group.close().await;
}

/// **No file goes through a linked directory, either way.** Red with the watch and `look_at` following links:
/// `notes/secret.bin` recorded, and at Ben.
#[cfg(unix)]
#[tokio::test]
async fn a_file_reached_through_a_linked_directory_is_never_recorded_or_written() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (out_a, out_b) = (ra.path().join("outside"), rb.path().join("outside"));
    for (root, out, name) in [(&ra, &out_a, "notes"), (&rb, &out_b, "inbox")] {
        std::fs::create_dir_all(root.path().join("Shared")).unwrap();
        std::fs::create_dir_all(out).unwrap();
        std::os::unix::fs::symlink(out, root.path().join("Shared").join(name)).unwrap();
    }
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    // Ana's watch is armed once a first file of hers reaches Ben, so what follows is told, not walked.
    std::fs::write(ana.join("a.bin"), b"first").unwrap();
    until("Ana's first file reaches Ben", &group, || {
        ben.join("a.bin").exists()
    })
    .await;
    let secret = noise(30_000, b"secret");
    std::fs::write(out_a.join("secret.bin"), &secret).unwrap();
    std::fs::create_dir_all(ana.join("inbox")).unwrap();
    let sent = noise(20_000, b"sent");
    std::fs::write(ana.join("inbox/in.bin"), &sent).unwrap();
    let own = noise(20_000, b"own");
    std::fs::write(ana.join("z.bin"), &own).unwrap();
    let held = || std::fs::read(ben.join("z.bin")).ok().as_ref() == Some(&own);
    until("Ana's own file reaches Ben", &group, held).await;
    // Placed in path order, both paths are written before `z.bin`, so each would have reached Ben by now.
    let recorded = writer_of(&group.ana, "notes/secret.bin");
    let at_ben = std::fs::read(ben.join("notes/secret.bin")).ok();
    let through = std::fs::read(out_b.join("in.bin")).ok();
    assert_eq!(
        recorded, None,
        "a file outside Ana's folder is never recorded"
    );
    assert_eq!(
        at_ben, None,
        "a file outside Ana's folder never reaches Ben"
    );
    assert_eq!(
        through, None,
        "a received file is never written through Ben's link"
    );
    group.close().await;
}

/// **An idle directory wakes no step of its own:** opening it fires inotify (notify 8.2.0); svrn-docs
/// rings/demo/runs/phone-home/2026-11-20, finding 3.
#[tokio::test]
async fn an_idle_directory_wakes_no_step_of_its_own() {
    let (said, _heard) = heard("folder=debug");
    let group = Group::new().await;
    let ra = tempfile::tempdir().unwrap();
    both_ways(&group.ana, ra.path()).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let steps = log
        .lines()
        .filter(|l| l.contains("synced: a step "))
        .count();
    let woken = log
        .lines()
        .filter(|l| l.contains("the OS saying files changed"))
        .count();
    assert!(
        steps <= 3,
        "{steps} steps in 3 s idle, {woken} woken by the OS"
    );
    group.close().await;
}

/// **A hash no synced folder places is refused**, though the store may hold it. Red with the provider serving any held
/// hash (`unchecked`, B7).
#[tokio::test]
async fn a_hash_no_synced_folder_places_is_refused_though_the_store_holds_it() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let bytes = noise(40_000, b"deleted");
    std::fs::write(ana.join("d.bin"), &bytes).unwrap();
    let at_ben = || std::fs::read(ben.join("d.bin")).ok();
    until("Ana's file reaches Ben", &group, || {
        at_ben().as_ref() == Some(&bytes)
    })
    .await;
    std::fs::remove_file(ana.join("d.bin")).unwrap();
    until("Ana's delete reaches Ben", &group, || at_ben().is_none()).await;
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());
    let cy = tempfile::tempdir().unwrap();
    let asked = get(&group.cy, &group.ana, hash, cy.path()).await;
    assert!(
        asked.is_err(),
        "Ana refuses Cy a version nothing places: {asked:?}"
    );
    group.close().await;
}

/// **A hash the record stopped placing is refused at the next get** (perf-2 c), held or not. Red with the layout kept
/// past a moved record.
#[tokio::test]
async fn a_hash_the_record_stopped_placing_is_refused_at_the_next_get() {
    use svrngs_core::{Change, SyncPath};
    let (said, _heard) = heard("folder=debug");
    let group = Group::new().await;
    let ra = tempfile::tempdir().unwrap();
    let ana = both_ways(&group.ana, ra.path()).await;
    let bytes = noise(40_000, b"stopped");
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());
    std::fs::write(ana.join("s.bin"), &bytes).unwrap();
    let ns = seed("films", 9).id();
    let placed = || {
        let layout = group.ana.rail().admission(&ns).unwrap().layout();
        layout.into_iter().find(|p| p.path.as_str() == "s.bin")
    };
    let placing = || async { placed().ok_or("not placed") };
    let entry = timing::until("Ana's act places her file", placing)
        .await
        .entry;
    let first = get(
        &group.cy,
        &group.ana,
        hash,
        tempfile::tempdir().unwrap().path(),
    )
    .await;
    let deleted = svrngs_core::tests_support::Fixture {
        act: RailAct::Synced {
            folder: "Shared".into(),
            changes: vec![Change {
                path: SyncPath::parse("s.bin").unwrap(),
                now: None,
                base: Some(entry),
            }],
        },
    };
    group.ana.rail().commit(&ns, &deleted).unwrap().unwrap();
    let second = get(
        &group.cy,
        &group.ana,
        hash,
        tempfile::tempdir().unwrap().path(),
    )
    .await;
    let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
    let answers: Vec<&str> = log
        .lines()
        .filter(|l| {
            l.contains(&hash.to_string())
                && l.contains("folder: ")
                && l.contains("the dialer stands in places the hash")
        })
        .collect();
    group.close().await;
    assert_eq!(first, Ok(40_000), "Ana serves Cy her file: {answers:#?}");
    assert!(second.is_err(), "the second get is refused: {second:?}");
    assert!(
        answers.last().is_some_and(|l| l.contains("refused")),
        "the record refused it, not the store: {answers:#?}"
    );
}

/// **A step's act names its changes in the order it looks at them** (perf-2 e). Red with `buffered_unordered`: the 8 MB
/// file named after smaller ones.
#[tokio::test]
async fn a_step_s_act_names_its_changes_in_the_walk_s_order() {
    let (dir, ra) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ana = start(1, dir.path()).await;
    let ns = found("films", 9, &ana, &[]);
    let shared = ra.path().join("Shared");
    std::fs::create_dir_all(&shared).unwrap();
    for k in 0..24 {
        std::fs::write(shared.join(format!("w{k:02}.bin")), b"").unwrap();
    }
    let mut walked: Vec<String> = std::fs::read_dir(&shared)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    // Each new file waits to be still, so the step looks at it again among the paths that wait, which go by name.
    walked.sort();
    for (i, name) in walked.iter().enumerate() {
        let len = if i == 0 { 8 << 20 } else { (24 - i) << 10 };
        std::fs::write(shared.join(name), noise(len, name.as_bytes())).unwrap();
    }
    synced_in(&ana, ra.path(), &ns).await;
    let journal = ana.rail().group_dir(&ns).unwrap().join("ring_oplog.jsonl");
    let act = || {
        let text = std::fs::read_to_string(&journal).unwrap_or_default();
        let line = text
            .lines()
            .find(|l| walked.iter().all(|n| l.contains(n.as_str())));
        line.map(str::to_owned)
    };
    let line = timing::until("one act names all 24", || async { act().ok_or("none yet") }).await;
    ana.net().close().await;
    let mut named = walked.clone();
    named.sort_by_key(|n| line.find(n.as_str()));
    assert_eq!(named, walked, "the act's order is the order looked at");
}

/// **A save by rename is synced, and a directory moved whole** (perf-2 f). Red with `Modify(Name)` events dropped: the
/// save never reaches Ben.
#[tokio::test]
async fn a_save_by_rename_is_synced_and_a_directory_moved_whole() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let first = noise(20_000, b"first save");
    std::fs::write(ana.join("r.txt"), &first).unwrap();
    let at_ben = |rel: &str| std::fs::read(ben.join(rel)).ok();
    until("Ana's file reaches Ben", &group, || {
        at_ben("r.txt").as_ref() == Some(&first)
    })
    .await;
    let second = noise(21_000, b"second save");
    std::fs::write(ana.join(".r.txt.swp"), &second).unwrap();
    std::fs::rename(ana.join(".r.txt.swp"), ana.join("r.txt")).unwrap();
    let saved = || at_ben("r.txt").as_ref() == Some(&second);
    let names_at_ben = || format!("{:?}", names(&ben));
    seen("Ana's save by rename reaches Ben", &group, || {
        saved().then_some(()).ok_or_else(names_at_ben)
    })
    .await;
    let moved = ra.path().join("moved");
    std::fs::create_dir_all(&moved).unwrap();
    let (one, two) = (noise(5_000, b"one"), noise(6_000, b"two"));
    std::fs::write(moved.join("one.bin"), &one).unwrap();
    std::fs::write(moved.join("two.bin"), &two).unwrap();
    std::fs::rename(&moved, ana.join("moved")).unwrap();
    let both = || {
        at_ben("moved/one.bin").as_ref() == Some(&one)
            && at_ben("moved/two.bin").as_ref() == Some(&two)
    };
    until("a directory moved in whole reaches Ben", &group, both).await;
    std::fs::rename(ana.join("moved"), &moved).unwrap();
    let gone = || at_ben("moved/one.bin").is_none() && at_ben("moved/two.bin").is_none();
    until("a directory moved out whole leaves Ben's", &group, gone).await;
    group.close().await;
}

/// **A file written as the step takes it is sent as taken, and the next edit still arrives** (perf-2 h). Red with the
/// file taken as its earlier stat.
#[tokio::test]
async fn a_file_written_as_it_is_taken_is_sent_as_taken_and_the_next_edit_arrives() {
    // Each phase said with its time: on Windows the rewrite missed 30 rounds in a full run (run 46579519201), and alone
    // took 18.7 s and 34.3 s.
    common::traced();
    let began = std::time::Instant::now();
    let said = |what: &str| eprintln!("folders: {:.1?} {what}", began.elapsed());
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let at_ben = || std::fs::read(ben.join("big.bin")).ok();
    let first = noise(4_000, b"first");
    std::fs::write(ana.join("big.bin"), &first).unwrap();
    until("Ana's file reaches Ben", &group, || {
        at_ben().as_ref() == Some(&first)
    })
    .await;
    said("the first save reached Ben");
    // Truncated, then written while the step woken by the truncate looks.
    let file = std::fs::File::create(ana.join("big.bin")).unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    let big = noise(100 << 20, b"big");
    said("100 MiB made");
    let written = big.clone();
    tokio::task::spawn_blocking(move || std::io::Write::write_all(&mut &file, &written))
        .await
        .unwrap()
        .unwrap();
    said("100 MiB written at Ana's");
    until("Ana's rewrite reaches Ben", &group, || {
        at_ben().as_ref() == Some(&big)
    })
    .await;
    said("the rewrite reached Ben");
    let edit = noise(5_000, b"edit");
    std::fs::write(ana.join("big.bin"), &edit).unwrap();
    until("Ana's edit after it reaches Ben", &group, || {
        at_ben().as_ref() == Some(&edit)
    })
    .await;
    said("the edit reached Ben");
    group.close().await;
}

/// **A holder asleep is waited on for a bound, then the next asked** (B6). Red without
/// [`svrngs_node::node::ANSWER_WITHIN`]: Cy waits on Ana forever.
#[tokio::test]
async fn a_holder_asleep_is_waited_on_for_a_bound_then_the_next_asked() {
    let group = Group::new().await;
    let (ra, rb, rc) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let bytes = noise(60_000, b"asleep");
    std::fs::write(ana.join("e.bin"), &bytes).unwrap();
    let at = |dir: &Path| std::fs::read(dir.join("e.bin")).ok() == Some(bytes.clone());
    until("Ana's file reaches Ben", &group, || at(&ben)).await;
    // Cy's record holds Ana's act before Ana goes.
    round(&group.cy).await;
    group.ana.net().close().await;
    let t0 = std::time::Instant::now();
    let cy = both_ways(&group.cy, rc.path()).await;
    // No round: one would wait on Ana too, and Cy's record needs none.
    until_on("Cy holds Ana's file from Ben", &[], || at(&cy)).await;
    // How soon is a reading (common/timing.rs): an unbounded wait on Ana
    // holds nothing at all, which `until_on` fails above.
    timing::timing("held-from-the-next", t0.elapsed(), None);
    for node in [&group.ben, &group.cy] {
        node.net().close().await;
    }
}

/// **Both sides of a conflict are kept**: one under the file's name, one beside it. Red with a path's first head alone
/// placed (sy-1's `later-wins`).
#[tokio::test]
async fn both_sides_of_a_conflict_are_kept() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let first = noise(10_000, b"before");
    std::fs::write(ana.join("c.bin"), &first).unwrap();
    let held = || std::fs::read(ben.join("c.bin")).ok().as_ref() == Some(&first);
    until("Ana's file reaches Ben", &group, held).await;

    let (by_ana, by_ben) = (noise(11_000, b"ana"), noise(12_000, b"ben"));
    std::fs::write(ana.join("c.bin"), &by_ana).unwrap();
    std::fs::write(ben.join("c.bin"), &by_ben).unwrap();
    let both: std::collections::BTreeSet<_> = [by_ana, by_ben].into();
    let kept = || contents(&ana) == both && contents(&ben) == both;
    let listed = || format!("Ana's {:?}, Ben's {:?}", names(&ana), names(&ben));
    seen("both edits in both directories", &group, || {
        kept().then_some(()).ok_or_else(listed)
    })
    .await;
    group.close().await;
}

/// **An edit that loses its path to one already in the record is kept beside it.** Planted: a step tagging only what
/// it holds at its end.
#[tokio::test]
async fn an_edit_that_loses_its_path_to_one_already_recorded_is_kept_beside_it() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let first = noise(10_000, b"before");
    std::fs::write(ana.join("c.bin"), &first).unwrap();
    let held = || std::fs::read(ben.join("c.bin")).ok().as_ref() == Some(&first);
    until("Ana's file reaches Ben", &group, held).await;
    // The entry whose key sorts first keeps the path (svrngs-core synced.rs `layout`): the other loses it.
    let (ana_key, ben_key) = (actor_of(&signing(1)), actor_of(&signing(2)));
    let (loser, at_winner, at_loser, root) = match ana_key < ben_key {
        true => (&group.ben, &ana, &ben, rb.path()),
        false => (&group.ana, &ben, &ana, ra.path()),
    };
    let (status, said) = stop_sharing(loser, at_loser).await;
    assert_eq!(status, 200, "{said}");
    let (by_winner, by_loser) = (noise(11_000, b"winner"), noise(12_000, b"loser"));
    std::fs::write(at_winner.join("c.bin"), &by_winner).unwrap();
    let key = std::cmp::min(ana_key.clone(), ben_key.clone());
    until("the winner's edit is in the loser's record", &group, || {
        writer_of(loser, "c.bin").as_ref() == Some(&key)
    })
    .await;
    // Edited while stopped, so sharing again sends it with the record already holding the winner's.
    std::fs::write(at_loser.join("c.bin"), &by_loser).unwrap();
    both_ways(loser, root).await;
    let both: std::collections::BTreeSet<_> = [by_winner, by_loser].into();
    let kept = || contents(&ana) == both && contents(&ben) == both;
    let listed = || format!("Ana's {:?}, Ben's {:?}", names(&ana), names(&ben));
    seen("both edits in both directories", &group, || {
        kept().then_some(()).ok_or_else(listed)
    })
    .await;
    group.close().await;
}

/// **A file on disk with the bytes the record places there is adopted, not resent.** Red sent with no base: `a
/// (conflict ana).md`.
#[tokio::test]
async fn a_file_already_on_disk_with_the_placed_bytes_is_adopted_not_resent() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let note = noise(5_000, b"the same note on both computers");
    let ana = both_ways(&group.ana, ra.path()).await;
    std::fs::write(ana.join("a.md"), &note).unwrap();
    // The plant: Ben holds the same bytes at the same path before he shares, as a vault copied by hand would.
    std::fs::create_dir_all(rb.path().join("Shared")).unwrap();
    std::fs::write(rb.path().join("Shared/a.md"), &note).unwrap();
    let rc = tempfile::tempdir().unwrap();
    let cy = both_ways(&group.cy, rc.path()).await;
    let at_cy = || std::fs::read(cy.join("a.md")).ok().as_ref() == Some(&note);
    until("Ana's note placed, as at Cy", &group, at_cy).await;
    let ben = both_ways(&group.ben, rb.path()).await;
    // Ben's later file follows whatever his first step sent; once it reaches Ana, so has any resend of a.md.
    std::fs::write(ben.join("b.md"), b"later").unwrap();
    until("Ben's later file reaches Ana", &group, || {
        ana.join("b.md").exists()
    })
    .await;
    group.settle().await;
    let both: std::collections::BTreeSet<String> = ["a.md".into(), "b.md".into()].into();
    assert_eq!((names(&ana), names(&ben)), (both.clone(), both));
    group.close().await;
}

/// Appends `who`'s next act after their last in `on`'s journal, signed as theirs, as an older build could write it:
/// the act.
fn act_as(on: &Node, who: u8, act: RailAct) -> svrngs_core::Op<svrngs_core::SignedOp> {
    use svrngs_core::{tests_support::after_in, Op, SignedOp};
    let ns = seed("films", 9).id();
    let journal = on.rail().group_dir(&ns).unwrap().join("ring_oplog.jsonl");
    let key = actor_of(&signing(who));
    let last: Op<SignedOp> = std::fs::read_to_string(&journal)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<Op<SignedOp>>(l).unwrap())
        .rfind(|op| op.actor == key)
        .unwrap();
    let held = after_in(&ns, &signing(who), &last, last.ts_unix + 1, act);
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .unwrap();
    let line = serde_json::to_string(&held).unwrap();
    std::io::Write::write_all(&mut file, format!("{line}\n").as_bytes()).unwrap();
    held
}

/// **Plugin code is never sent, taken or deleted; other settings sync.** Red always syncing: Ana sends hers, takes
/// Cy's; unfiltered, Ben's held one goes.
#[tokio::test]
async fn an_app_s_plugin_code_is_never_sent_taken_or_deleted_and_its_settings_sync() {
    use svrngs_core::{Change, ContentHash, Entry, Placed, SyncPath};
    let group = Group::new().await;
    let (ra, rb, rc) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (ana, cy) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.cy, rc.path()).await,
    );
    let at = |dir: &Path, rel: &str, bytes: &[u8]| {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::write(dir.join(rel), bytes).unwrap();
    };
    at(&ana, ".obsidian/app.json", b"{\"theme\":\"dark\"}");
    at(&ana, ".obsidian/plugins/p/main.js", b"plugin code");
    at(&ana, ".obsidian/Snippets/s.css", b"a snippet");
    let code = noise(4_000, b"bytes a plugin path is placed with");
    at(&cy, "c.md", &code);
    let settings = || cy.join(".obsidian/app.json").exists() && ana.join("c.md").exists();
    until(
        "Ana's settings reach Cy, and Cy's note Ana",
        &group,
        settings,
    )
    .await;

    // The plant: Cy's act placing plugin code, its bytes the note's, so any copy that takes it can fetch them.
    let path = SyncPath::parse(".obsidian/Plugins/x/main.js").unwrap();
    let hash = ContentHash::from_bytes(*blake3::hash(&code).as_bytes());
    let now = Some((hash, code.len() as u64));
    let change = Change {
        path: path.clone(),
        now,
        base: None,
    };
    let act = RailAct::Synced {
        folder: "Shared".into(),
        changes: vec![change],
    };
    let placed = act_as(&group.ana, 3, act);
    // Ben held that version before this release: on his disk, and in his kept state.
    let ben = rb.path().join("Shared");
    at(&ben, path.as_str(), &code);
    let entry = Entry {
        key: actor_of(&signing(3)),
        seq: placed.kind.seq,
        path: path.clone(),
    };
    let p = Placed {
        folder: "Shared".into(),
        path: path.clone(),
        hash,
        size: code.len() as u64,
        entry,
        beside: false,
    };
    let mtime = std::fs::metadata(ben.join(path.as_str()))
        .unwrap()
        .modified()
        .unwrap();
    let kept = serde_json::json!({ path.as_str(): { "p": p, "mtime": mtime } });
    let id = seed("films", 9).id();
    let state = group
        .ben
        .rail()
        .root()
        .join(format!("synced-{id}-Shared.json"));
    std::fs::write(&state, kept.to_string()).unwrap();
    both_ways(&group.ben, rb.path()).await;

    // A step ends before the next starts: once Ana's second file lands, her first step after the plant has ended.
    for name in ["later.md", "last.md"] {
        at(&ana, name, name.as_bytes());
        let landed = || ben.join(name).exists() && cy.join(name).exists();
        until("Ana's later file reaches Ben and Cy", &group, landed).await;
    }
    group.settle().await;
    let layout = group.ana.rail().admission(&id).unwrap().layout();
    let paths: Vec<String> = layout
        .iter()
        .map(|p| p.path.as_str().to_lowercase())
        .collect();
    assert!(
        !paths
            .iter()
            .any(|p| p.contains("/p/main.js") || p.contains("s.css")),
        "never sent: {paths:?}"
    );
    assert!(
        paths.contains(&path.as_str().to_lowercase()),
        "Ben's held copy is not sent as a delete: {paths:?}"
    );
    assert!(
        !ana.join(path.as_str()).exists(),
        "Ana never takes the placed plugin"
    );
    for dir in [&ben, &cy] {
        assert!(
            dir.join(".obsidian/app.json").exists(),
            "settings sync to {dir:?}"
        );
        assert!(
            !dir.join(".obsidian/plugins/p/main.js").exists(),
            "{dir:?} gets no plugin"
        );
        assert!(
            !dir.join(".obsidian/Snippets/s.css").exists(),
            "{dir:?} gets no snippet"
        );
    }
    assert_eq!(
        std::fs::read(ben.join(path.as_str())).unwrap(),
        code,
        "Ben's own copy is never deleted"
    );
    group.close().await;
}

// ── Stopping a folder on one computer (canon can-9694ce11928b, choice 2) ──

/// `node` asked to stop sharing `dir`, as `share --folder <dir> --stop` asks: its status and its answer's text.
async fn stop_sharing(node: &Node, dir: &Path) -> (u16, String) {
    let answer = http()
        .post(format!(
            "http://{}{}",
            node.api_addr(),
            svrngs_node::folder::STOP_ROUTE
        ))
        .asked_as_you()
        .json(&serde_json::json!({ "dir": dir }))
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.text().await.unwrap())
}

/// The entry key `node`'s record places at `path` in films's folder, or none.
fn writer_of(node: &Node, path: &str) -> Option<String> {
    let layout = node
        .rail()
        .admission(&seed("films", 9).id())
        .unwrap()
        .layout();
    layout
        .into_iter()
        .find(|p| p.path.as_str() == path && !p.beside)
        .map(|p| p.entry.key)
}

/// **Stopping writes no act and deletes nothing; sharing again resends nothing.** Red with the loop left running: c.bin
/// reaches Ana.
#[tokio::test]
async fn a_stopped_folder_writes_no_act_deletes_nothing_and_resumes_without_resending() {
    let group = Group::new().await;
    let (ra, rb, rc) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let cy = both_ways(&group.cy, rc.path()).await;
    let first = noise(20_000, b"before the stop");
    std::fs::write(ana.join("a.bin"), &first).unwrap();
    until("Ana's file reaches Ben", &group, || {
        ben.join("a.bin").exists()
    })
    .await;

    let (status, said) = stop_sharing(&group.ben, &ben).await;
    assert_eq!(status, 200, "{said}");
    assert!(said.contains("\"Shared\""), "{said}");
    let id = seed("films", 9).id();
    let ben_key = actor_of(&signing(2));
    let mark = |n: &Node| n.rail().digest(&id).unwrap().get(&ben_key).cloned();
    let stopped_at = mark(&group.ana);
    std::fs::write(ben.join("c.bin"), b"written while stopped").unwrap();
    std::fs::write(ana.join("b.bin"), b"written by Ana meanwhile").unwrap();
    until("control: Ana's new file reaches Cy", &group, || {
        cy.join("b.bin").exists()
    })
    .await;
    group.settle().await;
    assert!(
        !ben.join("b.bin").exists(),
        "a stopped folder takes nothing"
    );
    assert!(!ana.join("c.bin").exists(), "nor sends anything");
    assert_eq!(mark(&group.ana), stopped_at, "stopping wrote no act");
    assert_eq!(
        std::fs::read(ben.join("a.bin")).unwrap(),
        first,
        "nor deleted a file here"
    );
    assert!(
        ana.join("a.bin").exists() && cy.join("a.bin").exists(),
        "nor anywhere else"
    );
    let again = stop_sharing(&group.ben, &ben).await;
    assert_eq!(again.0, 409, "a folder not shared is said so: {}", again.1);
    assert!(
        again.1.contains("is not a folder this computer shares"),
        "{}",
        again.1
    );

    both_ways(&group.ben, rb.path()).await;
    let caught_up = || ben.join("b.bin").exists() && ana.join("c.bin").exists();
    until(
        "sharing again takes and sends what changed meanwhile",
        &group,
        caught_up,
    )
    .await;
    group.settle().await;
    assert_eq!(
        writer_of(&group.ana, "a.bin"),
        Some(actor_of(&signing(1))),
        "a.bin is not resent"
    );
    let conflicted = |d: &Path| {
        names(d)
            .into_iter()
            .filter(|n| n.contains("(conflict"))
            .count()
    };
    assert_eq!(
        (conflicted(&ana), conflicted(&ben)),
        (0, 0),
        "{:?} {:?}",
        names(&ana),
        names(&ben)
    );
    group.close().await;
}

/// Whether `node`'s /v1/groups says `dir`, a folder of films here, is gone (surface.rs `vanished`).
async fn said_gone(node: &Node, dir: &Path) -> Result<(), String> {
    let answer = http()
        .get(format!("http://{}/v1/groups", node.api_addr()))
        .asked_as_you()
        .send()
        .await;
    let groups: serde_json::Value = answer.unwrap().json().await.unwrap();
    let vanished = groups["groups"][0]["vanished"].clone();
    let named = vanished
        .as_array()
        .is_some_and(|v| v.iter().any(|d| d.as_str() == dir.to_str()));
    named
        .then_some(())
        .ok_or_else(|| format!("vanished: {vanished}"))
}

/// **A folder whose directory is gone deletes nothing, and syncs again once back.** Red with no refusal: Ana loses
/// a.bin; unwatched: later.txt.
#[tokio::test]
async fn a_folder_whose_directory_is_gone_deletes_nothing_and_syncs_again_once_back() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let only = noise(10_000, b"the only file");
    std::fs::write(ana.join("a.bin"), &only).unwrap();
    until("Ana's file reaches Ben", &group, || {
        ben.join("a.bin").exists()
    })
    .await;
    // The plant: a one-file folder's directory gone while svrngs runs, as an unplugged disk's.
    std::fs::remove_dir_all(&ben).unwrap();
    timing::until("Ben's home page says his folder is gone", || {
        said_gone(&group.ben, &ben)
    })
    .await;
    group.settle().await;
    assert!(
        ana.join("a.bin").exists(),
        "Ana keeps it: {:?}",
        names(&ana)
    );

    // Plugged in again: the directory back with its file, and one more written while it was away.
    std::fs::create_dir_all(&ben).unwrap();
    std::fs::write(ben.join("a.bin"), &only).unwrap();
    std::fs::write(ben.join("away.txt"), b"written while it was away").unwrap();
    until("what was written away reaches Ana", &group, || {
        ana.join("away.txt").exists()
    })
    .await;
    std::fs::write(ben.join("later.txt"), b"written once it was back").unwrap();
    until(
        "a file written once back reaches Ana by its file event",
        &group,
        || ana.join("later.txt").exists(),
    )
    .await;
    assert!(
        said_gone(&group.ben, &ben).await.is_err(),
        "no longer said gone"
    );
    group.close().await;
}

/// **A folder's directory on another device than shared, an empty mount point, deletes nothing.** Red with the
/// device unchecked: Ana loses a.bin.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_on_another_device_than_shared_deletes_nothing_for_the_group() {
    use std::os::unix::fs::MetadataExt as _;
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    std::fs::write(ana.join("a.bin"), noise(10_000, b"on the disk")).unwrap();
    until("Ana's file reaches Ben", &group, || {
        ben.join("a.bin").exists()
    })
    .await;
    // The plant: a test can't mount, so the kept device is another, as a mount point's parent disk differs from it.
    let id = seed("films", 9).id();
    let kept = group
        .ben
        .rail()
        .root()
        .join(format!("synced-{id}-Shared.device"));
    let real = std::fs::metadata(&ben).unwrap().dev();
    std::fs::write(&kept, (real + 1).to_string()).unwrap();
    std::fs::remove_file(ben.join("a.bin")).unwrap();
    timing::until("Ben's home page says his folder's disk is gone", || {
        said_gone(&group.ben, &ben)
    })
    .await;
    group.settle().await;
    assert!(
        ana.join("a.bin").exists(),
        "Ana keeps it: {:?}",
        names(&ana)
    );
    group.close().await;
}

// ── Several versions of a file, settled on the home page (canon can-9694ce11928b, choice 1) ──

/// `body` posted to `node`'s home page at `path`, as its own page posts it, with its origin's proof: status and text.
async fn on_home(node: &Node, path: &str, body: &serde_json::Value) -> (u16, String) {
    let home = format!("svrngs.localhost:{}", node.api_addr().port());
    let text = body.to_string();
    let answer = http()
        .post(format!("http://{}{path}", node.api_addr()))
        .header("host", &home)
        .headers(on_wire::proved(node, None, "POST", path, &text).await)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .header("content-type", "application/json")
        .body(text)
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.text().await.unwrap())
}

/// The paths with several versions `node`'s /v1/groups lists for films, each with its versions' places.
async fn conflicts(node: &Node) -> serde_json::Value {
    let answer = http()
        .get(format!("http://{}/v1/groups", node.api_addr()))
        .asked_as_you()
        .send()
        .await;
    let groups: serde_json::Value = answer.unwrap().json().await.unwrap();
    groups["groups"][0]["conflicts"].clone()
}

/// **Keep this one and Keep both settle a file's versions everywhere, on the home page alone.** Red with the route
/// on the members' protocol.
#[tokio::test]
async fn a_file_s_versions_are_settled_on_the_home_page_and_never_over_the_network() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    for name in ["c.json", "d.json"] {
        std::fs::write(ana.join(name), noise(9_000, name.as_bytes())).unwrap();
    }
    until("Ana's files reach Ben", &group, || {
        ben.join("c.json").exists() && ben.join("d.json").exists()
    })
    .await;
    for name in ["c.json", "d.json"] {
        std::fs::write(ana.join(name), noise(9_100, b"ana")).unwrap();
        std::fs::write(ben.join(name), noise(9_200, b"ben")).unwrap();
    }
    // A fetch's `.partial` is no copy yet (confined.rs `copy` renames it in), though its name counted as one.
    let placed = |d: &Path| names(d).iter().filter(|n| !n.ends_with(".partial")).count();
    let four = || placed(&ana) == 4 && placed(&ben) == 4;
    until("both versions of each in both directories", &group, four).await;
    let listed = conflicts(&group.ana).await;
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 2, "{listed:?}");
    let c = listed.iter().find(|c| c["path"] == "c.json").unwrap();
    let beside = c["copies"][1].as_str().unwrap().to_string();
    assert_eq!(c["copies"][0], "c.json", "the one at the path first: {c}");
    assert_eq!(c["dir"], ana.to_str().unwrap());
    let chosen = std::fs::read(ana.join(&beside)).unwrap();

    let keep = |path: &str, keep: Option<&str>| serde_json::json!({ "group": seed("films", 9).id(), "dir": ana, "path": path, "keep": keep });
    // Over the members' protocol, as Ben's computer could ask Ana's: never answered.
    let bridge = on_wire::bridge_as(&signing(2), &group.ana, svrngs_core::alpn::Alpn::Member).await;
    let asked = http()
        .post(format!("http://{}/folder/keep", bridge.local_addr()))
        .json(&keep("c.json", Some(&beside)));
    let refused = asked.send().await.unwrap().status();
    assert!(
        !refused.is_success(),
        "the members' protocol settles nothing: {refused}"
    );
    assert_eq!(
        conflicts(&group.ana).await.as_array().unwrap().len(),
        2,
        "still both"
    );

    let kept = on_home(&group.ana, "/folder/keep", &keep("c.json", Some(&beside))).await;
    assert_eq!(kept.0, 204, "{}", kept.1);
    let both = on_home(&group.ana, "/folder/keep", &keep("d.json", None)).await;
    assert_eq!(both.0, 204, "{}", both.1);
    let settled = || {
        let one = |d: &Path| {
            std::fs::read(d.join("c.json")).ok() == Some(chosen.clone())
                && !d.join(&beside).exists()
        };
        one(&ana) && one(&ben) && names(&ana).len() == 3 && names(&ben).len() == 3
    };
    until(
        "c.json is the chosen version everywhere, d.json's two kept",
        &group,
        settled,
    )
    .await;
    group.settle().await;
    assert_eq!(
        conflicts(&group.ana).await,
        serde_json::json!([]),
        "nothing left to choose"
    );
    let again = on_home(&group.ana, "/folder/keep", &keep("c.json", Some("c.json"))).await;
    assert_eq!(again.0, 403, "{}", again.1);
    assert!(again.1.contains("has one version now"), "{}", again.1);
    group.close().await;
}

/// **A file received is held at the path it came by**, however the disk cases it. Planted: Ben's `Notes` named
/// `notes`; red sent `notes/x.md`.
#[tokio::test]
async fn a_file_received_is_held_at_the_path_it_came_by() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    std::fs::create_dir_all(ana.join("Notes")).unwrap();
    std::fs::write(ana.join("Notes/x.md"), b"ana's note").unwrap();
    until("Ana's note reaches Ben", &group, || {
        ben.join("Notes/x.md").exists()
    })
    .await;
    // The plant: Ben's disk names the file `notes/x.md`, as one that ignores case does where `notes/` was already.
    std::fs::rename(ben.join("Notes"), ben.join("notes")).unwrap();
    if !ben.join("Notes/x.md").exists() {
        // A disk that keeps case: the same file by both names, as the other disk reads it.
        std::fs::create_dir(ben.join("Notes")).unwrap();
        std::fs::hard_link(ben.join("notes/x.md"), ben.join("Notes/x.md")).unwrap();
    }
    std::fs::write(ben.join("later.md"), b"later").unwrap();
    until("Ben's later file reaches Ana", &group, || {
        ana.join("later.md").exists()
    })
    .await;
    group.settle().await;
    let ns = seed("films", 9).id();
    let layout = group.ana.rail().admission(&ns).unwrap().layout();
    let paths: std::collections::BTreeSet<String> =
        layout.into_iter().map(|p| p.path.into()).collect();
    assert_eq!(paths, ["Notes/x.md".into(), "later.md".into()].into());
    group.close().await;
}

// ── A synced folder is one group's (syp-4 a) ──────────────────────────

/// Whether `at` holds `bytes`; else what it holds, and how often `held` was asked.
fn lands(at: &Path, bytes: &[u8], held: &Held) -> Result<(), String> {
    match std::fs::read(at) {
        Ok(got) if got == bytes => Ok(()),
        got => Err(format!(
            "{:?} bytes; asked {} times",
            got.map(|g| g.len()),
            held.asked()
        )),
    }
}

/// The names of the files in `dir`.
fn names(dir: &Path) -> std::collections::BTreeSet<String> {
    let files = std::fs::read_dir(dir).unwrap().flatten();
    let names = files.map(|e| e.file_name().to_string_lossy().into_owned());
    // A fetch half written is no file yet (confined.rs names it `.svrngs-<nonce>.partial` beside its path).
    names
        .filter(|n| !(n.starts_with(".svrngs-") && n.ends_with(".partial")))
        .collect()
}

/// **A synced folder is one group's**: files reach only that group's members and directories. Red with the per-group
/// rule out, as sy-1 had it.
#[tokio::test]
async fn a_synced_folder_is_one_group_s() {
    let group = Group::computers().await;
    let films = found("films", 9, &group.ana, &[(&group.ben, 2)]);
    let house = found("house", 7, &group.ana, &[(&group.cy, 3)]);
    group.settle().await;
    let roots: Vec<_> = (0..4).map(|_| tempfile::tempdir().unwrap()).collect();
    let ana_films = synced_in(&group.ana, roots[0].path(), &films).await;
    let ana_house = synced_in(&group.ana, roots[1].path(), &house).await;
    let ben = synced_in(&group.ben, roots[2].path(), &films).await;
    let cy = synced_in(&group.cy, roots[3].path(), &house).await;

    let by_ana = noise(30_000, b"films");
    std::fs::write(ana_films.join("f.bin"), &by_ana).unwrap();
    let by_cy = noise(20_000, b"house");
    std::fs::write(cy.join("h.bin"), &by_cy).unwrap();
    let arrived = || {
        std::fs::read(ben.join("f.bin")).ok().as_ref() == Some(&by_ana)
            && std::fs::read(ana_house.join("h.bin")).ok().as_ref() == Some(&by_cy)
    };
    until("each file reaches its group", &group, arrived).await;
    // Three steps more, for what would arrive where it must not.
    for _ in 0..3 {
        group.settle().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let one = |dir: &Path, name: &str| names(dir) == [name.to_string()].into();
    assert!(
        one(&ana_films, "f.bin"),
        "Ana's films: {:?}",
        names(&ana_films)
    );
    assert!(
        one(&ana_house, "h.bin"),
        "Ana's house: {:?}",
        names(&ana_house)
    );
    assert!(one(&ben, "f.bin"), "Ben's films: {:?}", names(&ben));
    assert!(one(&cy, "h.bin"), "Cy's house: {:?}", names(&cy));

    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&by_ana).as_bytes());
    let asked = tempfile::tempdir().unwrap();
    let to_cy = get(&group.cy, &group.ana, hash, &asked.path().join("cy")).await;
    assert!(to_cy.is_err(), "Ana refuses Cy her films file: {to_cy:?}");
    let to_ben = get(&group.ben, &group.ana, hash, &asked.path().join("ben")).await;
    assert_eq!(to_ben, Ok(30_000), "Ana serves Ben her films file");
    group.close().await;
}

// ── One blob per get, the one `serves` allows ─────────────────────────

/// Ana in `films` with Ben, in `house` with Cy, over QUIC: her films file, which `serves` refuses Cy, and both house
/// directories.
struct Beside {
    group: Group,
    films: iroh_blobs::Hash,
    ana_house: std::path::PathBuf,
    cy_house: std::path::PathBuf,
    _roots: Vec<tempfile::TempDir>,
}

async fn films_beside_house() -> Beside {
    let group = Group::computers_over_quic().await;
    let films_ns = found("films", 9, &group.ana, &[(&group.ben, 2)]);
    let house = found("house", 7, &group.ana, &[(&group.cy, 3)]);
    group.settle().await;
    let roots: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let ana_films = synced_in(&group.ana, roots[0].path(), &films_ns).await;
    let ana_house = synced_in(&group.ana, roots[1].path(), &house).await;
    let cy_house = synced_in(&group.cy, roots[2].path(), &house).await;
    let bytes = noise(300_000, b"films alone");
    std::fs::write(ana_films.join("f.bin"), &bytes).unwrap();
    let films = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());
    let placed = || {
        let layout = group.ana.rail().admission(&films_ns).unwrap().layout();
        layout.iter().any(|p| p.path.as_str() == "f.bin")
    };
    until("Ana's act places her films file", &group, placed).await;
    Beside {
        group,
        films,
        ana_house,
        cy_house,
        _roots: roots,
    }
}

/// A fresh store of Cy's under `dir`, and her own connection to Ana's provider.
async fn cy_to_ana(
    at: &Beside,
    dir: &Path,
) -> (iroh_blobs::store::fs::FsStore, iroh::endpoint::Connection) {
    let store = iroh_blobs::store::fs::FsStore::load(dir).await.unwrap();
    let ana = at.group.ana.endpoint().id();
    let conn = at.group.cy.endpoint().connect(ana, iroh_blobs::ALPN).await;
    (store, conn.expect("Cy, in Ana's house, is admitted"))
}

/// What of `hash` `store` holds, verified, as chunk ranges.
async fn held(
    store: &iroh_blobs::store::fs::FsStore,
    hash: iroh_blobs::Hash,
) -> iroh_blobs::protocol::ChunkRanges {
    store.observe(hash).await.unwrap().ranges
}

/// **A get of many is refused, whatever it names**: svrngs never asks one. Red with `get_many` at the mask's default.
#[tokio::test]
async fn a_get_of_many_is_refused_whatever_it_names() {
    use iroh_blobs::protocol::{ChunkRanges, ChunkRangesSeq, GetManyRequest};
    let at = films_beside_house().await;
    let dir = tempfile::tempdir().unwrap();
    let (store, conn) = cy_to_ana(&at, dir.path()).await;
    let many = GetManyRequest::new(
        vec![at.films],
        ChunkRangesSeq::from_ranges([ChunkRanges::all()]),
    );
    let got = tokio::time::timeout(
        timing::HANG_GUARD,
        store.remote().execute_get_many(conn, many),
    )
    .await;
    let got = got.expect("an answer inside the hang guard");
    let kept = held(&store, at.films).await;
    at.group.close().await;
    assert!(got.is_err(), "Ana refuses Cy a get of many: {got:?}");
    assert!(
        kept.is_empty(),
        "no byte of the films file reaches Cy: {kept:?}"
    );
}

/// **A get asks one blob, never what a sequence names**, its root placed or not. Red with the ranges unread.
#[tokio::test]
async fn a_get_asks_one_blob_never_what_a_sequence_names() {
    use iroh_blobs::protocol::{ChunkRanges, ChunkRangesSeq, GetRequest};
    let at = films_beside_house().await;
    std::fs::write(at.cy_house.join("seq.bin"), at.films.as_bytes()).unwrap();
    let at_ana = || {
        std::fs::read(at.ana_house.join("seq.bin")).ok().as_deref()
            == Some(&at.films.as_bytes()[..])
    };
    until("Cy's sequence reaches Ana", &at.group, at_ana).await;
    let seq = iroh_blobs::Hash::from_bytes(*blake3::hash(at.films.as_bytes()).as_bytes());

    let (dir, whole) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (store, conn) = cy_to_ana(&at, dir.path()).await;
    let ranges = ChunkRangesSeq::from_ranges([ChunkRanges::all(), ChunkRanges::all()]);
    let asked = store
        .remote()
        .execute_get(conn, GetRequest::new(seq, ranges));
    let got = tokio::time::timeout(timing::HANG_GUARD, asked).await;
    let got = got
        .expect("an answer inside the hang guard")
        .map(|s| s.payload_bytes_read);
    let kept = held(&store, at.films).await;
    let (blob, conn) = cy_to_ana(&at, whole.path()).await;
    let one = tokio::time::timeout(
        timing::HANG_GUARD,
        blob.remote().execute_get(conn, GetRequest::blob(seq)),
    )
    .await;
    let one = one
        .expect("an answer inside the hang guard")
        .map(|s| s.payload_bytes_read);
    at.group.close().await;
    assert!(got.is_err(), "Ana refuses Cy a get past the root: {got:?}");
    assert!(
        kept.is_empty(),
        "no byte of the films file reaches Cy: {kept:?}"
    );
    assert_eq!(
        one.ok(),
        Some(32),
        "the root alone, which house places, is Cy's to get"
    );
}

/// What Ana's provider tells `who` of `hash`: its first bitfield's size and whether it is whole, or why none came.
async fn observed(at: &Beside, who: &Node, hash: iroh_blobs::Hash) -> Result<(u64, bool), String> {
    use n0_future::StreamExt as _;
    let dir = tempfile::tempdir().unwrap();
    let store = iroh_blobs::store::fs::FsStore::load(dir.path())
        .await
        .unwrap();
    let ana = at.group.ana.endpoint().id();
    let conn = who.endpoint().connect(ana, iroh_blobs::ALPN).await;
    let conn = conn.map_err(|e| format!("the dial: {e}"))?;
    let asked = iroh_blobs::protocol::ObserveRequest::new(hash);
    let mut told = std::pin::pin!(store.remote().observe(conn, asked));
    match tokio::time::timeout(timing::HANG_GUARD, told.next()).await {
        Ok(Some(Ok(bits))) => Ok((bits.size(), bits.is_complete())),
        Ok(Some(Err(e))) => Err(e.kind().to_string()),
        Ok(None) => Err("no bitfield".into()),
        Err(_) => Err("no answer inside the hang guard".into()),
    }
}

/// **A bitfield is told only as a get would be served**, refused alike held or not. Red: the observe answered without
/// `serves`.
#[tokio::test]
async fn a_bitfield_is_told_only_as_a_get_would_be_served() {
    let at = films_beside_house().await;
    let ben = observed(&at, &at.group.ben, at.films).await;
    let cy = observed(&at, &at.group.cy, at.films).await;
    let unheld = iroh_blobs::Hash::from_bytes(*blake3::hash(b"held by no one").as_bytes());
    let cy_unheld = observed(&at, &at.group.cy, unheld).await;
    at.group.close().await;
    assert_eq!(
        ben,
        Ok((300_000, true)),
        "Ana tells Ben, in films, that she holds it whole"
    );
    assert!(
        cy.is_err(),
        "Ana refuses Cy, in no group placing it: {cy:?}"
    );
    assert_eq!(
        cy, cy_unheld,
        "and says the same of a hash she does not hold"
    );
}

/// **A group's folder serves only what its own sync placed**: films' file, named in house, reaches neither Cy
/// nor Ana's house.
#[tokio::test]
async fn a_group_s_folder_serves_only_what_its_own_sync_placed() {
    use iroh_blobs::protocol::GetRequest;
    use svrngs_core::{Change, ContentHash, SyncFolder, SyncPath};
    let at = films_beside_house().await;
    let house = seed("house", 7).id();
    let named = Change {
        path: SyncPath::parse("named.bin").unwrap(),
        now: Some((ContentHash::from_bytes(*at.films.as_bytes()), 300_000)),
        base: None,
    };
    let act = SyncFolder {
        folder: "Shared".into(),
        changes: vec![named],
    };
    at.group.cy.rail().commit(&house, &act).unwrap().unwrap();
    let layout = || at.group.ana.rail().admission(&house).unwrap().layout();
    let placed = || layout().iter().any(|p| p.path.as_str() == "named.bin");
    until("Cy's act reaches Ana", &at.group, placed).await;
    // Three steps more, for what Ana's house step would write.
    for _ in 0..3 {
        at.group.settle().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let dir = tempfile::tempdir().unwrap();
    let (store, conn) = cy_to_ana(&at, dir.path()).await;
    let asked = store.remote().execute_get(conn, GetRequest::blob(at.films));
    let got = tokio::time::timeout(timing::HANG_GUARD, asked).await;
    let got = got
        .expect("an answer inside the hang guard")
        .map(|s| s.payload_bytes_read);
    let kept = held(&store, at.films).await;
    let written = at.ana_house.join("named.bin").exists();
    at.group.close().await;
    assert!(got.is_err(), "Ana refuses Cy her films file: {got:?}");
    assert!(kept.is_empty(), "no byte of it reaches Cy: {kept:?}");
    assert!(!written, "Ana's house directory never holds her films file");
}

/// **A group whose record cannot be read is said so, never read as none**; steps stop, files stay. Red:
/// `admission(ns).ok()` (#119) deleted the file.
#[cfg(unix)]
#[tokio::test]
async fn a_group_whose_record_cannot_be_read_is_said_so_never_read_as_none() {
    use std::os::unix::fs::PermissionsExt as _;
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let bytes = noise(25_000, b"kept");
    std::fs::write(ana.join("k.bin"), &bytes).unwrap();
    let at_ben = || std::fs::read(ben.join("k.bin")).ok();
    until("Ana's file reaches Ben", &group, || {
        at_ben().as_ref() == Some(&bytes)
    })
    .await;
    let journal = group
        .ben
        .rail()
        .group_dir(&seed("films", 9).id())
        .unwrap()
        .join("ring_oplog.jsonl");
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(
        group.ben.rail().admission(&seed("films", 9).id()).is_err(),
        "the plant: Ben's record of the group cannot be read"
    );
    tokio::time::sleep(Duration::from_secs(4)).await;
    let kept = at_ben();
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o644)).unwrap();
    let len = kept.as_ref().map(Vec::len);
    assert!(kept == Some(bytes), "Ben's file stays on his disk: {len:?}");
    group.close().await;
}

// ── A store keeps what the layout places (syp-4 b) ────────────────────

/// The bytes `node`'s store holds of `hash` on disk, or none. A file past 16 KiB is never inlined in the database
/// (iroh-blobs 0.103 `InlineOptions`).
fn stored(node: &Node, hash: &[u8; 32]) -> Option<u64> {
    let name = format!("{}.data", iroh_blobs::Hash::from_bytes(*hash).to_hex());
    let at = node.rail().root().join("blobs/data").join(name);
    std::fs::metadata(at).ok().map(|m| m.len())
}

/// **A store keeps what the layout places, and no more**; conflicting heads both stay. Red with nothing dropped (sy-1):
/// the first version still stored.
#[tokio::test]
async fn a_store_keeps_what_the_layout_places_and_no_more() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let first = noise(200_000, b"first");
    std::fs::write(ana.join("m.bin"), &first).unwrap();
    let at_ben = || std::fs::read(ben.join("m.bin")).ok();
    until("the first version reaches Ben", &group, || {
        at_ben().as_ref() == Some(&first)
    })
    .await;
    let edit = noise(210_000, b"edit");
    std::fs::write(ana.join("m.bin"), &edit).unwrap();
    until("the edit reaches Ben", &group, || {
        at_ben().as_ref() == Some(&edit)
    })
    .await;
    let (v1, v2) = (
        *blake3::hash(&first).as_bytes(),
        *blake3::hash(&edit).as_bytes(),
    );
    let dropped = || {
        [&group.ana, &group.ben]
            .iter()
            .all(|n| stored(n, &v1).is_none())
    };
    until("both stores drop the first version", &group, dropped).await;
    for (who, node) in [("Ana", &group.ana), ("Ben", &group.ben)] {
        assert_eq!(
            stored(node, &v1),
            None,
            "{who}'s store drops the first version"
        );
        assert_eq!(
            stored(node, &v2),
            Some(210_000),
            "{who}'s store keeps the edit's"
        );
    }

    let (by_ana, by_ben) = (noise(30_000, b"ana's side"), noise(40_000, b"ben's side"));
    std::fs::write(ana.join("m.bin"), &by_ana).unwrap();
    std::fs::write(ben.join("m.bin"), &by_ben).unwrap();
    let both: std::collections::BTreeSet<_> = [by_ana.clone(), by_ben.clone()].into();
    until("both sides kept", &group, || {
        contents(&ana) == both && contents(&ben) == both
    })
    .await;
    for _ in 0..3 {
        group.settle().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    for (who, node) in [("Ana", &group.ana), ("Ben", &group.ben)] {
        for side in [&by_ana, &by_ben] {
            let hash = *blake3::hash(side).as_bytes();
            assert_eq!(
                stored(node, &hash),
                Some(side.len() as u64),
                "{who} keeps each side"
            );
        }
    }
    group.close().await;
}

// ── A path under the folder, parsed (syp-4 c) ─────────────────────────

/// **A member's act naming a path outside the folder is refused at admission** as a malformed line. Red with the parse
/// taking any text: `../outside`.
#[tokio::test]
async fn a_member_s_act_naming_a_path_outside_the_folder_is_refused_at_admission() {
    use svrngs_core::tests_support::after_in;
    use svrngs_core::{act_id, body_json, sign_ring_op, Change, Op, SignedOp, SyncPath};
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let bytes = noise(20_000, b"outside");
    std::fs::write(ben.join("in.bin"), &bytes).unwrap();
    let at_ana = || std::fs::read(ana.join("in.bin")).ok();
    until("Ben's file reaches Ana", &group, || {
        at_ana().as_ref() == Some(&bytes)
    })
    .await;

    // Ben's act after his last, its path written `../outside` and signed
    // again, as a build that does not parse it could write it.
    let ns = seed("films", 9).id();
    let journal = |n: &Node| n.rail().group_dir(&ns).unwrap().join("ring_oplog.jsonl");
    let ben_key = actor_of(&signing(2));
    let last: Op<SignedOp> = std::fs::read_to_string(journal(&group.ben))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<Op<SignedOp>>(l).unwrap())
        .rfind(|op| op.actor == ben_key)
        .unwrap();
    let hash = svrngs_core::ContentHash::from_bytes(*blake3::hash(&bytes).as_bytes());
    let act = RailAct::Synced {
        folder: "Shared".into(),
        changes: vec![Change {
            path: SyncPath::parse("PLACEHOLDER").unwrap(),
            now: Some((hash, bytes.len() as u64)),
            base: None,
        }],
    };
    let held = after_in(&ns, &signing(2), &last, last.ts_unix + 1, act);
    let body = body_json(&held.kind.act, None, None, None).replace("PLACEHOLDER", "../outside");
    let prev = held.kind.prev.as_ref();
    let id = act_id(&ns, &ben_key, held.kind.seq, prev, held.ts_unix, &body);
    let line = serde_json::to_string(&held)
        .unwrap()
        .replace("PLACEHOLDER", "../outside")
        .replace(&held.id.to_string(), &id.to_string())
        .replace(&held.kind.sig, &sign_ring_op(&signing(2), &id));
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(journal(&group.ana))
        .unwrap();
    std::io::Write::write_all(&mut file, format!("{line}\n").as_bytes()).unwrap();

    let gaps = format!("{:?}", group.ana.rail().admission(&ns).unwrap().gaps());
    tokio::time::sleep(Duration::from_secs(3)).await;
    let outside = ra.path().join("outside");
    assert!(
        !outside.exists(),
        "nothing is written beside Ana's directory: {gaps}"
    );
    assert!(
        gaps.contains("MalformedLine") && gaps.contains("`../outside` is not under the folder"),
        "Ana's record names the line it refused: {gaps}"
    );
    group.close().await;
}

// ── What a node keeps of its syncing (syp-4 e) ────────────────────────

/// **A kept state that cannot be read is refused, never read as empty**; that directory stops syncing. Red (sy-1):
/// every file resent and conflicted.
#[tokio::test]
async fn a_kept_state_that_cannot_be_read_is_refused_never_read_as_empty() {
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let (one, two) = (noise(20_000, b"one"), noise(21_000, b"two"));
    std::fs::write(ana.join("one.bin"), &one).unwrap();
    std::fs::write(ana.join("two.bin"), &two).unwrap();
    let both: std::collections::BTreeSet<_> = [one, two].into();
    until("Ana's files reach Ben", &group, || contents(&ben) == both).await;
    let kept = group
        .ben
        .rail()
        .root()
        .join(format!("synced-{}-Shared.json", seed("films", 9).id()));
    // The state is written as the step that placed the files ends, after they land (synced.rs `step`).
    until("Ben keeps his folder's state", &group, || kept.exists()).await;
    // Twice, 300 ms apart: a step under way at the first write would
    // write its own state over it as it ends.
    for _ in 0..2 {
        std::fs::write(&kept, b"not the kept state").unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    for _ in 0..4 {
        group.settle().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let conflicted = |dir: &Path| {
        names(dir)
            .into_iter()
            .filter(|n| n.contains("(conflict"))
            .count()
    };
    assert_eq!(
        (conflicted(&ana), conflicted(&ben)),
        (0, 0),
        "no directory holds a conflict: Ana's {:?}, Ben's {:?}",
        names(&ana),
        names(&ben)
    );
    let now = std::fs::read(&kept).unwrap();
    assert!(
        now == b"not the kept state",
        "Ben's node leaves the kept state as it found it: {}",
        String::from_utf8_lossy(&now)
    );
    group.close().await;
}

/// **One directory keeps one group's folder, with one loop** (syp-4 e; #121): a second ask is refused by name. Red with
/// every ask taken (sy-1).
#[tokio::test]
async fn one_directory_keeps_one_group_s_folder() {
    let group = Group::computers().await;
    let films = found("films", 9, &group.ana, &[(&group.ben, 2)]);
    let house = found("house", 7, &group.ana, &[(&group.cy, 3)]);
    let (ra, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = synced_in(&group.ana, ra.path(), &films).await;
    let again = ask(
        &group.ana,
        serde_json::json!({ "dir": dir, "group": films }),
    )
    .await;
    assert_eq!(again.0, 200, "asked again, answered as before: {}", again.1);
    let second = other.path().join("Shared");
    std::fs::create_dir_all(&second).unwrap();
    for (d, g) in [(&second, &films), (&dir, &house)] {
        let refused = ask(&group.ana, serde_json::json!({ "dir": d, "group": g })).await;
        assert_eq!(refused.0, 409, "{}", refused.1);
        assert!(
            refused.1.contains("one directory keeps one group's folder"),
            "{}",
            refused.1
        );
    }
    group.close().await;
}

/// **A group's folder placed beside another's is still everyone's** (#138): `films-<id8>`. Planted: the folder named by
/// its directory's name alone.
#[tokio::test]
async fn a_group_s_folder_placed_beside_another_s_syncs_with_everyone_s() {
    let home = tempfile::tempdir().unwrap();
    let group = Group::new().await;
    let films = seed("films", 9);
    let places = home.path().join("svrngs");
    let (ana, placed) = group.ana.placing_in(places.clone()).place(&films);
    assert_eq!(placed, Ok(()), "Ana's folder placed");
    let (ben, placed) = group.ben.placing_in(places).place(&films);
    assert_eq!(placed, Ok(()), "Ben's folder placed");
    let apart = home
        .path()
        .join(format!("svrngs/films-{}", &films.id()[..8]));
    assert_eq!(ben, apart, "Ben's place is Ana's, so his goes beside it");

    let bytes = noise(10_000, b"beside");
    std::fs::write(ana.join("a.bin"), &bytes).unwrap();
    let at_ben = || std::fs::read(ben.join("a.bin")).ok() == Some(bytes.clone());
    let names_at_ben = || format!("{:?}", names(&ben));
    seen(
        "Ana's file reaches Ben's folder beside hers",
        &group,
        || at_ben().then_some(()).ok_or_else(names_at_ben),
    )
    .await;
    group.close().await;
}

// ── A holder that sends wrong bytes (syp-4 f; gf's row 6) ─────────────

/// The encoding of `bytes` a holder sends for a get of them whole, and
/// their hash.
async fn wire_of(bytes: &[u8]) -> (iroh_blobs::Hash, Vec<u8>) {
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(bytes).as_bytes());
    let mem = iroh_blobs::store::mem::MemStore::new();
    mem.add_slice(bytes).await.unwrap();
    let all = iroh_blobs::protocol::ChunkRanges::all();
    (hash, mem.export_bao(hash, all).bao_to_vec().await.unwrap())
}

/// `node`'s `waiting` for its one group, as `/v1/groups` answers it.
async fn waiting(node: &Node) -> serde_json::Value {
    let answer = http()
        .get(format!("http://{}/v1/groups", node.api_addr()))
        .asked_as_you()
        .send()
        .await
        .unwrap();
    let groups: serde_json::Value = answer.json().await.unwrap();
    groups["groups"][0]["waiting"].clone()
}

/// Ana's computer with Ben's key a holder this test scripts (`Wire::holder`): `wire` in `pieces` parts `pause` apart,
/// its first `silent` gets unanswered.
struct Held {
    ana: Node,
    shared: std::path::PathBuf,
    asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    _dir: tempfile::TempDir,
}

impl Held {
    #[cfg(unix)]
    async fn new(
        root: &Path,
        held: (iroh_blobs::Hash, u64),
        wire: Vec<u8>,
        (pieces, pause, silent): (usize, Duration, usize),
        read_only: bool,
    ) -> Self {
        use std::os::unix::fs::PermissionsExt as _;
        use svrngs_core::{Change, ContentHash, SyncPath};
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let (hash, size) = held;
        let dir = tempfile::tempdir().unwrap();
        let ana = start(1, dir.path()).await;
        let ns = found("films", 9, &ana, &[]);
        svrngs_core::tests_support::let_in_by(&ns, &signing(2), "ben", |act| {
            let act = svrngs_core::tests_support::Fixture { act };
            ana.rail().commit(&ns, &act).unwrap().unwrap().lines()[0]
                .id
                .clone()
        });
        let ben = svrngs_node::iroh::SecretKey::from_bytes(&[2; 32]).public();
        let mut gets = on_wire::holder(ben);
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        let part = wire.len().div_ceil(pieces);
        tokio::spawn(async move {
            while let Some((mut ask, mut answer)) = gets.recv().await {
                let mut read = Vec::new();
                ask.read_to_end(&mut read).await.ok();
                let n = counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if n < silent {
                    // Held open, never written: the asker's bound runs out.
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        drop(answer);
                    });
                    continue;
                }
                let wire = wire.clone();
                tokio::spawn(async move {
                    for (i, piece) in wire.chunks(part).enumerate() {
                        if i > 0 {
                            tokio::time::sleep(pause).await;
                        }
                        answer.write_all(piece).await.ok();
                    }
                    answer.shutdown().await.ok();
                });
            }
        });

        let shared = synced_in(&ana, root, &ns).await;
        if read_only {
            std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o555)).unwrap();
        }
        let act = RailAct::Synced {
            folder: "Shared".into(),
            changes: vec![Change {
                path: SyncPath::parse("f.bin").unwrap(),
                now: Some((ContentHash::from_bytes(*hash.as_bytes()), size)),
                base: None,
            }],
        };
        let written = svrngs_core::tests_support::Fixture { act };
        ana.rail().commit(&ns, &written).unwrap().unwrap();
        Held {
            ana,
            shared,
            asked,
            _dir: dir,
        }
    }

    fn asked(&self) -> usize {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }

    async fn close(self) {
        self.ana.net().close().await;
    }
}

/// **A file only on a computer that is off is said, and goes when it arrives** (LESSONS_FROM_BITTORRENT step 5).
/// Planted: `waiting` unrecorded; tally.
#[cfg(unix)]
#[tokio::test]
async fn a_file_only_on_a_computer_that_is_off_is_said_on_the_wire() {
    let ra = tempfile::tempdir().unwrap();
    let bytes = noise(20_000, b"only on one");
    let (hash, wire) = wire_of(&bytes).await;
    let script = (1, Duration::ZERO, 2);
    let held = Held::new(ra.path(), (hash, 20_000), wire, script, false).await;
    let at = held.shared.join("f.bin");
    let said = std::cell::RefCell::new(None);
    timing::until("the file arrives", || async {
        if std::fs::read(&at).ok().as_deref() == Some(&bytes[..]) {
            return Ok(());
        }
        let w = waiting(&held.ana).await;
        if w.as_array().is_some_and(|a| !a.is_empty()) {
            *said.borrow_mut() = Some(w);
        }
        Err(format!("waiting: {:?}", said.borrow()))
    })
    .await;
    let said = said.into_inner();
    assert_eq!(
        said,
        Some(serde_json::json!([["ana", 1]])),
        "the line named the writer"
    );
    timing::until("and goes once it arrives", || async {
        let w = waiting(&held.ana).await;
        (w == serde_json::json!([])).then_some(()).ok_or(w)
    })
    .await;
    held.close().await;
}

/// **A file a disk would not take is never said to be waiting on a person** (step 5's plant). Planted: a write failure
/// as `NoHolder`; all tallied.
#[cfg(unix)]
#[tokio::test]
async fn a_file_a_disk_would_not_take_is_never_waiting_on_a_person_on_the_wire() {
    use std::os::unix::fs::PermissionsExt as _;
    let ra = tempfile::tempdir().unwrap();
    let bytes = noise(20_000, b"no disk");
    let (hash, wire) = wire_of(&bytes).await;
    let script = (1, Duration::ZERO, 0);
    let held = Held::new(ra.path(), (hash, 20_000), wire, script, true).await;
    let asked = || async { (held.asked() > 0).then_some(()).ok_or("not asked") };
    timing::until("Ben was asked for it", asked).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let at = held.shared.join("f.bin");
    assert!(!at.exists(), "a read-only directory took no file");
    assert_eq!(
        waiting(&held.ana).await,
        serde_json::json!([]),
        "no writer is blamed"
    );
    let writable = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(&held.shared, writable).unwrap();
    timing::until("the file lands", || async { lands(&at, &bytes, &held) }).await;
    held.close().await;
}

/// **A holder that sends a flipped byte is refused by name**, in the hang guard. Planted: the get's error not said
/// (folder.rs `fetch`); holder unnamed.
#[cfg(unix)]
#[tokio::test]
async fn a_holder_that_sends_a_flipped_byte_is_refused_by_name_on_the_wire() {
    let (said, _heard) = heard("folder=debug");
    let ra = tempfile::tempdir().unwrap();
    let bytes = noise(10_000, b"flipped");
    let (hash, mut wire) = wire_of(&bytes).await;
    assert_eq!(
        wire.len(),
        8 + 10_000,
        "one chunk group: its size, then its bytes"
    );
    wire[8 + 5_000] ^= 1;
    let script = (1, Duration::ZERO, 0);
    let held = Held::new(ra.path(), (hash, 10_000), wire, script, false).await;
    let ben = actor_of(&signing(2));
    let refused = || async {
        let log = String::from_utf8_lossy(&said.0.lock().unwrap()).into_owned();
        let line = log.lines().find(|l| {
            l.contains("a holder gave nothing of what the store lacks") && l.contains(&ben)
        });
        line.map(|l| (log.clone(), l.to_string()))
            .ok_or(log.clone())
    };
    let (log, refusal) = timing::until("the fetch names Ben, inside the hang guard", refused).await;
    let (names, asked) = (names(&held.shared), held.asked());
    held.close().await;
    assert!(asked >= 1, "Ben's key was asked: {log}");
    assert!(
        names.is_empty(),
        "Ana's directory never holds the flipped file: {names:?}"
    );
    assert!(
        refusal.contains("Mismatch") || refusal.contains("mismatch"),
        "the fetch names Ben and the mismatch, inside the hang guard: {refusal:?}"
    );
}

/// **A holder slower than the bound to its last byte still answers** (perf-2 a): each part renews `ANSWER_WITHIN`.
/// Planted: the bound on the whole fetch.
#[cfg(unix)]
#[tokio::test]
async fn a_holder_slower_than_the_bound_to_its_last_byte_still_answers_on_the_wire() {
    let ra = tempfile::tempdir().unwrap();
    let bytes = noise(200_000, b"slow");
    let (hash, wire) = wire_of(&bytes).await;
    let script = (4, Duration::from_millis(1_500), 0);
    let held = Held::new(ra.path(), (hash, 200_000), wire, script, false).await;
    let at = held.shared.join("f.bin");
    timing::until("Ana holds Ben's file, 4.5 s to its last byte", || async {
        lands(&at, &bytes, &held)
    })
    .await;
    held.close().await;
}

/// **A file no member gave is asked again, with nothing to wake it** (syp-6 a; syp-5 S3). Planted: the retry out;
/// `RETRY_FIRST` past the hang guard.
#[cfg(unix)]
#[tokio::test]
async fn a_file_no_member_gave_is_asked_again_with_nothing_to_wake_it_on_the_wire() {
    let ra = tempfile::tempdir().unwrap();
    let bytes = noise(20_000, b"asked again");
    let (hash, wire) = wire_of(&bytes).await;
    let script = (1, Duration::ZERO, 1);
    let held = Held::new(ra.path(), (hash, 20_000), wire, script, false).await;
    let at = held.shared.join("f.bin");
    timing::until(
        "Ana holds the file Ben's key gave at its second ask",
        || async { lands(&at, &bytes, &held) },
    )
    .await;
    held.close().await;
}

/// **A removed member gets nothing new from the folder, and keeps what they had** (U7 (e); DESIGN §6). Red with the
/// cut's `live.remove` out.
#[tokio::test]
async fn a_removed_member_gets_nothing_new_from_the_folder_and_keeps_what_they_had() {
    let group = Group::new().await;
    let roots = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let ana = both_ways(&group.ana, roots[0].path()).await;
    let ben = both_ways(&group.ben, roots[1].path()).await;
    let cy = both_ways(&group.cy, roots[2].path()).await;
    let old = noise(20_000, b"before");
    std::fs::write(ana.join("old.bin"), &old).unwrap();
    let cy_has_old = || std::fs::read(cy.join("old.bin")).ok() == Some(old.clone());
    until("control: Ana's file reaches Cy", &group, cy_has_old).await;

    let removed = http()
        .post(format!("http://{}/v1/removals", group.ana.api_addr()))
        .asked_as_you()
        .json(&serde_json::json!({ "group": seed("films", 9).id(), "person": "cy" }))
        .send()
        .await
        .unwrap();
    assert_eq!(removed.status().as_u16(), 200, "{:?}", removed.text().await);

    let new = noise(20_000, b"after");
    std::fs::write(ana.join("new.bin"), &new).unwrap();
    let ben_has_new = || std::fs::read(ben.join("new.bin")).ok() == Some(new.clone());
    until("the new file reaches Ben", &group, ben_has_new).await;
    for _ in 0..3 {
        for node in [&group.ana, &group.ben, &group.cy] {
            round(node).await;
        }
    }
    assert!(!cy.join("new.bin").exists(), "nothing new reaches Cy");
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&new).as_bytes());
    let asked = get(&group.cy, &group.ben, hash, &roots[2].path().join("asked")).await;
    assert!(
        asked.is_err(),
        "Ben's provider serves Cy nothing: {asked:?}"
    );
    assert!(cy_has_old(), "what Cy had stays");
    group.close().await;
}

/// Every line `actor` signed in `from`'s record of films, read from its journal.
fn lines_of(from: &Node, actor: &str) -> Vec<svrngs_core::Op<svrngs_core::SignedOp>> {
    let journal = (from.rail().group_dir(&seed("films", 9).id()).unwrap()).join("ring_oplog.jsonl");
    let lines = std::fs::read_to_string(journal).unwrap();
    let ops = lines
        .lines()
        .map(|l| serde_json::from_str::<svrngs_core::Op<_>>(l).unwrap());
    ops.filter(|op| op.actor == actor).collect()
}

/// **A file leaves a disk only for a change that counts:** Ana's cut of Ben reaches Cy before Ben's newest line. Red
/// deleting what is unplaced.
#[tokio::test]
async fn a_cut_ahead_of_its_writer_s_lines_deletes_none_of_their_files() {
    let group = Group::new().await;
    let roots = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let ana = both_ways(&group.ana, roots[0].path()).await;
    let ben = both_ways(&group.ben, roots[1].path()).await;
    let cy = both_ways(&group.cy, roots[2].path()).await;
    std::fs::write(ben.join("b.txt"), b"Ben's first").unwrap();
    until("Ben's file reaches Cy", &group, || {
        cy.join("b.txt").exists()
    })
    .await;

    // Cy reaches no one, so it holds Ben's lines only through b.txt.
    for other in [&group.ana, &group.ben] {
        on_wire::part(&group.cy, other);
        on_wire::part(other, &group.cy);
    }
    std::fs::write(ben.join("b2.txt"), b"Ben's second").unwrap();
    until("Ben's second file reaches Ana", &group, || {
        ana.join("b2.txt").exists()
    })
    .await;
    let removed = http()
        .post(format!("http://{}/v1/removals", group.ana.api_addr()))
        .asked_as_you()
        .json(&serde_json::json!({ "group": seed("films", 9).id(), "person": "ben" }))
        .send()
        .await
        .unwrap();
    assert_eq!(removed.status().as_u16(), 200, "{:?}", removed.text().await);

    // Ana's cut, whose `through` names Ben's line Cy lacks, reaches Cy alone.
    let ns = seed("films", 9).id();
    let cut = lines_of(&group.ana, &actor_of(&signing(1)));
    assert!(
        group.cy.rail().ingest_all(&ns, &cut).unwrap() > 0,
        "the cut is new to Cy"
    );
    assert_eq!(
        writer_of(&group.cy, "b.txt"),
        None,
        "control: Cy's record no longer places b.txt"
    );
    // Two of Cy's own changes, each a step: the first step to read the cut has ended once the second is in the record.
    for marker in ["c1.txt", "c2.txt"] {
        std::fs::write(cy.join(marker), marker).unwrap();
        timing::until("Cy's folder takes its own change", || async {
            writer_of(&group.cy, marker).ok_or("not yet")
        })
        .await;
    }
    assert_eq!(
        std::fs::read(cy.join("b.txt")).ok(),
        Some(b"Ben's first".to_vec()),
        "{:?}",
        names(&cy)
    );
    group.close().await;
}

/// A paced folder and a paced computer are said, with when they go again (DESIGN §3, item 7). Plant: no row.
#[tokio::test]
async fn a_paced_folder_is_said_on_its_row_and_its_change_waits_on_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let bounds = r#"{"path_window_secs": 0, "data_an_hour": 2}"#;
    std::fs::write(dir.path().join("bounds.json"), bounds).unwrap();
    let ana = start(1, dir.path()).await;
    found("films", 9, &ana, &[]);
    let root = tempfile::tempdir().unwrap();
    let shared = both_ways(&ana, root.path()).await;
    for file in ["one.txt", "two.txt"] {
        std::fs::write(shared.join(file), file).unwrap();
        timing::until("Ana's folder takes it", || async {
            writer_of(&ana, file).ok_or("not yet")
        })
        .await;
    }
    std::fs::write(shared.join("three.txt"), b"three").unwrap();
    let groups = || async {
        let answer = http()
            .get(format!("http://{}/v1/groups", ana.api_addr()))
            .asked_as_you()
            .send();
        answer
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap()["groups"][0]
            .clone()
    };
    let said = timing::until("Ana's folder row says it waits", || async {
        let group = groups().await;
        let waits = group["waits"][0].clone();
        (waits[0] == serde_json::json!(shared) && waits[1]["why"] == "paced")
            .then_some(group)
            .ok_or(waits)
    })
    .await;
    let at = |v: &serde_json::Value| v.as_i64().filter(|at| *at > 0);
    assert!(
        at(&said["waits"][0][1]["at"]).is_some(),
        "the row says when: {said}"
    );
    assert!(
        at(&said["paced"]).is_some(),
        "This computer says when too: {said}"
    );
    assert_eq!(
        writer_of(&ana, "three.txt"),
        None,
        "the change waits on the disk"
    );
    assert!(shared.join("three.txt").exists());
    ana.net().close().await;
}

/// A path's window as a computer ships with it (svrngs-core pace.rs `Bounds`): what a finished file must not wait for.
const WINDOW: Duration = Duration::from_secs(60);

/// `bytes` written at `at` a MiB at a time, 100 ms apart, as a download or an export writes; when it began.
async fn written_slowly(at: &Path, bytes: &[u8]) -> std::time::Instant {
    let began = std::time::Instant::now();
    let mut file = std::fs::File::create(at).unwrap();
    for part in bytes.chunks(1 << 20) {
        tokio::time::sleep(Duration::from_millis(100)).await;
        std::io::Write::write_all(&mut file, part).unwrap();
    }
    began
}

/// Each version of `path` in Ana's own lines: its size, or none for a delete.
fn ana_s_versions_of(node: &Node, path: &str) -> Vec<Option<u64>> {
    let lines = lines_of(node, &actor_of(&signing(1)));
    let changes = lines.into_iter().flat_map(|op| match op.kind.act {
        RailAct::Synced { changes, .. } => changes,
        _ => Vec::new(),
    });
    let named = changes.filter(|c| c.path.as_str() == path);
    named.map(|c| c.now.map(|(_, size)| size)).collect()
}

/// **A file being written goes once, whole, without waiting out its window**, in place or renamed in; a temp name
/// leaves as soon. Plant: 60 s each.
#[tokio::test]
async fn a_file_still_being_written_goes_once_whole_and_a_temp_name_leaves_as_soon() {
    common::traced();
    let group = Group::as_shipped().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    for (name, written_as) in [
        ("slow.bin", "slow.bin"),
        ("renamed.bin", "renamed.bin.part"),
    ] {
        let whole = noise(8 << 20, name.as_bytes());
        let began = written_slowly(&ana.join(written_as), &whole).await;
        std::fs::rename(ana.join(written_as), ana.join(name)).unwrap();
        let whole_at_ben = || std::fs::read(ben.join(name)).ok().as_ref() == Some(&whole);
        until(
            "the whole file reaches Ben, and no temp name",
            &group,
            || whole_at_ben() && !ben.join("renamed.bin.part").exists(),
        )
        .await;
        let waited = began.elapsed();
        assert!(waited < WINDOW, "{name} waited {waited:?}, a path's window");
        let once = vec![Some(whole.len() as u64)];
        assert_eq!(
            ana_s_versions_of(&group.ana, name),
            once,
            "{name}: once, whole"
        );
        let part = ana_s_versions_of(&group.ana, "renamed.bin.part");
        assert_eq!(
            part,
            vec![],
            "a temp name still being written is never recorded"
        );
    }
    // A temp name recorded whole, then renamed into place.
    let began = std::time::Instant::now();
    std::fs::write(ana.join("notes.txt.tmp"), b"notes").unwrap();
    until("Ana's temp file reaches Ben", &group, || {
        ben.join("notes.txt.tmp").exists()
    })
    .await;
    std::fs::rename(ana.join("notes.txt.tmp"), ana.join("notes.txt")).unwrap();
    until("the rename reaches Ben", &group, || {
        ben.join("notes.txt").exists() && !ben.join("notes.txt.tmp").exists()
    })
    .await;
    let waited = began.elapsed();
    assert!(
        waited < WINDOW,
        "the temp name's delete waited {waited:?}, a path's window"
    );
    group.close().await;
}

/// `n` changes in Cy's folder, each replacing a version of Ben's, as a step that rewrote them writes: 219 bytes each.
fn rewritten(n: usize) -> svrngs_core::SyncFolder {
    use svrngs_core::{Change, ContentHash, Entry, SyncPath};
    let path = |i: usize| SyncPath::parse(&format!("d{:03}/f{i:06}.txt", i / 500)).unwrap();
    let change = |i: usize| Change {
        path: path(i),
        now: Some((
            ContentHash::from_bytes(*blake3::hash(&i.to_le_bytes()).as_bytes()),
            4,
        )),
        base: Some(Entry {
            key: actor_of(&signing(2)),
            seq: 7,
            path: path(i),
        }),
    };
    svrngs_core::SyncFolder {
        folder: "Shared".into(),
        changes: (0..n).map(change).collect(),
    }
}

/// How many of `lines` `node` holds.
fn holds(node: &Node, lines: &[svrngs_core::Op<svrngs_core::SignedOp>]) -> usize {
    let held: std::collections::BTreeSet<_> = (lines_of(node, &lines[0].actor).into_iter())
        .map(|op| op.id)
        .collect();
    lines.iter().filter(|l| held.contains(&l.id)).count()
}

/// Cy's next line after `lines`, a small one, and the rounds until Ana and Ben hold them all: a line its writer wrote
/// later never waits behind one.
async fn reach_everyone(
    group: &Group,
    mut lines: Vec<svrngs_core::Op<svrngs_core::SignedOp>>,
    what: &str,
) {
    let next = svrngs_core::SyncFolder {
        folder: "Shared".into(),
        changes: rewritten(1).changes,
    };
    let ns = seed("films", 9).id();
    lines.extend(
        group
            .cy
            .rail()
            .commit(&ns, &next)
            .unwrap()
            .unwrap()
            .lines()
            .to_vec(),
    );
    seen(what, group, || {
        let held = (holds(&group.ana, &lines), holds(&group.ben, &lines));
        (held == (lines.len(), lines.len()))
            .then_some(())
            .ok_or(format!("of {}, held {held:?}", lines.len()))
    })
    .await;
}

/// **An older build's line past 8 MiB reaches this build, and its writer's later lines too.** Plant: the 8 MiB read
/// limit, as before.
#[tokio::test]
async fn an_older_build_s_long_line_reaches_this_build_and_its_writer_s_next_lines_too() {
    let group = Group::over_quic().await;
    let ns = seed("films", 9).id();
    let first = group.cy.rail().commit(&ns, &rewritten(1)).unwrap().unwrap();
    let last = first.lines().last().unwrap();
    // Signed and held as Cy's own, past the bound this build writes within, as a build before it could have written.
    let act = RailAct::Synced {
        folder: "Shared".into(),
        changes: rewritten(50_000).changes,
    };
    let long = svrngs_core::tests_support::after_in(&ns, &signing(3), last, last.ts_unix + 1, act);
    let bytes = serde_json::to_vec(&long).unwrap().len();
    assert!(
        bytes > 8 << 20,
        "a line of {bytes} bytes, past an older build's 8 MiB body"
    );
    assert_eq!(group.cy.rail().ingest_all(&ns, &[long.clone()]).unwrap(), 1);
    reach_everyone(
        &group,
        vec![long],
        "Cy's long line, and the next, reach Ana and Ben",
    )
    .await;
    group.close().await;
}

/// **One change of 50,000 files reaches every member over QUIC, and its writer's next line too.** Plant: one
/// 10.44 MiB line, which no member takes.
#[tokio::test]
async fn a_change_of_50_000_files_reaches_every_member_and_its_writer_s_next_line_too() {
    let group = Group::over_quic().await;
    let ns = seed("films", 9).id();
    let written = group
        .cy
        .rail()
        .commit(&ns, &rewritten(50_000))
        .unwrap()
        .unwrap();
    let lines = written.lines().to_vec();
    reach_everyone(
        &group,
        lines.clone(),
        "Cy's change of 50,000 files reaches Ana and Ben",
    )
    .await;
    let longest = lines
        .iter()
        .map(|l| serde_json::to_vec(l).unwrap().len())
        .max();
    assert!(longest <= Some(svrngs_core::LINE_MOST), "{longest:?} bytes");
    group.close().await;
}

// ── Bytes an app placed, by hash, with a lifetime (onair-blob) ────────

/// `node`'s `PUT /v1/blob` of `bytes` in `group`, kept `keep` seconds: its
/// status and its answer's text.
async fn put_blob(node: &Node, group: &str, keep: u64, bytes: &[u8]) -> (u16, String) {
    let url = format!(
        "http://{}/v1/blob?group={group}&keep={keep}",
        node.api_addr()
    );
    let answer = http()
        .put(url)
        .asked_as_you()
        .body(bytes.to_vec())
        .send()
        .await
        .unwrap();
    let (status, text) = (answer.status().as_u16(), answer.text().await.unwrap());
    let read = serde_json::from_str::<(String, String)>(&text);
    (status, read.map_or(text, |(text, _)| text))
}

/// `node`'s `GET /v1/blob/<hash>` in `group`: its status, the holder its
/// answer names, and its body.
async fn get_blob(node: &Node, group: &str, hash: &str) -> (u16, Option<String>, Vec<u8>) {
    let url = format!("http://{}/v1/blob/{hash}?group={group}", node.api_addr());
    let answer = http().get(url).asked_as_you().send().await.unwrap();
    let holder = answer.headers().get("x-svrngs-holder");
    let holder = holder.map(|h| h.to_str().unwrap().to_string());
    (
        answer.status().as_u16(),
        holder,
        answer.bytes().await.unwrap().to_vec(),
    )
}

/// **Bytes an app put are held by a member who asks, and carried to the next** (ON_AIR §4.1, §7); unanswered is not
/// unheld (REVIEW-audit-onair-auto-2).
#[tokio::test]
async fn bytes_an_app_put_are_held_by_a_member_who_asks_and_carried_to_the_next() {
    let group = Group::new().await;
    let films = seed("films", 9).id();
    let bytes = noise(50_000, b"an app's bytes");
    let (put, said) = put_blob(&group.ana, &films, 60, &bytes).await;
    assert_eq!(put, 200, "{said}");
    let hash = blake3::hash(&bytes).to_hex().to_string();
    assert!(
        said.contains(&hash),
        "the put answers the bytes' hash: {said}"
    );

    let (status, holder, got) = get_blob(&group.ben, &films, &hash).await;
    assert_eq!((status, got.len()), (200, 50_000), "Ben holds Ana's bytes");
    assert!(got == bytes, "byte for byte");
    assert_eq!(holder, Some(actor_of(&signing(1))), "from Ana");
    assert_eq!(
        stored(&group.ben, blake3::hash(&bytes).as_bytes()),
        Some(50_000)
    );

    let only_ana = noise(20_000, b"only Ana's bytes");
    assert_eq!(put_blob(&group.ana, &films, 60, &only_ana).await.0, 200);

    group.ana.net().close().await;
    let (status, holder, got) = get_blob(&group.cy, &films, &hash).await;
    let text = String::from_utf8_lossy(&got);
    assert_eq!(status, 200, "Cy holds it with Ana stopped: {text}");
    assert!(got == bytes, "byte for byte");
    assert_eq!(holder, Some(actor_of(&signing(2))), "from Ben");

    let only_ana = blake3::hash(&only_ana).to_hex();
    let (status, _, said) = get_blob(&group.cy, &films, &only_ana).await;
    let said: serde_json::Value = serde_json::from_slice(&said).unwrap();
    let refused = (said["kind"].as_str(), said["refused"].as_str());
    assert_eq!(
        (status, refused),
        (502, (Some("away"), Some("unanswered"))),
        "{said}"
    );
    let ana = &said["asked"][actor_of(&signing(1))];
    assert!(
        ana.is_string(),
        "Ana named, with why she said nothing: {said}"
    );
    for node in [&group.ben, &group.cy] {
        node.net().close().await;
    }
}

/// **Bytes an app put lapse from every store, and are said lapsed** (ON_AIR §7); a hash nobody put is said never held.
/// Red with `keep` ignored.
#[tokio::test]
async fn bytes_an_app_put_lapse_from_every_store_and_are_said_lapsed() {
    let group = Group::new().await;
    let films = seed("films", 9).id();
    let bytes = noise(50_000, b"lapsing bytes");
    let (put, said) = put_blob(&group.ana, &films, 3, &bytes).await;
    assert_eq!(put, 200, "{said}");
    let hash = blake3::hash(&bytes);
    let (status, _, _) = get_blob(&group.ben, &films, &hash.to_hex()).await;
    assert_eq!(status, 200, "Ben holds it");

    let held = || [&group.ana, &group.ben].map(|n| stored(n, hash.as_bytes()));
    timing::until("no store holds it, its 3 s past", || async {
        let now = held();
        (now == [None, None])
            .then_some(())
            .ok_or_else(|| format!("{now:?}"))
    })
    .await;
    for (who, node) in [("Ana", &group.ana), ("Ben", &group.ben), ("Cy", &group.cy)] {
        let (status, _, got) = get_blob(node, &films, &hash.to_hex()).await;
        let text = String::from_utf8_lossy(&got);
        assert_eq!(status, 410, "{who}: {text}");
        assert!(text.contains("\"lapsed\""), "{who} says it lapsed: {text}");
    }
    let never = blake3::hash(b"nobody put this").to_hex();
    let (status, _, got) = get_blob(&group.cy, &films, &never).await;
    let text = String::from_utf8_lossy(&got);
    assert_eq!(status, 404, "{text}");
    assert!(
        text.contains("\"never_held\""),
        "Cy says never held: {text}"
    );
    group.close().await;
}

/// **Bytes an app put in one group are refused to a member of another** (ON_AIR §7, "4.1, scoped"). Red with the
/// provider's group check out.
#[tokio::test]
async fn bytes_an_app_put_in_one_group_are_refused_to_a_member_of_another() {
    let group = Group::computers().await;
    let films = found("films", 9, &group.ana, &[(&group.ben, 2)]);
    found("house", 7, &group.ana, &[(&group.cy, 3)]);
    group.settle().await;
    let bytes = noise(50_000, b"films only");
    let (put, said) = put_blob(&group.ana, &films, 60, &bytes).await;
    assert_eq!(put, 200, "{said}");
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&bytes).as_bytes());
    let asked = tempfile::tempdir().unwrap();
    let to_cy = get(&group.cy, &group.ana, hash, &asked.path().join("cy")).await;
    assert!(to_cy.is_err(), "Ana refuses Cy her films bytes: {to_cy:?}");
    let to_ben = get(&group.ben, &group.ana, hash, &asked.path().join("ben")).await;
    assert_eq!(to_ben, Ok(50_000), "Ana serves Ben her films bytes");
    let (status, _, got) = get_blob(&group.cy, &films, &hash.to_hex()).await;
    assert_eq!(status, 404, "{}", String::from_utf8_lossy(&got));
    group.close().await;
}

// ── Leaving the group (groups-leave (b)) ──────────────────────────────

/// **A leave stops the group reaching them, and keeps what they hold** (groups-leave (b); LEAVING §5 bars 1, 2). Red:
/// no `Standing::Left`.
#[tokio::test]
async fn a_leave_stops_the_group_reaching_them_and_keeps_what_they_hold() {
    use svrngs_node::removal::{LeaveAsk, Outcome, LEAVES_ROUTE};
    let group = Group::new().await;
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ana, ben) = (
        both_ways(&group.ana, ra.path()).await,
        both_ways(&group.ben, rb.path()).await,
    );
    let kept = noise(50_000, b"kept");
    std::fs::write(ana.join("a.bin"), &kept).unwrap();
    let at_ben = |f: &str| std::fs::read(ben.join(f)).ok();
    let reached = || at_ben("a.bin").as_ref() == Some(&kept);
    until("control: Ana's file reaches Ben", &group, reached).await;
    let hash = iroh_blobs::Hash::from_bytes(*blake3::hash(&kept).as_bytes());
    let asked = tempfile::tempdir().unwrap();
    let served = get(&group.ben, &group.ana, hash, &asked.path().join("before")).await;
    assert_eq!(served, Ok(50_000), "control: Ana serves Ben");

    let id = seed("films", 9).id();
    let leave = http()
        .post(format!("http://{}{LEAVES_ROUTE}", group.ben.api_addr()))
        .asked_as_you();
    let left = leave
        .json(&LeaveAsk { group: id.clone() })
        .send()
        .await
        .unwrap();
    assert_eq!(left.json::<Outcome>().await.unwrap(), Outcome::Left);
    let ben_key = actor_of(&signing(2));
    let out = |n: &Node| {
        n.rail().standing_anywhere(&ben_key).is_none()
            && n.rail().removed_anywhere(&ben_key).is_some()
    };
    let told = || async {
        let now = [out(&group.ana), out(&group.cy)];
        (now == [true, true])
            .then_some(())
            .ok_or_else(|| format!("Ana's, Cy's: {now:?}"))
    };
    timing::until("Ana's and Cy's computers hold Ben out", told).await;
    let refused = get(&group.ben, &group.ana, hash, &asked.path().join("after")).await;
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("not admitted")),
        "Ana's computer refuses Ben: {refused:?}"
    );
    let lent = get(&group.ana, &group.ben, hash, &asked.path().join("lent")).await;
    assert!(
        lent.as_ref().is_err_and(|e| e.contains("not admitted")),
        "and Ben's computer lends the group nothing: {lent:?}"
    );
    let dialled = group.ben.round().await;
    assert_eq!(
        [
            dialled.peers_reached,
            dialled.peers_refused,
            dialled.peers_asleep
        ]
        .into_iter()
        .chain([
            dialled.peers_late,
            dialled.peers_unreached,
            dialled.failed_here
        ])
        .sum::<usize>(),
        0,
        "Ben's round dials nobody for the group: {dialled:?}"
    );

    let ana_key = actor_of(&signing(1));
    let mark = |n: &Node| n.rail().digest(&id).unwrap().get(&ana_key).cloned();
    let (ana_before, ben_before) = (mark(&group.ana), mark(&group.ben));
    std::fs::write(ana.join("b.bin"), noise(30_000, b"after")).unwrap();
    let synced = || mark(&group.ana) != ana_before && mark(&group.cy) == mark(&group.ana);
    until("control: Ana's next file reaches Cy's copy", &group, synced).await;
    assert_eq!(
        mark(&group.ben),
        ben_before,
        "Ben's computer syncs the group no more"
    );
    assert_eq!(at_ben("b.bin"), None, "nor his folder");
    assert_eq!(
        at_ben("a.bin"),
        Some(kept),
        "what his folder gave him stays his"
    );
    let register = group.ben.rail().register(&id).unwrap();
    assert!(
        register.removed.contains_key(&ben_key),
        "his copy, read, says he left"
    );
    group.close().await;
}

// ── A group's own programs/<word>.txt, read through its record (row 12) ──

/// What `node` answers `svrngs share`'s ask for `films`'s
/// `programs/<word>.txt` (`/v1/programs`): its status and its body.
async fn programs_said(node: &Node, word: &str) -> (u16, String) {
    let answer = http()
        .post(format!(
            "http://{}{}",
            node.api_addr(),
            svrngs_node::folder::PROGRAMS_ROUTE
        ))
        .asked_as_you()
        .json(&serde_json::json!([[seed("films", 9).id()], word]))
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.text().await.unwrap())
}

/// [`programs_said`], the file's text alone where it answers the text and
/// who wrote it.
async fn programs(node: &Node, word: &str) -> (u16, String) {
    let (status, said) = programs_said(node, word).await;
    let read = serde_json::from_str::<(String, String)>(&said).map(|(text, _)| text);
    let why = || serde_json::from_str::<String>(&said).unwrap_or(said.clone());
    (status, read.unwrap_or_else(|_| why()))
}

/// Rounds, inside the hang guard (timing.rs `until`), until `node`'s answer for `word` is `status` with `text` in it.
async fn answers(group: &Group, node: &Node, word: &str, status: u16, text: &str) {
    let what = format!("{word} answered {status}, saying {text:?}");
    timing::until(&what, || async {
        let (got, said) = programs(node, word).await;
        if got == status && said.contains(text) {
            return Ok(());
        }
        group.settle().await;
        Err(format!("{got}: {said}"))
    })
    .await
}

/// **A group's own terms are read through its record, and refused, never read as none, when untrusted** (CONTRACTS §2).
/// Planted: first copy; standing.
#[tokio::test]
async fn a_group_s_programs_file_is_read_through_its_record_or_refused() {
    let group = Group::new().await;
    let roots = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let ben = both_ways(&group.ben, roots[1].path()).await;
    let cy = both_ways(&group.cy, roots[2].path()).await;
    assert_eq!(
        programs(&group.ana, "notes").await,
        (200, String::new()),
        "no file, no terms"
    );

    std::fs::create_dir_all(ben.join("programs")).unwrap();
    let notes = "- notes keeps: /admin\n";
    std::fs::write(ben.join("programs/notes.txt"), notes).unwrap();
    answers(&group, &group.ana, "notes", 200, notes).await;
    let (_, said) = programs_said(&group.ana, "notes").await;
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(
        said,
        serde_json::json!([notes, ", as ben wrote in films's programs/notes.txt"]),
        "and who wrote it where"
    );
    std::fs::write(ben.join("programs/notes.txt"), "- notes opens: /admin\n").unwrap();
    answers(
        &group,
        &group.ana,
        "notes",
        409,
        "`notes opens: /admin` is no term",
    )
    .await;

    let ana = both_ways(&group.ana, roots[0].path()).await;
    std::fs::create_dir_all(ana.join("programs")).unwrap();
    std::fs::write(ana.join("programs/kokoro.txt"), "- kokoro keeps: /a\n").unwrap();
    std::fs::write(ben.join("programs/kokoro.txt"), "- kokoro keeps: /b\n").unwrap();
    answers(&group, &group.ana, "kokoro", 409, "two copies in conflict").await;

    std::fs::create_dir_all(cy.join("programs")).unwrap();
    std::fs::write(cy.join("programs/pad.txt"), "- pad keeps: /c\n").unwrap();
    answers(&group, &group.ana, "pad", 200, "/c").await;
    let removed = http()
        .post(format!("http://{}/v1/removals", group.ana.api_addr()))
        .asked_as_you()
        .json(&serde_json::json!({ "group": seed("films", 9).id(), "person": "cy" }))
        .send()
        .await
        .unwrap();
    assert_eq!(removed.status().as_u16(), 200, "{:?}", removed.text().await);
    answers(&group, &group.ana, "pad", 409, "no longer in the group").await;
    group.close().await;
}

/// **A programs file whose bytes aren't here yet is refused as still being fetched, 409, never read as no terms**
/// (CONTRACTS §2). Planted: read as empty.
#[tokio::test]
async fn a_programs_file_not_here_yet_is_refused_as_still_being_fetched() {
    let group = Group::new().await;
    let root = tempfile::tempdir().unwrap();
    let ben = both_ways(&group.ben, root.path()).await;
    let (id, ben_key) = (seed("films", 9).id(), actor_of(&signing(2)));
    let mark = |n: &Node| n.rail().digest(&id).unwrap().get(&ben_key).cloned();
    let before = mark(&group.ben);
    std::fs::create_dir_all(ben.join("programs")).unwrap();
    std::fs::write(ben.join("programs/late.txt"), "- late keeps: /admin\n").unwrap();
    let placed = || mark(&group.ben) != before && mark(&group.ana) == mark(&group.ben);
    until("Ana's record places Ben's file", &group, placed).await;
    group.ben.net().close().await;
    let (status, said) = programs(&group.ana, "late").await;
    assert_eq!(
        (status, said.as_str()),
        (409, "In films, programs/late.txt isn't on this computer yet: it is still being fetched from the group. Wait a moment, then try again.")
    );
    group.close().await;
}

/// Post what the page showed, or confirm its review with the same terms and token.
async fn lend_from_the_page(
    node: &Node,
    mut body: serde_json::Value,
    review: Option<&serde_json::Value>,
) -> (u16, serde_json::Value) {
    // The program the page showed on the port, as the wire reads it.
    (body["pid"], body["start"]) = (1.into(), 1.into());
    let path = if let Some(review) = review {
        body["terms"] = review["terms"].as_str().expect("reviewed terms").into();
        body["token"] = review["token"].as_str().expect("review token").into();
        "/running/confirm"
    } else {
        "/running"
    };
    on_the_page(node, axum::http::Method::POST, path, body).await
}

/// `body` sent to `node`'s home page at `path`, as its own page asks, with
/// the token: the status and the answer.
async fn on_the_page(
    node: &Node,
    method: axum::http::Method,
    path: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let home = format!("svrngs.localhost:{}", node.api_addr().port());
    let answer = (http().request(method, format!("http://{home}{path}")))
        .asked_as_you()
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-mode", "cors")
        .header("origin", format!("http://{home}"))
        .json(&body)
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.json().await.unwrap())
}

/// **The home page's lend keeps its groups' own terms as drawn** (CONTRACTS §2, §6.8; EXTENSION_POINT §10 row 12, gap
/// 6). Three plants watched failing.
#[tokio::test]
async fn the_home_page_s_lend_keeps_its_group_s_terms_as_drawn() {
    let group = Group::new().await;
    let root = tempfile::tempdir().unwrap();
    let ben = both_ways(&group.ben, root.path()).await;
    std::fs::create_dir_all(ben.join("programs")).unwrap();
    let drawn = "- notes keeps: /admin\n";
    std::fs::write(ben.join("programs/notes.txt"), drawn).unwrap();
    answers(&group, &group.ana, "notes", 200, drawn).await;
    let running = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = running.local_addr().unwrap().port();
    let films = seed("films", 9).id();
    let asked = |name: &str, terms: Option<&str>| serde_json::json!({ "port": port, "name": name, "kind": "notes", "groups": [films], "terms": terms });
    let (status, first) = lend_from_the_page(&group.ana, asked("notes", None), None).await;
    assert_eq!(
        (status, first["terms"].as_str()),
        (200, Some(drawn)),
        "{first}"
    );
    assert_eq!(
        first["details"]["keeps"],
        serde_json::json!(["/admin"]),
        "{first}"
    );
    assert!(
        first["token"].is_string(),
        "the first press reviews it: {first}"
    );
    let kept = |name: &str| {
        let lend = svrngs_node::lend::read(group._dirs[0].path(), &LendName::parse(name).unwrap());
        lend.unwrap().map(|l| {
            l.terms
                .refused
                .iter()
                .map(|p| p.as_str().to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(kept("notes"), None, "review alone shares nothing");
    let (status, lent) = lend_from_the_page(&group.ana, asked("notes", None), Some(&first)).await;
    assert_eq!(
        (status, &lent["keeps"]),
        (200, &serde_json::json!(["/admin"])),
        "{lent}"
    );
    assert_eq!(kept("notes"), Some(vec!["/admin".to_string()]));

    let (status, again) = lend_from_the_page(&group.ana, asked("again", None), None).await;
    assert_eq!((status, again["terms"].as_str()), (200, Some(drawn)));
    assert_ne!(again["token"], first["token"]);
    std::fs::write(ben.join("programs/notes.txt"), "- notes keeps: /other\n").unwrap();
    answers(&group, &group.ana, "notes", 200, "/other").await;
    let (status, lent) = lend_from_the_page(&group.ana, asked("again", None), Some(&again)).await;
    assert_eq!(status, 200, "{lent}");
    assert_eq!(
        kept("again"),
        Some(vec!["/admin".to_string()]),
        "kept as drawn"
    );

    let (status, refused) =
        lend_from_the_page(&group.ana, asked("odd", Some("- notes opens: /x")), None).await;
    assert_eq!(status, 400, "{refused}");
    assert!(
        (refused["error"].as_str().unwrap_or_default())
            .starts_with("The terms this page showed can't be kept: `notes opens: /x` is no term"),
        "{refused}"
    );
    assert_eq!(kept("odd"), None);
    group.close().await;
}

/// **How apps read a lend follows its groups' own terms, or says why they can't be read** (CONTRACTS §2 `readers:`; gap
/// 6). Planted: svrngs's alone.
#[tokio::test]
async fn the_home_page_says_how_apps_read_a_lend_by_its_group_s_terms() {
    let group = Group::new().await;
    let root = tempfile::tempdir().unwrap();
    let ben = both_ways(&group.ben, root.path()).await;
    std::fs::create_dir_all(ben.join("programs")).unwrap();
    let terms = "- notes readers: key x-notes-key\n- notes accounts: Settings, Keys, New\n";
    std::fs::write(ben.join("programs/notes.txt"), terms).unwrap();
    answers(&group, &group.ana, "notes", 200, terms).await;
    let running = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = running.local_addr().unwrap().port();
    let asked = serde_json::json!({ "port": port, "name": "notes", "kind": "notes", "groups": [seed("films", 9).id()], "terms": null });
    let (status, review) = lend_from_the_page(&group.ana, asked.clone(), None).await;
    assert_eq!((status, review["terms"].as_str()), (200, Some(terms)));
    assert_eq!(
        (&review["details"]["rows"], &review["details"]["by"]),
        (
            &serde_json::json!(["readers: key x-notes-key", "accounts: Settings, Keys, New"]),
            &serde_json::json!(", as ben wrote in films's programs/notes.txt")
        ),
        "{review}"
    );
    let (status, lent) = lend_from_the_page(&group.ana, asked, Some(&review)).await;
    assert_eq!(status, 200, "{lent}");
    let lent = || {
        on_the_page(
            &group.ana,
            axum::http::Method::GET,
            "/lent",
            serde_json::Value::Null,
        )
    };
    let (status, said) = lent().await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        said["readers"]["notes"],
        serde_json::json!({
            "kept": false,
            "key": true,
            "signs": { "accounts": "Settings, Keys, New" },
            "by": ", as ben wrote in films's programs/notes.txt",
        })
    );
    std::fs::write(ben.join("programs/notes.txt"), "- notes opens: /x\n").unwrap();
    answers(&group, &group.ana, "notes", 409, "is no term").await;
    let (_, said) = lent().await;
    let why = said["readers"]["notes"]["why"].as_str().unwrap_or_default();
    assert!(
        why.starts_with("In films, programs/notes.txt can't be used: `notes opens: /x` is no term")
            && why.ends_with("Change it, then try again."),
        "{said}"
    );
    group.close().await;
}

/// **The home page shows where apps would send before it keeps a send** (CONTRACTS §2, "The lend is the yes"). Planted:
/// group file alone; no `sends`.
#[tokio::test]
async fn the_home_page_says_where_apps_send_before_it_keeps_a_send() {
    let group = Group::new().await;
    let running = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = running.local_addr().unwrap().port();
    let films = seed("films", 9).id();
    let asked = |terms: Option<&str>| serde_json::json!({ "port": port, "name": "model", "kind": "llama-server", "groups": [films], "terms": terms });
    let (status, first) = lend_from_the_page(&group.ana, asked(None), None).await;
    assert_eq!(
        (status, first["terms"].as_str()),
        (200, Some("")),
        "{first}"
    );
    assert_eq!(
        first["details"]["sends"],
        serde_json::json!(["/v1/embeddings", "/v1/chat/completions"]),
        "{first}"
    );
    assert!(
        (first["details"]["keeps"].as_array()).is_some_and(|k| k.contains(&"/slots".into())),
        "{first}"
    );
    let sends = || {
        let lend =
            svrngs_node::lend::read(group._dirs[0].path(), &LendName::parse("model").unwrap());
        lend.unwrap().map(|l| {
            l.terms
                .sends
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(sends(), None, "review alone shares nothing");
    let (status, lent) = lend_from_the_page(&group.ana, asked(None), Some(&first)).await;
    assert_eq!(status, 200, "{lent}");
    let kept = ["POST /v1/embeddings", "POST /v1/chat/completions"];
    assert_eq!(sends(), Some(kept.map(String::from).to_vec()));
    drop(running);
}
