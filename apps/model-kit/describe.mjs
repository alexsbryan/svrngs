#!/usr/bin/env node
// What your group's models can do now, on one page, for a person or a coding
// agent to read:
//
//   node apps/model-kit/describe.mjs [--kit FILE]
//
// It asks your own Pantry (apps/pantry/) what your groups lend, joins each
// model to its section of kit.md by the id the server lists, and sends each
// one small real request of its job's kind through Pantry. A server that
// lists a model and fails that request never reads "answering". A model the
// kit doesn't name gets its listing only: no request, and no description.

import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const HERE = new URL('.', import.meta.url).pathname;

/// How long one request waits: a model's first answer after it loads can take
/// tens of seconds on a large file, and a wait past this reads "didn't answer".
export const ASK_WITHIN = 60000;

/// Glassbox: with MODEL_KIT_LOG=debug, every request, join and skip is written.
export function note(...words) {
  if (process.env.MODEL_KIT_LOG === 'debug') console.error('model-kit:', ...words);
}

/// Pantry's address and key, where Pantry keeps them: the data dir's
/// `pantry-port` and `pantry-token` (apps/pantry/pantry.mjs keptPort, accessAt).
export function pantryAt(dir = process.env.SVRNGS_DIR || join(homedir(), '.svrngs')) {
  const read = (name) => {
    try {
      return readFileSync(join(dir, name), 'utf8').trim();
    } catch {
      return '';
    }
  };
  const port = Number(read('pantry-port'));
  const key = read('pantry-token');
  if (!Number.isInteger(port) || port <= 0 || !key)
    throw new Error(`no Pantry address in ${dir}: start it with node apps/pantry/pantry.mjs serve`);
  return { url: `http://127.0.0.1:${port}`, key };
}

/// kit.md's sections by the id their server lists: `**Listed as:**` when it
/// names one in backticks, else the heading.
export function readKit(text) {
  const kit = new Map();
  for (const part of text.split(/^## /m).slice(1)) {
    const [heading, ...rest] = part.split('\n');
    const job = heading.trim();
    const body = rest.join('\n');
    // A field's value runs on over its bullet's indented lines.
    const field = (name) =>
      new RegExp(`\\*\\*${name}:\\*\\* *([^\\n]*(?:\\n {2,}[^\\n]+)*)`)
        .exec(body)?.[1]
        .replace(/\s+/g, ' ')
        .trim();
    const listed = /\*\*Listed as:\*\* *`([^`]+)`/.exec(body)?.[1];
    const summary = body
      .trim()
      .split(/\n\s*\n/)[0]
      .replace(/\s+/g, ' ');
    const kind = field('Kind');
    // A section with no kind is the kit's own words, not a job.
    if (!kind) continue;
    const open = field('Open');
    if (open !== 'page' && open !== 'address')
      throw new Error(`kit job ${job} must say Open: page or Open: address`);
    kit.set(listed ?? job, {
      job,
      kind,
      open,
      summary,
      good: field('Good at'),
      bad: field('Bad at'),
    });
  }
  return kit;
}

/// What `/pantry/lends` answers: list()'s structure (apps/pantry/pantry.mjs
/// `list`). Kept in this one function, so a change there changes one place.
export function lendsFrom(body) {
  if (!body || !Array.isArray(body.lends))
    throw new Error('/pantry/lends answered no list of lends');
  return {
    lends: body.lends,
    unlisted: Array.isArray(body.unlisted) ? body.unlisted : [],
    looked: body.looked,
  };
}

/// One second of silence, 16 kHz mono 16-bit WAV.
function silence() {
  const rate = 16000;
  const bytes = rate * 2;
  const wav = Buffer.alloc(44 + bytes);
  wav.write('RIFF', 0);
  wav.writeUInt32LE(36 + bytes, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate * 2, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(bytes, 40);
  return wav;
}

const asJson = (value) => ({
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify(value),
});

/// Each kind's one small request and what a real answer holds: the closed set
/// of kinds a kit section may name.
const KINDS = {
  chat: (id) => ({
    path: '/v1/chat/completions',
    init: asJson({ model: id, messages: [{ role: 'user', content: 'Say OK.' }], max_tokens: 1 }),
    holds: async (res) => Array.isArray((await res.json()).choices),
  }),
  embeddings: (id) => ({
    path: '/v1/embeddings',
    init: asJson({ model: id, input: 'hello' }),
    holds: async (res) => ((await res.json()).data?.[0]?.embedding?.length ?? 0) > 0,
  }),
  transcription: (id) => {
    const form = new FormData();
    form.append('model', id);
    form.append('file', new Blob([silence()], { type: 'audio/wav' }), 'silence.wav');
    return {
      path: '/v1/audio/transcriptions',
      init: { method: 'POST', body: form },
      holds: async (res) => typeof (await res.json()).text === 'string',
    };
  },
  speech: (id) => ({
    path: '/v1/audio/speech',
    init: asJson({ model: id, input: 'Hello' }),
    holds: async (res) => {
      const sound = Buffer.from(await res.arrayBuffer());
      return (
        (res.headers.get('content-type') || '').startsWith('audio/') ||
        sound.subarray(0, 4).toString() === 'RIFF'
      );
    },
  }),
  images: (id) => ({
    path: '/v1/images/generations',
    // One step at the smallest size sd-server takes (examples/server/api.md: 64-4096).
    init: asJson({
      model: id,
      prompt:
        'a red dot <sd_cpp_extra_args>{"sample_params":{"sample_steps":1}}</sd_cpp_extra_args>',
      size: '64x64',
      n: 1,
    }),
    holds: async (res) => Boolean((await res.json()).data?.[0]?.b64_json),
  }),
  // A decision names no model, so it goes by path, and the body must name
  // none: Pantry routes any body that names a model by that model.
  decisions: (_id, lend) => ({
    path: lend
      ? `/${encodeURIComponent(lend.handle)}/${encodeURIComponent(lend.name)}/v1/systemone`
      : '/v1/systemone',
    byPath: true,
    init: asJson({
      state: 'The sky is blue.',
      questions: { blue: { type: 'noul', instructions: 'Is the sky blue?' } },
    }),
    holds: async (res) => typeof (await res.json()).answers?.blue?.noul === 'number',
  }),
};

/// One request through Pantry: `answering`, `asleep` (Pantry's own 503: the
/// computer didn't answer) or `failed`, each with why.
export async function tryKind(pantry, ask, kind, id, lend) {
  const { path, init, holds } = KINDS[kind](id, lend);
  const started = Date.now();
  const headers = { ...init.headers };
  if (pantry.key) headers.authorization = `Bearer ${pantry.key}`;
  let res;
  try {
    res = await ask(`${pantry.url}${path}`, {
      ...init,
      headers,
      signal: AbortSignal.timeout(ASK_WITHIN),
    });
  } catch (e) {
    note('asked', id, path, 'no answer', e.message);
    return { state: 'failed', why: `no answer within ${ASK_WITHIN / 1000} s (${e.message})` };
  }
  const took = ((Date.now() - started) / 1000).toFixed(1);
  if (!res.ok) {
    const text = (await res.text()).slice(0, 200);
    let why = `answered ${res.status}: ${text}`;
    try {
      const said = JSON.parse(text).error;
      why = said?.message ?? said ?? why;
    } catch {
      // Not JSON: the text itself says why.
    }
    const pantrys = !res.headers.has('x-pantry-lend');
    note('asked', id, path, res.status, pantrys ? "Pantry's refusal" : "the lend's", why);
    return { state: res.status === 503 && pantrys ? 'asleep' : 'failed', why: String(why) };
  }
  try {
    if (await holds(res)) return { state: 'answering', took };
  } catch (e) {
    note('asked', id, path, 'unreadable answer', e.message);
  }
  return { state: 'failed', why: `answered ${res.status}, but not with a ${kind} answer` };
}

/// The page: every model your groups lend, joined to the kit.
export async function describe({ pantry = pantryAt(), kit, ask = fetch } = {}) {
  const res = await ask(`${pantry.url}/pantry/lends`, {
    headers: { authorization: `Bearer ${pantry.key}` },
    signal: AbortSignal.timeout(ASK_WITHIN),
  });
  if (!res.ok) throw new Error(`Pantry at ${pantry.url} answered ${res.status} to /pantry/lends`);
  const { lends, unlisted, looked } = lendsFrom(await res.json());
  const rows = [];
  const listed = new Set();
  const byJob = new Map([...kit].map(([id, section]) => [section.job, { id, section }]));
  for (const lend of lends) {
    const who = `${lend.person}'s computer`;
    if (lend.protocol === 'tool') {
      const tools = (lend.tools || []).map((t) => t.name).join(', ');
      rows.push(
        Promise.resolve([
          `${lend.handle}/${lend.name}`,
          `${who} · tools ${tools} · not in the kit`,
        ]),
      );
    } else if (lend.protocol !== 'model') {
      rows.push(
        Promise.resolve([
          `${lend.handle}/${lend.name}`,
          `${who} · lends something that didn't answer: ${lend.why}`,
        ]),
      );
    }
    const job = byJob.get(lend.name);
    // Some servers list several ids without their job kinds (NeMo lists
    // transcription and diarization). A changed id cannot be guessed.
    if (
      lend.protocol === 'model' &&
      job &&
      lend.models.length > 1 &&
      !lend.models.some((model) => kit.has(model.id))
    ) {
      const ids = lend.models.map((model) => model.id).join(', ');
      note('could not choose model', lend.name, ids);
      listed.add(job.id);
      rows.push(
        Promise.resolve([
          `${lend.handle}/${lend.name}`,
          `${who} · ${job.section.kind} · could-not-judge: multiple listed ids: ${ids} · open: ${job.section.open}`,
        ]),
      );
      continue;
    }
    for (const model of lend.protocol === 'model' ? lend.models : []) {
      const exact = kit.get(model.id);
      // A file swap may rename a server's listed model. The lend still
      // names the job, so probe its kind with the new id. Do not apply
      // claims about the suggested model to that replacement.
      const replacement = !exact && lend.models.length === 1 ? byJob.get(lend.name) : undefined;
      const section = exact ?? replacement?.section;
      if (!section) {
        note('not in the kit', model.as);
        rows.push(Promise.resolve([model.as, `${who} · lists a model · not in the kit`]));
        continue;
      }
      listed.add(replacement?.id ?? model.id);
      const about = exact
        ? `${section.summary} Good at: ${section.good} Bad at: ${section.bad} (kit suggestion; host file unknown)`
        : undefined;
      if (!Object.hasOwn(KINDS, section.kind)) {
        note('unknown kind', section.job, section.kind);
        rows.push(
          Promise.resolve([
            model.as,
            `${who} · the kit's kind "${section.kind}" is none describe knows`,
            about,
          ]),
        );
        continue;
      }
      rows.push(
        tryKind(pantry, ask, section.kind, model.as, lend).then((seen) => {
          const route =
            section.kind === 'decisions' ? ` · ask at ${KINDS.decisions(model.as, lend).path}` : '';
          const said = {
            answering: `answering (${seen.took} s)${route}`,
            asleep: `asleep: ${seen.why}`,
            failed: `lists a model, didn't answer: ${seen.why}`,
          }[seen.state];
          const swap = replacement ? ` · listed id differs from kit in ${section.job} job` : '';
          return [
            model.as,
            `${who} · ${section.kind} · ${said}${swap} · open: ${section.open}`,
            about,
          ];
        }),
      );
    }
  }
  const lines = [
    `What your group has now, through your Pantry at ${pantry.url} (it looked ${looked}s ago):`,
    '',
  ];
  for (const [id, line, about] of await Promise.all(rows)) {
    lines.push(`${id.padEnd(18)} ${line}`);
    if (about) lines.push(`${''.padEnd(18)} ${about}`);
  }
  for (const person of unlisted) {
    // /v1/lends names an unanswering peer with {person, person_key}; older
    // Pantry fixtures used the name directly.
    const name = typeof person.person === 'string' ? person.person : person.person?.person;
    lines.push(
      `${`${name ?? 'Unknown person'}'s computer`.padEnd(18)} ${person.why}: what it lends can't be seen now`,
    );
  }
  const missing = [...kit]
    .filter(([id]) => !listed.has(id))
    .map(([id, s]) => (id === s.job ? id : `${s.job} (${id})`));
  if (missing.length) lines.push('', `In the kit, but nobody lists it now: ${missing.join(', ')}.`);
  return lines.join('\n');
}

async function main(argv) {
  const at = argv.indexOf('--kit');
  const kit = readKit(readFileSync(at >= 0 ? argv[at + 1] : join(HERE, 'kit.md'), 'utf8'));
  console.log(await describe({ kit }));
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main(process.argv.slice(2)).catch((e) => {
    console.error(`describe: ${e.message}`);
    process.exitCode = 1;
  });
}
