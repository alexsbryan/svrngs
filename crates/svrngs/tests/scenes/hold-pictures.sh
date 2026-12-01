#!/bin/sh
# The changelog's pictures of a lender using her own lend for a while
# (RELEASES.md, "Your things are yours first"): the hold scene (hold.rs) run
# once on this build with its shots kept (hold.mjs `shot`), then each
# story's shots, in the order taken, as one gif in docs/pictures/hold/:
# `lin-*` the lender's, `borrower-*` Mei's and Ana's on Film Club's links.
# The scene runs under the gate lock, so this waits for any other heavy
# suite on this computer. It needs what the scene needs (the model and
# llama-server, else every bar is never-ran and no picture is made; Jellyfin
# for film night's shots) and ffmpeg. About ten minutes.
#
#   sh crates/svrngs/tests/scenes/hold-pictures.sh
set -eu
root=$(git rev-parse --show-toplevel)
shots=$root/target/pictures/hold
out=$root/docs/pictures/hold
rm -rf "$shots"
mkdir -p "$shots" "$out"
cd "$root"
SVRNGS_PICTURES=$shots CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} \
    lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes hold:: -- --nocapture

# gif <story> <seconds a shot> <name>
gif() {
    list=$shots/$1.txt
    : >"$list"
    for f in "$shots"/[0-9]*-"$1"-*.png; do
        [ -f "$f" ] || { echo "no $1 shots in $shots: the scene stopped before them" >&2; exit 1; }
        printf "file '%s'\nduration %s\n" "$f" "$2" >>"$list"
    done
    ffmpeg -hide_banner -loglevel error -y -f concat -safe 0 -i "$list" \
        -vf "fps=2,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
        -loop 0 "$out/$3.gif"
    echo "$out/$3.gif: $(ls "$shots"/[0-9]*-"$1"-*.png | wc -l | tr -d ' ') shots, $2 s each"
}
gif lin 7 lender
gif borrower 4.5 borrower
