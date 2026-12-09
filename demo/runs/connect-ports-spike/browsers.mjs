import { createRequire } from 'node:module';
import http from 'node:http';
const require = createRequire(new URL('../../../web/', import.meta.url).pathname);
const pw = require('playwright');
const target = process.argv[2]; // http://127.0.0.1:P/
const port = new URL(target).port;
const rebound = `http://127.0.0.1.nip.io:${port}/`;
const srv = http.createServer((q, r) => r.end('<!doctype html><title>attacker</title><body>attacker page</body>')).listen(0, '127.0.0.1');
await new Promise((ok) => srv.once('listening', ok));
const Q = srv.address().port;
const pages = { 'page on 127.0.0.1': `http://127.0.0.1:${Q}/`, 'page on an outside name': `http://127.0.0.1.nip.io:${Q}/` };
const rows = [];
for (const name of (process.env.ONLY ?? 'chromium,firefox,webkit').split(',')) {
  let browser;
  try { browser = await pw[name].launch(); } catch (e) { rows.push([name, 'launch', 'FAILED ' + String(e).split('\n')[0].slice(0, 80)]); continue; }
  const seen = async (label, act, from) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    const got = [];
    page.on('response', async (r) => {
      const u = r.url();
      if (!u.includes(`:${port}/`)) return;
      const h = await r.request().allHeaders();
      got.push(`${r.status()} host=${h.host ?? '?'} origin=${h.origin ?? '-'} sfs=${h['sec-fetch-site'] ?? '-'}`);
    });
    page.on('requestfailed', (r) => { if (r.url().includes(`:${port}/`)) got.push(`failed(${r.failure()?.errorText})`); });
    try {
      if (from) await page.goto(from);
      const out = await act(page);
      await page.waitForTimeout(1200);
      rows.push([name, label, got.join(' | ') || 'no request seen', out ?? '']);
    } catch (e) { rows.push([name, label, got.join(' | ') || 'no request seen', 'threw ' + String(e).split('\n')[0].slice(0, 70)]); }
    await ctx.close();
  };
  await seen('address bar -> the port', (p) => p.goto(target + 'v1/models').then((r) => `page shows ${r.status()}`));
  await seen('address bar -> a rebound name', (p) => p.goto(rebound + 'v1/models').then((r) => `page shows ${r.status()}`));
  for (const [where, from] of Object.entries(pages)) {
    const tag = (s) => `${where}: ${s}`;
    await seen(tag('fetch GET no-cors'), (p) => p.evaluate((t) => fetch(t + 'v1/models', { mode: 'no-cors' }).then((r) => `page reads type=${r.type} status=${r.status}`, (e) => 'page: ' + e.message), target), from);
    await seen(tag('fetch GET cors'), (p) => p.evaluate((t) => fetch(t + 'v1/models').then((r) => r.text()).then((x) => 'PAGE READ: ' + x.slice(0, 30), (e) => 'page cannot read: ' + e.message), target), from);
    await seen(tag('fetch POST no-cors'), (p) => p.evaluate((t) => fetch(t + 'v1/chat/completions', { method: 'POST', mode: 'no-cors', body: '{"messages":[]}' }).then((r) => `page reads type=${r.type}`, (e) => 'page: ' + e.message), target), from);
    await seen(tag('<img>'), (p) => p.evaluate((t) => new Promise((ok) => { const i = new Image(); i.onload = () => ok('loaded'); i.onerror = () => ok('page: image error'); i.src = t + 'v1/models'; }), target), from);
    await seen(tag('form POST'), (p) => p.evaluate((t) => { const f = document.createElement('form'); f.method = 'POST'; f.action = t + 'v1/chat/completions'; document.body.append(f); f.submit(); }, target), from);
    await seen(tag('WebSocket'), (p) => p.evaluate((t) => new Promise((ok) => { const w = new WebSocket(t.replace('http', 'ws') + 'v1/models'); w.onopen = () => ok('SOCKET OPENED'); w.onerror = () => ok('page: socket refused'); }), target), from);
  }
  await browser.close();
}
srv.close();
for (const r of rows) console.log(r.join('  ||  '));
