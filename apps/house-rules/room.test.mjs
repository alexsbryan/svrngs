// A house's commands room, read by the page's build: every case in
// reader/cases.json, the file reader/tests/cases.rs runs through Eudoxia's
// group fold as the door links it, answered alike by the JavaScript the page
// runs, so the page never shows an approval the door would not hold
// (AGENTS.md 8).
//
// `node --test` runs it against vendor/canon.js; apps/house-rules/build.sh runs it
// as `node room.test.mjs --wasm <file> --js <file>`, against a fresh build,
// before vendoring it.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';

import { bind } from './vendor/call.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const FILE = JSON.parse(readFileSync(join(HERE, 'reader/cases.json'), 'utf8'));
/** As reader/tests/cases.rs counts them: a case either side skipped would show. */
const COUNT = 24;

const flag = (name) => {
  const at = process.argv.indexOf(name);
  return at < 0 ? null : process.argv[at + 1];
};

async function builds() {
  const js = flag('--js') ?? join(HERE, 'vendor/canon.js');
  const out = [['JavaScript', bind(await import(pathToFileURL(js).href))]];
  const wasm = flag('--wasm');
  if (wasm) {
    const { instance } = await WebAssembly.instantiate(readFileSync(wasm), {});
    out.push(['wasm', bind(instance.exports)]);
  }
  return out;
}

/** `v` with each "@label" made its id and "$approval" the file's approval text. */
function resolve(v, ids, approval) {
  if (v === '$approval') return approval;
  if (typeof v === 'string' && v.startsWith('@')) return ids[v.slice(1)];
  if (Array.isArray(v)) return v.map((x) => resolve(x, ids, approval));
  if (v && typeof v === 'object')
    return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, resolve(x, ids, approval)]));
  return v;
}

/** `spans` as svrngs states them: one per first key, from its first joining to its last leaving. */
function onePerKey(spans) {
  const one = [];
  for (const s of spans) {
    const had = one.find((o) => o.person_key === s.person_key);
    if (!had) one.push({ ...s });
    else {
      had.joined = had.joined == null || s.joined == null ? null : Math.min(had.joined, s.joined);
      had.left = had.left == null || s.left == null ? null : Math.max(had.left, s.left);
    }
  }
  return one;
}

/** The file's cases, each its entries, acts named by the ids `call` makes as canon makes them, approvals expected
 * by their entries' ids. */
function cases(call) {
  const done = {};
  return FILE.cases.map((c) => {
    const from = c.from ? done[c.from] : { entries: [], ids: {}, at: {} };
    assert.ok(from, `${c.name}: its \`from\` comes first`);
    const entries = [...from.entries];
    const [ids, at] = [{ ...from.ids }, { ...from.at }];
    for (const e of c.entries) {
      const act = resolve(e.act, ids, FILE.approval);
      const n = entries.length;
      if (e.label) {
        const { actor: _, ...kind } = act;
        const line = call({ call: 'act', kind, ts_unix: e.ts_unix, actor: `human:${e.person}` });
        [ids[e.label], at[e.label]] = [JSON.parse(line).id, `e${n}`];
      }
      // Its signer's key, `<person>-key` unless the case gives one (null for none), and whose behalf if any.
      entries.push({
        id: `e${n}`,
        actor: `device-${e.person}`,
        person: e.person,
        person_key: e.person_key === undefined ? `${e.person}-key` : e.person_key,
        ...(e.on_behalf_of === undefined ? {} : { on_behalf_of: e.on_behalf_of }),
        seq: n,
        ts_unix: e.ts_unix,
        voided: false,
        payload: { kind: 'act', app: e.app ?? 'canon', act },
      });
    }
    done[c.name] = { entries, ids, at };
    return {
      name: c.name,
      entries,
      at: c.at,
      spans: onePerKey(c.spans ?? FILE.spans),
      says: c.says ?? '',
      expect: resolve(c.expect, at, ''),
    };
  });
}

test('every case in reader/cases.json answered by the page’s build as by the door’s reader', async () => {
  for (const [build, call] of await builds()) {
    const all = cases(call);
    assert.equal(all.length, COUNT, `${build}: every case read`);
    for (const c of all) {
      let got;
      try {
        const { room, state } = call({
          call: 'group',
          group: FILE.group,
          entries: c.entries,
          spans: c.spans,
          now: c.at,
        });
        // Each approval by the entry it was written in.
        const entry = (act) => state.entries.find((e) => e.act?.id === act)?.id ?? null;
        got = room.unread
          ? (assert.ok(room.unread.includes(c.says), `${build}: ${c.name}: ${room.unread}`),
            { error: true })
          : {
              adopted: room.adopted,
              approvals: room.approvals.map((a) => ({ id: entry(a.act), status: a.status })),
            };
      } catch (e) {
        // The words people are shown: each case's `says` is in them, from the page's build as from the door's.
        assert.ok(e.message.includes(c.says), `${build}: ${c.name}: ${e.message}`);
        got = { error: true };
      }
      assert.deepEqual(got, c.expect, `${build}: ${c.name}`);
    }
  }
});
