//! The changelog's pictures (RELEASES.md): each story a scene, played only by pictures.sh.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;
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
    let mut child = tokio::process::Command::new("node")
        .arg(dir.join(file))
        .args([&port.to_string(), title, line])
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("node runs");
    let mut said = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let ready = tokio::time::timeout(crate::timing::HANG_GUARD, said.next_line()).await;
    let ready = ready.expect("the program listens within the hang guard");
    assert_eq!(
        ready.unwrap().as_deref(),
        Some("ready"),
        "node {file} on {port}"
    );
    child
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
            { "shot": "computer-lends", "say": "Lin’s home page, This computer. What you lend: menu, lent to House and Trip, and notes, whose program isn’t running. Beside it, her groups, her network and Security.", "at": "#acts" },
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
            { "goto": computer(&cy) },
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
            { "goto": format!("{}&review={elm}", computer(&cy)) },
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
