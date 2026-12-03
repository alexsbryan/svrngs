# Activity

A page on your own computer of what its svrngs door is doing, as it happens:
who asked what you lend, what you asked of others, and how each ask ended.
Above the two lists, a picture of the same rows: this computer, each person
it has spoken with, and a heavy line while an ask runs.

It shows who, which lend, when, how much and how it ended. It never shows
what was asked: the feed has no address, header or body in it. Only this
computer can open the page.

Use Node 24 or later. There is nothing to install.

## Run it

```sh
node apps/activity/activity.mjs
```

Open the address it prints. It reads the feed from the svrngs running on
this computer, as any program of yours asks svrngs, and each ask shows as it
happens. svrngs keeps no feed, so asks from before Activity was listening
are not shown.

It needs a svrngs that has the feed, `GET /v1/activity`. An older svrngs
answers 404 there, and Activity says so: update svrngs and restart it.

When there is no feed, the page and the terminal say why and what to do:
svrngs is not running, svrngs is older, or the feed stopped because svrngs
stopped or is starting again. Activity asks again every 2 seconds and says
so, and what is shown stays. When the feed comes back, each list marks where
it broke, and an ask that was running then says its end is not known, unless
svrngs says its end after all.

`--port PORT` names the port; without it the system picks a free one.
`--write EVENTS.jsonl` appends each line svrngs sends to that file, in the
feed's own shape. The file holds only what svrngs said: where the feed broke
and which asks lost their end are not written. A line Activity cannot read
is not written either.

## Replay a recording

```sh
node apps/activity/activity.mjs --replay apps/activity/examples/megatron-recorder.jsonl
```

```sh
node apps/activity/activity.mjs --replay apps/activity/examples/megatron-east.jsonl
```

The recording starts when the page opens and keeps its own timing. To watch
it again, stop the program and start it. `--instant` shows the whole
recording at once. `--port` and `--write` work as above. A file written
with `--write` replays the same way.

## What a row is

Asks that end alike, one after another, are one row: it says how many
times, over how long, and what moved in all, and it opens onto each ask. A
running ask is always a row of its own.

Each list keeps its newest 200 asks and says so once older ones are gone. A
line Activity cannot read is counted on the page and explained in the
terminal; no part of it is shown.

## The examples

`megatron-recorder.jsonl` is the recorder's computer in
[the December 2 Megatron rehearsal](../../demo/runs/megatron/2026-12-02/README.md):
it asks the camera for six clips and two workers to render them, the west
worker is stopped at clip 2, and east finishes. `megatron-east.jsonl` is the
east worker's computer in the same run. Both were written by hand from that
run's README and from `apps/megatron/megatron.mjs`, not captured: the names,
the order and the 11.67 s are the run's, and the times and sizes of each ask
are worked out from them. Most of the recorder's asks are its checks for a
clip the camera has not published yet, four a second, which fold into a row
for each run of them.

## The feed

One JSON object a line. An ask is said when it begins and again when it ends;
the end repeats the facts, and `at` is always when it began.

```json
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"k1..."},"group":"House","lend":"trees","state":"began","path":"direct"}
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"k1..."},"group":"House","lend":"trees","state":"ended","outcome":"answered","status":200,"in":412,"out":1203441,"ms":340,"path":"direct"}
{"missed":14}
```

Of an ask this computer sends, `lend` is the lend's label, which is all this
computer asks it by, and `path` is always `unknown`. An ask the door refuses
before carrying it is one `ended` line with no `began`: `ms`, `in` and `out`
are 0, and `person` is null when no group here knows the asker. Only what
happens after a reader connects is sent, and `{"missed":14}` stands in for
lines a slow reader lost.

`feed.mjs` holds every word each field may be, reads a line and folds it
into the page's state. `words.mjs` makes every sentence the page shows.
`page.html` and `page.js` place them. In `activity.mjs`, `live` reads
svrngs's feed through `svrngs.mjs`, a copy of
[`apps/client/svrngs.mjs`](../client/svrngs.mjs), and `recorded` replays a
file. To read another source, give `activity()` anything `for await` reads
items from.

```sh
node --test "apps/activity/*.test.mjs"
```
