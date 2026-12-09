// The browser half of capability-navigation's test (crates/svrngs-node/
// tests/browser, `a_navigation_from_another_lend_s_page_is_judged_as_its_fetch`):
// a lend's page on a computer, `args.url`, typed into the address bar, then
// moving within itself by a link. From it, into each lend of `args.into`,
// the page reaches four ways: a fetch, a frame, a form posted as the whole
// tab, and a link the person follows, each at the address its
// `/svrngs-reads` gives it, as an app builds on it (a capability in the
// path, give-session), or at the plain origin of a lend it does not read;
// and, a fifth, a fetch of the plain origin, `bare`, which carries none.
// The Rust half reads what each lend was asked; this half says what the
// browser was answered.
//
//   node web/tests/navigate.mjs '{"engine": "chromium"|"webkit", "url": "<the page's origin>",
//     "into": ["<another lend's origin>", ...]}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { arrived, launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
// Distinguish the completed attempt's positive origin witnesses from any
// requests the abandoned browser already made (navigations.rs).
const suffix = args.suffix ?? '';
// A browser of its own: WebKit on Linux swaps a tab's process twice in one
// cross-site redirect chain, as the hops into a lend's origin are, once
// the tab has been to the sites before, and Playwright's server dies on
// its own assertion (wkPage.js `_onTargetCreated`, 1.59.1 through 1.65.1;
// microsoft/playwright#43067), about one run of this test in five. Here
// that ends this driver, never the run's shared server and every test on
// it (svrn-docs rings/demo/runs/flakes/2026-11-19/).
const { context, close } = await launch(args.engine, { own: true });
const answered = [];
context.on(
  'response',
  (r) =>
    r.request().isNavigationRequest() &&
    answered.push(`${r.request().method()} ${r.url()} ${r.status()}`),
);
const follow = async (page, href) => {
  await Promise.all([
    page.waitForEvent('load'),
    page.evaluate(
      (href) =>
        Object.assign(document.body.appendChild(document.createElement('a')), { href }).click(),
      href,
    ),
  ]);
  await arrived(page);
};
// The page again, once it is there: a goto that passes through an open
// (its session opened again) ends at the open's bootstrap page, which goes
// on to the page by itself, so a click before `arrived` waited on that load
// and took the page for where the link led (gate 2026-12-03, WebKit, the
// notes' `linked` the page's own address).
const back = async (page) => {
  await page.goto(args.url);
  await arrived(page);
};
try {
  const page = await context.newPage();
  await back(page);
  await follow(page, `${args.url}own/next${suffix}`);
  const within = page.url();
  const into = [];
  const reads = await page.evaluate(() => fetch('/svrngs-reads').then((r) => r.json()));
  for (const plain of args.into) {
    const to = reads.lends.find((l) => l.address.startsWith(plain))?.address ?? plain;
    await back(page);
    const bare = await page.evaluate(
      (url) =>
        fetch(url).then(
          (r) => r.status,
          (e) => `${e}`,
        ),
      `${plain}bare${suffix}`,
    );
    const fetched = await page.evaluate(
      (url) =>
        fetch(url).then(
          (r) => r.status,
          (e) => `${e}`,
        ),
      `${to}fetched${suffix}`,
    );
    // A hang guard (timing.mjs): load only makes the frame later.
    const framed = await page.evaluate(
      ([src, guard]) =>
        new Promise((done) => {
          const f = Object.assign(document.createElement('iframe'), { src });
          f.onload = () => done('loaded');
          document.body.append(f);
          setTimeout(() => done('no load within the hang guard'), guard);
        }),
      [`${to}framed${suffix}`, HANG_GUARD_MS],
    );
    await Promise.all([
      page.waitForEvent('load'),
      page.evaluate((action) => {
        const form = Object.assign(document.body.appendChild(document.createElement('form')), {
          method: 'post',
          action,
        });
        form.submit();
      }, `${to}posted${suffix}`),
    ]);
    await arrived(page);
    const posted = page.url();
    await back(page);
    await follow(page, `${to}linked${suffix}`);
    into.push({ to, bare, fetched, framed, posted, linked: page.url() });
  }
  console.log(JSON.stringify({ within, into, answered }));
} catch (e) {
  console.error(`the page did not finish: ${e}\n${answered.join('\n')}`);
  process.exitCode = 1;
} finally {
  await close();
}
