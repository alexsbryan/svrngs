//! How long a thing took, as a reading, never a claim (operator, 2026-11-30): a TIMING line on stdout and in
//! target/timings/<step>.txt.

#![allow(dead_code, reason = "each test binary uses only some of these")]

use std::io::Write;
use std::path::Path;
use std::time::Duration;

/// A hang guard, far past anything load reaches, never the claim; a product interval that bounds the claim (a round's
/// 60 s) is waited under by name.
pub const HANG_GUARD: Duration = Duration::from_secs(120);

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
