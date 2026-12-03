#!/bin/sh
# The changelog's picture of an update repairing an old login entry
# (RELEASES.md V1.17.0, "Updates repair old login entries"): install.rs's
# line-run-twice test, run once with SVRNGS_PICTURES set, keeps what the
# second line printed, the run after svrngs at login named a build that is
# gone; terminal.mjs draws it as docs/pictures/install/again.png. macOS
# only, as that test is. The test runs under the gate lock, so this waits
# for any other heavy suite on this computer. A minute or two.
#
#   sh crates/svrngs/tests/install-pictures.sh
set -eu
root=$(git rev-parse --show-toplevel)
shots=$root/target/pictures/install
out=$root/docs/pictures/install
rm -rf "$shots"
mkdir -p "$shots" "$out"
cd "$root"
SVRNGS_PICTURES=$shots CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} \
    lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test install \
    the_line_run_twice_installs_opens_home_and_joins_once -- --nocapture
[ -f "$shots/again.txt" ] || { echo "no again.txt in $shots: the test stopped before it" >&2; exit 1; }
node crates/svrngs/tests/terminal.mjs "$shots/again.txt" "$out/again.png"
echo "$out/again.png"
