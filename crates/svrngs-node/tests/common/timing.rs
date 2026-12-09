//! How long a thing took, as a reading, never a claim (operator, 2026-11-30): a TIMING line on stdout and in
//! target/timings/<step>.txt.

#![allow(dead_code, reason = "each test binary uses only some of these")]
#![allow(clippy::disallowed_methods, reason = "a hang guard reads the clock")]

use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

/// A hang guard, far past anything load reaches, never the claim; a product interval that bounds the claim (a round's
/// 60 s) is waited under by name.
pub const HANG_GUARD: Duration = Duration::from_secs(120);

/// How often a wait looks again: short, so it ends soon after what it waits for.
pub const LOOK_EVERY: Duration = Duration::from_millis(200);

/// How often a wait says what it last saw, so a slow run shows its progress.
const SAY_EVERY: Duration = Duration::from_secs(5);

/// `look` again until it is `Ok`, bounded by [`HANG_GUARD`] alone; its last `Err` is said as it waits and in the panic.
pub async fn until<T, S, F>(what: &str, mut look: impl FnMut() -> F) -> T
where
    S: Display,
    F: std::future::Future<Output = Result<T, S>>,
{
    let began = tokio::time::Instant::now();
    let mut said = began;
    loop {
        let seen = match look().await {
            Ok(done) => return done,
            Err(seen) => seen,
        };
        if waiting(what, began.elapsed(), said.elapsed(), &seen) {
            said = tokio::time::Instant::now();
        }
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

/// [`until`] for a test with no runtime: `look` on this thread.
pub fn until_sync<T, S: Display>(what: &str, mut look: impl FnMut() -> Result<T, S>) -> T {
    let began = std::time::Instant::now();
    let mut said = began;
    loop {
        let seen = match look() {
            Ok(done) => return done,
            Err(seen) => seen,
        };
        if waiting(what, began.elapsed(), said.elapsed(), &seen) {
            said = std::time::Instant::now();
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// A wait after a look that missed: a panic past the guard, else a WAIT line every [`SAY_EVERY`] (whether it said one).
fn waiting(what: &str, waited: Duration, since_said: Duration, seen: &dyn Display) -> bool {
    let secs = waited.as_secs_f64();
    assert!(
        waited < HANG_GUARD,
        "{what}: not within the hang guard ({secs:.0}s); last seen:\n{seen}"
    );
    let saying = since_said >= SAY_EVERY;
    if saying {
        let current = std::thread::current();
        let test = current.name().unwrap_or("unnamed");
        println!("WAIT {test} {what} {secs:.0}s; last seen:\n{seen}");
    }
    saying
}

/// The `TIMING` line for `what`, which took `took`, against the product's `bar` if any, for a scoreboard. Over its bar
/// it says WARNING; it never fails.
pub fn timing(what: &str, took: Duration, bar: Option<Duration>) {
    let current = std::thread::current();
    let test = current.name().unwrap_or("unnamed");
    let mut line = format!("TIMING {test} {what} {:.3}s", took.as_secs_f64());
    if let Some(bar) = bar {
        line += &format!(" (line {:.3}s)", bar.as_secs_f64());
        if took > bar {
            line += " WARNING over its line";
        }
    }
    println!("{line}");
    let step = std::env::var("SVRNGS_STEP").unwrap_or_else(|_| "tests".into());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/timings");
    // A reading that cannot be kept is said and dropped: it judges nothing.
    let kept = std::fs::create_dir_all(&dir).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(format!("{step}.txt")))?
            .write_all(format!("{line}\n").as_bytes())
    });
    if let Err(e) = kept {
        eprintln!("TIMING not kept in {}: {e}", dir.display());
    }
}
