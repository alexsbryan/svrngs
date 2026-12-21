#!/bin/sh
# The last release with no app databases, v1.13.3, as the mixed scene runs
# it (mixed.rs `last_release`): the tag's checkout and pinned submodules in
# target/last-release/, its `address` test binary built there, and kept at
# target/last-release/svrngs-v1.13.3-test-key. That binary names its
# src/main.rs's `main` in the ignored test `svrngs_here` (its
# tests/common/as_main.rs, the file this build's scenes run as), so the
# scene and the upgrade gate run v1.13.3 as they run this build, at a relay on 127.0.0.1. Its release key is the tests' own
# (SVRNGS_RELEASE_KEY, as a fork pins its own: update/signed.rs
# `RELEASE_KEYS`), upgrade/release-key, so the upgrade gate's page, which
# that key signs, is one its own updater takes (upgrade/main.rs). Run once
# a checkout, a few minutes cold; it prints where the binary is. The home
# update journey passes its shipped baseline tag; mixed keeps this default.
# What a tag builds is fixed by the tag's commit and the tests' key, so it
# is kept once for this computer too, by those, under the user's cache
# (XDG_CACHE_HOME, else ~/.cache): a fresh target/, or another worktree,
# copies it rather than building it again. The upgrade gate built v1.13.3
# and v1.16.0 from an empty target/last-release/ in the run of 2026-12-03
# 00:26Z (their binaries 17:03 and 17:05 local, its .cargo-lock 17:01),
# 537 s for a step that takes 144 s warm.
# `last-release.sh <tag> give` makes and prints the tag's `give` instead,
# built in the same checkout and target, kept the same way: the acceptance
# suite's K-UP-05 runs a release's svrngs and Give, then updates both.
# `last-release.sh <tag> keeper` makes and prints the tag's svrngs-keeper,
# the program its svrngs kept programs through, which a release before
# svrngs kept them itself put beside it: K-UP-01 and K-UP-03 keep programs
# through it, then update to a build that has none.
# The tag `last` is the last release before this commit: the version HEAD^
# builds as (Cargo.toml's, which a release's own commit sets), so a
# release's own tagged commit is updated to from the one before it, not
# from itself (the upgrade gate's and the acceptance suite's). Never the
# newest tag this clone happens to hold: `git describe` in a clone with no
# v1.18.0 tag named v1.17.0, whose Keeper wrote units without the slice's
# lines, so K-UP-01 saw pad started again to take them (2026-12-05). A
# tag missing here stops this, said. A fix landed past a release's own
# commit, before its tag, builds as that release too: then the last release
# is the version before it, where Cargo.toml's last changed (V1.21.1's
# folders fix, 2026-12-09). `last-release.sh last tag` prints the tag alone
# (the canonical gate's).
set -eu
tag=${1:-v1.13.3}
if [ "$tag" = last ]; then
    at() { git show "$1:Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p'; }
    rev=HEAD^
    while ! git rev-parse -q --verify "refs/tags/v$(at "$rev")" >/dev/null && [ "$(at "$rev")" = "$(at HEAD)" ]; do
        rev=$rev^
    done
    tag=v$(at "$rev")
    git rev-parse -q --verify "refs/tags/$tag" >/dev/null || {
        echo "last-release.sh: $tag, the release HEAD^ builds as (its Cargo.toml), is no tag in this clone: git fetch --tags" >&2
        exit 1
    }
fi
what=${2:-svrngs}
case $what in
    tag)
        echo "$tag"
        exit 0
        ;;
    svrngs) name=svrngs-$tag-test-key kept_name=svrngs-$tag ;;
    give) name=give-$tag kept_name=give-$tag ;;
    keeper) name=svrngs-keeper-$tag kept_name=svrngs-keeper-$tag ;;
    *)
        echo "last-release.sh: $what is not svrngs, give, keeper or tag" >&2
        exit 2
        ;;
esac
root=$(git rev-parse --show-toplevel)
at=$root/target/last-release
made=$at/$name
if [ -x "$made" ]; then
    echo "$made"
    exit 0
fi
key=$(git -C "$root" rev-parse --short=8 "$tag^{commit}")-$(cksum <"$root/crates/svrngs/tests/upgrade/release-key" | cut -d' ' -f1)
kept=${XDG_CACHE_HOME:-$HOME/.cache}/svrngs/last-release/$kept_name-$key
mkdir -p "$at"
if [ -x "$kept" ]; then
    # From v1.23.0 a debug build reads its home page from the checkout it was built in (home.rs `read`), so a kept
    # build gets that checkout again where it was, not its build: without it, main's upgrade gate found no page (run
    # 50885843309). One kept before this says none, and was built at $at/$tag.
    from=$(cat "$kept.checkout" 2>/dev/null || echo "$at/$tag")
    [ -d "$from/crates" ] || {
        git clone --quiet --shared --no-checkout "$root" "$from"
        git -C "$from" checkout --quiet --detach "$tag"
    }
    cp "$kept" "$made"
    echo "$made"
    exit 0
fi
src=$at/$tag
rm -rf "$src"
git clone --quiet --shared --no-checkout "$root" "$src"
git -C "$src" checkout --quiet --detach "$tag"
git -C "$src" submodule update --quiet --init
npm ci --prefix "$src/web" --no-audit --no-fund >&2
# The tag's commit and its time, as a release says them (build-release.sh),
# so the outer checkout's HEAD is never read as its time (build.rs `BUILT`).
SVRNGS_COMMIT=$(git -C "$root" rev-parse --short=8 "$tag^{commit}")
SOURCE_DATE_EPOCH=$(git -C "$root" log -1 --format=%ct "$tag")
SVRNGS_RELEASE_KEY=$(cat "$root/crates/svrngs/tests/upgrade/release-key")
export SVRNGS_COMMIT SOURCE_DATE_EPOCH SVRNGS_RELEASE_KEY GIT_CEILING_DIRECTORIES="$at" CARGO_TARGET_DIR="$at/target"
cd "$src"
if [ "$what" = give ] || [ "$what" = keeper ]; then
    package=$what
    [ "$what" = give ] || package=svrngs-keeper
    built=$(cargo build -p "$package" --message-format=json)
    exe=$(printf '%s\n' "$built" | sed -n "s/.*\"executable\":\"\([^\"]*\/$package\)\".*/\1/p" | tail -1)
else
    built=$(cargo test -p svrngs --test address --no-run --message-format=json)
    exe=$(printf '%s\n' "$built" | sed -n 's/.*"executable":"\([^"]*\/address-[^"]*\)".*/\1/p' | tail -1)
fi
[ -x "$exe" ] || {
    echo "last-release.sh: cargo named no $what program" >&2
    exit 1
}
cp "$exe" "$made"
mkdir -p "$(dirname "$kept")"
cp "$exe" "$kept.$$" && mv "$kept.$$" "$kept"
printf '%s\n' "$src" >"$kept.checkout"
echo "$made"
