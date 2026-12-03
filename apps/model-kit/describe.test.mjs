// describe's page against a fake Pantry: an in-process server that answers
// `/pantry/lends` with list()'s structure (apps/pantry/pantry.mjs `list`) and
// routes as Pantry does, by the body's `model`, or by path when the body
// names none. Each request it is sent is kept, so a test can say what was
// asked and where.

import assert from 'node:assert/strict';
import http from 'node:http';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { describe, pantryAt, readKit } from './describe.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const KEY = 'model-kit-test-key';
const kit = readKit(readFileSync(join(HERE, 'kit.md'), 'utf8'));

function body(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

function json(res, status, value, headers = {}) {
  res.writeHead(status, { 'content-type': 'application/json', ...headers });
  res.end(JSON.stringify(value));
}

const lend = (person, name, models, more = {}) => ({
  group: 'g',
  key: `${person}-key`,
  name,
  person,
  handle: person,
  origin: `http://${person}-${name}.localhost:1/`,
  kind: 'x',
  limit: null,
  using: 0,
  protocol: 'model',
  models: models.map((id) => ({ id, object: 'model', as: `${person}/${id}` })),
  at: 0,
  looked: 2,
  ...more,
});

/** A fake Pantry: `found` is what /pantry/lends answers, `answer(seen)` each
 * routed request's answer, as [status, value, headers]. */
async function pantry(found, answer) {
  const requests = [];
  const server = http.createServer(async (req, res) => {
    const raw = await body(req);
    if (req.headers.authorization !== `Bearer ${KEY}`) return json(res, 401, { error: 'key' });
    if (req.url === '/pantry/lends') return json(res, 200, found, { 'x-pantry-looked': '2s' });
    const text = raw.toString('latin1');
    let model = /name="model"\r\n\r\n([^\r]*)/.exec(text)?.[1];
    try {
      model ??= JSON.parse(text).model;
    } catch {
      // A multipart body: its model was read above.
    }
    const seen = { path: req.url, model, text };
    requests.push(seen);
    const [status, value, headers = { 'x-pantry-lend': 'it' }] = answer(seen);
    if (Buffer.isBuffer(value)) {
      res.writeHead(status, headers);
      return res.end(value);
    }
    return json(res, status, value, headers);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    at: { url: `http://127.0.0.1:${server.address().port}`, key: KEY },
    requests,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}

const line = (page, id) => page.split('\n').find((l) => l.startsWith(`${id} `)) ?? '';

test('a model that answers its kind reads answering, with the kit beside it', async (t) => {
  const audio = Buffer.concat([Buffer.from('RIFF'), Buffer.alloc(40)]);
  const fake = await pantry(
    {
      lends: [
        lend('bo', 'fast', ['fast']),
        lend('ana', 'embed', ['embed']),
        lend('ana', 'voice', ['voice']),
        lend('dee', 'images', ['sd-cpp-local']),
      ],
      unlisted: [],
      looked: 2,
    },
    ({ path }) =>
      ({
        '/v1/chat/completions': [200, { choices: [{ message: { content: 'OK' } }] }],
        '/v1/embeddings': [200, { data: [{ embedding: [0.1, 0.2] }] }],
        '/v1/audio/speech': [200, audio, { 'content-type': 'audio/wav', 'x-pantry-lend': 'voice' }],
        '/v1/images/generations': [200, { data: [{ b64_json: 'aGk=' }] }],
      })[path],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });

  assert.match(line(page, 'bo/fast'), /bo's computer · chat · answering/);
  assert.match(
    page,
    /A fast general model.*Good at: most everyday jobs.*\(kit suggestion; host file unknown\)/,
  );
  assert.match(line(page, 'ana/embed'), /embeddings · answering/);
  assert.match(line(page, 'ana/voice'), /speech · answering/);
  assert.match(
    line(page, 'dee/sd-cpp-local'),
    /images · answering/,
    "joined by the kit's Listed as",
  );
  const chat = fake.requests.find((r) => r.path === '/v1/chat/completions');
  assert.equal(JSON.parse(chat.text).max_tokens, 1);
  assert.equal(chat.model, 'bo/fast', "the request names the lend's routed id");
  assert.match(
    page,
    /nobody lists it now: transcribe \(parakeet-tdt-0\.6b-v3\.oss-align\.q8_0\), transcribe-any, coder, decide\./,
  );
});

// The id nemo-speech lists for the kit's Parakeet file, seen on an M2 Max 2026-11-28.
const PARAKEET = 'parakeet-tdt-0.6b-v3.oss-align.q8_0';

test('a transcription sends a second of silence as multipart, naming its model', async (t) => {
  const fake = await pantry(
    { lends: [lend('ana', 'transcribe', [PARAKEET])], unlisted: [], looked: 0 },
    () => [200, { text: '' }],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(line(page, `ana/${PARAKEET}`), /transcription · answering/);
  const [sent] = fake.requests;
  assert.equal(sent.path, '/v1/audio/transcriptions');
  assert.equal(sent.model, `ana/${PARAKEET}`);
  assert.match(sent.text, /RIFF.{4}WAVEfmt /s);
});

test('a swapped model keeps its job probe but not the suggested model claims', async (t) => {
  const fake = await pantry(
    { lends: [lend('ana', 'transcribe', ['replacement-asr'])], unlisted: [], looked: 0 },
    () => [200, { text: 'hello' }],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(line(page, 'ana/replacement-asr'), /transcription · answering/);
  assert.match(line(page, 'ana/replacement-asr'), /listed id differs from kit/);
  assert.doesNotMatch(page, /ana\/replacement-asr.*\n +.*kit suggestion/);
  assert.equal(fake.requests[0].model, 'ana/replacement-asr');
});

test('several new ids under one job are could-not-judge until one is named', async (t) => {
  const fake = await pantry(
    { lends: [lend('ana', 'transcribe', ['new-asr', 'diarization'])], unlisted: [], looked: 0 },
    () => {
      throw new Error('the model is ambiguous');
    },
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(page, /ana\/transcribe.*could-not-judge: multiple listed ids: new-asr, diarization/);
  assert.doesNotMatch(page, /nobody lists it now: transcribe/);
  assert.equal(fake.requests.length, 0);
});

// Plant: a server that lists its model and fails the request never reads answering.
test('a model that lists but fails its request reads "didn\'t answer", never answering', async (t) => {
  const fake = await pantry(
    {
      lends: [lend('cy', 'coder', ['coder']), lend('bo', 'fast', ['fast'])],
      unlisted: [],
      looked: 0,
    },
    ({ model }) =>
      model === 'cy/coder'
        ? [500, { error: { message: 'model failed to load' } }]
        : [200, { error: 'an answer with no choices' }],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  for (const id of ['cy/coder', 'bo/fast']) {
    assert.match(line(page, id), /lists a model, didn't answer/);
    assert.doesNotMatch(line(page, id), /answering/);
  }
  assert.match(line(page, 'cy/coder'), /model failed to load/, 'with why');
  assert.match(line(page, 'bo/fast'), /not with a chat answer/);
});

test('an asleep computer reads asleep, whether the record or a request says so', async (t) => {
  const fake = await pantry(
    {
      lends: [lend('eli', 'decide', ['decide'])],
      unlisted: [{ person: 'dee', why: 'asleep', group: 'g' }],
      looked: 0,
    },
    () => [503, { error: "eli's computer did not answer (asleep)", why: 'asleep' }, {}],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(page, /dee's computer +asleep: what it lends can't be seen now/);
  assert.match(line(page, 'eli/decide'), /decisions · asleep: eli's computer did not answer/);
  assert.doesNotMatch(line(page, 'eli/decide'), /answering/);
});

test('an unlisted person from the live record is named rather than printed as an object', async (t) => {
  const fake = await pantry(
    {
      lends: [],
      unlisted: [{ person: { person: 'dee', person_key: 'key' }, why: 'asleep', group: 'g' }],
      looked: 0,
    },
    () => {
      throw new Error('no lend to ask');
    },
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(page, /dee's computer +asleep: what it lends can't be seen now/);
});

test("a lend's own 503 is a failure, not asleep: the computer answered", async (t) => {
  const fake = await pantry(
    { lends: [lend('bo', 'fast', ['fast'])], unlisted: [], looked: 0 },
    () => [503, { error: { message: 'Loading model' } }, { 'x-pantry-lend': 'fast' }],
  );
  t.after(fake.close);
  assert.match(
    line(await describe({ pantry: fake.at, kit }), 'bo/fast'),
    /didn't answer: Loading model/,
  );
});

// Plant: a model the kit doesn't name gets no description and no request.
test('a model not in the kit is listed as not in the kit, never described or asked', async (t) => {
  const fake = await pantry(
    { lends: [lend('ana', 'notes', ['notes'])], unlisted: [], looked: 0 },
    () => [200, { choices: [] }],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  assert.match(line(page, 'ana/notes'), /ana's computer · lists a model · not in the kit$/);
  assert.doesNotMatch(page, /notes.*\n +.*kit suggestion/);
  assert.equal(fake.requests.length, 0);
});

test('a decision goes by path to the lend, its body naming no model', async (t) => {
  const fake = await pantry(
    {
      lends: [lend('eli', 'clef box', ['decide'], { handle: 'eli~ab12cd34' })],
      unlisted: [],
      looked: 0,
    },
    ({ path }) =>
      path === '/eli~ab12cd34/clef%20box/v1/systemone'
        ? [200, { answers: { blue: { type: 'noul', noul: 0.98 } } }]
        : [404, { error: 'no such route' }],
  );
  t.after(fake.close);
  const page = await describe({ pantry: fake.at, kit });
  const [sent] = fake.requests;
  assert.equal(sent.path, '/eli~ab12cd34/clef%20box/v1/systemone', "the lend's handle and name");
  assert.equal(sent.model, undefined, 'a body naming a model would be routed by it');
  assert.equal(JSON.parse(sent.text).questions.blue.type, 'noul');
  assert.match(
    line(page, 'eli/decide'),
    /decisions · answering .* ask at \/eli~ab12cd34\/clef%20box\/v1\/systemone/,
  );
});

test("Pantry's address and key are read where Pantry keeps them", () => {
  const dir = mkdtempSync(join(tmpdir(), 'model-kit-'));
  assert.throws(() => pantryAt(dir), /start it with node apps\/pantry\/pantry.mjs serve/);
  writeFileSync(join(dir, 'pantry-port'), '8787\n');
  writeFileSync(join(dir, 'pantry-token'), 'k\n');
  assert.deepEqual(pantryAt(dir), { url: 'http://127.0.0.1:8787', key: 'k' });
});

test('every kit section names a kind describe can ask', () => {
  assert.deepEqual(
    [...kit.values()].map((s) => [s.job, s.kind]),
    [
      ['embed', 'embeddings'],
      ['transcribe', 'transcription'],
      ['transcribe-any', 'transcription'],
      ['voice', 'speech'],
      ['fast', 'chat'],
      ['coder', 'chat'],
      ['images', 'images'],
      ['decide', 'decisions'],
    ],
  );
  for (const section of kit.values()) assert.ok(section.good && section.bad, section.job);
  assert.deepEqual(
    [...kit.values()].map((s) => [s.job, s.open]),
    [
      ['embed', 'address'],
      ['transcribe', 'page'],
      ['transcribe-any', 'address'],
      ['voice', 'page'],
      ['fast', 'page'],
      ['coder', 'page'],
      ['images', 'address'],
      ['decide', 'address'],
    ],
  );
});
