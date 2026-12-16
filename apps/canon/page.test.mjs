// House rules' page in a browser, B's own (docs/seams.tsv): Chromium as a
// desktop and WebKit as an iPhone (web/tests/page.mjs, `launch`). A server
// of the test's own serves the app's files under a carried page's policy,
// read from the trust floor (scripts/trust_floor.txt, `page carried`), and
// answers `svrngs/acts` as svrngs's door does (crates/svrngs-node/src/
// carried.rs `acts`). What only a browser does with the page: its module
// and the vendored build load under that policy, it reads the house, a
// press writes and draws again, and a shared thing's link opens its page in
// place, with no page error. The whole scene, every
// word, is house-page.test.mjs's, index.js in Node. Without Playwright or
// its browser this fails naming the install (`launch` exits 3); it never
// skips.

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { extname, join, normalize } from 'node:path';
import { test } from 'node:test';

import { launch } from '../../web/tests/page.mjs';
import { HANG_GUARD_MS } from '../../web/tests/timing.mjs';

const HERE = new URL('.', import.meta.url).pathname;
const ROOT = join(HERE, '../..');

/** A carried page's policy as the floor pins it: its directives under `page carried`. */
async function carriedPolicy() {
  const floor = await readFile(join(ROOT, 'scripts/trust_floor.txt'), 'utf8');
  const block = floor.split('\npage carried ')[1].split('\n').slice(1);
  const lines = block.slice(
    0,
    block.findIndex((l) => !l.startsWith('  ')),
  );
  return lines.map((l) => l.trim().split(' | ')[0]).join('; ');
}

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
};

/** Ada's films, shared with the house: four at once, guests welcome. */
const SHARED = {
  lends: [
    {
      name: 'films',
      thing: 'films-id',
      label: 'films',
      lender: 'ada',
      lender_key: 'ada-key',
      at_once: 4,
      guests: true,
      governed: [],
    },
  ],
  unlisted: [],
};

/** The app at an origin of its own, for `spans`: who asks is the `x-person` header, whose computer wrote it `x-computer`. */
async function serve(spans) {
  const policy = await carriedPolicy();
  const ops = [];
  let n = 0;
  const server = http.createServer(async (req, res) => {
    res.setHeader('content-security-policy', policy);
    const you = req.headers['x-person'];
    const path = new URL(req.url, 'http://app').pathname;
    if (path === '/svrngs/acts') {
      if (req.method === 'GET') {
        const people = spans.filter((s) => s.left == null).map((s) => s.person);
        return res.writeHead(200, { 'content-type': 'application/json' }).end(
          JSON.stringify({
            you,
            you_key: `${you}-key`,
            group: 'house1',
            people,
            spans,
            shared: SHARED,
            ops,
          }),
        );
      }
      let body = '';
      for await (const chunk of req) body += chunk;
      const { op } = JSON.parse(body);
      ops.push({
        id: `op${++n}`,
        ts_unix: Math.floor(Date.now() / 1000),
        person: req.headers['x-computer'] ?? you,
        person_key: `${req.headers['x-computer'] ?? you}-key`,
        on_behalf_of: you,
        voided: false,
        payload: op,
      });
      return res.writeHead(200, { 'content-type': 'application/json' }).end('{}');
    }
    const file =
      path === '/look.css'
        ? join(ROOT, 'crates/svrngs-node/src/home/look.css')
        : path === '/kit.js'
          ? join(ROOT, 'apps/kit/kit.js')
          : join(HERE, normalize(path === '/' ? 'index.html' : path));
    try {
      res
        .writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' })
        .end(await readFile(file));
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  return { at: `http://127.0.0.1:${server.address().port}/`, stop: () => server.close() };
}

for (const engine of ['chromium', 'webkit']) {
  test(`the page loads under a carried policy, reads the group and writes a choice (${engine})`, async () => {
    const founders = ['ana', 'bo', 'cy', 'dee'].map((person) => ({
      person,
      joined: null,
      left: null,
      person_key: `${person}-key`,
    }));
    const server = await serve(founders);
    const { context, close } = await launch(engine);
    const errors = [];
    try {
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(String(e)));
      await context.setExtraHTTPHeaders({ 'x-person': 'ana', 'x-computer': 'ana' });
      await page.goto(server.at);
      await page.waitForFunction(
        () => !document.body.innerText.includes('Reading your group'),
        null,
        // A hang guard (web/tests/timing.mjs): load only makes the page later.
        { timeout: HANG_GUARD_MS },
      );
      assert.match(await page.innerText('main'), /How does your group decide its rules\?/);
      await page.check('input[name=way][value=most]');
      const before = await page.innerText('main');
      await page
        .getByRole('button', { name: 'Make this how your group decides', exact: true })
        .click();
      // A save says "Saving…", then "Saved.", before the house's record is read again and drawn; wait for that.
      await page.waitForFunction(
        (b) => {
          const now = document.querySelector('main').innerText;
          return now !== b && now.includes('Waiting for your answer');
        },
        before,
        { timeout: HANG_GUARD_MS },
      );
      assert.match(
        await page.innerText('main'),
        /Shared with your group\n+Films · ada’s\n+Up to 4 at once from away · guests welcome/,
      );
      await page.click('summary:has-text("How your group works")');
      assert.match(
        await page.innerText('main'),
        /How your group decides\n+A rule holds once more than half of the people in your group when it was proposed agree, whoever proposed it among them\./,
      );
      await page.click('a:has-text("Films · ada’s")');
      await page.waitForFunction(
        () => document.querySelector('main').innerText.includes('As ada set it'),
        null,
        {
          timeout: HANG_GUARD_MS,
        },
      );
      assert.match(
        await page.innerText('main'),
        /Up to 4 at once from away · guests welcome\.\n+As ada set it: your group hasn’t set any limits on films\./,
      );
      assert.deepEqual(errors, []);
    } finally {
      await close();
      server.stop();
    }
  });
}
