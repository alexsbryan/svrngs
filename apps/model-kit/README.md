# Model kit

A starter set of eight models your friends host on their own computers, and
a page that says which of them your group can use right now. A person who
doesn't run models can build on them: they give that page to a coding
agent, say what they want, and the agent writes the program.

- **Shape:** yours alone. A file to read and a program on your computer,
  on top of your own Pantry (`apps/pantry/`).
- **Run it:** [below](#run-it), from svrngs's source, with Node 24 or later.
- **How it's made:** `kit.md` is the kit, `describe.mjs` the page.
- **Change it:** [Make it yours](#make-it-yours).

It's made to copy and bend. Swap a model, add or drop a job, or write a kit
for 16 GB laptops. Pantry doesn't change: the kit only adds words to what
your friends' servers already list.

## Host a job

Open `kit.md`, pick a job your computer can hold (each section says what it
needs), and paste its two lines into a terminal. Line 1 downloads the
program and the model, checks each file's sha256, and prints `OK` or the
file that failed. Line 2 starts it with `svrngs keep`, so it keeps running
after a restart. Then, on your home page, press **Look for programs
running on this computer**, and lend it to your group
([lend.md](../../docs/guide/lend.md)).

What your friends send it goes to your computer and nowhere else.

## Run it

Start your Pantry, then ask for the page:

    node apps/pantry/pantry.mjs serve
    node apps/model-kit/describe.mjs

It reads Pantry's address and key from your data dir (`$SVRNGS_DIR`, else
`~/.svrngs`), asks it what your groups lend, and sends each model one small
real request of its job's kind: a one-word chat, an embedding, a second of
silence to transcribe, a word to speak, one tiny image, one decision. Each
line says whose computer it is, the job's kind, and one of:

- **answering**, with how long it took;
- **lists a model, didn't answer**, with why: its server is up, but the
  request failed;
- **asleep**: the computer didn't answer.

Beside each it prints what the kit says the model is good and bad at. A
model the kit doesn't name is shown as **not in the kit**, with no
description and no request. The page ends with the jobs nobody lists now.

## Build on it

Give a coding agent the page and say what you want, for example "turn a
recorded meeting into a filled-in form." The agent says which jobs do which
part, or what's missing and why, and writes a program that talks to one
address, your Pantry, with ordinary OpenAI-style calls, each naming a
`<person>/<job>` from the page. A decision goes by path instead:
the page gives it.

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
