// How long a thing took, as a reading, never a claim (the operator,
// 2026-11-30: a time under load is a warning at most), and how long a test
// waits for what it claims: crates/svrngs-node/tests/common/timing.rs's
// twin, one home for every driver, law and app test (docs/CHECKS.md,
// "Times are readings").
import { appendFileSync, mkdirSync } from 'node:fs';

// How long a test or driver waits for what it claims before it says it did
// not: a hang guard, far past anything load reaches (the slowest passing
// waits seen are tens of seconds at a load of 35), never the claim. A
// law's whole test is cut at twice it by run.mjs's test timeout, so a
// stuck wait is named before its test is cut.
export const HANG_GUARD_MS = 120_000;

const KEPT = new URL('../../target/timings/', import.meta.url);

/**
 * The `TIMING` line for `what` (one word, `-` joined) in `test`, which
 * took `ms`, against the product's `barMs` when it has one: said on stdout
 * and appended to target/timings/<step>.txt. Over its bar it says WARNING;
 * it never fails.
 * @param {string} test
 * @param {string} what
 * @param {number} ms
 * @param {number} [barMs]
 */
export function timing(test, what, ms, barMs) {
  let line = `TIMING ${test.replaceAll(' ', '_')} ${what} ${(ms / 1000).toFixed(3)}s`;
  if (barMs !== undefined) {
    line += ` (line ${(barMs / 1000).toFixed(3)}s)`;
    if (ms > barMs) line += ' WARNING over its line';
  }
  console.log(line);
  try {
    mkdirSync(KEPT, { recursive: true });
    appendFileSync(new URL(`${process.env.SVRNGS_STEP ?? 'tests'}.txt`, KEPT), `${line}\n`);
  } catch (error) {
    // A reading that cannot be kept is said and dropped: it judges nothing.
    console.error(`TIMING not kept: ${error.message}`);
  }
}

const UNJUDGED = new URL('../../target/could-not-judge/', import.meta.url);

/**
 * A claim a test could not judge, `why`, said the one way scripts/check.sh
 * `step` reads it (crates/svrngs-node/tests/common/unjudged.rs's twin): on
 * stderr, and appended to target/could-not-judge/<step>.step. A step that
 * exits 0 with that file non-empty is said could-not-judge, never a pass.
 * @param {string} why
 */
export function unjudged(why) {
  console.error(`could-not-judge: ${why}`);
  mkdirSync(UNJUDGED, { recursive: true });
  appendFileSync(new URL(`${process.env.SVRNGS_STEP ?? 'tests'}.step`, UNJUDGED), `${why}\n`);
}
