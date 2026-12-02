# Model kit

A starter set of eight models your friends host on their own computers, and
a page that says which of them your group can use right now. Someone who
has never run a model can build on them: they give that page to a coding
agent, say what they want, and the agent writes the program.

- **Shape:** yours alone. A list of jobs to read, and a program on your
  computer that asks your own Pantry (`apps/pantry/`) what your friends lend.
- **Run it:** [below](#run-it), from svrngs's source, with Node 24 or later.
- **How it's made:** `kit.md` is the kit, `describe.mjs` makes the page.
- **Change it:** [Make it yours](#make-it-yours).

The story, and the steps for each person in it, are in the guide:
[Host a set of models with friends, and build on them](../../docs/guide/models.md#host-a-set-of-models-with-friends-and-build-on-them).

For **voice**, lend the page on port 8113 after starting the model on 8103.
The page works in a phone browser and carries the same `/v1/audio/speech`
API for programs. The exact lines are in [kit.md](kit.md#voice).

It's made to copy and bend. Swap a model, add or drop a job, or write a kit
for 16 GB laptops. Pantry doesn't change: the kit only adds words to what
your friends' programs already list.

## Host a job

Open `kit.md` and pick a job your computer can hold: each section says what
it needs. Paste its two lines into a terminal. Line 1 downloads the program
and the model, checks that each file is the one the kit means (by its
sha256), and prints `OK`, or `FAILED` beside the file that isn't. Already
have the model? Skip line 1 and put your file's path in line 2. Line 2
starts it with `svrngs run`, so it keeps running after a restart. Then, on
your home page, press **Look for programs running on this computer**, and
lend it to your group under the job's name ([lend.md](../../docs/guide/lend.md)).

For **embed**, tick **For programs** after lending it. Your friends see
its address first and use `/v1/embeddings`; the chat page is not its job.

What your friends send it goes to your computer and nowhere else.

## Run it

In svrngs's source folder, start your Pantry and leave it running, then, in
a second terminal, ask for the page:

    node apps/pantry/pantry.mjs serve
    node apps/model-kit/describe.mjs

It finds your Pantry's address and key in your svrngs folder (`~/.svrngs`,
or `$SVRNGS_DIR` if you set it), asks it what your groups lend, and sends
each model one small real request of its job's kind: a one-word chat, an
embedding, a second of silence to transcribe, a word to speak, one tiny
image, one decision. Each line says whose computer it is, the job's kind,
and one of:

- **answering**, with how long it took;
- **lists a model, didn't answer**, with why: the friend's program is
  running, but the request failed;
- **asleep**: the computer didn't answer.

Beside each it prints what the kit says the model is good and bad at. A
model the kit doesn't name is shown as **not in the kit**, with no
description and no request. The page ends with the jobs nobody lists now.

## Build on it

Give a coding agent the page and say what you want, for example "turn a
recorded meeting into a filled-in form." The guide has a prompt to paste:
[If you build](../../docs/guide/models.md#if-you-build). The agent says
which jobs do which part, or what's missing and why, and writes a program
that talks to one address, your Pantry, with the same calls any
OpenAI-compatible program makes, each naming a `<person>/<job>` from the
page. `decide` is the one job asked by its address instead of by name: the
page prints that address beside it, such as `/Eli/decide/v1/systemone`.

The agent writes the program; you run it on real data. Let the agent test
it on something it made up. Your own recordings and documents then go only
to your friends' computers that the program calls, never to the agent.

## Make it yours

Copy `apps/model-kit/` and edit `kit.md`. A section is a job: its heading is
the id its server lists (llama-server's `--alias` sets it), or a
**Listed as** line names it when the server picks its own. **Kind** is one
of `chat`, `embeddings`, `transcription`, `speech`, `images` or
`decisions`, and says which request `describe` sends. Pin every file by its
revision and sha256, and say what the model is bad at as plainly as what
it's good at: an agent plans from those words.

    node --test apps/model-kit/
