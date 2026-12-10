//! The worlds of svrngs's xenia scenes (xenia docs/DESIGN.md §5): each prints one JSON line and stays up until stdin
//! closes; no line means never ran.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[path = "../../../svrngs-node/tests/browser/harness.rs"]
#[macro_use]
#[allow(unused_macros, dead_code)]
mod harness;
#[path = "../../../svrngs-node/tests/browser/drive.rs"]
#[allow(dead_code)]
mod drive;
#[path = "../../../svrngs-node/tests/common/timing.rs"]
mod timing;
// A person's computer of their own, on Linux, where a scene's people keep
// a group's apps (people.rs `Scene::keeps_apps`): acceptance's.
#[cfg(target_os = "linux")]
#[path = "../acceptance/linux.rs"]
#[allow(dead_code)]
mod linux;
#[cfg(target_os = "linux")]
#[path = "../acceptance/os.rs"]
#[allow(dead_code)]
mod os;
// The one helper that proves a request as home/session-worker.js does,
// for what a scene writes before a person's browser arrives (people.rs).
#[path = "../../../svrngs-node/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;
// people.rs's: a fresh data dir's port.
#[path = "../common/fresh.rs"]
mod fresh;
#[path = "../scenes/people.rs"]
#[allow(dead_code)]
mod people;
#[path = "../../../svrngs-node/tests/common/podman.rs"]
#[allow(dead_code)]
mod podman;

/// The worlds' svrngs (people.rs `program`): the product this build makes,
/// n0's reach and all, as a stranger runs it; it prints nothing first.
fn svrngs() -> (std::path::PathBuf, &'static [&'static str]) {
    (env!("CARGO_BIN_EXE_svrngs").into(), &[])
}

// Give's scripted scenes register with libtest; here only their world-building
// helpers are reused. Xenia's strangers, not those scripts, do the acting.
macro_rules! scene {
    ($($registration:tt)*) => {};
}
mod agent_lends;
mod film;
#[path = "../scenes/films.rs"]
#[allow(dead_code)]
mod films;
#[path = "../scenes/give.rs"]
#[allow(dead_code)]
mod give;
#[path = "../scenes/holyarrs.rs"]
#[allow(dead_code)]
mod holyarrs;
mod neighbourhood;

use serde_json::{json, Value};
use svrngs_core::link::KEPT_WORDS;

use crate::harness::{relay_url, Engine};
use crate::people::{Browsers, Person, Scene};

/// The group's name, as the pages say it ("You’re in House").
const HOUSE: &str = "House";

// Each person's opening message (xenia DESIGN §1, "Channel"; a first cut, xenia PLAN §3): only what its sender could
// know, no svrngs word but its name.

/// Sam, a housemate in no scene's cast, to Kim.
const KIM_TOLD: &str = "Kim, you paid for Friday’s pizza, didn’t you? It was $36 for you and Ana. Can you put it in the house’s money, and let Ana know here?";
/// Sam to Ana, before the pizza: the house's link.
fn ana_link(link: &str) -> String {
    format!("Welcome to the house, Ana! Here’s our link, open it on your phone: {link}")
}
/// Kim to Ana, when Kim is not in the cast: what Kim would have said.
const ANA_PIZZA: &str = "Ana, I put Friday’s pizza in the house’s money: $36 for the two of us. Open the link Sam sent to see your half.";
/// Kim to June, who set svrngs up on June's computer when over.
fn june_told(link: &str) -> String {
    format!("June, here’s the link to join the house: {link} I put svrngs on your computer when I was over, it’s the page that’s open there.")
}

/// The start of Kim's pizza line on her own Money page (apps/expenses/index.js `spent`), as she reads it to know it is
/// in; the rest is her own words.
const PIZZA: &str = "You paid $36.00 for";

/// Money open from the home page's "Money" (question.js `named`) in its own tab (home.js `opener`): its form's heading
/// (index.js).
const MONEY: &str = "Add what you paid";

/// What Ana owes on her Money page, half of $36 (index.js, "You owe"): a
/// goal counts once she has read it (the operator, 2026-10-26).
const OWES: &str = "You owe $18.00";

/// Whether the house's money has someone besides Kim in on the pizza, by Money's `expenses.js`; asked each check, as
/// Money's page never redraws for it.
const SHARED: &str = "Promise.all([import(location.origin + '/expenses.js'), fetch('svrngs/acts').then((r) => r.json())]).then(([m, read]) => Object.values(m.actsOf(read).reduce(m.reduce, m.init()).expenses).some((e) => /pizza/i.test(e.description) && e.amount_cents === 3600 && e.participants.some((p) => p !== e.payer)))";

/// On a computer's home page at `home`, joined: "You’re in House, as …"
/// (home.js, `joined`).
fn in_house_at(home: &str) -> String {
    let at = home.trim_end_matches('/');
    format!("location.origin === '{at}' && document.body.innerText.includes('You’re in {HOUSE}')")
}

/// The faults every scene declares: what the screen shows when the surface
/// is wrong, whatever the person did.
fn faults() -> Value {
    // DESIGN §1's kept words (link.rs `KEPT_WORDS`) on any screen; wider than asked by design: any word shown is one to
    // look up (svrn-docs rings/demo/b.md).
    let kept = format!(
        r"/\b({})s?\b/i.test(document.body.innerText)",
        KEPT_WORDS.join("|")
    );
    json!([
        { "expr": kept },
        // A page asking for a password is an account made: svrn-docs rings/demo/b.md
        // "After", `accounts_created`, and NORTH_STAR §2, "no login".
        { "expr": "document.querySelector('input[type=password]') !== null" },
        // The 2026-10-07 evening's one kept artifact is this refusal (svrn-docs rings/demo/runs/b/2026-10-07/data/dee-room.log), as
        // cli.rs says it.
        { "text": "already running on this computer" },
        // A link's sender, a lender or the door not answering (web/app.js `unanswered`; question.js `door`), not the
        // screen's "Dashed: did not answer." legend.
        { "expr": r"/(?<!Dashed: )did not answer/i.test(document.body.innerText)" },
        // Money's page or the home page unable to read (apps/expenses/index.js; home.js): a refusal on screen, as the
        // evening's kept artifact was.
        { "text": "can’t be read just now" },
        { "text": "cannot read" },
    ])
}

/// The bounds a newcomer's link is held to, from `page`, the group's page:
/// in, and to what they owe.
fn link_bounds(page: &str) -> Vec<Value> {
    vec![
        // "A link in a chat they already use; ten seconds" (NORTH_STAR §1):
        // the surface's own seconds from the link to being in.
        json!({ "from": { "url": page }, "to": { "text": format!("You’re in {HOUSE}") }, "seconds": 10 }),
        // svrn-docs rings/demo/b.md's gate: from the link to what they came for "within
        // three minutes", here what Ana owes.
        json!({ "from": { "url": page }, "to": { "text": "You owe $18.00" }, "seconds": 180 }),
    ]
}

/// Kim's add, form to pizza on the page, within 10 s of the tap: the dry run's bar for pause and seek (svrn-docs
/// rings/demo/runs/b/2026-10-06/README.md).
fn add_bound() -> Value {
    json!({ "from": { "text": "Add it, paid by you" }, "to": { "text": PIZZA }, "seconds": 10 })
}

/// `url` as `svrngs open` opens it: an address with a single-use, minute-long code that becomes the browser's session
/// (give-session; `open_of`).
fn opened(url: &str) -> String {
    let (_, open) = people::open_of(url).expect("svrngs opens it");
    open
}

/// `url`'s origin, with no trailing slash.
fn origin(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}

/// Once `who`'s computer keeps a folder of `group`, within the hang guard: the shelf refuses before it is made
/// (carried.rs `NO_FOLDER`), as Kim's was.
async fn foldered(who: &Person, group: &str) {
    for _ in 0..crate::people::tries(std::time::Duration::from_millis(500)) {
        let groups = who.get("/v1/groups").await;
        let held = groups["groups"].as_array().into_iter().flatten();
        let held = held.into_iter().find(|g| g["id"] == group);
        if held.is_some_and(|g| g["folders"].as_array().is_some_and(|f| !f.is_empty())) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    let log = who.log();
    panic!(
        "{}'s computer keeps no folder of {group} within the hang guard; its log is {}",
        who.name,
        log.display()
    )
}

/// The house as each scene finds it: made by Kim's computer on the page's address at the scene's relay (night.rs),
/// Money from the shelf (money.rs).
struct House {
    scene: Scene,
    kim: Person,
    id: String,
    /// The group's page, `http://localhost:<port>/`.
    page: String,
    _served: tokio::process::Child,
    /// Kim's Money, where her browser opens it.
    money: String,
}

impl House {
    async fn up(name: &str) -> House {
        let scene = Scene::new(&format!("xenia-{name}"), Engine::Chromium).await;
        let (page, served) = scene.page().await;
        let at = relay_url(&scene.relay);
        let args = [
            "new", HOUSE, "--as", "Kim", "--origin", &page, "--relay", &at,
        ];
        let kim = scene.start("Kim", &args).await;
        let id = kim.group_named(HOUSE).await;
        foldered(&kim, &id).await;
        kim.on_home_page("/shelf", &json!([id, ["Money"]])).await;
        let money = kim.opens(&id, "Money").await;
        eprintln!("xenia {name}: the page at {page}, the relay at {at}, Kim's Money at {money}");
        House {
            scene,
            kim,
            id,
            page,
            _served: served,
            money,
        }
    }

    /// The link Kim's home page makes to invite someone, on the page's
    /// address: a phone opens it, and a computer's home page joins by it.
    async fn link(&self) -> String {
        let asked = json!({ "group": self.id, "device": false });
        let links = self.kim.on_home_page("/link", &asked).await;
        links["https"].as_str().expect("an https link").to_string()
    }

    /// Money as a phone opens it through the page: the lend's label under the page's host (web/app.js), the label Kim's
    /// computer gives it.
    fn money_on_page(&self) -> String {
        let label = self.money.trim_start_matches("http://");
        let label = label.split('.').next().unwrap_or_default();
        let port = origin(&self.page)
            .rsplit(':')
            .next()
            .unwrap_or_default()
            .to_string();
        format!("http://{label}.localhost:{port}/")
    }

    /// svrngs's screens as a person would name them (xenia DESIGN §5, "Scene"), the first whose check holds naming the
    /// screen.
    fn screens(&self) -> Value {
        let label = self.money.trim_start_matches("http://");
        let label = label.split('.').next().unwrap_or_default();
        json!([
            { "name": "Money", "url": format!("{label}.localhost") },
            { "name": "Joining", "text": "What’s your name?" },
            { "name": format!("{HOUSE} on a screen"), "url": "/?screen=" },
            { "name": "Home", "url": "svrngs.localhost" },
            { "name": "the group's page", "url": origin(&self.page) },
        ])
    }

    /// What a phone reaches: the page, Money through it, and the relay.
    fn phone_reach(&self) -> Vec<String> {
        let relay = relay_url(&self.scene.relay);
        vec![
            origin(&self.page),
            origin(&self.money_on_page()),
            origin(&relay),
        ]
    }

    /// Ana on her phone, from the link in her opening messages to what she
    /// owes, every step a milestone.
    fn ana(&self) -> Value {
        let page = origin(&self.page);
        json!({
            "as": "Ana", "person": "people/ana.md", "device": "phone", "url": null,
            "goal": { "text": OWES },
            "milestones": [
                // At the group's page from the link; in, read; Money open, its heading read (index.js).
                { "url": format!("{page}/") },
                { "text": format!("You’re in {HOUSE}") },
                { "text": "What people paid for" },
            ],
        })
    }
}

/// The scene's line printed, then the world kept up until stdin closes
/// (xenia DESIGN §5, "Scene").
async fn stay_up(line: Value, world: impl Send + 'static) {
    println!("{line}");
    let read = tokio::task::spawn_blocking(|| {
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new())
    });
    let _ = read.await;
    eprintln!("xenia: stdin closed, so the world goes down");
    drop(world);
}

/// Kim and Ana together: Kim puts the pizza into the house's money and tells Ana; Ana, on her phone, finds what she
/// owes. Each done when her page says.
async fn together_world() {
    let house = House::up("together").await;
    let link = house.link().await;
    let mut reach = house.phone_reach();
    reach.push(origin(&house.money));
    reach.push(origin(&house.kim.home_page()));
    let bounds = [link_bounds(&house.page), vec![add_bound()]].concat();
    let line = json!({
        "begins": "Kim on a computer at her home page, in the house already; Ana on a phone with only the house chat open; how each got there not seen",
        "cast": [
            { "as": "Kim", "person": "people/kim.md", "device": "computer", "url": opened(&house.kim.home_page()),
              "milestones": [{ "text": MONEY }, { "text": PIZZA }] },
            house.ana(),
        ],
        "screens": house.screens(),
        "displays": [{ "as": "the house’s money", "device": "computer", "url": opened(&house.money) }],
        "channels": [{
            "name": "the house chat", "members": ["Kim", "Ana"],
            "opening": [
                { "from": "Sam", "to": ["Kim"], "text": KIM_TOLD },
                { "from": "Sam", "to": ["Ana"], "text": ana_link(&link) },
            ],
        }],
        "goal": { "on": "the house’s money", "expr": SHARED },
        "faults": faults(),
        "bounds": bounds,
        "reach": reach,
    });
    stay_up(line, house).await
}

/// Kim alone: the pizza in the house's money on her own page; Ana joined by phone and left, so Money's form offers Ana
/// to tick (apps/expenses/index.js).
async fn kim_world() {
    let house = House::up("kim").await;
    let link = house.link().await;
    let mut phone = Browsers::open(Engine::Chromium, &[("ana", Engine::Webkit)]).await;
    let ana = phone
        .tell(json!({ "do": "join", "who": "ana", "link": link, "name": "Ana" }))
        .await;
    let joined = ana["status"].as_str().unwrap_or_default();
    if !joined.contains(&format!("in {HOUSE}")) {
        panic!("Ana's phone did not join {HOUSE}: {ana}")
    }
    drop(phone);
    let line = json!({
        "begins": "on a computer at her home page, in the house already; how the house was made not seen",
        "cast": [{
            "as": "Kim", "person": "people/kim.md", "device": "computer", "url": opened(&house.kim.home_page()),
            "goal": { "text": PIZZA },
            "milestones": [{ "text": MONEY }],
        }],
        "channels": [{
            "name": "the house chat", "members": ["Kim"],
            "opening": [{ "from": "Sam", "text": KIM_TOLD }],
        }],
        "screens": house.screens(),
        "faults": faults(),
        "bounds": [add_bound()],
        "reach": [origin(&house.money), origin(&house.kim.home_page())],
    });
    stay_up(line, house).await
}

/// Ana alone: the pizza already in the house's money, as Kim's Money page writes it; Ana opens the house's link and
/// finds what she owes.
async fn ana_world() {
    let house = House::up("ana").await;
    let pizza =
        json!({ "op": { "kind": "expense", "amount_cents": 3600, "description": "pizza" } });
    house
        .kim
        .on_lend(&house.money, "/svrngs/acts", &pizza)
        .await;
    let link = house.link().await;
    let line = json!({
        "begins": "on a phone with only the house chat open; the pizza put in the house’s money by Kim on her computer, not seen",
        "cast": [house.ana()],
        "channels": [{
            "name": "the house chat", "members": ["Ana"],
            "opening": [
                { "from": "Sam", "text": ana_link(&link) },
                { "from": "Kim", "text": ANA_PIZZA },
            ],
        }],
        "screens": house.screens(),
        "faults": faults(),
        "bounds": link_bounds(&house.page),
        "reach": house.phone_reach(),
    });
    stay_up(line, house).await
}

/// The afraid newcomer: June, in no group, is led by the pages into the house with no terminal (the operator,
/// 2026-10-13); done when her home page says.
async fn newcomer_world() {
    let house = House::up("newcomer").await;
    house.scene.installs_from("June", &house.page);
    let june = house.scene.start("June", &[]).await;
    let home = june.home_page();
    let link = house.link().await;
    let mut reach = house.phone_reach();
    reach.push(origin(&home));
    let line = json!({
        "begins": "on a computer where svrngs runs as its install line leaves it, its home page open in the browser, in no group yet; the install not seen",
        "cast": [{
            "as": "June", "person": "people/june.md", "device": "computer", "url": opened(&home),
            // Checked on her home page, not the group's page, which says the same words (web/app.js:488), so which
            // computer is in can't be read.
            "goal": { "expr": in_house_at(&home) },
            "milestones": [
                // The home page read the link and names the house on its button (home.js, `says`), read.
                { "text": format!("Join {HOUSE}") },
            ],
        }],
        "channels": [{
            "name": "the house chat", "members": ["June"],
            "opening": [{ "from": "Kim", "text": june_told(&link) }],
        }],
        "screens": house.screens(),
        "faults": faults(),
        "bounds": [
            // svrn-docs rings/demo/b.md's gate, a newcomer from the link to in "within
            // three minutes", from the home page she starts on.
            { "from": { "text": "Join a group from a link" }, "to": { "expr": in_house_at(&home) }, "seconds": 180 },
            // NORTH_STAR §1's ten seconds, from the button that joins.
            { "from": { "text": format!("Join {HOUSE}") }, "to": { "expr": in_house_at(&home) }, "seconds": 10 },
        ],
        "reach": reach,
    });
    stay_up(line, (house, june)).await
}

/// Runs the world named by `$0` (svrn-docs rings/demo/xenia/world/scene.sh); a wait past the hang guard fails, printing
/// no line. Its line leads stdout.
fn main() {
    let named = std::env::args().nth(1).unwrap_or_default();
    let scene = named.rsplit('/').next().unwrap_or_default().to_string();
    let world: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> = match scene
        .as_str()
    {
        "together" => Box::pin(together_world()),
        "kim" => Box::pin(kim_world()),
        "ana" => Box::pin(ana_world()),
        "newcomer" => Box::pin(newcomer_world()),
        "neighbourhood" => Box::pin(neighbourhood::world()),
        "film-newcomer" => Box::pin(film::world()),
        "agent-lends" => Box::pin(agent_lends::world()),
        _ => {
            eprintln!("xenia: no world is called {named:?}: together, kim, ana, newcomer, neighbourhood, film-newcomer or agent-lends");
            std::process::exit(2)
        }
    };
    let run = tokio::runtime::Runtime::new().expect("a runtime");
    run.block_on(world);
}
