#!/bin/sh
# The changelog's pictures of a library lending its model to two clubs
# (RELEASES.md): the borrow scene (borrow.rs) run once on this build with
# its shots kept (borrow.mjs `shot`), then each story's shots, in the order
# taken, as one gif in docs/pictures/borrow/: `lin-*` the librarian's,
# `member-*` the members', `usage-*` what the librarian's row counts of
# the clubs' use (V1.17.1, "See how much your friends use what you
# lend"). The scene runs under the gate lock, so this waits
# for any other heavy suite on this computer. It needs what the scene needs
# (the model and llama-server, else every bar is never-ran and no picture is
# made) and ffmpeg. A few minutes.
#
#   sh crates/svrngs/tests/scenes/borrow-pictures.sh
set -eu
root=$(git rev-parse --show-toplevel)
shots=$root/target/pictures/borrow
out=$root/docs/pictures/borrow
rm -rf "$shots"
mkdir -p "$shots" "$out"
cd "$root"
SVRNGS_PICTURES=$shots CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} \
    lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes borrow:: -- --nocapture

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
gif lin 7 librarian
gif member 4.5 members
gif usage 6 usage
