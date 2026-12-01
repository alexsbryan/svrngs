#!/usr/bin/env bash
# dev.sh — run this checkout's svrngs as your login svrngs, on a Mac.
#
#   scripts/dev.sh        build, then point the login service at the build
#   scripts/dev.sh off    point it back at the installed ~/.local/bin/svrngs
#
# The home page is compiled into the binary, and only one svrngs can hold
# your data at a time, so seeing a change with your real groups means the
# login service runs the build. The build is copied to target/dev, so test
# builds in target/debug never swap what runs, and it starts again after a
# restart until `off`. It runs over your real ~/.svrngs: a build newer than
# the installed release may write data that release can't read.
set -euo pipefail
cd "$(dirname "$0")/.."
label=sh.svrnme.svrngs
plist="$HOME/Library/LaunchAgents/$label.plist"
bin="$HOME/.local/bin/svrngs"
if [[ ${1:-} != off ]]; then
  cargo build -p svrngs -p svrngs-keeper
  mkdir -p target/dev
  # A new file each time: macOS kills a signed binary rewritten in place.
  for b in svrngs svrngs-keeper; do
    cp "target/debug/$b" "target/dev/.$b" && mv -f "target/dev/.$b" "target/dev/$b"
  done
  bin="$PWD/target/dev/svrngs"
fi
# The program is the entry's last argument: its only one as install.sh wrote
# it, and after `/bin/sh -c <line>` as svrngs writes it (login.rs `keep`).
last=$(($(/usr/libexec/PlistBuddy -c "Print :ProgramArguments" "$plist" | wc -l) - 3))
/usr/libexec/PlistBuddy -c "Set :ProgramArguments:$last $bin" "$plist"
launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
# bootout returns before the job is gone, and bootstrap fails (5) until it is.
for _ in {1..50}; do launchctl bootstrap "gui/$(id -u)" "$plist" 2>/dev/null && break; sleep 0.2; done
launchctl print "gui/$(id -u)/$label" >/dev/null && echo "Your login svrngs now runs $bin."
