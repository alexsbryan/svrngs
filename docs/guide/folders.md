# A folder your whole group shares

svrngs can keep a folder the same on everyone's computer in a group: drop a
file in yours, and it appears in theirs.

Folders reach computers only. A phone or an e-reader can't hold a folder's
files yet: it opens what your group lends in its browser. For something
your group changes together from phones too, like a list or a board, use
an app on [the group's database](database.md).

For a folder of Markdown notes, [Notes](../../apps/notes/README.md) is an
example you run beside the folder and lend: from your phone's or e-reader's
browser you open a note, edit it, and save it to the file on your computer.
It works only while that computer is on and awake, edits only `.md` files
(not a board or canvas), and has no offline editing. It hasn't been tried
on an e-ink tablet yet.

## Use your group's folder

Every group already has one. When you make a group or join one, svrngs
says where:

```
Elm's folder is /Users/ana/svrngs/Elm: what anyone in Elm puts there reaches this computer, and what you put there reaches theirs.
```

That's `~/svrngs/<group>`, on each computer in the group. Put a file in
yours, and within moments it's in Bo's and Cy's too; a change or a delete
reaches them the same way.

The apps you bring from your home page live here too, under `apps/` ([the
apps that come with svrngs](apps.md)). Leave that folder alone unless you
mean to change an app.

## Share another folder

![Folders are matched by their last name: Ana's ~/Music/rehearsals and Bo's and Cy's ~/Band/rehearsals are one folder, while Bo's ~/Band/recordings stays Bo's own.](../diagrams/guide/folders-match.svg)

Ana's band keeps its recordings in `~/Music/rehearsals`. Ana types:

```
~/.local/bin/svrngs share --folder ~/Music/rehearsals --group Band
```

(From here on, `svrngs` means `~/.local/bin/svrngs` if your terminal
doesn't find it.) svrngs answers with the folder's name, `{"name":"rehearsals"}`.

**The folder's name is what matters.** svrngs matches folders by their last
name, here `rehearsals`. So Bo and Cy each run the same line with a folder
of that name, wherever they keep it:

```
mkdir -p ~/Band/rehearsals
svrngs share --folder ~/Band/rehearsals --group Band
```

From then on the three folders are one. What's in Ana's arrives in Bo's
and Cy's, and anything they add arrives in Ana's. A folder of a different
name is a different folder: Bo's `~/Band/recordings` would stay Bo's own.

A file that's already the same in Bo's folder as in Ana's stays as it is.
So you can copy a folder to a second computer by hand, share it on the
first, then on the second, and no `(conflict …)` copy appears.

`--group` takes your group's name, or the first 8 letters of its id when
two of your groups share a name. svrngs has to be running, and keeps the
folder in step from then on.

## A photo drop for a trip

After a weekend away, Sam, Bo and Dee each run:

```
mkdir -p ~/Pictures/lisbon
svrngs share --folder ~/Pictures/lisbon --group Trip
```

Everyone copies their photos into their own `lisbon` folder, and soon
each of them has everyone's, sent straight between their computers.

## Who can do what

- **Anyone in the group** can add, change and delete files in the folder.
  A delete is everyone's: if Bo deletes a photo, it goes from every
  computer.
- **Nobody outside the group** receives a byte of it. svrngs gives a file
  only to a computer of someone in the group, asked fresh each time.
- **Someone you remove** keeps what they already have; nothing new reaches
  them.

## When two people change the same file

![Bo and Cy both edit setlist.txt; every computer ends with setlist.txt and setlist (conflict Cy).txt, so neither edit is lost.](../diagrams/guide/folders-conflict.svg)

Bo and Cy both edit `setlist.txt` before either sees the other's change.
Neither edit is lost: one keeps the name `setlist.txt`, and the other is
kept beside it as `setlist (conflict Cy).txt`, named after whoever wrote
it. Every computer ends up with the same two files.

Your home page lists each one under the group's folder, whatever kind of
file it is, such as "setlist.txt changed on two computers". Some apps never
open a renamed copy, such as a `board (conflict Cy).json` beside a
`board.json`, so choose there:

- **Keep this one** puts that version at `setlist.txt` on every computer
  and removes the other.
- **Keep both** keeps each as a file of its own, under the names they
  have now.

Only you can choose, on your own computer's home page. Or open both, merge
them by hand, and delete the one you don't need.

An app that reads files by their exact name never sees a conflict copy.
If two people change a `board.json` that a canvas app keeps beside your
notes, the app opens `board.json` and ignores `board (conflict Cy).json`,
so one person's change goes missing from the app. Look in the folder for
`(conflict` after two people edit at once.

svrngs never writes over a file you've changed on your computer since it
last put it there.

## What never syncs

Some apps keep code in a folder and run it when you open the folder. In a
shared folder, anyone in the group could put code there that runs on your
computer. So svrngs never sends, receives or deletes an app's plugin code.
For Obsidian that's `.obsidian/plugins`, `.obsidian/themes` and
`.obsidian/snippets`, wherever the vault sits in the shared folder. Your
other Obsidian settings sync as usual. Install your plugins on each
computer yourself.

## When a computer is off

A new file reaches you once your computer and some computer that holds it
are both on. If Ana adds a song and closes the laptop straight away, Bo
gets it when Ana's laptop, or anyone else's that already has it, is on
again. Your home page says what's waiting, such as "3 files are still only
on Ana's computer. They'll arrive when it's back on."

Changes you make while svrngs isn't running aren't lost: it notices them
when it starts and sends them then.

## Stop sharing a folder

On your home page, under the folder, open **Stop sharing** and press
**Stop sharing on this computer**. Or type:

```
svrngs share --folder ~/Music/rehearsals --stop
```

This stops only your computer. Your files stay where they are, nothing is
deleted anywhere, and everyone else's folder keeps syncing. Nothing new
reaches your folder, and nothing you change there reaches them.

To share it again, run the same `svrngs share --folder … --group …` line
as before. svrngs picks up where it stopped: it sends only what you
changed meanwhile and fetches what the others changed. A file you deleted
meanwhile is deleted for everyone then, as any delete is.

Don't empty the folder to stop sharing it: what you delete there is
deleted for everyone.

## If the folder itself disappears

If a shared folder itself is gone from your computer, svrngs deletes
nothing for the group. This happens when the folder is on a disk that's
unplugged. Your home page says so under the folder. Plug the disk back
in, and syncing carries on. If you meant to stop, stop sharing the folder
instead. Emptying the folder is different: what you delete there is
deleted for everyone.

If you moved the folder to another disk on purpose, svrngs takes it for an
unplugged disk too. Stop sharing it, then share it again where it is now.

## If something goes wrong

- *"svrngs is not running on this computer: start it with `svrngs`, then
  run this again"*: type `svrngs`, or open svrngs from your Applications (on Linux, your
  applications menu), then run the line again.
- *"you are in no group called Band on this computer"*: check the group's
  name as your home page shows it.
- *"the folder was refused: … is not a folder this computer shares"*:
  `--stop` takes the folder exactly as you shared it. Your home page lists
  each one under its group.
- *"the folder was refused: … is not synced: one directory keeps one
  group's folder, and this folder or this directory is kept already"*: this
  group already has a folder of that name, or that folder is already
  shared. Your group's own folder counts, so a folder named after the group
  is taken. Rename yours, and ask the others to use the same new name.
