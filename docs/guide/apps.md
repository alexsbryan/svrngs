# The apps that come with svrngs

svrngs comes with a few small apps your group can use straight away: Money
for who owes whom, Events for nights out, House rules for what your house
agrees, and Movie Night for the films your friends lend. This page shows how to bring them to your group and what each
one does. Two more, the grapevine and the doc, are for people happy to run
something from a terminal.

## Bring an app to your group

![An app Ana lends opens only while Ana's computer is on; Money, brought to Elm, is in Elm's folder on every computer, so it opens while any of them is on.](../diagrams/guide/apps-carried.svg)

On the home page both kinds are listed under **Shared apps**, and the
sentence over each says which it is and when it opens.

On your home page, open your group and press **Add an app**. It opens on
what an app is: *"An app here is a folder in this group’s shared files,
under apps: a page, index.html, and whatever it needs. Put one there, and
everyone in the group can open it under Shared apps."* The apps that come
with svrngs are examples of that, and it says so: *"These are svrngs’s
examples, to use or to change. Tick what you want and press the button: it
goes in Elm’s folder, and everyone in Elm can open it in a few seconds."*
Under the list, **See how they’re made** leads to [Examples](examples.md).
Each is listed with a tick box and the line its own page gives:

- **Money**: Who owes whom in your group, and for what.
- **Events**: Plan get-togethers and see who’s coming.
- **House rules**: The rules your house agrees on.
- **Movie Night**: Pick tonight’s film from the ones your friends lend. It reads what they lend, once you open it from your home page, and writes nothing.

Tick the ones you want and press **Bring the ticked ones to Elm** (the
button names your group). The page says *"You brought Money to Elm:
everyone in it can open it in a few seconds."* Nothing is ticked to start
with; press the button with nothing ticked and it says *"Tick something to
bring first."*

The app then shows up under **Shared apps** on everyone's home page and in
the group's list on everyone's phone, as a link of its name, such as **Money**. Pressing that
link is how you open it. Beside it are the app's own line, in quotes, and
who brought it: *"Brought by Kim on 3 Oct."*, or *"you"* if it was you. Apps already brought drop off the tick list and
are named in one line: *"Money and Events are already in Elm."*

An app of your own goes in the same place, the group's folder, under
`apps` ([build.md](build.md)), and shows up the same way. Its name and its
line are what its `index.html` says of itself, as any web page does: its
`<title>`, at most 32 characters, and its
`<meta name="description" content="…">`, at most 90. They're shown as
plain text; a longer one, or one with a `<` in it, isn't shown at all, and
the app goes by its folder's name. A program already
running on your computer is something else: it is lent from **This
computer**, under **Already running here** ([lend.md](lend.md)). **Add an
app** says both.

The same list is on your group's page on a phone. Right after you join a
group, it's folded under **Bring more to Elm**.

A brought app lives in your group's folder on every computer in the group,
not on yours alone. So it keeps working when you're away: it opens while
any computer in your group is on.

**If someone changes an app.** Anyone in the group can change an app's
files. You keep the version you have until you say otherwise: your
group's page says *"1 app has a new version you can review."*, which opens
**What acts as you** on your home page, where *"1 app changed. See what’s
new"* opens to **Open the new version**, which moves you to it.

## Money: split a bill

![Kim adds pizza and names Ana and Bo; each says yes themselves, and until Ana says yes, Ana owes nothing.](../diagrams/guide/apps-money.svg)

Kim pays $54.00 for Friday's pizza. Kim opens **Money**, and under **Add
what you paid** types `pizza` in **What it was for**, `54` in **How
much**, ticks Ana and Bo under **Who was in on it?**, and presses **Add it,
paid by you**.

Bo says yes first. Ana sees Kim's request under **Needs your answer**,
with **Yes, I was in on pizza** and **Not me**. Confirming would add $18.00
to her balance. Had Bo not answered, it would add $27.00 for now and show
$18.00 as the estimate if everyone confirms. Nobody owes anything until
they say yes themselves. Kim can see who she's waiting for.

What the page shows:

- At the top, your balance: *"You owe $18.00."*, *"You’re owed $36.00."* or
  *"You’re square with everyone."*
- **Who pays whom**: the payments that would settle everyone up. Beside a
  payment of yours there's a button, such as **Say you paid Kim $18.00**.
- **Payments recorded**: payments people said they made. The person who
  recorded one can take it back with **Undo payment record**.
- **What people paid for**: each expense, who paid and who it's split
  between. If you weren't named but were there, press **Say you were in on
  pizza**.

Amounts are in dollars and cents, such as `12.50`. An expense splits evenly
between the payer and everyone who said they were in on it; a leftover cent
goes to one of them, the same on everyone's page. Only you can change what
you added. The page checks for new entries every 5 seconds, so a request to
you shows up while you look.

## Events: plan a night

Sam wants a games night, opens **Events** and, under **Post an event**,
fills in **What** (`Games night`), **When** (`Saturday 8pm`) and **Where**
(`Sam's`), then presses **Post it to your group**. Everyone in the group
sees it.

Sam presses **Share event** to send a link that opens just Games night.
Bo presses **I’m coming**. Bringing a friend? Bo opens **Bringing someone?**
and types the friend's name first. If the room changes, Sam can **Edit
time or place** without losing anyone's answer. **Take back my RSVP**
takes Bo's name off, and **Say you came** is under **After the event**.

Each event shows *"Coming: …"* and *"Came: …"* by name. Nobody is ever
shown saying no: you're either coming, or not listed.

## House rules: agree how your house runs

Ana, Bo and Cy share a house. Ana brings **House rules**, and the first
time anyone opens it, it asks *"How does your house decide its rules?"*,
with three answers:

- **Anyone proposes a rule, and it holds after two days unless someone objects**
- **Most of you agree**
- **Everyone agrees**

Ana picks one and presses **Make this how your house decides**. That
choice is itself a rule your house can change later.

Then anyone writes a rule under **Propose a rule** (`Quiet after 10pm on
weeknights`) and presses **Propose this rule to everyone in your house**.
Everyone else sees it under **What’s proposed**, with **Agree** and
**Object**. Object asks *"Why do you object?"*, and you press **Send your
objection**: an objection always comes with a reason, shown to everyone.

When enough people agree, the rule moves to **Your house’s rules**. One
that's stopped goes under **Not adopted**, with the objection.

**Who has a say.** Everyone in the group, from the day they joined until the
day they left. "Most" and "everyone" count the people in the house when the
rule was proposed, so someone moving in later doesn't undo last month's
agreement. When someone leaves, the rest of you still decide.

To change how you decide, open **Change how your house decides** at the
bottom; the house agrees to that the same way it agrees to a rule.

House rules writes things down. It doesn't enforce them: if the house agrees
on quiet hours, nothing in svrngs stops a party at 11. Not yet: drawing
people by lot, taking turns, or letting a smaller group decide its own
corner.

## The grapevine: ask your friends' friends

Sam needs a tile saw on Saturday, and asks in the building's group. Jo is in
that group and in the block's group too, and presses **Carry to Waller
block**. Kim, in the block's group, sees *"A neighbour of Jo’s needs: tile
saw, Saturday — carried by Jo"* and presses **Offer**. Sam and Kim see each
other's names only once both have said **Yes**. Jo's computer passes their
messages on and can't read them.

People in a group a reply passes through can see that a sealed message went
by, its size and when, but never its words; the page says so on every
conversation.

The grapevine isn't on the tick list. Each person runs their own copy, on
their own computer, from svrngs's source
([run one](examples.md#3-run-one)); it isn't lent to the group. `apps/grapevine/README.md` has the one
line to try it alone, and [the recorded walk-through](../../demo/grapevine.md)
runs it with three people.

## The doc: write something together

One person lends a document everyone writes at once. Each person's cursor
shows their name, and each paragraph says who last edited it. If the
lending computer stops answering, every page says *"The computer lending
this doc didn’t answer."*, with *"Goodnight."*, and keeps what you write in your
browser, then joins it with everyone's when that computer answers again.

The doc isn't on the tick list either. You lend it from svrngs's source
([run one](examples.md#3-run-one)), as `apps/doc/README.md` says. Everyone
in your groups then finds **doc** among what you lend. Write its first line
before others open it.

## Make them your own

These apps are small starting points, not finished products. Each is a
handful of files you can read in an evening, meant to be copied and bent:
add a field to Money, a "bring" list to Events. [Build an app for your
group](build.md) shows how, and [Examples](examples.md) how to open one
up first.
