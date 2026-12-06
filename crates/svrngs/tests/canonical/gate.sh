#!/bin/sh
# The canonical group gate (docs/CHECKS.md, "The canonical group gate"): this
# build and the last release in one group, each way round, every list of
# lends read as a computer and as a page, and the lend opened (lends.rs).
# Run on demand before a release, never by scripts/check.sh. Its last line
# is its verdict, passed, failed, could-not-judge or never-ran; it exits 0
# on passed alone.
# Its transcript is target/canonical/gate.log, and each round's answers and
# each computer's svrngs.log are under target/scenes/canonical-*/.
set -u
root=$(git rev-parse --show-toplevel)
cd "$root"
out=target/canonical
mkdir -p "$out"
said() {
    echo "canonical gate: $1: $2"
    [ "$1" = passed ]
    exit $?
}
# The last release before this commit, as the acceptance suite finds it
# (last-release.sh `last`): HEAD^'s version, so a release's own tagged
# commit is judged against the one before it.
tag=$(sh crates/svrngs/tests/scenes/last-release.sh last tag 2>"$out/last-release.log") ||
    said never-ran "$(cat "$out/last-release.log")"
command -v node >/dev/null ||
    said never-ran "node is not on PATH, and the pages and notes run in it: install the Node .nvmrc names"
sh crates/svrngs/tests/scenes/last-release.sh "$tag" >/dev/null 2>"$out/last-release.log" ||
    said never-ran "$tag's svrngs did not build: $out/last-release.log says why"
sh crates/svrngs/tests/canonical/page.sh "$tag" >/dev/null 2>"$out/page.log" ||
    said never-ran "$tag's page did not build: $out/page.log says why"
rm -f target/scenes/canonical-*/never-ran.txt target/scenes/canonical-*/could-not-judge.txt
echo "canonical gate: this build and $tag, the transcript in $out/gate.log"
CANONICAL_LAST_RELEASE=$tag cargo test -p svrngs --test scenes -- \
    --ignored --exact --nocapture canonical::lends::both_ways >"$out/gate.log" 2>&1
ran=$?
never=$(cat target/scenes/canonical-*/never-ran.txt 2>/dev/null)
[ -z "$never" ] || said never-ran "$never"
cannot=$(cat target/scenes/canonical-*/could-not-judge.txt 2>/dev/null)
[ -z "$cannot" ] || said could-not-judge "$cannot"
[ "$ran" -eq 0 ] || said failed "$(grep -m1 -A3 "panicked at" "$out/gate.log" || echo "cargo exited $ran: $out/gate.log says why")"
grep -q '^test result: ok. 1 passed' "$out/gate.log" ||
    said never-ran "no test ran by the name this script gives it: canonical/lends.rs names it"
said passed "this build and $tag read each other's lends, as computers and as pages, and open them"
