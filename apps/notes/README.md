# Notes

Your folder of Markdown notes, opened from your phone. Notes runs on the
computer that has the folder. You open it from your group's page in the
phone's browser, pick a note, edit it, and press **Save**: the file on the
computer changes. Nothing is installed on the phone.

- **Shape:** lent. The computer with the folder runs Notes; the notes never
  leave it except to the phone that opens one.
- **Run it:** [below](#run-it), from svrngs's source with Node 24 or later.
- **How it works:** [below](#how-it-works).
- **Change it:** edit the heading in `index.html`, or `NOTE_LIMIT` in
  `server.mjs`.

## What it does, and what it doesn't

- **Online only.** The phone reads and saves through the computer, so the
  computer has to be on and awake. When it isn't, the page says it can't
  be reached; it never shows an empty folder. There's no editing on the
  phone while it's offline: keep whatever you use for that today, such as
  iCloud Drive.
- **Markdown only.** It lists and edits `.md` files, as plain text. It
  doesn't draw a canvas or board (visualOS's, for one), show pictures, or
  make new notes.
- **One note at a time, and never over a newer edit.** If the note changed
  since you opened it, on the computer or from another phone, your save is
  refused and your text stays in the box. Copy it, then open the note again.
- **Phones and e-ink.** The page is black on white, with nothing that
  moves. Your group's page, which opens it, is tested in Chromium and
  WebKit (Safari's engine). Notes has not been tried on a Boox or any other
  e-ink tablet: if yours opens your group's page, it may open this, but
  nobody has checked. If its browser clears what sites keep, you join the
  group again by link.

## Run it

In a terminal, from svrngs's source:

```sh
node apps/notes/server.mjs --vault "$HOME/Notes" --port 4410
```

Use your own folder for `--vault`. Leave it running, and lend it to your
group from a second terminal:

```sh
svrngs share 4410 --program notes --group House
```

If `share` asks which paths to keep back, press Enter: Notes has none to
keep. On your phone, open your group's page (the link you joined from,
or its icon on your Home Screen) and tap **notes**. Keep the computer
awake while you use it.

Everyone you lend it to can read and change every note in the folder. Lend
it to a group of your own, such as just you and your phone, unless you mean
to share them.

## How it works

- `index.html`, `index.js`, `answer.js` and `style.css` are the page.
  `GET api/notes` lists the notes, `GET api/note?path=` opens one, and
  `POST api/note` saves one with the version it opened.
- `server.mjs` listens on loopback; svrngs decides who reaches it, and
  sets `X-Svrngs-Key` and `X-Svrngs-Person`. A request without them is
  refused.
- It reads and writes only `.md` files inside the folder. A path with `..`,
  an absolute path, a hidden folder such as `.obsidian/`, or a link to
  anywhere is refused, and none of those is listed.
- A note's version is a hash of its bytes. A save is written to a hidden
  file beside the note, then renamed over it, so the note is never half
  written. A note written with Windows line ends keeps them.

`node --test apps/notes/server.test.mjs` runs its tests, the computer that
can't be reached among them.
