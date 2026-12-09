// fresh.mjs: a fresh data dir is given a free port, never 7876; one that names its port or address is left as it is.
// Plant: the check for `api` taken out.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { freeChoice } from './fresh.mjs';

test('a fresh data dir is given a free port; one with a port or an address is left', async (t) => {
  const world = mkdtempSync(join(tmpdir(), 'svrngs-fresh-'));
  t.after(() => rmSync(world, { recursive: true, force: true }));
  const fresh = join(world, 'fresh', '.svrngs');
  await freeChoice(fresh);
  const chosen = readFileSync(join(fresh, 'port'), 'utf8');
  assert.match(chosen, /^http:\/\/127\.0\.0\.1:\d+\n$/);
  assert.notEqual(chosen, 'http://127.0.0.1:7876\n');
  const kept = join(world, 'kept');
  execFileSync(process.execPath, [new URL('./fresh.mjs', import.meta.url).pathname, kept]);
  assert.match(
    readFileSync(join(kept, 'port'), 'utf8'),
    /^http:\/\/127\.0\.0\.1:\d+\n$/,
    'run by a shell',
  );
  writeFileSync(join(world, 'api'), 'http://127.0.0.1:4000\n');
  await freeChoice(world);
  assert.throws(
    () => readFileSync(join(world, 'port')),
    { code: 'ENOENT' },
    'an older address is kept',
  );
});
