// The browser half of a phone borrowing from a library
// (crates/svrngs-node/tests/browser/borrowed.rs): the group's page, holding
// the group `args.token` joins, is pasted the library's link `args.link`
// under #borrow and adds it; its row says what the link says, and Open
// opens the lend at its own origin, whose page the library's door carried;
// then the page fetches `/asked` there, and what the phone keeps is read.
//
//   node web/tests/borrowed.mjs '{"engine": "webkit", "site": ..., "key": ...,
//     "token": ..., "link": "svrngs://borrow/…", "lend": "model"}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { driving, inApp } from './page.mjs';

const args = JSON.parse(process.argv[2]);
await driving(args, async ({ page, origin }) => {
  const notLink = await added(page, 'svrngs://borrow/nothing', '#unborrowed:not(:empty)');
  const row = await added(page, args.link, '#borrow li');
  // At the lend's origin, its start page gone.
  const away = (url) => inApp(url) && !url.pathname.endsWith('/open.html');
  const open = page.locator('#borrow button', { hasText: `Open ${args.lend}` });
  await Promise.all([page.waitForURL(away, { timeout: 90_000 }), open.click()]);
  await page.waitForLoadState('load');
  const opened = page.url();
  const title = await page.title();
  const asked = await page.evaluate(() =>
    fetch('/asked').then(async (r) => ({ status: r.status, body: await r.text() })),
  );
  // Back at the group's page: the link is kept there, sealed, in no group's row.
  await page.goto(`${origin}#${args.token}`);
  await page.waitForSelector('#borrow li', { timeout: 90_000 });
  const kept = await page.evaluate(
    () =>
      new Promise((done) => {
        const req = indexedDB.open('svrngs');
        req.onsuccess = () => {
          const db = req.result;
          const seal = db.transaction('seal').objectStore('seal').getAllKeys();
          seal.onsuccess = () => {
            const groups = db.transaction('groups').objectStore('groups').getAll();
            groups.onsuccess = () =>
              done({ seal: seal.result.map(String), groups: JSON.stringify(groups.result) });
          };
        };
      }),
  );
  return { notLink, row, opened, title, asked, kept };
});

// What #borrow says once `link` is pasted and added, and `shown` is: its rows and why not.
/**
 * @param {import('playwright').Page} page
 * @param {string} link
 * @param {string} shown
 */
async function added(page, link, shown) {
  // The box is under the shelf, folded for someone just joined.
  const fold = page.locator('#shelf details');
  if ((await fold.count()) > 0 && !(await fold.evaluate((d) => d.open)))
    await fold.locator('summary').click();
  await page.fill('#borrowing', link);
  await page.locator('#borrowing-form button', { hasText: 'Add' }).click();
  await page.waitForSelector(shown, { timeout: 90_000 });
  return page.evaluate(() => ({
    rows: [...document.querySelectorAll('#borrow li span')].map((s) => s.textContent),
    said: document.getElementById('unborrowed')?.textContent ?? '',
  }));
}
