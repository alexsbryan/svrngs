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
cargo build --quiet --locked -p give || exit 1
# The last release's svrngs, Give and Keeper, which K-UP-01, 03 and 05
# update from, made as the upgrade step makes its (scenes/last-release.sh;
# check.sh runs this step after that one, which builds the same tag in the
# same place).
SVRNGS_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh last) || exit 1
GIVE_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh last give) || exit 1
KEEPER_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh last keeper) || exit 1
export SVRNGS_TEST_PREVIOUS GIVE_TEST_PREVIOUS KEEPER_TEST_PREVIOUS
exec cargo test --locked --quiet -p svrngs --test acceptance -- --test-threads=8
