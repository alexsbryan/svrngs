# Apps

None of these is svrngs. Each uses only what any app can
([DESIGN §3](../docs/DESIGN.md)), and is yours to copy and bend. How to use,
open up, run and change one: [Examples](../docs/guide/examples.md).

**Carried**: a page in each person's browser; the group keeps its data.
- On the shelf, one tap from the home page: `expenses/` (Money),
  `events/` (Events), `house-rules/` (House rules), `movie-night/` (Movie Night)
  and `magnets/` (Magnets), a sentence of word magnets a group shares, kept
  in [the group's database](../docs/guide/database.md).
- Copied into a group's folder: `taste/` (Taste).
- `kit/kit.js`, brought beside each shelf app as `kit.js`: small DOM
  helpers, and reading and writing `svrngs/acts` the way the shelf apps do,
  saying so when svrngs isn't answering. To use it in your own app, copy
  `kit.js` beside your `index.js` and
  `import { el, reader, writer, poll } from './kit.js'`; Money
  (`expenses/index.js`) shows all four.

**Lent**: a program on your computer, opened by your group through svrngs.
`spot/` (a provider's model for a night, your key kept by svrngs),
`scout/` (a search page on your search account and your model, a day's
searches for each friend), `doc/` (a document written together), [`drop/`](drop/) (short notes and
files), and `club/` (one model lent to whole rings, each by its own key;
its fixture backend so far).
[Shoebox](https://github.com/alexsbryan/shoebox), in a repository of its own,
keeps every version of a group's folder and lends a page to browse them and
put any back.

**Yours alone**: a program on your computer, for you, that asks svrngs.
`pantry/` (every friend's model behind one address), `model-kit/` (eight
jobs for friends to host, and a page of which answer now, built on the
pantry), `grapevine/` (asks carried group to group) and
[`activity/`](activity/) (a page of what your door is doing as it happens:
who asked what you lend, and what you asked of others).

**Kept by the group**: `give/`, which keeps an app on one member's computer
at a time.

**Notes for a program you already run**: `jellyfin/`, `holyarrs/`.

**For your own program**: `client/svrngs.mjs`, the one way a program on
your computer asks svrngs as you, never sending svrngs's token. Copy it
beside your code and `import { ask } from './svrngs.mjs'`; pantry, Events,
Grapevine and Activity each carry a copy, byte for byte. A shell or Python script
asks through `svrngs ask <route> [<json>]` instead.

**For svrngs's own checks**: `web-conformance/`, `on-air/`, `tap/`,
`pinned.mjs`, and `client/standin.mjs`, a svrngs stand-in for an app's
tests. `preview.mjs` is svrngs's stand-in for a folder app, to try one
with no group (`docs/guide/build.md`, "Try it with no group"); both
answer as `contract/svrngs.yaml` says.
