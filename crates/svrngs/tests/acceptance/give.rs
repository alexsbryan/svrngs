//! Give: what each Give scenario does alike (catalog §2.8, its cast). One
//! group, Elm: Cy makes it and Bo joins, each on a Linux computer of their
//! own. Cy brings Give to Elm with the stand-in's card on its shelf, and
//! Give is turned on where a scenario says. The card is the gate's stand-in
//! image (scripts/gate/README.md, "A computer in the gate"): HTTP on 8080,
//! one state volume holding `starts`, a line each start, and `saved`,
//! written as SIGTERM stops it.
//!
//! A person's decision is written as Give's page writes it, to the
//! carried page's own `svrngs/acts` on their own computer, signed there as
//! that computer's person (apps/give/page/index.js `write`); what the page
//! reads is its one fold over the same route at the page's clock
//! ([`view`]). An app is opened as a member opens it, through their own
//! svrngs, and its `starts` read there: a state carried is its lines kept.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::computer::{until, Computer, Give, Release, World};

/// Which Give the scenarios run against: today's program beside svrngs.
pub(crate) const GIVE: Give = Give::Today;

/// The app's name on Give's shelf: its card's folder (give's `Shelf`).
pub(crate) const APP: &str = "standin";

/// Where the gate image keeps the stand-in's image reference, digest and
/// all, for a card to pin (scripts/gate/Containerfile).
const STANDIN_REF: &str = "/usr/lib/svrngs-gate/standin.ref";

/// The stand-in's image, pinned, as the gate image built it; or why it
/// can't be had here.
pub(crate) fn image() -> Result<String, String> {
    std::fs::read_to_string(STANDIN_REF)
        .map(|r| r.trim().to_string())
        .map_err(|e| format!("no stand-in image reference at {STANDIN_REF} ({e}): rebuild svrngs-gate from scripts/gate/Containerfile"))
}

/// Whether podman here can make a pod, as Give makes one for each app
/// (runtime.rs `start`, `podman pod create`); or why not. A pod's infra
/// container runs podman's pause image, which podman 4.9 builds from
/// catatonit, a package podman only recommends: without it every start
/// failed, "building local pause image: finding pause binary: exec:
/// \"catatonit\": executable file not found in $PATH" (the first run of
/// g_start_01 in an image that installed podman with no recommends, as
/// scripts/gate/Containerfile does).
fn pods() -> Result<(), String> {
    let found = ["/usr/libexec/podman/catatonit", "/usr/bin/catatonit"]
        .iter()
        .any(|p| Path::new(p).is_file());
    found.then_some(()).ok_or_else(|| {
        "podman here can make no pod: no catatonit, the pause program podman 4.9 builds a pod's infra image from, which podman only recommends: add catatonit to scripts/gate/Containerfile's podman line".into()
    })
}

/// The stand-in's card, as its compose.yaml: `args` its own (standin.sh's
/// head comment), its state the volume `data`, and `health` how often its
/// health is asked, and how many times before it is called unhealthy.
pub(crate) fn card_text(image: &str, args: &[&str], health: (u32, u32)) -> String {
    let args: Vec<String> = ["--port", "8080", "--dir", "/data", "--save"]
        .iter()
        .chain(args)
        .map(|a| format!("{a:?}"))
        .collect();
    format!(
        "services:
  web:
    image: {image}
    command: [{}]
    volumes: [\"data:/data\"]
    ports: [\"8080:8080\"]
    healthcheck:
      test: [\"CMD\", \"wget\", \"-q\", \"-O\", \"/dev/null\", \"http://127.0.0.1:8080/starts\"]
      interval: {}s
      retries: {}
volumes:
  data: {{}}
x-svrngs:
  title: Stand-in
  about: A page that counts how often it has started.
  door: {{ port: 8080, protocol: http }}
  state: [data]
",
        args.join(", "),
        health.0,
        health.1
    )
}

/// The card `text` for the app `kind`, written into `at`'s home as a
/// person keeps a card they give Give: its folder.
pub(crate) fn card_at(at: &Computer, kind: &str, text: &str) -> PathBuf {
    let dir = at.home.join("cards").join(kind);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("compose.yaml"), text).unwrap();
    dir
}

/// A scenario's group, Elm, its two computers, and the stand-in's image.
pub(crate) struct Elm {
    pub cy: Computer,
    pub bo: Computer,
    pub id: String,
    pub image: String,
}

/// Elm made by Cy and joined by Bo, Give brought to it from Cy's computer
/// with the stand-in's card (its `text`, else the plain one), and Give
/// turned on on each computer `on` names; or none, the scenario said
/// never-ran or could-not-judge.
pub(crate) async fn elm_with(world: &World, on: &[&str], text: Option<String>) -> Option<Elm> {
    elm_seamed(world, on, text, &[]).await
}

/// A seam a scenario asks of the Give on one computer, before it is
/// turned on there (computer.rs `give_clock`, `give_faults`).
pub(crate) enum Seam {
    /// Its realtime clock, read this many seconds from the wall's, and
    /// moved by the scenario.
    Clock(i64),
    /// The podman and svrngs it runs, failing what the scenario plants.
    Faults,
}

/// [`elm_with`], each of `seams` asked of the computer it names first.
pub(crate) async fn elm_seamed(
    world: &World,
    on: &[&str],
    text: Option<String>,
    seams: &[(&str, Seam)],
) -> Option<Elm> {
    elm_of(world, on, text, seams, None).await
}

/// [`elm_seamed`], both computers running `release`'s svrngs and Give
/// where one is named ([`World::computer_of`]).
pub(crate) async fn elm_of(
    world: &World,
    on: &[&str],
    text: Option<String>,
    seams: &[(&str, Seam)],
    release: Option<&Release>,
) -> Option<Elm> {
    let image = can_give(world)?;
    let (cy, bo, id) = members_of(world, release).await?;
    let text = text.unwrap_or_else(|| card_text(&image, &[], (1, 10)));
    let card = card_at(&cy, APP, &text);
    card_at(&bo, APP, &text);
    cy.give_brought("elm", &[&card], GIVE).await;
    let at = |who: &str| if who == "cy" { &cy } else { &bo };
    for (who, seam) in seams {
        match seam {
            Seam::Clock(offset) => clocked(world, at(who), *offset)?,
            Seam::Faults => at(who).give_faults(),
        }
    }
    for who in on {
        at(who).give_on(&[&card_of(at(who))], GIVE);
    }
    for (who, _) in seams.iter().filter(|(_, s)| matches!(s, Seam::Clock(_))) {
        clock_taken(world, at(who)).await?;
    }
    Some(Elm { cy, bo, id, image })
}

/// `at`'s Give clock set `offset` seconds from the wall's, to be moved by
/// the scenario; or none, the scenario `world` said never-ran.
pub(crate) fn clocked(world: &World, at: &Computer, offset: i64) -> Option<()> {
    match at.give_clock(offset) {
        Ok(()) => Some(()),
        Err(crate::computer::Unready::NeverRan(why)) => {
            crate::unjudged::never_ran(&format!("{}: {why}", world.name()));
            None
        }
        Err(crate::computer::Unready::CouldNotJudge(why)) => {
            crate::unjudged::unjudged(&format!("{}: {why}", world.name()));
            None
        }
    }
}

/// Once `at`'s Give runs reading the clock the scenario moves; or none,
/// the scenario `world` said never-ran with why.
pub(crate) async fn clock_taken(world: &World, at: &Computer) -> Option<()> {
    match at.give_clock_taken().await {
        Ok(()) => Some(()),
        Err(why) => {
            crate::unjudged::never_ran(&format!("{}: {why}", world.name()));
            None
        }
    }
}

/// The stand-in `at` runs of `image` crashed, as an app ends on a fault of
/// its own: SIGUSR1 to it, which it exits 1 on (scripts/gate/standin.sh),
/// by the person's podman; once their podman says it runs no more.
pub(crate) async fn crashes(at: &Computer, image: &str) {
    let running = at.running(image);
    assert_eq!(
        running.len(),
        1,
        "one stand-in runs on {}: {running:?}",
        at.name
    );
    let id = running[0]["Id"].as_str().unwrap();
    let said = at.podman(&["kill", "--signal", "USR1", id]);
    assert_eq!(said.code, 0, "podman kill on {}: {said:?}", at.name);
    until(&format!("the stand-in on {} ends", at.name), || async {
        (runs(at, image) == 0).then_some(())
    })
    .await;
}

/// The host port `at`'s running stand-in of `image` is published on.
pub(crate) fn published(at: &Computer, image: &str) -> u64 {
    let running = at.running(image);
    assert_eq!(
        running.len(),
        1,
        "one stand-in runs on {}: {running:?}",
        at.name
    );
    running[0]["Ports"][0]["host_port"]
        .as_u64()
        .expect("a published port")
}

/// The stand-in's image, where this computer can run Give's pods; else
/// none, the scenario `world` said never-ran with what is missing.
pub(crate) fn can_give(world: &World) -> Option<String> {
    match image().and_then(|image| pods().map(|()| image)) {
        Ok(image) => Some(image),
        Err(why) => {
            crate::unjudged::never_ran(&format!("{}: {why}", world.name()));
            None
        }
    }
}

/// Cy's computer and Bo's, and Elm, made by Cy and joined by Bo.
pub(crate) async fn members(world: &World) -> Option<(Computer, Computer, String)> {
    members_of(world, None).await
}

/// [`members`], running `release`'s svrngs where one is named.
async fn members_of(
    world: &World,
    release: Option<&Release>,
) -> Option<(Computer, Computer, String)> {
    let cy = world.computer_of("cy", release).await?;
    let bo = world.computer_of("bo", release).await?;
    let id = cy.founds("elm").await;
    bo.joins(&cy.invites(&id).await, "elm").await;
    Some((cy, bo, id))
}

/// Elm with Give on both computers.
pub(crate) async fn elm(world: &World) -> Option<Elm> {
    elm_with(world, &["cy", "bo"], None).await
}

/// Where `at`'s browser opens its own computer's Give in the group `id`,
/// as its home page lists it: a write is signed by the computer the page
/// is open on (crates/svrngs-node/src/carried.rs `acts`).
pub(crate) async fn page(at: &Computer, id: &str) -> String {
    let key = at.key().await;
    until(&format!("{} lists its own Give", at.name), || async {
        let lends = at.record(&format!("/v1/lends?namespace={id}")).await;
        let own = (lends["lent"].as_array()?.iter())
            .find(|l| l["kind"] == "give" && l["key"] == key.as_str());
        Some(own?["origin"].as_str()?.to_string())
    })
    .await
}

/// What `at`'s Give page reads at `svrngs/acts` (index.js `show`).
pub(crate) async fn acts(at: &Computer, id: &str) -> Value {
    let origin = page(at, id).await;
    let (status, body) = at.at_origin(&origin, "GET", "/svrngs/acts", None).await;
    assert_eq!(status, 200, "{}'s Give reads svrngs/acts: {body}", at.name);
    serde_json::from_str(&body).unwrap()
}

/// What `at`'s Give page says, at the page's clock `now` in seconds, or
/// none: Give's one fold over what it reads (give_fold `answer`, the
/// decision index.js renders in words).
pub(crate) async fn view(at: &Computer, id: &str, now: Option<i64>) -> Value {
    let read = acts(at, id).await;
    let asked = json!({ "ops": read["ops"], "now": now });
    let answer: Value = serde_json::from_str(&give_fold::answer(&asked.to_string())).unwrap();
    answer["ok"].clone()
}

/// `op` written by `at`'s person on their Give page, as the page posts
/// it (index.js `write`): the status and the answer.
pub(crate) async fn write(at: &Computer, id: &str, op: Value) -> (u16, Value) {
    let origin = page(at, id).await;
    let body = json!({ "op": op });
    let (status, said) = at
        .at_origin(&origin, "POST", "/svrngs/acts", Some(&body))
        .await;
    (
        status,
        serde_json::from_str(&said).unwrap_or(Value::String(said)),
    )
}

/// The card version Give's page offers for the stand-in (its `cards.json`).
pub(crate) async fn offered(at: &Computer, id: &str) -> String {
    offered_of(at, id, APP).await
}

/// The card version Give's page offers for `app`.
pub(crate) async fn offered_of(at: &Computer, id: &str, app: &str) -> String {
    let origin = page(at, id).await;
    until(
        &format!("{}'s Give page reads its shelf", at.name),
        || async {
            let (status, body) = at.at_origin(&origin, "GET", "/cards.json", None).await;
            let cards: Value = serde_json::from_str(&body).ok().filter(|_| status == 200)?;
            let card = cards.as_array()?.iter().find(|c| c["kind"] == app)?;
            Some(card["version"].as_str()?.to_string())
        },
    )
    .await
}

/// The keeping of the stand-in in what `at`'s page reads now, once
/// `ready` says it is as awaited.
pub(crate) async fn keeping(
    at: &Computer,
    id: &str,
    what: &str,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    keeping_of(at, id, APP, what, ready).await
}

/// The keeping of `app`, as [`keeping`].
pub(crate) async fn keeping_of(
    at: &Computer,
    id: &str,
    app: &str,
    what: &str,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    until(what, || async {
        let read = view(at, id, None).await;
        Some(read["apps"][app].clone()).filter(|k| !k.is_null() && ready(k))
    })
    .await
}

/// Once `at`'s Give says in the group that it can keep: the page counts it
/// among the computers that can (the fold's `can_keep`).
pub(crate) async fn ready(at: &Computer, id: &str) {
    let key = at.key().await;
    until(&format!("{}'s Give says it can keep", at.name), || async {
        let read = view(at, id, None).await;
        read["can_keep"].get(&key).map(drop)
    })
    .await
}

/// `at`'s person presses Start it for the group on the stand-in's row:
/// the keeping, once the page reads it kept by `at`'s computer.
pub(crate) async fn starts(at: &Computer, id: &str) -> Value {
    starts_of(at, id, APP).await
}

/// `at`'s person presses Start it for the group on `app`'s row.
pub(crate) async fn starts_of(at: &Computer, id: &str, app: &str) -> Value {
    ready(at, id).await;
    let version = offered_of(at, id, app).await;
    let op = json!({ "kind": "started", "app": app, "card": version, "agreed": false });
    let (status, said) = write(at, id, op).await;
    assert!(
        (200..300).contains(&status),
        "{} starts {app}: {status} {said}",
        at.name
    );
    let key = at.key().await;
    let what = format!("the page reads {app} kept");
    keeping_of(at, id, app, &what, |k| k["keeper"] == key.as_str()).await
}

/// `at`'s person presses a button on `op["app"]`'s row (the stand-in's
/// where it names none): the act `op`, as the page writes it, taken.
pub(crate) async fn presses(at: &Computer, id: &str, op: Value) {
    let mut op = op;
    if op["app"].is_null() {
        op["app"] = json!(APP);
    }
    let (status, said) = write(at, id, op.clone()).await;
    assert!(
        (200..300).contains(&status),
        "{} writes {op}: {status} {said}",
        at.name
    );
}

/// The act `op` written by `at`'s person, and said refused `code` on their
/// page.
pub(crate) async fn refused(at: &Computer, id: &str, op: Value, code: &str) {
    let before = view(at, id, None).await["refused"]
        .as_array()
        .map_or(0, Vec::len);
    presses(at, id, op.clone()).await;
    let page = view(at, id, None).await;
    let refused = page["refused"].as_array().cloned().unwrap_or_default();
    assert!(
        refused[before..].iter().any(|r| r["refusal"] == code),
        "{}'s {op} is refused {code}: {page}",
        at.name
    );
}

/// What `at`'s page offers to keep the stand-in from now: its newest copy
/// (the fold's `next`), once one is named.
pub(crate) async fn next_copy(at: &Computer, id: &str) -> Value {
    keeping(at, id, &format!("{}'s page names a copy", at.name), |k| {
        !k["next"].is_null()
    })
    .await["next"]
        .clone()
}

/// The stand-in's `starts`, as `reader` opens `keeper`'s lend of it
/// through their own svrngs; none while it does not open.
pub(crate) async fn read_starts(reader: &Computer, id: &str, keeper: &str) -> Option<String> {
    let lends = reader.record(&format!("/v1/lends?namespace={id}")).await;
    let lend =
        (lends["lent"].as_array()?.iter()).find(|l| l["person"] == keeper && l["name"] == APP)?;
    let origin = lend["origin"].as_str()?.to_string();
    let (status, body) = reader.opens(&origin, "/starts").await;
    (status == 200).then_some(body)
}

/// Once `reader` opens the stand-in `keeper` keeps, and `ready` says its
/// `starts` is as awaited: those lines.
pub(crate) async fn opened(
    reader: &Computer,
    id: &str,
    keeper: &str,
    ready: impl Fn(&str) -> bool,
) -> String {
    let what = format!("{} opens the stand-in {keeper} keeps", reader.name);
    until(&what, || async {
        read_starts(reader, id, keeper).await.filter(|s| ready(s))
    })
    .await
}

/// How many lines `starts` holds: one each start.
pub(crate) fn lines(starts: &str) -> usize {
    starts.lines().filter(|l| !l.trim().is_empty()).count()
}

/// The group's acts of `kind` about the app written by the computer `key`,
/// as `at`'s page reads them, in the record's order.
pub(crate) async fn said_by(at: &Computer, id: &str, kind: &str, key: &str) -> Vec<Value> {
    let read = acts(at, id).await;
    let ops = read["ops"].as_array().cloned().unwrap_or_default();
    ops.into_iter()
        .filter(|o| o["payload"]["kind"] == kind && o["payload"]["app"] == APP && o["actor"] == key)
        .collect()
}

/// The copy `copy` names (`from`, in the group's folder) as `at` holds it:
/// each file's name and bytes, none while it holds none.
pub(crate) async fn copy_here(
    at: &Computer,
    id: &str,
    from: &str,
) -> Option<Vec<(String, Vec<u8>)>> {
    let dir = at.folder(id).await.join(from);
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap_or_default(),
            )
        })
        .collect();
    files.sort();
    Some(files).filter(|f| !f.is_empty())
}

/// Once `to` holds the copy at `from` as `from_at` does, byte for byte:
/// the folder carried it whole.
pub(crate) async fn carried(from_at: &Computer, to: &Computer, id: &str, from: &str) {
    let what = format!("{}'s copy {from} reaches {}", from_at.name, to.name);
    until(&what, || async {
        let there = copy_here(from_at, id, from).await?;
        (copy_here(to, id, from).await? == there).then_some(())
    })
    .await
}

/// The stand-in's containers on `at`, running now, as its podman says.
pub(crate) fn runs(at: &Computer, image: &str) -> usize {
    at.running(image).len()
}

/// Its card's folder for `at`, as [`elm_with`] wrote it.
pub(crate) fn card_of(at: &Computer) -> PathBuf {
    at.home.join("cards").join(APP)
}

#[allow(dead_code, reason = "a scenario's reader")]
pub(crate) fn log(at: &Computer) -> PathBuf {
    Path::new(&at.home).join("give.log")
}
