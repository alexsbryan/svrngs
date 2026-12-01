//! The one place a test asserts that a browser decodes a lent film: plays
//! it, plays again after each seek, and plays again once its worker was
//! stopped, in each engine (scripts/check.sh `playback`; demo/runs/flakes/
//! 2026-11-12). Every other test asserts what it owns of a film, its bytes
//! through the lend's worker (main.rs `film_answered`), which do not vary
//! with the host's load or its media stack; a decoder's stall under load
//! is said here alone. Run as a step of its own: `browser` skips
//! `playback::`, `playback` runs only it.
//!
//! The claim is that each play and seek plays again and on, within
//! runtime.mjs's hang guard; how long each took is a `TIMING` reading
//! against its old bar (the operator's ruling, 2026-11-30: no test fails on
//! a time load can move), Demo A's 5 s for a seek.

use super::*;

/// Demo A's seek bar, the line a seek's time is read against: a person
/// scrubbing waits about this long for the film to play again.
const SEEK_LINE: Duration = Duration::from_secs(5);

/// The wait each play had before the hang guard (runtime.mjs's `PLAYED`
/// once), the line a play's time is read against.
const PLAY_LINE: Duration = Duration::from_secs(15);

in_both_engines!(
    /// A lent film plays under its worker (u4-6, u5-2; the runtime test's
    /// playing, moved here from main.rs, whose test now holds its bytes):
    /// ada's computer lends a page and a film, an H.264 mp4 from upstream's
    /// Range origin, and the phone, holding bo's key, opens it from its list
    /// range from ada's door. The film plays, and seeks three times, each
    /// playing again (`seeks_judged`; its time a reading against Demo A's
    /// 5 s) and each, as every play, playing on two seconds past where it
    /// started, not ended: more film than a seek's first part holds, so one
    /// that played that part and ended there is a miss (page.mjs `play`).
    /// The browser stops the worker before the third and the film plays on:
    /// Chromium stops it through DevTools, the page left playing, its worker
    /// running again and its endpoint opened again (`stopped_and_ran_again`);
    /// WebKit, whose worker Playwright cannot reach, is closed and opened
    /// again on its profile, and the film plays again at the lend's address.
    /// Every range the `<video>` asks reaches ada's door as a part of at
    /// most 2 MiB, naming bo's key. Chromium asks `bytes=N-`. WebKit asks
    /// by its media stack: on Linux (GStreamer) no range for the film's
    /// start, then `bytes=N-` at each seek, and it takes the end of an
    /// answer as the end of the film, so an answer that stopped at a part's
    /// end ended the film a quarter second after a seek; on a Mac or a
    /// phone (AVFoundation) `bytes=N-<the end>`, which it read through
    /// before it asked for a seek's bytes when it was answered whole
    /// (ralph/REVIEW_FINDINGS.md #53). Planted: a `<video>`'s closed range
    /// to the end answered whole (b6ea0ab's); the film's ranges answered
    /// 200 whole, so no seek plays again in time; an open range answered
    /// as its first part alone, so WebKit's film ends after each seek and
    /// Chromium's asks again.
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

    // The first play, the play again after the browser was opened again
    // (WebKit's), each a `play` that answers its ms within the hang guard;
    // the seeks, each playing again (`seeks_judged`); and each of them
    // playing on (`on`). How long each took is a reading.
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
