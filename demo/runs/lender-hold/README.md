# The lender's hold, run on two computers

The run of show is [demo/lender-hold.md](../../lender-hold.md). This folder
holds the script that plays it and one record per run.

## Run it

From a svrngs checkout on this Mac, with the Fedora box reachable as
`ssh alexbryan@fedora`:

```sh
sh demo/runs/lender-hold/run.sh <commit>
```

It builds svrngs from `<commit>` on both computers, starts its own copies,
plays the four scenes, and takes everything down again. It needs nothing
running first and leaves nothing running after.

- **This Mac** builds in a worktree at `~/dev/svrngs-hold-demo`. If the
  run made the worktree, it removes it at the end; if one was there, it is
  checked out at `<commit>` and kept.
- **The Fedora box** gets the commit as a git bundle, cloned or fetched
  into `~/dev/svrngs-hold-demo`, which is kept for the next run's build.
  `vendor/cr-sqlite` comes from the Fedora box's own `~/dev/svrngs`.
- **Each svrngs has its own data**: `~/.svrngs-hold-demo` for Lin and for
  Mei, and `~/.svrngs-hold-demo-b` for the borrowing computer. A fresh data
  dir never sets svrngs to start at login. The Fedora box's own svrngs and
  `~/.svrngs` are never touched, and the run checks at the end that its
  `svrngs.service` is still active.
- **llama-server** runs on the Fedora box on port 18181 with two slots of
  32768 tokens each, so an answer outlasts the 30 s grace.

Every process the run starts is stopped by its pid, and only while its
command line still names the demo's tree or llama-server.

If an earlier run left something behind, the preflight says what and stops.
Run again with `--clear-stale` to stop those processes and remove their data
dirs first.

`python3 -I demo/runs/lender-hold/run.py --help` lists the rest: other hosts,
paths and ports, and `--node` for the borrow-link scene, which needs Node 24
or later on this Mac. `--self-test` checks the script's own readers against
planted inputs, offline.

## What a run leaves

Each step prints one JSON line as it ends. The run writes
`demo/runs/lender-hold/<date>-<commit>/result.json`, every step with its
checks and readings, and a `README.md` of verdicts beside it:

- **passed**: every check in the step held;
- **failed**: a check did not hold, and the record says which;
- **could-not-judge**: the step could not reach the state its checks read;
- **never-ran**: a step it needed did not pass, or the run stopped first.

Links in the record have their secret taken out. Logs from both computers
(each svrngs, llama-server and the builds) go to a folder under the temp
dir, which the run names; they are not part of the record.
