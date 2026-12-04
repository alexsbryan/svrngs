#!/bin/sh
# The gate's stand-in program (README.md, "A computer in the gate"): Give's
# stand-in card's (apps/give/tests/standin/compose.yaml), each start a line
# in its folder's `starts` and the folder served over HTTP by busybox's
# httpd, made something a test can tell what to be. It runs as a kept
# program, `standin …`, by the gate's sh.
# The image localhost/svrngs-standin runs this same file (Containerfile), so
# a native case and a container case hold it to the same behavior.
#
#   --port P         serve on P (8080); --bind A serves on A:P, [::1] too
#   --dir D          its folder (.): starts, started, saved
#   --listen-after S start serving S seconds after its start
#   --never-listen   never serve
#   --exit CODE      once serving, exit CODE (after --exit-after S, 0)
#   --crash-first N  exit 1 at each of its first N starts, counted in starts
#   --eat MB         hold MB of memory before serving
#   --ignore-term    SIGTERM does nothing, to it and its server: a hang
#   --save           on SIGTERM, write saved before it exits, as a game saves
#
# It writes `started` before anything else: what it was started with, its
# arguments, folder, ids, cgroup and environment, served at /started. A
# SIGTERM ends it at once with 0, its server stopped; a SIGUSR1 ends it
# with 1, a crash on demand.
set -u
port=8080 bind= dir=. after=0 never= code= exit_after=0 crash=0 eat=0 ignore= save=
argv="$0 $*"
while [ $# -gt 0 ]; do
  case $1 in
    --port) port=$2; shift ;;
    --bind) bind=$2; shift ;;
    --dir) dir=$2; shift ;;
    --listen-after) after=$2; shift ;;
    --never-listen) never=1 ;;
    --exit) code=$2; shift ;;
    --exit-after) exit_after=$2; shift ;;
    --crash-first) crash=$2; shift ;;
    --eat) eat=$2; shift ;;
    --ignore-term) ignore=1 ;;
    --save) save=1 ;;
    *) echo "standin: $1: not an option (its head comment lists them)" >&2; exit 2 ;;
  esac
  shift
done
mkdir -p "$dir" && cd "$dir" || exit 2
{
  echo "args: $argv"
  echo "cwd: $(pwd)"
  echo "id: $(id)"
  echo "cgroup: $(cat /proc/self/cgroup 2>/dev/null)"
  env | sort
} >started
date >>starts
starts=$(wc -l <starts)
echo "standin: start $starts on ${bind:+$bind:}$port in $(pwd)"
if [ "$starts" -le "$crash" ]; then echo "standin: crashing at start $starts of the first $crash" >&2; exit 1; fi

server=
stop() {
  [ -n "$save" ] && date >saved && echo "standin: saved"
  [ -n "$server" ] && kill "$server" 2>/dev/null
  exit "$1"
}
if [ -n "$ignore" ]; then trap '' TERM; else trap 'stop 0' TERM; fi
trap 'stop 1' USR1
trap 'stop 0' INT

[ "$eat" -gt 0 ] && held=$(dd if=/dev/zero bs=1048576 count="$eat" 2>/dev/null | tr '\0' x) \
  && echo "standin: holding ${#held} bytes"
if [ -n "$never" ]; then
  while :; do sleep 1 & wait $!; done
fi
[ "$after" -gt 0 ] && { sleep "$after" & wait $!; }
# busybox's by name: the gate's own sh is dash, with no httpd on PATH.
busybox httpd -f -p "${bind:+$bind:}$port" -h . &
server=$!
if [ -n "$code" ]; then
  sleep "$exit_after" & wait $!
  echo "standin: exiting $code as told"
  stop "$code"
fi
while kill -0 "$server" 2>/dev/null; do wait "$server"; done
echo "standin: its server ended" >&2
exit 1
