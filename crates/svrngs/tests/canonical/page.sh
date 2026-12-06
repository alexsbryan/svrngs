#!/bin/sh
# A release's page as it shipped (docs/CHECKS.md, "The canonical group
# gate"): the tag's checkout built by the tag's own scripts/build-web.sh,
# its wasm and its web/page/ as the group's page serves them, put at
# target/last-release/site-<tag>, where canonical/lends.rs reads it, and
# printed. What a tag builds is fixed by its commit, so it is kept once for
# this computer too, under the user's cache (XDG_CACHE_HOME, else ~/.cache),
# as last-release.sh keeps a tag's svrngs; the tags' wasm builds share one
# target/, target/last-release/web-target, so their dependencies build once.
#
#   sh crates/svrngs/tests/canonical/page.sh <tag>
set -eu
tag=$1
root=$(git rev-parse --show-toplevel)
at=$root/target/last-release
made=$at/site-$tag
kept=${XDG_CACHE_HOME:-$HOME/.cache}/svrngs/last-release/site-$tag-$(git -C "$root" rev-parse --short=8 "$tag^{commit}")
if [ ! -f "$kept/wasm/svrngs_web_bg.wasm" ]; then
    src=$at/page-$tag
    rm -rf "$src"
    git clone --quiet --shared --no-checkout "$root" "$src"
    git -C "$src" checkout --quiet --detach "$tag"
    mkdir -p "$at/web-target"
    ln -s "$at/web-target" "$src/web/target"
    mkdir -p "$(dirname "$kept")"
    rm -rf "$kept.$$"
    GIT_CEILING_DIRECTORIES="$at" "$src/scripts/build-web.sh" --out "$kept.$$" >&2
    rm -rf "$kept"
    mv "$kept.$$" "$kept"
    rm -rf "$src"
fi
rm -rf "$made"
mkdir -p "$at"
cp -R "$kept" "$made"
echo "$made"
