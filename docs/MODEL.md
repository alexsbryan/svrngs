# How svrngs works, on one page

A group keeps its own record on its members' computers, and people lend
their friends what runs on their computers. For anything you open in
svrngs, three questions tell you what to expect:

1. **Who can use it, and who can take that away?**
2. **What survives if a computer goes away?**
3. **What answers when you open it now?**

To use svrngs, start with the [guide](guide/README.md). This page is for
the curious and for anyone adding to svrngs.

## Who can use it

**The group decides who is in it.** Each person has an identity in the
group, separate from their display name, and each of their devices is
linked to it. One person, the group's keeper, decides who is removed:
whoever made the group, until they hand that on. Anyone else can ask them. A removal cuts the person off
everywhere in that group as soon as the serving computer hears of it,
including connections already open. It doesn't erase what they already
have, and it doesn't touch their other groups. See
[Who's in your group](guide/people.md).

**The lender decides who can use what they lend.** You choose which of
your groups can open it, and you can let a guest in for a visit. A
[library link](guide/borrow.md#what-to-know-first) is different: anyone
holding it can use the lend, so removing someone from the group doesn't
take it from them. The library makes a new link to cut the old one off.
An app the group shares goes to that group, and no one host picks a wider
audience for it.

**You decide what may act as you.** Each of your devices signs its own
actions. An app can't use a friend's service as you unless you allow it
and the friend's service allows it too, and a yes to reading doesn't
cover sending. **This computer** on your home page lists your devices and
the apps you've allowed, under **Security**, and anything you've opened
with **Connect** or on your WiFi, under **On your network**. Opening something for a TV doesn't make the TV one of your
devices.

**An app learns who is asking, nothing more.** A lent program gets your
name and an ID that stays the same within the group; a guest shows up as a
guest, and a library borrower as the library link. The app still decides
what to do with that, including asking for its own sign-in.

A link or QR code carries one thing: an
[invitation](guide/people.md#invite-people) adds a person,
[adding a device](guide/people.md#add-your-phone-or-another-computer)
adds a computer or phone for someone already in, a
[visit](guide/people.md#have-a-guest) lets a guest use what you lend
without joining, and a library link opens one lend. An app's ordinary
address only finds the app; it grants nothing by itself. See
[A group, and its link](guide/how-it-works.md#a-group-and-its-link).

## What survives

| What | Where it lives |
|---|---|
| **The group's record** | Every member's computer keeps a copy of the group's signed entries, and they agree on what counts. Each app reads its own part. |
| **[The group's folder](guide/folders.md)** | Synced across the group's computers. A computer can know about a file before it has the bytes. If two people edit the same file before syncing, both copies are kept. |
| **[An app's database](guide/database.md)** | One per app per group, kept on the computers of people who accepted the app. Copies merge when they reconnect, so one can be behind for a while. |
| **What a lent program keeps** | Stays with that program. Lending it copies nothing. [Give](guide/games.md#keep-a-game-for-the-group-with-give) saves a game's snapshots to the group's folder so another member can host it. |

Something you write is on your computer first and reaches the others when
they connect. It survives losing your computer only once another computer
has it. A phone holds its own key and can sign things, but it doesn't keep
a full copy of the group's record.

## What answers

**A group's app** can be served by any member's computer that is on and
has it. A new version from another member waits for your yes before it
runs as you. If the app has a database, it needs a computer that keeps
that database.

**A lend** answers only from the lender's computer, while that computer is
reachable and the program is running. Lending doesn't start the program,
and stopping lending doesn't stop it. If a different program later answers
on the same port, it doesn't automatically get your friends' traffic.

The group's relay carries connections between computers that can't reach
each other directly. It doesn't decide what is lent or who is let in.
A phone reaches pages through a computer in the group; it can't use a
game's raw port or a library link today.

## Three examples

| | Who can use it? | What survives? | What answers? |
|---|---|---|---|
| **Magnets**, a board app in House | Members of House, as themselves. | The board is in House's app database. Copying the app to another group doesn't copy the board. | Any House computer that has it. |
| **Sam's Jellyfin** | Whoever Sam lends it to; Jellyfin can still ask them to sign in. | Sam's library and watch history stay in Sam's Jellyfin. A film a friend opens stays on the friend's computer while the lend lets them in, a day at most after they last open it. | Only Sam's computer. When Sam's computer sleeps, the link still works but nothing answers. |
| **A game kept with Give** | The group chooses who hosts; the host lends the game to the group. | The latest snapshot that reached a computer still around, which may be older than the last session. | One host at a time. A raw game needs **Connect** again on the new host, at the address it gives. |

## Adding to svrngs

Apps are built on the [same public pieces](guide/build.md) as the
examples. When you design a feature, answer the three questions for it:
who can grant and take away access, what survives a lost disk, and whether
a saved address still works after a move.

[Design](DESIGN.md) has the rules behind these answers,
[Architecture](ARCHITECTURE.md) says where they live in the code, and
[Plan](PLAN.md) says what comes next.
