import assert from 'node:assert/strict';
import http from 'node:http';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { start } from './server.mjs';

const listen = (server) => new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const close = (server) =>
  new Promise((resolve) => {
    server.close(resolve);
    server.closeAllConnections();
  });

test('the page speaks through the same address a program calls after a model swap', async (t) => {
  const model = 'new-speech-model';
  const heard = [];
  const upstream = http.createServer(async (req, res) => {
    heard.push([req.method, req.url]);
    if (req.url === '/v1/models') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ object: 'list', data: [{ id: model }] }));
    } else if (req.url === '/v1/audio/speech') {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      assert.deepEqual(JSON.parse(Buffer.concat(chunks)), { model, input: 'Hello' });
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
  assert.equal((await (await fetch(`${base}/v1/models`)).json()).data[0].id, model);
  const speech = await fetch(`${base}/v1/audio/speech`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model, input: 'Hello' }),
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

test('the browser uses the model listed by the current server', async () => {
  const elements = Object.fromEntries(
    [
      '#speak',
      '#words',
      '#status',
      '#audio',
      '#download',
      '#base-url',
      '#model-id',
      '#example',
    ].map((id) => [id, { hidden: false, value: id === '#words' ? 'Hello' : '', textContent: '' }]),
  );
  let submit;
  elements['#speak'].querySelector = () => ({ disabled: false });
  elements['#speak'].addEventListener = (_event, listener) => {
    submit = listener;
  };
  const sent = [];
  const fetcher = async (path, init) => {
    if (path === './v1/models')
      return { ok: true, json: async () => ({ data: [{ id: 'replacement' }] }) };
    sent.push(JSON.parse(init.body));
    return { ok: true, blob: async () => new Blob(['RIFF'], { type: 'audio/wav' }) };
  };
  runInNewContext(readFileSync(new URL('./app.js', import.meta.url), 'utf8'), {
    document: { querySelector: (id) => elements[id] },
    location: { origin: 'https://voice.example' },
    fetch: fetcher,
    Blob,
    URL: { createObjectURL: () => 'blob:audio', revokeObjectURL: () => {} },
  });
  await submit({ preventDefault() {} });
  assert.deepEqual(sent, [{ model: 'replacement', input: 'Hello', response_format: 'wav' }]);
  assert.equal(elements['#model-id'].textContent, 'replacement');
  assert.match(elements['#example'].textContent, /"replacement"/);
});
