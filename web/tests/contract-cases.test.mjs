// The app contract's cases (svrn-docs INTERFACE.md §15.6 (a)),
// contract/recordings/app/, replayed on the phone: web/lend.js's answering
// functions cut from its text, as lend-worker.test.mjs cuts them, over
// stand-ins for the runtime and the group's signer. The computer replays the
// same files (crates/svrngs-node/tests/lend_origin.rs
// `the_contract_s_cases_of_a_service_s_answer_replay_on_a_computer`).
// The phone replay observes the worker's calls to the runtime and signer.
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const text = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const LEND = text('../lend.js');
// The names lend.js imports from contract.js, as consts beside what is cut from it.
const CONTRACT = text('../../crates/svrngs-node/src/home/contract.js').replaceAll(/^export /gm, '');
const CASES = new URL('../../contract/recordings/app/', import.meta.url);

// `name`, a function in lend.js, up to its closing brace.
const defined = (name) => {
  const at = LEND.search(new RegExp(`^(async )?function ${name}\\(`, 'm'));
  assert.notEqual(at, -1, `declares ${name}`);
  return LEND.slice(at, LEND.indexOf('\n}\n', at) + 2);
};
// `name`, a constant in lend.js, to its first statement's end.
const constant = (name) => {
  const found = new RegExp(`^const ${name} = [^]*?;\\n`, 'm').exec(LEND)?.[0];
  assert.ok(found, `declares ${name}`);
  return found;
};

// What reads a lent service's answer's `x-svrngs-append` (lend.js
// `refusedAppend`), and the pass it was handed.
const READS_APPEND = [
  'let handed = null;',
  'let loaded;',
  CONTRACT,
  ...['TOLD', 'marked', 'say', 'closed'].map(constant),
  ...['refusedAppend', 'appended', 'shaped'].map(defined),
  '({ refusedAppend, hand: (given) => { handed = given; } })',
].join('\n');

// A case's `file` as JSON, null where it has none.
const read = (at, file) =>
  existsSync(new URL(file, at)) ? JSON.parse(readFileSync(new URL(file, at), 'utf8')) : null;

for (const slug of readdirSync(new URL('lentRequest/', CASES)).sort()) {
  test(`lentRequest/${slug}: the phone answers a service's answer as the computer does`, async () => {
    const at = new URL(`lentRequest/${slug}/`, CASES);
    const [state, message] = [read(at, 'state.json'), read(at, 'message.json')];
    const shaped = [];
    const signed = [];
    const grant = 'a pass that writes';
    const line = 'the act returned by the runtime';
    const phone = runInNewContext(READS_APPEND, {
      init: async () => {},
      store: { runtime: () => 'runtime' },
      app_act: (kind, bytes) => {
        shaped.push([kind, JSON.parse(new TextDecoder().decode(bytes))]);
        return line;
      },
      signed: async (...args) => {
        signed.push(args);
        return new Response(null);
      },
      trace: () => {},
      Response,
      JSON,
      TextEncoder,
    });
    phone.hand({ group: state.group, writes: grant });
    const lend = { kind: state.kind, person: 'sam', name: state.kind };
    const answer = new Response(null, { status: message.status, headers: message.headers });
    const res = await phone.refusedAppend({ lend, signs: true }, answer);
    const refusal = read(at, 'refusal.json');
    const effects = read(at, 'effects.json');
    if (!refusal) {
      const asks = JSON.parse(message.headers['x-svrngs-append']);
      assert.equal(res, null, 'the worker accepts the service answer after signing');
      assert.equal(effects.length, 1, 'the recording writes one act');
      assert.deepEqual(shaped, [[state.kind, asks[0]]]);
      assert.deepEqual(signed, [[lend, state.group, line, grant]]);
      return;
    }
    assert.deepEqual(shaped, [], 'a refused payload never reaches the runtime');
    assert.equal(res.status, refusal.status);
    assert.equal(res.headers.get('x-svrngs-refused'), refusal.kind);
    const said = await res.json();
    assert.equal(said.kind, refusal.kind, JSON.stringify(said));
    assert.equal(typeof said.error, 'string');
    assert.deepEqual(signed, effects, 'nothing refused is signed');
  });
}
