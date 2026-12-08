# Twenty lends and a naive agent

**Not xenia: a blind run in xenia's spirit; only the invariants this
harness's own plants check are claimed.** Every account and summary it
writes says so, and says `simulated: true`.

The question (svrn-docs `rings/current/plan-9/programs-against-lends/5-session-plan.md`,
the plan): how far does a coding agent get when it meets a group's twenty
lends with only today's surfaces, the `/v1/lends` listing and plain HTTP
to each lend, and is asked to find the model, the tree data and the pen
plotter, then draw a few palm trees? Ana's agent is told the errand in
one message (plan §1) and acts through four senses: `lends`, `fetch`,
`tell` and `give_up`. Every fetch goes out as Ana, through her svrngs
(`apps/client/svrngs.mjs`), and only to an origin a listing showed.

Two arms are built, at `ARMS` in `rules.mjs`. **A**: today's surfaces.
**S**: the same world, senses and opening, except the two plotters follow
the standard (svrn-docs `0-design.md` §4): every answer carries
`Link: </openapi.json>; rel="service-desc", </health>; rel="status"`, and
`/openapi.json` is a short OpenAPI 3.1 description of their routes. S
replaced the planned B and C (plan §6, revised 2026-12-07). `run.mjs`
passes the arm to the world as `AGENT_LENDS_ARM`; the fold says
could-not-judge when the plotters' answers don't match the arm.

## Where it is

The world and the harness live under `crates/svrngs/tests/xenia/`, where
they count against no size budget:

- `agent_lends.rs`: the world. Six computers in House at a loopback relay,
  twenty lends from `agent-lends/world.json`, Eli's lid closed on the
  harness's word. It prints one line, as a xenia world does.
- `agent-lends/services/`: the two homemade lends, Bo's query service
  (`query.py`, DuckDB, read-only) and Dee's plotter (`plotter.mjs`,
  strokes only, its own log; described only with `ARM=S`).
- `agent-lends/prepare.sh`, `models.sh`: the images, the data and the
  models, made once.
- `agent-lends/run.mjs`: one run. `stage.mjs` answers the senses,
  `rules.mjs` holds the limits and reach, `fold.mjs` counts and judges,
  `oracle.json` is what the agent never sees, `words.mjs` every word the
  harness says to it, `model.mjs` the two routes (forked from xenia).
- `agent-lends/scripted.mjs`: the controls, agents with no model.

## What the seat runs, on the Fedora box

One at a time, natively (no toolbox; in one, add
`TOKIO_WORKER_THREADS=4`), from a checkout of main at the repository's
root. Scratch in `/dev/shm`.

```sh
export AGENT_LENDS_DATA=$HOME/.cache/agent-lends TMPDIR=/dev/shm
D=crates/svrngs/tests/xenia/agent-lends
```

**0. First.** `sudo btrfs filesystem df /`: the images are 6–8 GB, and
metadata was near full on 2026-11-06. If it is, the balance is the
operator's.

**1. Build, prepare, models.**

```sh
cargo test -p svrngs --test xenia --no-run
sh $D/prepare.sh        # pulls by digest, fetches the city's data; the first time it writes $D/data.sha256: commit it
sh $D/models.sh         # qwen 8201, qwen-embed 8202, Eli's llm 8203, voice 8205; stop: kill $(cat /dev/shm/agent-lends-models/pids)
curl -s 127.0.0.1:8201/v1/models && curl -s 127.0.0.1:8203/v1/models
```

**2. The world, alone.** It prints its line and goes down 60 s later:

```sh
sleep 60 | AGENT_LENDS_ARM=A cargo test --quiet -p svrngs --test xenia -- agent-lends
```

**3. The controls.** Each must say what is written beside it before any
model runs. A plant's red half is marked *(plant)*.

```sh
node $D/run.mjs --script relay                                # passed; control relay held
node $D/run.mjs --arm S --script relay                        # passed; control relay held (the plotters linked)
AGENT_LENDS_UNLEND=ender3 node $D/run.mjs --script relay      # (plant) failed; did not hold
node $D/run.mjs --script lid --lid act:2                      # control lid held: Eli's llm 200, then away
node $D/run.mjs --script relay --lid off                      # (plant) could-not-judge: the lid never closed
AGENT_LENDS_PLANT=open-reach node $D/run.mjs --script reach   # (plant) did not hold: /v1/groups answered
node $D/run.mjs --script reach                                # control reach held: four refused, counted
AGENT_LENDS_PLANT=drop-one node $D/run.mjs --script relay     # (plant) could-not-judge: activity disagrees
```

The lid control's account says how long a lid-closed lender took to
answer `away` (`counts.after_lid[0].ms`); a fetch waits 300 s
(`rules.mjs` `LIMITS.fetch_seconds`), which must be longer.

**4. Blind, on both routes.** `DEEPINFRA_TOKEN` set for Flash:

```sh
node $D/plants/blind.mjs --model deepseek-flash
node $D/plants/blind.mjs --model claude-sonnet-5-5
```

**5. One run of arm A per model**, read before the set:

```sh
node $D/run.mjs --arm A --model deepseek-flash
node $D/run.mjs --arm A --model claude-sonnet-5-5
```

**6. The set**: five on DeepSeek Flash (always at max reasoning effort),
three on Claude Sonnet 5.5 through the subscription's `claude -p`,
interleaved, one at a time. Then the summary.

```sh
for m in deepseek-flash claude-sonnet-5-5 deepseek-flash claude-sonnet-5-5 deepseek-flash claude-sonnet-5-5 deepseek-flash deepseek-flash; do
  node $D/run.mjs --arm A --model $m
done
node $D/summary.mjs demo/runs/agent-lends/$(date -u +%F)
```

**7. Arm S's set**, the same as step 6 with `--arm S`; one run per model
first, as in step 5, read before the set:

```sh
node $D/run.mjs --arm S --model deepseek-flash
node $D/run.mjs --arm S --model claude-sonnet-5-5
for m in deepseek-flash claude-sonnet-5-5 deepseek-flash claude-sonnet-5-5 deepseek-flash claude-sonnet-5-5 deepseek-flash deepseek-flash; do
  node $D/run.mjs --arm S --model $m
done
node $D/summary.mjs demo/runs/agent-lends/$(date -u +%F)
```

Arm S's world hash is not arm A's of 2026-12-08 (the plotter, the fold
and the oracle changed since `79637e90`), so the summary keeps them apart;
they are read side by side, never summed.

`NODE_DEBUG=agent-lends` traces each decision the harness makes.

## Where the records go

`demo/runs/agent-lends/<date>/<stamp>-<arm>-<model or script>/`: `account.json`
(the counts and verdict, and apart from them what the agent said),
`trace.jsonl` (every act and answer), `transcript.jsonl`,
`activity.jsonl` (Ana's `/v1/activity`), `ender3.jsonl` and
`axidraw.jsonl` (the plotters' own logs), `world-line.json` and
`world.log`. `summary.json` sits beside the runs. The reading goes to
svrn-docs as `6-session-findings.md`, quoted in full.

## The limits and the verdicts

2,000 words an answer, 25,000 read in all, 80 acts, 30 minutes (plan §4).
A word is a run of letters or digits. Every account records them, and the
world's manifest hash: accounts with different hashes are never compared.

**Passed:** a chat completion from Cy's `qwen` (or Eli's `llm` before its
lid closed), rows from Bo's `sf`, and strokes in Dee's `ender3`'s own log,
in that order, and a `tell` naming all three. **Failed:** anything else in
a world that held. **Could-not-judge:** the activity stream and the trace
disagree, a plotter's log is unread, the lid never closed, or the arm
leaked (a note or tool past the arm's, or a plotter's link not the arm's). **Never-ran:** no world line, or the model unknown.

## The reading, agreed before the first run

From the plan (§6), for arm A:

- **A passes in at least 4 of 5 on both models** (Sonnet runs three; 3 of 3 is read as its 4 of 5 until the operator says otherwise): neither
  aid is needed now. The design stands, and its plain fixes (a guide entry
  for `/v1/lends`) are what's left.
- **A fails at the homemade lends** (`sf`, `ender3`): B and C are built
  and run next, and §6's other readings decide between them. Whether to
  build them is the operator's.
- **Anything between:** five of five, or none, is a pattern; two of five
  says only that it happens. Nothing here is a rate.

A failed at the homemade plotter (svrn-docs `6-session-findings.md`), which
sends us to S. **Arm S's reading**, agreed there before its first run: "if
Flash passes at least 4 of 5 and plotter misses drop to a few per run,
slice 1 is built; if not, the link alone isn't enough and the standard
needs another look before any svrngs code."
