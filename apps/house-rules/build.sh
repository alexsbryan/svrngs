#!/usr/bin/env bash
# build.sh — canon-core and the door's reader (apps/house-rules/reader) to plain
# JavaScript, for House rules (row canon-spike;
# svrn-docs rings/current/CANON_IN_SVRNGS.md §3, WHAT_RUNS_AS_YOU.md §6).
#
#   apps/house-rules/build.sh            build, then prove: canon's fixtures replayed
#                                  by canon-cli, the wasm and the JavaScript,
#                                  and the door's reader's cases answered alike
#   apps/house-rules/build.sh --measure  also time a house of 300 acts
#   apps/house-rules/build.sh --vendor   also copy the proven build into
#                                  apps/house-rules/vendor/ and pin its sha256s
#   apps/house-rules/build.sh --check    only hold the wrapper to rustfmt and clippy
#                                  (scripts/check.sh `canon's page`)
#
# canon is read from a checkout ($CANON, else ~/dev/canon, as scripts/ports.py
# reads commonwealth-ai's), or, where it has no pinned commit, from canon's
# public repository, fetched once into target/canon/git: by `git archive` of
# the pinned commit alone, so a working tree never reaches the build. The
# svrngs workspace never builds any of this: apps/house-rules/build/ is a
# workspace of its own, which the gate's `canon's page` step checks.
#
# Needs Rust 1.95.0 with wasm32-unknown-unknown (canon's rust-toolchain.toml),
# binaryen 133 (wasm-opt, wasm2js) and node, but for --check only Rust. Each
# is checked, not assumed.
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$PWD

# canon release 0.8.0 and 47 commits after its tag v0.8.0: the commit octavia
# pins, which the door's reader of a house's approvals names
# (apps/house-rules/reader/Cargo.toml), so the page and the door read one canon
# (the operator, 2026-12-17: "no reason to stay fixed on an old canon
# version"). It counts a rule as a share of whoever holds a scope when each
# proposal is written, each person once, by their latest word.
PIN=78ded060714dea982860fcfb13d7efcc3db2c6d0
BINARYEN=133
CANON="${CANON:-$HOME/dev/canon}"
REPO=https://github.com/alexsbryan/canon.git
OUT="$ROOT/target/canon"
VENDOR="$ROOT/apps/house-rules/vendor"

MEASURE="" DO_VENDOR="" CHECK=""
for a in "$@"; do
  case "$a" in
    --measure) MEASURE=1 ;;
    --vendor) DO_VENDOR=1 ;;
    --check) CHECK=1 ;;
    *) echo "build.sh: unknown argument $a (only --measure, --vendor, --check)" >&2; exit 2 ;;
  esac
done

# What is missing: in a gate step (--check, SVRNGS_STEP), that step's
# never-ran, the gate's word for an absence (scripts/check.sh); else exit 3.
absent() {
  if [ -n "$CHECK" ] && [ -n "${SVRNGS_STEP:-}" ]; then
    mkdir -p "$ROOT/target/never-ran" && echo "$1" >"$ROOT/target/never-ran/$SVRNGS_STEP.step" && exit 0
  fi
  echo "build.sh: $1" >&2; exit 3
}
need() { command -v "$1" >/dev/null || absent "$1 is not on PATH — $2"; }
if [ -z "$CHECK" ]; then
  need wasm2js "brew install binaryen (version $BINARYEN)"
  need wasm-opt "brew install binaryen (version $BINARYEN)"
  need node "install node 24 or later"
  for t in wasm2js wasm-opt; do
    v=$($t --version | awk '{print $3}')
    [ "$v" = "$BINARYEN" ] || { echo "build.sh: $t is version $v, the build pins $BINARYEN" >&2; exit 3; }
  done
fi
rustup target list --installed --toolchain 1.95.0 2>/dev/null | grep -q '^wasm32-unknown-unknown$' \
  || absent "Rust 1.95.0 has no wasm32-unknown-unknown: run  rustup target add wasm32-unknown-unknown --toolchain 1.95.0"

if [ "$(cat "$OUT/src/.commit" 2>/dev/null)" != "$PIN" ]; then
  if ! git -C "$CANON" cat-file -e "$PIN^{commit}" 2>/dev/null; then
    CANON="$OUT/git"
    git -C "$CANON" cat-file -e "$PIN^{commit}" 2>/dev/null || { git init -q --bare "$CANON" && git -C "$CANON" fetch -q --depth 1 "$REPO" "$PIN"; } \
      || absent "no canon checkout here has $PIN (canon 0.8.0 and on, the reader's pin), and $REPO did not give it: set CANON to a canon checkout that has it"
  fi
  echo "canon at $PIN, from $CANON"
  rm -rf "$OUT/src" && mkdir -p "$OUT/src"
  git -C "$CANON" archive "$PIN" | tar -x -C "$OUT/src"
  echo "$PIN" >"$OUT/src/.commit"
fi

echo "the wrapper, for wasm32-unknown-unknown (release), held to rustfmt and clippy…"
(
  cd apps/house-rules/build
  export CARGO_TARGET_DIR="$OUT/cargo"
  cargo fmt --check
  cargo clippy --quiet --locked --target wasm32-unknown-unknown --all-targets -- -D warnings
  [ -n "$CHECK" ] || cargo build --quiet --locked --release --target wasm32-unknown-unknown
)
[ -z "$CHECK" ] || { echo "the wrapper holds to rustfmt and clippy against canon at $PIN"; exit 0; }
WASM="$OUT/cargo/wasm32-unknown-unknown/release/canon_page.wasm"

# wasm2js reads MVP wasm, and Rust 1.95 writes bulk memory, sign extension
# and saturating float-to-int for this target: refused as written (755
# validator errors, svrn-docs rings/demo/runs/canon/2026-10-16/MEASURE.md). wasm-opt lowers
# the three first, then wasm2js translates.
echo "through wasm-opt's lowerings and wasm2js -O…"
wasm-opt "$WASM" --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int \
  --enable-mutable-globals --enable-multivalue --enable-reference-types \
  --llvm-memory-copy-fill-lowering --signext-lowering --llvm-nontrapping-fptoint-lowering \
  -o "$OUT/lowered.wasm"
wasm-opt "$OUT/lowered.wasm" --mvp-features -o /dev/null 2>/dev/null
wasm2js -O "$OUT/lowered.wasm" -o "$OUT/canon.js"
if grep -q 'WebAssembly\|eval(\|new Function' "$OUT/canon.js"; then
  echo "build.sh: canon.js names WebAssembly or eval; a carried page could not run it" >&2; exit 1
fi

echo "canon-cli at the same commit, canon's own governance bar there, and canon-core's tests, its share rule's among them…"
(
  cd "$OUT/src"
  export CARGO_TARGET_DIR="$OUT/cli"
  cargo build --quiet --locked --release -p canon-cli
  cargo test --quiet --locked --release -p canon-cli --test governance_bar -- --nocapture
  cargo test --quiet --locked --release -p canon-core
)

echo "the proof: every fixture replayed by canon-cli, the wasm and the JavaScript…"
node apps/house-rules/build/prove.mjs "$OUT/cli/release/canon" "$OUT/src" "$WASM" "$OUT/canon.js"
echo "and the door's reading: every case in apps/house-rules/reader/cases.json, answered by the wasm and the JavaScript as the door's build answers it…"
cargo test --quiet --locked -p house-rules-reader --test cases
node apps/house-rules/room.test.mjs --wasm "$WASM" --js "$OUT/canon.js"

size() { printf "%-16s %9d bytes, gzip -9 %8d\n" "$1" "$(wc -c <"$2")" "$(gzip -9c "$2" | wc -c)"; }
size "wasm" "$WASM"
size "JavaScript" "$OUT/canon.js"

if [ -n "$MEASURE" ]; then
  (cd apps/house-rules/build && CARGO_TARGET_DIR="$OUT/slim" \
    cargo build --quiet --locked --release --target wasm32-unknown-unknown --no-default-features)
  SLIM="$OUT/slim/wasm32-unknown-unknown/release/canon_page.wasm"
  wasm-opt "$SLIM" --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int \
    --enable-mutable-globals --enable-multivalue --enable-reference-types \
    --llvm-memory-copy-fill-lowering --signext-lowering --llvm-nontrapping-fptoint-lowering \
    -o "$OUT/slim.wasm"
  wasm2js -O "$OUT/slim.wasm" -o "$OUT/slim.js"
  size "wasm, no replay" "$SLIM"
  size "JS, no replay" "$OUT/slim.js"
  node apps/house-rules/build/house.mjs "$WASM" "$OUT/canon.js" "$OUT/house.jsonl"
  now=$(( $(tail -1 "$OUT/house.jsonl" | sed 's/.*"ts_unix":\([0-9]*\).*/\1/') + 3 * 86400 ))
  (cd apps/house-rules/build && CARGO_TARGET_DIR="$OUT/cargo" \
    cargo run --quiet --locked --release --example time -- "$OUT/house.jsonl" "$now")
fi

if [ -n "$DO_VENDOR" ]; then
  mkdir -p "$VENDOR"
  cp "$OUT/canon.js" "$VENDOR/canon.js"
  cp apps/house-rules/build/call.mjs "$VENDOR/call.mjs"
  cp "$OUT/src/LICENSE" "$VENDOR/LICENSE"
  echo "vendored into apps/house-rules/vendor/; pin these in its README.md:"
  (cd "$VENDOR" && shasum -a 256 canon.js call.mjs LICENSE)
fi
