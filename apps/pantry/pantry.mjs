#!/usr/bin/env node
// The pantry: one place that shows what your groups lend and one OpenAI-
// compatible address that routes each request to the friend who lends it.
//
//   node apps/pantry/pantry.mjs list
//   node apps/pantry/pantry.mjs serve [--port N]
//
// Both ask this computer's svrngs, at its data dir (`$SVRNGS_DIR`, else
// `~/.svrngs`), through svrngs.mjs, which never sends svrngs's token: not
// to svrngs, and not to a lend. `--record DIR` names another data dir.
// The pantry knows a lend by asking it: OpenAI's `/v1/models` is a model;
// MCP's tools/list over Streamable HTTP, on any revision from 2025-06-18
// to 2026-07-28 (mcp.mjs), is a tool. It keeps no kind list, no card and
// no matcher.
//
// On its address a request is routed by one fact, whether its body names a
// model: one that does goes to the lend that answers that model; one that
// names none goes by its path, `/<person>/<lend>/<path>`. `GET /pantry/lends`
// is what `list` found, as data.

import http from 'node:http';
import { randomBytes } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Readable } from 'node:stream';

import { toolsAt } from './mcp.mjs';
import { authorized, destination } from './boundary.mjs';
import { dataDir as svrngsDir, svrngs } from './svrngs.mjs';

/// How long what discovery found is kept in this process: a friend's computer
/// that did not answer is not dialled again on every message, and what it said
/// is said with its age.
export const FOUND_FOR = 4000;

/// How long the record's `/v1/lends` answer is kept: its fan-out waits up to
/// `ANSWER_WITHIN` (3 s) on each friend (`crates/svrngs-node/src/node.rs:109`),
/// the asleep one's dial included, so a friend whose computer is asleep costs
/// one ask per half minute, not one per message. Named once, and apart from
/// how long a lend's answer is kept.
export const LENDS_FOR = 30000;

/// How long one probe waits for a lend's `/v1/models` or MCP answer:
/// `crates/svrngs-node/src/dial.rs:30`'s 4 s, the slowest working dial on this
/// host times 3. Its own constant, not how long an answer is kept.
const DISCOVERY_TIMEOUT = 4000;

/// Where the pantry keeps the address a person pasted into their interface,
/// and its key: `--state`, else this computer's svrngs data dir.
function dataDir(option) {
  return option || svrngsDir();
}

// The interface's key is the pantry's own, and never forwarded.
function accessAt(state) {
  const dir = dataDir(state);
  const path = join(dir, 'pantry-token');
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  try {
    writeFileSync(path, randomBytes(32).toString('base64url'), { flag: 'wx', mode: 0o600 });
  } catch (e) {
    if (e.code !== 'EEXIST') throw e;
  }
  const key = readFileSync(path, 'utf8').trim();
  if (!/^[A-Za-z0-9_-]{43}$/.test(key)) throw new Error(`${path} holds no pantry key`);
  return key;
}

/// The address the last start took, if one was kept.
function keptPort(dir) {
  try {
    const port = Number(readFileSync(join(dir, 'pantry-port'), 'utf8').trim());
    return Number.isInteger(port) && port > 0 && port < 65536 ? port : null;
  } catch {
    return null;
  }
}

/// Keep the address this start took, so the next one takes it again.
function keepPort(dir, port) {
  if (!port) return;
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'pantry-port'), `${port}\n`);
}

/// Glassbox: with PANTRY_LOG=debug, every probe, route and skip is written.
function note(...words) {
  if (process.env.PANTRY_LOG === 'debug') console.error('pantry:', ...words);
}

function secondsAgo(at, now) {
  return Math.max(0, Math.round((now() - at) / 1000));
}

async function get(record, route) {
  const res = await record.fetch(route, { signal: AbortSignal.timeout(DISCOVERY_TIMEOUT) });
  if (!res.ok) {
    await res.body?.cancel();
    throw new Error(`${route} answered ${res.status}`);
  }
  return res.json();
}

/// Every lend this computer's groups hold now, and the people whose
/// computer did not say what they lend. A person's lend is told apart by the
/// key their computer is dialled by, so two people of one name keep two ids.
/// The record's answer is kept for [`LENDS_FOR`] in this process, so a friend
/// asleep is not dialled on every message; `refresh` asks it again before
/// that time. `record` is this computer's svrngs (svrngs.mjs `svrngs`).
const keptLends = new Map();

export async function lendsNow(record, { clock = Date.now, refresh = false } = {}) {
  const base = record.dir;
  const now = clock();
  const kept = keptLends.get(base);
  if (!refresh && kept && now - kept.at < LENDS_FOR) {
    note('kept lends', base, `looked ${secondsAgo(kept.at, clock)}s ago`);
    return { ...kept.seen, at: kept.at, asked: false };
  }
  const held = await get(record, '/v1/groups');
  const groups = Array.isArray(held.groups) ? held.groups : [];
  const lends = [];
  const unlisted = [];
  const seen = new Set();
  for (const group of groups) {
    const id = group.id;
    // A group an older svrngs made changes no more, and svrngs answers 410
    // for its lends (`older` in /v1/groups says why): it lends nothing.
    if (group.older) {
      note('skipped group', id, group.older);
      continue;
    }
    const body = await get(record, `/v1/lends?namespace=${encodeURIComponent(id)}`);
    for (const lend of body.lent || []) {
      const key = `${lend.person}\u0000${lend.key}\u0000${lend.name}\u0000${lend.origin}`;
      if (seen.has(key)) continue;
      seen.add(key);
      lends.push({ ...lend, group: id });
    }
    for (const [why, people] of [
      ['asleep', body.unanswered],
      ['not admitted', body.unheard],
      ['refused', body.refused],
      ['older svrngs', body.older],
    ]) {
      for (const person of people || []) unlisted.push({ person, why, group: id });
    }
  }
  const found = { lends: handles(lends), unlisted };
  keptLends.set(base, { at: now, seen: found });
  note('asked lends', base, `${found.lends.length} lend, ${unlisted.length} unlisted`);
  return { ...found, at: now, asked: true };
}

/// Whether the record names this prefix at all: a lend's handle, or a person
/// whose computer did not answer. A prefix it does not name sends a request
/// back to the record, in case a lend has appeared since.
function namesLender({ lends, unlisted }, prefix) {
  return (
    lends.some((lend) => lend.handle === prefix) ||
    unlisted.some((person) => person.person === prefix)
  );
}

/// What the record says, from what is kept when it is fresh and names the
/// prefix; otherwise asked now. A prefix it kept but does not name is asked
/// again, so a lend that appeared since is found.
async function lendsFor(record, clock, prefix) {
  const seen = await lendsNow(record, { clock });
  if (prefix === undefined || seen.asked || namesLender(seen, prefix)) return seen;
  note('asked lends again', record.dir, `does not name ${prefix}`);
  return lendsNow(record, { clock, refresh: true });
}

/// A readable handle for each lend's person, unique by the key their
/// computer is dialled by: the name alone when it is one person's, else the
/// name and as much of the key as tells them apart. Never one dropped.
function handles(lends) {
  const byName = new Map();
  for (const lend of lends) {
    if (!byName.has(lend.person)) byName.set(lend.person, new Set());
    byName.get(lend.person).add(lend.key || '');
  }
  for (const lend of lends) {
    const keys = [...byName.get(lend.person)];
    if (keys.length === 1) {
      lend.handle = lend.person;
      continue;
    }
    const mine = lend.key || lend.name;
    let width = 8;
    while (
      width < mine.length &&
      keys.filter((other) => other.slice(0, width) === mine.slice(0, width)).length > 1
    ) {
      width += 4;
    }
    lend.handle = `${lend.person}~${mine.slice(0, width)}`;
  }
  return lends;
}

/// What a lend answers when it is asked by protocol: a model, a tool, or
/// neither, with the reasons kept. Its address on this computer answers a
/// program only asked as this computer's person, `ask` (svrngs.mjs's
/// `fetch`), which svrngs takes off before the lend's service is asked.
async function probe(origin, ask) {
  const base = origin.replace(/\/+$/, '');
  const why = [];
  let couldNotJudge = false;
  const timedOut = (e) =>
    e?.name === 'TimeoutError' ||
    e?.name === 'AbortError' ||
    /abort|timeout/i.test(e?.message || '');
  try {
    const res = await ask(`${base}/v1/models`, {
      headers: { accept: 'application/json' },
      signal: AbortSignal.timeout(DISCOVERY_TIMEOUT),
    });
    if (res.ok) {
      const body = await res.json();
      if (Array.isArray(body.data)) {
        const models = body.data
          .filter((m) => m && m.id !== undefined)
          .map((m) => ({ ...m, id: String(m.id) }));
        if (models.length) return { protocol: 'model', models };
        why.push('/v1/models answered no models');
      } else {
        why.push('/v1/models answered no model list');
      }
    } else {
      await res.body?.cancel();
      why.push(`/v1/models answered ${res.status}`);
    }
  } catch (e) {
    why.push(`/v1/models did not answer (${e.message})`);
    couldNotJudge = couldNotJudge || timedOut(e);
  }
  try {
    const tools = await toolsAt(base, DISCOVERY_TIMEOUT, ask, note);
    return { protocol: 'tool', tools };
  } catch (e) {
    why.push(`MCP did not answer (${e.message})`);
    couldNotJudge = couldNotJudge || timedOut(e);
  }
  return { protocol: 'neither', why: why.join('; '), couldNotJudge };
}

/// What discovery found, kept for [`FOUND_FOR`] in this process: a friend
/// who is asleep is not dialled on every message. Its age is said by `list`
/// and in each refusal.
const discovered = new Map();

export async function discover(origin, clock, ask) {
  const now = clock();
  const kept = discovered.get(origin);
  if (kept && now - kept.at < FOUND_FOR) {
    note('kept', origin, `looked ${secondsAgo(kept.at, clock)}s ago`, kept.seen.protocol);
    return { ...kept.seen, at: kept.at };
  }
  const seen = await probe(origin, ask);
  discovered.set(origin, { at: now, seen });
  note(
    'probed',
    origin,
    '→',
    seen.protocol,
    seen.models
      ? `${seen.models.length} model`
      : seen.tools
        ? `${seen.tools.length} tool`
        : seen.why,
  );
  return { ...seen, at: now };
}

/// The id a lend's model is listed and routed by: its lender's handle and
/// the model's own id, and the lend's name between them when another lend
/// of that person's already took it. The one home of the form `list` shows
/// and `serve` routes by.
function modelId(lend, model, taken) {
  const id = `${lend.handle}/${model}`;
  return taken.has(id) ? `${lend.handle}/${lend.name}/${model}` : id;
}

/// What your groups lend now, each lend asked by its protocol.
export async function list({ record = svrngs(), clock = Date.now } = {}) {
  const { lends, unlisted, at } = await lendsNow(record, { clock });
  const found = [];
  const used = new Set();
  for (const lend of lends) {
    const seen = await discover(lend.origin, clock, record.fetch);
    if (seen.protocol === 'model') {
      seen.models = seen.models.map((m) => {
        const id = modelId(lend, m.id, used);
        used.add(id);
        return { ...m, as: id };
      });
    } else {
      note('skipped', lend.name, seen.why || seen.protocol);
    }
    found.push({
      group: lend.group,
      key: lend.key,
      name: lend.name,
      person: lend.person,
      handle: lend.handle,
      origin: lend.origin,
      kind: lend.kind,
      limit: lend.limit,
      using: lend.using,
      ...seen,
      looked: secondsAgo(seen.at, clock),
    });
  }
  return { lends: found, unlisted, looked: secondsAgo(at, clock) };
}

export async function formatList({ lends, unlisted, looked: lendsLooked }) {
  const lines = [
    lendsLooked === undefined
      ? 'What your groups lend now:'
      : `What your groups lend now (the record looked ${lendsLooked}s ago):`,
  ];
  for (const lend of lends) {
    const who = `${lend.person}'s computer`;
    const looked = ` — looked ${lend.looked}s ago`;
    if (lend.protocol === 'model') {
      const models = lend.models.map((m) => m.as).join(', ');
      lines.push(`  ${who} — ${lend.origin} — model ${models}${looked}`);
    } else if (lend.protocol === 'tool') {
      const tools = lend.tools.map((t) => `${t.name} (${t.effect})`).join(', ');
      lines.push(`  ${who} — ${lend.origin} — tool ${tools}${looked}`);
    } else if (lend.couldNotJudge) {
      lines.push(`  ${who} — ${lend.origin} — could-not-judge: ${lend.why}${looked}`);
    } else {
      lines.push(`  ${who} — ${lend.origin} — neither: ${lend.why}${looked}`);
    }
  }
  for (const person of unlisted) {
    lines.push(`  ${person.person}'s computer — ${person.why}`);
  }
  return lines.join('\n');
}

/// The models every lend answers now, each id prefixed by its lender's
/// handle, and why a lend could not be judged. With `prefix`, only that
/// lender's lends are asked, so another friend's asleep computer is not
/// waited on to answer a request that does not name it.
async function modelsNow(record, clock, prefix) {
  const { lends, unlisted, at } = await lendsFor(record, clock, prefix);
  const data = [];
  const index = new Map();
  const unjudged = new Map();
  for (const lend of lends) {
    if (prefix !== undefined && lend.handle !== prefix) continue;
    const seen = await discover(lend.origin, clock, record.fetch);
    if (seen.protocol !== 'model') {
      if (seen.protocol === 'neither') {
        if (!unjudged.has(lend.handle)) unjudged.set(lend.handle, []);
        unjudged.get(lend.handle).push({ lend, why: seen.why, at: seen.at });
      }
      note('skipped', lend.name, seen.why || seen.protocol);
      continue;
    }
    for (const model of seen.models) {
      const id = modelId(lend, model.id, index);
      if (index.has(id)) continue;
      index.set(id, { lend, model: model.id, probed: seen.at });
      data.push({ ...model, id, object: model.object || 'model', owned_by: id });
    }
  }
  return { data, index, unjudged, unlisted, at };
}

function unlistedWhy(unlisted, person) {
  const hit = unlisted.find((u) => u.person === person);
  return hit ? hit.why : null;
}

function fault(res, status, error, extra = {}) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify({ error, ...extra }));
}

function collect(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

/// The multipart form's `model`, and a way to write the lend's own id back
/// without touching another byte of the body.
function multipartModel(raw, contentType) {
  const found = /boundary=(?:"([^"]+)"|([^;]+))/.exec(contentType || '');
  if (!found) return null;
  const boundary = (found[1] || found[2]).trim();
  const text = raw.toString('latin1');
  const lower = text.toLowerCase();
  const name = lower.indexOf('name="model"');
  if (name < 0) return null;
  const part = text.lastIndexOf(`--${boundary}`, name);
  if (part < 0) return null;
  const headersEnd = text.indexOf('\r\n\r\n', name);
  if (headersEnd < 0) return null;
  const start = headersEnd + 4;
  const end = text.indexOf(`\r\n--${boundary}`, start);
  if (end < 0) return null;
  return {
    model: text.slice(start, end),
    rewrite(value) {
      return Buffer.from(text.slice(0, start) + value + text.slice(end), 'latin1');
    },
  };
}

/// The lend's own id written back into a JSON or multipart body, and the
/// body to send: nothing else in it changes.
function rewriteModel(raw, contentType, model) {
  if ((contentType || '').includes('multipart/form-data')) {
    const found = multipartModel(raw, contentType);
    if (!found) return null;
    return { body: found.rewrite(model), model: found.model };
  }
  let asked;
  try {
    asked = JSON.parse(raw.toString('utf8'));
  } catch {
    return null;
  }
  if (!asked || typeof asked.model !== 'string') return null;
  return { body: Buffer.from(JSON.stringify({ ...asked, model })), model: asked.model };
}

/// The lend a path names, `/<person>/<lend>/<path>`: the person by the
/// handle `list` shows, the lend by its own name, each one whole segment,
/// and the rest the path the lend is asked at, as it is. A lend's name is
/// always said, so the second segment is never read as part of a path.
/// Null when the record names no such person; else the lend, or the
/// refusal that says what the path got wrong and what would be right.
async function byPath(record, clock, url) {
  const cut = /^\/([^/?]+)\/([^/?]+)/.exec(url);
  if (!cut) return null;
  let person;
  let name;
  try {
    [person, name] = [decodeURIComponent(cut[1]), decodeURIComponent(cut[2])];
  } catch {
    return null;
  }
  const rest = url.slice(cut[0].length);
  const path = rest.startsWith('/') ? rest : `/${rest}`;
  const { lends, unlisted, at } = await lendsFor(record, clock, person);
  const looked = secondsAgo(at, clock);
  const refuse = (status, error, extra = {}) => ({
    refusal: { status, error, extra: { person, lend: name, looked, ...extra } },
  });
  const theirs = lends.filter((lend) => lend.handle === person);
  if (!theirs.length) {
    const alike = [...new Set(lends.filter((l) => l.person === person).map((l) => l.handle))];
    if (alike.length) {
      return refuse(
        409,
        `${alike.length} people in your groups are called ${person}, so a path cannot tell whose ${name} it means; ask by one of ${alike.join(', ')}`,
        { handles: alike },
      );
    }
    const why = unlistedWhy(unlisted, person);
    if (!why) return null;
    return refuse(
      503,
      `${person}'s computer did not answer (${why}) as last looked ${looked}s ago, so ${person}/${name} cannot be answered`,
      { why },
    );
  }
  const named = theirs.filter((lend) => lend.name === name);
  if (named.length === 1) {
    try {
      destination(named[0].origin, path);
    } catch (e) {
      return refuse(400, e.message);
    }
    return { lend: named[0], path, at };
  }
  const names = [...new Set(theirs.map((lend) => lend.name))];
  if (!named.length) {
    return refuse(
      404,
      `${person} lends nothing called ${name} (the record looked ${looked}s ago); ${person} lends ${names.join(', ')}`,
      { lends: names },
    );
  }
  return refuse(
    409,
    `${person} lends ${named.length} things called ${name}, so a path cannot tell them apart; ask by a model one of them answers, or ask ${person} to give one another name`,
  );
}

/// One request carried to the lend chosen for it and its answer carried
/// back, by either route: the caller's headers less what names this address
/// or holds a credential, `body` as it is to be sent, and the answer's own
/// status, headers and bytes, with whose lend answered said beside them.
async function carry(req, res, record, { lend, path, body, what, head: mine, extra = {} }) {
  const upstream = destination(lend.origin, path);
  const headers = { ...req.headers };
  delete headers.host;
  delete headers.connection;
  // The body goes whole, under a length counted below. The caller's own
  // framing beside that length is two framings in one request, which a
  // sender must not send (RFC 9112, 6.2) and the stand-in svrngs answers
  // 400 (pantry.test.mjs, "a body that arrived chunked").
  delete headers['content-length'];
  delete headers['transfer-encoding'];
  // A friend's lend never receives the person's own credentials:
  // svrngs.mjs asks as this computer's person with a code of its own,
  // never svrngs's token, and svrngs takes the code off before the
  // lend's service is asked.
  delete headers.authorization;
  delete headers.cookie;
  // Caller-controlled headers cannot opt this forwarding program into signing.
  for (const name of Object.keys(headers)) if (name.startsWith('x-svrngs-')) delete headers[name];
  if (body.length) headers['content-length'] = String(body.length);
  // A caller gone before the answer's end ends the ask of the lend with it,
  // so a lender's program is not left answering nobody. An answer carried
  // to its end closes too, and so does one destroyed below because the
  // lend's own broke off: neither is a caller gone, with an ask left to end.
  const gone = new AbortController();
  res.on('close', () => {
    if (res.writableEnded || res.errored) return;
    note('caller gone', what, '→ ended the ask of', lend.handle, lend.name);
    gone.abort();
  });
  note('routed', what, '→', lend.handle, lend.name, lend.origin);
  let answer;
  try {
    answer = await record.fetch(upstream.href, {
      method: req.method,
      headers,
      body: body.length ? body : undefined,
      signal: gone.signal,
    });
  } catch (e) {
    return fault(
      res,
      502,
      `${lend.person}'s lend ${lend.name} did not answer, so ${what} cannot be answered`,
      { ...extra, lend: lend.name, why: e.message },
    );
  }
  // Each header as the lend sent it, a repeated set-cookie included.
  const head = {};
  for (const [name, value] of answer.headers)
    head[name] = name in head ? [head[name], value].flat() : value;
  res.writeHead(answer.status, {
    ...head,
    'x-pantry-person': lend.handle,
    'x-pantry-lend': lend.name,
    ...mine,
  });
  if (!answer.body) return res.end();
  // node keeps a head until the first byte of its body, and a stream a lend
  // opens has none until the lend has something to say: sent now, so the
  // caller is not left waiting on an answer that has begun.
  res.flushHeaders();
  Readable.fromWeb(answer.body)
    .on('error', (e) => res.destroy(e))
    .pipe(res);
  return undefined;
}

/// The pantry's answer to one request on its address: `record` is this
/// computer's svrngs (svrngs.mjs `svrngs`), which asks each lend at its
/// address; `access` the key a caller shows.
export function handler({ record, access, clock = Date.now }) {
  return async (req, res) => {
    try {
      if (!authorized(req.headers, access)) {
        note('refused caller');
        return fault(res, 401, 'send the key in pantry-token as Authorization: Bearer <key>');
      }
      try {
        destination('http://pantry.localhost', req.url);
      } catch (error) {
        note('refused target', error.message);
        return fault(res, 400, error.message);
      }
      if (req.method === 'GET' && req.url === '/v1/models') {
        const { data, at } = await modelsNow(record, clock);
        res.writeHead(200, {
          'content-type': 'application/json',
          'x-pantry-looked': `${secondsAgo(at, clock)}s`,
        });
        return res.end(JSON.stringify({ object: 'list', data }));
      }
      if (req.method === 'GET' && req.url === '/pantry/lends') {
        const found = await list({ record, clock });
        res.writeHead(200, {
          'content-type': 'application/json',
          'x-pantry-looked': `${found.looked}s`,
        });
        return res.end(JSON.stringify(found));
      }
      const raw = await collect(req);
      const asked = rewriteModel(raw, req.headers['content-type'], '');
      if (!asked) {
        const named = await byPath(record, clock, req.url);
        if (!named) {
          note('refused', req.url, 'names no model and no lend by path');
          return fault(
            res,
            400,
            'a request to the pantry names its model in its body, or its lend by its path, /<person>/<lend>/<path>',
          );
        }
        if (named.refusal) {
          note('refused path', req.url, named.refusal.error);
          return fault(res, named.refusal.status, named.refusal.error, named.refusal.extra);
        }
        const { lend, path, at } = named;
        const what = `${lend.handle}/${lend.name}${path}`;
        const head = { 'x-pantry-looked': `${secondsAgo(at, clock)}s` };
        return carry(req, res, record, { lend, path, body: raw, what, head });
      }
      const prefix = asked.model.split('/')[0];
      const { index, unjudged, unlisted, at } = await modelsNow(record, clock, prefix);
      const found = index.get(asked.model);
      if (!found) {
        const missed = unjudged.get(prefix);
        if (missed?.length) {
          const { lend, why, at: probed } = missed[0];
          return fault(
            res,
            503,
            `${lend.person}'s lend ${lend.name} could not be judged (${why}); it was looked ${secondsAgo(probed, clock)}s ago, so ${asked.model} cannot be answered`,
            { model: asked.model, lend: lend.name, why, looked: secondsAgo(probed, clock) },
          );
        }
        const why = unlistedWhy(unlisted, prefix);
        const looked = secondsAgo(at, clock);
        if (why) {
          return fault(
            res,
            503,
            `${prefix}'s computer did not answer (${why}) as last looked ${looked}s ago, so ${asked.model} cannot be answered`,
            { model: asked.model, why, looked },
          );
        }
        return fault(
          res,
          404,
          `no lend answers ${asked.model} (the record looked ${looked}s ago)`,
          { model: asked.model, looked },
        );
      }
      const { lend, model, probed } = found;
      const written = rewriteModel(raw, req.headers['content-type'], model);
      if (!written) {
        return fault(res, 400, `the body's model cannot be rewritten for ${asked.model}`);
      }
      const head = {
        'x-pantry-looked': `${secondsAgo(at, clock)}s`,
        'x-pantry-probed': `${secondsAgo(probed, clock)}s`,
      };
      return carry(req, res, record, {
        lend,
        path: req.url,
        body: written.body,
        what: asked.model,
        head,
        extra: { model: asked.model },
      });
    } catch (e) {
      if (!res.headersSent) fault(res, 500, `the pantry could not answer: ${e.message}`);
      else res.destroy(e);
      return undefined;
    }
  };
}

/// One OpenAI-compatible address on 127.0.0.1, routed by `model`, or by
/// path for a request that names none (`byPath`). Without
/// `--port` it takes the address it took last time, from the data dir's
/// `pantry-port`, so the address a person pasted into their interface stays;
/// another program holding it is said by name, never moved past in silence.
export async function serve({
  record = svrngs(),
  port,
  host = '127.0.0.1',
  state,
  access = accessAt(state),
  clock = Date.now,
} = {}) {
  if (!access || !['127.0.0.1', '::1'].includes(host))
    throw new Error('the pantry needs a caller key and a loopback listener');
  const dir = dataDir(state);
  const wanted = port === undefined ? (keptPort(dir) ?? 0) : port;
  const server = http.createServer(handler({ record, access, clock }));
  await new Promise((resolve, reject) => {
    server.once('error', (e) => {
      if (e.code === 'EADDRINUSE') {
        reject(
          new Error(
            `Another program on this computer holds 127.0.0.1:${wanted}; pantry serve stops rather than move the address`,
          ),
        );
      } else {
        reject(e);
      }
    });
    server.listen(wanted, host, resolve);
  });
  const actual = server.address().port;
  if (port === undefined || port > 0) keepPort(dir, actual);
  return {
    port: actual,
    url: `http://${host}:${actual}`,
    close: () =>
      new Promise((resolve) => {
        server.close(resolve);
        server.closeAllConnections?.();
      }),
  };
}

async function main(argv) {
  const [verb, ...rest] = argv;
  const options = {};
  for (let i = 0; i < rest.length; i += 1) {
    if (rest[i] === '--record') options.record = svrngs(rest[++i]);
    else if (rest[i] === '--port') options.port = Number(rest[++i]);
    else if (rest[i] === '--state') options.state = rest[++i];
    else throw new Error(`unknown option ${rest[i]}`);
  }
  if (verb === 'list') {
    console.log(await formatList(await list(options)));
    return;
  }
  if (verb === 'serve') {
    const at = await serve(options);
    console.log(`Point your interface at ${at.url}/v1`);
    console.log(
      `Set its API key to the contents of ${join(dataDir(options.state), 'pantry-token')}.`,
    );
    return;
  }
  console.error('usage: pantry list | pantry serve [--port N] [--record DIR] [--state DIR]');
  process.exitCode = 2;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main(process.argv.slice(2)).catch((e) => {
    console.error(`pantry: ${e.message}`);
    process.exitCode = 1;
  });
}
