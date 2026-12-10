#!/bin/sh
# The canonical group gate (docs/CHECKS.md, "The canonical group gate"):
# this build and the releases before it in one group, every list of lends
# read as a computer and as a page, and every lend opened. Its parts, each
# a test of the scenes binary:
#
#   fresh  a new group of two, this build and the last release, each way
#          round (lends.rs `both_ways`);
#   jump   the canonical group v1.13.3 made, straight to this build beside
#          the last release, each way round (walk.rs `jump`);
#   walk   that group through every release since v1.13.3 and on to this
#          build, one computer at a time (walk.rs `walk`).
#
#   sh crates/svrngs/tests/canonical/gate.sh [fresh|jump|walk]...
#
# With none it runs all three, a release's gate. Run on demand before a
# release, never by scripts/check.sh. Its last line is its verdict, passed,
# failed, could-not-judge or never-ran; it exits 0 on passed alone. Each
# part's transcript is target/canonical/<part>.log, and each round's
# answers and each computer's svrngs.log are under target/scenes/canonical-*/.
set -u
root=$(git rev-parse --show-toplevel)
cd "$root"
out=target/canonical
mkdir -p "$out"
began=$(date -u +%Y-%m-%dT%H:%M:%SZ)
parts=${*:-fresh jump walk}
candidate=
said() {
    if [ -n "$candidate" ]; then
        python3 scripts/verdicts.py canonical-note "$candidate" "$began" "$1" "$parts" || {
            [ "$1" != passed ] || { echo "canonical gate: never-ran: its exact-commit verdict could not be recorded"; exit 1; }
        }
    fi
    echo "canonical gate: $1: $2"
    [ "$1" = passed ]
    exit $?
}
# Only the no-argument gate proves all three parts, in order, for a release.
if [ "$#" -eq 0 ]; then
    python3 scripts/verdicts.py clean >/dev/null ||
        said never-ran "the checkout has tracked or untracked changes, so no commit can be attested"
    candidate=$(git rev-parse HEAD)
fi
for part in $parts; do
    case $part in
    fresh | jump | walk) ;;
    *) said never-ran "no part is called $part: give fresh, jump or walk, or none for all three" ;;
    esac
done
# The last release before this commit, as the acceptance suite finds it
# (last-release.sh `last`): HEAD^'s version, so a release's own tagged
# commit is judged against the one before it.
tag=$(sh crates/svrngs/tests/scenes/last-release.sh last tag 2>"$out/last-release.log") ||
    said never-ran "$(cat "$out/last-release.log")"
# The releases the walk goes through, from git: every one HEAD^ holds from
# the one that made the fixture (its folder's name) on, oldest first, and
# ending at the last release, or a clone short of tags would walk fewer.
made=v1.13.3
tags=$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' --sort=v:refname --merged HEAD^ | sed -n "/^$made\$/,\$p")
case $tags in
"$made"*) ;;
*) said never-ran "git names no $made before this commit, the release that made the fixture: git fetch --tags" ;;
esac
[ "$(echo "$tags" | tail -n 1)" = "$tag" ] ||
    said never-ran "the walk's releases end at $(echo "$tags" | tail -n 1), not $tag, the last release: git fetch --tags"
command -v node >/dev/null ||
    said never-ran "node is not on PATH, and the pages and stand-ins run in it: install the Node .nvmrc names"
case " $parts " in
*" walk "*) builds=$tags ;;
*) builds=$tag ;;
esac
for t in $builds; do
    sh crates/svrngs/tests/scenes/last-release.sh "$t" >/dev/null 2>"$out/last-release.log" ||
        said never-ran "$t's svrngs did not build: $out/last-release.log says why"
    sh crates/svrngs/tests/canonical/page.sh "$t" >/dev/null 2>"$out/page.log" ||
        said never-ran "$t's page did not build: $out/page.log says why"
done
for part in $parts; do
    case $part in
    fresh) test=canonical::lends::both_ways ;;
    jump) test=canonical::walk::jump ;;
    walk) test=canonical::walk::walk ;;
    esac
    log=$out/$part.log
    rm -f target/scenes/canonical-*/never-ran.txt target/scenes/canonical-*/could-not-judge.txt
    echo "canonical gate: $part, this build and $tag, the transcript in $log"
    CANONICAL_LAST_RELEASE=$tag CANONICAL_TAGS=$(echo $tags) cargo test -p svrngs --test scenes -- \
        --ignored --exact --nocapture "$test" >"$log" 2>&1
    ran=$?
    never=$(cat target/scenes/canonical-*/never-ran.txt 2>/dev/null)
    [ -z "$never" ] || said never-ran "$part: $never"
    cannot=$(cat target/scenes/canonical-*/could-not-judge.txt 2>/dev/null)
    [ -z "$cannot" ] || said could-not-judge "$part: $cannot"
    [ "$ran" -eq 0 ] || said failed "$part: $(grep -m1 -A3 "panicked at" "$log" || echo "cargo exited $ran: $log says why")"
    grep -q '^test result: ok. 1 passed' "$log" ||
        said never-ran "$part: no test ran by the name this script gives it, $test"
done
said passed "$parts: this build and the releases before it read each other's lends, as computers and as pages, and open them"
