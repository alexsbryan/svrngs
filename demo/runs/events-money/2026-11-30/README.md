# Events and Money rehearsal — 2026-11-30

On macOS, Playwright Chromium on the laptop and WebKit as an iPhone:

- `node --test apps/preview.test.mjs` passed. Sam posts, after a planted
  refusal that leaves the form filled. Ana follows the copied link and
  RSVPs. The room changes with her answer still on the page. The three
  roles split $54, showing Ana $27 now and an $18 estimate until Bo
  confirms. A lost read after a successful expense write leaves **Saved**
  visible; the next successful read catches up. A payment appears and
  only its author can undo it.
- `node demo/runs/events-money/2026-11-30/carried.mjs` passed. Uses a new
  group, the public group page and relay, the checkout's existing debug
  `svrngs` binary, and the changed app files copied into that group's
  folder. Ana opens the copied event link through the group page; its
  query survives the open. Her signed RSVP survives Sam's room edit.
  The second browser sees the payment and the writer can undo it.
- The app suites passed, including the two standalone Events browser
  tests. The event model test planting a duplicate post had previously
  handed the event to the wrong host after an edit. The new fold keeps
  the first post's host and time, and the responses to that event ID.

The newcomer and fork runs with people did not run.
