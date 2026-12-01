# The lender uses their own model for a while

A two-computer run of **I'm using it**: Lin lends a model to her group,
then takes it back for a while to use it herself, and gives it back. The
CLI's side of it is `svrngs mine` (crates/svrngs/src/help.txt); the design
is svrn-docs rings/current/LENDER_HOLD.md §6.

## Run it

From the svrngs checkout on this Mac, with the Fedora box reachable as
`ssh alexbryan@fedora`:

```sh
sh demo/runs/lender-hold/run.sh <commit>
```

The script builds `<commit>` on both computers and starts its own svrngs
and llama-server. It plays the scenes below, then stops everything it
started and removes its data. Nothing is asked along the way.
[runs/lender-hold/README.md](runs/lender-hold/README.md) says what it
touches and what it leaves.

## Who is in it

- **Lin** is on the Fedora box. She runs llama-server with
  Qwen2.5-0.5B-Instruct Q4_K_M, two slots at once. She makes Hold Demo and
  lends llama-server to it as `model`, and lets apps send to it.
- **Mei** is on this Mac. She joins Hold Demo and turns on Play for `model`,
  so a program of hers asks it at its address on her computer.
- **Film Club's computer** is also on this Mac, with its own svrngs. It is
  in no group. It has the borrow link Lin makes for Film Club, from "Lin's
  Library".

Mei's long answer asks for 30,000 tokens and ignores the end of an answer,
so it runs until something cuts it. That is the fixture's choice, not a
product's.

## Run of show

| Step | What happens | What is observed |
|---|---|---|
| **Lock** | Mei's long answer streams. Lin runs `svrngs mine model --for 1m`, then asks llama-server herself on her own computer. | Lin is told "Sharing is paused while you use model, for 1 minute." Mei's next request is refused at once: 503 `using`, a `Retry-After`, and words that name Lin. Lin is answered. Mei's open answer goes on, then is cut, unfinished, after the grace. llama-server's log cancels Mei's task, so the cut reaches the model, not just svrngs. When the minute is up, Mei is answered again with nobody pressing anything. The lend still has its group. |
| **The chat page's header** | The same, but Mei asks the way llama-server's chat page does: `X-Conversation-Id`, `return_progress` and `timings_per_token`. Lin ends it with `svrngs mine model --done`. | llama-server's log cancels Mei's task at the cut. This step needs a svrngs that drops `X-Conversation-Id` before it reaches the model; with an older one, it fails. |
| **One place** | Lin lends `model` with `--limit 2`, Mei's long answer streams, and Lin runs `svrngs mine model --for 5m`. | Lin is told "You keep one place of model for 5 minutes. Your group shares the rest." Past the grace, Mei's answer still streams, llama-server still decodes her task, and nothing of it is cancelled. Then `--done`. |
| **Borrow link** | Lin lends `model` with no limit again and runs `svrngs trust model --name "Film Club" --from "Lin's Library"`. Film Club's computer runs `svrngs borrow '<link>'`. A program there asks `model` at its address, then Lin holds it, then runs `--done`. | The program is answered. While Lin holds it, it is refused, 503 `using`, with "Your link still works." `svrngs borrow` with the same link then says "You had this link already", so the link was not marked stopped. After `--done`, the same link is answered again, with nothing pasted. |

A borrowed lend can't use Play: Play opens only lends of someone you share
a group with, and the library is in none of Film Club's. So the borrowing
program asks through svrngs's own client, `apps/client/svrngs.mjs`. It
proves itself to svrngs on its own connection, and no token is sent. That
is the way any program on that computer reaches a borrowed lend. It needs
Node 24 or later.

## How to judge the run

Every step ends with **passed**, **failed** (with the check that didn't
hold), **could-not-judge** (it couldn't get to what it reads) or
**never-ran** (a step it needed didn't pass). Each wait is only a guard
against hanging, and every time the run measures is recorded as a reading,
never a claim. A step that didn't run is never shown as passed.

The script's own readers are checked against planted inputs by
`python3 -I demo/runs/lender-hold/run.py --self-test`. One of them looks up
`Retry-After` with a different case. Run 1, by hand, missed the header that
way.

This is an automated engineering run with no people in it. One run is not
a rate. Each run is recorded in `runs/lender-hold/<date>-<commit>/`.
