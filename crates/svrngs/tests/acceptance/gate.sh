#!/bin/sh
# The acceptance suite of Keep and Give (main.rs), as scripts/check.sh's
# "acceptance" step runs it: Keeper and Give built, as an install puts them
# beside svrngs, then every scenario, eight at a time (each starts one or
# two computers: a systemd user manager, a node, and its programs). Off
# Linux the step is could-not-judge, nothing built; on Linux each scenario
# says never-ran where it can't run, outside the gate image or where the
# image lacks what it needs (computer.rs `World`). The touched tier runs no
# real computer, as it runs no browser: there the step is could-not-judge
# and the whole check runs it.
set -u
mkdir -p target/could-not-judge target/never-ran
if [ -n "${SVRNGS_RUN:-}" ]; then
  echo "the touched tier starts no real computer: the whole check runs the acceptance suite" >"target/could-not-judge/${SVRNGS_STEP:-acceptance}.step"
  exit 0
fi
if [ "$(uname)" != Linux ]; then
  echo "each computer here is a systemd user manager, Linux's, and a Mac's launchd tier is not built yet: the gate image judges these" >"target/could-not-judge/${SVRNGS_STEP:-acceptance}.step"
  exit 0
fi
# v1.18.0's svrngs, Give and Keeper, which K-UP-01, 03, 05, 06 and 07
# update from, made as the upgrade step makes its (scenes/last-release.sh;
# check.sh runs this step after that one, which builds in the same place).
# v1.18.0 is the last release whose Keeper and Give were programs beside
# svrngs: v1.19.0 keeps both itself (#31) and has no `give` package, so
# `last give` stopped this step (run 47733532613), and an install still on
# v1.18.0 updates straight to this build.
SVRNGS_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh v1.18.0) || exit 1
GIVE_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh v1.18.0 give) || exit 1
KEEPER_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh v1.18.0 keeper) || exit 1
export SVRNGS_TEST_PREVIOUS GIVE_TEST_PREVIOUS KEEPER_TEST_PREVIOUS
exec cargo test --locked --quiet -p svrngs --test acceptance -- --test-threads=8
