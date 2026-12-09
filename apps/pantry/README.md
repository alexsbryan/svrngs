# The pantry

Your friends lend models and tools on their own computers. The pantry is the
one place on yours that shows them, and the one address your interface talks
to.

- **Shape:** yours alone. A program on your computer, for your own chat app.
- **Run it:** [Run it](#run-it), from svrngs's source
  ([run one](../../docs/guide/examples.md#3-run-one)).
- **How it's made:** `pantry.mjs` asks each lend its protocol; nothing is
  registered.
- **Change it:** [Write an adapter](#write-an-adapter).

The pantry is a template: copy `apps/pantry/` and run it with Node 24 or
later.

It keeps no list of kinds. A server that answers OpenAI's `/v1/models` is a
model. A server that answers MCP's `tools/list` over Streamable HTTP is a
tool: it is asked as MCP's revision 2026-07-28 asks first, then after
`initialize`, as earlier revisions ask. There is nothing to register, no
card and no matcher: the pantry asks each lend its protocol.

## Run it

    node apps/pantry/pantry.mjs list
    node apps/pantry/pantry.mjs serve

`list` shows what every group you hold lends now: each model with its
`<lender>/<model>` id, each tool with its read-only or destructive
annotation, and each person whose computer did not answer. `serve` prints
one address and the path of its API-key file; keep it running.

The pantry asks this computer's svrngs, at its data dir `$SVRNGS_DIR`,
else `~/.svrngs`, through `svrngs.mjs` beside it (a copy of
`apps/client/svrngs.mjs`), which never sends svrngs's token, to svrngs or
to a lend. `--record DIR` names another data dir, and `--port N` names
another port. Without one, `serve` takes the address it took last time,
kept in your data dir's `pantry-port`, so the address you pasted into your
interface keeps working after a restart. If another program holds that
address, `serve` names it and stops; it never moves in silence. It listens
on 127.0.0.1 only and requires the interface's bearer key on every request:
loopback alone does not distinguish your program from a contained program.
The key is made once, owner-only, in `pantry-token` beside `api`; it is
the pantry's own, not svrngs's token, and is never sent to a lend. Browser requests
are refused. Requests stay at the selected lend's origin, and credential-bearing
discovery never follows redirects.

The pantry keeps what the record answered for 30 seconds, and what each
lend answered for 4, so a friend whose computer is asleep costs one ask,
not one per message. Each answer says how old what it used is: `list` in
its headings and lines, a routed answer in `x-pantry-looked` and
`x-pantry-probed`, and a refusal in its message.

## Point your interface at it

In any OpenAI-compatible interface, set the OpenAI base URL to the address
`serve` printed, with `/v1` (for example `http://127.0.0.1:8787/v1`). Your
interface's model picker is the matcher: it lists `ana/coder`, `sam/voice`
and the rest, and a request goes to the friend whose id it names.
Set the interface's API key to the contents of `pantry-token`, as the start
line says. The vision bridge takes that same key from its client's request
and carries it to your pantry, for the vision call too; it keeps no key of its own.

Some interfaces keep speech-to-text and speech in settings of their own.
Point those at the same address; if they ask for a model, name the
`sam/stt` or `sam/voice` id you see in `list`.

For a friend's tool, open your interface's MCP settings and paste their
tool's address from `list`, with `/mcp` on the end
(`http://…/mcp`). The tool runs on their computer as them, not as you.

## For a program you write

Two more things on the same address, behind the same key, for a program
that builds on what your groups lend.

**What the pantry found, as data.** `GET /pantry/lends` answers what `list`
prints, as JSON:

    curl -H "Authorization: Bearer $(cat ~/.svrngs/pantry-token)" \
      http://127.0.0.1:8787/pantry/lends

- `lends`: one entry for each lend. It has whose it is (`person`, and
  `handle`, which tells two people of one name apart), its `group` and
  `name`, and its `protocol`: `model`, `tool` or `neither`.
  - A model lend has `models`. Each is what the server itself said of it,
    every field kept, with `as`, the id to ask for it by.
  - A tool lend has `tools`, each with its `effect`.
  - A lend that is neither has `why`.
  - `looked` is how many seconds ago the lend last answered.
- `unlisted`: each person whose computer did not say what it lends, with
  `why` and the `group`.
- `looked`: how many seconds ago the record was asked.

**A route by path, for a request that names no model.** Most requests name
their model in the body, and the pantry routes by it. One that names none
goes by its path:

    /<person>/<lend>/<path>

`<person>` is the handle `list` and `/pantry/lends` show, `<lend>` is the
lend's name, and the rest reaches that lend at `<path>` as it is: the
method, the query, the body and the answer are untouched. For example,
`POST /cy/megatron/v1/systemone` reaches `/v1/systemone` on Cy's lend
`megatron`. The lend need not be a model or a tool.

One fact decides the route: whether the body names a model. A body that
names one is routed by it, whatever its path, so nobody's name can take a
request meant for a model. A lend's name is always its own whole part of
the path, never left out.
`GET /pantry/lends` itself is always the pantry's own.

A path the pantry cannot follow is refused, and nothing is sent anywhere:

| The path | The answer |
|---|---|
| names a person two people in your groups share | 409, with each one's handle to ask by |
| names a lend that person does not lend | 404, with the names of what they lend |
| names a lend that person lends twice under one name | 409, with what to do |
| names a person whose computer did not answer | 503, with why |
| names nobody in your groups, in a request with no model | 400, with both ways to name a lend |

## Recipes: two shell lines per server

Each row serves on 127.0.0.1, then lends the port. svrngs keeps back the
routes of each that change the lender's computer, without your typing them
(`crates/svrngs-node/src/programs/`, and "What svrngs keeps back on its own" in
docs/guide/lend.md); the door answers them 403. Add a row with a pull request,
not a pantry change.

| What | Serve on your computer | Lent to your groups |
|---|---|---|
| Chat and vision (the curated pair) | `llama-server -m Qwen3.6-35B-A3B-UD-IQ4_NL.gguf --jinja --alias coder --host 127.0.0.1 --port 8101 -c 8192 -ngl 99`<br>(vision: add `--mmproj mmproj-F16.gguf`, the Gemma-4-26B projector) | `svrngs share 8101 --program llama-server --name ana-coder --group <group>` |
| Speech out (Kokoro v0.9.0) | `podman run --rm -p 127.0.0.1:8107:8880 ghcr.io/remsky/kokoro-fastapi-cpu:v0.9.0` | `svrngs share 8107 --program kokoro --name sam-voice --group <group>` |
| Speech to text (whisper.cpp + wrapper) | `whisper-server -m ggml-base.en.bin --host 127.0.0.1 --port 8106 -l en` then `node apps/pantry/examples/whisper/server.mjs --upstream http://127.0.0.1:8106 --port 8110 --model stt` | `svrngs share 8110 --program whisper-server --name sam-stt --group <group>` |
| Tools (any native MCP Streamable HTTP server) | serve it on `127.0.0.1:8108` with its endpoint at `/mcp` | `svrngs share 8108 --program mcp --name sam-tools --group <group>` |

The curated pair is `unsloth/Qwen3.6-35B-A3B-MTP-GGUF` and
`unsloth/gemma-4-26B-A4B-it-GGUF`; the public file, revision and sha256 are
in svrn-docs `rings/demo/runs/models/2026-10-22-models/SCOPE.md`. Pull the same bytes before
you serve them. The full measured recipe, with every refused route, is there
and in svrn-docs `rings/demo/runs/models/2026-10-22-scope/SCOPE.md`.

A stdio MCP server goes behind a bridge to Streamable HTTP, but a stock
bridge passes none of the door's headers: the tool cannot tell who is
calling. Use a native Streamable HTTP server when the tool must act per
person.

## To add something

| You want to lend | Do this |
|---|---|
| A model, of any runtime or modality | Run any server that answers OpenAI's `/v1/models` and `/v1/chat/completions` (or transcription, speech, embeddings, images) on 127.0.0.1, then `svrngs share <port> --program <anything> --name <name> --group <group>`. The pantry asks it; nobody adds it to a list. |
| A tool | Run any MCP Streamable HTTP server on 127.0.0.1, then `svrngs share <port> --program <anything> --name <name> --group <group>`. `list` shows its tools and annotations. |
| Behaviour: vision bridging, a voice pipeline, retrieval, guardrails | Write a small OpenAI-in, OpenAI-out server that calls your own pantry's address, and point your interface at it. The vision bridge in `examples/bridge/` is the worked example. |

## Write an adapter

An adapter is a small server you run on your own computer, in front of your
own pantry: OpenAI in, OpenAI out. Your interface points at the adapter, and
the adapter calls the pantry at the address `serve` printed. It holds no
friend's address of its own, so every lend it reaches is reached as you, and
the friend's door counts you.

`examples/bridge/` is the worked example, the vision bridge. A strong coder
that cannot see still gets a screenshot:

    pantry serve --port 8787
    node apps/pantry/examples/bridge/server.mjs \
      --upstream http://127.0.0.1:8787 --vision ana/vision --port 8120

Point your interface at `http://127.0.0.1:8120/v1`. Every request passes
through untouched unless it is a chat that carries an image. Each image is
sent to `ana/vision` with the bridge's one prompt — the layout, every
visible string, the element hierarchy, and any defect — and the description
takes the image's place before the request goes on to the model you named,
with `tools` intact. The answer streams back, and `x-pantry-model` and
`x-pantry-bridged-by` name both hops.

It is a small thing to copy, not a promise. In the measured run the vision
model missed a clipped badge and a cut-off table column, and the coder
proposed selectors that did not exist (svrn-docs `rings/demo/runs/models/2026-10-22-scope/SCOPE.md`
§1.7). Try your own screenshots before you rely on it. The screenshot is
sent to the friend who lends the vision model, as everything else you send
is.

To write your own, copy the shape: read the request, change only what needs
changing, forward it to `--upstream`, and pipe the answer back. Leave the
model id an id, `tools` and the other fields as they came, and name the
lends you used in the response's headers.

## The trust lines

A lent tool acts on the lender's computer with the lender's permissions.
The door decides who may reach it and how many at once; it does not decide
what the tool does. Read a tool's annotation before you let a model call it.

A friend's tool output enters your model's context, and a friend's model
sees what you send it. Send what you are willing to share with that person.

The pantry names an asleep, full or unknown lender and why. It never
quietly puts another model in its place. When a lend does not answer,
`list` names that person and the reason.
