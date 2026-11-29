# The borrower's side, the run of 2026-11-28

One run of the acceptance scene in
[demo/lending-club.md](../../../lending-club.md), "The borrower's side, by
the home pages", on the real model. Its transcript is
[transcript.txt](transcript.txt), as printed, with Cargo's own build lines
left out. The door and page tests that name the design's bars ran beside it,
in [tests.txt](tests.txt).

This is one run, not a rate.

## Verdicts

The scene's bars:

| Bar | Verdict |
|---|---|
| L1 · The librarian lends to two groups, a link each | passed |
| L2 · Each member pastes the link, opens the model and types | passed |
| L3 · The librarian stops Film Club while both use it | passed |
| L4 · A stranger with no link gets nothing | passed |
| L5 · Film Club's link after the stop says who stopped it | passed |

The run printed `BORROW_SCENE=passed`.

What must stay true (svrn-docs `rings/current/LENDING_CLUB_BORROW.md`, B1 to
B9), each with the run or test that judged it here:

| Bar | Verdict | Judged by |
|---|---|---|
| B1 · The key is made for this one borrow by the library | passed | L1: one link for each group. `door borrow::the_home_page_lends_stops_and_counts_each_group`: a new link carries a new key (`assert_ne!`, `crates/svrngs-node/tests/door/borrow.rs:1175`). No test names B1. |
| B2 · The key is in the link and nowhere else that travels | passed | `door borrow::reach_opens_a_borrowed_lend_as_nobody_on_one_connection`, `the_home_page_keeps_a_pasted_link_and_lists_it` |
| B3 · The library is told the key, the computer, a mark and the lend | passed | `door borrow::reach_opens_a_borrowed_lend_as_nobody_on_one_connection`, `reach_by_the_link_first_when_the_library_is_in_a_group_here` |
| B4 · The library decides; a refusal is in its words | passed | `door borrow::limit_counts_computers_with_an_answer_open_under_the_key`, `the_home_page_lends_stops_and_counts_each_group` |
| B5 · A stopped key's open answers end within about a second | passed | L3, and `door borrow::stopped_says_who_stopped_it_asks_no_more_and_a_new_link_opens_it` |
| B6 · A stop is final for that key | passed | L5, and `door borrow::stopped_says_who_stopped_it_asks_no_more_and_a_new_link_opens_it`, `stopped_is_not_marked_on_a_listed_keys_pass_refused` |
| B7 · No person on the librarian's page, no other group on the borrower's | passed | L2, and `web/tests/pages/borrow.test.mjs`, `borrowed.test.mjs` |
| B8 · No new listener, no new route, the policy unchanged | could-not-judge | Not judged by this run. `scripts/trust_floor.txt` is unchanged since club's audited head (`git diff --stat db094fa4..HEAD -- scripts/trust_floor.txt` prints nothing); the gate's trust-floor step judges the rest, at the queue's audit. |
| B9 · A link opens its one lend and nothing else | passed | L4, and `door borrow::link_opens_the_one_lend_it_was_made_for` |

## What ran

```sh
lockf -k /tmp/svrngs-gate.lock cargo test -p svrngs --test scenes borrow:: -- --nocapture
cargo test -p svrngs-node --test door borrow::
node --test web/tests/pages/borrow.test.mjs
node --test web/tests/pages/borrowed.test.mjs
```

- The scene: `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;
  25 filtered out; finished in 24.29s`.
- The door: `13 passed; 0 failed; 1 ignored`. The one ignored,
  `chat_on_the_real_model_through_a_borrowed_lend`, is run by hand; the
  scene's L2 is the real model through a borrowed lend.
- The pages: 4 and 7 passed, none failed.

- **svrngs:** `8ed9ad48eaf0b4e648ac028a95ef615bda963eb5`, branch `borrow`,
  a clean tree.
- **Eudoxia:** `33fb5c883be241529fca07f5498c7f2a224bd4d7`, by the git
  revision in `crates/svrngs-core/Cargo.toml:15`.
- **The model:** Qwen2.5-0.5B-Instruct Q4_K_M at
  `~/models/qwen2.5-0.5b.gguf`, under `/opt/homebrew/bin/llama-server`
  (llama.cpp 10180), two slots, ignoring the end of its answer, so an answer
  ends only when it is cut: the fixture's choice.
- **The computer:** macOS 27.2.1 on arm64, rustc 1.95.0, Node v24.22.3.
  Four scratch computers (Lin, Mei, Eli, Kim), each a `svrngs` of this
  build with a `HOME` of its own under `target/scenes/borrow-chromium/`,
  met at a relay on 127.0.0.1, each in a Chromium of their own.

## Steps taken

1. **L1.** Lin looked for programs on her home page, lent llama-server's
   `model` and said yes. On its row she lent it to Film Club and to Waller
   Block from Elm Street Library. Before either, the row said what a group
   can and cannot do, and that anyone they pass the link to can use it.
2. **L2.** Mei pasted Film Club's link into the join box, Eli Waller
   Block's. Nothing was asked. Each page said "model, lent to “Film Club”
   (or “Waller Block”) by “Elm Street Library”. Open it below." Each opened
   the model, typed, and the answer streamed. Lin's row said each group
   used it from 1 computer, now, and named no one.
3. **L3.** With both streaming, Lin pressed **Stop lending** on Film Club's
   line, then **Yes, stop lending**. Her row said "Film Club can no longer
   use model. 1 answer was stopped. Waller Block is unaffected."
4. **L4.** Kim pasted a link naming the library's computer, `model` and
   Film Club, with a secret the library never made. Her tab said the
   library does not take it, and no chat page opened.
5. **L5.** Mei's tab, loaded again, and Film Club's link, pasted again,
   each said the same sentence, below the box and on the link's row.

## The cut

Each member's page was read every 100 ms, from 1.5 s before Lin pressed
**Yes, stop lending** to 6 s after, on the driver's clock.

- Mei's Film Club answer last changed **146 ms** after the press. The bar
  is 2 s.
- Eli's Waller Block answer still grew **5,962 ms** after the press, at
  its last read.

The reads are 100 ms apart, so the answer ended within about 100 ms after
the last change. The press is the browser's click, so the time includes the
home page's request to stop. The scene's own commit (`b3255515`) saw 146,
663, 1,072, 350 and 451 ms across five runs; those are five runs, not a
rate either.

## Keys and links, redacted

The transcript prints no key and no link: a link is said only by its
length (160 characters each). Every key and link in the run was made by a
scratch computer that the run threw away, and none is kept here.

## What this run does not show

A real library, real people, a phone, or more than one computer per group.
It is an automated engineering run with no human participants.
