# Who's in your group

Inviting people, adding your own phone or other computer, having a guest,
removing someone, and leaving. `svrngs` below means `~/.local/bin/svrngs`
if your terminal doesn't find it.

![Three links let in three different people: Invite people lets in a new person, who opens the record and what everyone lends; Add your phone or another computer lets in you again; Have a guest lets in a guest, who opens only what Cy lends and never the record.](../diagrams/guide/people-links.svg)

## Invite people

On your home page, in your group's section, press **Invite people**. The
page shows one invitation three ways: a link with **Copy the link**, a
short address to read out (like `join.svrnme.sh/cedar-otter-moon-lamp-fern`)
with **Copy the address**, and a QR code for a phone's camera.

Everyone you invite joins by the same invitation, for a day. Each person
joining reaches your computer to get in, so keep it on and awake until
they're in. **Close joining** stops it letting anyone new in; everyone
already in stays. In a terminal:

```
svrngs link House
```

A new link, from there or from **Add your phone or another computer**,
ends the invitation before it. Invitations are made on a computer; the
group's page on a phone has no invite button. How the person joins is in
[Start](start.md#join-on-a-computer).

An invitation that ended still takes asks for a week. Sam opens it late:
Sam sees a code, and your group's section shows “Sam” asks to join, with
the same code. If the codes match, press **Let Sam in**, and Sam joins
with nothing more to do. Under **Invite people** you choose how many days
people can ask and how many at once; 0 days turns asking off. Someone
already in the group who opens an old invitation is told so, with a link
to the group.

## Add your phone or another computer

Ana wants House on a phone too. On the home page of Ana's computer, Ana
presses **Add your phone or another computer**, and opens the link it
shows on the phone. It joins as Ana, with no name asked. Send this link to
nobody else. In a terminal:

```
svrngs link House --device
```

On another computer, run `svrngs join <link>`, or paste the link into
**Join a group** on its home page. On an iPhone, add the page to the Home
Screen first and join from there (see
[Start](start.md#on-an-iphone-add-it-to-the-home-screen-first)).

Use this link, not an ordinary invitation, for your own devices. A phone
that joins with an ordinary link joins as a second person, even with your
name, and stays that way. If people are joining by an invitation right
now, the first press says this link ends it and makes nothing; press again
to go ahead.

To see which of your devices are in a group, open **Security** on **This
computer**, on your home page, then **Your devices**.

## Have a guest

Cy's sister Dee is staying for the weekend and wants to watch films from
Cy's Jellyfin. Dee isn't in the group. On Cy's home page:

1. Press **Have a guest**.
2. Choose *For how long, from when they open the link*: 48 hours, 24
   hours or 6 hours.
3. Press **Make a link for your guest**, and send it in any chat.

Dee opens it in a browser, gives a name, and sees what Cy lends, to open.
Dee sees only what Cy lends, never anyone else's, and never reads the
group's record.

Everyone in House sees Dee under **Visiting now**. On Cy's home page Dee
is under **Who you have over**, with **Stop Dee’s visit**, which ends it
now. Only the computer that made the link can stop the visit.

A guest's link lets one guest in, once, within a day, while your computer
is on. Each computer can have two guests at once; the group's keeper can
change that with **One fewer** or **One more**, up to 8. When a computer
has as many guests as it can, a new guest's link lets nobody in: stop a
visit, then send a new link.

## Remove someone

![One person decides who is removed: Bo's ask goes to Sam, Sam removes Dee, and Dee is out on every device while what Dee already has stays.](../diagrams/guide/people-remove.svg)

One person decides who is removed from a group, its keeper: whoever made
it, until they hand that on. The keeper also sets how many guests each
computer can have, and where the group meets ([Run a relay](relays.md)).
Sam made House, so Sam removes Dee. Under **People**,
Sam presses Dee's box, which shows how Dee stands and what Dee shares,
then **Remove Dee from House**, then **Remove Dee**: two presses, since it
can't be undone. In a terminal:

```
svrngs remove Dee --group House
```

*Dee is no longer in House. What Dee already has stays with them; nothing
new reaches them.* Every computer and phone of Dee's is out.

If Bo tries the same (on the page it reads **Ask to remove Dee**), it asks
Sam instead: *You asked Sam to remove Dee from House. Dee stays in it
until Sam does.* Everyone's home page lists the ask, and later the
removal, in the group's section.

## Hand on who decides

```
svrngs handover Bo --group House
```

Bo decides once Bo accepts, with **Accept it** on Bo's home page or
`svrngs accept House`. Until then nobody decides, and you can take it back
with **Take it back** on your home page, or `svrngs accept House`. On the
home page, the person who decides can also choose who keeps it after them
beside **Leave House**, with **Hand it on**.

## Leave a group

On your home page, press **Leave House**, or in a terminal:

```
svrngs leave House
```

You leave from every computer and phone of yours. House stops reaching
you, and what you lend stops reaching its people. What you have of it
stays on your computer, its folder too, and House shows under **Groups you
left**. If you're the keeper and leave without handing it on, nobody
decides who is removed until the others agree on who does; the page says
so beside **Leave House**. To come back, ask for a new invitation and join from another
computer or phone: the one you left from can't rejoin yet.

## Two people with one name

svrngs doesn't let a newcomer join under a name someone in the group
already has. If two people still end up with one name, say a phone that
joined twice, every page tells them apart by when each joined:
*sam (joined 3 Oct)*. A command that can't tell which one you mean says
so, and lists `--joined` choices to add, quotes included:

```
svrngs remove sam --group House --joined "2026-10-12 14:03:22 -0700"
```

`svrngs handover` takes `--joined` the same way.

## Be in several groups at once

Each group has its own section on your home page. What you lend reaches
only the groups you chose for it, and leaving or being removed from one
group touches no other. When two groups share a name, the home page tells
them apart by who made each and since when, and a command takes the first
8 letters of the group's id instead of its name.

---

What svrngs's messages mean: [Troubleshooting](troubleshooting.md).
