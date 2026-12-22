# Build an app for your group

An app for your group is a folder with an `index.html` in it, inside your
group's folder: `~/svrngs/<group>/apps/<name>/index.html`. Save it, and
within seconds it's on the home page and phone of everyone in the group,
and it opens while any of their computers is on. It's plain HTML and
JavaScript: no build step, no SDK, no login. Your page reads and writes the
group's entries with `fetch`, and svrngs signs each one as the person using
it.

Everything in the group's folder goes to every member's computer and stays
in the group's record for good, even once you delete it, test code
included. So try things in a group of your own first: `svrngs new <name>`
makes one, and you bring the finished app to your real group after. The
paths below are examples; **Folder location** on the group's home page
says where its folder really is.

On this page: [a guestbook](#a-guestbook) ·
[try it with no group](#try-it-with-no-group) ·
[share the finished app](#share-the-finished-app) ·
[what `svrngs/acts` gives you](#what-svrngsacts-gives-you) ·
[read your friends' apps](#read-your-friends-apps) ·
[rules for a folder app](#rules-for-a-folder-app) ·
[the reference](#the-reference) ·
[or lend a server on a port](#or-lend-a-server-on-a-port) ·
[apps to copy](#copy-one-to-start).

## A guestbook

Here's a guestbook. `~/svrngs/Elm/apps/guestbook/index.html`:

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Guestbook</title>
<script type="module" src="index.js"></script>
</head>
<body>
<h1>Guestbook</h1>
<ul id="list"></ul>
<p><input id="words"> <button id="sign">Sign it</button></p>
<p id="said"></p>
</body>
</html>
```

And `index.js` beside it:

```js
// A guestbook the group carries: each note is one of this app's acts.
const ACTS = 'svrngs/acts';
const $ = (id) => document.getElementById(id);
const say = (words) => { $('said').textContent = words; };

async function show() {
  const r = await fetch(ACTS);
  const read = await r.json().catch(() => ({}));
  if (!r.ok) return say(`Can't read the guestbook: ${read.error ?? r.status}`);
  const notes = read.ops.filter((o) => o.payload?.kind === 'note' && !o.voided);
  $('list').replaceChildren(...notes.map((o) => {
    const li = document.createElement('li');
    li.textContent = `${o.person}: ${o.payload.words}`;
    return li;
  }));
}

$('sign').onclick = async () => {
  const words = $('words').value.trim();
  if (!words) return;
  const body = JSON.stringify({ op: { kind: 'note', words } });
  const w = await fetch(ACTS, { method: 'POST', headers: { 'content-type': 'application/json' }, body });
  if (!w.ok) return say(`Not saved: ${(await w.json().catch(() => ({}))).error ?? w.status}`);
  $('words').value = '';
  say('');
  show();
};

show();
setInterval(show, 5000);
```

Save both, and within seconds **guestbook** appears in the group's list on
everyone's home page and phone (a `-` in the folder name shows as a space).
Opening it shows each note with the name of whoever wrote it: svrngs says who
is asking, so the page needs no name field and nobody can sign as someone
else.

## Try it with no group

You can try an app on your own computer before any group has it, as three
people at once. The preview needs Node 24 or later and svrngs's source at
your version: [Examples](examples.md#3-run-one) says how to get both. Keep
the app's folder outside your groups' folders while you try it, then, from
the source's folder:

```
node apps/preview.mjs ~/guestbook
```

It prints an address. Open it and pick a person, Sam, Ana or Bo, then open
another in a second tab to see what they see. Your page's calls are answered
as svrngs answers them, read from
[`contract/svrngs.yaml`](../../contract/svrngs.yaml): an entry svrngs would
refuse is refused here, with the same word, status and sentence, plus what
was wrong with it. Nothing leaves your computer, and stopping the preview
clears every entry. Your app's own tests can start it too:
`preview(port, [folder])` in `apps/preview.mjs` gives back its server.

The preview has no group, so it keeps no database and nothing is lent in
it: it refuses `svrngs/sql` and a friend's lend with `unlent`, saying so.
Try those in a group of your own. It doesn't hold your page to the
[rules below](#rules-for-a-folder-app) either; `svrngs check` does.

## Share the finished app

When it works in your test group, copy only the finished app's folder into
`apps/` in the group you want to share it with. For example, copy the
guestbook's `index.html` and `index.js` into
`~/svrngs/Garden/apps/guestbook/`. The folder name is the app's name, with
spaces shown in place of `-`.

The test group's entries stay in the test group. Your app can't use
another app's entries or act in someone's other groups.

You can keep editing your copy and reloading it. Friends keep the version
they have until they press **Open the new version**; their saved entries
stay with the group either way.

To stop offering the app, remove its folder from the group's `apps/`.
Files and entries already shared stay in the group's history.

## What `svrngs/acts` gives you

Your page asks `svrngs/acts`, at its own address.

- **`GET`** answers your app's own entries as `ops`, with `kind` as you
  wrote it, plus `you` and `you_key` (who's asking), `group`, `people`
  (names), `spans` (each person's time in the group: `person`,
  `person_key`, `joined`, `left`; null while svrngs is still settling who's
  in), and `page` and `link`, the group's page and your app's link on it
  ([send the link](database.md#send-the-link)). Each entry has `id`,
  `actor` (the key that signed it), `seq` (its place among that key's
  entries), `ts_unix`, `person`, `person_key`, `payload` and `voided`; a
  correction also has `corrects`, the entry it replaces, and no `payload`
  if it only voids, and an entry written for someone has `on_behalf_of`. It
  answers every entry each time, so fold them all on each read. Key on
  `you_key` and `person_key`, show `person`: two people can share a name.
- **`POST {"op": {...}}`** writes one entry as the person, signed on their
  own computer or phone. `op` needs a `kind`. Every member keeps each entry
  for good: a correction or a void is one more entry, and the first stays.
- **`POST {"corrects": "<id>", "op": {...}}`** replaces one of your app's
  entries; `"op": null` voids it.

An entry is at most 64 KiB, and an app writes up to 200 entries as one
person at once, then one every 18 seconds, voids included, counted from the
record. Past that, `POST` answers 429 with `x-svrngs-refused: limit`, a
`Retry-After` in seconds, and words that say the limit. A person using an
app by hand doesn't reach it; a loop does.

For data people change together, like a board or votes, put a `schema.sql`
beside `index.html` and keep it in [the group's database](database.md).

## Read your friends' apps

A carried app can read what your friends lend, such as their Jellyfin or
their llama-server. Name each program it reads in `reads.txt`, beside
`index.html`, apart by spaces or lines:

```
jellyfin
llama-server
```

A lend is found by its program's name: `jellyfin`, `immich`, or whatever
its lender called it. Your page can only connect to its own address, so it
reaches each lend there. `GET svrngs-reads` lists the lends of those programs in your group, each
with its `kind`, `name`, `lender` and `address`, where your page asks it.
Add the lend's own path after the address, and never take it apart: its
form differs on a computer and on a phone. A lend that asks for a yes also
has `asks`, its lender's words, `ask` and `stop` ([below](#ask-for-a-yes-before-another-app-uses-yours)),
and on a computer a carried app's page gets `to`, which opens the lend's
own page.

```js
const { lends } = await (await fetch('svrngs-reads')).json();
const films = lends.find((l) => l.kind === 'jellyfin');
const items = await (await fetch(`${films.address}Items?Recursive=true`)).json();
```

- **Each person says yes first.** The line beside your app's open says what
  it reads: *"Reads Sam’s and Bo’s jellyfin. They can see it’s you, and what
  it asks for."* Each lend can be unticked. Opening it there is the yes, for
  the lends it named. Before it, and after its Stop, svrngs refuses with
  `x-svrngs-refused: unasked`.
- **Only what you named, in your group.** Another program, or a lend in
  another group, is refused with `closed`.
- **A new lend waits for the next open.** A friend's new library, or a
  version that names another program, is refused `unasked` until the person opens
  your app from their home page, where the line says it's new. Until then
  `GET svrngs-reads` lists it under `new`, with its `kind`, `name` and
  `lender` and no address, so your page can say *"Bo’s films are new. Open
  Movie Night from your home page to search them."* `new` is there only when
  something is new, and a phone never has it.
- **It only reads, unless it sends.** `GET` and `HEAD` go through, with the
  page's `Accept` and no other header, under the lender's readers' account if
  they keep one (`svrngs share --readers`) and with no credential of the
  lender's if not. Anything else is refused `closed`, but a send.
- **A send, where the lender's terms say.** A lend whose program's terms have
  a `sends:` row, `llama-server sends: POST /v1/embeddings`, kept when its
  lender said yes, takes that one method at that exact path, byte for byte
  and with no query, from an app whose folder holds a `sends.txt` naming the
  program, a word on each line, as `reads.txt` does (a word in it is read too).
  The person ticks the send apart under the lend on their home page: *"Sends
  to Sam’s llama-server at /v1/embeddings. Sam can see what it sends."*
  Before that tick, a send is refused `unasked`. It goes from a computer,
  never a phone, as the readers' account or no one, as JSON of 1 MiB at most
  (`Content-Type: application/json`), and its answer comes back as a read's
  does. Another method, path, spelling or type is refused `closed`, and the
  lend's service never sees it.
- **Reading or writing the record, not both.** Once someone has said yes to
  your app reading lends, a `POST` to `svrngs/acts` is refused for them, even
  after a Stop or in a later version. An app that writes to the record reads no
  lends.
- **About ten times a second.** Your app reads each lend up to 600 times at
  once as one person, then 10 a second. Past that, svrngs answers 429 with
  `x-svrngs-refused: limit` and a `Retry-After` in seconds. Read once a
  search, as Movie Night does, not on a timer.
- **Data only.** Your page gets `application/json`, `text/plain`, or a JPEG,
  PNG or WebP image, with its status and none of the lend's
  other headers. Any other type is refused `closed`.

If `reads.txt` names a word that isn't a program's name (letters, digits, `-` and `_`),
your app is left off the list until it's fixed.

## Rules for a folder app

- **Load nothing from elsewhere.** Every answer carries a policy that lets
  the page load from and connect to its own address only: no CDN, no
  inline `<script>` (inline styles are fine), no image or data from
  another server, no camera, microphone or location. Put every script in a
  file beside `index.html`, and every font and image too, the font as a
  `.woff2`. To read another server's data, a friend lends it to your group
  and your app reads it through its lend, as above. A page that asks for
  anything else is blank or broken, and the browser says why only in its
  console, so run `svrngs check ~/svrngs/<group>/apps/<name>`: it names
  each problem by file and line, with what to change.
- **Your app reads and corrects only its own entries.** Correcting another
  app's is refused: *"an app corrects only its own acts"*. Within your app,
  `voided` is set whoever made the correction; Money and Events count a
  correction only from the entry's own author (`voids` in `expenses.js`).
- **New versions wait for each person's yes.** A change to the files runs
  for nobody else until they press **Open the new version**. Your own change
  runs for you at once, so you can edit and reload; once someone else's
  change is in it too, you're asked like everyone.
- **Grow your entries by a new kind, never a new field.** Until everyone
  says yes, older and newer copies read the same entries. An older copy
  drops an entry with a field it doesn't know, or reads it wrong; an entry
  of a kind it doesn't know, it skips and says so. Events keeps `event` as
  it was and puts a start, details and cancelling in a second kind, `plan`.
- **Check an entry before you send it**, as Money and Events do: it stays
  in the record for good.
- **Change what an entry means with a new kind.** People run the version
  they last said yes to, so an older copy reads your new entries. Money's
  exact split is its own kind, `exact`, because an older Money would read
  an `expense` with parts as an even split; a kind it doesn't know it says
  it can't read.
- **Keep your files out of svrngs's paths.** Every path at your app's
  address that starts `svrngs/`, `svrngs-` or `.svrngs/` is svrngs's, for
  the calls in [the reference](#the-reference) and ones to come.
- **Don't let content look like a control.** A word on a magnet that reads
  "group chat", or a hint that ends "go ahead", looks like something to
  press, and people press it.

Magnets does four small things any app can copy:

- **Send it to your group.** The thing itself and `link` from `GET
  svrngs/acts`, through `navigator.share` on a phone or copied on a
  computer, then "Copied. Paste it in your group's chat." (`send` in
  `apps/magnets/index.js`).
- **Changed since you last looked.** Keep what this person last saw in
  `localStorage`, inside `try`, as a convenience only, and outline what's
  new since, with a visually hidden "new" for screen readers and no motion
  under `prefers-reduced-motion` (`answered` and `mark`).
- **A warm outage.** When no computer answers, keep the last answer on
  screen, read-only, in svrngs's goodnight colors, never a blank (`draw`).
- **Nothing lost.** Starting over keeps the old one where anyone can put it
  back ([keep, don't clear](database-patterns.md#keep-dont-clear)).

## The reference

This is everything an app in a folder can ask of svrngs. A call here never
changes or goes away; new ones may be added. That holds within a major
version of the contract: a break, which is exceedingly rare, is a new
major, announced long before with a known way to move. svrngs's source declares all
of it in one file, [`contract/svrngs.yaml`](../../contract/svrngs.yaml),
in OpenAPI 3.1, with the headers your server gets. svrngs's own code,
on a computer and on a phone, takes its names from there, and a generator
for your language can read it too. Every answer svrngs gives your app says
which version of that file it follows, such as `0.1`, in
`x-svrngs-contract`.

To build against one version, use its file in `contract/released/`, such
as `1.0.yaml`: from 1.0 on, each version svrngs releases is kept there as
it shipped. In `1.4`, the 4 grows when something is added, which your app
can ignore; the 1 grows only when something is taken away, after it's
listed under [What's going](#whats-going).

| Call | Gives | Refused with |
|---|---|---|
| Files beside `index.html` | Each file, as the version this person accepted | the browser, for anything from another server or written inside the page |
| `GET svrngs/acts` | This app's entries, and `you`, `you_key`, `group`, `people`, `spans`, `page`, `link` | `closed` outside the group |
| `POST svrngs/acts` | One entry, signed as the person: `{op}`, or `{corrects, op}` for one of its own | `closed` for a reader or another app's entry; `limit` past the count; `path` for anything else |
| `POST svrngs/sql` | With a `schema.sql` beside `index.html`, the app's own database in the group: `{sql, params}`, one read, gives `{rows, more}`; `{write: [op, ...]}`, each op `{insert: <table>, row}`, `{update: <table>, key, set}` or `{delete: <table>, key}`, writes rows by key as the person and gives `{count}`. A read says `syncing: true` while this computer's copy hasn't caught up. It never reaches the record | a word below, with the database's own finer word in `refused` and `words`, as the table after the words says |
| `GET svrngs/sql?q=` | That read's `{rows, more}` as an event stream, now and again each time they change; with `&ended`, a last `event: ended`, `{error, kind}`, says why one ended | as the read above |
| `GET svrngs-reads` | The lends this person said yes to: `kind`, `name`, `lender`, `address`, `stop`; `new`, `unanswered` | `closed`, `unlent`, `away` |
| `GET svrngs-lend/<label>/<path>` | That lend's answer at that path, rebuilt: JSON, plain text, JPEG, PNG or WebP | `unasked`, `stopped`, `closed`, `away`, `limit` |
| `POST svrngs-lend/<label>/<path>` | A send, JSON, where that lend's `sends:` row says and its person ticked it; answered as a read is | `unasked`, `stopped`, `closed`, `away`, `limit` |
| `POST svrngs-reads/<label>/svrngs-stop` | This person's yes to that lend taken back, as Stop on their home page does | `closed` |
| `GET svrngs-to?lender=&lend=` | One lend of this group, opened; with `whether`, only whether it opens | `unlent`, `away`, `closed` |

The limits:

| Limit | Most |
|---|---|
| One entry | 64 KiB |
| Entries an app writes as one person | 200 entries at once, then one every 18 seconds |
| Reads of one lend by an app as one person | 600 reads at once, then 10 a second |
| What an app sends a lend at once | 1 MiB |
| Reads of an app's database by one person on a computer | 3,600 reads at once, then one a second |
| Subscriptions to an app one person keeps open on a computer | 8 open at once; a ninth ends the oldest |
| An app's database on each computer | 64 MiB, shared evenly by the group's keys |

The database's numbers, the last three rows, are still settling: one may
change before the contract promises it.

When svrngs answers in place of your app or your lent server, its answer
carries `x-svrngs-refused` with one of these words; your own answers never
do. Each word has one status, the same wherever svrngs says it.
A program gets JSON, `{"error": "...", "kind": "..."}`, the words in `error`;
a browser tab gets a page of the words. Where svrngs has a finer word, it's
in `refused` beside them (the record's `not_yours`, say), and anything else
it says, such as the group's `namespace`, is beside them too.

| Word | Status | What happened | What to do |
|---|---|---|---|
| `away` | 502 | The lending computer, or the service on it, didn't answer | Try again later; say whose computer is off |
| `pass` | 403 | What a phone showed doesn't open the lend now | Open it again from the group's page |
| `unvouched` | 403 | A library didn't take a borrow link's pass, though it still lends to that group | Check that this computer sets its date and time automatically, then try again |
| `closed` | 403 | Not open to this person, or not from where it asks | Ask only your app's own address, as someone in the group |
| `unlent` | 404 | Nothing is lent by that name | Read `svrngs-reads` again for what's lent now |
| `path` | 400 | A request svrngs can't read, or a path no lend can be asked | Send `{op}` or `{corrects, op}`, or ask another path |
| `full` | 503 | As many people as the lend allows are using it | Try again when someone stops |
| `fault` | 500 | The computer answering can't read its own copy | Try again later; its person sees why with `RUST_LOG=debug` |
| `unasked` | 403 | This person hasn't said yes to your app using the lend | Send them to open your app from their home page |
| `stopped` | 403 | This person stopped your app using the lend | Say so; they can say yes again from their home page |
| `removed` | 403 | This person was removed from the group | Nothing; they're no longer in it |
| `ended` | 403 | This guest's visit ended | Nothing; the visit is over |
| `limit` | 429 | Your app wrote, or read a lend, faster than the limits above | Wait the `Retry-After` seconds; look for a loop |
| `share` | 429 | The lending computer has used its share of a shared relay, such as `relay.svrnme.sh`, and this answer is a range or over 8 MiB | It clears when the lending computer's connection to that relay ends; a film plays on the lender's WiFi, or through the group's own relay |
| `using` | 503 | The person who lends it is using it themselves for now; `back` says when (`{"at": <Unix seconds>}`, or `"done"`: until they say) | Wait until then; the same address works again after |
| `kept` | 403 | A path the lend keeps back, or a file of its code its lender doesn't show | Ask another path; read the list of files for what's shown |
| `gone` | 410 | What was asked is gone for good: a group an older svrngs made, or a file past its time | Don't ask again; say it's gone |
| `unproven` | 401 | A program asked this computer's svrngs without the code made for its connection | Ask through `svrngs ask <route>`, or `apps/client/svrngs.mjs` |
| `room` | 507 | Your app's database is as large as an app's may be on this computer | Keep less: archive or delete rows people are done with |
| `unheld` | 503 | A phone holds no pass for the lend now, as after it restarted | Open it again from the group's page |
| `older` | 503 | The lending computer runs an older svrngs, so what a phone wrote is kept and reaches the group later | Say it's kept; it reaches the group when a computer on the new svrngs is on |
| `unsaved` | 503 | A phone hasn't saved a file of your app and couldn't fetch it | Open the app once while online |

`svrngs/sql`'s finer words, each in `refused` beside the word it's said
with:

| Refused | Word | What happened |
|---|---|---|
| `not-a-read` | `path` | SQL that writes, sent as a read: a write names its rows by key |
| `form` | `path` | A body or an op the form doesn't take |
| `not-allowed` | `closed` | The SQL reaches past your app's own tables |
| `too-long` | `path` | The query ran past the most it may, and was stopped |
| `sql` | `path` | SQLite couldn't run it |
| `unbuilt` | `fault` | This computer's svrngs was built without cr-sqlite, so it keeps no app's database |
| `fault` | `fault` | This computer couldn't |
| `not-here` | `unlent` | This computer keeps no database of your app in this group |
| `unkept` | `path` | A value or a table the database doesn't keep |
| `schema` | `fault` | Your app's `schema.sql` makes no database |
| `not-yours` | `closed` | A write that changes or deletes another person's row |
| `full` | `room` | Your app's database here is as large as an app's may be |
| `too-large` | `path` | A write past 65 KiB, the most `svrngs/sql` takes at once |
| `reads` | `closed` | An app that reads friends' lends writes nothing in the group's database |
| `elsewhere` | `closed` | A write from a device other than this computer |
| `limit` | `limit` | Your app read or wrote faster than an app may here |
| `unsigned` | `closed` | The phone's signer for the group didn't sign the write |

### What's going

Something an app or a program relies on goes only with a new major
version, and never on a timer. First it's marked in
`contract/svrngs.yaml` (`deprecated: true`), with the day and how to move
off it, and kept working where it still can. Each answer to a route
that's marked carries `Deprecation`, that day as `@<Unix seconds>` (RFC
9745), and a `Link` to this table, `rel="deprecation"`. `Sunset` comes
only once a release that takes it out is named. svrngs counts who still
uses each on each computer, and its person's home page says so under
Security, with how to move off it; the count goes nowhere else. `svrngs
check` warns where your service's description or docs name one.

| Going | Since | How to move off it |
|---|---|---|
| `GET /v1/folders` | 2026-10-10 | Read each group's folders from `GET /v1/groups`, its `folders`. The files' hashes and the endpoint that served them went with streaming, and nothing serves them now. |
| `x-svrngs-stand-in` | 2026-10-21 | Nothing sends it, and the door swaps no stand-in for a secret: the sign-in hook it served is gone. Sign people in with svrngs instead, by OpenID Connect, or key what is theirs by `x-svrngs-key`, the same on each of their devices. |

## Or lend a server on a port

Some apps need a process: a server on your computer, which you lend. It
opens while your computer is on, and the folder-app rules above don't apply
to it. [Bring a folder or lend a program?](choose-an-app.md) helps you
choose.

![The two shapes: a lent server goes with its lender and opens while that computer is on; a carried folder, an index.html under apps/ in the group's folder, is served by every computer and reads and writes svrngs/acts.](../diagrams/guide/build-shapes.svg)

### What your server gets

![A request from Bo's browser reaches Ana's computer, which strips any x-svrngs- header sent and sets x-svrngs-key, x-svrngs-person and x-svrngs-user before your app on 127.0.0.1:4400 sees it; entries your answer names in x-svrngs-append are signed by Bo's own computer into the group's record.](../diagrams/guide/build-headers.svg)

Every request that comes through svrngs carries headers saying who's
asking. Any `x-svrngs-*` header the browser sent is stripped first, so
they can't be forged through svrngs.

| Header | What it is | Use it to |
|---|---|---|
| `x-svrngs-key` | the person, by their first key in the group; the same from all their devices | **key** anything that's theirs |
| `x-svrngs-person` | their name, as the group knows it; two people can share one | **show** who they are |
| `x-svrngs-user` | an account name: their name kept to its ASCII letters, digits, `-` and `.` (`person` if none is left), then `-` and the first 16 hex of their key, e.g. `Ana-3f9c0a1b2c3d4e5f` | name an account in an app that makes accounts |
| `x-svrngs-device` | the device asking | tell one person's devices apart |
| `x-svrngs-label`, `x-svrngs-pages` | where your app is lent, and the page of each group the asking device is in that your lend reaches | write a link into your app |
| `x-svrngs-app` | the app page asking for them, by its label, when their pass names one | tell which app asks |
| `x-svrngs-declared-share-bps` | their share of the upload you declared with `--upload`, in bits a second, unless they seem to be at your home | size what you send them |
| `x-svrngs-terms` | where it counts or reads something (it says so itself, below, or was lent with `--counts` or `--readings`), the allowances and conditions its lender set, as JSON, read at this request | hold each person to them yourself: svrngs counts none of your units |
| `x-svrngs-vouched`, `x-svrngs-ask` | on an ask a library's key vouched for, in place of who's asking: that key, and a mark of the ask when its client sent an `Idempotency-Key` | serve a library's borrowers; answer an ask sent again once |
| `x-svrngs-approval` | on a command a group must also agree to, each of that group's approvals it was let in on, as `<group>=<approval>` apart by spaces; each is checked again just before the command reaches you | note which approval each command ran on |
| `x-svrngs-contract` | the version of svrngs's app contract the lending computer follows, such as `0.1` | check it's a version you know |
| `x-forwarded-host`, `x-forwarded-proto` | the browser's address and scheme, only if your lend signs people in with svrngs or was lent `--tells-origin` | write a full link to your app |

### Say what it counts and takes

If your server counts something per person, reads something it waits on, or
takes exact commands, say so yourself and its lender sees it when they lend
it from their home page, with nothing typed. Link a JSON description from
`/` (`Link: </svrngs.json>; rel="service-desc"`, RFC 8631) and put this in
it, unauthenticated:

```json
{"svrngs": {"v": 1,
  "counts": ["tokens"],
  "readings": [{"reading": "model.idle_seconds", "says": "time since you last used the model", "unit": "minutes", "per": 60}],
  "governed": {"v": 1, "resource": "printer", "reads": ["/status"],
    "commands": [{"verb": "set_temperature", "key": {"name": "celsius", "unit": "celsius", "min": 0, "max": 260, "step": 5, "may_lower": false}}]}}}
```

Each part is optional. `says` and `unit` are how its lender reads a reading
(up to 64 characters each), and `per` is how many of your own count make one
of that unit. Its lender then chooses, before anyone can use it, each
person's allowance of what it counts and which group must also agree to its
commands; svrngs never chooses for them. A description it can't read is
refused, never taken as none. `apps/model-adapter` and `apps/airlock-sim` say
theirs this way.

Run with `--state`, `apps/airlock-sim` is a step controller: a group
approves a registered work step by its number, and it runs that step
once. Only it adds to its journal: every line is signed by a key it
keeps in a folder open to you alone, two copies can't run on one
journal, and when anything else writes there it takes no more work
until you look. Anyone who can read that key, you or an administrator
of the computer, can still sign as it ([its README](../../apps/airlock-sim/README.md)).

Key on `x-svrngs-key`, show `x-svrngs-person`. Never key on the name. A
guest arrives as `Sam (Kim's guest)`, with a key of their own and an
`x-svrngs-user` ending in `.guest`. svrngs writes the name as UTF-8 bytes;
in Node, read it with `Buffer.from(value, 'latin1').toString('utf8')`.

Here's `hello.mjs`. It greets each person by name and counts their visits:

```js
// hello.mjs: greets whoever opens it, and counts their visits.
import http from 'node:http';

const visits = new Map(); // x-svrngs-key -> visits, kept while it runs

// svrngs writes the name as UTF-8; Node reads header bytes as latin1.
const told = (req, name) => {
  const v = req.headers[name];
  return v ? Buffer.from(v, 'latin1').toString('utf8') : null;
};
const esc = (s) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

http.createServer((req, res) => {
  const key = req.headers['x-svrngs-key'];
  const person = told(req, 'x-svrngs-person');
  if (req.url !== '/') return res.writeHead(404).end();
  if (!key || !person) return res.writeHead(403).end('Open this through svrngs.\n');
  const n = (visits.get(key) ?? 0) + 1;
  visits.set(key, n);
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
  res.end(`<!doctype html><meta charset="utf-8"><title>Hello</title>
<h1>Hello, ${esc(person)}</h1><p>Visit number ${n} from you.</p>`);
}).listen(4400, '127.0.0.1', () => console.log('hello is on port 4400'));
```

Run it and lend it, with svrngs running:

```
node hello.mjs &
~/.local/bin/svrngs share 4400 --program hello --group <group>
```

svrngs asks *"If hello takes a password on each request, paste what it
takes in its Authorization header, then press Enter (Enter alone for
none)"*. Press Enter. It says *"You lend hello (port 4400) to House, …"*,
naming the group you gave. Bo and Cy now see **Ana’s hello** in the group's list;
Bo opens it and reads `Hello, Bo`. `svrngs unshare hello` stops lending
it. [Lend anything on a port](lend.md) covers the rest of `share`'s options.

From a script, with no terminal, `share` needs svrngs running already. It
reads the password from one line of standard input, an empty line or none
for none, so give it `</dev/null` when there is none. With svrngs not
running it shares nothing and exits 3, as `svrngs ask` does. `svrngs keep`
and `svrngs run` ask you to press Enter, so with no terminal they keep
nothing.

Bind to `127.0.0.1`, as above. Anything else on your computer can still
reach the port directly and type its own headers, the same as any localhost
service.
If your server acts on what those headers say, have it take a password on
each request and refuse a request without it. Paste the password when you
lend it: svrngs sends it with every request it lets in, and nobody you lend
to receives it. `apps/airlock-sim`'s step controller does this.

**Not ready yet?** If your server can't work until its lender gives it
something, a key or a model, answer `GET /` with status `503 Service
Unavailable` and a page saying what it needs. Once someone has opened
it, the group's list says *"Wasn’t ready when opened at 9:00 PM: open it
to see why"* beside it, and your own line under **What you lend** says
**Not ready**, until it answers `GET /` with anything else or you
restart it. svrngs never asks your server anything itself: it watches
what people's own requests get. `apps/scout/` does this.

### Keep it in the group's record

The visit count above lives in memory. To keep something with the group,
use the record.

**Write as the person asking.** Your answer names the entries in an
`x-svrngs-append` header: a JSON array of `{"group": "<group id>", "op":
{"kind": "...", ...}}`. The asker's own computer or phone signs each one as
them, before the page sees your answer; the header never reaches the
browser. svrngs files each under your lend's program, so `--program hello` writes
`hello/visit` for an `op` whose `kind` is `visit`. A header carries ASCII only, so
escape anything else in the JSON as `\uXXXX`. If an entry can't be saved,
svrngs withholds your answer and tells the person why. A program asking a
friend's lend through this computer, with its code, has those entries
written as its person only if its own ask names the lend's program,
`x-svrngs-append: <program>`.

**Read** through your own computer's svrngs with `svrngs ask`, from a
terminal or a program in any language. It prints the answer:

```
svrngs ask /v1/groups
svrngs ask '/v1/rail/log?namespace=<group id>'
```

To post, put the JSON after the route: `svrngs ask <route> '<json>'`. It
exits 1, saying why, when svrngs refuses, and 3 when svrngs isn't running.
A post to `/v1/rail/append` writes as you, but never in a folder app's
part: an entry whose `kind` starts with the name of an app in the group's
folder, such as `Money/`, or a correction of one, is refused with
`refused: "not_its_part"`. So is a yes to an app's files, which you say on
your home page.
From Python:

```python
import json, subprocess
asked = subprocess.run(["svrngs", "ask", "/v1/groups"], capture_output=True, text=True, check=True)
groups = json.loads(asked.stdout)["groups"]
```

A JavaScript program can copy
[`apps/client/svrngs.mjs`](../../apps/client/svrngs.mjs) beside its code
and ask with it: `import { ask } from './svrngs.mjs'`, then
`await ask('/v1/groups')`. It, and `apps/client/standin.mjs` for your tests,
are yours to copy under MIT or Apache-2.0, as you choose, whatever your
program's own license: the rest of svrngs is AGPL-3.0.

`/v1/groups` lists your groups by `id`; `/v1/rail/log` answers every app's
entries in the group as `ops` (yours are those whose `kind` begins
`hello/`), each with the fields [`svrngs/acts`](#what-svrngsacts-gives-you) gives an entry, the
group's own entries with no `payload`; `/v1/rail/people` lists who's in it. `apps/events/store.mjs`
reads all three in about 40 lines, and `apps/events/server.mjs` writes with
`x-svrngs-append`.

**Place a file in the group** for a while with
`PUT /v1/blob?group=<group id>&keep=<seconds>`, the bytes as its body; it
answers `{"hash": "..."}`. Any computer of the group gets them back with
`GET /v1/blob/<hash>?group=<group id>`, checked against the hash, with
`x-svrngs-holder` naming the computer that held them by its key. Each copy lapses `keep` seconds after the put,
and is gone when svrngs restarts. A refused get says `gone`, `unlent` or
`away`, with what each computer asked said in `asked`. `svrngs ask` can't
`PUT`, so put from JavaScript with `svrngs(dir).fetch` in
[`apps/client/svrngs.mjs`](../../apps/client/svrngs.mjs).

**Watch what moves through this computer's door** with `GET /v1/activity`.
It answers a line of JSON as each ask begins and again as it ends, for as
long as you keep reading, so read it as a stream: `svrngs(dir).fetch`
in [`apps/client/svrngs.mjs`](../../apps/client/svrngs.mjs) answers a body
you read as it comes. `svrngs ask` waits for a whole answer, and this one
doesn't end.

```
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"k1..."},"group":"g7d...","lend":"trees","state":"began","path":"direct"}
{"id":12,"at":"2026-12-03T19:04:05.123Z","direction":"asked-of-you","person":{"name":"Ana","key":"k1..."},"group":"g7d...","lend":"trees","state":"ended","outcome":"answered","status":200,"in":412,"out":1203441,"ms":340,"path":"direct"}
```

`direction` is `asked-of-you` for an ask of something you lend, and
`you-asked` for one this computer sent, where `lend` is the label in the
lend's address. `outcome` is `answered` with `status`, `refused` with
`refusal` (a kind from the table above, svrngs's own or the one the
lender's svrngs answered you with), `cut` when the asker left before
an answer, or `unreached` with `why` (`no-path`, `not-admitted`, `asleep`,
`late` or `failed`). `in` and `out` are the body bytes this computer received
and sent, and `ms` how long the ask took. `group` is the group's id, as
`/v1/groups` lists it; `person` is `null` when svrngs can't say who asked,
and `group` is left out with it. `path` is `direct`,
`relayed` or `unknown`. A refusal svrngs gave before passing an ask on is
one `ended` line with no `began`. If you read too slowly, a line says how
many you missed: `{"missed":14}`. No line says what was asked: there's no
path, header or body in it. Nothing is kept, so you see what happens
while you're listening. The feed's fields are still settling: one may
change before the contract promises it.

### Ask for a yes before another app uses yours

Lend with `--ask` and your words, and no other app can use your lend for a
person until that person says yes:

```
svrngs share 4500 --program notes --ask "your notes" --group <group>
```

An app lent with `--reads notes` finds yours at `/svrngs-reads` on its own
address, with an `ask` address. It sends the person there, adding
`&back=<its path>`. Their home page, or the group's page on their phone, asks them,
and sends them back. Each yes is listed under **Security**, with a
Stop. Your own pages are never held back. Without a yes, svrngs refuses the
app with `x-svrngs-refused: unasked`; after a stop, `stopped`.

### Sign people in with svrngs (OpenID Connect)

If your app already speaks OpenID Connect, lend it with
`--sign-in-with-svrngs` ([how](lend.md#sign-people-in-with-svrngs)). Each
person is signed in as themselves with nothing typed. The token says `sub`
(their `x-svrngs-key`), `name`, `preferred_username` (their
`x-svrngs-user`) and `groups`, `["member"]` or `["guest"]`. It has no email
address, because svrngs has none.

### Tell svrngs's answer from your server's

Whenever svrngs answers in your server's place, its answer carries
`x-svrngs-refused` with one of the words in [the reference](#the-reference),
and `x-svrngs-contract`, the version of the contract it follows. svrngs
takes either header off your server's own answers.
The loopback API (`svrngs ask`) answers programs only, never a page in a
browser. Each of its routes that `contract/svrngs.yaml` names answers with
`x-svrngs-contract`, and its other routes, svrngs's own, without it.
`svrngs ask /v1/contract` prints the file as this computer's svrngs holds it.

### Make your service explain itself

A program that opens your lend, an agent among them, has to learn how your
service is used. Tell it: describe your service, serve the description,
link it from `/`, and check.

**Describe it from your code.** The library that already knows your
routes and types can write the description for you: in Python, JavaScript,
Go, Rust, Java, C# and most other languages, your web framework has an
OpenAPI setting, or a library beside it reads your handlers. A description
made from your code changes when your code does; one written by hand
drifts. Make it OpenAPI 3.1, or 3.2 if your service streams Server-Sent
Events.

Leave `servers` out, or write a path such as `/api`: people reach your
service at its lend's address, not yours. Words help whoever reads it: a
title, what the service does in a line, and a summary on each operation.

With no such library, write the file by hand. A device, or a bridge to
one, can serve a W3C Thing Description instead.

**Serve it and link it.** Put the links on your answer to `GET /`, as a
header:

```
Link: </openapi.json>; rel="service-desc", </docs>; rel="service-doc", </health>; rel="status"
```

`service-desc` is the description, `service-doc` is docs for people, and
`status` says whether your service is up. A static site that can't set a
header puts the same links in its page:
`<link rel="service-desc" href="/openapi.json">`. Each link is a path on
your service: `/openapi.json` works, and `http://127.0.0.1:8000/openapi.json`,
another address, or a link with `anchor` is dropped. Links on any answer to
`/` count, a 404 or a redirect included.

When you lend it, svrngs reads these links once and lists them with your
lend in `/v1/lends`, as `links`, with when it read them, so a program finds
them in the list it starts from, without asking your service. svrngs never
keeps or serves the description itself. Share it again after you change the links.

Two habits help a program use your service well. When you refuse a
request, say what would work: answer with a Problem Details body (RFC 9457)
that names the right path or method, not a bare 404. And where a write can
be previewed, offer a preview, as a plotter's `GET /paper.svg` shows the
page before and after a drawing.

**Check it:**

```
svrngs check 8000
```

It asks your service what a lend's door would, with the headers a door
sets for a person (here a made-up Ana: `x-svrngs-person: Ana`, her
`x-svrngs-key`, `x-svrngs-user` and the rest), and says for each line
whether it passed, failed, couldn't be judged, or never ran, with the fix:

| Line | What it asks |
|---|---|
| answers at / | `GET /` answers; a 503 is not ready, as svrngs reads it, and nothing more is asked |
| linked | its links are paths on your service; with no description linked, whether one sits where frameworks put one, or whether you show its code |
| x-svrngs-append | each answer that names entries names a JSON list svrngs can read, `[{"group": …, "op": {"kind": …}}]` |
| going | your description and docs name nothing in "What's going"; one that does is a warning, never a failure |
| service-desc, service-doc, status | each answers |

It lists each ask beyond `/` and your links before sending it, and never
sends a write, so entries your service names only on a write are read
when a person asks, and `x-svrngs-append` says never-ran. It asks whether your description is there, not what it
says: to test that your service answers as it says, run a tool such as
Schemathesis on a copy of your service. Its report is on standard output
whatever it finds. It
exits 0 when nothing failed, 1 when something did, 3 when it couldn't judge
(nothing answered, `/` answered 503, or `/` or a link answered an error or
didn't answer in time), and 4 when your service links no description and you don't show
its code. A
description is your service's own words. Your lend's terms, what it keeps
back and who may open it, still decide what reaches your service.

### Or show its code

A program that reads code, as most agents do, learns how your service is
used from the code itself. When you share a port at a terminal, svrngs asks
whether to show its code to the groups you lend it to, suggesting the folder
your program runs from, unless that sits directly in your home folder,
as Documents or Desktop do: then it asks you to name one. It
sums up what it would show and what it holds back first; `l` lists every
file it would show, `y` shows them, and Enter alone keeps your code to
yourself. On your home page, the lend's own page has a part, Its code, that
asks the same: name the folder, and See what would be shown lists every
file and what it holds back; Show this code says yes to that list alone. If
the folder changed while you read it, nothing is shown and the new list
takes its place.

With no terminal, as when an agent shares it, nothing is shown: svrngs
keeps the folder it would suggest as a suggestion, owner-only and never
sent to anyone. On your home page the lend's line ends `· code suggested`,
and Its code opens with it, the folder filled in; your yes there, after the
list, shows it. Not now drops the suggestion, as a yes, stopping or
unsharing does.

It shows what git would: files in your `.gitignore`, a folder's history,
what a package manager installed, and files named like secrets (`.env`,
keys, `credentials.json`) are held back. So is data a program writes:
`.db`, `.sqlite`, `.sqlite3`, `.log`, `.jsonl`, `.ndjson`, `.csv`, `.sql`,
`.dump` and `.bak` files, and names ending `-wal`, `-journal` or `-shm`. So
are pictures and other binary files, links, and files over 1 MB. A password written inside
your code is not something svrngs can see: look the list over.

Nothing is copied. A member's computer asks yours for the list or a file
each time, while yours is on, on the same connection as the lend but never
through your service's port. Only the files you said yes to are read, and
only by the groups you said yes for; a file added since, or a group you lend
it to since, waits until you show it too: Show them too, or Show it to
that group too, on the lend's page, or `y` when you share again at a
terminal. Your lend's row in `/v1/lends`
carries `source`, with `files`, the route a program reads the list at,
`/v1/source?namespace=…&key=…&name=…`, and each file there has a `read`
route of its own. On the home page, Code beside your lend opens it.

| Refused | Why |
|---|---|
| closed | the person asking isn't in a group the lend reaches now, or theirs was added since your yes |
| path | the file isn't one you show, or no code is shown |
| limit | more than 120 reads of its code in a minute; wait, then ask again |
| away | the lender's computer is off |
| fault | the folder moved, or was replaced by another; stop showing it, then show it again |

To stop, press Stop showing the code on the lend's page, or share it again
at a terminal and type `stop`. Unsharing the lend stops it too. Its line in
What you lend ends `· code shown` while it is shown.

### Devices

A lend reaches a program on your own computer, or a device that runs iroh
by its ticket; any other device joins through a small bridge on a computer
running svrngs:

| Device | Joins through |
|---|---|
| speaks HTTP on your home network | a forwarder, a few lines: [`apps/forwarder/`](../../apps/forwarder/) |
| runs iroh, and prints a ticket | svrngs itself, by its ticket: below |
| USB, serial or Bluetooth | a small HTTP bridge |
| MQTT or CoAP | a raw lend (`--tcp` or `--udp`) for a group you trust, or an HTTP bridge |
| Matter or Zigbee | its controller, such as Home Assistant |

From your group, press **Share from this computer**. Copy the device’s
private `share: svrngs share <ticket> --alpn <alpn> --pair <code>` line
from its serial output into the address box. A device that already lets
this computer in can omit `--pair <code>`. Check the device ID, protocol
and groups. **Pair & share** sends the code to the device. **Share device**
uses the existing key. Check the receipt for whether this computer
and a second key could connect. A saved share can still be unreachable.
Keep the ticket and code out of chat. Stopping the share leaves the
device paired. Use the device's own controls to unpair it.

To set up a board such as an ESP32 with PSRAM from the command line,
follow these steps.

1. Flash the starter, [`apps/iroh-device-esp32/`](../../apps/iroh-device-esp32/),
   as its README says. It serves HTTP on an ALPN of its own and lets in
   one key.
2. Read its ticket off serial, and its pairing code if it prints one.
3. With svrngs running, share it by its ticket:
   `svrngs share <ticket> --alpn <alpn> --pair <code> --program <word> --group <group>`.
   svrngs sends the code once, the device lets in this computer's key from
   then on, and svrngs prints the port the device answers at on this
   computer. A device that takes no code: leave out `--pair`, and set the
   key `share` prints on the device as its README says.
4. `svrngs check <port>`.

svrngs reaches the device by its key, which the connection proves, and
lets in your group by the same rules as any lend. The device gets the
`x-svrngs-` headers and, since it lets in only your computer, can trust
them as a program on localhost does. If it lets in anyone with its ticket,
`share` says so once: keep the ticket private, or let in your computer's
key alone. A device that refuses the key, or is off, is a closed lend with
words, never a blank page. Share it again to give it a new ticket.

A device takes a pairing code this way: while it lets in no key, it
answers `POST /svrngs-pair` on its ALPN from any key, the code as a plain
text body. On its code it keeps the asker's key as the one it lets in,
forgets the code, and answers 2xx; on any other, 4xx with words that say
what to do. A code pairs once: unpairing the device, its own way, makes a
new one. svrngs lends nothing until the code is taken, and passes on what
the device answered.

A thing that runs iroh plugs in this way only if it speaks HTTP on its
ALPN. One that speaks only its own protocol, such as n0's smart fan
(irpc), can't be lent yet.

The bridge, or the device if it speaks HTTP, serves the description and the
link; svrngs serves neither. A Thing Description fits on a device as a file.

Long work, a plot, a print or a slow job, takes one shape, so a program
learns it once. Starting it answers `201 Created` with a `Location` where
its state is. `GET` there reads `pending`, `running`, `completed` or
`failed`, `DELETE` there cancels it, and an error is a Problem Details
body. Describe those paths like any other. Nothing here stops a machine in
an emergency: keep its own stop, its time limits and its hardware switch.

## Copy one to start

[Examples](examples.md) shows how to open one up, or run one, first.

- [`apps/expenses/`](../../apps/expenses/): Money, a carried app. The page
  is `index.html` and `index.js`; the arithmetic, one validator and its
  tests are in `expenses.js`.
- `kit.js`, beside every app brought from the shelf (its source is
  [`apps/kit/kit.js`](../../apps/kit/kit.js)): reads and writes
  `svrngs/acts` the way Money does, says when svrngs isn't answering, and
  reads again while the tab is open. Copy it beside your `index.js` and
  `import { el, reader, writer, poll } from './kit.js'`.
- [`apps/events/`](../../apps/events/): Events, both shapes. `index.js` is
  the carried page; `server.mjs` and `store.mjs` are a lent server that
  writes with `x-svrngs-append`.

## If something goes wrong

- *"nothing answers on port 4400 on this computer: start it, then share
  it"*: start your server first.
- *"say which program is on port 4400: `svrngs share 4400 --program <name>` …"*: add
  `--program` with a name of your choosing.
- *"svrngs answers a program here only as you: ask through `svrngs ask
  <route>`, or apps/client/svrngs.mjs …"*: your program asked without a
  code. Ask through `svrngs ask <route>`, or copy
  [`apps/client/svrngs.mjs`](../../apps/client/svrngs.mjs) beside your
  program and ask with it.
- *"svrngs doesn't take its token from a program any more: …"*: your
  program sent svrngs's token. Ask the same way instead, and never send the
  `token` file's text to anything.
- *"the record is served to this computer's apps, not to a page in a
  browser"*: call the loopback API from your server, not from page code.
- *"an act is JSON, {op} or {corrects, op}"*: your `POST` to `svrngs/acts`
  wasn't that shape.
- *"guestbook is writing faster than an app may here, about 200 entries an
  hour, because every member keeps each one for good. It can write again in
  18 seconds."*: your `POST`s to `svrngs/acts`, or `x-svrngs-append`
  entries, reached the limit. Look for a loop that writes. To save on every
  change, wait for a pause first.
- *"This app is reading films faster than an app may, about 600 times a
  minute, because Sam’s computer serves it. It can read again in 1 second.
  Read once and keep the answer, rather than on a timer."*: your app's reads
  of one lend reached the limit. Look for a loop or a timer that reads.
- *"Ana’s hello writes only its own part of the group’s record, so it was
  not saved."*, or *"… wrote in a group you and its lender are not both in,
  so it was not saved."*: an `x-svrngs-append` entry corrected something
  outside your app's own part, or named the wrong group.
