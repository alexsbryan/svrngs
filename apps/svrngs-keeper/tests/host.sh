#!/bin/sh
# A kept native card under a real systemd user manager: the host half of
# keeper-units' check (ralph/next/keeper/STATE.md). scripts/check.sh's
# `keeper e2e` runs it in the gate image, in a private user manager of its
# own with the gate cgroup's controllers handed on to it
# (crates/svrngs-node/tests/keeper_gate.py `--host`), with the svrngs-keeper
# it built:
#
#   HANG_GUARD_S=120 apps/svrngs-keeper/tests/host.sh target/debug/svrngs-keeper
#
# HANG_GUARD_S is how long it waits for what it claims before it says it
# did not: the tests' hang guard (keeper_gate.py's), never a bar. Its unit
# is svrngs-keeper-test-host<pid>.service, removed at the end. Its kept card
# is in a scratch XDG_DATA_HOME; the unit goes where the user manager reads
# units. Nothing is asked: keep's stdin is not a terminal, so it leaves
# linger as it is. PLANT=no-restart sets Restart=no after the second keep,
# and the kill -9 step must fail.
set -eu
bin=$(realpath "$1")
guard=${HANG_GUARD_S:?how long to wait for what it claims: keeper_gate.py sets it}
name=test-host$$
unit=svrngs-keeper-$name.service
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
scratch=$(mktemp -d)
export XDG_DATA_HOME="$scratch/data"
folder="$scratch/folder"
mkdir -p "$folder"
echo "the program's own data" > "$folder/kept.txt"
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
cat > "$scratch/compose.yaml" <<EOF
x-svrngs:
  title: $name
  about: Python's http.server, on loopback
  door: { port: $port, protocol: http }
  state: []
  native:
    command: [/usr/bin/python3, -m, http.server, --bind, 127.0.0.1, "$port"]
    folder: $folder
EOF

cleanup() {
  "$bin" remove "$name" >/dev/null 2>&1 </dev/null || true
  rm -f "$units/$unit"
  systemctl --user daemon-reload
  systemctl --user reset-failed "$unit" 2>/dev/null || true
  rm -rf "$scratch"
}
trap cleanup EXIT

show() { systemctl --user show "$unit" -p "$1" --value; }
answers() { curl -fsS -o /dev/null --max-time 1 "http://127.0.0.1:$port/kept.txt" 2>/dev/null; }
until_true() { # <command…>, tried each second until the hang guard
  n=$guard
  while [ "$n" -gt 0 ]; do "$@" && return 0; sleep 1; n=$((n - 1)); done
  return 1
}
pass() { echo "passed     $*"; }
fail() { echo "failed     $*"; exit 1; }
keeper() { "$bin" "$@" </dev/null; }

keeper keep "$scratch" --name "$name"
until_true answers || fail "keep: nothing answers on $port within the hang guard, $guard s"
pid=$(show MainPID)
pass "keep: $unit answers on $port, pid $pid, $(show UnitFileState)"

keeper keep "$scratch" --name "$name"
[ "$(show MainPID)" = "$pid" ] || fail "keep twice: pid $pid became $(show MainPID)"
[ "$(show NRestarts)" = 0 ] || fail "keep twice: NRestarts $(show NRestarts)"
[ "$(cat "$folder/kept.txt")" = "the program's own data" ] || fail "keep twice: the folder changed"
pass "keep twice resets nothing: pid $pid, NRestarts 0, its folder as it was"

# A start owed: the note a refresh or a rule leaves when it stops before its
# restart, naming the run going now. refresh makes the start, systemd gives
# the unit another run, and refresh again finds it current.
run=$(show InvocationID)
[ -n "$run" ] || fail "owed: no InvocationID for a running unit"
owed="$XDG_DATA_HOME/svrngs-keeper/$name/start.owed"
printf %s "$run" > "$owed"
keeper refresh
another() { [ "$(show InvocationID)" != "$run" ] && answers; }
until_true another || fail "owed: still run $run, the hang guard ($guard s) after refresh"
keeper refresh | grep -q "nothing was changed" || fail "owed: refresh again changed something"
[ ! -e "$owed" ] || fail "owed: the note outlived the run it named"
pid=$(show MainPID)
pass "a start owed is made by refresh: run $run became $(show InvocationID), and refresh again changes nothing"

# The rules (unit.rs `settings`): the person first by default, then at most
# half a core and 64 MiB with no swap, taken as it runs. Each read back as
# systemd took it from the unit, and as the kernel holds it: the unit's
# cgroup, its slice's, and its process's own.
said=$(keeper rules "$name" --cores 0.5 --memory 64m)
case $said in *"it took them as it runs."*) ;; *) fail "rules: not taken as it runs: $said" ;; esac
[ "$(show MainPID)" = "$pid" ] || fail "rules: pid $pid became $(show MainPID), so it was started again"
cg=/sys/fs/cgroup$(show ControlGroup)
is() { # <what> <said> <wanted>
  [ "$2" = "$3" ] || fail "$1 is ${2:-nothing}, not $3"
}
is "rules: Slice" "$(show Slice)" kept.slice
is "rules: kept.slice's CPUWeight" "$(systemctl --user show kept.slice -p CPUWeight --value)" 1
is "rules: the slice's cpu.weight" "$(cat "${cg%/*}/cpu.weight" 2>&1)" 1
is "rules: OOMScoreAdjust" "$(show OOMScoreAdjust)" 1000
is "rules: the process's oom_score_adj" "$(cat "/proc/$pid/oom_score_adj" 2>&1)" 1000
is "rules: OOMPolicy" "$(show OOMPolicy)" kill
is "rules: memory.oom.group" "$(cat "$cg/memory.oom.group" 2>&1)" 1
is "rules: CPUQuotaPerSecUSec" "$(show CPUQuotaPerSecUSec)" 500ms
is "rules: cpu.max" "$(cat "$cg/cpu.max" 2>&1)" "50000 100000"
is "rules: MemoryMax" "$(show MemoryMax)" 67108864
is "rules: memory.max" "$(cat "$cg/memory.max" 2>&1)" 67108864
is "rules: MemorySwapMax" "$(show MemorySwapMax)" 0
is "rules: memory.swap.max" "$(cat "$cg/memory.swap.max" 2>&1)" 0
pass "rules taken as it runs, pid $pid: kept.slice at weight 1, oom_score_adj 1000 and killed whole, cpu.max 50000 100000, memory.max 64 MiB with no swap"

if [ "${PLANT:-}" = no-restart ]; then
  sed -i 's/^Restart=on-failure$/Restart=no/' "$units/$unit"
  systemctl --user daemon-reload
  echo "planted    Restart=no"
fi

kill -9 "$pid"
back() { p=$(show MainPID); [ "$p" != 0 ] && [ "$p" != "$pid" ] && answers; }
until_true back || fail "kill -9: not back within the hang guard, $guard s ($(show ActiveState)/$(show SubState))"
pass "kill -9 brings it back: pid $(show MainPID), NRestarts $(show NRestarts)"

# A stop is a stop: once systemd's stop job returns, the unit is dead with
# no restart due, its SIGTERM a success (SuccessExitStatus=143), so nothing
# starts it again; and disabled, so no boot does.
keeper stop "$name"
is "stop: its state" "$(show ActiveState)/$(show SubState)" inactive/dead
is "stop: its Result" "$(show Result)" success
! answers || fail "stop: still answering"
[ "$(show UnitFileState)" = disabled ] || fail "stop: $(show UnitFileState), so a boot would start it"
pass "stop stays stopped: inactive, dead with no restart due, disabled, nothing on $port"

keeper start "$name"
until_true answers || fail "start: nothing answers on $port within the hang guard, $guard s"
pass "start: answering again, $(show UnitFileState)"

keeper list

keeper remove "$name"
[ ! -e "$units/$unit" ] || fail "remove: the unit file is still there"
[ "$(show LoadState)" = not-found ] || fail "remove: the unit is $(show LoadState)"
! answers || fail "remove: still answering"
[ "$(cat "$folder/kept.txt")" = "the program's own data" ] || fail "remove: its folder changed"
[ -f "$XDG_DATA_HOME/svrngs-keeper/$name/compose.yaml" ] || fail "remove: its card is gone"
pass "remove leaves its data: the folder and the card stay, the unit is gone"
keeper list
