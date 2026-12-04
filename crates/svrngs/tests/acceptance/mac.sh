#!/bin/sh
# The acceptance suite's Mac tier (mac.rs), as scripts/check.sh's
# "acceptance mac" step runs it. Keeper is built first, as an install puts
# it beside svrngs. Then every scenario runs on this account's own launchd,
# four at a time, each computer a scratch home under target/acceptance with
# agents of labels of its own. After that the account's launchd is read
# again: an agent of the suite's labels still there fails the step, since
# it is the person's own launchd that holds it. Off a Mac the step is
# could-not-judge, nothing built. So is the touched tier's, which starts no
# real computer. The check.sh run holds the gate lock, so this takes none.
#
# `sh mac.sh left` reads `launchctl print gui/<uid>` on its stdin, says
# each of the suite's labels it names, and exits 1 if there are any: the
# check after a run, and its law's plant (scripts/tests/test_acceptance_mac.py).
set -u
left() {
  found=$(grep -o 'svrngs-acceptance\.[^[:space:]"]*' | sort -u)
  [ -z "$found" ] && return 0
  echo "the account's launchd still holds agents of the acceptance suite's labels, so a run left them behind:"
  printf '  %s\n' $found
  echo "boot each out: launchctl bootout gui/$(id -u)/<label>"
  return 1
}
[ "${1:-}" = left ] && { left; exit; }
mkdir -p target/could-not-judge target/never-ran
unjudged="target/could-not-judge/${SVRNGS_STEP:-acceptance mac}.step"
if [ -n "${SVRNGS_RUN:-}" ]; then
  echo "the touched tier loads no agent into a person's launchd: the whole check runs the Mac tier" >"$unjudged"
  exit 0
fi
if [ "$(uname)" != Darwin ]; then
  echo "each computer here is an agent of a Mac's own launchd: a Mac judges these, and the acceptance step judges Linux's" >"$unjudged"
  exit 0
fi
cargo build --quiet --locked -p svrngs-keeper || exit 1
SVRNGS_ACCEPTANCE_MAC=run cargo test --locked --quiet -p svrngs --test acceptance -- --test-threads=4
ran=$?
shown=$(launchctl print "gui/$(id -u)") || {
  echo "launchctl print gui/$(id -u) failed, so what the run left in this account's launchd is unread: run it, then boot out any svrngs-acceptance label"
  exit 1
}
printf '%s\n' "$shown" | left || exit 1
exit $ran
