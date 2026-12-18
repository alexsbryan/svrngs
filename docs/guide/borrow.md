# Lend to a group you're not in, and borrow from a library

A library, a makerspace or a friend with a big computer can lend something it runs, such as a model, to a whole group it isn't part of. The library makes one link for that group and sends it. Each member pastes the link once on each of their computers and opens the lend from their home page. The library never learns who is in the group, and the group never sees the library's files or who else borrows.

Below, Elm Street Library lends its `model` to Film Club and to Waller Block.

## What to know first

**They use all of it.** The group uses the lend as your own group does: everything but what you keep back. If it signs people in, as Jellyfin does, make each of them an account in it.

**The link is the key.** Anyone the link is passed to can use the lend as the group until the library stops it, including someone the group removes. The library can stop only a whole group's link, not one person. When a group wants someone out, the library presses **New link** and sends it, and everyone in the group pastes it again.

**On a phone, too.** A member pastes the link once on the group's page on each phone, as on a computer.

**The library's computer has to be on.** No member's computer has to be.

## Lend to a group (the library)

1. Lend the program first, as [Lend something you run](lend.md) says.
2. On This computer, under **What you lend**, press **Configure** on its line. Under **Lend by link** it says: *"Anyone with the link can use model, with the same limits."* Its **?** says more: *"Like a library: say a book club you’re not in wants model. Type Book club below, send them the link, and they use it as you lend it, never your files, your other programs, or who else borrows it. Stop it here any time."*
3. Type **The group’s name:** `Film Club`, and **Your name or your library’s, as they will see it:** `Elm Street Library`. Press **Lend to a group**.
4. Press **Copy the link** and send it to someone in Film Club, who posts it where the group talks.

Each group gets a link of its own; your name stays filled in for the next. For a group you're in yourself, tick it under **Who can open it** instead: the page makes no link for it.

Each group then has its own line on model's page, under **Groups with a link to model**, such as *"used from 6 computers, last used 3 minutes ago"*. It never names a person.

- **Limit how many at once.** Type a number in **At once:** on Film Club's line and press **Set**. It counts computers, not requests. Empty means no limit.
- **Stop lending.** Press **Stop lending**, then **Yes, stop lending**. Film Club's open answers end within about a second; Waller Block's go on. The page says *"Film Club can no longer use model. 1 answer was stopped. Waller Block is unaffected."* The old link stays stopped for good. Until then, a long download or a model's long answer is never cut off part way.
- **New link.** It stops the old link and makes a fresh one in one press: *"Film Club’s old link no longer works."*, then *"Send Film Club this link: …"*

## Borrow (each member of the group)

1. Copy the link from where your group talks.
2. On your home page, choose **Join a group**, and paste it into **The link someone sent you:**. The page says *"model, lent to “Film Club” by “Elm Street Library”."* The names are what the link says.
3. Under **Lent to your group**, press **Open model**. It opens in a tab of its own.

On a phone, open your group's page, paste the link into **A link a library sent your group:** and press **Add**. The page says the same line, and **Open model** opens it.

The link stays on that computer or phone until the library sends a new one. To take it off, press **Remove** beside it; the library isn't told. To bring it back, paste the link again.

The library is told your computer's key and its address, as any computer it talks to is. It's never told your name or who else is in your group.

If every computer the library allows is busy, you'll see *"Everyone Elm Street Library lets Film Club have at once is using model. Try again in a moment."* Nothing waits in line.

If your computer's clock is off, you'll see *"Elm Street Library did not take this computer's ask for model, though it still lends it to Film Club. Check that this computer sets its date and time automatically, then try again. If it goes on, tell Elm Street Library."*

If the library stopped the link, the row says *"The library this link names, “Elm Street Library”, does not take it for “Film Club”: it was stopped, or never lent. Ask them for a new link."* Paste the new link they send, and it takes the old one's place.

## From a terminal

The library makes a group's link:

```
svrngs trust model --name "Film Club" --from "Elm Street Library"
```

```
model is open to whoever holds a pass from Film Club.
Film Club can use model, as lent; they cannot see your files, your other programs, or who else borrows it. Anyone they pass the link to can use it too, until you stop it: `svrngs unshare model --key "Film Club"`. Send Film Club this link:
svrngs://borrow/…?lend=model&from=Elm+Street+Library&to=Film+Club
```

`model` has to be a web page lent from a port. It can be lent to none of your own groups: `svrngs share 8080 --program llama-server --name model` with no `--group`, then `trust`. One link per group; for a new one, stop the old first:

```
svrngs unshare model --key "Film Club"
```

```
A pass from Film Club no longer opens model.
```

then run `svrngs trust` again.

A member keeps the link on their computer:

```
svrngs borrow 'svrngs://borrow/…?lend=model&from=Elm+Street+Library&to=Film+Club'
```

Put the link in single quotes: it has a `?` and `&` in it. A link cut short is refused: *"That is not a whole borrow link; copy all of it, to the end. A group's link joins with `svrngs join <link>`"*. The lend then opens from the home page, as above.
