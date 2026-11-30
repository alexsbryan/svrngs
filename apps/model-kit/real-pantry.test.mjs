// describe against the real Pantry: Pantry's own `handler` (apps/pantry/
// pantry.mjs), asked in this process as a socket would ask it
// (apps/pantry/in-process.mjs), over a stand-in svrngs (apps/client/
// standin.mjs) whose record lends stand-in servers at their own addresses,
// as apps/pantry/pantry.test.mjs does. describe's own code runs unchanged:
// nothing here copies its requests or its reading of /pantry/lends.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { PORT, standin } from '../client/standin.mjs';
import { fetch, serveAt } from '../pantry/in-process.mjs';
import { handler } from '../pantry/pantry.mjs';
import { describe, readKit } from './describe.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const KEY = 'model-kit-real-pantry';
const kit = readKit(readFileSync(join(HERE, 'kit.md'), 'utf8'));
// Pantry is handed only the stand-in svrngs; this computer's data dir is never read.
// A fresh checkout has no target/ until something builds there.
mkdirSync(join(process.cwd(), 'target'), { recursive: true });
process.env.SVRNGS_DIR = mkdtempSync(join(process.cwd(), 'target', 'model-kit-home-'));

function body(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

function json(res, status, value) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(value));
}

let labels = 0;

/** A server lending one model, `id`; `answer(path, asked)` answers its other
 * routes as [status, value]. Every request it is sent is kept. */
function server(id, answer) {
  const requests = [];
  const label = `kit${++labels}`;
  const handle = async (req, res) => {
    const raw = (await body(req)).toString();
    requests.push({ method: req.method, path: req.url, body: raw });
    if (req.url === '/v1/models')
      return json(res, 200, { object: 'list', data: [{ id, object: 'model' }] });
    return json(res, ...answer(req.url, raw ? JSON.parse(raw) : {}));
  };
  return { label, handle, requests, origin: `http://${label}.localhost:${PORT}/` };
}

/** A group whose record lends `lends` ([person, name, server]) and names
 * `asleep` as people whose computer didn't answer; Pantry's handler on it. */
function group(lends, asleep = []) {
  const at = new Map(lends.map(([, , s]) => [s.label, s.handle]));
  const svrngs = standin((req, res) => {
    if (req.headers.host !== `127.0.0.1:${PORT}`) {
      const lend = at.get(req.headers.host.split('.localhost')[0]);
      return lend ? lend(req, res) : json(res, 404, { error: 'nothing is lent here' });
    }
    if (req.url === '/v1/groups') return json(res, 200, { groups: [{ id: 'g', name: 'g' }] });
    if (req.url.startsWith('/v1/lends?')) {
      return json(res, 200, {
        namespace: 'g',
        lent: lends.map(([person, name, s]) => ({ name, person, origin: s.origin, kind: 'x' })),
        unanswered: asleep,
        unheard: [],
        refused: [],
        older: [],
      });
    }
    return json(res, 404, { error: 'not a record route' });
  });
  const pantry = serveAt(handler({ record: svrngs.client, access: KEY }));
  return {
    at: { url: pantry.origin.replace(/\/$/, ''), key: KEY },
    close: () => (pantry.close(), svrngs.close()),
  };
}

const line = (page, id) => page.split('\n').find((l) => l.startsWith(`${id} `)) ?? '';

test("describe reads the real Pantry's lends and asks each lend through it", async (t) => {
  const fast = server('fast', (path, asked) =>
    path === '/v1/chat/completions'
      ? [200, { choices: [{ message: { role: 'assistant', content: 'OK' } }], seen: asked }]
      : [404, { error: 'no such route' }],
  );
  const coder = server('coder', () => [500, { error: { message: 'model failed to load' } }]);
  const decide = server('decide', (path) =>
    path === '/v1/systemone'
      ? [200, { answers: { blue: { type: 'noul', noul: 0.97 } } }]
      : [404, { error: 'only decisions' }],
  );
  const notes = server('notes', () => [200, { choices: [] }]);
  const g = group(
    [
      ['bo', 'fast', fast],
      ['cy', 'coder', coder],
      ['eli', 'decide', decide],
      ['ana', 'notes', notes],
    ],
    ['dee'],
  );
  t.after(g.close);

  const page = await describe({ pantry: g.at, kit, ask: fetch });

  // A chat lend answering, asked as the kit says: one token, its own id.
  assert.match(line(page, 'bo/fast'), /bo's computer · chat · answering/);
  const chat = fast.requests.find((r) => r.path === '/v1/chat/completions');
  assert.deepEqual(
    [JSON.parse(chat.body).model, JSON.parse(chat.body).max_tokens],
    ['fast', 1],
    "Pantry wrote back the lend's own id",
  );

  // A decision reached by path, with no model in its body.
  assert.match(
    line(page, 'eli/decide'),
    /decisions · answering .*ask at \/eli\/decide\/v1\/systemone/,
  );
  const decision = decide.requests.find((r) => r.method === 'POST');
  assert.equal(decision.path, '/v1/systemone');
  assert.equal(JSON.parse(decision.body).model, undefined);

  // Lists a model and fails its request: never answering.
  assert.match(line(page, 'cy/coder'), /lists a model, didn't answer: model failed to load/);
  assert.doesNotMatch(line(page, 'cy/coder'), /answering/);

  // A person whose computer didn't answer.
  assert.match(page, /dee's computer +asleep: what it lends can't be seen now/);

  // Not in the kit: listed, never asked.
  assert.match(line(page, 'ana/notes'), /lists a model · not in the kit$/);
  assert.deepEqual(
    notes.requests.map((r) => r.path),
    ['/v1/models'],
  );
});
