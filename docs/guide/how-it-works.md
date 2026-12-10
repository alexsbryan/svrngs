# How svrngs works

The few ideas behind svrngs, each with an example. Read it once and the
rest of the guide makes sense. To get going first, see [Start](start.md).

## A group, and its link

A group is the people you already talk to in a chat: a house, a team, the
friends you plan with. Sam makes a group called Lab on their computer,
presses **Invite people**, and drops the link in the chat. Bo opens it,
gives a name, and is in. So does Ana, from a phone.

Nobody makes an account: the name you give is the name the group sees. A
link works for a day, while the computer that made it is on.

![A link in your chat lets you in from a phone or a computer. Every computer in the group keeps the whole record. You stand at the center of your own groups.](../diagrams/01-group.svg)

## Your home page, and the group's page

**Your home page** is on your own computer, at
`http://svrngs.localhost:7876/`. Every svrngs uses that port unless you
choose another with `svrngs port <port>`; a computer that ran svrngs
before keeps the port it had. It stays the same each time svrngs starts,
so bookmark it. Only your computer opens it. From it you
make groups, invite people, lend things and open what others lend. To open
it again, open svrngs from your Applications (on Linux, your applications
menu; on Windows, Start).

**The group's page** is `https://group.svrnme.sh/`, what a link from the
chat opens. On a phone, it is where you join and open what the group lends.
On a computer, it shows the one line that installs svrngs and joins you.

## Lending something that runs on your computer

Anything that answers at an address on your computer can be lent:
Jellyfin at `http://localhost:8096`, llama-server, Navidrome, a game
server. On the home page, under **This computer**, Sam presses
**Lend an app**, ticks who can open
Jellyfin, and presses **Lend jellyfin to Lab**. Or, in a terminal:

```
svrngs share 8096 --program jellyfin --group Lab
```

Bo and Ana now see **Sam’s jellyfin** in Lab's list. A lend goes only to
the groups you chose for it. [Lend](lend.md) has the details: passwords,
limits, stopping.

## How it reaches a friend, with no port opened

Sam opens no port and changes no router setting. svrngs on each computer
reaches out to the others over an encrypted connection. When two computers
can't meet directly, and always for a phone, the group's relay passes the
bytes along sealed: it sees which computers talk and how much, never what
they say.

When Bo asks for Sam's jellyfin, Sam's computer checks that it is Bo, and
that Bo is in a group with Sam, before it answers. If Jellyfin needs a
password, Sam's computer adds it; Bo never receives it. Someone removed
from the group is shut out at their next request.

![Ana lends an app on a port. Ana's computer checks who is asking, keeps the app's secret and shuts out anyone removed. Ben opens it in a browser; Cy opens it on a phone.](../diagrams/02-door.svg)

## The group's record, kept on every computer

Who is in the group, and what the group's apps hold, live on its people's
own computers. Every computer in the group keeps a whole copy; there is no
master copy on a server. If Sam's laptop dies, Bo's and Cy's still have
everything, and the group goes on.

![Each device signs what its person does; every copy puts it all in one order and comes to the same answer.](../diagrams/03-record.svg)

Each group also has a folder, `~/svrngs/Lab` on each computer. What anyone
in Lab puts there reaches everyone else's. See [Folders](folders.md).

## Phones and computers

A phone joins in its browser and opens what the group lends. It can't lend
anything or keep the record: a computer with svrngs does that, whether a
Mac, a Linux computer or a Windows x64 PC (a preview). A phone
reaches the group through whichever computer answers first, and says
whose: *"You’re in Lab, as Ana, through Cy’s computer"*. If every computer
in the group is off, the phone can't reach anything until one is on again.

On an iPhone, add the group's page to the Home Screen first and join from
there; [Start](start.md#on-an-iphone-add-it-to-the-home-screen-first)
shows how.

## What's ours, and who sees what

Your group's things live on your group's computers. We run three things,
and you can [host your own](self-host.md) in their place:

- **The page**, `group.svrnme.sh`: static files. It sees which app's
  address a phone opens, never what's in it.
- **The download** the install line fetches, checked against the
  release's signed list before it installs.
- **The relay**, `relay.svrnme.sh`, which passes sealed bytes between
  computers and phones. It sees which computers talk and how much, never
  what. A group can [run its own](relays.md), and then meets there first.
  Only when neither the group's own relay nor ours answers do the public
  relays of n0, the makers of the iroh library svrngs connects with, stand
  in; they see the same.

| What | Who sees it |
|---|---|
| Your home page | You, on that computer. Nobody else. |
| What you lend | Everyone in the groups you chose for it, while you lend it. |
| The group's record (its apps, who's in) | Everyone in the group. |
| Your name | Everyone in the group, and each app you open. |
| A guest | What their host lends, for up to 48 hours. Never the group's record. See [People](people.md#have-a-guest). |

Your home page lists, under **This computer**, every app and device that
can do something as you, each with its Stop: what is open to your WiFi or
to programs here under **On your network**, and apps using your access and
your devices under **Security**.

## When someone's computer is asleep

What a computer lends is asked of it each time, never remembered. So when
Sam's lid is closed, Bo's home page says *"Sam's computer did not answer,
so what they lend is not listed."* A bookmark of Sam's jellyfin opens a
page that says:

> ☾ Sam’s window is dark
>
> Sam’s computer didn’t answer, so this can’t open right now. It may be
> off, and it opens again once it answers.
>
> Goodnight from Sam.

The group's apps still open from any computer in the group that's on. What
you write while Sam sleeps reaches Sam's computer when it wakes.

## What it isn't

- No accounts and no passwords to svrngs itself.
- No profile, no feed, no directory of people.
- No company server holding your group's things.
- You reach a group only through someone in it who sends you the link.

Leaving a group, removing someone and having a guest are in
[People](people.md).
