// The browser half of v1ui-reach's test (crates/svrngs-node/tests/browser):
// the phone reaching whoever's awake. The page holds a joined group and
// opens its link while the link's computer answers; then it writes the file
// `args.ready` and waits for a line `go` on stdin, which the Rust half sends
// once it has stopped that computer; then it opens the group's page again,
// timed from the address given to its status shown, and opens the lend
// `args.open` from its list, when given, timed to its page's title,
// `args.title`. Given `args.reached`, it writes that file when the page it
// opened again says it reached the group through the link's computer.
//
//   node web/tests/reach.mjs '{"engine": "chromium"|"webkit", "site": ...,
//     "key": ..., "token": ..., "ready": "<file>", "reached"?: "<file>",
//     "open"?: "<the lend's name>", "title"?: "<its page's title>"}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { driving } from './page.mjs';

const args = JSON.parse(process.argv[2]);
const go = new Promise((done) =>
  createInterface({ input: process.stdin }).on('line', (l) => l.includes('go') && done()),
);
const shown = (page) =>
  page.evaluate(() => ({
    status: document.getElementById('status').textContent,
    said: document.getElementById('response').textContent,
    lent: [...document.querySelectorAll('#lent button')].map((b) => b.textContent),
    text: document.body.innerText,
  }));
await driving(args, async ({ page, context, origin, logs }) => {
  const first = await shown(page);
  writeFileSync(args.ready, '');
  await go;
  await page.goto('about:blank');
  // Where the log turns from the first visit to the second, for a test
  // that reads which computer each reached (carried.rs `AGAIN`).
  logs.push('reach.mjs: opened once more');
  // Once the page says so, the read that dialled asks the link's computer
  // and closes any other that answers (web/page/dial.js `reach`, `lends`):
  // the Rust half may then let another computer answer, the order kept.
  if (args.reached) {
    context.on('console', (line) => {
      const linked = line.text().endsWith("through the link's computer");
      if (linked) writeFileSync(args.reached, '');
    });
  }
  const t0 = Date.now();
  await page.goto(origin);
  await page.waitForSelector('#status.good, #status.bad', { timeout: 90_000 });
  const listed = { ms: Date.now() - t0, ...(await shown(page)) };
  let opened = null;
  if (args.open && listed.lent.some((l) => l.includes(args.open))) {
    await page.locator('#lent button', { hasText: args.open }).click();
    await page
      .waitForFunction((t) => document.title === t, args.title, { timeout: 60_000 })
      .catch(() => {});
    opened = { ms: Date.now() - t0, url: page.url(), title: await page.title() };
  }
  return { first, listed, opened };
});
process.stdin.destroy();
