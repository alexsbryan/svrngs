# Drop

A place to leave a short note or a file for everyone in the group. One
file per post, up to 25 MiB. The list updates every few seconds.

- **Shape:** lent. One computer runs Drop and keeps the posts and files.
- **Run it:** [below](#run-it), from svrngs's source with Node 24 or later.
- **How it works:** [below](#how-it-works).
- **Change it:** edit the heading in `index.html` or `FILE_LIMIT` in
  `server.mjs`. For a second board, give it its own port, name, `--keep`
  folder and group.

## Run it

To try it on this computer without a group, from svrngs's source run:

```sh
node apps/drop/server.mjs --preview
```

Open the address it prints (`http://127.0.0.1:4400/`). Each preview starts
with an empty board in a temporary folder.

### Share it with your group

In a terminal, from svrngs's source:

```sh
node apps/drop/server.mjs --port 4400 --keep "$HOME/drop-hackathon"
```

Leave it running. [Make a group](../../docs/guide/start.md#make-a-group)
called Hackathon and lend Drop to it from a second terminal:

```sh
svrngs share 4400 --program drop --group Hackathon
```

Press Enter if asked for a password for the app, then confirm sharing if
asked. On the group page, under **Invite people**, show the QR code or give
friends the short address. Once they join, they open **drop** from the group's
list. There's no separate Drop account. Keep the lending computer awake.

Use a separate `--keep` folder for each group. Everyone you lend that
instance to sees the same board. After restarting Drop, its posts are
still there; if svrngs asks about the new process, use **Keep sharing it**
on the home page. `svrngs unshare drop` closes access without deleting the
board. To archive it, stop Drop and move its `--keep` folder.

## How it works

- `index.html`, `index.js` and `style.css` are the page. It posts plain
  text and a file using `FormData`, and polls for the updated list while
  open. `GET api/posts`, `POST api/posts` and `GET api/files/:id` are the
  whole API.
- `server.mjs` listens on loopback. svrngs controls who can reach it and
  sets `X-Svrngs-Key` and `X-Svrngs-Person`; the note itself cannot name its
  author. Programs on the host can connect to loopback, so this relies on
  trusting the host. The app never reads the group's record or files.
- Each post is a directory with `post.json` and, if attached, `file`.
  Drop renames the staging directory into place after writing both. It
  bounds the body before multipart parsing and gives each post its own ID.
  Files are only served as downloads. Posts and files stay on the host;
  nothing syncs to the group's folder.

`node --test apps/drop/server.test.mjs` runs the app laws. For the test
on phones and laptops, see the demo (svrn-docs `rings/demo/drop.md`).

With Playwright installed as in `web/`, `node apps/drop/lend-smoke.mjs`
uses `target/debug/svrngs` (or the binary path passed as its argument) to
make a disposable group through the public group page and relay. It runs
the file exchange in Chromium, WebKit as iPhone, and Chromium as Android.
