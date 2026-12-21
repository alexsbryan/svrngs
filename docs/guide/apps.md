# The apps that come with svrngs

svrngs comes with a few small example apps your group can use straight
away, or change: Money, Events, House rules, Movie Night and Magnets. This
page shows how to bring one to your group and what each does. Two more, the
grapevine and the doc, run from a terminal.

## Bring an app to your group

![An app Ana lends opens only while Ana's computer is on; Money, brought to Elm, is in Elm's folder on every computer, so it opens while any of them is on.](../diagrams/guide/apps-carried.svg)

Open your group and press **Share from this computer**. Paste a local
address like `http://localhost:5173`. The group gets the app on that
port, including pages beyond the one you pasted. The page drops the
path, query and fragment. For a program without a local web address,
press **Find apps here** and check its folder and port. For an iroh
[device](build.md#devices), paste its private share line.

Check the app, groups and limits. Press **Review** if asked, then **Yes,
lend it**. Leave this computer on while people use it. **Name it or
manage access** opens the settings for this share.

To give it a name everyone will see, open **This computer**, then
**Configure** beside the app. Under **Name and icon**, type a name, tap
a symbol or use **⋯** to paste your own, then press **Save name**.
The same name appears in
every group you lend it to when they next read the list. People still see
who lends it and its original name. **Reset** restores the original.
Existing links and permissions stay the same.

With nine or more apps, type part of a name or a lender in **Find an app
or lender**. Try both together, like `Kim movies`. When several people
share apps, **Browse by lender** shows examples from each. Choose one
person, then **All apps** to return to the full list.

To put an app in the group's files, press **Add an app**. Everyone in the
group can open it. Pick an example, or add your own folder with an
`index.html` under `apps`. On your home page you can also tick an app one of
your other groups has: this group gets a copy of the version you use there,
and what people put in it stays in the group it came from.

- **Money**: Who owes whom in your group, and for what.
- **Events**: Plan get-togethers and see who’s coming.
- **House rules**: The rules your house agrees on.
- **Movie Night**: Pick tonight’s film from the ones your friends lend.
- **Magnets**: A fridge of word magnets your group shares. Add a word to the sentence.

Tick the ones you want and press **Bring the ticked ones to Elm** (the
button names your group). The page says *"You brought Money to Elm:
everyone in it can open it in a few seconds."* Under the list, **See how
they’re made** leads to [Examples](examples.md).

The app then shows up under **Shared apps** on everyone's home page, and in
the group's list on their phone. Press its name to open it. Beside it are
its description and who brought it, such as *"Brought by Kim on 3 Oct."*
Every app you open sees your name. A brought app saves what you do in it
to your group's record, as you; the line beside its name says what it
reads and writes.
Right after you join a group, the list of examples is folded under **Bring
more to Elm**.

A brought app lives in your group's folder on every computer in the group,
so it opens while any of them is on. A program you lend from your own
computer opens only while yours is on: that's under **What you lend**, on
**This computer** ([Lend](lend.md)).

Your own app goes in the same place, `apps/` in the group's folder, and
shows up the same way ([Build an app](build.md)). Its name and description
come from its `index.html`: the `<title>`, at most 32 characters, and
`<meta name="description" content="…">`, at most 90. A longer one, or one
with a `<` in it, isn't shown, and the app goes by its folder's name.

**When someone changes an app.** Anyone in the group can change an app's
files, but you keep the version you have until you choose. Your group's
page says *"1 app has a new version you can review."* It opens **Security**
in **Settings**, where you can see what's new and press **Open the new
version**.

## Money: split a bill

![Kim adds pizza and names Ana and Bo; each says yes themselves, and until Ana says yes, Ana owes nothing.](../diagrams/guide/apps-money.svg)

Kim pays $54.00 for Friday's pizza. She opens **Money**, and under **Add
what you paid** types `pizza` in **What it was for**, `54` in **How
much**, ticks Ana and Bo under **Who was in on it?**, and presses **Add it,
paid by you**.

Ana sees the request under **Needs your answer**, with **Yes, I was in on
pizza** and **Not me**. Nobody owes anything until they say yes themselves,
and Kim can see who she's waiting for. Once Ana and Bo both say yes, each
owes Kim $18.00.

At the top, the page shows your balance: *"You owe $18.00."*, *"You’re
owed $36.00."* or *"You’re square with everyone."* Below it:

- **Who pays whom**: the payments that would settle everyone up. Beside one
  of yours is a button, such as **Say you paid Kim $18.00**.
- **Payments recorded**: payments people said they made. Whoever recorded
  one can take it back with **Undo payment record**.
- **What people paid for**: each expense, its date, who paid and who
  it's split between. If you were there but weren't named, press **Say you
  were in on pizza**. Under your own, **Change or delete pizza** opens its
  form. A change asks everyone in on it again, since they said yes to
  another amount.

Amounts are dollars and cents, such as `12.50`. An expense splits evenly
between the payer and everyone who said yes; a leftover cent goes to one of
them, the same on everyone's page. To split it unevenly, tick **Split by
exact amounts** and give each person their part, such as Ana `20` and Bo
`25`; what's left is yours. Each part still counts only once its person
says yes. Only you can change or delete what you added. The page checks
for new entries every 5 seconds.

## Events: plan a night

Sam opens **Events** and, under **Post an event**, fills in **What**
(`Games night`), **Starts** (Saturday, 8 pm), **Where** (`Sam's`) and, if
she likes, **Ends** and **Details**, then presses **Post it to your
group**. Everyone in the group sees it in their own time zone, soonest
first, with past events folded away. **Share event** gives a link that
opens just that event, **Add to calendar** saves it to your calendar, and
the place opens in a map.

Bo presses **I’m coming**, and can add a friend's name under **Bringing
someone?** first. Sam can **Edit event** without losing anyone's answer,
or **Cancel event**: everyone's answers stay, and **Undo cancel** brings
it back. **Take back my RSVP** takes Bo's name off, and **Say you came** is
under **After the event**.

Each event lists *"Coming: …"* and *"Came: …"* by name. Nobody is shown
saying no: you're either coming, or not listed.

## House rules: agree how your house runs

The first time anyone opens **House rules**, it asks *"How does your house
decide its rules?"*:

- **Anyone proposes a rule, and it holds after two days unless someone objects**
- **Most of you agree**
- **Everyone agrees**

Pick one and press **Make this how your house decides**. That choice is
itself a rule your house can change later, under **Change how your house
decides**.

Anyone writes a rule under **Propose a rule** (`Quiet after 10pm on
weeknights`) and presses **Propose this rule to everyone in your house**.
Everyone else sees it under **What’s proposed**, with **Agree** and
**Object**. An objection always comes with a reason, shown to everyone.
When enough people agree, the rule moves to **Your house’s rules**; one
that's stopped goes under **Not adopted**, with the objection.

Everyone in the group has a say from the day they join until the day they
leave. "Most" and "everyone" count the people in the house when the rule
was proposed, so someone moving in later doesn't undo last month's
agreement.

House rules writes things down. It doesn't enforce them: nothing in svrngs
stops a party at 11. The one exception is a shared thing whose lender asked
for your house's agreement to its commands: those go through only while your
house's approval stands (`apps/house-rules/README.md`, Commands on shared things).

## The grapevine: ask your friends' friends

Sam needs a tile saw on Saturday and asks in the building's group. Jo is
in that group and the block's group too, and presses **Carry to Waller
block**. Kim, in the block's group, sees *"A neighbour of Jo’s needs: tile
saw, Saturday — carried by Jo"* and presses **Offer**. Sam and Kim see
each other's names only once both have said **Yes**. Jo's computer passes
their messages on and can't read them. People in a group a reply passes
through can see that a sealed message went by, its size and when, but
never its words; the page says so on every conversation.

The grapevine isn't on the tick list. Each person runs their own copy on
their own computer ([run one](examples.md#3-run-one)); see
`apps/grapevine/README.md`.

## The doc: write something together

One person lends a document everyone writes at once. Each person's cursor
shows their name, and each paragraph says who last edited it. If the
lending computer stops answering, every page says *"The computer lending
this doc didn’t answer."*, keeps what you write in your browser, and joins
it with everyone's when that computer answers again.

The doc isn't on the tick list either. You lend it from a terminal ([run
one](examples.md#3-run-one)), as `apps/doc/README.md` says, and everyone in
your groups finds **doc** among what you lend.

## Make them your own

Each of these is a handful of files you can read in an evening, meant to be
copied and changed: add a field to Money, a "bring" list to Events.
[Examples](examples.md) shows how to open one up, and [Build an
app](build.md) how to make your own.
