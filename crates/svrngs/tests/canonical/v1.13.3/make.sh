#!/bin/sh
# How the canonical group was made (docs/CHECKS.md, "The canonical group
# gate"), kept to read and to make it again: v1.13.3's own svrngs, built
# from its tag by last-release.sh, makes Ana's, Bo's and Cy's computers,
# their groups and the lends MANIFEST.tsv lists (canonical/walk.rs `make`),
# writes each home here but for what svrngs makes again each start, then
# takes the fixture again as a run does, at another relay, and plays a
# round on it; SHA256SUMS is written last, over every file here. A gate
# never runs this: the fixture is made once and never edited, and a run
# that finds a sum changed fails. Remaking it is a decision, not a fix.
#
#   sh crates/svrngs/tests/canonical/v1.13.3/make.sh
set -eu
root=$(git rev-parse --show-toplevel)
cd "$root"
here=crates/svrngs/tests/canonical/v1.13.3
sh crates/svrngs/tests/scenes/last-release.sh v1.13.3 >/dev/null
sh crates/svrngs/tests/canonical/page.sh v1.13.3 >/dev/null
rm -f target/scenes/canonical-make*/never-ran.txt target/scenes/canonical-make*/could-not-judge.txt
cargo test -p svrngs --test scenes -- --ignored --exact --nocapture canonical::walk::make
not=$(cat target/scenes/canonical-make*/never-ran.txt target/scenes/canonical-make*/could-not-judge.txt 2>/dev/null || true)
if [ -n "$not" ]; then
    echo "make.sh: not made: $not" >&2
    exit 1
fi
if command -v sha256sum >/dev/null; then sum=sha256sum; else sum="shasum -a 256"; fi
cd "$here"
find ana bo cy MANIFEST.tsv make.sh -type f | LC_ALL=C sort | xargs $sum >SHA256SUMS
echo "made: $here, $(du -sk . | cut -f1) KB"
