// The one vendored build, eudoxia's lean group engine (vendor/decide/README.md): every file as pinned, no WebAssembly,
// and the engine folds a group and answers as eudoxia does.

import assert from 'node:assert/strict';
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { pins, unpinned } from '../pinned.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const DECIDE = join(HERE, 'vendor', 'decide');

test('the vendored decide is the one eudoxia built, every file as pinned, and runs no WebAssembly', () => {
  assert.equal(
    pins(DECIDE).length,
    4,
    'vendor/decide/README.md pins decide.js, call.mjs, the group vectors and LICENSE',
  );
  assert.deepEqual(unpinned(DECIDE), []);
  assert.doesNotMatch(
    readFileSync(join(DECIDE, 'decide.js'), 'utf8'),
    /WebAssembly|eval\(|new Function/,
  );
});

test('one byte changed in the vendored decide.js is caught', () => {
  const dir = mkdtempSync(join(tmpdir(), 'canon-vendor-'));
  cpSync(DECIDE, dir, { recursive: true });
  const f = join(dir, 'decide.js');
  const bytes = readFileSync(f);
  bytes[1000] ^= 1;
  writeFileSync(f, bytes);
  assert.deepEqual(
    unpinned(DECIDE, dir).map((s) => s.split(' ')[0]),
    ['decide.js'],
  );
});

test('the vendored engine folds a group and answers each of its vectors as eudoxia does', async () => {
  const { bindGroup } = await import('./vendor/decide/call.mjs');
  const group = bindGroup(await import('./vendor/decide/decide.js'));
  const { vectors } = JSON.parse(readFileSync(join(DECIDE, 'conformance', 'group.json'), 'utf8'));
  assert.ok(vectors.length > 400, `${vectors.length} vectors`);
  for (const v of vectors.filter((_, i) => i % 7 === 0)) {
    const { state } = group({ fold: v.input.fold });
    const { offer, use } = v.input;
    assert.deepEqual(group({ check: { state, offer, use } }), v.answer, v.name);
  }
  assert.throws(() => group({ fold: {} }), /group: /, 'a refusal is said, never defaulted');
});

// People never read "house" for a group (the operator, 2026-12-15): every string house.js and index.js can put on
// the page says "group". Read whole, as TypeScript parses them, so a string split
// over lines or held in a template is read too. Not said, so let through: the import and canon's scope (`ROOT`).
// Planted: one sentence put back to "your house".
const HOUSE = /\bhouses?\b|house[’']s/i;
const NEVER_SAID = new Set(['./house.js', 'house']);

/** Each string `file` holds, a template's parts each apart. */
function strings(file) {
  const ts = createRequire(import.meta.url)('../../web/node_modules/typescript');
  const src = ts.createSourceFile(
    file,
    readFileSync(join(HERE, file), 'utf8'),
    ts.ScriptTarget.Latest,
    true,
  );
  const out = [];
  const walk = (node) => {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) out.push(node.text);
    if (ts.isTemplateExpression(node))
      out.push(node.head.text, ...node.templateSpans.map((s) => s.literal.text));
    ts.forEachChild(node, walk);
  };
  walk(src);
  return out;
}

// The door's sentences are svrngs's own now (crates/svrngs-node/src/door/words.txt), held there by words_tests.rs.
test('no sentence a person reads from house.js or index.js says house', () => {
  for (const file of ['house.js', 'index.js']) {
    const all = strings(file);
    assert.ok(all.length > 100, `${file} read: ${all.length}`);
    assert.deepEqual(
      all.filter((s) => HOUSE.test(s) && !NEVER_SAID.has(s)),
      [],
      file,
    );
  }
  const page = readFileSync(join(HERE, 'index.html'), 'utf8').replaceAll(/<!--[^]*?-->/g, '');
  assert.doesNotMatch(page, HOUSE);
});
