//! How long a thing took, as a reading, never a claim (the operator's
//! ruling, 2026-11-30: a time under load is a warning at most). A test
//! asserts that the thing happened, inside [`HANG_GUARD`], and says how
//! long it took here, the one way: a line
//!
//! ```text
//! TIMING <test> <what> <seconds>s (line <bar>s)[ WARNING over its line]
//! ```
//!
//! on stdout, and the same line appended to
//! `target/timings/<step>.txt`, `<step>` the `SVRNGS_STEP` scripts/check.sh
//! runs it under ("tests" otherwise), where a scoreboard reads it across
//! runs. `(line …)` is the product's own bar when it has one; over it the
//! line says WARNING and nothing fails. web/tests/timing.mjs is the same
//! for JavaScript.
//!
//! One copy for every test binary: each includes this file by `#[path]`,
//! as common/unjudged.rs, so not every binary uses every item.

#![allow(dead_code, reason = "each test binary uses only some of these")]

use std::io::Write;
use std::path::Path;
use std::time::Duration;

/// How long a test waits for what it claims will happen before it says it
/// did not: a hang guard, far past anything load reaches (the slowest
/// passing waits seen are tens of seconds at a load of 35), never the
/// claim. A product interval that bounds the claim (a round's 60 s) is
/// waited under instead, by name, where it is.
pub const HANG_GUARD: Duration = Duration::from_secs(120);

/// The `TIMING` line for `what` (one word, `-` joined), which took `took`
/// in the running test, against the product's `bar` when it has one: said
/// on stdout and kept where a scoreboard reads it. Over its bar, it says
/// WARNING; it never fails.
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
