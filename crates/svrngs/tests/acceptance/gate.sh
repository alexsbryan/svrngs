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
  echo "each computer here is a systemd user manager, Linux's: the gate image judges these; a Mac's launchd tier loads agents into its account, so the seat runs it by hand (docs/CHECKS.md, acceptance on a Mac)" >"target/could-not-judge/${SVRNGS_STEP:-acceptance}.step"
  exit 0
fi
cargo build --quiet --locked -p svrngs-keeper -p give || exit 1
exec cargo test --locked --quiet -p svrngs --test acceptance -- --test-threads=8
