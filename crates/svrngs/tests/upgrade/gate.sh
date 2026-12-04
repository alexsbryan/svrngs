#!/bin/sh
# The upgrade gate (upgrade/main.rs), as scripts/check.sh's "upgrade" step
# runs it: the legacy migration and the previous release's test binaries
# made with the tests' key (scenes/last-release.sh); then this build and its Keeper built
# trusting that key alone, as a fork pins its own (SVRNGS_RELEASE_KEY,
# update/signed.rs `RELEASE_KEYS`), under target/upgrade/, so no other
# step's build trusts it; then the test, by name. A few minutes cold.
# Built with no debug info: the release it serves is this build's test
# binary, and with Linux's debug info inside it that is past the 64 MiB an
# updater reads of a download (update.rs), which a release build is far
# under; on macOS debug info is a file apart, so it passed there.
set -eu
root=$(git rev-parse --show-toplevel)
cd "$root"
if [ "${1:-}" = --touched ]; then
    mkdir -p target/could-not-judge
    awk -F '\t' '$1 ~ /^upgrade::/ && $3 == "fragile" { print $1 }' docs/seams.tsv >target/could-not-judge/upgrade.txt
    [ -s target/could-not-judge/upgrade.txt ] || exit 1
    printf '%s\n' 'browser, signed download and service restart deferred; tests listed in target/could-not-judge/upgrade.txt' >target/could-not-judge/upgrade.step
    exit 0
fi
sh crates/svrngs/tests/scenes/last-release.sh >/dev/null
# The last release before this commit: HEAD^'s, so a release's own tagged
# commit is updated to from the one before it, not from itself.
baseline=$(git describe --tags --match 'v[0-9]*.[0-9]*.[0-9]*' --abbrev=0 HEAD^)
SVRNGS_TEST_PREVIOUS=$(sh crates/svrngs/tests/scenes/last-release.sh "$baseline")
export SVRNGS_TEST_PREVIOUS
SVRNGS_RELEASE_KEY=$(cat crates/svrngs/tests/upgrade/release-key)
CARGO_TARGET_DIR=$root/target/upgrade
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
CARGO_PROFILE_DEV_STRIP=debuginfo CARGO_PROFILE_TEST_STRIP=debuginfo
RUST_TEST_THREADS=${RUST_TEST_THREADS:-1}
export SVRNGS_RELEASE_KEY CARGO_TARGET_DIR CARGO_PROFILE_DEV_DEBUG CARGO_PROFILE_TEST_DEBUG
export CARGO_PROFILE_DEV_STRIP CARGO_PROFILE_TEST_STRIP
export RUST_TEST_THREADS
cargo build --quiet -p svrngs-keeper
exec cargo test --quiet -p svrngs --test upgrade -- "$@"
