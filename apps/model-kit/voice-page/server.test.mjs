import assert from 'node:assert/strict';
import http from 'node:http';
import { test } from 'node:test';
import { start } from './server.mjs';

const listen = (server) => new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const close = (server) => new Promise((resolve) => server.close(resolve));

test('the page speaks through the same address a program calls', async (t) => {
  const heard = [];
  const upstream = http.createServer(async (req, res) => {
    heard.push([req.method, req.url]);
    if (req.url === '/v1/models') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ object: 'list', data: [{ id: 'voice' }] }));
    } else if (req.url === '/v1/audio/speech') {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      assert.deepEqual(JSON.parse(Buffer.concat(chunks)), { model: 'voice', input: 'Hello' });
      res.writeHead(200, { 'content-type': 'audio/wav' });
      res.end(Buffer.from('RIFFtestWAVE'));
    } else {
      res.writeHead(500);
      res.end('wrong route');
    }
  });
  await listen(upstream);
  t.after(() => close(upstream));
  const page = await start({ port: 0, upstream: `http://127.0.0.1:${upstream.address().port}` });
  t.after(() => page.close());
  const base = `http://127.0.0.1:${page.port}`;

  const home = await fetch(base);
  assert.equal(home.status, 200);
  assert.match(await home.text(), /<meta name="viewport"/);
  assert.match(home.headers.get('content-security-policy'), /connect-src 'self'/);
  assert.equal((await (await fetch(`${base}/v1/models`)).json()).data[0].id, 'voice');
  const speech = await fetch(`${base}/v1/audio/speech`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: 'voice', input: 'Hello' }),
  });
  assert.equal(speech.status, 200);
  assert.equal(speech.headers.get('content-type'), 'audio/wav');
  assert.equal(Buffer.from(await speech.arrayBuffer()).toString(), 'RIFFtestWAVE');
  assert.deepEqual(heard, [
    ['GET', '/v1/models'],
    ['POST', '/v1/audio/speech'],
  ]);

  const chat = await fetch(`${base}/v1/chat/completions`, { method: 'POST' });
  assert.equal(chat.status, 404);
  assert.match((await chat.json()).error, /audio\/speech/);
  assert.equal(heard.length, 2);
});
