//! The one place a test asserts a browser decodes a lent film (check.sh `playback`); times are `TIMING` readings, never
//! verdicts (operator, 2026-11-30).

use super::*;

/// Demo A's seek bar, the line a seek's time is read against: a person
/// scrubbing waits about this long for the film to play again.
const SEEK_LINE: Duration = Duration::from_secs(5);

/// The wait each play had before the hang guard (runtime.mjs's `PLAYED`
/// once), the line a play's time is read against.
const PLAY_LINE: Duration = Duration::from_secs(15);

in_both_engines!(
    /// A lent film plays and seeks under its worker in both engines, each range at most 2 MiB naming bo's key
    /// (REVIEW_FINDINGS.md #53). Planted: 200 whole.
    a_lent_film_plays_and_seeks_under_its_worker
);
async fn a_lent_film_plays_and_seeks_under_its_worker(engine: Engine) {
    let site = site();
    let relay = relay().await;
    let bo = signing(7);
    let dir = tempfile::tempdir().unwrap();
    let ada = node(dir.path(), &relay, &bo).await;

    let mp4 = dir.path().join("title.mp4");
    let size = film(&mp4);
    let (film_origin, film_heads) = origins::kept_range_origin(mp4, size).await;
    let html = "<!doctype html><title>a page</title>\
                <video src=\"title.mp4\" playsinline preload=\"auto\"></video>";
    let page = one_origin(page_origin(html).await, film_origin).await;
    lend(dir.path(), "page", page.port());

    let seen = drive(
        engine,
        "runtime.mjs",
        json!({
            "site": site,
            "key": hex::encode(bo.to_bytes()),
            "token": token(&signing(1), &relay),
            "open": "page",
            "seeks": [40.0, 20.0, 52.0],
        }),
        None,
    )
    .await;
    let mut shown = seen.clone();
    shown["logs"] = json!(format!(
        "{} lines",
        seen["logs"].as_array().map_or(0, Vec::len)
    ));
    shown["trace"] = json!(format!(
        "{} lines",
        seen["trace"].as_str().map_or(0, |t| t.lines().count())
    ));
    eprintln!("the film's run: {shown}");
    assert!(at_origin(&seen["opened"], &label(1, "page")), "{shown:#}");

    // The first play, the replay after reopening (WebKit), and each seek must play again and on within the hang guard;
    // how long each took is a reading.
    let mut plays = vec![("first", &seen["first"])];
    if matches!(engine, Engine::Webkit) {
        assert_eq!(seen["reopened"], seen["opened"], "{shown:#}");
        plays.push(("once the browser was opened again", &seen["replayed"]));
    }
    let seeks = seen["seeks"].as_array().cloned().unwrap_or_default();
    assert_eq!(seeks.len(), 3, "{shown:#}");
    let mut missed: Vec<String> = (plays.iter())
        .filter(|(_, p)| !p["ms"].is_u64())
        .map(|(when, p)| format!("the play {when}: {p}"))
        .collect();
    // Each play and each seek played on, two seconds past where it started.
    let stopped = (plays.iter().map(|(_, p)| *p).chain(&seeks)).filter(|p| !p["on"].is_number());
    missed.extend(stopped.map(|p| format!("a film that did not play on: {p}")));
    if let Err(seeks) = seeks_judged(&seeks) {
        missed.push(format!("the seeks that never played again {seeks}"));
    }
    let took = |p: &Value| p["ms"].as_u64().map(Duration::from_millis);
    for (when, play) in [
        ("play-first", plays[0].1),
        ("play-reopened", &seen["replayed"]),
    ] {
        if let Some(ms) = took(play) {
            timing::timing(when, ms, Some(PLAY_LINE));
        }
    }
    for (i, seek) in seeks.iter().enumerate() {
        if let Some(ms) = took(seek) {
            timing::timing(&format!("seek-{}", i + 1), ms, Some(SEEK_LINE));
        }
    }
    assert!(
        missed.is_empty(),
        "the film must play, and play again after each seek, within the hang guard; missed \
         {}:\n{seen:#}",
        missed.join("; ")
    );
    if matches!(engine, Engine::Chromium) {
        stopped_and_ran_again(&seen, &shown);
    }

    // What the `<video>` asked, as ada's door passed it on.
    assert!(
        film_heads
            .lock()
            .unwrap()
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("\r\nrange: bytes=")),
        "the film's ranges must reach its service:\n{:#?}",
        film_heads.lock().unwrap()
    );
    let film_keys = keys(&film_heads);
    assert!(
        film_keys.iter().all(|k| *k == actor_of(&bo)),
        "ada's door must name bo's key: {film_keys:?}"
    );
    let asked = ranges(&film_heads);
    let long: Vec<&(u64, Option<u64>)> = asked
        .iter()
        .filter(|(from, to)| to.is_none_or(|to| to + 1 - from > 2 * MIB))
        .collect();
    assert!(
        long.is_empty(),
        "the film's ranges must reach its door as parts of at most 2 MiB, of {size} bytes; \
         these ran on (from, to): {long:?}\nall: {asked:?}"
    );
    drop(ada);
}
