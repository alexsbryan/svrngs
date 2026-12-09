# Activity

A page on your own computer of what its svrngs door is doing, as it happens:
who asked what you lend, what you asked of others, and how each ask ended.
Above the two lists, a picture of the same rows: this computer, each person
it has spoken with, and a heavy line while an ask runs.

It shows who, which lend, when, how much and how it ended. It never shows
what was asked: the feed has no address, header or body in it. Only the
address Activity prints opens the page: it ends in a key, after its `#`,
drawn anew each time Activity starts. Without it, another account on this
computer or another site is sent nothing.

Use Node 24 or later. There is nothing to install.

## Run it

```sh
node apps/activity/activity.mjs
```

Open the address it prints, all of it. It reads the feed from the svrngs running on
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

The feed names a group by its id and a lend you asked by its label, the
long word in the lend's address on this computer. Activity asks svrngs what
each is called, as the feed starts and when an ask names one it has no name
for, and says the names. Until it knows one, a row leaves the group out, or
says "one of Cy's lends". An id or a label is never shown.

`--port PORT` names the port; without it the system picks a free one.
`--write EVENTS.jsonl` appends each line svrngs sends to that file, in the
feed's own shape. The file holds only what svrngs said: where the feed broke
and which asks lost their end are not written. A line Activity cannot read
is not written either. The names Activity learned are kept beside it, in
`EVENTS.jsonl.names.json`:

```json
{
  "groups": { "f15cb92a...": "Workshop" },
  "lends": { "6mhk2n01...": "workshop-camera" }
}
```

Both files are yours alone to read (mode 600), an `EVENTS.jsonl` kept from
before too. One that belongs to another account is refused.

## Replay a recording

```sh
node apps/activity/activity.mjs --replay apps/activity/examples/megatron-recorder.jsonl
```

```sh
node apps/activity/activity.mjs --replay apps/activity/examples/megatron-east.jsonl
```

The recording starts when the page opens and keeps its own timing. To watch
it again, stop the program and start it. `--instant` shows the whole
recording at once. `--port` and `--write` work as above.

A file written with `--write` replays the same way. Its names are read from
`FEED.jsonl.names.json` when that file is beside it. Without it the replay
still runs, and its rows say no group and "one of Cy's lends".

## What a row is

Asks that end alike, one after another, are one row: it says how many
times, over how long, and what moved in all, and it opens onto each ask. A
running ask is always a row of its own.

Each list keeps its newest 200 asks and says so once older ones are gone. A
line Activity cannot read is counted on the page and explained in the
terminal; no part of it is shown.

## The examples

Both were captured on 2026-12-03 from
the Megatron rehearsal (svrn-docs `rings/demo/runs/megatron/2026-12-02/README.md`) by
this program's `--write`, each with its names file written by hand from the
run. `megatron-recorder.jsonl` is the recorder's computer: it asks the
camera for six clips and two workers to render them, the west worker
renders one and stops answering, and east renders the rest.
`megatron-east.jsonl` is the east worker's computer in the same run. Most of
the recorder's 75 asks are its checks for a clip the camera has not
published yet, four a second, which fold into a row for each run of them.

## The feed

One JSON object a line. An ask is said when it begins and again when it ends;
the end repeats the facts, and `at` is always when it began.

```json
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"ea467d35..."},"group":"f15cb92a...","lend":"trees","state":"began","path":"direct"}
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"ea467d35..."},"group":"f15cb92a...","lend":"trees","state":"ended","outcome":"answered","status":200,"in":412,"out":1203441,"ms":340,"path":"direct"}
{"missed":14}
```

`group` is the group's id, and `person.key` a person's key, 64 hex
characters each. Of an ask this computer sends, `lend` is the lend's label,
which is all this computer asks it by, and `path` is always `unknown`; of an
ask of this computer, `lend` is the lend's name. An ask the door refuses
before carrying it is one `ended` line with no `began`: `ms`, `in` and `out`
are 0, and `person` is null when no group here knows the asker. A refusal
by the other computer's door counts its own words in `in`. Only what
happens after a reader connects is sent, and `{"missed":14}` stands in for
lines a slow reader lost.

`feed.mjs` holds every word each field may be, reads a line and folds it
into the page's state. `names.mjs` holds what groups and lends are called.
`words.mjs` makes every sentence the page shows. `page.html` and `page.js`
place them. In `activity.mjs`, `live` reads
svrngs's feed through `svrngs.mjs`, a copy of
[`apps/client/svrngs.mjs`](../client/svrngs.mjs), and `recorded` replays a
file. To read another source, give `activity()` anything `for await` reads
items from.

```sh
node --test "apps/activity/*.test.mjs"
```
