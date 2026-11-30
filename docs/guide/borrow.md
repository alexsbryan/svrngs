# Lend to a group you're not in, and borrow from a library

A library, a makerspace or a friend with a big computer can lend something
it runs, such as a model, to a whole group it isn't part of. The library
makes one link for that group and sends it. Each member pastes the link
once, on each of their computers, and opens the lend from their home page.
The library never learns who is in the group, and the group never sees the
library's files or who else borrows.

Below, Elm Street Library lends its `model` to Film Club and to Waller
Block.

## What to know first

**The link is the key.** Anyone the link is passed to can use the lend as
the group until the library stops it. That includes someone the group
removes. The library can't stop one person, only a whole group's link.
When a group wants someone out, the library presses **New link** and
sends the new link, and everyone in the group pastes it again.

**Phones don't borrow yet.** A phone has no way to reach a library today.
Members use a Mac or a Linux computer with svrngs on it.

**The library's computer has to be on.** No member's computer has to be
on for another member to use the lend.

## Lend to a group (the library)

1. Lend the program first, as [Lend what you run](lend.md) says.
2. On your home page, under **What you lend**, press its line to open it.
   It says: *"Lend model to a group you’re not in, by a link. They can use
   model as you lend it. They cannot see your files, your other programs,
   or who else borrows it. You can stop it any time. Anyone they pass the
   link to can use it too, until you stop it."*
3. Type **The group’s name:** `Film Club`, and **Your name or your
   library’s, as they will see it:** `Elm Street Library`. Press **Lend to
   a group**.
4. Press **Copy the link** and send it to someone in Film Club. They post
   it where Film Club talks.

Each group gets a link of its own. Your name stays filled in, so Waller
Block's link is one name and one press away.

The link is for a group you're not in. For a group you're in on this
computer, check its box under **Who can open it** instead; if you type
its name here, the page says so and makes no link.

If you lent the model with an older svrngs, or answered no when it asked
whether apps could send to it, the row says *"People who borrow model by a
link can open it but can’t send to it yet, so its chat won’t answer
them."* Press **Let them send**. The links you've given out stay the
same. The trade: apps your friends open can then send to it too, each
only after the friend who opened it says yes.

Each group then has its own line on the row, such as Film Club's *"used
from 6 computers, last used 3 minutes ago"*. It never names a person.

- **Limit how many at once.** Type a number in **Computers Film Club may
  use it from at once:** and press **Set**. It counts computers, not
  requests, and it's empty until you fill it in: with no number, there's
  no limit. Leave the box empty and press **Set** to take the limit off.
- **Stop lending.** Press **Stop lending**, then **Yes, stop lending**.
  Each answer Film Club has open ends within about a second, and Waller
  Block's go on. The row says *"Film Club can no longer use model. 1 answer
  was stopped. Waller Block is unaffected."* Film Club's old link stays
  stopped for good.
  Until you stop it, an answer Film Club has open runs as long as it
  takes: a long download or a model's long answer isn't cut off part way.
- **New link.** It stops the old link and makes a fresh one in one press:
  *"Film Club’s old link no longer works."*, then *"No answer was open."*
  or how many were stopped, then *"Send Film Club this link: …"*

## Borrow (each member of the group)

1. Copy the link from where your group talks.
2. On your home page, paste it into **The link someone sent you:**, the
   box under **Join a group from a link**. Nothing is asked. The page says
   *"model, lent to “Film Club” by “Elm Street Library”."* The names are
   what the link says.
3. Under **Lent to your group**, press **Open model**. It opens in a tab
   of its own. Type away.

Paste it once on each of your computers. It stays there; you don't paste
it again unless the library sends a new link.

To take it off a computer, press **Remove** beside it. The row goes, and
the lend no longer opens there. The library isn't told. To bring it
back, paste the link again.

The library is told your computer's key and its address, as any computer
it talks to is. It's never told your name or who else is in your group.

If the library set a limit and every computer it allows is busy, you'll
see *"Everyone Elm Street Library lets Film Club have at once is using
model. Try again in a moment."* Nothing waits in line.

If your computer's clock is off, you'll see *"Elm Street Library did not
take this computer's ask for model, though it still lends it to Film Club.
Check that this computer sets its date and time automatically, then try
again. If it goes on, tell Elm Street Library."*

If a chat with the model gets no answer and says *"model can only be read
here so far, so it can’t answer you yet. Ask whoever lent it to allow
sending to it; your link stays the same."*, tell the library. They press
one button, and you paste nothing again.

If the library stopped the link, the row says *"The library this link
names, “Elm Street Library”, does not take it for “Film Club”: it was
stopped, or never lent. Ask them for a new link."* in place of **Open
model**. Paste the new link they send, and it takes the old one's place.

## From a terminal, for scripts

The library makes a group's link:

```
svrngs trust model --name "Film Club" --from "Elm Street Library"
```

```
model is open to whoever holds a pass from Film Club.
Film Club can use model, as lent; they cannot see your files, your other programs, or who else borrows it. Anyone they pass the link to can use it too, until you stop it: `svrngs unshare model --key "Film Club"`. Send Film Club this link:
svrngs://borrow/…?lend=model&from=Elm+Street+Library&to=Film+Club
```

If the group can't send to the model yet, the command says so before the
link, with the `svrngs share` line that asks you again; type `y` at *"Let
apps send?"* and the link stays the same.

Name a group you're in on this computer and no link is made: the command
says so, with the `svrngs share … --group` line that lends it to that group.

`model` is the lend's name: it has to be a page lent from a port. Its
`share` can have no `--group`: `svrngs share 8080 --program llama-server
--name model` lends it to no one yet, and `trust` opens it to the group's
link. A second link for the same group is refused: *"model has a link for
Film Club already. To make a new one, stop the first with `svrngs unshare
model --key "Film Club"`, then run this again"*.

The library stops a group's link:

```
svrngs unshare model --key "Film Club"
```

```
A pass from Film Club no longer opens model.
```

A new link for Film Club is that, then `svrngs trust` again.

A member keeps the link on their computer:

```
svrngs borrow 'svrngs://borrow/…?lend=model&from=Elm+Street+Library&to=Film+Club'
```

```
This link says it lends model to “Film Club” from “Elm Street Library”; it opens on this computer now.
Anyone with the link can use model as “Film Club”: pass it only to your group. The page it opens is served by whoever made the link.
```

Put the link in single quotes: it has a `?` and `&` in it. A link cut short
is refused: *"That is not a whole borrow link; copy all of it, to the end.
A group's link joins with `svrngs join <link>`"*. The lend then opens from
the home page, as above.
