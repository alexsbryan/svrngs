#!/bin/sh
# The changelog's pictures (RELEASES.md), one story a run: its
# scene in pictures.rs played once on this build with its shots kept
# (hold.mjs `shot`), then its shots, in the order taken, as one gif.
#
#   this-computer   docs/pictures/home/this-computer.gif
#   lend-from-here  docs/pictures/give/lend-from-here.gif, with Podman
#                   (on a Mac, its machine running)
#   follows         docs/pictures/lend/follows.gif
#   ask-to-join     docs/pictures/join/ask-to-join.gif (V1.20.0)
#   what-you-lend   docs/pictures/home/what-you-lend.gif (V1.20.0), this-computer's scene again
#   scout           docs/pictures/scout/search.gif (V1.21.0)
#   its-code        docs/pictures/code/its-code.gif (V1.21.0)
#   connect         docs/pictures/connect/connect.gif (V1.21.0), with python3
#   phone-library   docs/pictures/borrow/phone.gif (V1.21.0), a phone in WebKit
#   not-answering   docs/pictures/apps/not-answering.gif (V1.21.0)
#   game-ports      docs/pictures/lend/game-ports.gif (V1.22.0)
#   comes-back      docs/pictures/lend/comes-back.gif (V1.22.0), game-ports's scene again
#   keep-back       docs/pictures/keep/keep-back.gif (V1.22.0)
#   conflict        docs/pictures/folders/conflict.gif (V1.22.0)
#   dev-servers     docs/pictures/lend/dev-servers.gif (V1.22.0)
#   amount          docs/pictures/lend/amount.gif (V1.23.0), media.rs's scene, with Podman
#   units           docs/pictures/lend/units.gif (V1.23.0), inference.rs's scene
#   commands        docs/pictures/lend/commands.gif (V1.23.0), airlock.rs's scene
#   gadget          docs/pictures/lend/gadget.gif (V1.23.0), a lamp built from apps/iroh-device-linux
#   group-share     docs/pictures/home/group-share.gif (V1.23.0)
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
ask-to-join) test=pictures::ask_to_join::chromium story=ask out=join ;;
what-you-lend) test=pictures::this_computer::chromium story=computer out=home scene=this-computer ;;
scout) test=pictures::scout_search::chromium story=scout out=scout gif=search ;;
its-code) test=pictures::its_code::chromium story=code out=code ;;
connect) test=pictures::connect::chromium story=connect out=connect ;;
phone-library) test=pictures::phone_library::chromium story=phone out=borrow gif=phone ;;
not-answering) test=pictures::not_answering::chromium story=apps out=apps ;;
game-ports) test=pictures::game::chromium story=ports out=lend scene=game ;;
comes-back) test=pictures::game::chromium story=back out=lend scene=game ;;
keep-back) test=pictures::keep_back::chromium story=keep out=keep ;;
conflict) test=pictures::conflict::chromium story=conflict out=folders ;;
dev-servers) test=pictures::dev_servers::chromium story=dev out=lend ;;
amount) test=media::media::chromium story=media out=lend dir=media ;;
units) test=inference::inference::chromium story=inference out=lend dir=inference ;;
commands) test=airlock::airlock::chromium story=airlock out=lend dir=airlock ;;
gadget) test=pictures::gadget::chromium story=gadget out=lend ;;
group-share) test=pictures::group_share::chromium story=group-share out=home ;;
*) echo "which picture: this-computer, lend-from-here, follows, ask-to-join, what-you-lend, scout, its-code, connect, phone-library, not-answering, game-ports, comes-back, keep-back, conflict, dev-servers, amount, units, commands, gadget or group-share" >&2; exit 2 ;;
esac
root=$(git rev-parse --show-toplevel)
shots=$root/target/pictures/$1
out=$root/docs/pictures/$out
rm -rf "$shots"
mkdir -p "$shots" "$out"
cd "$root"
SVRNGS_PICTURES=$shots CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} \
    lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes -- --include-ignored --exact "$test" --nocapture
never=$(ls target/scenes/"${dir:-pictures-${scene:-$1}}"-chromium/never-ran.txt 2>/dev/null || true)
[ -z "$never" ] || { echo "never ran: $(cat "$never")" >&2; exit 1; }

list=$shots/$story.txt
: >"$list"
for f in "$shots"/[0-9]*-"$story"-*.png; do
    [ -f "$f" ] || { echo "no $story shots in $shots: the scene stopped before them" >&2; exit 1; }
    printf "file '%s'\nduration %s\n" "$f" 6 >>"$list"
done
ffmpeg -hide_banner -loglevel error -y -f concat -safe 0 -i "$list" \
    -vf "fps=2,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
    -loop 0 "$out/${gif:-$1}.gif"
echo "$out/${gif:-$1}.gif: $(ls "$shots"/[0-9]*-"$story"-*.png | wc -l | tr -d ' ') shots, 6 s each"
