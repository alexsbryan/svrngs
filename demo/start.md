# Start — a friend lends their model, and the group uses it

Two friends. **Sam** runs a model on their computer — llama-server, the
program that comes with llama.cpp — and wants their friends to use it.
**Bo** is one of those friends. At the end, Bo chats with Sam's model in a
browser on Bo's own computer, and a program on Bo's computer can ask it
too. Neither makes an account anywhere, and nothing asks either of them for
a password.

You need, on each computer, a browser and the Terminal app (in
Applications, then Utilities). Where a step says *paste this line in a
terminal*: open Terminal, paste the line, and press Enter. Nothing here
needs your password, and nothing here changes your computer's settings.
What svrngs puts on a computer stays in your own folder: the program in
`~/.local/bin`, its data in `~/.svrngs`, the group's folder in `~/svrngs`.

Every line and every button below is one a recorded run typed or pressed,
on one computer, with a program playing each person
(`runs/start/2026-10-13-story/README.md`, "the run" below), except
lending from the page in step 5 and joining from the home page in step 6,
which came after it, and inviting in step 4, which the run did with a
button since replaced by **Invite people**. Each picture is from
that run.

## Sam: make a group and lend the model

**1. llama-server is running.** Sam starts it as they always do. The run
started it with this line, which fetches a small model the first time:

```
llama-server -hf Qwen/Qwen2.5-0.5B-Instruct-GGUF:Q4_K_M --host 127.0.0.1 --port 18089 -c 4096 --parallel 2
```

When it works, `http://127.0.0.1:18089/` opens llama-server's own chat
page on Sam's computer. Remember the number after the last colon, 18089:
step 5 needs it. (Started with no `--port`, llama-server uses 8080.)

**2. Open the group's page, with no link.** In a browser, open
`https://group.svrnme.sh/` (to try a build of your own checkout instead,
see "Serving the page from a checkout", below). It says *"To make your group, paste this line in a terminal on
your computer"*, and shows the line with a **Copy** button:

```
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/'
```

![The page with no link](runs/start/2026-10-13-story/data/shots/sam-page.png)

Above the line the page says, in red, *"Open this page from your group’s
link."*: it is for a phone, which joins only from a link. Press **Copy**.

**3. Paste that line in a terminal.** Within a few seconds (1.4 s in the
run) it says:

```
Getting svrngs for this computer from https://group.svrnme.sh/get/svrngs-darwin-aarch64.tar.gz
Checked: svrngs-darwin-aarch64.tar.gz is the one the release lists, unchanged on its way here.
Installed svrngs in /Users/sam/.local/bin.
To run svrngs yourself, type /Users/sam/.local/bin/svrngs: your terminal does not look in /Users/sam/.local/bin. Nothing else needs it.
svrngs runs now, and whenever you log in (…/sh.svrnme.svrngs.plist).
Your home page, the same address each time svrngs starts: http://svrngs.localhost:63742/
```

and the browser opens that address, Sam's **home page**. The number in it
is this computer's own, and it stays the same each time svrngs starts:
bookmark it. With no group yet, it says *"You’re in no group yet. Make
one below, …"*.

**4. Make the group, then a link.** Under **Make a group**, type a name
for the group in *"Group name (can’t be changed later)"* (the run: `Lab`)
and your own name in *"Your name in it (can’t be changed later)"* (`Sam`),
and press **Make a group**. The page
says *"You made Lab. Invite someone to it below."*, and
where the group's folder is on this computer.

![Sam's home page, the group made](runs/start/2026-10-13-story/data/shots/sam-home-made.png)

Under Lab, below the table of what's lent, the home page shows **Bring
things to the table**: Money, Events and House rules, which come with
svrngs, each with a box to tick. This walk doesn't need them, so leave them. Ticking one
and pressing **Bring the ticked ones to Lab** brings it, and everyone in Lab can open
them. House rules is where a group agrees on its rules: someone proposes, the
rest agree or object, and canon, the library under it, decides when a rule
holds (`../RELEASES.md`, "Next"). (Not in the run, which came before House
rules.)

Press **Invite people**. The page shows the link with **Copy the
link**, a short address and a QR code. Send the link to Bo however you two
talk — a chat, a message, an email. It works for a day, while Sam's
computer is on.

![The link to send](runs/start/2026-10-13-story/data/shots/sam-home-link.png)

**5. Lend the model.** On the home page, under **Apps on this computer**,
press **Find apps to share**. Looking takes a few
seconds. The page lists *"llama-server, at http://localhost:18089. svrngs
keeps these parts of it from everyone: /slots, …"*, with **Lend
llama-server to everyone in your groups**. Press it. The row then says
*"You lent llama-server, at http://localhost:18089: everyone in your groups
can open it now."*, and the page lists it under **What you lend**.

The page asks no password. If Sam started llama-server with `--api-key`,
lend it from a terminal instead, which asks for that key. The run lent it
from a terminal, before the page could. In a terminal, type, with the
number from step 1:

```
~/.local/bin/svrngs share 18089 --program llama-server --group <group>
```

`--program llama-server` tells svrngs what is at that number, so it knows
what to keep back. It asks first:

```
If llama-server takes a password on each request, paste what it takes in its Authorization header, then press Enter (Enter alone for none):
```

Press **Enter**. (Only if Sam started llama-server with `--api-key`, paste
that key first.) Then it says:

```
You lend llama-server (port 18089) to everyone in your groups, as many at once as want it. …
They cannot open /slots, /v1/stream, … : svrngs keeps these back whenever a llama-server is lent, since they show one person's use of it to the others or change it for everyone.
svrngs is running here already, so they can open it now.
`svrngs unshare llama-server` stops lending it.
```

Reload the home page: it lists it under **What you lend**.

Sam is done. Sam's computer has to be on, and llama-server running, for
Bo to use it.

## Bo: join from the link and ask the model

**6. Open Sam's link** in a browser on Bo's computer. Within a second it
says *"On this computer, paste this line in a terminal: it gets svrngs,
joins you, and opens your home page, with the group’s folder on your
disk."*, with the line and **Copy**. (Below it, a name box and **Join**
join this browser as a phone would; leave them: the line is what makes
Bo's computer one of the group's.)

If svrngs is on Bo's computer already, from another group, Bo needs no
terminal: on Bo's home page, under **Join a group from a link**, paste
Sam's link in *"The link someone sent you"*. The button then says
**Join Lab**; type your name in *"Your name in it (can’t be changed
later)"* (`Bo`), and it says
**Join Lab as Bo**. Press it. The page says *"You’re in Lab, as Bo."*
and shows Lab beside your other groups, with its folder. Then go to
step 8. (Not in the run: `crates/svrngs/tests/home_group.rs` does this,
in Chromium and WebKit, with Lab called Trip.)

![The page of Sam's link](runs/start/2026-10-13-story/data/shots/bo-line.png)

**7. Paste that line in a terminal.** Within a few seconds (2.4 s in the
run) it says *"You're in Lab, as Bo."*, where Lab's folder is, and last
Bo's home page's address, and opens it. svrngs names Bo by the name the
computer knows them by; nothing to type.

**8. Open Sam's model.** On Bo's home page, under Lab, press **Sam’s
llama-server**. llama-server's chat page opens in a tab of its own. Type a
question in *"Type a message…"* (the run: `Name three rivers in Spain.`)
and press Enter. The answer appears as it is written (its first words
within a second in the run). The small model's answers are often wrong;
that is the model, not svrngs.

![Bo's home page](runs/start/2026-10-13-story/data/shots/bo-home-chromium.png)
![Sam's model answering Bo](runs/start/2026-10-13-story/data/shots/bo-chat-chromium.png)

**9. A program on Bo's computer** — a chat app, an editor's assistant, a
script — can ask Sam's model too. On Bo's home page, press **Address** beside
**Sam’s llama-server**, then **Play** in it: it says *"Connect to http://….localhost:…/."*
and copies that address. Paste it where the program asks for an address
(often called its *base URL*, or *OpenAI-compatible API*). The address
stays the same when svrngs or the computer starts again, and Play stays on
until Bo presses **Stop**. If the program asks for a key, give it any text,
such as `none`, never a real key: svrngs drops it before Sam's computer
sees the request (`crates/svrngs-node/src/play.rs`). The run passed `none`.
Its program, in Python:

```python
import openai
client = openai.OpenAI(base_url="<the address you copied>", api_key="none")
for chunk in client.chat.completions.create(model="any", stream=True,
        messages=[{"role": "user", "content": "Name three rivers in Spain."}]):
    print(chunk.choices[0].delta.content or "", end="") if chunk.choices else None
```

## When something does not work

Each of these is something the run met, or words svrngs says, with what to
do.

- **"Open this page from your group’s link."**, in red, beside the line
  (step 2). It is for a phone: the line is what you need. Copy it and go on.
- **`svrngs: command not found`**, or *"To run svrngs yourself, type …"*
  after step 3 or 7. Type svrngs where it was put,
  `~/.local/bin/svrngs`, as in step 5.
- **`svrngs: say which program is on port 18089: svrngs share 18089
  --program <name>`** after `svrngs share 18089 --group <group>` alone. svrngs cannot tell
  llama-server by its number. Type the line again with `--program
  llama-server` at its end.
- **The terminal waits after `svrngs share`**, its last line asking
  about a password. Press Enter.
- **A program says "Missing credentials. Please pass an `api_key`"**
  (Python's `openai`). Give it any text, such as `none`, as its key (step 9).
- **A program gets a page saying *"Open svrngs from your computer"***.
  Play is off for that lend: press **Address** beside it on your home
  page, then **Play** (step 9).
- **A program gets *"svrngs doesn't take its token from a program any
  more"***. It was given svrngs's token as its key. Give it any text
  instead, with Play on (step 9).
- **A program gets `{"error":"this page answers only itself"}`.** It was
  given the home page's address. Give it the address **Play** copies
  instead (step 9).
- **"llama-server is lent to 2 people at once, and 2 are using it now: try
  again when one stops. …"** Sam chose how many people may use it at
  once, on Sam's home page. Try again in a minute, or ask Sam to let more
  in: Sam types a number beside llama-server under **What you lend**
  and presses **Let in this many**, or **Let everyone in**.
  (`crates/svrngs-node/src/door.rs`, `busy`; the run set 2 and saw the page
  say *"llama-server: up to 2 people at once, 0 using it now."*, but met
  no one refused.)
- **"llama-server is lent without /slots"** (or another of the names step
  5 lists). svrngs keeps those parts of llama-server back, so one person
  cannot see or change another's chats. llama-server's chat page asks for
  two of them each time it opens, `/tools` and `/v1/streams/lookup`, and
  in the run it showed nothing for it and answered.
- **Bo's home page does not list Sam's llama-server**, or says Sam's
  computer did not answer. Sam's computer is asleep or off, or svrngs is
  not running there. When Sam's computer is on again, reload the page.
- **The home page does not open** at its address. svrngs is not running.
  Log out and in again, or type `~/.local/bin/svrngs` in a terminal and
  leave that window open.

## Serving the page from a checkout

`https://group.svrnme.sh/` serves the published build (V1.3.1, 086e216b, 31 Oct
2026). To try a build of your own checkout instead, serve the page from it,
on the computer Sam and Bo can reach, as the run did:

```
scripts/build-web.sh --out /tmp/site && scripts/build-release.sh --out /tmp/site
node web/tests/serve.mjs /tmp/site
```

The second prints `port <n>`: the page is `http://localhost:<n>/`, in
place of `https://group.svrnme.sh/` in every step. It keeps serving while
that terminal is open. A page on `localhost` reaches only that computer,
so the two friends are on one computer: below.

## Trying both friends on one computer

The run played Sam and Bo on one computer, each with a home folder of
their own. One computer keeps one svrngs running at login, so Sam's is
moved into a terminal of its own before Bo's line runs (and before Sam
makes the group, so Lab's folder is put in Sam's home folder, not yours).

1. Terminal window 1, Sam's: `export HOME=/tmp/try/sam USER=Sam; mkdir -p
   $HOME; cd $HOME`, then steps 2 and 3. Then, still in window 1:

   ```
   launchctl bootout gui/$(id -u)/sh.svrnme.svrngs
   SVRNGS_DIR=$HOME/.svrngs $HOME/.local/bin/svrngs
   ```

   That stops the svrngs kept at login and runs Sam's here, at the same
   home page address. Leave the window open.
2. Steps 4 and 5, step 5 in window 2 after `export HOME=/tmp/try/sam
   USER=Sam`.
3. Terminal window 3, Bo's: `export HOME=/tmp/try/bo USER=Bo; mkdir -p
   $HOME; cd $HOME`, then steps 6 to 9. `USER=Bo` is what makes step 7
   say *"You're in Lab, as Bo."*: svrngs names a person by the computer
   account's name, and here both friends share yours. Without it, step 7
   names Bo with your name; nothing else changes.
4. When done: `launchctl bootout gui/$(id -u)/sh.svrnme.svrngs` (Bo's),
   Control-C in window 1 (Sam's), and `rm -rf /tmp/try`.

## The demo: bars, proposed

Written 2026-10-13 for anyone getting started (the operator: "nail down
the svrn / llama-server on svrngs story and make it part of an early demo
document for anyone getting started"). PLAN §4 names this demo.

Gate (the seat's proposal, the operator's to set): **Sam**, with no link,
from the group's page to the model lent within five minutes, the founder's
line pasted and the share line typed the only lines, the group's name and
their own the only words; **Bo**, from Sam's link to an answer from Sam's
model in its chat page within three minutes on a computer, one line pasted
the only thing typed but the question; a program given the address the
home page copies answered, and answered again at that address after
svrngs starts again; nobody made an account, nothing asked anyone for a
key or a password but a program's own key field, answered with anything.
A phone from the link to an answer within two minutes waited on the
phone's page asking for gzip, which it does from V1.1.3.

The run, every person a program, one host, not a rate (AGENTS.md 7): the
founder's line 1.4 s; the group made 0.3 s after the press; the share
0.008 s; Bo's line 2.4 s; the lend listed 0.3 s after Bo's page opened;
the answer's first words 0.03–0.1 s after sending; the program answered at
the copied address before and 1.4 s after a restart. The machine's floor
under each bar, never the bar.

**What each person is told, and nothing else.** Sam: "Lend your
llama-server to a group of yours, and invite Bo to it" and this document.
Bo: "Open the link Sam sent and ask Sam's model a question" and this
document.

**What is watched.** A clock per person, from their first click to Sam's
lend listed on Sam's home page, and to Bo's first answer; every place a
person stopped, asked or typed something this document does not say,
noted; each of the bars above passed, failed, could-not-judge or
never-ran (AGENTS.md 6).

**After.** Write the record in `runs/start/<date>.json` before looking at
anything else, as `README.md` has it.
