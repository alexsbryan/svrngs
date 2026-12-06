// The browser half of sup-3's test (crates/svrngs-node/tests/browser): a
// lent page asks its person through the group's page, and is stopped. The
// page holds a joined group, opens the link and then the lend `args.open`;
// at its origin the page asks `/svrngs-reads`, and the first lend it reads
// at its address, `args.probe` under it, before and after each step:
//   1. it sends its person to the `ask` address it was told, `&back=` its
//      `args.back`; the group's page asks, Yes is clicked, and the browser
//      lands wherever it is taken, which the test judges;
//   2. the group's page, opened again: "What apps use", then its Stop;
//   3. asked and said yes again, the page stops its app itself, `POST` at
//      the `stop` address it was told, `…/svrngs-reads/<label>/svrngs-stop`;
//   then the group's page asked of an app and a lend it does not lend,
//      its line read;
//   4. the page frames the group's page at `#ask=`, and the test reads
//      whether the group's page is in the frame;
//   5. what an app at the page's origin can read there: everything its
//      origin keeps of the pass, each text in it handed to the test, which
//      looks for the holder's key among them, and whether each key object
//      kept there gives up its bytes.
//
//   node web/tests/ask.mjs '{"engine": "chromium"|"webkit", "site": ...,
//     "key": ..., "token": ..., "open": "<the lend's name>",
//     "probe": "<path>", "back": "<path>"}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { held, inApp, launch, pageAt, serve, unfold } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
const server = await serve(args.site);
const origin = pageAt(server);
const { context, close } = await launch(args.engine);
const logs = [];
context.on('console', (m) => logs.push(`${m.type()}: ${m.text()}`));
const out = {};
// A step that hangs is named, never waited on for good.
const watchdog = setTimeout(() => {
  console.error(`the page hung after ${JSON.stringify(out)}\n${logs.join('\n')}`);
  process.exit(1);
}, 300_000);
try {
  const page = await context.newPage();
  page.on('pageerror', (e) => logs.push(`pageerror: ${e}`));
  await held(page, origin, args);
  const away = (url) => inApp(url) && !url.pathname.endsWith('/open.html');
  await Promise.all([
    page.waitForURL(away, { timeout: 90_000 }),
    page.locator('#lent button', { hasText: args.open }).click(),
  ]);
  await page.waitForLoadState('load');
  out.opened = page.url();
  const lendOrigin = new URL(out.opened).origin;
  const at = async (path) => {
    if (new URL(page.url()).origin !== lendOrigin)
      await page.goto(`${lendOrigin}/`, { waitUntil: 'load' });
    return path;
  };
  const read = async (url, init) =>
    page.evaluate(
      ([u, i]) =>
        fetch(u, i).then(async (r) => ({
          status: r.status,
          refused: r.headers.get('x-svrngs-refused'),
          body: await r.text(),
        })),
      [url, init],
    );
  out.told = JSON.parse((await read('/svrngs-reads')).body);
  const shelf = out.told.lends?.[0] ?? {};
  const probe = async () => (await at(), read(`${shelf.address}${args.probe}`));
  out.before = await probe();

  // 1. Asked, and the person says yes.
  const ask = async () => {
    // Navigated by Playwright, which waits for it: a navigation started in
    // page.evaluate can swap WebKit's process and close the evaluate's own
    // context ("Target page, context or browser has been closed").
    await page.goto(`${shelf.ask}&back=${encodeURIComponent(args.back)}`, { waitUntil: 'load' });
    await page.waitForSelector('#ask:not([hidden])', { timeout: 90_000 });
    const asked = await page.evaluate(() => ({
      heading: document.getElementById('status').textContent,
      words: document.getElementById('words').textContent,
    }));
    await Promise.all([
      page.waitForURL(away, { timeout: 90_000 }),
      page.locator('#ask button', { hasText: 'Yes' }).click(),
    ]);
    await page.waitForLoadState('load');
    return { ...asked, landed: page.url() };
  };
  out.asked = await ask();
  out.yes = await probe();

  // 2. The group's page: what apps use, and its Stop.
  await page.goto(origin);
  await page.waitForSelector('#status.good, #status.bad', { timeout: 90_000 });
  await unfold(page);
  await page.locator('#uses summary').click();
  await page.waitForSelector('#used li', { timeout: 90_000 });
  out.used = await page.locator('#used').innerText();
  await page.locator('#used button', { hasText: 'Stop' }).click();
  // Stopped once no yes is left to stop: the list may say "stopped" of other apps before.
  await page
    .waitForFunction(
      () => document.querySelector('#used li') && !document.querySelector('#used button'),
      null,
      { timeout: 90_000 },
    )
    .catch(() => {});
  out.unused = await page.locator('#used').innerText();
  out.pageStopped = await probe();

  // 3. Said yes again; the app stops itself.
  out.again = await ask();
  out.yesAgain = await probe();
  await at();
  out.appStop = await read(shelf.stop, { method: 'POST' });
  out.appStopped = await probe();

  // The group's page asked of an app and a lend it does not lend
  // (onair-economize (d)): its line, read once it says one.
  await page.goto(`${origin}#ask=x&app=y&at=/`);
  await page.waitForFunction(() => document.getElementById('response')?.textContent, null, {
    timeout: 90_000,
  });
  out.unlent = await page.locator('#response').textContent();

  // 4. The group's page, framed by the lent page, read once the frame has
  // settled: loaded, its document parsed (the group's page says "Opening…"
  // from its first byte, index.html), or refused, the browser's console
  // line naming `frame-ancestors` (a frame refused may never say it
  // loaded). Waited for under the hang guard (timing.mjs); `out.frame`
  // says which, or null when neither came.
  await page.goto(`${lendOrigin}/`, { waitUntil: 'load' });
  const before = logs.length;
  await page.evaluate((src) => {
    const f = document.createElement('iframe');
    f.src = src;
    f.onload = () => (window.__frameLoaded = true);
    document.body.append(f);
  }, `${origin}#ask=x&app=y&at=/`);
  out.frame = null;
  for (const by = Date.now() + HANG_GUARD_MS; out.frame === null && Date.now() < by;) {
    const refused = logs.slice(before).find((l) => l.includes('frame-ancestors'));
    if (refused) out.frame = `refused: ${refused}`;
    else if (await page.evaluate(() => window.__frameLoaded === true)) out.frame = 'loaded';
    else await new Promise((r) => setTimeout(r, 100));
  }
  const framed = await Promise.all(
    page
      .frames()
      .filter((f) => f !== page.mainFrame())
      .map((f) =>
        f.evaluate(() => document.getElementById('status')?.textContent ?? null).catch(() => null),
      ),
  );
  out.framed = framed.filter((t) => t !== null);

  // 5. What an app at this origin can read of its pass: every text kept
  // with it, and whether each key kept with it gives up its bytes.
  out.kept = await page.evaluate(
    (label) =>
      new Promise((done) => {
        const req = indexedDB.open('svrngs-lend');
        req.onsuccess = () => {
          const get = req.result.transaction('kept').objectStore('kept').get(`pass ${label}`);
          get.onsuccess = async () => {
            const kept = get.result ?? {};
            const keys = Object.values(kept).filter((v) => v instanceof CryptoKey);
            const exported = await Promise.all(
              keys.map((k) =>
                crypto.subtle.exportKey('pkcs8', k).then(
                  () => 'exported',
                  (e) => e.name,
                ),
              ),
            );
            done({
              pass: kept.pass,
              texts: Object.values(kept).filter((v) => typeof v === 'string'),
              exported,
            });
          };
        };
      }),
    new URL(lendOrigin).hostname.split('.')[0],
  );
  console.log(JSON.stringify({ ...out, logs }));
} catch (e) {
  // What the lend's worker traced (lend.js `TRACE`), read on a page of its
  // own: the failed page may be away.html, whose policy refuses a fetch.
  const worker = out.opened
    ? await context
        .newPage()
        .then(async (p) => (await p.goto(new URL('/svrngs-trace', out.opened).href)).text())
        .catch((e) => `the worker's trace was not read: ${e}`)
    : 'no lend was opened, so no worker ran';
  console.error(
    `the page did not finish: ${e}\n${JSON.stringify(out)}\n${logs.join('\n')}\nthe worker's trace:\n${worker}`,
  );
  process.exitCode = 1;
} finally {
  clearTimeout(watchdog);
  await close();
  server.close();
}
