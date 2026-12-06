//! **The canonical group** (docs/CHECKS.md, "The canonical group gate"):
//! Ana, Bo and Cy, made once by v1.13.3's own code and frozen in
//! `canonical/v1.13.3/` ([`make`]). House holds all three, Trip Ana and
//! Cy, and seven lends of every kind, as its MANIFEST.tsv lists them. A
//! run starts from a copy of it, never the fixture itself, held first to
//! its SHA256SUMS, with fresh stand-ins on the manifest's ports
//! (stand-in.mjs).
//!
//! [`jump`] takes the fixture straight to this build beside the last
//! release, each way round; [`walk`] takes one copy through every release
//! since v1.13.3 and on to this build, one computer at a time, as friends
//! update on different days, a round after each move.
//!
//! In every round ([`Canon::round`]), each lender approves what answers on
//! its lends' ports, as a person does after a restart (`spare` never); then
//! on every computer, for each group it stands in, its list of lends names
//! every lend of the group, and only those, with every computer heard
//! from; it holds no key twice; each page of a release in the round reads
//! it with that release's own wasm and takes no lend for an older svrngs's;
//! and every lend of another's that it may open opens, as its stand-in
//! answers (open.mjs), while `spare` is refused by its kind, its words kept
//! in the transcript.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::{repo, Engine};
use crate::people::{Person, Scene};

/// The release that made the fixture, and its folder's name.
const MADE_BY: &str = "v1.13.3";
/// Where gate.sh names the releases the walk goes through, oldest first,
/// [`MADE_BY`] the first.
const TAGS: &str = "CANONICAL_TAGS";
/// The computers, in the order the walk moves them.
const PEOPLE: [&str; 3] = ["Ana", "Bo", "Cy"];
/// Each group and who stands in it.
const GROUPS: [(&str, &[&str]); 2] = [("house", &PEOPLE), ("trip", &["Ana", "Cy"])];
/// The lend made and never approved again: what its friends are told, by
/// the kind svrngs marks its answer with (door.rs `REFUSED_HEADER`).
const SPARE: &str = "spare";
const SPARE_REFUSED: &str = "away";
/// What this build is called in a round's transcript.
pub(super) const THIS: &str = "this build";

/// The fixture is as it was made: every file SHA256SUMS lists, and no
/// other. Planted, watched failing: `board` written `boarD` in
/// ana/.svrngs/play.json, and a file added to bo/.svrngs/.
#[test]
fn the_fixture_is_as_it_was_made() {
    assert_eq!(changed(), None, "{}", fixture().display());
}

/// **Made once**: the fixture, by v1.13.3's own code, written to
/// `canonical/v1.13.3/` (make.sh runs this; never a gate).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run on demand by crates/svrngs/tests/canonical/v1.13.3/make.sh, which makes the fixture once"]
async fn make() {
    made().await
}

/// **The jump**: the fixture straight to this build, beside the last release.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run on demand by crates/svrngs/tests/canonical/gate.sh: a release's gate, never the whole check's"]
async fn jump() {
    jumped().await
}

/// **The walk**: the fixture through every release since, to this build.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run on demand by crates/svrngs/tests/canonical/gate.sh: a release's gate, never the whole check's"]
async fn walk() {
    walked().await
}

/// How a lend's bytes travel, as MANIFEST.tsv says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Http,
    Udp,
    Tcp,
}

/// A lend of the canonical group: one MANIFEST.tsv line.
#[derive(Debug, Clone)]
struct Lend {
    name: String,
    lender: String,
    group: String,
    how: How,
    port: u16,
    /// Whose Play is on for it, a port.
    play: Option<String>,
}

/// The fixture's folder.
fn fixture() -> PathBuf {
    repo().join(format!("crates/svrngs/tests/canonical/{MADE_BY}"))
}

/// MANIFEST.tsv's lends, every line held to its shape.
fn manifest() -> Vec<Lend> {
    let text = std::fs::read_to_string(fixture().join("MANIFEST.tsv")).expect("MANIFEST.tsv");
    let lines = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    let lend = |line: &str| {
        let [name, lender, group, how, port, play] = line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("MANIFEST.tsv: `{line}` is not six columns");
        };
        let how = match how {
            "http" => How::Http,
            "udp" => How::Udp,
            "tcp" => How::Tcp,
            other => panic!("MANIFEST.tsv: `{other}` is no way a lend travels"),
        };
        let port = port.parse().expect("MANIFEST.tsv: a port");
        let (name, lender, group) = (name.into(), lender.into(), group.into());
        let play = (play != "-").then(|| play.to_string());
        Lend {
            name,
            lender,
            group,
            how,
            port,
            play,
        }
    };
    lines.map(lend).collect()
}

/// The groups `who` stands in.
fn groups_of(who: &str) -> impl Iterator<Item = &'static str> + '_ {
    GROUPS
        .into_iter()
        .filter(move |(_, people)| people.contains(&who))
        .map(|(g, _)| g)
}

/// The stand-ins stopped, and gone once this returns, so the next run
/// finds their ports free.
async fn down(up: Vec<tokio::process::Child>) {
    for mut stand_in in up {
        let _ = stand_in.kill().await;
    }
}

/// One stand-in a lend, on its port, killed on drop; or why the round
/// can't be judged: another program holds a port.
async fn stand_ins(lends: &[Lend]) -> Result<Vec<tokio::process::Child>, String> {
    use tokio::io::AsyncBufReadExt;
    let script = repo().join("crates/svrngs/tests/canonical/stand-in.mjs");
    let mut up = Vec::new();
    for lend in lends {
        let mut served = tokio::process::Command::new("node")
            .arg(&script)
            .arg(&lend.name)
            .arg(lend.port.to_string())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node runs");
        let out = served.stdout.take().unwrap();
        let said = tokio::io::BufReader::new(out).lines().next_line().await;
        match said.unwrap_or_default().as_deref() {
            Some("ready") => up.push(served),
            Some("taken") => {
                return Err(format!(
                    "another program holds port {}, where {}'s {} is lent (MANIFEST.tsv): stop it (`lsof -nP -i :{}` names it), then run again",
                    lend.port, lend.lender, lend.name, lend.port
                ))
            }
            other => panic!("{}'s stand-in did not start: {other:?}", lend.name),
        }
    }
    Ok(up)
}

/// The group as a round finds it: each computer running, the release it
/// runs, each group's id, each release's page.
struct Canon {
    scene: Arc<Scene>,
    people: BTreeMap<&'static str, Person>,
    on: BTreeMap<&'static str, String>,
    ids: BTreeMap<&'static str, String>,
    sites: BTreeMap<String, PathBuf>,
    lends: Vec<Lend>,
}

impl Canon {
    fn new(scene: Arc<Scene>, lends: Vec<Lend>, sites: BTreeMap<String, PathBuf>) -> Canon {
        let (people, on, ids) = Default::default();
        Canon {
            scene,
            people,
            on,
            ids,
            sites,
            lends,
        }
    }

    /// `who`'s computer on `release`, started on its home as it stands.
    async fn starts(&mut self, who: &'static str, release: &str, exe: Option<PathBuf>) {
        if let Some(was) = self.people.remove(who) {
            was.quits().await;
        }
        self.scene.runs(who, exe);
        eprintln!("{who}'s computer runs {release}");
        self.on.insert(who, release.to_string());
        let started = self.scene.start(who, &[]).await;
        for (group, _) in GROUPS.iter().filter(|(_, p)| p.contains(&who)) {
            if !self.ids.contains_key(group) {
                self.ids.insert(group, started.group_named(group).await);
            }
        }
        self.people.insert(who, started);
    }

    /// Each computer stopped as a computer shutting down stops it, so the
    /// next run's finds its ports free.
    async fn ends(&mut self) {
        for (_, person) in std::mem::take(&mut self.people) {
            person.quits().await;
        }
    }

    /// The round, `named`: approvals, then every list read three ways on
    /// every computer, then every lend opened.
    async fn round(&self, named: &str) {
        let on: Vec<_> = self.on.iter().map(|(w, r)| format!("{w} on {r}")).collect();
        eprintln!("round {named}: {}", on.join(", "));
        for lend in self.lends.iter().filter(|l| l.name != SPARE) {
            approves(&self.people[lend.lender.as_str()], &self.ids, lend).await;
        }
        let releases: std::collections::BTreeSet<&String> = self.on.values().collect();
        for (who, person) in &self.people {
            for group in groups_of(who) {
                let list = self.listed(named, who, person, group).await;
                for release in &releases {
                    let whose = format!("{who}'s computer ({}), {group}", self.on[who]);
                    crate::canonical::as_a_page(release, &self.sites[*release], &list, &whose);
                }
            }
        }
        for (who, person) in &self.people {
            for lend in self.lends.iter().filter(|l| l.lender != *who) {
                let plays = lend.how == How::Http || lend.play.as_deref() == Some(*who);
                if plays && groups_of(who).any(|g| g == lend.group) {
                    self.opens(who, person, lend).await;
                }
            }
        }
        eprintln!("round {named}: every list read three ways and every lend opened");
    }

    /// `who`'s list of `group`'s lends, once it names every lend of the
    /// group and every computer of it was heard from, within the hang
    /// guard; every answer read by the strict reader first. Where its last
    /// bytes are kept.
    async fn listed(&self, round: &str, who: &str, person: &Person, group: &str) -> PathBuf {
        let path = format!("/v1/lends?namespace={}", self.ids[group]);
        let kept = self
            .scene
            .scratch(&format!("{round}-{}-{group}.json", who.to_lowercase()));
        let wanted: Vec<_> = self.lends.iter().filter(|l| l.group == group).collect();
        let build = &self.on[who];
        let mut list = Value::Null;
        for _ in 0..crate::people::tries(Duration::from_millis(500)) {
            let (_, said) = person.asked(&path, None).await.expect("svrngs answers");
            std::fs::write(&kept, &said).unwrap();
            if let Some(why) = crate::canonical::repeated(&said) {
                panic!(
                    "{who}'s computer ({build}) answered {path} with {why}: a page reads only the last of two (web/page/hand.js `holderOf`); the answer is {}",
                    kept.display()
                );
            }
            list = serde_json::from_slice(&said).unwrap_or(Value::Null);
            let lent: Vec<_> = list["lent"].as_array().into_iter().flatten().collect();
            let names = |l: &&Value| {
                format!(
                    "{}'s {}",
                    l["person"].as_str().unwrap_or("?"),
                    l["name"].as_str().unwrap_or("?")
                )
            };
            let listed: std::collections::BTreeSet<_> = lent.iter().map(names).collect();
            let named = |l: &&Lend| format!("{}'s {}", l.lender, l.name);
            let all: std::collections::BTreeSet<_> = wanted.iter().map(named).collect();
            let quiet = ["unanswered", "unheard", "refused", "older"]
                .iter()
                .all(|k| list[k].as_array().is_some_and(Vec::is_empty));
            if listed.is_superset(&all) && quiet {
                let more: Vec<_> = listed.difference(&all).collect();
                assert!(
                    more.is_empty(),
                    "{who}'s computer ({build}) lists {more:?} in {group}, which lends no such thing (MANIFEST.tsv); the list is {}",
                    kept.display()
                );
                return kept;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!(
            "{who}'s computer ({build}) never listed {group}'s lends, every computer heard from, within the hang guard: {list:#}; the list is {}, its log {}",
            kept.display(),
            person.log().display()
        )
    }

    /// `who`'s computer opens `lend` as a program on it does (open.mjs):
    /// at its address in `who`'s list, or, a port, at the address Play
    /// gave it; `spare` refused by its kind.
    async fn opens(&self, who: &str, person: &Person, lend: &Lend) {
        let build = &self.on[who];
        let at = match lend.how {
            How::Http => self.origin(person, lend).await,
            How::Udp | How::Tcp => played(person, lend).await,
        };
        let said = open(person, lend, &at).await;
        let whose = format!(
            "{who}'s computer ({build}) opening {}'s {} at {at}",
            lend.lender, lend.name
        );
        eprintln!("{whose}: {said}");
        if lend.name == SPARE {
            assert_eq!(
                said["refused"], SPARE_REFUSED,
                "{whose}, a lend whose stand-in its lender never approved: {said}"
            );
            let words = said["words"].as_str().unwrap_or_default();
            assert!(
                !words.trim().is_empty(),
                "{whose} is refused with no words: {said}"
            );
            return;
        }
        assert_eq!(
            said["ok"],
            true,
            "{whose}: {said}; its log is {}",
            person.log().display()
        );
    }

    /// Where `who`'s list says `lend` is opened on it.
    async fn origin(&self, person: &Person, lend: &Lend) -> String {
        let path = format!("/v1/lends?namespace={}", self.ids[lend.group.as_str()]);
        let list = person.get(&path).await;
        let lent = list["lent"].as_array().into_iter().flatten();
        let row = lent
            .into_iter()
            .find(|l| l["person"] == lend.lender && l["name"] == lend.name);
        let origin = row.and_then(|l| l["origin"].as_str());
        origin
            .unwrap_or_else(|| panic!("{}'s {} has no origin: {list:#}", lend.lender, lend.name))
            .to_string()
    }
}

/// `lender`'s approval of what answers on `lend`'s port now, as its home
/// page's Keep sharing it sends, where its own row of the list asks for one:
/// a door gives a token only where approving would be taken, so a lend
/// still open after its computer's restart shows none and needs none
/// (door.rs `lends`, since V1.14.0). Held with no token is a lend its
/// lender could not open again, and fails.
async fn approves(lender: &Person, ids: &BTreeMap<&'static str, String>, lend: &Lend) {
    let path = format!("/v1/lends?namespace={}", ids[lend.group.as_str()]);
    let list = lender.get(&path).await;
    let mine = list["lent"].as_array().into_iter().flatten();
    let row = mine
        .into_iter()
        .find(|l| l["person"] == lend.lender && l["name"] == lend.name);
    let row = row.unwrap_or_else(|| {
        panic!(
            "{}'s list has no row of {}: {list:#}",
            lend.lender, lend.name
        )
    });
    let Some(token) = row["token"].as_str() else {
        assert!(
            row.get("held").is_none_or(Value::is_null),
            "{}'s {} is held and its row offers no token to open it again: {list:#}",
            lend.lender,
            lend.name
        );
        return;
    };
    let approve = format!("/v1/lends/{}/approve", lend.name);
    let (status, said) = lender.post(&approve, &json!({ "token": token })).await;
    assert!(
        status < 300,
        "{} approves what answers on {}'s port: {status} {said}",
        lend.lender,
        lend.name
    );
}

/// Where Play opens `lend` on `who`'s computer, once it says it is open.
async fn played(who: &Person, lend: &Lend) -> String {
    let mut plays = Value::Null;
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        plays = who.get("/v1/play").await;
        let on = plays.as_array().into_iter().flatten();
        let mut on = on.into_iter();
        if let Some(p) = on.find(|p| p["name"] == lend.name && p["open"]["is"] == "at") {
            return p["at"].as_str().expect("where it is open").to_string();
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{}'s Play never opened {}'s {} within the hang guard: {plays:#}",
        who.name, lend.lender, lend.name
    )
}

/// What open.mjs says of `lend` opened at `at` on `who`'s computer.
async fn open(who: &Person, lend: &Lend, at: &str) -> Value {
    let mut node = tokio::process::Command::new("node");
    node.arg(repo().join("crates/svrngs/tests/canonical/open.mjs"))
        .arg(who.home.join(".svrngs"))
        .arg(&lend.name)
        .arg(at);
    let out = crate::people::ended(&format!("open.mjs {}", lend.name), node).await;
    let printed = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(printed.trim()).unwrap_or_else(|_| {
        panic!(
            "open.mjs {} printed {printed}{}",
            lend.name,
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// `from`'s files copied to `to`, each folder made as a file needs it, as
/// git checks a tree out: a folder holding none is not made; and none that
/// `left` leaves out.
fn copy(from: &Path, to: &Path, left: fn(&Path) -> bool) {
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let entry = entry.unwrap();
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().unwrap().is_dir() {
            copy(&from, &to, left);
        } else if !left(&from) {
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

/// What svrngs makes again each start, or holds of this host alone, so
/// never frozen: the locks of a run and of each lend, the address and
/// token it answers programs at, the log the scene keeps, the store of
/// files, empty in a group that shares none (1 MB of a database, the same
/// on each computer), and `synced.json`, the host's own paths to each
/// group's folder, so a run on a copy writes none outside its place.
fn runtime(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let runs = ["lock", "api", "token", "svrngs.log", "synced.json"];
    runs.contains(&&*name)
        || name.ends_with(".lock")
        || file.components().any(|c| c.as_os_str() == "blobs")
}

/// Each release's svrngs and page, by name, for `tags`: the program its
/// computers run (mixed.rs `last_release`) and its built page; this
/// build's page beside them. None, said never-ran, when one is missing.
fn builds(
    scene: &Scene,
    tags: &[String],
) -> Option<(BTreeMap<String, PathBuf>, BTreeMap<String, PathBuf>)> {
    let mut exes = BTreeMap::new();
    for tag in tags {
        exes.insert(tag.clone(), crate::mixed::last_release(scene, tag)?);
    }
    let sites = crate::canonical::pages(scene, tags)?;
    Some((exes, sites.into_iter().collect()))
}

/// Why the fixture is not as it was made: a file its SHA256SUMS lists
/// changed or gone, or one it does not list; none when it is.
fn changed() -> Option<String> {
    let Ok(sums) = std::fs::read_to_string(fixture().join("SHA256SUMS")) else {
        return Some("it has no SHA256SUMS".into());
    };
    let mut listed = std::collections::BTreeSet::new();
    for line in sums.lines() {
        let (sum, file) = line.split_once("  ").unwrap_or((line, ""));
        listed.insert(file.to_string());
        let bytes = std::fs::read(fixture().join(file)).unwrap_or_default();
        let now = ring::digest::digest(&ring::digest::SHA256, &bytes);
        let now: String = now.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        if now != sum {
            return Some(format!("{file} is not the file SHA256SUMS lists"));
        }
    }
    let mut held = Vec::new();
    for home in PEOPLE.map(str::to_lowercase) {
        files(&fixture(), &fixture().join(home), &mut held);
    }
    let more: Vec<_> = held.iter().filter(|f| !listed.contains(*f)).collect();
    (!more.is_empty()).then(|| format!("SHA256SUMS lists none of {more:?}"))
}

/// Every file under `dir`, as a path from `root`.
fn files(root: &Path, dir: &Path, into: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.file_type().unwrap().is_dir() {
            true => files(root, &entry.path(), into),
            false => into.push(
                entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            ),
        }
    }
}

/// The fixture's lends, its stand-ins up, and each home copied into the
/// scene's place; or none, said never-ran or could-not-judge. `summed`,
/// the fixture is first held to its SHA256SUMS, and fails the run where
/// it changed; make.sh's own round takes it before it is summed.
async fn set(scene: &Scene, summed: bool) -> Option<(Vec<Lend>, Vec<tokio::process::Child>)> {
    let made = format!("sh crates/svrngs/tests/canonical/{MADE_BY}/make.sh");
    let sums = fixture().join("SHA256SUMS");
    if !fixture().join("MANIFEST.tsv").is_file() || (summed && !sums.is_file()) {
        scene.never_ran(&format!(
            "the fixture is not at {}: `{made}` makes it",
            fixture().display()
        ));
        return None;
    }
    if let Some(why) = summed.then(changed).flatten() {
        panic!(
            "the fixture {MADE_BY} made is not as it was made: {why}. It is never edited; `git checkout {}` puts it back",
            fixture().display()
        );
    }
    let lends = manifest();
    let up = match stand_ins(&lends).await {
        Ok(up) => up,
        Err(why) => return crate::canonical::cannot(scene, &why),
    };
    for who in PEOPLE {
        let home = who.to_lowercase();
        copy(&fixture().join(&home), &scene.scratch(&home), |_| false);
    }
    Some((lends, up))
}

/// The fixture made by [`MADE_BY`]'s own svrngs, at the scenes' build
/// relay, written to `canonical/<MADE_BY>/` without what svrngs makes
/// again each start ([`runtime`]); then taken as a run takes it, copied
/// as git checks it out into a new place, its computers meeting at another
/// relay, with new stand-ins, and played a round there, so a fixture that
/// does not meet again, or misses a lend, is never written whole.
async fn made() {
    let scene = Arc::new(Scene::new("canonical-make", Engine::Chromium).await);
    let Some(exe) = crate::mixed::last_release(&scene, MADE_BY) else {
        return;
    };
    let lends = manifest();
    let up = match stand_ins(&lends).await {
        Ok(up) => up,
        Err(why) => return crate::canonical::cannot(&scene, &why).unwrap_or(()),
    };
    for who in PEOPLE {
        scene.runs(who, Some(exe.clone()));
    }
    let making = tokio::spawn(making(scene.clone(), lends.clone()));
    if !crate::canonical::judged(&scene, &PEOPLE, making.await) {
        return;
    }
    drop(up);
    for who in PEOPLE {
        let home = who.to_lowercase();
        let _ = std::fs::remove_dir_all(fixture().join(&home));
        copy(&scene.scratch(&home), &fixture().join(&home), runtime);
    }
    // Taken again, as a run takes it, at a relay of its own.
    let again = Arc::new(Scene::new("canonical-made", Engine::Chromium).await);
    let Some((lends, up)) = set(&again, false).await else {
        return;
    };
    let dir = again.scratch(MADE_BY);
    std::fs::create_dir_all(&dir).unwrap();
    let elsewhere = crate::harness::relay_url(&again.relay);
    let built = repo().join(format!("target/last-release/svrngs-{MADE_BY}-test-key"));
    let exe = crate::as_main::installed_from(&dir, &built, &elsewhere);
    let sites = BTreeMap::from([(
        MADE_BY.to_string(),
        repo().join(format!("target/last-release/site-{MADE_BY}")),
    )]);
    let mut canon = Canon::new(again.clone(), lends, sites);
    let checked = tokio::spawn(async move {
        for who in PEOPLE {
            canon.starts(who, MADE_BY, Some(exe.clone())).await;
        }
        canon.round("made").await;
    });
    crate::canonical::judged(&again, &PEOPLE, checked.await);
    drop(up);
}

/// The making, in `scene`: Ana makes house, Bo and Cy join it by her
/// links; Ana makes trip and Cy joins it; each lends what MANIFEST.tsv
/// says; and Play is turned on for each port on the computer it names. Then each computer stops as a
/// computer shutting down stops it.
async fn making(scene: Arc<Scene>, lends: Vec<Lend>) {
    let ana = scene.start("Ana", &["new", "house", "--as", "Ana"]).await;
    let house = ana.group_named("house").await;
    let bo = scene.joins("Bo", &ana.invites(&house).await, "house").await;
    let cy = scene.joins("Cy", &ana.invites(&house).await, "house").await;
    scene
        .command(&ana, &["new", "trip", "--as", "Ana"], "")
        .await;
    let trip = ana.group_named("trip").await;
    let link = ana.invites(&trip).await;
    scene.command(&cy, &["join", &link, "--as", "Cy"], "").await;
    cy.group_named("trip").await;
    let people = BTreeMap::from([("Ana", ana), ("Bo", bo), ("Cy", cy)]);
    let ids = BTreeMap::from([("house", house), ("trip", trip)]);
    for lend in &lends {
        let port = lend.port.to_string();
        let mut args = vec![
            "share",
            &port,
            "--kind",
            &lend.name,
            "--name",
            &lend.name,
            "--group",
            &lend.group,
        ];
        match lend.how {
            How::Udp => args.push("--udp"),
            How::Tcp => args.push("--tcp"),
            How::Http => {}
        }
        let shared = scene
            .command(&people[lend.lender.as_str()], &args, "\n")
            .await;
        eprintln!("{} `svrngs {}`: {shared}", lend.lender, args.join(" "));
        assert!(
            shared.contains(&format!("You lend {}", lend.name)),
            "{shared}"
        );
    }
    for lend in lends.iter().filter(|l| l.how != How::Http) {
        let path = format!("/v1/lends?namespace={}", ids[lend.group.as_str()]);
        for (who, person) in people
            .iter()
            .filter(|(w, _)| lend.play.as_deref() == Some(**w))
        {
            person
                .lent_by(&ids[lend.group.as_str()], &lend.lender, &lend.name)
                .await;
            let list = person.get(&path).await;
            let row = list["lent"].as_array().into_iter().flatten();
            let row = row
                .into_iter()
                .find(|l| l["person"] == lend.lender && l["name"] == lend.name);
            let key = row.and_then(|l| l["key"].as_str());
            let key = key.unwrap_or_else(|| {
                panic!("{}'s {} names no key: {list:#}", lend.lender, lend.name)
            });
            let on = json!({ "on": { "key": key, "name": lend.name } });
            let (status, said) = person.post("/v1/play", &on).await;
            assert!(
                status < 300,
                "{who} turns Play on for {}: {status} {said}",
                lend.name
            );
        }
    }
    for (who, person) in &people {
        for group in groups_of(who) {
            let list = person
                .get(&format!("/v1/lends?namespace={}", ids[group]))
                .await;
            let kept = scene.scratch(&format!("made-{}-{group}.json", who.to_lowercase()));
            std::fs::write(kept, serde_json::to_vec_pretty(&list).unwrap()).unwrap();
        }
    }
    for (_, person) in people {
        person.quits().await;
    }
}

/// The jump, two rounds, each from a new copy of the fixture: round A,
/// Ana's and Cy's computers on this build and Bo's on the last release;
/// round B the other way round. So each lend's lender runs each build, and
/// each lend is opened by a friend on each.
async fn jumped() {
    for (round, bo_on_this) in [("a", false), ("b", true)] {
        let scene =
            Arc::new(Scene::new(&format!("canonical-jump-{round}"), Engine::Chromium).await);
        let Ok(last) = std::env::var(crate::canonical::LAST) else {
            let finds = "`sh crates/svrngs/tests/canonical/gate.sh jump` finds it and runs this";
            return scene.never_ran(&format!(
                "{} names no release: {finds}",
                crate::canonical::LAST
            ));
        };
        let Some((exes, sites)) = builds(&scene, std::slice::from_ref(&last)) else {
            return;
        };
        let Some((lends, up)) = set(&scene, true).await else {
            return;
        };
        let mut canon = Canon::new(scene.clone(), lends, sites);
        let jumps = tokio::spawn(async move {
            for who in PEOPLE {
                match (who == "Bo") == bo_on_this {
                    true => canon.starts(who, THIS, None).await,
                    false => canon.starts(who, &last, Some(exes[&last].clone())).await,
                }
            }
            canon.round(&format!("jump-{round}")).await;
            canon.ends().await;
        });
        let judged = crate::canonical::judged(&scene, &PEOPLE, jumps.await);
        down(up).await;
        if !judged {
            return;
        }
    }
}

/// The walk, from one copy of the fixture, its data kept throughout: a
/// round with every computer on [`MADE_BY`], then, for each release since
/// and this build last, Ana's computer moves to it and a round runs, then
/// Bo's and a round, then Cy's and a round.
async fn walked() {
    let scene = Arc::new(Scene::new("canonical-walk", Engine::Chromium).await);
    let tags: Vec<String> = std::env::var(TAGS)
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    if tags.first().map(String::as_str) != Some(MADE_BY) {
        let finds =
            "`sh crates/svrngs/tests/canonical/gate.sh walk` names them from git and runs this";
        return scene.never_ran(&format!(
            "{TAGS} names no releases from {MADE_BY} on ({tags:?}): {finds}"
        ));
    }
    let Some((exes, sites)) = builds(&scene, &tags) else {
        return;
    };
    let Some((lends, up)) = set(&scene, true).await else {
        return;
    };
    let mut canon = Canon::new(scene.clone(), lends, sites);
    let walks = tokio::spawn(async move {
        for who in PEOPLE {
            canon
                .starts(who, MADE_BY, Some(exes[MADE_BY].clone()))
                .await;
        }
        canon.round(MADE_BY).await;
        for release in tags[1..].iter().map(String::as_str).chain([THIS]) {
            for who in PEOPLE {
                canon.starts(who, release, exes.get(release).cloned()).await;
                let release = if release == THIS { "this" } else { release };
                canon
                    .round(&format!("{}-{release}", who.to_lowercase()))
                    .await;
            }
        }
        canon.ends().await;
    });
    crate::canonical::judged(&scene, &PEOPLE, walks.await);
    down(up).await;
}
