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
  Each start reads the rules set for the pod's name (below), whoever
  starts it: with its person not first it has no slice and no score, and
  the most cores and memory are the pod's own (`pod create --cpus`,
  `--memory` and the same `--memory-swap`, so no swap).
- `src/rules.rs`: a program's rules, what its person lets it take of this
  computer: a closed set of three, each a type that cannot hold zero or a
  word that is no rule, and what each way of running can be held to.
- `src/machine.rs`: Podman's machine on a Mac.
- `src/check.rs`: the author's check of a card.
- `src/systemd.rs`: a user unit written, driven and read back, linger
  turned on, and the results the journal keeps of a unit's stops; forked
  from commonwealth-ai host-kit's `service.rs`.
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
- Which program holds a port is not read here: svrngs reads it from the
  kernel (`crates/svrngs-node/src/uid.rs`) and judges it once
  (`job.rs` `alone`). Keeper never reads how a program was started: you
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
- `src/kept.rs`: where an earlier Keeper kept a card, its rules and its
  unit's seal, which svrngs reads when it takes over what Keeper kept.
- `src/keep.rs`: the one controller of what this computer keeps running,
  pure (`plan`, `status`, `record`), over intent, what the OS says and what
  it applied; `keep/control.rs` its loop, `keep/intent.rs` what was asked,
  `keep/render.rs` each program's file, `keep/systemd.rs` and
  `keep/launchd.rs` the service managers at its edge (`keep/os.rs` `Os`),
  `src/launchctl.rs` how a Mac's launchd is asked. It reads no socket: its
  caller says who answers on a port (`keep/os.rs` `Answers`), and on a Mac
  its account, its agents' label and Give's old one (`keep/launchd.rs`
  `Mac`). `--features model` gives the layers over it a model service
  manager for their tests (`keep/tests/model.rs`).

There is no `svrngs-keeper` command now: svrngs keeps a person's programs
itself (`svrngs run`, `svrngs keep`, `svrngs rules`, and the home page's
What you lend), by the one controller here (`src/keep.rs`), which svrngs's
node drives (`crates/svrngs-node/src/keep.rs`). What follows of the command is how it
behaved, which the controller keeps to.

## The command

```
svrngs-keeper keep [--name <name>] <card>   # a native card, run here for good
svrngs-keeper rules <name> [--first on|off] [--cores <n>|none] [--memory <size>|none] [--json]
svrngs-keeper list [--json]
svrngs-keeper refresh [--json]              # each unit under its rules as they are today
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
Each of those files is written whole or not at all: its bytes go to a new
file beside it, which is on the disk before it takes the name, so a
command that stops at any point leaves the file before or the new one,
never part of one. A unit is Keeper's own while its seal, `unit.hash`,
names its text, and the two change in three such writes: the seal names
the text before and the text after, then the unit is written, then the
seal names the new text alone. So whichever text the unit holds when a
command stops, its seal names it, the program is still Keeper's and runs
what it ran, and the next `refresh`, change of rule or `keep` finishes
the change.
The same card kept again resets nothing. It supervises nothing: systemd
keeps the unit, and linger starts it at boot. While the account doesn't
linger, `keep` asks first whether it may run with nobody logged in; on no,
or with no terminal to ask in, the unit starts at login.

### A program's rules

Three, each absent until its person sets it, and each working with nothing
set. Whatever already owns a resource decides: Keeper keeps no meter.

| Rule | With nothing set | `rules <name>` sets | A native unit | A pod |
|---|---|---|---|---|
| `first`, its person first | on | `--first off`, and `on` again | `Slice=kept.slice`, `OOMScoreAdjust=1000`, `OOMPolicy=kill`; off, none of them | `--cgroup-parent kept.slice`, `--oom-score-adj 1000`; off, neither |
| `cores`, the most cores | none | `--cores 2`, `0.5`; `none` | `CPUQuota=200%` | `pod create --cpus 2` |
| `memory`, the most memory | none | `--memory 2g`, as a card's `mem_limit`; `none` | `MemoryMax=` in bytes, `MemorySwapMax=0` | `pod create --memory` and the same `--memory-swap` |

They are kept beside the card, in `<name>/rules.json`, only what was set
(`{"cores":0.5,"memory":2147483648}`), its person's alone (0600). No file
is the defaults. A file that cannot be read, or says a word that is no
rule, is a refusal that names it, for `rules`, `keep`, `start`, `restart`
and a pod's start alike: rules are never guessed. A card kept again keeps
its rules, and `remove` leaves them with the card.

`rules <name>` alone prints them. With a rule it writes the file, writes
the unit again with only the lines that rule decides changed and seals it,
has systemd read it, and says whether the program was restarted. The unit
as Keeper sealed it is what those lines are put into, never its card: the
lines a rule can write are taken out and today's put where a keep writes
them (`src/unit.rs` `settings`, the one list both read), so every other
byte is as its person kept it, and a unit written this way is to the byte
the one a keep renders. The card is read for one thing, the last of
these:

- a native program's cores and memory: not restarted. systemd applies a
  changed `CPUQuota=` and `MemoryMax=` on its reload, the process left as
  it is.
- but a memory size set or lowered under what a running native program
  already holds: restarted, and said so. The kernel takes such a size and
  leaves the program above it until its next start (Fedora, 2026-12-03,
  holding 72 MB and given 32m: `memory.max 33554432`, `oom_kill 0`,
  `unit active, restarts 0`). So after the reload systemd is asked what the
  program holds (`systemctl --user show <unit> -P MemoryCurrent`): more
  than the size, and it is started again under it. With no number to read
  (`[not set]`), nothing is started again, and the output says the size
  holds only from the program's next start, with the command for it.
- a change of `first`, or any rule of a container card: restarted if it is
  running, since a unit changes slices only at a start and a pod's bounds
  are fixed when it is made. A container card's unit holds only `first`;
  its pod takes all three when `serve-card` makes it.
- a program that is not running is never started for a rule.
- a card whose service asks for more memory (`mem_limit`) than the rule
  gives the whole program is refused, with both sizes.

`<name>` may also be an app Keeper keeps no card for, one Give runs for a
group: the runtime reads the same file by the pod's name each time it
makes the pod, from Keeper's folder as this process's `HOME` and
`XDG_DATA_HOME` give it. `rules` writes it, restarts nothing, and says the
change waits for that app's next start. A name that is neither kept, nor a
pod Podman knows, nor has rules already is refused.

On a Mac a program run directly has no rules: launchd has no slice, no
quota and no memory limit for one program, and no scheduling class both
steps back and keeps an idle machine. `rules` says each is not available
there, with what its person can do under them (stop it while they work),
and refuses a set with the same. A pod on a Mac is inside Podman's machine: `cores` and `memory`
bound it there, and `first` is refused.

`--json` answers `{"kind":"rules","unit":…,"rules":{…},"restarted":true|false,"said":…,"after":…}`
(no `unit` for an app Keeper keeps no card for; and `"memory_held"`, only
after a memory size was set for a running native program: `"over"` when
it held more and was restarted, `"unknown"` when that could not be read
and it was not), a refusal as
`{"kind":"refused","why":…}` with exit 0, as `run --json` does, and on a
Mac `{"kind":"not_available","unit":…,"why":…,"said":…,"after":…}` for a
program run directly. `said` is the rules as the command prints them
without `--json` and `after` the line it prints under them (for a program
run directly on a Mac, what its person can do in place of a rule), so
`svrngs rules` and the home page say Keeper's words and word none of their
own.

`list --json` gives each kept program's `rules`, only those set; `typed`,
the same, each in the word `rules` takes for it (`"off"`, `"0.5"`,
`"64m"`), which is what a page shows and sends back; `can`, the rules its
person can set for it on this computer (`["first","cores","memory"]`
under systemd, none for a program run directly on a Mac), decided where
`rules` refuses (`src/rules.rs` `Under::can`); and in its `status`
`"stopped":"memory"` when its last stop was for memory (below).

`refresh` is how a program kept by an older Keeper comes under these
rules, with no step for its person: svrngs runs it each time it starts.
For each program kept here it takes the unit Keeper sealed as it is,
writes it again with the lines its rules ask for today, as a change of
rule does, and seals it. Only those lines can differ, never what it runs:
its card is not read, so a card's file changed since it was kept changes
nothing, and a unit another build of Keeper wrote keeps every other line
of that build's. Then systemd reads its files once, and each unit that
changed and was running is restarted (`try-restart --no-block`), since a
unit changes slices only at a start. One that is stopped stays stopped. A
unit that holds those lines already is not written, reloaded or restarted,
so `refresh` again does nothing, and two builds with the same rules agree
on every unit. A program is left as it is, and said, when its unit is not
the one Keeper sealed (its person changed it), when systemd loads it from
elsewhere or with overrides, when its rules cannot be read, when the slice
has no weight, or while another `svrngs-keeper` command holds its name. A unit Keeper sealed that systemd has not read yet, as a
refresh stopped after its write leaves one, is read and restarted by the
next. Before a refresh, a rule or a new card writes a running program a
unit that only a start takes, Keeper notes the run systemd says it is
(`InvocationID`) in `<name>/start.owed`. While that run still runs the
program is not current, and the same rule asked again is not "already
set": the next `refresh` or `rules` makes the start, so a command that
stopped before it, or a restart that failed, is finished. systemd saying
the program is stopped, or is another run, takes the note away; so does
a size the program is within, which it takes as it runs. `--json` answers
`{"kind":"refreshed","rendered":[…],"restarted":[…],"left":[{"name":…,"why":…}]}`,
names in each list. On a Mac there is nothing to write again: a launch
agent holds no line of a rule.

### A stop for memory

`list` says when memory was why a program stopped, by systemd's own
account, in this order:

1. the unit's `Result`, when it is `oom-kill`.
2. else its journal, for a unit left stopped after its restarts
   (`failed`, `start-limit-hit`) or running again with restarts counted:
   `journalctl --user _SYSTEMD_USER_UNIT=init.scope USER_UNIT=<unit> -o json
   --output-fields=UNIT_RESULT -n 40`, the user manager's own entries,
   read by their fields and as JSON, never by a message's words.
   The last result that is not `start-limit-hit` decides, and `oom-kill`
   is memory. A unit left stopped is asked only of what was written since
   it last became active (`--since`, from its `ActiveEnterTimestamp`); a
   running one has no such time, its stop having come before this run.

`Result` alone does not hold it: systemd starts a kept unit again after a
failure, so `Result` says `oom-kill` for the two seconds before each
restart and `start-limit-hit` once the unit is left stopped (Fedora,
2026-12-03: `unit failed/failed result start-limit-hit restarts 4`, its
journal holding `oom-kill` four times before that). A journal that cannot
be read, or holds no result, is not known, and nothing is said of memory.

The row then says, for a program left stopped, why and what to do:

```
coder   kept needing more than the 64m of memory you gave it, so it was left stopped · starts when this computer starts · 4 restarts · port 8101 · at most 64m of memory
    To give it more: svrngs-keeper rules coder --memory <size>, or none for no limit. Then start it: svrngs-keeper start coder
```

With no size set: "this computer ran short of memory, and what you keep
for others goes first, so it was left stopped", and "Start it again when
this computer has room: svrngs-keeper start coder". A program running
again says it by its count: "3 restarts, the last for memory".

Its tests now read cards (`tests/card.rs`, `cards.rs`, `native.rs`),
what a person gives Keep it running (`given.rs`), Podman's machine
(`machine.rs`), that it links no
svrngs crate (`surface.rs`), and the runtime over tests/fake's Podman and
once against real Podman (`runtime.rs`).

Give's tests exercise its runtime through Give's names (`../give/tests`).
The queue that grows it is svrn-docs `rings/ralph/next/keeper/STATE.md`.
