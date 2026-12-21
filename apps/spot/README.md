# Spot

Lend your group a model you pay a provider for, for the night, without
giving anyone your key. Your friends chat with it from their phone or
computer, as themselves; you see who used how many tokens, never what they
wrote; at the time you set, or when the tokens you allowed are spent, it
stops answering.

- **Shape:** lent. A program on your computer, holding the budget; svrngs
  holds the door.
- **Run it:** [below](#metered-mode-per-person-limits), from svrngs's source
  ([run one](../../docs/guide/examples.md#3-run-one)).
- **How it's made:** [How it works](#how-it-works).
- **Change it:** `server.mjs` is the entry, `metered.mjs` the metered lend,
  `ledger.mjs` its token journal, `auth.mjs` upstream credentials,
  `chatgpt.mjs` / `claude.mjs` / `openai.mjs` the three upstream dialects,
  `page.js` the chat. Restart it after a change.

## Metered mode: per-person limits

Metered mode makes Spot a service that says it counts `tokens` (through
`GET /svrngs.json`), reads the lender's per-person allowance from
`x-svrngs-terms`, and holds each person's tokens in a durable journal before
calling the provider. The door adds the friend's identity (`x-svrngs-key`)
and the lender's terms; friends never see either.

Start it with a lend secret (which svrngs's door will add), a journal, and
the upstream credentials:

```
node apps/spot/server.mjs --port 8090 \
  --upstream chatgpt --auth ~/.codex/auth.json \
  --secret ~/.svrngs-spot/secret --journal ~/.svrngs-spot/tokens.jsonl \
  --budget 2000000 --model chat=<provider-model-id> --until 02:00
```

```
node apps/spot/server.mjs --port 8090 \
  --upstream claude --auth ~/.claude/.credentials.json \
  --secret ~/.svrngs-spot/secret --journal ~/.svrngs-spot/tokens.jsonl \
  --budget 2000000 --model chat=<provider-model-id> --until 02:00
```

```
node apps/spot/server.mjs --port 8090 \
  --upstream openai --provider https://api.deepinfra.com/v1/openai \
  --api-key-file ~/.svrngs-spot/deepinfra.key \
  --secret ~/.svrngs-spot/secret --journal ~/.svrngs-spot/tokens.jsonl \
  --budget 2000000 --model deepseek-flash=deepseek-ai/DeepSeek-V4.1-Flash-1017 --until 02:00
```

- `--upstream openai|chatgpt|claude`. Without `--upstream`, `--provider`
  means `openai`; an auth file with Codex/opencode `openai` tokens or
  `claudeAiOauth` is detected.
- `--auth <file>`:
  - ChatGPT: Codex `auth.json` (`tokens.access_token`, `refresh_token`,
    `account_id`), or opencode's `auth.json` `openai`/`codex` entry, or
    `--auth <opencode-auth.json> --auth-provider <entry>`.
  - Claude: Claude Code `~/.claude/.credentials.json` (`claudeAiOauth`), an
    opencode `anthropic` entry, a generic OAuth JSON file, a JSON `{ "key": ... }`,
    or a plain API key file; `--api-key-file <file>` is Anthropic/OpenAI-compatible
    API key shorthand.
  - OpenAI-compatible: `--api-key-file <file>`, a plain key in `--auth`,
    a JSON `{ "key": ... }`, or `--auth <opencode-auth.json> --auth-provider <name>`
    (for example `deepinfra` or `openrouter`).
- `--secret <file>`: the value svrngs's door adds as `Authorization: Bearer <secret>`
  in place of any key a client sends. Required for metered mode.
- `--journal <file>`: the synced JSONL token journal. A hold is written and
  fsynced before work starts; an open hold counts at its maximum until closed
  once. A torn last line is cut; a bad record refuses to start.
- `--budget <tokens>`: everyone together, across resets and restarts. Leave it
  out for no global cap.
- `--model <name>=<id>`: the name friends see and the provider's own id.
- `--until HH:MM` (its next one) or a date and time. Leave it out for none.
- `--check`: send one tiny chat through the chosen upstream (no listener or
  journal) and print the status and tokens; use it before sharing.
- `--report --journal <file>`: print each person's and everyone's used,
  settled and held tokens.

OAuth access tokens are refreshed when expired or once on a 401, and the
auth file is rewritten atomically (0600), preserving its other fields. Keep
one writer per auth file: prefer a copy or stop Codex/Claude Code from
refreshing the same file at the same time.

### Lend it

1. On your home page: **This computer → Lend apps → localhost:8090**, name it,
   program `spot`, tick the group. The share review reads `/svrngs.json` and
   offers **Each person may use, in tokens**; set it to 20% of `--budget`
   (for 2,000,000 that is `400000`). Press **Lend it**, then under **What you
   lend → More settings** add header `Authorization` with value
   `Bearer <contents of --secret>`. Tick **For programs** so friends see
   **Connect** first.
   CLI alternative: `svrngs share 8090 --name chat --program spot --group <group> --counts tokens --limit 5`,
   then set the token allowance and the Authorization header on its lend row.
2. A friend joins the group, presses **Connect** beside the model, and points
   opencode (or any OpenAI-compatible client) at the copied address plus `v1`,
   with any placeholder API key (`none`) and model `chat`. Spot's own chat page
   also works from the group's page.
3. `svrngs unshare chat` stops lending it; **Start everyone again** on the lend
   row starts a new per-person period (the global budget keeps counting).
   Removing the member or unsharing revokes access at the door.

## Legacy mode: the door adds your provider key

Without `--secret`, Spot keeps its original shape: it forwards the
`Authorization` header svrngs's door added (your provider key) and counts
tokens in memory against one global `--budget`.

```
node apps/spot/server.mjs --port 8090 --provider https://api.deepinfra.com/v1/openai --model deepseek-flash=deepseek-ai/DeepSeek-V4.1-Flash-1017 --until 02:00 --budget 2000000
```

Lend it the same way, adding `Authorization: Bearer <your key>` on the lend
row. `--provider` is any OpenAI-compatible address ending where
`/chat/completions` goes on: DeepInfra, OpenRouter, Together, Groq, OpenAI.
This mode has no per-person allowances and no durable ledger; use metered mode
when limits per person matter.

## How it works

- `server.mjs` serves the page and `GET /v1/models`, `POST /v1/chat/completions`.
  In metered mode it also serves `GET /svrngs.json` (`{"svrngs":{"v":1,"counts":["tokens"]}}`)
  and `Link: </svrngs.json>; rel="service-desc"` on `/`, requires the lend
  secret, reads `x-svrngs-key` and `x-svrngs-terms`, and refuses with no
  person, no readable terms, no token allowance, or a spent allowance.
- `metered.mjs` bounds each request by a conservative prompt bound (serialized
  request bytes plus 4,096 tokens of room) and the stated reply limit, or by
  what remains when none is stated. It reserves a hold against both the
  person's allowance and the global budget before calling the upstream, then
  settles at the provider's reported tokens. Missing usage, a 2xx stream that
  ends without usage, or a client disconnect leaves the hold charged at its
  maximum; a non-2xx refusal charges nothing.
- `ledger.mjs` keys balances by `x-svrngs-key` and the terms' `period`, never
  by display name. Two friends with the same name are two balances; one
  person's devices share one.
- `chatgpt.mjs` speaks the Codex Responses endpoint (`/responses`): OAuth
  headers, `chatgpt-account-id`, `originator: codex_cli_rs`,
  `OpenAI-Beta: responses=experimental`, `store: false`, `stream: true`, and
  the required `instructions`, `reasoning`, `include` and `input` shape. It
  translates text, reasoning summaries, function calls and tool results to and
  from OpenAI Chat Completions. The subscription backend requires
  `max_output_tokens` of at least 16; smaller requests are refused locally.
- `claude.mjs` speaks Anthropic's `/v1/messages`: OAuth Bearer with the
  `claude-code-20250219,oauth-2025-04-20` beta headers, or `x-api-key`.
  It maps system messages, tool use/results, tool choices and streaming
  events, and counts input, cache-creation, cache-read and output tokens.
- `openai.mjs` forwards Chat Completions unchanged apart from model mapping,
  the output bound and `stream_options.include_usage`, and taps usage from the
  SSE stream or JSON answer.
- `page.html`, `page.js`, `markdown.js`: Spot's own chat page. Markdown is read
  into a closed set of tags built with DOM calls; no HTML from an answer is
  parsed, and nothing becomes a script or a `javascript:` link.

## What it does not do

- **It hides nothing from the provider.** Every message goes to the provider
  under your account, as if you had sent it. The ChatGPT subscription endpoint
  is an undocumented Codex backend and can change or enforce account limits.
  Lend only to people whose messages you are content to send as yours.
- **It stops answering; it does not stop being lent.** Past `--until`, with
  the global budget spent, or with a person's allowance spent, chats are
  refused until you reset, `svrngs unshare`, or stop the server.
- **A chat can pass a limit only by its own reply bound.** Holds are exact
  when the provider honors the output bound. A provider that ignores it, or a
  hidden prompt overhead beyond the 4,096-token margin, can make one answer
  exceed its hold; overruns are logged and charged as reported, never hidden.
- **It counts what the provider reports.** No usage is charged at the hold's
  maximum, not as zero.
- **OAuth files are rewritten.** Point `--auth` at a copy if another program
  refreshes the same file, and ensure Claude Code is signed in or use an API key.
- **The ChatGPT backend is SSE-only**, so non-streaming clients are aggregated
  by Spot; Claude and OpenAI-compatible upstreams keep their own streaming.
- **How many people at once is svrngs's**: `svrngs share ... --limit 3`.
- **It keeps no message log.** What it prints is all it says; send it to a
  file if you want one. `--report` reads the token journal.

## Tests

`server.test.mjs` (legacy and metered server, ledger, auth refresh and the
three upstreams against stand-ins) and `markdown.test.mjs` run in
`scripts/check.sh`'s "app laws". That svrngs's door adds the key in place of a
friend's and never lets it back is svrngs's own test,
`a_header_the_door_adds_is_given_on_the_home_page`
(`crates/svrngs-node/tests/home.rs`).
