//! House access demo 1 (HOUSE_ACCESS_RIGOR.md §1): Sam lends nginx serving a film, sets allowances on its page; Kim's
//! computers stream it.

use std::time::Duration;

use serde_json::{json, Value};

use crate::harness::Engine;
use crate::people::{Browsers, Person, Scene};

const DRIVER: &str = "crates/svrngs/tests/scenes/hold.mjs";
const HOUSE: &str = "House";
const PAGE: &str = "#lent.lend";
const GB: u64 = 1_000_000_000;
/// The most an answer ended at its limit may lose on the way: the borrower's svrngs drops what it still held (DESIGN §3).
const TAIL: u64 = 1 << 20;

/// The allowance typed on the page, in GB: the demo's 10 GB, or `SCENES_MEDIA_GB`'s, for a quick run.
fn allowed_gb() -> u64 {
    std::env::var("SCENES_MEDIA_GB")
        .ok()
        .and_then(|g| g.parse().ok())
        .unwrap_or(10)
}

async fn steps(browsers: &mut Browsers, who: &str, steps: Value) -> Value {
    let got = browsers
        .tell(json!({ "do": "steps", "who": who, "steps": steps }))
        .await;
    assert_ne!(got["failed"], true, "{who}'s browser: {got:#}");
    got
}

/// Sam's meter for the film in `period`, read from usage.sqlite: each balance's charge and open holds, by charge;
/// unread fails the run.
fn meter(sam: &Person, period: u32) -> Vec<(u64, u64)> {
    let db = sam.home.join(".svrngs/usage.sqlite");
    let sql = format!("SELECT sum(coalesce(actual, maximum)), sum(actual IS NULL) FROM holds WHERE account LIKE 'film/%/http-body-out/{period}' GROUP BY account ORDER BY 1");
    // Read with the library svrngs itself links: the gate image has no `sqlite3` program (CI run 50260085162).
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let read = || {
        let db = rusqlite::Connection::open_with_flags(&db, flags)?;
        let mut rows = db.prepare(&sql)?;
        let read = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        read.collect::<rusqlite::Result<Vec<_>>>()
    };
    // An open while Sam's svrngs writes is refused at once, with no wait (CI run 50430398958): read again.
    let mut got = read();
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        if got.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
        got = read();
    }
    got.expect("Sam's meter read")
}

/// The film's address through `who`'s computer, once it lists Sam's lend.
async fn film(who: &Person, house: &str) -> String {
    format!(
        "{}/film.bin",
        who.lent_by(house, "Sam", "film")
            .await
            .trim_end_matches('/')
    )
}

/// `who`'s ask after Sam's restart: `away` while their computer redials is retried, nothing else.
async fn after_restart(who: &Person, url: &str, most: u64) -> (u16, Option<String>, u64) {
    for _ in 0..crate::people::tries(Duration::from_millis(500)) {
        let got = who.on_lend_stream(url, most).await;
        if got.1.as_deref() != Some("away") {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("{} reached no answer after Sam's restart", who.name);
}

scene!(media);
async fn media(engine: Engine) {
    let scene = Scene::new("media", engine).await;
    if let Some(why) = crate::podman::unavailable() {
        return scene.never_ran(&why);
    }
    let (gb, mut report) = (
        allowed_gb(),
        json!({ "scene": "house-access-media", "bars": {} }),
    );
    let total = (gb + gb / 5 + 1) * GB;
    // The film: past each allowance, sparse on disk; nginx serves it as any file.
    let shelf = scene.scratch("shelf");
    std::fs::create_dir_all(&shelf).unwrap();
    std::fs::File::create(shelf.join("film.bin"))
        .unwrap()
        .set_len(total)
        .unwrap();
    // One Find apps here offers, so Sam finds it on his home page.
    let port = crate::people::offered_port().to_string();
    let name = format!("svrngs-media-{port}");
    let ran = crate::podman::podman()
        .args([
            "run",
            "-d",
            "--rm",
            "--name",
            &name,
            "-p",
            &format!("127.0.0.1:{port}:80"),
        ])
        .arg("-v")
        .arg(format!("{}:/usr/share/nginx/html:ro", shelf.display()))
        .arg("docker.io/library/nginx:1.29-alpine")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "nginx: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let up = format!("http://127.0.0.1:{port}/film.bin");
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        if http.head(&up).send().await.is_ok_and(|r| r.status() == 200) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    let mut browsers = Browsers::driven(DRIVER, engine, &[("sam", engine), ("bo", engine)]).await;
    let (sam, house) = scene.founds("Sam", HOUSE).await;
    let invite = sam.invites(&house).await;
    let kim = scene.joins("Kim", &invite, HOUSE).await;
    let device = kim
        .on_home_page("/link", &json!({ "group": house, "device": true }))
        .await;
    let device = device["client"]
        .as_str()
        .expect("Kim's device link")
        .to_string();
    let laptop = scene.start("KimLaptop", &["join", &device]).await;
    laptop.group_named(HOUSE).await;
    let bo = scene.joins("Bo", &invite, HOUSE).await;
    // A blank share on Sam's home page, each person's GB of the door's count picked in its review.
    let row = format!("#running li:has-text('localhost:{port}')");
    let field = |name: &str| format!("{row} [name=\"{name}\"]");
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=share", sam.home_page()) },
        { "click": "Find apps here", "until": "Running here", "within": 60_000 },
        { "fill": "#share-source", "value": format!(":{port}") },
        { "unfold": format!("{row} details") },
        { "fill": field("name"), "value": "film" },
        { "fill": field("kind"), "value": "nginx" },
        { "check": format!("{row} label:has-text(\"{HOUSE}\") input") },
        { "pick": "^Review", "at": row, "until": "GB per person", "within": 60_000 },
        { "fill": field("allowance GB"), "value": gb.to_string() },
        { "shot": "media-allowance-set", "say": "Sam lends the film server to House from his home page, each person an allowance of its bytes.", "at": row },
        // An amount typed lets the review go: the next press reads it back, then the yes (GIVE_BUT_BOUNDED D).
        { "pick": "^Review", "at": row, "until": format!("{gb} GB each, until "), "within": 60_000 },
        { "shot": "media-review", "say": "The review reads it back in one sentence: how many at a time, how much each, and until when.", "at": format!("{row} >> text=/{gb} GB each, until/") },
        { "click": "Yes, lend it", "at": row, "until": format!("Lent to {HOUSE}\\."), "within": 60_000 },
    ])).await;
    let lend_file = sam.home.join(".svrngs/lends/film.json");
    let set = || {
        let read: Value =
            serde_json::from_str(&std::fs::read_to_string(&lend_file).unwrap_or_default())
                .unwrap_or_default();
        read["allowances"][0]["per_person"] == gb * GB
    };
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        if set() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(
        set(),
        "the page's allowance reached the lend: {}",
        std::fs::read_to_string(&lend_file).unwrap_or_default()
    );

    // Kim's two computers at once, each to its end: together the allowance, to its last byte.
    let (on_kim, on_laptop) = (film(&kim, &house).await, film(&laptop, &house).await);
    let began = std::time::Instant::now();
    let (one, two) = tokio::join!(
        kim.on_lend_stream(&on_kim, u64::MAX),
        laptop.on_lend_stream(&on_laptop, u64::MAX)
    );
    let secs = began.elapsed().as_secs_f64();
    eprintln!("media: Kim {one:?} and {two:?} in {secs:.1} s");
    // Never more than the amount; less only by what an answer ended at its limit loses on the way (`TAIL`).
    let whole = |got: u64| got <= gb * GB && gb * GB - got <= TAIL;
    assert!(
        whole(one.2 + two.2),
        "Kim's computers together: {one:?} {two:?}"
    );
    assert!(one.2 > 0 && two.2 > 0, "both streams ran: {one:?} {two:?}");
    for (who, url) in [(&kim, &on_kim), (&laptop, &on_laptop)] {
        let again = who.on_lend_stream(url, u64::MAX).await;
        assert_eq!(
            again,
            (429, Some("limit".into()), 0),
            "{}'s next ask",
            who.name
        );
    }
    let (on_bo, began) = (film(&bo, &house).await, std::time::Instant::now());
    let got = bo.on_lend_stream(&on_bo, u64::MAX).await;
    assert!(got.0 == 200 && whole(got.2), "Bo's own allowance: {got:?}");
    let bo_secs = began.elapsed().as_secs_f64();
    // The meter: one balance each, Kim's two streams together and Bo's, each the whole amount, none held open.
    let kept = meter(&sam, 0);
    let received = [one.2 + two.2, got.2];
    eprintln!("media: Sam's meter {kept:?}, received {received:?}");
    assert_eq!(
        kept,
        vec![(gb * GB, 0); 2],
        "Sam's meter, each person's whole amount: received {received:?}"
    );
    // What each side is shown of it: Sam who used how much, Bo that his is used and whose it is to start again.
    let used_up = format!("text=/You.ve used the {gb} GB Sam gives each person/");
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=computer&lend=film", sam.home_page()) },
        { "see": format!("{PAGE} >> text=/{gb} of {gb} GB/"), "within": 60_000 },
        { "shot": "media-used", "say": "Sam's page for the lend says who has used how much.", "at": format!("{PAGE} >> text=/{gb} of {gb} GB/"), "block": "end" },
    ])).await;
    steps(&mut browsers, "bo", json!([
        { "goto": bo.group_page(&house) },
        { "see": used_up, "within": 60_000 },
        { "shot": "media-used-up", "say": "Bo has used all of his, and can copy a message asking Sam to start it again." },
    ])).await;
    report["bars"]["two_devices"] = json!({ "verdict": "passed", "kim": [one.2, two.2], "bo": got.2, "seconds": [secs, bo_secs], "meter": kept });

    // Sam's computer restarts: Kim is still refused, her balance kept.
    let sam = scene.again(sam, &[]).await;
    let refused = after_restart(&kim, &on_kim, u64::MAX).await;
    assert_eq!(
        refused,
        (429, Some("limit".into()), 0),
        "Kim after Sam's restart"
    );

    // Start everyone again, on the same page: Kim's next ask streams anew.
    steps(&mut browsers, "sam", json!([
        { "goto": format!("{}?view=computer&lend=film", sam.home_page()) },
        { "click": "Start everyone again", "at": PAGE },
        { "shot": "media-started-again", "say": "Sam starts everyone's allowance again.", "at": PAGE },
    ])).await;
    let mut anew = (0, None, 0);
    for _ in 0..crate::people::tries(Duration::from_millis(250)) {
        anew = after_restart(&laptop, &on_laptop, 1_000_000).await;
        if anew.0 == 200 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert_eq!(
        (anew.0, anew.2 >= 1_000_000),
        (200, true),
        "Kim after Start everyone again: {anew:?}"
    );
    report["bars"]["restart_and_reset"] = json!({ "verdict": "passed", "after_restart": refused.0, "after_reset": anew.0, "meter_after_reset": meter(&sam, 1) });
    std::fs::write(
        scene.scratch("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    // For the release's picture alone (pictures.sh `amount`): Bo plays part of his new amount and sees what is left.
    if std::env::var_os("SVRNGS_PICTURES").is_some() {
        let part = bo.on_lend_stream(&on_bo, gb * GB * 38 / 100).await;
        assert_eq!(part.0, 200, "Bo's part of his new amount: {part:?}");
        steps(&mut browsers, "bo", json!([
            { "goto": bo.group_page(&house) },
            { "see": format!("text=/You have [0-9.]+ of {gb} GB left/"), "within": 60_000 },
            { "shot": "media-left", "say": "After Sam starts everyone again, Bo's page says how much he has left." },
        ])).await;
    }
    let _ = crate::podman::podman().args(["stop", &name]).output();
    eprintln!("media: passed: {report}");
}
