//! What every Give scenario shares (catalog §2.8): group Elm, Cy and Bo on Linux, and the gate's stand-in image as the
//! card (scripts/gate/README.md).

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::computer::{until, until_said, Computer, Give, Release, World};

/// Which Give the scenarios run against: svrngs's own node (svrngs-node custody); a release's computer runs its own
/// until updated (`give_of`).
pub(crate) const GIVE: Give = Give::Node;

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

/// Whether podman can make a pod, as Give does per app; or why not. The pause image needs catatonit, which podman only
/// recommends (g_start_01).
fn pods() -> Result<(), String> {
    let found = ["/usr/libexec/podman/catatonit", "/usr/bin/catatonit"]
        .iter()
        .any(|p| Path::new(p).is_file());
    found.then_some(()).ok_or_else(|| {
        "podman here can make no pod: no catatonit, the pause program podman 4.9 builds a pod's infra image from, which podman only recommends: add catatonit to scripts/gate/Containerfile's podman line".into()
    })
}

/// The stand-in's card as compose.yaml: its own `args` (standin.sh), state in volume `data`, `health` as (interval,
/// retries before unhealthy).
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

/// Elm made by Cy, joined by Bo, Give brought from Cy's with the stand-in's card and turned on where `on` says; none if
/// the scenario said it can't run.
pub(crate) async fn elm_with(world: &World, on: &[&str], text: Option<String>) -> Option<Elm> {
    elm_of(world, on, text, &[], None).await
}

/// [`elm_with`] on `release`'s svrngs and Give where named, each of `held`'s podman faulted before Give is turned on
/// there (computer.rs `give_faults`).
pub(crate) async fn elm_of(
    world: &World,
    on: &[&str],
    text: Option<String>,
    held: &[&str],
    release: Option<&Release>,
) -> Option<Elm> {
    let image = can_give(world)?;
    let (mut cy, mut bo, id) = members_of(world, release).await?;
    let text = text.unwrap_or_else(|| card_text(&image, &[], (1, 10)));
    let card = card_at(&cy, APP, &text);
    card_at(&bo, APP, &text);
    cy.give_brought("elm", &[&card], GIVE).await;
    for who in held {
        let at = if *who == "cy" { &mut cy } else { &mut bo };
        at.give_faults();
    }
    let at = |who: &str| if who == "cy" { &cy } else { &bo };
    for who in on {
        at(who).give_on(&[&card_of(at(who))], GIVE).await;
    }
    Some(Elm { cy, bo, id, image })
}

/// The stand-in of `image` on `at` crashed by SIGUSR1, which it exits 1 on (scripts/gate/standin.sh); returns once
/// podman says it no longer runs.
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
    let ready = image().and_then(|image| {
        pods()?;
        crate::podman::unavailable().map_or(Ok(image), Err)
    });
    match ready {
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

/// Where `at`'s browser opens its own Give in group `id`: a write is signed by the computer the page is open on
/// (svrngs-node carried.rs `acts`).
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

/// What `at`'s Give page says at the page clock `now` (seconds), or none: Give's one fold over what it reads (give_fold
/// `answer`).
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
    starts_or_why(reader, id, keeper).await.ok()
}

/// [`read_starts`], or what stood in its way: no lend listed, or the stand-in's answer.
async fn starts_or_why(reader: &Computer, id: &str, keeper: &str) -> Result<String, String> {
    let lends = reader.record(&format!("/v1/lends?namespace={id}")).await;
    let lend = (lends["lent"].as_array().into_iter().flatten())
        .find(|l| l["person"] == keeper && l["name"] == APP)
        .ok_or_else(|| format!("no lend of {keeper}'s {APP} in /v1/lends: {lends}"))?;
    let origin = lend["origin"]
        .as_str()
        .ok_or_else(|| format!("a lend with no origin: {lend}"))?;
    match reader.opens(origin, "/starts").await {
        (200, body) => Ok(body),
        (status, body) => Err(format!("/starts answered {status}: {body}")),
    }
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
    until_said(&what, || async {
        let starts = starts_or_why(reader, id, keeper).await?;
        if ready(&starts) {
            Ok(starts)
        } else {
            Err(format!("starts was {starts:?}"))
        }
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
