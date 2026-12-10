// A fresh data dir's port, chosen free, so no harness's svrngs takes 7876 (api.rs `DEFAULT`) from this computer's
// own: crates/svrngs/tests/common/fresh.rs's twin, for harnesses outside cargo. A shell or Python harness runs
// `node web/tests/fresh.mjs <data dir>`.
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

/** Writes a free port as `dir`'s choice (api.rs `CHOSEN_FILE`) where it holds no choice and no address; else
 * leaves it, as an older svrngs's `api` is the address it keeps. */
export async function freeChoice(dir) {
  if (existsSync(join(dir, 'port')) || existsSync(join(dir, 'api'))) return;
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  const server = createServer();
  await new Promise((listening) => server.listen(0, '127.0.0.1', listening));
  const { port } = server.address();
  await new Promise((closed) => server.close(closed));
  writeFileSync(join(dir, 'port'), `http://127.0.0.1:${port}\n`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await freeChoice(process.argv[2]);
}
