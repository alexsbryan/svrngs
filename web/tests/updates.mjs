// The group's page across a deploy, in each way a person meets one
// (svrn-docs SW_UPDATES_2026-11-29.md): a tab left open, a tab reloaded
// once, a new tab, and a tab brought back from behind another. Each build
// marks every module it serves with its own name as the module runs, so a
// page that ran any of the old build's files beside the new one's is seen
// mixed, not only by its script's address.
//
//   node web/tests/updates.mjs '{"engine": ..., "site": ..., "only": [...]}'
//
// Exit 0 with the JSON line: per scenario, the builds the page's modules
// ran as, how many times it loaded, and whether it drew past its start;
// 3, naming the install command, when Playwright or its browser is absent.
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launch, pageAt, serve } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
const SCENARIOS = ['left', 'reloaded', 'opened', 'brought', 'focused'];
const only = args.only ?? SCENARIOS;

// The site's build as a deploy replaces it: every file naming `from`
// names `to`, and every module marks the build it ran as.
function rebuild(site, from, to) {
  const files = readdirSync(site, { recursive: true }).filter((f) => /\.(js|html)$/.test(f));
  for (const file of files) {
    const path = join(site, file);
    let text = readFileSync(path, 'utf8');
    if (from) text = text.replaceAll(from, to);
    // A module's marks, the build's name; earlier marks dropped. The file
    // by `/`, as its URL names it: Windows's `ui\uses.js` was a `\u`
    // escape in the mark, which no module parses (run 46709614915).
    if (file.endsWith('.js')) {
      text = text.replace(/\n;\(globalThis\.__builds \?\?= \[\]\)\.push\('[^']*'\);\n$/, '');
      text += `\n;(globalThis.__builds ??= []).push('${to}:${file.replaceAll('\\', '/')}');\n`;
    }
    writeFileSync(path, text);
  }
}
const versionOf = (site) =>
  /\?v=([0-9a-f]{12})/.exec(readFileSync(join(site, 'store.js'), 'utf8'))[1];

const read = (page, test, arg) =>
  Promise.race([
    page.evaluate(test, arg).catch(() => null),
    new Promise((done) => setTimeout(() => done(null), 2_000)),
  ]);
// Until `test` of `arg` holds in `page`, at most `ms`: every `ms` here is
// the hang guard (timing.mjs), as load only makes a page later.
async function until(page, test, ms, arg) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await read(page, test, arg)) return true;
    await new Promise((done) => setTimeout(done, 200));
  }
  return false;
}
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

// What the document in `page` runs: each build its modules marked, its
// script's version, and whether it drew more than its first line.
const seen = (page) =>
  read(page, () => ({
    builds: [...new Set((globalThis.__builds ?? []).map((m) => m.split(':')[0]))],
    script: new URL(document.querySelector('script[type=module]').src).searchParams.get('v'),
    drawn: document.getElementById('page')?.innerText.slice(0, 120) ?? null,
    controller: navigator.serviceWorker.controller?.scriptURL ?? null,
  }));

async function scenario(name) {
  const site = mkdtempSync(join(tmpdir(), 'svrngs-updates-'));
  cpSync(args.site, site, { recursive: true });
  const original = versionOf(site);
  // Two builds of names of their own, whatever the build's own hash is.
  const [A, B] = ['a0000000000a', 'b0000000000b'];
  rebuild(site, original, A);
  const server = await serve(site);
  const at = `${pageAt(server)}#an-invitation`;
  const { context, close } = await launch(args.engine, { unopened: true, b: true });
  const logs = [];
  context.on('console', (m) => logs.push(`${m.type()}: ${m.text()}`));
  const loads = new Map();
  const counted = (page) =>
    page.on('framenavigated', (frame) => {
      if (frame === page.mainFrame()) loads.set(page, (loads.get(page) ?? 0) + 1);
    });
  try {
    const page = await context.newPage();
    counted(page);
    await page.goto(at);
    const controlled = await until(
      page,
      () => Boolean(navigator.serviceWorker.controller),
      HANG_GUARD_MS,
    );
    await until(page, () => document.readyState === 'complete', HANG_GUARD_MS);
    await wait(1_000);
    const before = await seen(page);
    loads.set(page, 0);
    let behind;
    if (name === 'brought') {
      behind = await context.newPage();
      await behind.goto('about:blank');
      await behind.bringToFront();
    }
    rebuild(site, A, B);
    let looked = page;
    if (name === 'reloaded') await page.reload();
    if (name === 'opened') {
      looked = await context.newPage();
      counted(looked);
      await looked.goto(at);
    }
    if (name === 'brought') await page.bringToFront();
    // A computer's window behind another app, then in front again: a blur
    // and a focus, and no visibilitychange.
    if (name === 'focused')
      await page.evaluate(() => {
        window.dispatchEvent(new Event('blur'));
        window.dispatchEvent(new Event('focus'));
      });
    // Until the page runs B alone, across the reload an update makes, at
    // most the hang guard: a page nothing moves stays on A for good.
    await until(
      looked,
      (b) =>
        document.readyState === 'complete' &&
        (globalThis.__builds ?? []).every((m) => m.startsWith(`${b}:`)) &&
        (globalThis.__builds ?? []).length > 0,
      HANG_GUARD_MS,
      B,
    );
    const after = await seen(looked);
    const caches = await read(looked, () => caches.keys());
    return {
      name,
      A,
      B,
      controlled,
      before,
      after,
      caches,
      loads: loads.get(looked) ?? 0,
      left: name === 'opened' ? await seen(page) : undefined,
      lands: after?.builds.length === 1 && after.builds[0] === B && after.script === B,
      logs: logs.filter((l) => /STORE|SW:|PAGE|error/i.test(l)).slice(-40),
    };
  } finally {
    await close();
    server.closeAllConnections();
    server.close();
    rmSync(site, { recursive: true, force: true });
  }
}

const results = [];
for (const name of only) {
  try {
    results.push(await scenario(name));
  } catch (e) {
    results.push({ name, error: String(e) });
  }
}
console.log(JSON.stringify({ engine: args.engine, results }));
