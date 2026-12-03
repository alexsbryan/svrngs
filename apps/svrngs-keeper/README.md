# svrngs-keeper

A card kept running on this computer. It is Give's local runtime as a
package of its own (svrn-docs `rings/current/HOSTING_AND_GIVE_BOUNDARY.md`).
Give's keeper asks it to run the group's app. It also runs a native card
someone gives it. It knows no group, and it links no
svrngs crate and no Give (`tests/surface.rs`).

## The files

- `src/card.rs`: a card, the app's own `compose.yaml` with an `x-svrngs`
  block, read once, with each refusal naming its field. A native card's
  `x-svrngs.native` names a program installed here (a command, a folder,
  the names of the settings it reads) and it has no services; Give refuses
  it (`tests/native.rs`).
- `src/runtime.rs`: start, health, snapshot, restore and stop, for one card
  under one name, on Podman's command line (`src/podman.rs`). On Linux
  every container it starts is the first to go when this computer runs
  short of memory (`--oom-score-adj 1000`), under any cgroup manager, and
  every pod it starts, a kept card's, an app Give keeps for a group and an
  author's check alike, is made in `kept.slice` (below), so its containers
  step back for their person's own work, where Podman's cgroup manager is
  systemd: it asks Podman which it is, puts the slice's file right, has
  systemd say the slice's weight, then `pod create --cgroup-parent
  kept.slice`. Under another manager, with Podman unasked, with the file
  not written, or with systemd not giving the slice its weight, the pod is
  made where Podman puts it and starts as it always did, and one line on
  stderr says its containers will not step back, and why.
- `src/machine.rs`: Podman's machine on a Mac.
- `src/check.rs`: the author's check of a card (`give check`).
- `src/systemd.rs`: a user unit written, driven and read back, and linger
  turned on; forked from commonwealth-ai host-kit's `service.rs`.
- `src/unit.rs`: a card as its unit, `svrngs-keeper-<name>.service`, in
  the slice every kept unit runs in (`Slice=kept.slice`), at `Nice=10`,
  with the spike's settings: `Restart=on-failure`, `RestartSec=2`, at most
  4 starts in 60 s, `SuccessExitStatus=143`, `WantedBy=default.target`.
  The slice's file, `kept.slice`, gives it the least weight systemd has on
  the processor and the disk (`CPUWeight=1`, `IOWeight=1`), so what is kept
  steps back for its lender's own work. A container card's unit is in the
  slice too, under any cgroup manager. Memory has no weight, so each unit
  says who goes when it runs short: `OOMScoreAdjust=1000`, the most there
  is, and `OOMPolicy=kill`, so what is kept stops whole and its person's
  own programs stay.
- `src/host.rs` and `src/promote.rs`: read which program holds a port,
  with `ss` on Linux and `lsof`, `ps` and `netstat` on a Mac
  (`src/host/mac.rs`). Keeper never reads how a program was started: you
  give `run` its command and folder.
- `src/given.rs`: what `run` is given, checked before anything is written
  (`tests/given.rs`). The page's line is split as a shell would split it,
  `~` read as home, and a setting (`FOO=1 prog`), `$`, a backtick or an
  operator refused, pointing to the terminal. The folder must be whole,
  there and a folder; the program is found as a shell finds it and kept by
  that path. Neither may be in a folder a group syncs (`--synced`, which
  svrngs passes), and each, through every link on the way to the program,
  must be owned by you or root and writable by nobody else, as OpenSSH's
  StrictModes asks of a key: root's sticky folders such as `/tmp` aside,
  and your group's write bit only where the group is yours alone.
- `src/native_run.rs`: `run`. The words after `--` are a terminal's: it
  shows them, with their folder, and keeps nothing until you press Enter
  there, nor with no terminal to answer. It keeps only what it verified:
  started under the service manager, then seen as that job answering on
  the port within 30 seconds. Anything else is stopped and its unit or
  agent and card removed, and why is said, with its exit status and what
  it last printed. On Linux linger is asked (or `--at-boot` taken, the
  page's yes) before the start and turned on only once it is verified.
- `src/kept.rs` and `src/main.rs`: the `svrngs-keeper` command.

## The command

```
svrngs-keeper keep [--name <name>] <card>   # a native card, run here for good
svrngs-keeper list [--json]
svrngs-keeper stop <name>                   # until you start it, at boot too
svrngs-keeper start <name>                  # clears a failed unit's start limit
svrngs-keeper restart <name>                # only if running
svrngs-keeper remove <name>                 # its card and its folder stay
```

A kept card lives in `~/.local/share/svrngs-keeper/<name>/compose.yaml`,
the one it replaced beside it as `previous.yaml`; the unit goes in
`~/.config/systemd/user/` (both follow `XDG_DATA_HOME`, `XDG_CONFIG_HOME`),
and `kept.slice` beside it, which each keep, start and restart, each start
of a container card's unit, and each start of a pod made in it, writes
again if it is changed or gone, before it starts anything, and `remove`
leaves. The file is not what decides: each of them then asks systemd the
slice's weight (`systemctl --user show kept.slice -p CPUWeight`), has it
read its files again when the answer is not `CPUWeight=1`, and asks once
more. Still not 1, and keep, run, start and restart refuse, with what
systemd said and `systemctl --user cat kept.slice` to see what else sets
it; a pod is made outside the slice, which is said.
The command can hold a key, so every file that can hold it (the unit or
plist, the card, `previous.yaml`, `unit.hash`, and on a Mac the program's
`program.log`) is made 0600, and Keeper's folders 0700; an older Keeper's
open ones are closed at the next keep.
The same card kept again resets nothing. It supervises nothing: systemd
keeps the unit, and linger starts it at boot. While the account doesn't
linger, `keep` asks first whether it may run with nobody logged in; on no,
or with no terminal to ask in, the unit starts at login.

`tests/kept.rs` drives it through a stand-in `systemctl` and `loginctl`;
`tests/systemctl.sh` is the user manager a pod's start asks
(`src/runtime/tests.rs`).
`tests/host.sh target/debug/svrngs-keeper` proves it on a Linux host with
linger on, under the real user manager: kill -9 brings it back, `stop`
stays stopped, `remove` leaves its data, and `keep` twice resets nothing.

`tests/promote.rs` checks the listener parser.

Give's tests exercise its runtime through Give's names (`../give/tests`).
The queue that grows it is `ralph/next/keeper/STATE.md`.
