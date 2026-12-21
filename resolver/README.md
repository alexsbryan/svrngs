# Short invitation resolver

Deployed at `https://join.svrnme.sh/` in Vercel project `svrngs-join`.
The public native lifecycle proof and its limits are recorded in
`../demo/runs/relay-meet/2026-11-04/README.md`.

`createResolver({token, pepper, url?, debug?, phrase?})` in `handler.mjs` returns a Fetch-API
handler `(Request, trustedIngressIp) => Promise<Response>`. Node 24+; no SDK
or dependency install. The hosting adapter must supply the actual ingress IP,
never a caller's forwarded header. Missing IP/configuration refuses service.
The default URL is the operator's Free database; credentials stay server-side.
This directory starts no listener.

## Kept awake

Upstash archives a free database after at least 14 days with no use
(<https://upstash.com/docs/redis/help/faq>, read 2026-12-20), and warns by
email first. `.github/workflows/resolver-awake.yml` makes one lookup a week of
a phrase nobody was given, which the store answers `missing`: one of the
month's misses each time, and no key held. It fails, and GitHub says so, when
the store does not answer. GitHub stops scheduled runs in a public repository
after 60 days with no activity in it; start it again from the Actions tab.

## Vercel Node hosting adapter

`api/join.mjs` is the one hosting adapter, a `fetch` Web Handler (Vercel's
recommended shape; no build step). `vercel.json` routes every path on the
project's domain to it and bundles `handler.mjs`, `store.mjs` and `words.txt`
(their `import.meta.url` reads are outside `api/`). It sets no `runtime`: Vercel
autodetects the Node.js runtime from `package.json`'s `engines.node` `24.x`
(the project's default) — an explicit `nodejs20.x` is both discontinued and an
invalid runtime config on this project. `package.json` also sets
`"type": "module"` for the `.mjs` imports.

The adapter supplies the trusted ingress IP from the platform-overwritten
`x-forwarded-for` header, left-most value. Vercel's request-headers contract
(<https://vercel.com/docs/headers/request-headers>, read 2026-11-04) states the
platform "overwrite[s] the X-Forwarded-For header and do[es] not forward
external IPs ... to prevent IP spoofing", and that `x-real-ip` and
`x-vercel-forwarded-for` are "identical to the x-forwarded-for header". That
overwritten value is therefore the real client IP and a caller cannot set it;
there is no fallback to any client-supplied header. An absent or malformed
value, or a missing server-side token or pepper, reaches `handler.mjs`'s `configuration`
refusal and answers 503 `unavailable`, never a defaulted identity.

The Upstash bearer token is read only from the server-side environment variable
`SVRNGS_RESOLVER_TOKEN`; it is never written into the site, the build or a
process argument. Set it with `vercel env add SVRNGS_RESOLVER_TOKEN production`
and paste at the prompt (never on the command line), then deploy.

POST `/` implements the native signed contract in
`../demo/runs/onboarding/2026-11-04-native/README.md`. It additionally accepts
signed `status` with null token. GET `/<phrase>` returns the ordinary
invitation and canonical page origin as JSON, for the native-arrival UI.
An HTML navigation instead redirects to that canonical page's native-install
mode, carrying the ordinary token in its fragment. It uses `no-store` and
`no-referrer`; missing/invalid canonical-page data refuses the handoff. HTML
answers that are not a redirect contain only fixed text, and at most one
quoted word of letters, under a script-free policy.
The canonical page reuses its name form and installation/copy controls without
redeeming a browser identity. The short-address host is never a download source.
There is no list route, CORS access, background retry or generation seeding.
Debug events contain operation/verdict only, never phrases, IPs or tokens.

`read()` turns the path into the one phrase it can mean before any store call:
any case, any run of other characters between parts (`-`, `%20`, `.`, `_`,
`+`, `/`), the number glued to a word or split, a query string ignored, and one
slip in a word (a letter changed, added, dropped or two neighbors swapped)
read as the only word it can be. Each request is still one lookup of one
phrase against the same budgets, so forgiveness gives a guesser nothing. Five
of EFF's words with no number are a phrase issued before this resolver and keep
resolving: an open one until its day ends, a closed or expired one as ended.

Each answer says what happened. An address that cannot be read is 404
`wrong` and names the part: the shape ("three words and a four-digit
number") or the word ("“acron” isn't one of the words"), and to check it with
whoever gave it. A well-formed phrase never issued is 404 `missing`, "No
invitation has this address", since reservations are permanent and tell it
apart from `ended`. Ended (200) includes instructions to reopen svrngs. A
limit, a pending publication or a provider failure is 503 `unavailable`,
`Retry-After: 60`, with manual-retry guidance and the way around it: ask for
the link in a chat or its QR code, which do not use this address.

## What the store holds

The store keeps no phrase, no invitation and no page address, and a
publication gives it none. Everything it keeps hangs from the pepper, a
secret only the hosting's environment holds. `handler.mjs` `derive` is
HKDF-SHA256 of the pepper under a label and a text: of a phrase, `index` is
the name the store finds its reservation by and `secret` is the AES-256-GCM
key that seals `{token, page, until}` under a fresh nonce. A lookup derives
both from the phrase in its path. The phrase is also kept sealed for its
owner, under `owner` of the signed owner, id, group, expiry and page, so a
repeated publication or a `status` returns the phrase first issued.
Unsealing that fails answers 503 `unavailable` and the debug event
`unavailable:sealed`.

What stays readable in the store: each reservation's state and expiry,
SHA-256 of its owner and id, of those with group, expiry and page, and of
its invitation; the lengths of what is sealed; and the counters, kept by
owner key and by SHA-256 of a network.

### The pepper

`SVRNGS_RESOLVER_PEPPER` is 32 random bytes or more as base64url, such as
`openssl rand -base64 32 | tr '+/' '-_' | tr -d '='` prints. Set it as the
token is set, then deploy:

```sh
vercel env add SVRNGS_RESOLVER_PEPPER production
```

Paste it at the prompt, never on the command line. It is read once as the
adapter loads and is never logged. Absent, shorter than 32 bytes or not
base64url, every request answers 503 `unavailable` (`configuration`) and the
store is asked nothing: there is no resolver without one.

Keep the pepper as it is while invitations are open. Under another pepper an
open short address answers `missing`, and its owner's repeated publication
answers `unavailable`, until the first one is back. The link and the QR code
still work, closing still works, and a new publication gets a working
address. Each of those addresses ends within a day either way.

To change it, stop publishing for a day so no short address is open, then
set the new one and deploy. Or change it at once and accept that day.

### Reservations made before

The resolver before this one kept the phrase and `{token, page, until}` as
they were. Those reservations keep resolving until they end, with no step
taken: a lookup also sends the phrase, which finds one by its old name
(`store.mjs`, `HMGET`), and the store answers its secret as `plain`, read as
the JSON it is (`secret:plain`). Which name found a reservation decides how it
is read, never what its stored value looks like: found by its index, plain
text is refused as any secret that does not unseal is. An address found under
both names, a phrase drawn again, names neither and is refused (`collision`),
since a publication gives the store no phrase to check the old name with. A
phrase the store holds plain is never told to an owner: a repeated
publication of one of those answers `unavailable`, and its link and QR code
still work. One that never opened is given a new phrase and index when its
owner next publishes. Closing one works as before. They need the pepper set
like every request, and none of them depends on its value. No invitation
lasts longer than a day (`store.mjs`, `lifetime`), so one day after this
resolver last replaced that one at `join.svrnme.sh`, none of them is open.
Delete then: `phrase` in a lookup's request, and in `store.mjs` the second
`HMGET` field, the `collision` it can find, `plain` and `r.phrase` in the
`HDEL`; the `plain` reading in `handler.mjs`; and the five-word reading in
`read()`. From then a phrase issued before answers `missing` where it answered
`ended`.

If that earlier resolver is put back, every short address this one issued
stops working, since that one finds a reservation by its phrase alone: a
lookup answers `missing` and a repeated publication `unavailable`. Closing
still works, and so do the link and the QR code. When this one returns, those
whose day has not ended work again, and what the earlier one issued meanwhile
reads as reservations made before. To roll back without that gap, stop
publishing for a day first, as for changing the pepper.

## Lifecycle and limits

`store.mjs` owns the atomic lifecycle and limits. Permanent reservations bind
owner/id, digest, expiry and the phrase's index, not group names or
capability. A pending reservation holds its index before any secret write;
one that never opened told nobody its phrase, and takes the phrase of the
request that opens it, whose key sealed that request's secret. Secret keys
have absolute expiry. The final open marker makes them visible; close deletes the secret
before its final closed marker. An interrupted close reads unavailable until
retry, not falsely ended. A response lost after commit is uncertain to the
caller; the same signed operation reconciles it. Never initialize the generation
from the handler. See the store survey's RESET.md for rollback limitations.

The 100,000 reservation cap counts hash fields conservatively (a published
reservation uses two fields), so allocation can stop earlier. Redis used_memory
at 100 MB also stops allocation; reads/closure remain available under their own
quotas.

Guessing is bounded by misses, not lookups. A miss is a lookup of a phrase
never issued; finding an open, ended or pending invitation spends none, so
real arrivals no longer spend the guessers' budget. A miss spends its
network's budget, 30 an hour and 100 a day, and the global one, 1,000 a day
and 20,000 a month (`MISSES`). A network over its budget has every lookup
refused, hits too, with one answer (429, "Too many addresses from here
didn't match an invitation", try again in an hour or tomorrow); a spent global
budget refuses every lookup until its bucket turns (503). Both are checked
from the counters alone, so a refusal says nothing about which phrases exist.
Every lookup and status also counts per network, 30 a minute and 300 a day,
and toward 30,000 a month, which keeps accepted commands inside Upstash Free's
500,000: 30,000 public operations at 9 commands at most plus 3,000 mutations
at 16 is 318,000. Refused requests still cost 5 or 6 commands each, and no
limit inside the store can bound them; only one at the hosting edge could.
A network is an IPv4 address, or an IPv6 /56, one household's usual
allocation, so a host cannot rotate through its /64 for fresh budgets; a
mapped IPv4 address (`::ffff:a.b.c.d`) is kept whole.

The worst case, every miss of a month spent guessing while all 100 slots
(`OPEN`) stay open, finds one with chance 20,000 x 100 / (818^3 x 10^4) =
3.7e-7, about 1 in 2.7 million; `resolver-contracts.test.mjs` holds it at
1e-6 or less, reading the values the script runs. Commands per lookup,
measured on redis-server 7.2.4 with every inner call counted: a hit 9, a miss
7, an ended phrase 8, a refusal 5 or 6, an address that cannot be read 0.

Global/IP/owner counters are shared and expire after 32 days; calendar
month boundaries are checked against Redis TIME. Active-secret bounds use
expiry scores reserved before writing a capability, independent of TTL cleanup
timing. New allocation leaves two close/recovery attempts per active-secret
slot near the global monthly mutation ceiling. Metered-command proof and
failure-injection transcripts belong to the recorded resolver run.

`node web/tests/run.mjs unit` runs the original isolated signature/ingress,
provider-failure and hosting-adapter contracts without a store process.
`node web/tests/run.mjs integration` runs `web/tests/resolver.integration.test.mjs`;
it needs `redis-server` and `redis-cli` on PATH, owns a Unix-socket-only Redis child
with AOF and cleans it on exit. Both tiers remain in `scripts/check.sh`.

## Wordlist attribution

`words.txt` is EFF Short Wordlist 1, in source order with dice indices removed,
whitespace regrouped, and **only `yo-yo` removed** to keep hyphens as separators.
Copyright Electronic Frontier Foundation, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
[Source](https://www.eff.org/files/2016/09/08/eff_short_wordlist_1.txt);
[explanation](https://www.eff.org/deeplinks/2016/07/new-wordlists-random-passphrases).

It is the one home of the words. Read aloud, five of them caused typos, and
1,079 pairs in it are one letter apart (afar/ajar, alike/alive), so a slip
could spell another word. `handler.mjs` derives the drawn list from it as it
loads, in about 20 ms: sorted shortest first, then alphabetically, a word is
kept unless a word already kept is within one edit of it (Levenshtein
distance 1). That keeps 818 words, no two within one edit, and needs no second
list to keep in step; `words.txt` itself still reads the five-word phrases
issued before it. A phrase is three independent `crypto.randomInt`
draws from the 818 and a four-digit number, such as `cedar-otter-robin-4821`,
with rejection sampling and no modulo bias: 818^3 x 10^4 possibilities,
42.32 bits. A collision refuses this attempt; a later explicit retry samples
again, with no tight internal retry loop.
