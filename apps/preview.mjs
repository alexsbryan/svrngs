// SPDX-License-Identifier: AGPL-3.0-or-later
// Try the carried Events and Money pages with a throwaway record on loopback.
import { once } from 'node:events';
import { readFile } from 'node:fs/promises';
import http from 'node:http';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const HOST = '127.0.0.1';
const apps = new Map([
  ['events', 'Events'],
  ['expenses', 'Money'],
]);
const people = new Map([
  ['sam', 'Sam'],
  ['ana', 'Ana'],
  ['bo', 'Bo'],
]);
const TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css' };
const css = new URL('../crates/svrngs-node/src/home/look.css', import.meta.url);
// The shelf brings both beside each app (crates/svrngs-node/build.rs); the preview serves them the same way.
const beside = { 'look.css': css, 'kit.js': new URL('./kit/kit.js', import.meta.url) };
const menu = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Try Events and Money</title><link rel="stylesheet" href="look.css"><main><h1>Try Events and Money</h1>
<p>Pick a person. Open another person in a second tab to see what they see. Nothing leaves this preview; restarting clears it.</p>
${[...apps].map(([app, name]) => `<section><h2>${name}</h2><ul>${[...people].map(([id, person]) => `<li><a href="${app}/${id}/">${name} as ${person}</a></li>`).join('')}</ul></section>`).join('')}</main></html>`;

async function jsonBody(req) {
  let body = '';
  for await (const chunk of req.setEncoding('utf8')) {
    body += chunk;
    if (body.length > 64 * 1024) throw new Error('That preview entry is too large.');
  }
  return JSON.parse(body);
}

export async function preview(port = 4410) {
  const records = new Map([...apps.keys()].map((app) => [app, []]));
  const spans = [...people].map(([person_key, person]) => ({
    person_key,
    person,
    joined: null,
    left: null,
  }));
  let seq = 0;
  const server = http.createServer(async (req, res) => {
    const at = `http://${HOST}:${req.socket.localPort}`;
    const reply = (status, mime, body) =>
      res.writeHead(status, { 'content-type': `${mime}; charset=utf-8` }).end(body);
    const json = (status, value) => reply(status, 'application/json', JSON.stringify(value));
    res.setHeader('cache-control', 'no-store');
    if (req.headers.host !== new URL(at).host)
      return json(403, { error: 'Open the preview at its local address.' });
    const url = new URL(req.url, at);
    const [, app, key, ...rest] = url.pathname.split('/');
    const asset = rest.join('/') || 'index.html';
    const ops = records.get(app);
    const you = people.get(key);
    try {
      if (url.pathname === '/' && req.method === 'GET') return reply(200, 'text/html', menu);
      if (url.pathname === '/look.css' && req.method === 'GET')
        return reply(200, 'text/css', await readFile(css));
      if (!ops || !you) return json(404, { error: 'Pick a person from the preview’s first page.' });
      if (asset === 'svrngs/acts') {
        if (req.method === 'GET') {
          return json(200, {
            you,
            you_key: key,
            group: 'preview',
            people: [...people.values()],
            spans,
            ops,
            link: `${at}/${app}/${key === 'ana' ? 'sam' : 'ana'}/`,
          });
        }
        if (
          req.method === 'POST' &&
          req.headers.origin === at &&
          req.headers['content-type'] === 'application/json'
        ) {
          const { op, corrects } = await jsonBody(req);
          if (!(typeof op?.kind === 'string' || (op === null && corrects)))
            return json(400, { error: 'Send an entry or correction.' });
          if (corrects && !ops.some((entry) => entry.id === corrects))
            return json(400, { error: 'The preview does not hold that entry.' });
          ops.push({
            id: `preview-${++seq}`,
            ts_unix: Math.floor(Date.now() / 1000),
            person: you,
            person_key: key,
            payload: op,
            corrects,
          });
          return json(200, { saved: true });
        }
        return json(403, { error: 'Post from the preview page.' });
      }
      if (
        req.method === 'GET' &&
        ['index.html', 'index.js', `${app}.js`, ...Object.keys(beside)].includes(asset)
      ) {
        const file = beside[asset] ?? new URL(`./${app}/${asset}`, import.meta.url);
        return reply(200, TYPES[asset.split('.').at(-1)], await readFile(file));
      }
      return json(404, { error: 'Nothing to open here.' });
    } catch (error) {
      console.debug('preview: request not answered', error);
      if (!res.destroyed) return json(400, { error: 'The preview couldn’t read that request.' });
    }
  });
  server.listen(port, HOST);
  await once(server, 'listening');
  return server;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const server = await preview(process.argv[2] === undefined ? undefined : Number(process.argv[2]));
  console.log(`Events and Money preview: http://${HOST}:${server.address().port}/`);
}
