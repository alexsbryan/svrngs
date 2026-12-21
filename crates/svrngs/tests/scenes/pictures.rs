//! The changelog's pictures (RELEASES.md): each story a scene, played only by pictures.sh.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::AsyncBufReadExt;
use tokio::process::Child;

use crate::borrow::exact;
use crate::give::{brings, give_at, standin, steps, unkeeping, APP};
use crate::harness::{relay_url, Engine};
use crate::people::{Browsers, Person, Scene};

const DRIVER: &str = "crates/svrngs/tests/scenes/hold.mjs";
const HOUSE: &str = "House";
const TRIP: &str = "Trip";
const ELM: &str = "Elm";
/// The stand-in's title on Give's shelf in these pictures: a reader sees an app's name, not a test's.
const TITLE: &str = "Start log";

/// A small web program, as a person runs one from a terminal: `node <file> <port> <title> <line>` serves one page.
const PROGRAM: &str = "import { createServer } from 'node:http';
const [port, title, line] = process.argv.slice(2);
createServer((_, answer) => {
  answer.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
  answer.end(`<!doctype html><title>${title}</title><h1>${title}</h1><p>${line}</p>`);
}).listen(Number(port), '127.0.0.1', () => console.log('ready'));
";

/// A port on 127.0.0.1 nothing listens on now.
fn free_port() -> u16 {
    let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    probe.local_addr().unwrap().port()
}

/// Where the programs run: a lend's page names the folder of what answers, and a picture shows no one's home folder.
const PROGRAMS: &str = "/tmp/house";

/// `menu.mjs` and `other.mjs` in [`PROGRAMS`]: the same program in two files, so one is another script on one runtime.
fn programs() -> PathBuf {
    let dir = PathBuf::from(PROGRAMS);
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["menu.mjs", "other.mjs"] {
        std::fs::write(dir.join(file), PROGRAM).unwrap();
    }
    dir
}

/// `node <file> <port> <title> <line>` started in `dir`, once it says it listens.
async fn serve(dir: &Path, file: &str, port: u16, title: &str, line: &str) -> Child {
    let mut node = tokio::process::Command::new("node");
    node.arg(dir.join(file))
        .args([&port.to_string(), title, line])
        .current_dir(dir);
    let (child, ready) = started(node).await;
    assert_eq!(ready, "ready", "node {file} on {port}");
    child
}

/// `run` started, and the first line it prints, read within the hang guard.
async fn started(mut run: tokio::process::Command) -> (Child, String) {
    let run = run.stdout(std::process::Stdio::piped()).kill_on_drop(true);
    let mut child = run.spawn().expect("node runs");
    let mut said = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let first = tokio::time::timeout(crate::timing::HANG_GUARD, said.next_line()).await;
    let first = first.expect("the program listens within the hang guard");
    // The rest drained: Scout logs each save and question, and a closed pipe ended it with EPIPE (pic-scout, 2026-12-09).
    tokio::spawn(async move { while let Ok(Some(_)) = said.next_line().await {} });
    (child, first.unwrap().unwrap_or_default())
}

/// `who` lends the program on `port` as `name` to each of `groups` with `svrngs share`, as from a terminal.
async fn share(scene: &Scene, who: &Person, port: u16, name: &str, groups: &[&str]) {
    let port = port.to_string();
    let mut args = vec!["share", &port, "--kind", name, "--name", name];
    for group in groups {
        args.extend(["--group", group]);
    }
    let shared = scene.command(who, &args, "\n").await;
    assert!(
        shared.contains(&format!("You lend {name}")),
        "{} lends {name}: {shared}",
        who.name
    );
}

/// This computer on `who`'s home page, and the lend `name`'s own page there (grouped.js `address`).
fn computer(who: &Person) -> String {
    format!("{}?view=computer", who.home_page())
}
fn lend_page(who: &Person, name: &str) -> String {
    format!("{}?view=computer&lend={name}", who.home_page())
}

/// `name`'s open line (lent-row.js `line`) as a browser reads it: look.css draws each badge upper case, GROUP.
fn open_line(name: &str, groups: &[&str]) -> String {
    let badges: String = groups
        .iter()
        .map(|g| format!(" · GROUP {}", exact(g)))
        .collect();
    format!("{}{badges} · \\d+ using", exact(name))
}

/// A picture's scene: a module each, so pictures.sh plays one by name; ignored, so the whole check never plays it.
macro_rules! picture {
    ($(#[$doc:meta])* $test:ident) => {
        $(#[$doc])*
        mod $test {
            use $crate::harness::Engine;
            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "run on demand by crates/svrngs/tests/scenes/pictures.sh: a changelog picture, its story played"]
            async fn chromium() {
                super::$test(Engine::Chromium).await
            }
        }
    };
}

picture!(
    /// docs/pictures/home/this-computer.gif: Lin's lends, the rest of This computer, and a lend's own page.
    this_computer
);
async fn this_computer(engine: Engine) {
    let scene = Scene::new("pictures-this-computer", engine).await;
    let people = [("lin", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let relay = relay_url(&scene.relay);
    let lin = scene
        .again(lin, &["new", TRIP, "--as", "Lin", "--relay", &relay])
        .await;
    lin.group_named(TRIP).await;
    let bo = scene.joins("Bo", &lin.invites(&house).await, HOUSE).await;

    // Lin lends the house menu to both groups, and her notes to House; then her notes program stops.
    let dir = programs();
    let port = free_port();
    let _menu = serve(&dir, "menu.mjs", port, "Menu", "Tonight: lentil soup").await;
    share(&scene, &lin, port, "menu", &[HOUSE, TRIP]).await;
    let port = free_port();
    let mut notes = serve(&dir, "menu.mjs", port, "Notes", "Bins go out Tuesday").await;
    share(&scene, &lin, port, "notes", &[HOUSE]).await;
    notes.kill().await.unwrap();

    // Bo opens the menu, so Lin's line counts him.
    let at = bo.lent_by(&house, "Lin", "menu").await;
    steps(
        &mut browsers,
        "bo",
        json!([{ "goto": at }, { "wait": "Tonight: lentil soup", "within": 60_000 }]),
    )
    .await;

    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": computer(&lin) },
            { "wait": open_line("menu", &[HOUSE, TRIP]), "within": 60_000 },
            { "wait": exact("notes · Not running"), "within": 60_000 },
            { "shot": "computer-lends", "say": "Lin’s home page, This computer. What you lend: menu, lent to House and Trip, and notes, whose program isn’t running. She can share another app here.", "at": "#lent" },
            { "goto": lend_page(&lin, "menu") },
            { "wait": "Who can open it", "within": 60_000 },
            { "shot": "computer-lend", "say": "Configure opens menu’s own page: who can open it, lending it by a link, More settings and Stop lending." },
        ]),
    )
    .await;
    eprintln!("this computer: Lin's lends, the rest of the page, and menu's own page shot");
    drop((lin, bo));
}

picture!(
    /// docs/pictures/give/lend-from-here.gif: Cy lends from her computer and starts an app for Elm; Bo opens it.
    lend_from_here
);
async fn lend_from_here(engine: Engine) {
    let mut scene = Scene::new("pictures-lend-from-here", engine).await;
    if let Some(why) = unkeeping(&mut scene) {
        return scene.never_ran(&why);
    }
    let people = [("cy", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (cy, elm) = scene.founds("Cy", ELM).await;
    let bo = scene.joins("Bo", &cy.invites(&elm).await, ELM).await;
    let card = standin(&scene);
    let compose = card.join("compose.yaml");
    let text = std::fs::read_to_string(&compose).unwrap();
    let titled = text.replace("title: Stand-in", &format!("title: {TITLE}"));
    assert_ne!(text, titled, "the stand-in's card names its title");
    std::fs::write(&compose, titled).unwrap();
    // Bo puts the app on Give's shelf, so the new version is Cy's to review: her own change already runs as her.
    brings(&scene, &bo, &elm, ELM, &card).await;

    steps(
        &mut browsers,
        "cy",
        json!([
            { "goto": format!("{}?view=settings", cy.home_page()) },
            { "see": "#lending input[type=checkbox]" },
            { "check": "#lending input[type=checkbox]" },
            { "shot": "give-lending", "say": "Cy ticks “Allow your groups to run apps on this computer”. Each app asks her before it starts.", "at": "#lending" },
        ]),
    )
    .await;
    gives(&cy, &elm).await;
    steps(
        &mut browsers,
        "cy",
        json!([
            { "goto": format!("{}?view=settings&review={elm}", cy.home_page()) },
            { "wait": "Open the new version", "within": 60_000 },
            { "shot": "give-review", "say": "Bo put an app on Give’s shelf in Elm. Under Security, New versions to review lists Give, and Cy presses Open the new version to say yes to it.", "at": "#acts" },
            { "click": "Open the new version", "until": "opens at its new version for you now" },
        ]),
    )
    .await;

    let at = give_at(&cy, &elm).await;
    let row = format!("{TITLE} · kept by");
    // The app's row on Give's page (apps/give/page/index.js `row`), scrolled to for its shot.
    let shelf_row = format!("li:has(> h2:text-is(\"{TITLE}\"))");
    steps(
        &mut browsers,
        "cy",
        json!([
            { "poll": at, "re": "Start it for the group", "within": 60_000, "every": 2_000 },
            { "click": "Start it for the group", "in": TITLE, "until": exact(&row), "within": 120_000 },
            { "wait": exact(&format!("{TITLE} · kept by your computer")), "within": 120_000 },
            { "shot": "give-started", "say": format!("On Give’s page in Elm, Cy presses Start it for the group on {TITLE}’s row. The row now says kept by your computer."), "at": shelf_row },
        ]),
    )
    .await;
    let bos = give_at(&bo, &elm).await;
    let lent = bo.lent_by(&elm, "Cy", APP).await;
    let starts = format!("{}/starts", lent.trim_end_matches('/'));
    steps(
        &mut browsers,
        "bo",
        json!([
            { "poll": bos, "re": exact(&format!("{TITLE} · kept by Cy’s computer")), "within": 60_000, "every": 2_000 },
            { "shot": "give-bo", "say": format!("On Bo’s computer, the same row says {TITLE} · kept by Cy’s computer."), "at": shelf_row },
            { "poll": starts, "re": r"\d{2}:\d{2}:\d{2}", "within": 180_000, "every": 2_000 },
            { "shot": "give-opens", "say": "Bo opens it through his own svrngs: the page Cy’s computer keeps, a line for each time it started." },
        ]),
    )
    .await;
    eprintln!("lend from here: Cy keeps {TITLE} for Elm; Bo opens it");
    drop((cy, bo));
}

/// Until `who`'s computer lists its own Give in `group`, as give.rs `keeps` waits before its yes.
async fn gives(who: &Person, group: &str) {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
        let lent = lends["lent"].as_array().cloned().unwrap_or_default();
        if lent.iter().any(|l| l["kind"] == "give") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{} lists no Give within the hang guard; its log is {}",
        who.name,
        who.log().display()
    )
}

picture!(
    /// docs/pictures/lend/follows.gif: a lend kept open across its program's restart, closed for another script.
    follows
);
async fn follows(engine: Engine) {
    let scene = Scene::new("pictures-follows", engine).await;
    let people = [("lin", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let bo = scene.joins("Bo", &lin.invites(&house).await, HOUSE).await;
    let dir = programs();
    let port = free_port();
    let mut menu = serve(&dir, "menu.mjs", port, "Menu", "Tonight: lentil soup").await;
    share(&scene, &lin, port, "menu", &[HOUSE]).await;
    let at = bo.lent_by(&house, "Lin", "menu").await;
    let opens = |line: &str| json!([{ "goto": at }, { "wait": exact(line), "within": 60_000 }]);
    let line = open_line("menu", &[HOUSE]);
    let row = "#lent li:has(> a[href$=\"lend=menu\"])";

    steps(&mut browsers, "bo", opens("Tonight: lentil soup")).await;
    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": computer(&lin) },
            { "wait": line, "within": 60_000 },
            { "shot": "follows-open", "say": "Lin lends the house menu, a small program she runs from a terminal. Bo has opened it.", "at": row },
        ]),
    )
    .await;

    // The same file, account and command line again; each killed and waited for, so the port is free for the next.
    menu.kill().await.unwrap();
    let mut menu = serve(&dir, "menu.mjs", port, "Menu", "Tonight: lentil soup").await;
    steps(&mut browsers, "bo", opens("Tonight: lentil soup")).await;
    steps(
        &mut browsers,
        "lin",
        json!([
            { "again": true },
            { "wait": line, "within": 60_000 },
            { "shot": "follows-again", "say": "She starts the menu again, as an update would. svrngs sees the same program, so the lend stays open with nothing to press.", "at": row },
        ]),
    )
    .await;
    eprintln!("follows: menu started again, carried");

    // Another script on the same runtime takes the port.
    menu.kill().await.unwrap();
    let _other = serve(&dir, "other.mjs", port, "Board", "Game night at 8").await;
    let closed = "Lin’s menu is closed for now: a program Lin didn’t choose was on its port on Lin’s computer.";
    steps(&mut browsers, "bo", opens(closed)).await;
    let held = "A program you haven’t chosen took its port, so svrngs closed it.";
    steps(
        &mut browsers,
        "lin",
        json!([
            { "again": true },
            { "wait": exact("menu · Closed"), "within": 60_000 },
            { "shot": "follows-closed", "say": "Then another script takes the menu’s port. svrngs closes the lend, and its line says Closed and Needs you.", "at": row },
            { "goto": lend_page(&lin, "menu") },
            { "wait": exact(held), "within": 60_000 },
            { "shot": "follows-page", "say": "The menu’s page says why, what answers now, and offers one button: Share this program instead." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "bo",
        json!([
            { "again": true },
            { "wait": exact(closed), "within": 60_000 },
            { "shot": "follows-bo", "say": "Bo, opening it meanwhile, reads that it’s closed for now, and why." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "lin",
        json!([{ "click": "Share this program instead" }, { "gone": exact(held), "within": 60_000 }]),
    )
    .await;
    steps(&mut browsers, "bo", opens("Game night at 8")).await;
    steps(
        &mut browsers,
        "bo",
        json!([{ "shot": "follows-shared", "say": "Lin presses Share this program instead, and Bo’s same link opens what she shares now." }]),
    )
    .await;
    eprintln!("follows: another script held, then shared");
    drop((lin, bo));
}

picture!(
    /// docs/pictures/join/ask-to-join.gif: Sam opens Lin's ended invitation and asks; Lin matches the code and lets Sam in.
    ask_to_join
);
async fn ask_to_join(engine: Engine) {
    let scene = Scene::new("pictures-ask-to-join", engine).await;
    let people = [("lin", Engine::Chromium), ("sam", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let sam = scene.start("Sam", &[]).await;

    // Lin's invitation, then her next one, which ends it: Sam opens the first late.
    let link = lin.invites(&house).await;
    lin.invites(&house).await;
    let joined = format!("You’re in {HOUSE}, as Sam.");
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": format!("{}?view=join", sam.home_page()) },
            { "see": "input[name=link]" },
            { "fill": "input[name=link]", "value": link },
            { "wait": exact(&format!("Join {HOUSE}")), "within": 60_000 },
            { "fill": "input[name=person]", "value": "Sam" },
            { "click": format!("Join {HOUSE} as Sam"), "until": "Send them this code" },
            { "shot": "ask-code", "say": "Sam opens Lin’s invitation a few days late. It ended, so Sam’s page shows a code to send Lin, and waits.", "at": "#join" },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": lin.group_page(&house) },
            { "wait": "“Sam” asks to join", "within": 60_000 },
            { "shot": "ask-asks", "say": "On Lin’s home page, House says “Sam” asks to join, with the same code. The codes match.", "at": ".asks" },
            { "click": "Let Sam in", "until": "Sam is in." },
            { "shot": "ask-let-in", "say": "Lin presses Let Sam in." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "sam",
        json!([
            { "wait": joined, "within": 60_000 },
            { "shot": "ask-joined", "say": "Sam’s page joins by itself: Sam is in House, with nothing more to do." },
        ]),
    )
    .await;
    sam.group_named(HOUSE).await;
    eprintln!(
        "ask to join: Sam asked by Lin's ended invitation, Lin let Sam in, and Sam is in House"
    );
    drop((lin, sam));
}

/// `who`'s listing of `person`'s lend `name` in `group`, once `holds` is true of it, within the hang guard.
async fn listed(
    who: &Person,
    group: &str,
    (person, name): (&str, &str),
    holds: impl Fn(&Value) -> bool,
) -> Value {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let lends = who.get(&format!("/v1/lends?namespace={group}")).await;
        let listed = lends["lent"].as_array().cloned().unwrap_or_default();
        let it = listed
            .into_iter()
            .find(|l| l["person"] == person && l["name"] == name);
        if let Some(it) = it.filter(&holds) {
            return it;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{} lists no {person}'s {name} as the story needs within the hang guard; its log is {}",
        who.name,
        who.log().display()
    )
}

/// A stand-in for Scout's search and model at once, as apps/scout/server.test.mjs stands them in: no key or model here.
const SEARCH: &str = r#"import { createServer } from 'node:http';
const [port] = process.argv.slice(2);
const PLAN = { searches: [{ q: 'feeding a sourdough starter', topic: 'general' }], widget: null };
const CHOICE = {
  answer: 'Most bakers feed a starter equal weights of starter, flour and water [1], once or twice a day at room temperature [2]. A 1:5:5 feed slows it when you bake less often [4].',
  picks: [{ n: 1, why: 'the ratios, by weight' }, { n: 2, why: 'how often, by temperature' }, { n: 4, why: 'bakers comparing 1:1:1 and 1:5:5' }],
  more: [],
};
const FOUND = [
  ['Feeding a sourdough starter: ratios explained', 'ratios', 'Equal weights of starter, flour and water, 1:1:1, is where most start.'],
  ['How often to feed your starter', 'how-often', 'At room temperature, once or twice a day; in the fridge, once a week.'],
  ['Sourdough starter troubleshooting', 'trouble', 'Hooch, a sour smell, no rise: what each means.'],
  ['1:1:1 or 1:5:5? Bakers compare', 'compare', 'A stiffer 1:5:5 feed peaks later, for a baker who bakes less often.'],
].map(([title, path, content]) => ({ title, url: `https://bread.example.org/${path}`, content }));
createServer(async (asked, answer) => {
  let body = '';
  for await (const c of asked) body += c;
  const json = (said) => {
    answer.writeHead(200, { 'content-type': 'application/json' });
    answer.end(JSON.stringify(said));
  };
  if (asked.url === '/v1/models') return json({ data: [{ id: 'stand-in' }] });
  if (asked.url === '/search') return json({ results: FOUND });
  const planning = JSON.parse(body).messages[0].content.startsWith('You plan');
  json({ choices: [{ message: { content: JSON.stringify(planning ? PLAN : CHOICE) } }] });
}).listen(Number(port), '127.0.0.1', () => console.log('ready'));
"#;

/// Scout as its README starts it, on `port`, settings kept in `settings`, searching the stand-in at `search`.
async fn scout(port: u16, settings: &Path, search: &str) -> Child {
    let mut node = tokio::process::Command::new("node");
    let port = port.to_string();
    node.arg(crate::harness::repo().join("apps/scout/server.mjs"))
        .args(["--port", &port, "--search", search, "--settings"])
        .arg(settings)
        // The story's keys are the ones Lin types; none from the shell this runs in.
        .env_remove("TAVILY_API_KEY")
        .env_remove("SCOUT_MODEL_KEY");
    let (child, said) = started(node).await;
    assert!(said.starts_with("scout: at"), "Scout on {port}: {said}");
    child
}

picture!(
    /// docs/pictures/scout/search.gif: Lin sets up Scout and lends it; Bo asks and keeps a result; a Scout with no key.
    scout_search
);
async fn scout_search(engine: Engine) {
    let scene = Scene::new("pictures-scout", engine).await;
    let people = [("lin", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let bo = scene.joins("Bo", &lin.invites(&house).await, HOUSE).await;
    let dir = scene.scratch("search");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("search.mjs"), SEARCH).unwrap();
    let at = free_port();
    let _search = serve(&dir, "search.mjs", at, "", "").await;
    let search = format!("http://127.0.0.1:{at}");

    // Lin sets it up at its own address, where Settings shows, then lends it.
    let port = free_port();
    let _scout = scout(port, &dir.join("lin.json"), &search).await;
    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": format!("http://localhost:{port}/") },
            { "wait": "Set it up below", "within": 60_000 },
            { "fill": "input[name=searchKey]", "value": "tvly-lins-own-key" },
            { "fill": "input[name=model]", "value": format!("{search}/v1") },
            { "shot": "scout-settings", "say": "Lin starts Scout on her computer. At its own address, Settings: her search key, her model’s address, and how many searches a question, a person and everyone may spend.", "at": "#settings" },
            { "click": "Save", "until": "read what you search", "within": 60_000 },
        ]),
    )
    .await;
    share(&scene, &lin, port, "scout", &[HOUSE]).await;

    let at = bo.lent_by(&house, "Lin", "scout").await;
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": at },
            { "wait": "read what you search", "within": 60_000 },
            { "fill": "#q", "value": "How should I feed a sourdough starter?" },
            { "click": "Search", "until": "From the results below", "within": 60_000 },
            { "shot": "scout-results", "say": "She lends it to House. Bo opens Lin’s scout and asks a question: the results worth opening, and a short answer that cites them." },
            { "click": "Keep for the group", "until": "Kept: your group sees it below" },
            { "shot": "scout-kept", "say": "Bo presses Keep for the group. The next person who asks the same question sees it, with nothing spent.", "at": "#kept" },
        ]),
    )
    .await;

    // A second Scout with no key: Bo opens it once, and is answered 503.
    let port = free_port();
    let _bare = scout(port, &dir.join("bare.json"), &search).await;
    share(&scene, &lin, port, "scout-2", &[HOUSE]).await;
    let bare = bo.lent_by(&house, "Lin", "scout-2").await;
    let unready = "Wasn’t ready when opened at";
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bare },
            { "wait": "no search key yet", "within": 60_000 },
            { "poll": bo.group_page(&house), "re": unready, "within": 60_000, "every": 2_000 },
            { "shot": "scout-unready", "say": "A Scout with no key yet: on Bo’s House page, its line says when it wasn’t ready, and to open it to see why.", "at": format!("text={unready}") },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": computer(&lin) },
            { "wait": exact("scout-2 · Not ready"), "within": 60_000 },
            { "shot": "scout-not-ready", "say": "On Lin’s home page, its line says Not ready.", "at": "#lent" },
        ]),
    )
    .await;
    eprintln!(
        "scout: Lin set it up and lent it, Bo asked and kept a result, a bare Scout said not ready"
    );
    drop((lin, bo));
}

/// menu's folder for its code: what it runs, a README, and what a borrower never reads, a secret and its data.
fn menu_folder() -> PathBuf {
    let dir = PathBuf::from("/tmp/menu");
    std::fs::create_dir_all(&dir).unwrap();
    let readme = "# menu\n\nTonight's menu for the house, one page.\n\n    node menu.mjs <port> <title> <line>\n\nGET / answers the page; nothing else is served.\n";
    for (file, words) in [
        ("menu.mjs", PROGRAM),
        ("README.md", readme),
        (".env", "MENU_ADMIN_PASSWORD=lentils\n"),
        ("menu.db", "SQLite format 3\0"),
    ] {
        std::fs::write(dir.join(file), words).unwrap();
    }
    dir
}

picture!(
    /// docs/pictures/code/its-code.gif: Lin shows menu's code to House from its page; Bo reads it under Code.
    its_code
);
async fn its_code(engine: Engine) {
    let scene = Scene::new("pictures-its-code", engine).await;
    let people = [("lin", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let bo = scene.joins("Bo", &lin.invites(&house).await, HOUSE).await;
    let dir = menu_folder();
    let port = free_port();
    let _menu = serve(&dir, "menu.mjs", port, "Menu", "Tonight: lentil soup").await;
    share(&scene, &lin, port, "menu", &[HOUSE]).await;

    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": lend_page(&lin, "menu") },
            { "wait": "Its code", "within": 60_000 },
            { "fill": "#code-folder", "value": dir.display().to_string() },
            { "click": "See what would be shown", "until": "What they can read", "within": 60_000 },
            { "shot": "code-list", "say": "On menu’s page, Its code: the folder menu runs from. See what would be shown lists what House could read, and what’s held back: .env and menu.db.", "at": "text=What’s held back" },
            { "click": format!("Show this code to {HOUSE}"), "until": "can read menu’s code", "within": 60_000 },
            { "shot": "code-shown", "say": "Lin presses Show this code to House. House reads it from her computer while it’s on; nothing is copied.", "at": "text=can read menu’s code" },
        ]),
    )
    .await;

    let menu = listed(&bo, &house, ("Lin", "menu"), |l| !l["source"].is_null()).await;
    let key = menu["key"].as_str().expect("a lend's key");
    let code = format!(
        "{}?view=code&namespace={house}&key={key}&name=menu",
        bo.home_page()
    );
    let link = "a[aria-label=\"Code of Lin’s menu\"]";
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bo.group_page(&house) },
            { "see": link, "within": 60_000 },
            { "shot": "code-link", "say": "On Bo’s home page, Code beside Lin’s menu.", "at": link },
            { "goto": code },
            { "wait": "Tonight's menu for the house", "within": 60_000 },
            { "shot": "code-view", "say": "Code of Lin’s menu: its files in a table, the README first, each file as text, for Bo and his programs and agents." },
        ]),
    )
    .await;
    eprintln!("its code: Lin showed menu's code to House; Bo read its README");
    drop((lin, bo));
}

/// An OpenAI-style stand-in: `node model.mjs <port> <title> <answer>` answers every chat with `answer`.
const MODEL: &str = r#"import { createServer } from 'node:http';
const [port, title, line] = process.argv.slice(2);
createServer((asked, answer) => {
  if (asked.method === 'POST' && asked.url.endsWith('/chat/completions')) {
    answer.writeHead(200, { 'content-type': 'application/json' });
    return answer.end(JSON.stringify({ choices: [{ message: { role: 'assistant', content: line } }] }));
  }
  answer.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
  answer.end(`<!doctype html><title>${title}</title><h1>${title}</h1><p>OpenAI’s API, at /v1.</p>`);
}).listen(Number(port), '127.0.0.1', () => console.log('ready'));
"#;

/// Bo's script: OpenAI's chat API asked at the base URL it is given, no proxy between.
const ASK: &str = r#"import json, sys, urllib.request

ask = {"model": "model", "messages": [{"role": "user", "content": "What should we cook tonight?"}]}
sent = urllib.request.Request(sys.argv[1] + "chat/completions", json.dumps(ask).encode(), {"content-type": "application/json"})
answer = urllib.request.build_opener(urllib.request.ProxyHandler({})).open(sent)
print(json.load(answer)["choices"][0]["message"]["content"])
"#;

/// `said` drawn as a terminal draws it, light on dark (as crates/svrngs/tests/terminal.mjs does), as a page to open.
fn terminal(said: &str) -> String {
    use base64::Engine as _;
    let said = said
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let page = format!("<!doctype html><meta charset=utf-8><body style=\"margin:0;background:#1e1e1e;min-height:100vh\"><pre style=\"margin:0;padding:20px 24px;color:#e8e8e8;font:17px/1.45 ui-monospace,Menlo,monospace;white-space:pre-wrap\">{said}</pre>");
    let page = base64::engine::general_purpose::STANDARD.encode(page);
    format!("data:text/html;base64,{page}")
}

picture!(
    /// docs/pictures/connect/connect.gif: Bo presses Connect beside Sam's model, and a Python script asks it there.
    connect
);
async fn connect(engine: Engine) {
    let scene = Scene::new("pictures-connect", engine).await;
    let mut browsers = Browsers::driven(DRIVER, engine, &[("bo", Engine::Chromium)]).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let bo = scene.joins("Bo", &sam.invites(&house).await, HOUSE).await;
    let dir = scene.scratch("programs");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.mjs"), MODEL).unwrap();
    std::fs::write(dir.join("ask.py"), ASK).unwrap();
    let port = free_port();
    let cook = "Lentil soup: it’s cold out, and there are lentils in the cupboard.";
    let _model = serve(&dir, "model.mjs", port, "model", cook).await;
    share(&scene, &sam, port, "model", &[HOUSE]).await;
    let programs = json!({ "lend": "model", "to": { "for-programs": true } });
    sam.on_home_page("/lent", &programs).await;
    listed(&bo, &house, ("Sam", "model"), |l| l["for_programs"] == true).await;

    let button = "button[aria-label=\"Connect Sam’s model\"]";
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bo.group_page(&house) },
            { "see": button, "within": 60_000 },
            { "click": "Connect Sam’s model", "until": r"Connect to http://127\.0\.0\.1:\d+/\.", "within": 60_000 },
            { "shot": "connect-on", "say": "Sam lends a model to House. On Bo’s home page he presses Connect beside it: the line says where, on his own computer, and copies it.", "at": "button[aria-label=\"Stop Sam’s model\"]" },
        ]),
    )
    .await;

    let plays = bo.get("/v1/play").await;
    let rows = plays.as_array().cloned().unwrap_or_default();
    let row = (rows.iter()).find(|r| r["name"] == "model" && r["open"]["is"] == "at");
    let at = row.and_then(|r| r["at"].as_str());
    let at = at.expect("Connect is on for Sam's model");
    let base = format!("{}/v1/", at.trim_end_matches('/'));
    let ran = tokio::process::Command::new("python3")
        .arg(dir.join("ask.py"))
        .arg(&base)
        .output();
    let ran = tokio::time::timeout(crate::timing::HANG_GUARD, ran).await;
    let ran = ran.expect("the script ends within the hang guard");
    let ran = ran.expect("python3 runs");
    let printed = String::from_utf8_lossy(&ran.stdout);
    assert!(
        ran.status.success() && printed.contains("Lentil soup"),
        "Bo's script asks Sam's model at {base}: {printed}{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let said = format!("$ cat ask.py\n{ASK}$ python3 ask.py {base}\n{printed}");
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": terminal(&said) },
            { "shot": "connect-script", "say": "A short Python script on Bo’s computer, given that address with v1 on the end, asks Sam’s model a question, and prints its answer." },
        ]),
    )
    .await;
    eprintln!("connect: Bo connected to Sam's model at {at}; his script printed {printed:?}");
    drop((sam, bo));
}

const FILM: &str = "Film Club";
const LIBRARY: &str = "Elm Street Library";

picture!(
    /// docs/pictures/borrow/phone.gif: Mei's phone adds Elm Street Library's link on Film Club's page and opens its model.
    phone_library
);
async fn phone_library(engine: Engine) {
    let scene = Scene::new("pictures-phone-library", engine).await;
    let (page, _served) = scene.page().await;
    let mut browsers = Browsers::driven(DRIVER, engine, &[("mei", Engine::Webkit)]).await;
    let relay = relay_url(&scene.relay);
    let new = [
        "new", FILM, "--as", "Sam", "--origin", &page, "--relay", &relay,
    ];
    let sam = scene.start("Sam", &new).await;
    let film = sam.group_named(FILM).await;
    let device = json!({ "group": film, "device": false });
    let joins = sam.on_home_page("/link", &device).await;
    let joins = joins["https"].as_str().expect("a link a phone opens");

    // The library, in no group of Film Club's, lends its model and makes Film Club a link.
    let (library, _) = scene.founds("Ada", "Staff").await;
    let dir = programs();
    let port = free_port();
    let line = "Ask it about tonight’s film.";
    let _model = serve(&dir, "menu.mjs", port, "Elm Street Library’s model", line).await;
    share(&scene, &library, port, "model", &["Staff"]).await;
    let trust = ["trust", "model", "--name", FILM, "--from", LIBRARY];
    let said = scene.command(&library, &trust, "").await;
    let link = (said.lines()).find(|l| l.starts_with(svrngs_node::borrow::PREFIX));
    let link = link.unwrap_or_else(|| panic!("the library's link for {FILM}: {said}"));

    let row = exact(&format!("model, lent to “{FILM}” by “{LIBRARY}”."));
    steps(
        &mut browsers,
        "mei",
        json!([
            { "goto": joins },
            { "fill": "#name", "value": "Mei" },
            { "click": "Join", "at": "#join", "until": exact(&format!("Bring more to {FILM}")) },
            { "unfold": "#shelf details" },
            { "fill": "#borrowing", "value": link },
            { "shot": "phone-paste", "say": "Mei has only her phone. On Film Club’s page she opens Bring more to Film Club and pastes the link Elm Street Library sent.", "at": "#borrowing-form" },
            { "click": "Add", "at": "#borrowing-form", "until": row, "within": 60_000 },
            { "shot": "phone-added", "say": "She presses Add. Under Lent to your group: model, lent to Film Club by Elm Street Library.", "at": "#borrow" },
            { "click": "Open model", "at": "#borrow", "until": exact(line), "within": 90_000 },
            { "shot": "phone-open", "say": "Open model opens what the library lends, on her phone." },
        ]),
    )
    .await;
    eprintln!("phone library: Mei's phone added {LIBRARY}'s link in {FILM} and opened its model");
    drop((sam, library));
}

picture!(
    /// docs/pictures/apps/not-answering.gif: House rules and Money open while Ana's svrngs stops, then back by themselves.
    not_answering
);
async fn not_answering(engine: Engine) {
    let scene = Scene::new("pictures-not-answering", engine).await;
    // Ana's two tabs, a browser each: House rules, and Money.
    let tabs = [("rules", Engine::Chromium), ("money", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &tabs).await;
    let (mut ana, house) = scene.founds("Ana", HOUSE).await;
    let tick = |app: &str| format!("#home label:has-text('{app}') input");
    steps(
        &mut browsers,
        "rules",
        json!([
            { "goto": ana.group_page(&house) },
            { "unfold": "details:has(> summary:text-is(\"Add an app\"))" },
            { "check": tick("House rules") },
            { "check": tick("Money") },
            { "click": format!("Bring the ticked ones to {HOUSE}"), "until": "You brought" },
        ]),
    )
    .await;
    let rules = ana.opens(&house, "House-rules").await;
    let money = ana.opens(&house, "Money").await;
    let drawn = r"How does your house decide its rules\?";
    steps(
        &mut browsers,
        "rules",
        json!([
            { "goto": rules },
            { "wait": drawn, "within": 60_000 },
            { "shot": "apps-rules", "say": "Ana has House rules open in a tab." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "money",
        json!([
            { "goto": money },
            { "see": "#what", "within": 60_000 },
            { "fill": "#what", "value": "the groceries" },
            { "fill": "#amount", "value": "30" },
        ]),
    )
    .await;

    ana.cut_power().await;
    let down = "Your house’s rules can’t be read just now: svrngs on this computer isn’t answering. This page will try again by itself.";
    steps(
        &mut browsers,
        "rules",
        json!([
            { "wait": exact(down), "within": 30_000 },
            { "shot": "apps-down", "say": "svrngs stops on her computer. House rules shows nothing from before as current: it says it can’t be read just now, and will try again by itself." },
        ]),
    )
    .await;
    let paid = "Add it, paid by you";
    steps(
        &mut browsers,
        "money",
        json!([
            { "click": paid, "until": "That isn’t saved" },
            { "shot": "apps-unsaved", "say": "In Money she presses Add it, paid by you. The line says nothing reached her group, to press again in a moment; what she typed stays.", "at": "#said" },
        ]),
    )
    .await;

    ana.boots().await;
    steps(
        &mut browsers,
        "rules",
        json!([
            { "wait": drawn, "within": 60_000 },
            { "shot": "apps-back", "say": "svrngs starts again, and House rules comes back by itself." },
        ]),
    )
    .await;
    steps(
        &mut browsers,
        "money",
        json!([
            { "click": paid, "until": exact("Saved."), "within": 60_000 },
            { "shot": "apps-saved", "say": "Her second press in Money says Saved.", "at": "#said" },
        ]),
    )
    .await;
    eprintln!("not answering: House rules and Money said svrngs wasn't answering, then came back");
    drop(ana);
}

/// A game's server as a person runs one: `node server.mjs <port>...` answers each datagram on each port with
/// `<port>:<what came>`.
const GAME: &str = "import { createSocket } from 'node:dgram';
const ports = process.argv.slice(2).map(Number);
let up = 0;
for (const port of ports) {
  const socket = createSocket('udp4');
  socket.on('message', (said, from) => socket.send(`${port}:${said}`, from.port, from.address));
  socket.bind(port, '127.0.0.1', () => (up += 1) === ports.length && console.log('ready'));
}
";

/// Two UDP ports one apart on 127.0.0.1 nothing holds now: the first.
fn udp_pair() -> u16 {
    loop {
        let one = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = one.local_addr().unwrap().port();
        if port < u16::MAX && std::net::UdpSocket::bind(("127.0.0.1", port + 1)).is_ok() {
            return port;
        }
    }
}

/// The game's server on `port` and the one after, started the same way each time, in its own folder.
async fn valheim(port: u16) -> Child {
    let dir = PathBuf::from(PROGRAMS).join("valheim");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("server.mjs"), GAME).unwrap();
    let mut node = tokio::process::Command::new("node");
    node.arg(dir.join("server.mjs"))
        .args([port.to_string(), (port + 1).to_string()])
        .current_dir(&dir);
    let (child, ready) = started(node).await;
    assert_eq!(ready, "ready", "the game on {port} and {}", port + 1);
    child
}

/// Until a game on this computer sending to `play` hears back from the lender's port `port`, within the hang guard.
async fn heard(play: &str, port: u16) {
    let to: std::net::SocketAddr = play.parse().expect("Play's address");
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0; 512];
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        socket.send_to(b"hello", to).await.unwrap();
        let back = tokio::time::timeout(Duration::from_millis(500), socket.recv_from(&mut buf));
        if let Ok(Ok((n, _))) = back.await {
            if buf[..n].starts_with(format!("{port}:").as_bytes()) {
                return;
            }
        }
    }
    panic!("nothing from the game's {port} reached {play} within the hang guard")
}

/// Where `who`'s Play opened `name`, as their home page reads it, once it has.
async fn played_at(who: &Person, name: &str) -> String {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let plays = who.get("/v1/play").await;
        let rows = plays.as_array().cloned().unwrap_or_default();
        let row = rows
            .iter()
            .find(|r| r["name"] == name && r["open"]["is"] == "at");
        if let Some(at) = row.and_then(|r| r["at"].as_str()) {
            return at.to_string();
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{}'s Play never opened {name}; its log is {}",
        who.name,
        who.log().display()
    )
}

picture!(
    /// docs/pictures/lend/game-ports.gif and comes-back.gif: a game's two ports lent as one, through a reboot.
    game
);
async fn game(engine: Engine) {
    let scene = Scene::new("pictures-game", engine).await;
    let people = [("sam", Engine::Chromium), ("ana", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (mut sam, house) = scene.founds("Sam", HOUSE).await;
    let ana = scene.joins("Ana", &sam.invites(&house).await, HOUSE).await;
    let port = udp_pair();
    let (first, then) = (port.to_string(), (port + 1).to_string());
    let mut running = valheim(port).await;

    // The two lines the notes give, at this game's ports.
    let main = [
        "share",
        &first,
        "--udp",
        "--program",
        "valheim",
        "--name",
        "valheim",
        "--group",
        HOUSE,
    ];
    let with = ["share", &then, "--udp", "--with", "valheim"];
    let mut said = String::new();
    for args in [&main[..], &with[..]] {
        let printed = scene.command(&sam, args, "\n").await;
        said += &format!("$ svrngs {}\n{printed}", args.join(" "));
    }
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": terminal(&said) },
            { "shot": "ports-share", "say": format!("Sam’s game server takes two UDP ports, {first} and {then}. He lends the first, then the second with it.") },
        ]),
    )
    .await;

    let second = format!("valheim-{then}");
    listed(&ana, &house, ("Sam", "valheim"), |_| true).await;
    listed(&ana, &house, ("Sam", &second), |_| true).await;
    let connect = "button[aria-label=\"Connect Sam’s valheim\"]";
    let stop = "button[aria-label=\"Stop Sam’s valheim\"]";
    steps(
        &mut browsers,
        "ana",
        json!([
            { "goto": ana.group_page(&house) },
            { "see": connect, "within": 60_000 },
            { "shot": "ports-row", "say": "On Ana’s home page that’s one row, Sam’s valheim, with one Connect.", "at": connect },
            { "click": "Connect Sam’s valheim", "until": r"Connect to 127\.0\.0\.1:\d+\.", "within": 60_000 },
            { "wait": r"Also open: \d+ \(UDP\)\.", "within": 60_000 },
            { "shot": "ports-connect", "say": "She presses Connect: both ports open on her computer, one apart as on Sam’s, so her game finds the second where it looks.", "at": stop },
        ]),
    )
    .await;
    let (at, also) = (
        played_at(&ana, "valheim").await,
        played_at(&ana, &second).await,
    );
    heard(&at, port).await;
    heard(&also, port + 1).await;
    eprintln!(
        "game: Ana's game reaches {port} at {at} and {} at {also}",
        port + 1
    );

    // Back: Sam's computer restarts, svrngs before the game; the same game started again carries the lend.
    let line = open_line("valheim", &[HOUSE]);
    let row = "#lent li:has(> a[href$=\"lend=valheim\"])";
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": computer(&sam) },
            { "wait": line, "within": 60_000 },
            { "shot": "back-open", "say": "Sam lends Valheim to House, its two ports as one, and Ana is playing.", "at": row },
        ]),
    )
    .await;
    running.kill().await.unwrap();
    sam.cut_power().await;
    sam.boots().await;
    // Ana's game keeps sending while Sam's is down; the page shows no Not running for a UDP lend (door.rs `answering`).
    let to: std::net::SocketAddr = at.parse().expect("Play's address");
    let sending = tokio::spawn(async move {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        loop {
            let _ = socket.send_to(b"anyone there?", to).await;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
    let away = "valheim cannot be reached here: nothing answers on its port";
    steps(
        &mut browsers,
        "ana",
        json!([
            { "poll": ana.group_page(&house), "re": exact(away), "within": 60_000, "every": 2_000 },
            { "shot": "back-away", "say": "Overnight Sam’s computer restarts for an update, and svrngs starts before Valheim does. Ana’s row says what Sam’s computer told her game: nothing answers on its port.", "at": stop },
        ]),
    )
    .await;
    sending.abort();
    let _running = valheim(port).await;
    heard(&at, port).await;
    heard(&also, port + 1).await;
    steps(
        &mut browsers,
        "sam",
        json!([
            { "poll": computer(&sam), "re": line, "within": 60_000, "every": 2_000 },
            { "shot": "back-again", "say": "In the morning Valheim starts. It’s the same program, so the lend carries Ana’s next game to both ports, with nothing for Sam to approve.", "at": row },
        ]),
    )
    .await;
    eprintln!("game: after Sam's reboot, Ana's game reaches both ports again");
    steps(
        &mut browsers,
        "ana",
        json!([
            { "click": "Stop Sam’s valheim", "until": r"^(?![\s\S]*Also open:)", "within": 60_000 },
            { "see": connect, "within": 60_000 },
            { "shot": "ports-stop", "say": "One Stop closes both ports.", "at": connect },
        ]),
    )
    .await;
    drop((sam, ana));
}

/// What Sam keeps back of Ollama: deleting, downloading and making models.
const KEPT: &str = "/api/delete /api/pull /api/create";

/// `who`'s Find apps here at the program on `port`, named ollama, their group ticked, until it asks what to keep back; and its row.
fn lends_ollama(who: &Person, port: u16) -> (Value, String) {
    let row = format!("#running li:has-text('localhost:{port}')");
    let steps = json!([
        { "goto": format!("{}?view=share", who.home_page()) },
        { "click": "Find apps here", "until": "Running here", "within": 60_000 },
        { "fill": "#share-source", "value": format!(":{port}") },
        { "unfold": format!("{row} details") },
        { "fill": format!("{row} input[name=name]"), "value": "ollama" },
        { "fill": format!("{row} input[name=kind]"), "value": "ollama" },
        { "check": format!("{row} input[type=checkbox]") },
        { "pick": "^Review", "at": row, "until": "Keep any paths back\\?", "within": 60_000 },
    ]);
    (steps, row)
}

picture!(
    /// docs/pictures/keep/keep-back.gif: Sam keeps three of Ollama's paths back and saves them as House's terms; Bo's
    /// lend of it starts from them.
    keep_back
);
async fn keep_back(engine: Engine) {
    let scene = Scene::new("pictures-keep-back", engine).await;
    let people = [("sam", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let bo = scene.joins("Bo", &sam.invites(&house).await, HOUSE).await;
    let dir = programs();
    let port = crate::people::offered_port();
    let _ollama = serve(&dir, "menu.mjs", port, "Ollama", "Ollama is running").await;

    let (lend, row) = lends_ollama(&sam, port);
    steps(&mut browsers, "sam", lend).await;
    let question = "Friends can reach every part of ollama. Keep any paths back? e.g. /api/delete";
    steps(
        &mut browsers,
        "sam",
        json!([
            { "wait": exact(question) },
            { "fill": format!("{row} input[name=keeps]"), "value": KEPT },
            { "check": format!("{row} label:has-text('Save these') input") },
            { "shot": "keep-ask", "say": "Sam lends Ollama to House from his home page. svrngs ships no terms for Ollama, so it asks what to keep back. He types the paths for deleting, downloading and making models, and ticks Save these as your group’s terms.", "at": row },
            { "click": "Yes, lend it", "at": row, "until": "Lent to House\\.", "within": 60_000 },
            { "shot": "keep-lent", "say": "Lent, and saved as House’s terms for ollama.", "at": "p.lit" },
        ]),
    )
    .await;

    let terms = Path::new("programs/ollama.txt");
    let file = sam.folder(&house).await.join(terms);
    let saved =
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert_eq!(
        saved,
        format!("- ollama keeps: {KEPT}\n"),
        "Sam's saved terms"
    );
    let said = format!("$ cat programs/ollama.txt\n{saved}");
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": terminal(&said) },
            { "shot": "keep-file", "say": "In House’s folder, programs/ollama.txt now holds one line." },
        ]),
    )
    .await;

    // Bo's copy of House's folder carries the line before his lend asks.
    let theirs = bo.folder(&house).await.join(terms);
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        if std::fs::read_to_string(&theirs).is_ok_and(|t| t == saved) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let arrived = std::fs::read_to_string(&theirs).unwrap_or_default();
    assert_eq!(
        arrived, saved,
        "House's terms reach Bo's folder within the hang guard"
    );
    let port = crate::people::offered_port();
    let _his = serve(&dir, "menu.mjs", port, "Ollama", "Ollama is running").await;
    let (lend, row) = lends_ollama(&bo, port);
    steps(&mut browsers, "bo", lend).await;
    let starts =
        format!("Friends can reach every part of ollama except {KEPT}. Keep any paths back?");
    steps(
        &mut browsers,
        "bo",
        json!([
            { "wait": exact(&starts), "within": 60_000 },
            { "shot": "keep-bo", "say": "The next week Bo lends Ollama to House. The same question starts from Sam’s list.", "at": row },
        ]),
    )
    .await;
    eprintln!("keep back: Sam saved House's terms for ollama; Bo's lend starts from them");
    drop((sam, bo));
}

/// Until `file` holds `words`, within the hang guard.
async fn holds(file: &Path, words: &str) {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        if std::fs::read_to_string(file).is_ok_and(|w| w == words) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "{} never held {words:?} within the hang guard",
        file.display()
    )
}

picture!(
    /// docs/pictures/folders/conflict.gif: a note edited on two computers before they catch up, both kept; then Stop
    /// sharing.
    conflict
);
async fn conflict(engine: Engine) {
    let scene = Scene::new("pictures-conflict", engine).await;
    let mut browsers = Browsers::driven(DRIVER, engine, &[("lin", Engine::Chromium)]).await;
    let (lin, house) = scene.founds("Lin", HOUSE).await;
    let mut bo = scene.joins("Bo", &lin.invites(&house).await, HOUSE).await;
    let (hers, his) = (lin.folder(&house).await, bo.folder(&house).await);
    let before = "Shopping: lentils\n";
    std::fs::write(hers.join("notes.md"), before).unwrap();
    holds(&his.join("notes.md"), before).await;

    // Each computer edits the note while the other's svrngs is off, so neither saw the other's first.
    bo.cut_power().await;
    std::fs::write(hers.join("notes.md"), "Shopping: lentils, rice\n").unwrap();
    std::fs::write(his.join("notes.md"), "Shopping: lentils, onions\n").unwrap();
    bo.boots().await;
    let two = "notes.md changed on two computers";
    steps(
        &mut browsers,
        "lin",
        json!([
            { "poll": lin.group_page(&house), "re": exact(two), "within": 120_000, "every": 3_000 },
            { "shot": "conflict-versions", "say": "The same note was edited on two computers before they caught up. Lin’s home page lists it under House’s folder, with Keep this one beside each version, and Keep both.", "at": "fieldset" },
            { "click": "Keep both", "until": format!("^(?![\\s\\S]*{})", exact(two)), "within": 60_000 },
        ]),
    )
    .await;
    let mut names: Vec<String> = std::fs::read_dir(&hers)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("notes"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "Keep both keeps two files: {names:?}");
    let said = format!("$ ls\n{}\n", names.join("\n"));
    let stop = "details:has(> summary:text-is(\"Stop sharing\"))";
    steps(
        &mut browsers,
        "lin",
        json!([
            { "goto": terminal(&said) },
            { "shot": "conflict-both", "say": "Keep both keeps each version as a file of its own, on every computer." },
            { "goto": lin.group_page(&house) },
            { "unfold": stop },
            { "shot": "conflict-stop", "say": "Later Lin takes this computer out with Stop sharing. Nothing is deleted anywhere, and the other computer keeps syncing.", "at": stop },
            { "click": "Stop sharing on this computer", "until": "^(?![\\s\\S]*Stop sharing on this computer)", "within": 60_000 },
        ]),
    )
    .await;
    assert!(
        hers.join("notes.md").exists(),
        "Lin's files stay on her computer"
    );
    eprintln!("conflict: notes.md kept both ways; Lin stopped sharing House's folder");
    drop((lin, bo));
}

/// A dev server signing in through Auth0: it says where Auth0 sends a person back, from svrngs's `x-forwarded-host`.
const DEV: &str = r#"import { createServer } from 'node:http';
const [port] = process.argv.slice(2);
createServer((asked, answer) => {
  const host = (asked.headers['x-forwarded-host'] ?? '').replace(/[^\w.:-]/g, '');
  const back = host ? `http://${host}/callback` : 'nowhere yet: it wasn’t told its address';
  answer.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
  answer.end(`<!doctype html><title>web</title><h1>web</h1><p><button>Sign in</button></p><p>After you sign in, Auth0 sends you back to ${back}</p>`);
}).listen(Number(port), '127.0.0.1', () => console.log('ready'));
"#;

picture!(
    /// docs/pictures/lend/dev-servers.gif: Jo opens Mai's dev server at his svrngs's port, then a test server holds it.
    dev_servers
);
async fn dev_servers(engine: Engine) {
    let scene = Scene::new("pictures-dev-servers", engine).await;
    let mut browsers = Browsers::driven(DRIVER, engine, &[("jo", Engine::Chromium)]).await;
    let (mai, team) = scene.founds("Mai", "team").await;
    let mut jo = scene.joins("Jo", &mai.invites(&team).await, "team").await;
    let dir = scene.scratch("web");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("server.mjs"), DEV).unwrap();
    let port = free_port().to_string();
    let _web = serve(&dir, "server.mjs", port.parse().unwrap(), "", "").await;
    let args = [
        "share",
        &port,
        "--program",
        "web",
        "--name",
        "web",
        "--tells-origin",
        "--group",
        "team",
    ];
    let shared = scene.command(&mai, &args, "\n").await;
    assert!(shared.contains("You lend web"), "Mai lends web: {shared}");
    let said = format!("$ svrngs {}\n{shared}", args.join(" "));
    let back = r"sends you back to http://[a-z0-9]+\.localhost:\d+/callback";
    let at = jo.lent_by(&team, "Mai", "web").await;
    steps(
        &mut browsers,
        "jo",
        json!([
            { "goto": terminal(&said) },
            { "shot": "dev-share", "say": "Mai runs her team’s web app on her computer and lends it with --tells-origin." },
            { "goto": at },
            { "wait": back, "within": 60_000 },
            { "shot": "dev-open", "say": format!("Jo opens it at {at}/, his svrngs’s port. The app is told that address, so Auth0 sends Jo back to it after he signs in.") },
        ]),
    )
    .await;

    // A forgotten test server holds the port Jo keeps svrngs at as his svrngs starts.
    let chosen = std::fs::read_to_string(jo.home.join(".svrngs/port")).unwrap();
    let chosen = chosen.trim().rsplit(':').next().unwrap().parse().unwrap();
    jo.cut_power().await;
    // The last run's address, left by the cut: the test server answers there, so `boots` would take it for svrngs.
    std::fs::remove_file(jo.home.join(".svrngs/api")).unwrap();
    let tests = programs();
    let _test = serve(
        &tests,
        "menu.mjs",
        chosen,
        "Tests",
        "A test run, left running",
    )
    .await;
    jo.boots().await;
    let moved = jo.lent_by(&team, "Mai", "web").await;
    assert_ne!(moved, at, "Jo's svrngs moved");
    steps(
        &mut browsers,
        "jo",
        json!([
            { "goto": jo.home_page() },
            { "wait": format!("Port {chosen}, where you keep svrngs, is held by"), "within": 60_000 },
            { "shot": "dev-held", "say": "One morning a forgotten test server holds that port as Jo’s svrngs starts. svrngs starts anyway, at a free port; his home page names the program, says his callbacks won’t match for now, and offers svrngs restart.", "at": "#port" },
            { "goto": moved },
            { "wait": back, "within": 60_000 },
            { "shot": "dev-moved", "say": "Until then, Mai’s app sends Jo back to the new port, where the callback Mai added for him doesn’t match." },
        ]),
    )
    .await;
    eprintln!("dev servers: Jo opened Mai's web at {at}, then at {moved} while a test server held {chosen}");
    drop((mai, jo));
}

/// `iroh-lamp` (apps/iroh-device-linux) built and started, homed on the scene's relay: it, the file it prints to, and
/// its share line.
async fn lamp(scene: &Scene) -> (Child, PathBuf, String) {
    let repo = crate::harness::repo();
    let built = std::process::Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "iroh-device-linux"])
        .current_dir(&repo)
        .status();
    assert!(built.is_ok_and(|s| s.success()), "iroh-lamp builds");
    let out = scene.scratch("lamp.out");
    let printed = std::fs::File::create(&out).unwrap();
    let child = tokio::process::Command::new(repo.join("target/debug/iroh-lamp"))
        .args(["--relay", &relay_url(&scene.relay)])
        // Its key and code are kept under here, so the command a picture shows names no folder.
        .env("XDG_STATE_HOME", scene.scratch("lamp"))
        .stderr(printed.try_clone().unwrap())
        .stdout(printed)
        .kill_on_drop(true)
        .spawn()
        .expect("iroh-lamp runs");
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let said = std::fs::read_to_string(&out).unwrap_or_default();
        if let Some(line) = said.lines().find(|l| l.starts_with("share: ")) {
            return (child, out, line.to_string());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!(
        "the lamp printed no share line within the hang guard: {}",
        out.display()
    )
}

/// What the lamp printed as a picture shows it: each run of letters and digits past 10, a ticket, a key or a code, cut.
fn cut(printed: &str) -> String {
    let (mut shown, mut run) = (String::new(), 0);
    for c in printed.chars() {
        run = if c.is_ascii_alphanumeric() {
            run + 1
        } else {
            0
        };
        match run {
            0..=10 => shown.push(c),
            11 => shown.push('…'),
            _ => {}
        }
    }
    shown
}

picture!(
    /// docs/pictures/lend/gadget.gif: Sam pastes his lamp's share line on House's page; Bo opens the lamp and turns it on.
    gadget
);
async fn gadget(engine: Engine) {
    let scene = Scene::new("pictures-gadget", engine).await;
    let people = [("sam", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let bo = scene.joins("Bo", &sam.invites(&house).await, HOUSE).await;
    let (_lamp, out, line) = lamp(&scene).await;
    // The lamp's terminal as it stands: the command as run, then all it has printed, cut.
    let ran = format!("$ ./iroh-lamp --relay {}\n", relay_url(&scene.relay));
    let printed = || std::fs::read_to_string(&out).unwrap();
    let shown = || terminal(&format!("{ran}{}", cut(&printed())));

    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": shown() },
            { "shot": "gadget-lamp", "say": "Sam built a lamp that runs iroh. When it starts it prints its ticket, and a share line to copy." },
            { "goto": format!("{}?view=share&for={house}", sam.home_page()) },
            { "wait": exact("Share with House"), "within": 60_000 },
            { "fill": "#share-source", "value": line },
            { "press": "Home", "on": "#share-source" },
            { "shot": "gadget-paste", "say": "On House’s page Sam presses Share from this computer, and pastes the lamp’s share line.", "at": "#share-source" },
            { "click": "Check", "until": "Pairs to this computer", "within": 60_000 },
            { "shot": "gadget-review", "say": "The page reads back the device and its protocol, with House ticked.", "at": "#running" },
            { "click": "Pair & share", "until": "Shared with House\\.", "within": 60_000 },
            { "shot": "gadget-lent", "say": "He presses Pair & share: the lamp takes its code, and lets in Sam’s computer alone.", "at": "#running" },
        ]),
    )
    .await;

    let at = bo.opens(&house, "device").await;
    let cell = "a[id^=\"at-\"]:has-text(\"device-\")";
    steps(
        &mut browsers,
        "bo",
        json!([
            { "goto": bo.group_page(&house) },
            { "see": cell, "within": 60_000 },
            { "shot": "gadget-house", "say": "On Bo’s House page the lamp is under Shared apps, like anything else lent to House.", "at": cell },
            { "goto": at },
            { "wait": exact("The lamp is off."), "within": 60_000 },
            { "click": "Turn it on", "until": exact("The lamp is on."), "within": 60_000 },
            { "shot": "gadget-on", "say": "Bo opens it and presses Turn it on. The lamp’s own page says who asked." },
        ]),
    )
    .await;
    let asked = "POST /state from";
    assert!(
        (printed().lines()).any(|l| l.starts_with(asked) && l.ends_with("as Some(\"Bo\")")),
        "the lamp was told Bo asked: {}",
        printed()
    );
    assert!(printed().contains("The lamp is on."), "{}", printed());
    steps(
        &mut browsers,
        "sam",
        json!([
            { "goto": shown() },
            { "shot": "gadget-told", "say": "The lamp’s terminal since: it paired with Sam’s computer, refused a second key, and turned on when Bo asked." },
        ]),
    )
    .await;
    eprintln!(
        "gadget: Sam lent the lamp from House's page; Bo turned it on, and it printed:\n{}",
        printed()
    );
    drop((sam, bo));
}

picture!(
    /// docs/pictures/home/group-share.gif: Kim lends an app from House's page and names it; Bo finds it among nine.
    group_share
);
async fn group_share(engine: Engine) {
    let scene = Scene::new("pictures-group-share", engine).await;
    let people = [("kim", Engine::Chromium), ("bo", Engine::Chromium)];
    let mut browsers = Browsers::driven(DRIVER, engine, &people).await;
    let (kim, house) = scene.founds("Kim", HOUSE).await;
    let bo = scene.joins("Bo", &kim.invites(&house).await, HOUSE).await;
    let dir = programs();
    // The address the notes give, where nothing here holds it.
    let free = std::net::TcpListener::bind(("127.0.0.1", 5173)).is_ok();
    let port = if free { 5173 } else { free_port() };
    let _app = serve(&dir, "menu.mjs", port, "Recipes", "Tonight: lentil soup").await;
    let (name, row, fold) = (format!("node-{port}"), "#running li", "details.appearance");
    steps(
        &mut browsers,
        "kim",
        json!([
            { "goto": kim.group_page(&house) },
            { "see": "a.share", "within": 60_000 },
            { "shot": "group-share-page", "say": "Kim opens House’s page. Beside Shared apps is Share from this computer.", "at": "a.share" },
            { "goto": format!("{}?view=share&for={house}", kim.home_page()) },
            { "wait": exact("Share with House"), "within": 60_000 },
            { "fill": "#share-source", "value": format!("http://localhost:{port}") },
            { "click": "Check", "until": "Who can open it\\?", "within": 60_000 },
            { "shot": "group-share-found", "say": format!("She presses it and pastes http://localhost:{port}. The page finds her app there, with House ticked."), "at": row },
            { "pick": "^Review", "at": row, "until": "You can change any of this", "within": 60_000 },
            { "shot": "group-share-review", "say": "She presses Review, and the page reads back who can use it, how many at a time and until when.", "at": format!("{row} button:has-text('Yes, lend it')") },
            { "click": "Yes, lend it", "at": row, "until": "Lent to House\\.", "within": 60_000 },
            { "shot": "group-share-lent", "say": "She presses Yes, lend it. Name it or manage access opens the app’s own page.", "at": "p.lit" },
            { "goto": lend_page(&kim, &name) },
            { "unfold": fold },
            { "fill": format!("{fold} input[name=display]"), "value": "Recipes" },
            { "click": "Heart", "at": fold },
            { "click": "Save name", "at": fold, "until": "♥ Recipes\\s+node-", "within": 60_000 },
            { "shot": "group-share-name", "say": "There, under Name and icon, she types a name, picks a symbol and presses Save name.", "at": fold },
        ]),
    )
    .await;

    // Nine apps on House's page: five brought from the shelf, Kim's, and three Bo lends.
    let shelf = ["Money", "Events", "House-rules", "Movie-Night", "Magnets"];
    kim.on_home_page("/shelf", &json!([house, shelf])).await;
    let mut his = Vec::new();
    for (name, line) in [
        ("films", "Friday: a film"),
        ("music", "The house playlist"),
        ("notes", "Bins go out Tuesday"),
    ] {
        let port = free_port();
        his.push(serve(&dir, "other.mjs", port, name, line).await);
        share(&scene, &bo, port, name, &[HOUSE]).await;
    }
    listed(&bo, &house, ("Kim", &name), |l| l["display"] == "♥ Recipes").await;
    let cell = "a[id^=\"at-\"]:has-text(\"Recipes\")";
    steps(
        &mut browsers,
        "bo",
        json!([
            { "poll": bo.group_page(&house), "re": "Browse by lender", "within": 60_000, "every": 2_000 },
            { "wait": format!("♥ Recipes\\s+{}", exact(&format!("Kim’s {name} (node)"))), "within": 60_000 },
            { "shot": "group-share-named", "say": "On Bo’s House page it has its new name, with who lends it and its original name beneath.", "at": cell },
            { "unfold": "details.browse" },
            { "shot": "group-share-find", "say": "With nine or more apps, Find an app or lender searches them, and Browse by lender shows each person’s.", "at": "details.browse" },
        ]),
    )
    .await;
    eprintln!("group share: Kim lent {name} from House's page and named it; Bo's page lists it among nine");
    drop((kim, bo, his));
}
