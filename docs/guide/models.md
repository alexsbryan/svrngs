# Lend an AI model, and use a friend's

If you run a model on your computer with llama-server, or pay for one from a provider, your group can chat with it, and their own programs can call it, through your computer. This page covers lending a model, using a friend's, the pantry (every friend's model behind one address) and the model kit (a set of models friends host together, for anyone to build on).

In the commands below, `svrngs` means `~/.local/bin/svrngs` if your terminal doesn't find it.

## Lend your llama-server

Start llama-server as you always do, for example:

```
llama-server -m my-model.gguf --host 127.0.0.1 --port 8101
```

When `http://127.0.0.1:8101/` opens llama-server's chat page on your computer, it's ready. (Without `--port`, llama-server uses 8080.)

**From your home page:** on **This computer**, press **Lend an app**. Its line reads *"llama-server, at localhost:8101"*. Open it, type a name in **Its name:** (`coder`) and `llama-server` in **Which program:**, tick who can open it, then press **Lend it to House**. The review says *"House can use it while it’s running."* and *"Apps your friends open can also send it requests, each after that friend says yes."* Press **Yes, lend it**. The rest is as in [Lend something you run](lend.md#lend-it-from-your-home-page).

**From a terminal:**

```
svrngs share 8101 --program llama-server --name coder --group <group>
```

It first asks:

```
People in your group can use all of coder that isn't kept back. Apps your friends open on their computers can only read it, unless you let them also send to it at /v1/embeddings and /v1/chat/completions; even then, each app sends only after the friend who opened it says yes. Let apps send? Type y, then press Enter:
```

Your friends chat with coder, and call it from their programs, either way. The question is only about apps such as [Taste](examples.md), which sends coder the films in your friends' libraries to make its guesses: type `y` if your group uses such an app, or press Enter.

Then it asks *"If coder takes a password on each request, …"*. Press Enter, unless you started llama-server with `--api-key abc123`; then paste `Bearer abc123` ([more](lend.md#lend-something-that-takes-a-password-on-each-request)). Then:

```
You lend coder (port 8101) to House, as many at once as want it. …
They cannot open /slots, /v1/stream, /v1/streams, /v1/chat/completions/control, /lora-adapters, /metrics, /tools, /cors-proxy, /models: svrngs keeps these back whenever a llama-server is lent, since they show one person's use of it to the others or change it for everyone.
```

**Show your friends its address first.** Most friends want a model's address, to paste into a chat app or a coding tool, more than llama-server's chat page. Press **Configure** on coder's line under **What you lend** and tick *"For programs, such as a chat app: your friends see its address first."* Their home page then shows **Connect** beside coder; the chat page is still under **Address**.

## Run coder with svrngs

A copy you started in a terminal doesn't start again by itself. Once you
lend it, stop the copy (Ctrl+C), then put `svrngs keep 8101 --` in front of
the same command and press Enter:

```
svrngs keep 8101 -- llama-server -m ~/models/my-model.gguf --host 127.0.0.1 --port 8101
```

svrngs shows what it will run and where, and keeps it once you press Enter
and it answers on 8101. A busy port is refused; svrngs never stops your
terminal copy for you. To stop coder, press **Configure** on its line under **What you lend** on your home page, then **Stop coder**. [Keep it running](lend.md#keep-it-running)
has the rest, including how to do this without a terminal.

## What svrngs keeps back, and why

`--program llama-server` tells svrngs what it is, so it closes these parts to your friends without you typing anything:

| Part | What it would let a friend do |
|---|---|
| `/slots` | see when each person's chat runs, for how long and with what settings; save or erase them on your disk |
| `/v1/stream`, `/v1/streams`, `/v1/chat/completions/control` | read another person's chat from its start, stop it, or end its reasoning |
| `/lora-adapters` | change the model for everyone |
| `/metrics` | see the server's load |
| `/tools` | run a shell on your computer (if you started it with `--tools`) |
| `/cors-proxy` | fetch any address through your computer |
| `/models` | load and remove models (`GET /v1/models` still works) |

It also takes the `X-Conversation-Id` header off every chat, so closing the tab or pressing Stop ends the answer and frees your computer, rather than llama-server writing on for nobody.

One part stays open: `/props`, because the chat page needs it. It shows everyone the model's file path on your disk, which includes your account's name.

## Chat with a friend's model

On your home page, under your group, click **Sam’s coder (llama-server)** (**Sam’s llama-server** if Sam gave it no other name). llama-server's own chat page opens in a tab. Type in it and press Enter. On a phone, tap it on the group's page.

## Use a friend's model from a program

A chat app, an editor's assistant such as opencode or aider, or a script on your computer can call Sam's model as an OpenAI-compatible server. It needs no key from you.

![A program on Bo’s computer calls the address Bo copied while Connect is on, with any text as its key; Bo’s svrngs lets in only Bo’s own programs, drops the key, and asks Sam’s computer as Bo.](../diagrams/guide/models.svg)

1. On your home page, under your group's **Shared apps**, find Sam's model and press **Connect** beside it (or **Address**, then **Connect**). It says *"Connect to http://….localhost:…/."* and copies that address. The address stays the same across restarts, and Connect stays on until you press **Stop**.
2. In the program, set the OpenAI base URL to that address with `v1` on the end.
3. If the program insists on an API key, type any text, such as `none`, never a real key. svrngs removes it unread before Sam's computer sees the request, in whichever header your program sends it: `Authorization`, `X-Api-Key`, `Api-Key` or `X-Goog-Api-Key`.

While Connect is on, any program running as you on this computer can use Sam's model as you; a web page in your browser can't. Your home page lists it under **On your network**, with its **Stop**.

In Python:

```python
import openai

client = openai.OpenAI(base_url="<the address you copied>v1", api_key="none")
reply = client.chat.completions.create(model="any",
    messages=[{"role": "user", "content": "Name three rivers in Spain."}])
print(reply.choices[0].message.content)
```

With curl:

```
ADDR='<the address you copied>'
curl "${ADDR}v1/chat/completions" \
  -H 'Content-Type: application/json' \
  -d '{"messages":[{"role":"user","content":"Name three rivers in Spain."}]}'
```

The address ends in `/`, so `v1/...` goes straight after it. Sam's computer has to be on, with llama-server running. Without Connect, the address answers a program with *"Open svrngs from your computer"*: press **Connect** first.

A program that says it can't find the address, where curl can, is on a computer that doesn't know names ending in `.localhost`: [what to add](troubleshooting.md#programs-on-your-computer).

**The same request doesn't always get the same answer**, even with `temperature` 0 and a `seed`: a llama-server asked the same thing twice changed 1 answer in 25 when we tried, with nobody else using it. svrngs carries your request and its answer as they are. To measure a program against a lent model, save each answer and compare runs from the saved ones; one run is one sample.

## Let only so many use it at once

A model can only answer so many people at once. Set how many:

```
svrngs share 8101 --program llama-server --name coder --limit 2 --group <group>
```

Or set it on your home page, as in [Let in only so many at once](lend.md#let-in-only-so-many-at-once). The third person is told *"coder is lent to 2 people at once, and 2 are using it now: try again when one stops. That number is the choice of the person who lends it, and they can change it."*

## Spot your group a provider's model for the night

If you pay for a model from a provider that speaks OpenAI's API (DeepInfra, OpenRouter, Together, Groq, OpenAI), you can lend it to your group for a while without giving anyone your key. Spot is an example in svrngs's source, `apps/spot/` ([run one](examples.md#3-run-one)). It needs Node 24 or later.

Start it, saying the provider, the models, until when and how many tokens everyone together may use:

```
node apps/spot/server.mjs --port 8090 --provider https://api.deepinfra.com/v1/openai --model deepseek-flash=deepseek-ai/DeepSeek-V4.1-Flash-1017 --until 02:00 --budget 2000000
```

It says *"spot: deepseek-flash at http://127.0.0.1:8090/"*. Leave it running, and lend it in another terminal:

```
svrngs share 8090 --name deepseek-flash --program spot --group <group>
```

When it asks *"If deepseek-flash takes a password on each request, paste what it takes in its Authorization header"*, paste `Bearer ` and your key ([from the home page](lend.md#lend-something-that-takes-a-password-on-each-request)).

Leave Spot running. Each answer prints a line: who, which model, how many tokens. At `--until`, or once the budget is spent, it refuses every chat and its page says why. Ctrl-C stops it and says who used how much; `svrngs unshare deepseek-flash` stops lending it.

**Your friends** tap **deepseek-flash** on their home page, or the group's page on a phone. Spot's chat page opens, under that name. It tells them their messages go to the provider on your account, and that you see how many tokens they use, not what they write. Their chats stay in their own browser.

**Your key** stays with svrngs on your computer, which adds it to each request on its way to Spot. Neither your friends nor Spot's page ever have it. Everything your friends send reaches the provider under your account. More in [apps/spot/README.md](../../apps/spot/README.md).

## The pantry: every friend's model behind one address

When Ana lends a coder, Sam a voice and Bo some tools, the pantry gathers them into one address on your computer for your chat app. It's in svrngs's source, `apps/pantry/` ([run one](examples.md#3-run-one)), and needs Node 24 or later.

![A chat app on your computer points at the pantry’s one address; picking Ana/coder sends the chat to Ana’s computer and Sam/voice to Sam’s, while a friend’s tools are reached at their own address.](../diagrams/guide/pantry.svg)

```
node apps/pantry/pantry.mjs list
```

`list` shows what each group you're in lends now: each model with its id, each tool with whether it's read-only or destructive (or *not declared*), and each friend whose computer didn't answer, with why.

```
node apps/pantry/pantry.mjs serve
```

It says *"Point your interface at http://127.0.0.1:8787/v1"* (your number may differ), then which file holds its key. Keep it running. The address stays the same next time, and only your own computer can reach it.

**Point your chat app at it.** In any OpenAI-compatible app, set the base URL to that address, and its API key to what that file, `pantry-token`, holds: the pantry's own key, which it asks for on every request and never sends to a friend. The app's model list then shows ids like `Ana/coder` and `Sam/voice`: the friend's name, a slash, and the model's own name (what llama-server's `--alias` sets). Picking `Ana/coder` sends your chat to Ana's computer.

**Tools.** A friend's tool is any MCP server that speaks Streamable HTTP. On your home page, press **Address** beside it and then **Connect**, as for a model, then paste its address with `/mcp` on the end into your app's MCP settings. Your app needs no key for it.

To lend your own model or tool for the pantry, run it on `127.0.0.1` and lend it under any name: `svrngs share 8108 --program mcp --name tools --group <group>`. More recipes (speech, speech to text, a vision bridge) are in [apps/pantry/README.md](../../apps/pantry/README.md).

## Host a set of models with friends, and build on them

No one computer holds every model a group might want, but five friends' computers can. The [model kit](../../apps/model-kit/README.md) is a starter set of eight jobs, such as transcribing a recording, reading text aloud, filling in a form and sorting things into kinds. Each job names its model, what it's good and bad at, and the computer it needs.

Ana's laptop hosts `transcribe`, `embed` and `voice`. Bo's 32 GB Mac hosts `fast`, Cy `coder`, Dee `images` and Eli `decide`. Fay hosts nothing; she asks her coding agent for "turn a recorded meeting into a filled-in form." The agent reads which of the group's jobs answer right now, picks Ana's `transcribe` for the words and Bo's `fast` for the fields, writes the program and tests it on a recording it made up. Fay lends the program to the group, and Gus opens it from the group's page, drops in his own meeting and gets the form back, installing nothing.

### If you host a job

Open [kit.md](../../apps/model-kit/kit.md) and pick a job your computer can hold: each section's **Hardware** line says what it needs. Its lines are for an Apple silicon Mac and for Linux on x86-64.

1. Open a terminal, paste the job's setup commands for your computer and press Enter. They download the program and the model into `~/model-kit/<job>`, and print `OK` beside each file that is the one the kit means, or `FAILED` beside one that isn't; then nothing else runs. Already have the model? Skip its download and put your file's path in the run command.
2. Paste the job's `svrngs run` command. svrngs shows what it will run; press Enter, and it keeps it running, even after a restart.
3. From svrngs's source folder, run `node apps/model-kit/check-local.mjs <job> http://127.0.0.1:<port>` with the job and port you will lend. It checks `/v1/models`, makes a real request of the job's kind, and checks the browser root for a job marked **Open: page**. If several models are listed after a swap, add the chosen model id as a third argument.
4. On your home page, on **This computer**, press **Lend an app** and open the line for the job's port. Type the job's name, such as `embed`, in **Its name:**, tick your group, press **Lend it to** your group, then **Yes, lend it**. Where svrngs doesn't know the program yet, the job's section says what to type in **Which program:**.

For a job marked **Open: address** in the kit, open its row under **What
you lend** and tick **For programs**, so friends see its address first. For
a job marked **Open: page**, open it on a phone and make one real request.

For `voice`, the kit starts both the model and its small page. Lend the page
on 8113, not llama-server on 8103: a friend can type and play speech in a
phone browser, and a program uses that same address with `/v1/audio/speech`.

What your friends send that job comes to your computer and nowhere else. Your computer has to be on for them to use it.

### If you build

You need svrngs's source folder and Node 24 or later; [Run one](examples.md#3-run-one) says how to get both. In a terminal, in that folder, start your Pantry and leave it running:

```
node apps/pantry/pantry.mjs serve
```

In a second terminal, in the same folder, ask for the page:

```
node apps/model-kit/describe.mjs
```

It sends each model your groups lend one small real request of its job's kind, and prints a line for each: its name, such as `Ana/embed`, whose computer it's on, and one of these.

- **answering**: it did its job just now, and the line says how long it took.
- **lists a model, didn't answer**: the friend's program is running, but the request failed, and the line says why.
- **asleep**, or *what it lends can't be seen now*: that friend's computer didn't answer. It comes back when they do.
- **not in the kit**: a friend lends it, but the kit doesn't describe it, so the page says nothing about it and sends it nothing.

Under each one it prints what the kit says the job is good and bad at, and
it ends with the jobs nobody lends now. A host may run a different model
file than the kit suggests, so a program should read `GET /v1/models` and
use the id it returns; if it stored embeddings, a new embedding model means
building them again.

Then give your coding agent this, with what you want in its first line:

```
I want a program that turns a recorded meeting into a filled-in form.

My group's models are behind my Pantry, which is running on this computer.
In this folder (svrngs's source), run `node apps/model-kit/describe.mjs`
and read what it prints. Then read apps/model-kit/kit.md, and the section
"For a program you write" in apps/pantry/README.md.

Before you write any code, tell me which of the models marked "answering"
would do each part, or what my group is missing and why.

Then write the program:
- It calls only my Pantry, at the address describe printed, with the key
  it reads when it starts from the file pantry-token in my svrngs folder
  (~/.svrngs, or $SVRNGS_DIR if that is set). It names each model by the
  id describe printed, such as Ana/fast.
- It is a small web page served on 127.0.0.1 on one port, with Node 24 and
  nothing to install, so I can lend it to my group.
- Its page says which friends' computers each step sends my words to.
- Test it only on data you make up yourself. Never open my own recordings,
  documents or other files: I run it on real data myself.
```

That last line is the rule: the agent tests on made-up data, and you run the program on real data. The agent sees the page, which names your friends and what they lend, and its own code; your recordings go only to the friends' computers the program calls.

To hand the program on, leave it and your Pantry running and lend it from your home page as in step 4 of [If you host a job](#if-you-host-a-job).

### If you use what someone built

Open it like anything a friend lends: from your home page, or the group's page on a phone. What you put in goes to Fay's computer, where her program runs, and from there to each friend's computer whose job it calls; its page says which. So trust Fay with what you send, as well as the hosts. Fay's computer has to be on, and so does each host's. To have no one in between, run your own copy by the steps in [If you build](#if-you-build).

### What each computer sees

- **A host's computer** sees everything sent to its job: Ana's `transcribe` hears the whole recording, and Bo's `fast` reads the whole transcript. A host whose job the program doesn't call sees nothing of it.
- **The builder's computer**, where the program and its Pantry run, sees all of it pass through.
- **The coding agent** sees the page, the code and its own made-up test data, never a real recording.

Each job's section in [kit.md](../../apps/model-kit/kit.md) says what it was seen doing on a real computer and what isn't measured yet. How to change the kit or write your own is in [apps/model-kit/README.md](../../apps/model-kit/README.md).

## Who sees what

- **A friend's model sees everything you send it.** Send only what you'd share with that person.
- **A friend's tool runs on their computer, as them**, with their permissions. svrngs decides who can reach it and how many at once, not what it does. Check whether `list` says it's read-only or destructive before you let a model call it.
- What a friend's tool returns goes into your model's context.
- When a friend's computer is asleep, or their model is full, the pantry says so and why. It never puts another model in its place.
