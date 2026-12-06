#!/bin/sh
# The changelog's pictures of V1.19.0 (RELEASES.md), one story a run: its
# scene in pictures.rs played once on this build with its shots kept
# (hold.mjs `shot`), then its shots, in the order taken, as one gif.
#
#   this-computer   docs/pictures/home/this-computer.gif
#   lend-from-here  docs/pictures/give/lend-from-here.gif, with Podman
#                   (on a Mac, its machine running)
#   follows         docs/pictures/lend/follows.gif
#
# The scene runs under the gate lock, so this waits for any other heavy
# suite on this computer. It needs ffmpeg. A few minutes each.
#
#   sh crates/svrngs/tests/scenes/pictures.sh this-computer
set -eu
case ${1:-} in
this-computer) test=pictures::this_computer::chromium story=computer out=home ;;
lend-from-here) test=pictures::lend_from_here::chromium story=give out=give ;;
follows) test=pictures::follows::chromium story=follows out=lend ;;
*) echo "which picture: this-computer, lend-from-here or follows" >&2; exit 2 ;;
esac
root=$(git rev-parse --show-toplevel)
shots=$root/target/pictures/$1
out=$root/docs/pictures/$out
rm -rf "$shots"
mkdir -p "$shots" "$out"
cd "$root"
SVRNGS_PICTURES=$shots CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} \
    lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes -- --ignored --exact "$test" --nocapture
never=$(ls target/scenes/pictures-"$1"-chromium/never-ran.txt 2>/dev/null || true)
[ -z "$never" ] || { echo "never ran: $(cat "$never")" >&2; exit 1; }

list=$shots/$story.txt
: >"$list"
for f in "$shots"/[0-9]*-"$story"-*.png; do
    [ -f "$f" ] || { echo "no $story shots in $shots: the scene stopped before them" >&2; exit 1; }
    printf "file '%s'\nduration %s\n" "$f" 6 >>"$list"
done
ffmpeg -hide_banner -loglevel error -y -f concat -safe 0 -i "$list" \
    -vf "fps=2,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
    -loop 0 "$out/$1.gif"
echo "$out/$1.gif: $(ls "$shots"/[0-9]*-"$story"-*.png | wc -l | tr -d ' ') shots, 6 s each"
