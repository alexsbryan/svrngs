// The browser half of mnp-2's test (crates/svrngs-node/tests/browser): a
// lent page told the lends it reads, and one opened at a path. The page
// holds a joined group, opens the link and then the lend `args.open` from
// its list; at that lend's origin its page asks `/svrngs-reads` (lend.js
// `told`), and the answer is kept with the pass and holder key its origin's
// store keeps, for the test to show neither is in it. The page asks the
// first lend read at the address it was told, `args.ask` under it; then it
// is navigated to `args.go` under that address, and lands wherever the
// browser takes it, which the test judges; then Back once.
//
//   node web/tests/reads.mjs '{"engine": "chromium"|"webkit", "site": ...,
//     "key": ..., "token": ..., "open": "<the lend's name>", "ask": "<path>",
//     "go": "<path>", "title": "<the title of the page it lands on>"}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { driving, inApp } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
await driving(args, async ({ page, logs }) => {
  const said = await page.evaluate(() => document.getElementById('response').textContent);
  // At the lend's origin, its start page gone.
  const away = (url) => inApp(url) && !url.pathname.endsWith('/open.html');
  // The open's words and the line beside it (capability-open): what the
  // yes it is says.
  const button = page.locator('#lent button', { hasText: args.open });
  const words = await button.locator('..').textContent({ timeout: 90_000 });
  await Promise.all([page.waitForURL(away, { timeout: 90_000 }), button.click()]);
  await page.waitForLoadState('load');
  const opened = page.url();
  // What the lend's page is told, and what its origin keeps beside it.
  const told = await page.evaluate(async (label) => {
    const res = await fetch('/svrngs-reads');
    const kept = await new Promise((done) => {
      const req = indexedDB.open('svrngs-lend');
      req.onsuccess = () => {
        const get = req.result.transaction('kept').objectStore('kept').get(`pass ${label}`);
        get.onsuccess = () => done(get.result ?? null);
      };
    });
    return {
      status: res.status,
      refused: res.headers.get('x-svrngs-refused'),
      body: await res.text(),
      pass: kept?.pass,
      holder: kept?.holder,
    };
  }, new URL(opened).hostname.split('.')[0]);
  const address = JSON.parse(told.body).lends?.[0]?.address;
  const asked = address
    ? await page.evaluate(
        (url) => fetch(url).then(async (r) => ({ status: r.status, body: await r.text() })),
        `${address}${args.ask}`,
      )
    : null;
  // Navigated to an address it was told, as a link there is followed.
  let landed = null;
  let backAt = null;
  if (address) {
    await Promise.all([
      page.waitForURL((u) => !u.href.startsWith(opened), { timeout: 90_000 }).catch(() => {}),
      // Playwright's own navigation: one started in page.evaluate can close
      // the evaluate's context when WebKit swaps processes.
      page.goto(`${address}${args.go}`, { waitUntil: 'commit' }),
    ]);
    await page
      .waitForFunction((t) => document.title === t, args.title, { timeout: 90_000 })
      .catch(() => {});
    landed = { url: page.url(), title: await page.title() };
    await page
      .goBack({ waitUntil: 'commit', timeout: HANG_GUARD_MS })
      .catch((e) => logs.push(`back: ${e}`));
    await page.waitForLoadState('load').catch(() => {});
    backAt = page.url();
  }
  return { said, words, opened, told, asked, landed, backAt };
});
