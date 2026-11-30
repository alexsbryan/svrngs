// The one rule for which answers take svrngs's script in their head
// (session.js `wholePage`), and a computer's worker holding to it
// (session-worker.js `served`); a phone's is in lend-worker.test.mjs.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { wholePage } from '../../crates/svrngs-node/src/home/session.js';

const HTML = '<!doctype html><html><head><title>t</title></head><body>hello</body></html>';
const TYPE = { 'content-type': 'text/html; charset=utf-8' };
const part = () =>
  new Response(HTML.slice(0, 40), {
    status: 206,
    headers: { ...TYPE, 'content-range': `bytes 0-39/${HTML.length}` },
  });
const get = new Request('https://app.localhost/a.html');

test('a whole page is a GET’s text/html that names no part of itself', () => {
  assert.equal(wholePage(get, new Response(HTML, { headers: TYPE })), true);
  assert.equal(wholePage(get, new Response('gone', { status: 404, headers: TYPE })), true);
  assert.equal(wholePage(get, part()), false, 'a part of a page');
  assert.equal(wholePage(get, Response.json({})), false, 'not a page');
  const post = new Request(get, { method: 'POST' });
  assert.equal(wholePage(post, new Response(HTML, { headers: TYPE })), false, 'not a GET');
});

test('a computer’s worker passes a part of a page on as it came, and puts its script in a whole one', async () => {
  const source = readFileSync(
    new URL('../../crates/svrngs-node/src/home/session-worker.js', import.meta.url),
    'utf8',
  );
  const defined = (name) => {
    const at = source.search(new RegExp(`^(async )?function ${name}\\(`, 'm'));
    assert.notEqual(at, -1, `declares ${name}`);
    return source.slice(at, source.indexOf('\n}\n', at) + 2);
  };
  let answer;
  const { served } = runInNewContext(
    `${defined('served')}\n${defined('withClient')}\n({ served })`,
    {
      browserAuthority: async () => 'own',
      Browser: { Own: 'own' },
      worker: { clients: {} },
      self: { location: { origin: 'https://app.localhost' } },
      realmScript: () => undefined,
      realmAnswer: async () => undefined,
      authenticated: async () => answer,
      wholePage,
      Headers,
      Response,
    },
  );
  const asked = (response) => {
    answer = response;
    return served({ request: get }, new URL(get.url));
  };
  const passed = await asked(part());
  assert.equal(passed.status, 206);
  assert.equal(passed.headers.get('content-range'), `bytes 0-39/${HTML.length}`);
  assert.equal(await passed.text(), HTML.slice(0, 40), 'the bytes it names');
  const whole = await (await asked(new Response(HTML, { headers: TYPE }))).text();
  assert.match(whole, /<head><script src="\/svrngs-session-client\.js"><\/script>/);
});
