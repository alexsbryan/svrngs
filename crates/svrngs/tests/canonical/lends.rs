//! **Two releases read each other's lends** (docs/CHECKS.md, "The
//! canonical group gate"), the gate's first slice. Ana's and Cy's
//! computers form House, Ana's on this build and Cy's on the last release,
//! then the other way round; Ana lends notes, a plain web page that sends
//! back what is posted to it. Each computer's list of House's lends is read
//! three ways: as that computer reads it (its own `/v1/lends`); as a page
//! of each release reads it (that release's own built page, its
//! web/page/hand.js `holderOf` and its wasm, in Node, page.mjs); and by a
//! reader that refuses any object holding one key twice. Then each computer opens notes at its origin, as
//! a program on it does, and gets its exact bytes and its echo back.
//!
//! Why both ways: a lend whose lender's release was named `version`, beside
//! the `version` a member's lend carries for the page (node.rs `Lending`),
//! made one object with two keys. A page read the last of them and took
//! every lend for an older svrngs's. An svrngs reading the lender's list
//! skips a field it doesn't know, so a gate of computers alone passed it.
//!
//! The last release is the one before this commit, as gate.sh finds it and
//! names it in `CANONICAL_LAST_RELEASE`; its svrngs is its own test binary,
//! as the mixed scene runs one ([`crate::mixed::last_release`]). Every
//! answer read is kept in the round's place, beside each computer's log.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::de::{DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use crate::harness::{repo, Engine};
use crate::people::{asked_as_app, Person, Scene};

/// Where gate.sh names the last release, by its tag.
pub(crate) const LAST: &str = "CANONICAL_LAST_RELEASE";
// The canonical group, made once by v1.13.3, jumped and walked.
#[path = "walk.rs"]
mod walk;

/// What notes answers a GET with, byte for byte.
const NOTES: &str = "Ana's notes, read back whole.\n";

mod lends {
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "run on demand by crates/svrngs/tests/canonical/gate.sh: a release's gate, never the whole check's"]
    async fn both_ways() {
        super::both_ways().await
    }

    /// A round whose computer met at n0's is not judged; one whose
    /// computers met at the test relay is.
    #[test]
    fn a_round_met_at_n0_is_not_judged() {
        let dir = tempfile::tempdir().unwrap();
        let (ana, cy) = (dir.path().join("ana.log"), dir.path().join("cy.log"));
        let line = |to: &str| {
            format!("2026-12-05T00:00:00Z DEBUG tiers: tiers: this computer meets its groups at another tier now from=Fallback to={to}\n")
        };
        std::fs::write(&ana, line("Fallback")).unwrap();
        std::fs::write(&cy, line("Emergency")).unwrap();
        let unstarted = dir.path().join("bo.log");
        assert_eq!(
            super::at_n0(&[("Ana", ana.clone()), ("Bo", unstarted)]),
            None
        );
        let said = super::at_n0(&[("Ana", ana.clone()), ("Cy", cy)]).expect("not judged");
        assert!(
            said.starts_with("Cy's computer met its groups at n0's"),
            "{said}"
        );
        std::fs::write(&ana, "2026-12-05T00:00:00Z INFO svrngs: up\n").unwrap();
        let said = super::at_n0(&[("Ana", ana)]).expect("not judged");
        assert!(said.contains("traced no tier"), "{said}");
    }

    /// This build's page reads a list with its own wasm: a lend on a
    /// computer at wire version 2 or more takes a holder's link, one below
    /// or naming none is handed the holder as bytes (version.rs `links`).
    #[test]
    fn a_page_reads_by_its_own_wasm() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("lends.json");
        let lent = r#"{"lent":[{"person":"Ana","name":"notes","label":"a","version":2},
            {"person":"Bo","name":"films","label":"b","version":1},{"person":"Cy","name":"board","label":"c"}]}"#;
        std::fs::write(&list, lent).unwrap();
        let read = super::page(crate::harness::site(), &list).expect("the page reads");
        let raw: Vec<_> = read.iter().map(|l| l["raw"].clone()).collect();
        assert_eq!(raw, [false, true, true], "{read:?}");
    }

    /// The strict reader, on what it must refuse and what it must take.
    /// Planted, watched failing: `&& false` after `!seen.insert`, so a key twice
    /// passed.
    #[test]
    fn a_key_twice_in_one_object_is_refused() {
        let twice = br#"{"lent":[{"version":6,"name":"notes","version":"1.19.0"}]}"#;
        let said = super::repeated(twice).expect("refused");
        assert!(said.contains("`version` twice in one object"), "{said}");
        let once = br#"{"lent":[{"version":6,"release":"1.19.0"},{"version":6}]}"#;
        assert_eq!(super::repeated(once), None);
    }
}

async fn both_ways() {
    // Ana on this build, then Ana on the last release; Ana always lends.
    for ana_on_last in [false, true] {
        let round = if ana_on_last { "ana-last" } else { "ana-this" };
        let scene = Arc::new(Scene::new(&format!("canonical-{round}"), Engine::Chromium).await);
        let Ok(tag) = std::env::var(LAST) else {
            scene.never_ran(&format!(
                "{LAST} names no release: `sh crates/svrngs/tests/canonical/gate.sh` finds it and runs this"
            ));
            return;
        };
        let Some(last) = crate::mixed::last_release(&scene, &tag) else {
            return;
        };
        let Some(pages) = pages(&scene, std::slice::from_ref(&tag)) else {
            return;
        };
        let on_last = if ana_on_last { "Ana" } else { "Cy" };
        scene.runs(on_last, Some(last));
        let played = tokio::spawn(fresh(scene.clone(), round, tag, on_last, pages));
        if !judged(&scene, &["Ana", "Cy"], played.await) {
            return;
        }
    }
}

/// A round of [`both_ways`], in `scene`: Ana founds House, Cy joins, Ana
/// lends notes, and each computer's list is read three ways and notes
/// opened on it; `on_last`'s computer runs `tag`, the other this build.
async fn fresh(
    scene: Arc<Scene>,
    round: &str,
    tag: String,
    on_last: &str,
    pages: Vec<(String, PathBuf)>,
) {
    let build = |who: &str| match who == on_last {
        true => tag.clone(),
        false => "this build".to_string(),
    };
    eprintln!(
        "round {round}: Ana's computer runs {}, Cy's {}",
        build("Ana"),
        build("Cy")
    );
    let (ana, house) = scene.founds("Ana", "House").await;
    let cy = scene.joins("Cy", &ana.invites(&house).await, "House").await;
    let _notes = notes(&scene, &ana).await;
    for who in [&ana, &cy] {
        let (list, kept) = listed(&scene, who, &house, &build(&who.name)).await;
        for (release, site) in &pages {
            as_a_page(
                release,
                site,
                &kept,
                &format!("{}'s computer ({})", who.name, build(&who.name)),
            );
        }
        opens(who, &list).await;
    }
    eprintln!("round {round}: each list read three ways, notes opened on both computers");
}

/// A round's end, `played`, judged: could-not-judge, said in the scene's
/// place for gate.sh, when one of `people`'s computers met at n0's relays
/// ([`at_n0`]), whatever the round said; else its failure carried on.
/// Whether the next round may run.
fn judged(scene: &Scene, people: &[&str], played: Result<(), tokio::task::JoinError>) -> bool {
    let logs: Vec<_> = (people.iter())
        .map(|name| {
            (
                *name,
                scene.scratch(&name.to_lowercase()).join("svrngs.log"),
            )
        })
        .collect();
    if let Some(why) = at_n0(&logs) {
        return cannot::<()>(scene, &why).is_some();
    }
    if let Err(failed) = played {
        std::panic::resume_unwind(failed.into_panic());
    }
    true
}

/// The run can't be judged, and `why`, said in the scene's place, where
/// gate.sh reads it as could-not-judge: none, so the run stops here.
fn cannot<T>(scene: &Scene, why: &str) -> Option<T> {
    eprintln!("could not judge: {why}");
    std::fs::write(scene.scratch("could-not-judge.txt"), why).unwrap();
    None
}

/// Why a round can't be judged, by its computers' `logs`: one met its
/// groups at n0's relays, the emergency tier behind the test relay on
/// 127.0.0.1 (crates/svrngs-node/src/tiers.rs `behind`), which it takes
/// when that relay does not answer it, so the round met on the internet,
/// off this host, or not at all; or a log traces no tier, so that is not
/// known (people.rs `TRACED`). A log never written is a computer never
/// started.
fn at_n0(logs: &[(&str, PathBuf)]) -> Option<String> {
    for (name, log) in logs {
        let Ok(said) = std::fs::read_to_string(log) else {
            continue;
        };
        let at = log.display();
        if !said.contains(" tiers: ") {
            return Some(format!(
                "{name}'s computer traced no tier, so whether it met at n0's relays on the internet is not known: tests/scenes/people.rs `TRACED` must hold `tiers=debug`; its log is {at}"
            ));
        }
        let moved = |l: &&str| l.contains("at another tier now") && l.contains("to=Emergency");
        if let Some(line) = said.lines().find(moved) {
            return Some(format!(
                "{name}'s computer met its groups at n0's relays on the internet, behind the test relay on 127.0.0.1, which did not answer it: see that nothing on this computer keeps a program from 127.0.0.1, then run again. Its log, {at}, says: {line}"
            ));
        }
    }
    None
}

/// Each release's page as it shipped, by name: this build's as the page
/// tests build it (harness.rs `site`), each of `tags`' as
/// canonical/page.sh built it from the tag, each read by page.mjs before a
/// round, so a release whose page cannot be read is said never-ran, not
/// failed.
fn pages(scene: &Scene, tags: &[String]) -> Option<Vec<(String, PathBuf)>> {
    let empty = scene.scratch("empty.json");
    std::fs::write(&empty, r#"{"lent":[]}"#).unwrap();
    let mut pages = vec![(walk::THIS.to_string(), crate::harness::site().to_path_buf())];
    for tag in tags {
        let theirs = repo().join(format!("target/last-release/site-{tag}"));
        if !theirs.is_dir() {
            scene.never_ran(&format!(
                "{tag}'s page isn't at {}: `sh crates/svrngs/tests/canonical/page.sh {tag}` builds it",
                theirs.display()
            ));
            return None;
        }
        pages.push((tag.to_string(), theirs));
    }
    for (release, site) in &pages {
        let never = match page(site, &empty) {
            Err(why) => Some(why),
            Ok(lines) => (lines.first()).and_then(|l| l["never"].as_str().map(str::to_string)),
        };
        if let Some(why) = never {
            scene.never_ran(&format!("{release}'s page could not be read: {why}"));
            return None;
        }
    }
    Some(pages)
}

/// What page.mjs prints of the list at `list`, read by the page built at
/// `site`: a line a lend; else why node said nothing it could read.
fn page(site: &Path, list: &Path) -> Result<Vec<Value>, String> {
    let reader = repo().join("crates/svrngs/tests/canonical/page.mjs");
    let out = std::process::Command::new("node")
        .arg(reader)
        .arg(site)
        .arg(list)
        .output()
        .map_err(|e| format!("node does not run: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let printed = String::from_utf8_lossy(&out.stdout);
    let lines = printed.lines().map(serde_json::from_str::<Value>);
    lines
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{e}: {printed}"))
}

/// Notes, a plain web page on Ana's computer that answers a GET with
/// [`NOTES`] and a POST with its own body, lent to House as `svrngs share
/// <port> --kind notes --name notes --group House` lends it: the program,
/// killed on drop.
async fn notes(scene: &Scene, ana: &Person) -> tokio::process::Child {
    let app = "const [notes] = process.argv.slice(1); \
        const s = require('node:http').createServer((q, r) => { const got = []; \
        q.on('data', (c) => got.push(c)); \
        q.on('end', () => r.writeHead(200, { 'content-type': 'text/plain' }) \
        .end(q.method === 'POST' ? Buffer.concat(got) : notes)); }); \
        s.listen(0, '127.0.0.1', () => console.log(s.address().port));";
    let mut served = tokio::process::Command::new("node")
        .args(["-e", app, NOTES])
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs");
    use tokio::io::AsyncBufReadExt;
    let mut printed = tokio::io::BufReader::new(served.stdout.take().unwrap()).lines();
    let port = printed.next_line().await.unwrap();
    let port = port.expect("notes prints its port");
    let args = [
        "share", &port, "--kind", "notes", "--name", "notes", "--group", "House",
    ];
    let shared = scene.command(ana, &args, "\n").await;
    assert!(shared.contains("You lend notes"), "{shared}");
    served
}

/// `who`'s computer's list of `group`'s lends, once it lists Ana's notes
/// and names no computer that did not say what it lends, within the hang
/// guard: the list, and where its bytes are kept. Every answer is read by
/// [`repeated`] first: one key twice fails the round at once.
async fn listed(scene: &Scene, who: &Person, group: &str, build: &str) -> (Value, PathBuf) {
    let path = format!("/v1/lends?namespace={group}");
    let kept = scene.scratch(&format!("{}-lends.json", who.name.to_lowercase()));
    let mut list = Value::Null;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let (_, said) = who.asked(&path, None).await.expect("svrngs answers");
        std::fs::write(&kept, &said).unwrap();
        if let Some(why) = repeated(&said) {
            panic!(
                "{}'s computer ({build}) answered {path} with {why}: a page reads only the last of two (web/page/hand.js `holderOf`); the answer is {}",
                who.name,
                kept.display()
            );
        }
        list = serde_json::from_slice(&said).unwrap_or(Value::Null);
        let lent = list["lent"].as_array().into_iter().flatten();
        let notes = lent
            .into_iter()
            .any(|l| l["person"] == "Ana" && l["name"] == "notes");
        let unlisted = ["unanswered", "unheard", "refused", "older"];
        let quiet = unlisted
            .iter()
            .all(|k| list[k].as_array().is_some_and(Vec::is_empty));
        if notes && quiet {
            return (list, kept);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{}'s computer ({build}) never listed Ana's notes with every computer heard from within the hang guard: {list:#}; its log is {}",
        who.name,
        who.log().display()
    )
}

/// The list at `kept` read by `release`'s page, built at `site`: every lend on
/// it is on a computer that takes a holder's link, so none is `raw`.
fn as_a_page(release: &str, site: &Path, kept: &Path, whose: &str) {
    let read = page(site, kept).unwrap_or_else(|why| panic!("{release}'s page: {why}"));
    assert!(
        !read.is_empty(),
        "{release}'s page read no lend in {whose} list, {}",
        kept.display()
    );
    for lend in read {
        assert!(
            lend["raw"] == false,
            "{release}'s page (web/page/hand.js `holderOf`, its wasm's `links`) takes {}'s {}, in {whose} list, for a lend on an older svrngs, its version read as {}: it would hand the holder as bytes; the list is {}",
            lend["person"],
            lend["name"],
            lend["version"],
            kept.display()
        );
    }
}

/// `who`'s computer opens Ana's notes at its origin there, as a program on
/// it does (apps/client/svrngs.mjs): a GET gets [`NOTES`], a POST its body.
async fn opens(who: &Person, list: &Value) {
    let lent = list["lent"].as_array().into_iter().flatten();
    let notes = lent
        .into_iter()
        .find(|l| l["person"] == "Ana" && l["name"] == "notes");
    let origin = notes
        .and_then(|l| l["origin"].as_str())
        .expect("notes has an origin");
    let got = asked_as_app(&who.home, origin, None).await;
    assert_eq!(
        got,
        (200, NOTES.to_string()),
        "{} opens Ana's notes at {origin}",
        who.name
    );
    let sent = r#"{"from":"a POST, sent back"}"#;
    let got = asked_as_app(&who.home, origin, Some(sent.to_string())).await;
    assert_eq!(
        got,
        (200, sent.to_string()),
        "{}'s POST to Ana's notes at {origin}",
        who.name
    );
}

/// Why `said` is no JSON a strict reader takes, the first object holding a
/// key twice above all, where it is; `None` when it is one.
fn repeated(said: &[u8]) -> Option<String> {
    let mut read = serde_json::Deserializer::from_slice(said);
    let taken = Strict.deserialize(&mut read).and_then(|()| read.end());
    taken.err().map(|e| e.to_string())
}

/// A JSON value read whole, refused where one object holds a key twice:
/// serde_json's `Value`, as JavaScript's `JSON.parse`, keeps the last.
#[derive(Clone, Copy)]
struct Strict;

impl<'de> DeserializeSeed<'de> for Strict {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<(), D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("JSON")
    }
    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq.next_element_seed(self)?.is_some() {}
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(A::Error::custom(format!(
                    "the key `{key}` twice in one object"
                )));
            }
            map.next_value_seed(self)?;
        }
        Ok(())
    }
}
