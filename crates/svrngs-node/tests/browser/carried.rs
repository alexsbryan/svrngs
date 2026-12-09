//! An app the group carries, in a browser (v1ui-shelf (a); V1_UI_BUILD §7, 3.4): loads nothing from elsewhere; on a
//! phone, works with its bringer off.

use super::*;

/// `files`, each a path under `apps/<app>/` and its bytes, written into
/// `folder`, a synced folder of house's: the app carried, as the shelf
/// brings one.
pub(super) fn carry(folder: &Path, app: &str, files: &[(&str, String)]) {
    let dir = folder.join("apps").join(app);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, bytes) in files {
        std::fs::write(dir.join(path), bytes).unwrap();
    }
}

/// Where `at`'s browser opens the app `app` house carries, once its
/// folder has taken the app and `at` lists it, within the hang guard.
pub(super) async fn carried_at(at: &Node, app: &str) -> String {
    carried_in(at, app, NS).await
}

/// [`carried_at`], the app carried by `group`.
pub(super) async fn carried_in(at: &Node, app: &str, group: &str) -> String {
    let path = format!("/v1/lends?namespace={group}");
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    while std::time::Instant::now() < by {
        let lends: Value = serde_json::from_str(&at.ask_as_you(&path, None).await.1).unwrap();
        let listed = lends["lent"].as_array().into_iter().flatten();
        if let Some(l) = listed.into_iter().find(|l| l["kind"] == app) {
            return l["origin"].as_str().unwrap().to_string();
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("{app} is never listed on the computer within the hang guard");
}

in_chromium!(
    /// A carried page reaches no other host (V1_UI_BUILD §7, 3.4; COMMUNITY_APPS §6.2): fetch, image, script, style,
    /// socket all fail. Planted: headers off.
    a_carried_page_reaches_no_other_host
);
async fn a_carried_page_reaches_no_other_host(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &signing(7)).await;
    let folder = dir.path().join("house");
    std::fs::create_dir(&folder).unwrap();
    keep_folder(&ada, &folder).await;
    let (elsewhere, reached) = kept_page("elsewhere").await;
    let probe = format!(
        r#"const at = 'http://{elsewhere}';
const timed = (p) => Promise.race([p, new Promise((done) => setTimeout(() => done('no answer in 5 s'), 5000))]);
const loaded = (tag, attrs) => new Promise((done) => {{
  const e = Object.assign(document.createElement(tag), attrs);
  e.onload = () => done(`${{tag}} loaded`);
  e.onerror = () => done(`${{tag}} refused`);
  document.head.append(e);
}});
const socket = () => new Promise((done) => {{
  try {{
    const s = new WebSocket('ws://{elsewhere}/socket');
    s.onopen = () => done('socket opened');
    s.onerror = () => done('socket refused');
  }} catch (e) {{
    done(`socket refused: ${{e}}`);
  }}
}});
Promise.all([
  fetch(`${{at}}/fetch`).then(() => 'fetch answered', (e) => `fetch refused: ${{e}}`),
  loaded('img', {{ src: `${{at}}/image` }}),
  loaded('script', {{ src: `${{at}}/script` }}),
  loaded('link', {{ rel: 'stylesheet', href: `${{at}}/style` }}),
  socket(),
].map(timed)).then((said) => {{
  document.body.textContent = said.join('\n');
  document.title = 'tried';
}});
"#
    );
    let page = "<!doctype html><title>Probe</title><body><script src=probe.js></script>";
    carry(
        &folder,
        "Probe",
        &[("index.html", page.into()), ("probe.js", probe)],
    );
    let origin = carried_at(&ada, "Probe").await;
    let seen = drive(
        engine,
        "carried.mjs",
        json!({ "url": origin, "title": "tried" }),
        None,
    )
    .await;
    eprintln!("the page's run: {seen:#}");
    assert_eq!(seen["title"], "tried", "{seen:#}");
    let reached = reached.lock().unwrap().clone();
    let firsts: Vec<_> = reached.iter().filter_map(|h| h.lines().next()).collect();
    assert!(
        firsts.is_empty(),
        "the page reached another host {} times: {firsts:?}\n{seen:#}",
        firsts.len()
    );
    drop(ada);
}

in_webkit!(
    /// An app one computer brought opens and writes on a phone through another's, the first stopped (V1_UI_BUILD §7,
    /// 3.4). Planted: served only by bringer.
    an_app_one_computer_brought_opens_and_writes_on_a_phone_through_another_s
);
async fn an_app_one_computer_brought_opens_and_writes_on_a_phone_through_another_s(engine: Engine) {
    let site = site();
    let relay = relay().await;
    let bo = signing(7);
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let ada = node(dirs[0].path(), &relay, &bo).await;
    let cy = joined(dirs[1].path(), &relay, &ada, 2, "cy").await;
    let (at_ada, at_cy) = (dirs[0].path().join("house"), dirs[1].path().join("house"));
    for (computer, folder) in [(&ada, &at_ada), (&cy, &at_cy)] {
        std::fs::create_dir(folder).unwrap();
        keep_folder(computer, folder).await;
    }
    let script = "const acts = 'svrngs/acts';
const wrote = await fetch(acts, { method: 'POST', headers: { 'content-type': 'application/json' },
  body: JSON.stringify({ op: { kind: 'expense', amount_cents: 1200, description: 'the bins' } }) });
const read = wrote.ok ? await (await fetch(acts)).json() : {};
const ops = read.ops ?? [];
document.title = `Money: ${ops.length} by ${ops.map((o) => o.on_behalf_of ?? o.person).join(', ')}`;
";
    let page = "<!doctype html><title>Money</title><script type=module src=money.js></script>";
    carry(
        &at_ada,
        "Money",
        &[("index.html", page.into()), ("money.js", script.into())],
    );
    let held = || at_cy.join("apps/Money/money.js").exists();
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    while std::time::Instant::now() < by {
        if held() {
            break;
        }
        for computer in [&ada, &cy] {
            let _ = tokio::time::timeout(Duration::from_secs(10), computer.round()).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(
        held(),
        "Money never reached cy's folder within the hang guard"
    );
    carried_at(&cy, "Money").await;
    let ready = dirs[2].path().join("ready");
    let (go, release) = tokio::sync::oneshot::channel();
    let title = "Money: 1 by bo";
    let args = json!({
        "site": site,
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &relay),
        "ready": ready,
        "open": "Money",
        "title": title,
    });
    let phone = tokio::spawn(drive(engine, "reach.mjs", args, Some(release)));
    tokio::time::timeout(Duration::from_secs(120), async {
        while !ready.exists() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the phone opens the group while ada's computer answers");
    ada.endpoint().close().await;
    drop(ada);
    go.send(()).unwrap();
    let seen = phone.await.unwrap();
    eprintln!("the phone's run: {seen:#}");
    let listed = &seen["listed"];
    assert_eq!(
        listed["status"], "You’re in house, as bo, through cy’s computer",
        "{seen:#}"
    );
    // The index draws Money by its own name and as the group's, never by its lend name or as one person's (v1ui-polish
    // (b)), with what it reads and writes.
    assert_eq!(listed["lent"], json!(["Money"]), "{seen:#}");
    let text = listed["text"].as_str().unwrap_or_default();
    // Exact copy is pinned in the fast question contract; this checks the real phone renders the shared formatter's
    // result. The line is the shelf's.
    let consent = in_question(
        "`Money “Who owes whom in your group, and for what.” ${q.agreed({group: 'g', kind: 'Money'}, {name: 'house'})}`",
        Value::Null,
    );
    assert!(
        text.contains(consent.as_str().expect("the formatter returns text")),
        "{seen:#}"
    );
    assert!(
        !text.contains("Money-") && !text.contains("ada’s Money"),
        "{seen:#}"
    );
    reached_in("money-opened-and-wrote", &seen);
    assert_eq!(
        seen["opened"]["title"], title,
        "Money never opened and wrote within reach.mjs's hang guard:\n{seen:#}"
    );
    drop(cy);
}

in_webkit!(
    /// The phone goes on to a computer that answers (canon-fix (c), #205): a failing first computer no longer ends the
    /// reach. Ordered by gates, not clocks.
    the_phone_goes_on_to_a_computer_that_answers
);

/// What `SVRNGS_GOES_ON_PLANT` plants in [`the_phone_goes_on_to_a_computer_that_answers`]; each starves cy's computer
/// by [`STARVED`]. Nothing when unset.
#[derive(Clone, Copy, PartialEq)]
enum GoesOn {
    Unplanted,
    /// `starved`: cy's computer starved and nothing else. The test passes:
    /// nobody but cy's can answer the page, however late she does.
    Starved,
    /// `open`: starved, with the way to ada's relay never shut; ada's computer answers a read before cy's, and the test
    /// fails.
    Open,
}

/// How late cy's relay traffic arrives under a plant: past her 2 s head start before the gate, under the 5 s her relay
/// client waits for a pong.
const STARVED: Duration = Duration::from_secs(3);

/// The line web/tests/reach.mjs puts in its log as it opens the page once
/// more: the first visit's lines before it, the second's after.
const AGAIN: &str = "reach.mjs: opened once more";
/// The page's line for the computer a read reached house through, which
/// ends [`THE_LINK_S`] or with a person's (web/page/dial.js `reach`).
const REACHED: &str = "PAGE: reached house through";
const THE_LINK_S: &str = "through the link's computer";
/// The page's line for a computer that answered the dial and failed the
/// read, the next to answer then asked (web/page/dial.js `lends`).
const FAILED: &str = "PAGE: /people/lends failed through";

impl GoesOn {
    fn planted() -> Self {
        match std::env::var("SVRNGS_GOES_ON_PLANT").as_deref() {
            Err(_) => Self::Unplanted,
            Ok("starved") => Self::Starved,
            Ok("open") => Self::Open,
            Ok(other) => panic!("SVRNGS_GOES_ON_PLANT names no plant: {other}"),
        }
    }
}

async fn the_phone_goes_on_to_a_computer_that_answers(engine: Engine) {
    use svrngs_node::removal::{LeaveAsk, Outcome, LEAVES_ROUTE};
    let plant = GoesOn::planted();
    // Ada's computer dials cy's through cy's relay, the link's, and so
    // would be reached through it (harness.rs `relay_without`).
    let ada_key = actor_of(&signing(1));
    let (near, far) = (harness::relay_without(&ada_key).await, relay().await);
    let bo = signing(7);
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (gate, shut) = tokio::sync::watch::channel(plant == GoesOn::Open);
    let to_ada = gated_way(&far, shut).await;
    let (starve, late) = tokio::sync::watch::channel(Duration::ZERO);
    let to_cy = match plant {
        GoesOn::Unplanted => relay_url(&near),
        GoesOn::Starved | GoesOn::Open => late_way(&near, late).await,
    };
    let ada = computer_on(dirs[0].path(), to_ada, &bo, 1, "ada").await;
    let cy = joined_on(dirs[1].path(), to_cy, &ada, 2, "cy").await;
    let folder = dirs[0].path().join("house");
    std::fs::create_dir(&folder).unwrap();
    keep_folder(&ada, &folder).await;
    let canon = repo().join("apps/canon");
    let rules = folder.join("apps/House-rules");
    std::fs::create_dir_all(rules.join("vendor")).unwrap();
    for f in [
        "index.html",
        "index.js",
        "house.js",
        "vendor/call.mjs",
        "vendor/canon.js",
    ] {
        std::fs::copy(canon.join(f), rules.join(f)).unwrap();
    }
    // The kit, beside it as the shelf brings it (apps/kit/kit.js).
    std::fs::copy(repo().join("apps/kit/kit.js"), rules.join("kit.js")).unwrap();
    carried_at(&ada, "House-rules").await;
    lend(
        dirs[0].path(),
        "pad",
        page_origin("<!doctype html>").await.port(),
    );
    // Cy's computer lists ada's pad, so the phone keeps ada's computer to
    // reach the group through.
    let mut listed = false;
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    while std::time::Instant::now() < by {
        let asked = cy
            .ask_as_you(&format!("/v1/lends?namespace={NS}"), None)
            .await;
        let lends: Value = serde_json::from_str(&asked.1).unwrap();
        let mut lent = lends["lent"].as_array().into_iter().flatten();
        listed = lent.any(|l| l["key"] == ada_key);
        if listed {
            break;
        }
        for computer in [&ada, &cy] {
            let _ = tokio::time::timeout(Duration::from_secs(10), computer.round()).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(
        listed,
        "cy's computer never listed ada's lends within the hang guard"
    );
    // Starved only now: cy's computer came online and listed ada's lends
    // unstarved, so a plant changes nothing before the phone starts.
    if plant != GoesOn::Unplanted {
        starve.send_replace(STARVED);
    }
    let (ready, reached) = (dirs[2].path().join("ready"), dirs[2].path().join("reached"));
    let (go, release) = tokio::sync::oneshot::channel();
    let args = json!({
        "site": site(),
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(2), &near),
        "ready": ready,
        "reached": reached,
    });
    let phone = tokio::spawn(drive(engine, "reach.mjs", args, Some(release)));
    tokio::time::timeout(Duration::from_secs(120), async {
        while !ready.exists() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the phone opens the group through cy's computer");
    let leave = serde_json::to_value(LeaveAsk { group: NS.into() }).unwrap();
    let (_, left) = cy.ask_as_you(LEAVES_ROUTE, Some(leave)).await;
    assert_eq!(
        serde_json::from_str::<Outcome>(&left).unwrap(),
        Outcome::Left
    );
    let cy_key = actor_of(&signing(2));
    let mut out = false;
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    while std::time::Instant::now() < by {
        out = ada.rail().standing_anywhere(&cy_key).is_none();
        if out {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(
        out,
        "cy's leave never reached ada's computer within the hang guard"
    );
    go.send(()).unwrap();
    // Opens the way to ada's relay once the reopened page says it reached house via cy's: an order, by reach.mjs's
    // file, not a clock; else at hang guard.
    let by = std::time::Instant::now() + timing::HANG_GUARD;
    while !reached.exists() && !phone.is_finished() && std::time::Instant::now() < by {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    gate.send_replace(true);
    let seen = phone.await.unwrap();
    eprintln!("the phone's run: {seen:#}");
    // The page's own lines (web/page/dial.js): each computer a read reached house through, and reads failed by one that
    // answered; split at `AGAIN`.
    let logs = seen["logs"].as_array().into_iter().flatten();
    let said: Vec<&str> = logs
        .filter_map(Value::as_str)
        .filter(|l| {
            [AGAIN, REACHED, FAILED]
                .iter()
                .any(|line| l.contains(*line))
        })
        .collect();
    let again = said.iter().position(|l| l.contains(AGAIN));
    let (before, after) = said.split_at(again.unwrap_or(said.len()));
    // The control: with the way to ada's relay shut, every first-visit read reached house through cy's computer, the
    // link's.
    let mut first = before.iter().filter(|l| l.contains(REACHED)).peekable();
    assert!(
        first.peek().is_some() && first.all(|l| l.ends_with(THE_LINK_S)),
        "a read of the first visit reached house through another computer than cy's: {before:?}\n{seen:#}"
    );
    assert_eq!(
        seen["first"]["status"], "You’re in house, as bo",
        "{seen:#}"
    );
    // Going on: opened once more, the page reached house through cy's
    // computer first, her computer failed the read, and the next was asked.
    assert!(
        after.len() > 2 && after[1].ends_with(THE_LINK_S) && after[2].contains(FAILED),
        "the page, opened once more, did not reach cy's computer first and go on from its failure: {after:?}\n{seen:#}"
    );
    let listed = &seen["listed"];
    assert_eq!(
        listed["status"], "You’re in house, as bo, through ada’s computer",
        "{seen:#}"
    );
    assert!(
        listed["lent"].as_array().is_some_and(|l| l
            .iter()
            .any(|b| b.as_str().is_some_and(|b| b == "House rules"))),
        "{seen:#}"
    );
    drop((ada, cy));
}

in_both_engines!(
    /// An app's entry is approved by the group's signer and carried, end to end (HOLDER_APPROVAL.md §3.D, §6). Planted:
    /// the signer's digest check removed.
    an_app_s_entry_is_approved_by_the_group_s_signer_and_carried
);
async fn an_app_s_entry_is_approved_by_the_group_s_signer_and_carried(engine: Engine) {
    let site = site();
    let relay = relay().await;
    let bo = signing(7);
    let dirs: Vec<_> = (0..2).map(|_| tempfile::tempdir().unwrap()).collect();
    let ada = node(dirs[0].path(), &relay, &bo).await;
    let folder = dirs[0].path().join("house");
    std::fs::create_dir(&folder).unwrap();
    keep_folder(&ada, &folder).await;
    let script = "window.save = async (what) => {
  const r = await fetch('svrngs/acts', { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ op: { kind: 'expense', amount_cents: 1, description: what } }) });
  return { status: r.status, said: await r.text() };
};
document.title = 'ready';
";
    let page = "<!doctype html><title></title><script type=module src=app.js></script>";
    let walled = "<!doctype html><meta http-equiv=Content-Security-Policy content=\"frame-src 'none'\"><title></title><script type=module src=app.js></script>";
    for (app, page) in [("Money", page), ("Notes", page), ("Walled", walled)] {
        carry(
            &folder,
            app,
            &[("index.html", page.into()), ("app.js", script.into())],
        );
        carried_at(&ada, app).await;
    }
    let args = json!({
        "site": site,
        "key": hex::encode(bo.to_bytes()),
        "token": token(&signing(1), &relay),
        "profile": dirs[1].path(),
        "apps": ["Money", "Notes", "Walled"],
    });
    let seen = drive(engine, "approve.mjs", args, None).await;
    eprintln!("the approval run: {seen:#}");
    let saved = |s: &Value| s["status"] == 200;
    let logs = seen["logs"].to_string();
    assert!(
        logs.contains("SIGN: adopted the approver") && seen["opened"]["cookies"] == 0,
        "the signer adopts the open's approver and deletes its cookie:\n{seen:#}"
    );
    for step in [
        &seen["opened"]["saved"],
        &seen["reloaded"],
        &seen["restarted"],
        &seen["again"]["saved"],
    ] {
        assert!(saved(step), "Money saves: {step}\n{seen:#}");
    }
    let again = &seen["again"];
    let refused = json!({ "opened": false, "error": "Open this app again from your group’s page to write in it." });
    assert_eq!(
        (again["newer"]["opened"].clone(), again["newKey"].clone()),
        (json!(true), json!(true)),
        "{seen:#}"
    );
    assert_eq!(
        again["older"], refused,
        "the first open, once a newer is adopted:\n{seen:#}"
    );
    assert_eq!(
        seen["another"]["as"], refused,
        "Money's open, asked from Notes:\n{seen:#}"
    );
    assert_eq!(
        seen["another"]["relabelled"], refused,
        "Money's open as Notes':\n{seen:#}"
    );
    assert_eq!(
        seen["replayed"], "Open this app again from your group’s page.",
        "{seen:#}"
    );
    let kept_out = &seen["walled"];
    let said = kept_out["said"].as_str().unwrap_or_default();
    assert!(
        kept_out["status"] == 403 && said.contains("may keep out your group’s signer"),
        "an app whose page keeps the signer out is told why (DESIGN §3, the known gap):\n{seen:#}"
    );

    let admitted = ada.rail().admission(NS).unwrap();
    let ops = svrngs_core::tests_support::wire_ops(&admitted);
    let money: Vec<_> = ops
        .iter()
        .filter(|o| o.payload.is_some() && o.person.as_str() == "bo")
        .collect();
    let held = ada
        .rail()
        .ops_missing_from_within(NS, &Default::default(), usize::MAX)
        .unwrap()
        .0;
    let approvers: BTreeSet<_> = held
        .iter()
        .filter_map(|o| o.kind.grant.as_ref())
        .inspect(|p| {
            assert!(
                p.op.is_some() && p.approval.is_some(),
                "every entry carried is approved: {p:?}"
            )
        })
        .filter_map(|p| p.approver.clone())
        .collect();
    assert_eq!(
        (money.len(), approvers.len()),
        (4, 2),
        "four entries count as bo's, under two opens' approvers: {money:#?}"
    );
}

in_chromium!(
    /// A font in the folder loads (EXTENSION_POINT.md §3, §7 G3): a `.woff2` beside the page, under the answers'
    /// policy. Planted: `font-src 'none'`.
    a_font_in_the_folder_loads
);
async fn a_font_in_the_folder_loads(engine: Engine) {
    let relay = relay().await;
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &signing(7)).await;
    let folder = dir.path().join("house");
    std::fs::create_dir(&folder).unwrap();
    keep_folder(&ada, &folder).await;
    let page = "<!doctype html><title>Lettered</title><link rel=stylesheet href=look.css>\
        <p style=\"font-family: Own\">O</p><script type=module src=probe.js></script>";
    let look = "@font-face { font-family: Own; src: url(own.woff2) format('woff2'); }";
    let probe = "document.fonts.load('16px Own', 'O').then(\
        (f) => f.map((x) => x.status).join() || 'none', (e) => `refused: ${e}`)\
        .then((said) => { document.body.textContent = said; document.title = 'tried'; });";
    // The font first, so the page is never listed before it is placed.
    std::fs::create_dir_all(folder.join("apps/Lettered")).unwrap();
    std::fs::write(
        folder.join("apps/Lettered/own.woff2"),
        include_bytes!("own.woff2"),
    )
    .unwrap();
    let files = [
        ("look.css", look.into()),
        ("probe.js", probe.into()),
        ("index.html", page.into()),
    ];
    carry(&folder, "Lettered", &files);
    let origin = carried_at(&ada, "Lettered").await;
    let seen = drive(
        engine,
        "carried.mjs",
        json!({ "url": origin, "title": "tried" }),
        None,
    )
    .await;
    assert_eq!(seen["said"], "loaded", "{seen:#}");
    drop(ada);
}
