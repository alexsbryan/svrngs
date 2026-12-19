// The browser half of lean-4 (c)'s test (crates/svrngs-node/tests/browser):
// the home page on a computer asks svrngs's question. Opened at
// `args.ask`, its `/ask?lend=<label>&app=<label>`, it is read for its
// heading, which the test holds to the one source (question.js).
//
//   node web/tests/home.mjs '{"engine": "chromium"|"webkit", "ask": "<url>", "heading"?: false, "read"?: "<selector>", "all"?: "<selector>", "do"?: [[<selector>, <value>? | true, <stays>? | "opens" | "reads"], ...], "timed"?: [<selector>, ...], "text"?: true, "open"?: "<a link's words>" | [<selector>, "<a link's words>"], "labelled"?: "<a link's whole name>", "unfold"?: true, "look"?: <words>, "visible"?: true, "after"?: <selector> | [<selector>, <words>]}'
//
// A `do` step's fourth element, `until`, is words `all`'s text holds before
// it is read. `visible` hides the page, then shows it, once the `do` steps
// are done, as a person comes back to its tab; `after`, a selector, is then
// read into `later`, once its text holds the words beside it. It answers
// `loads`, the `load` events the page fired (1: it never reloaded), and
// `lines`, the page's `window.__lines` (ui/trace.js; v1 has none).
//
// It also answers `sent`, every request the page made (method, URL and
// body), and each link's `href`: a page never sends a secret it is shown
// anywhere but to the person reading it (oidc-turn-on).
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { arrived, firstLook, launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
const { context, close } = await launch(args.engine);
// Chromium reads its clipboard only when granted it (start-home: a lend's
// address copied for a program).
if (args.engine === 'chromium')
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
const logs = [];
context.on('console', (m) => logs.push(`${m.type()}: ${m.text()}`));
try {
  const page = await context.newPage();
  page.on('pageerror', (e) => logs.push(`pageerror: ${e}`));
  const sent = [];
  let loads = 0;
  page.on('load', () => loads++);
  page.on('request', (r) => sent.push([r.method(), r.url(), r.postData() ?? '']));
  // With `timed`, selectors: how long after the page was asked for each
  // first showed (start-home: a group shown before its slowest computer).
  const t0 = Date.now();
  const timing = Promise.all(
    (args.timed ?? []).map((s) =>
      page
        .locator(s)
        .first()
        .waitFor({ timeout: HANG_GUARD_MS })
        .then(() => [s, Date.now() - t0]),
    ),
  );
  await page.goto(args.ask);
  // With `heading: false`, a page heading none (an ask not lent).
  const heading =
    args.heading === false
      ? null
      : await page.locator('#home h2').first().textContent({ timeout: HANG_GUARD_MS });
  // With `read`, a selector, its first match's words too (U7: a removed
  // person's line).
  const read = args.read
    ? await page.locator(args.read).first().textContent({ timeout: HANG_GUARD_MS })
    : null;
  // `all`'s words once the page is at rest, judged in the frame they are
  // read in (js-webkit (d)): they hold `w`, if given, and no "…", and no
  // machine is still at work by its trace, `window.__lines`. A frame
  // between two of a press's reads can hold no "…": while a new group is
  // read, what acts as you is not drawn (page/acting.js `Acting`), and a
  // press was read there, its group's heading drawn with nothing under it
  // (svrn-docs rings/demo/runs/webkit-wall/2026-11-03/home-group-held.txt).
  const rest = ([s, w]) => {
    const texts = [...document.querySelectorAll(s)].map((e) => e.textContent);
    const words = texts.join('\n');
    if (words.includes('…') || (w && !words.includes(w))) return false;
    // ui/machine.js traces each step `NAME: type: from -> to` and the
    // effects it runs after `, running`, and a refusal, which changes
    // nothing, `NAME: type refused in …`. A machine is at work when its
    // last step runs effects, whose answer is its next step, or leaves it
    // reading, or waiting to read again by itself (HOME's `sections`,
    // page/home-reading.js).
    const steps = new Map();
    for (const line of window.__lines ?? []) {
      const step = line.match(/^([A-Z]+): .* -> ([^\s,]+)(, running .*)?$/);
      if (step && !line.includes(' refused in ')) steps.set(step[1], step);
    }
    const working = [...steps.values()].some(
      ([, , to, running]) =>
        running || to.split('/').some((r) => r.endsWith('reading') || r === 'waiting'),
    );
    return !working && texts;
  };
  const atRest = async (s, w) =>
    (await page.waitForFunction(rest, [s, w], { timeout: HANG_GUARD_MS })).jsonValue();
  // The page drawn as it loads, on whichever view `ask` opens (grouped.js
  // `address`): each view draws every place and shows its own (`exposes`).
  // On This computer its address is drawn last, once no feature holds it
  // (home-page.js `Foot`), what it lends listed. On every view, what it
  // shows says no "…", from index.html's "Reading your groups…" on, and
  // each machine is at rest by its trace (`rest`): its groups and each
  // group's index read (v1-keeper-office (b): the removals;
  // REVIEW-audit-v1ui-auto-1: a group's section is drawn before its index,
  // which a loaded host read empty). Layout A drew one page whose address
  // came last; the address now appears on This computer and Settings.
  const drawn = async () => {
    if (['computer', 'settings'].includes(new URL(page.url()).searchParams.get('view')))
      await page.locator('#home p.address').waitFor({ timeout: HANG_GUARD_MS });
    await atRest('#home > :not([hidden])');
  };
  // With `all`, every match's words, once the page has drawn all it draws
  // as it loads.
  if (args.all) await drawn();
  // With `unfold`, every <details> opened, as a person opens "2 apps
  // changed. See what’s new" (capability-what-acts).
  if (args.unfold)
    await page.evaluate(() => document.querySelectorAll('details').forEach((d) => (d.open = true)));
  const all = args.all ? await page.locator(args.all).allTextContents() : null;
  // With `look`, a number of words: what one look of the first screen
  // takes in, as page.mjs `firstLook` reads it, once `all` has waited for
  // the page to draw.
  const look = args.look ? await firstLook(page, args.look) : null;
  // With `do`, each [selector, value?, stays?] in turn: filled with the
  // value, else clicked, and `all`'s words read once the page it reloads
  // has listed what this computer lends (bash-limit (b)); with `stays`, a
  // click that reloads nothing, read once the page has said what happened
  // (start-home) — not while it says it is still asking, "…" (v1ui-lend
  // (b): what runs here) — and in Chromium the clipboard then. Either is
  // read once the page is at rest (`atRest`, below).
  const after = [];
  const values = [];
  let clipboard = null;
  // `all`'s words changed from `b` and no longer "…": what a press says.
  const settled = ([s, b]) =>
    ((t) => t !== b && !t.includes('…'))(
      [...document.querySelectorAll(s)].map((e) => e.textContent).join('\n'),
    );
  const holds = ([s, w]) =>
    [...document.querySelectorAll(s)]
      .map((e) => e.textContent)
      .join('\n')
      .includes(w);
  const until = (s, w) => w && page.waitForFunction(holds, [s, w], { timeout: HANG_GUARD_MS });
  for (const [selector, value, stays, words] of args.do ?? []) {
    // `stays` 'opens': a fold's summary clicked open, as a person opens a
    // program found to lend it. It changes no words, so none is waited for.
    if (stays === 'opens') {
      const summary = page.locator(selector).first();
      const batch = summary.locator('xpath=ancestor::details[@name="program" and not(@open)]');
      if (await batch.count()) await batch.locator(':scope > summary').click();
      await summary.click({ timeout: HANG_GUARD_MS });
      continue;
    }
    // `stays` 'reads': what the boxes `selector` names hold now, into `values`.
    if (stays === 'reads') {
      values.push(await page.locator(selector).evaluateAll((boxes) => boxes.map((b) => b.value)));
      continue;
    }
    // A value `true` ticks the box (the shelf, its boxes unticked to start).
    if (value === true) {
      await page.locator(selector).first().check({ timeout: HANG_GUARD_MS });
      continue;
    }
    const filled = value !== undefined && value !== null;
    // A <select> takes the option of that value, as a person picks it.
    if (filled && !stays) {
      const box = page.locator(selector).first();
      const select = (await box.evaluate((b) => b.tagName)) === 'SELECT';
      await (select ? box.selectOption(value) : box.fill(value));
      continue;
    }
    // A fill with `stays` is read as a click that stays is: once the page
    // has said what it says as the words are typed (#138).
    if (stays) {
      const before = (await page.locator(args.all).allTextContents()).join('\n');
      await (filled
        ? page.locator(selector).first().fill(value)
        : page.locator(selector).first().click());
      await page.waitForFunction(settled, [args.all, before], { timeout: HANG_GUARD_MS });
      after.push(await atRest(args.all, words));
      if (args.engine === 'chromium')
        clipboard = await page
          .evaluate(() => navigator.clipboard.readText())
          .catch((e) => `unread: ${e}`);
      continue;
    }
    // A reload, or a redraw in place as v2 draws (it never reloads to
    // redraw): whichever comes first. The redraw is `stays`'s rule, which a
    // reload's navigation ends with "Execution context was destroyed", so
    // caught, and then never settled, leaving the reload's `load` to win.
    const never = new Promise(() => {});
    const before = args.all && (await page.locator(args.all).allTextContents()).join('\n');
    const changed = args.all
      ? page
          .waitForFunction(settled, [args.all, before], { timeout: HANG_GUARD_MS })
          .catch(() => never)
      : never;
    await Promise.all([
      Promise.race([page.waitForEvent('load'), changed]),
      page.locator(selector).first().click(),
    ]);
    // The page it reloads drawn, what this computer lends listed.
    await drawn();
    after.push(await atRest(args.all, words));
  }
  // As spike run.mjs shows a page again: hidden, then visible, each said.
  if (args.visible) {
    for (const state of ['hidden', 'visible']) {
      await page.evaluate((v) => {
        Object.defineProperty(document, 'visibilityState', { value: v, configurable: true });
        document.dispatchEvent(new Event('visibilitychange'));
      }, state);
    }
  }
  const [afterAt, laterWords] = [args.after].flat();
  await until(afterAt, laterWords);
  const later = afterAt ? await page.locator(afterAt).allTextContents() : null;
  // With `open`, a link's words, or a selector and the words of a link in
  // it, as two groups may each carry an app of one name: the tab it opens,
  // once loaded, its address and title (v1ui-lend (b): bo opening what ada
  // lent).
  let opened = null;
  if (args.open) {
    const [within, words] = Array.isArray(args.open) ? args.open : ['body', args.open];
    const [tab] = await Promise.all([
      context.waitForEvent('page'),
      page
        .locator(within)
        .locator('a', { hasText: words })
        .first()
        .click({ timeout: HANG_GUARD_MS }),
    ]);
    await arrived(tab);
    opened = { url: tab.url(), title: await tab.title() };
  }
  // With `labelled`, a link's whole name: the tab it opens by the keyboard,
  // focused and Enter pressed, then by the mouse, each once loaded, its
  // address and words (docs/APP_ACCESS_AND_STOP.md, "Open versus files").
  const labelled = [];
  for (const how of args.labelled ? ['keyboard', 'mouse'] : []) {
    const link = page.getByRole('link', { name: args.labelled, exact: true });
    const press = how === 'keyboard' ? link.press('Enter') : link.click();
    const [tab] = await Promise.all([context.waitForEvent('page'), press]);
    await arrived(tab);
    labelled.push({ how, url: tab.url(), words: await tab.locator('body').innerText() });
  }
  // With `text`, the page's words as a person reads them, each cell apart,
  // once the page is drawn: a lend made by `do` draws it again
  // (REVIEW-audit-v1ui-auto-1: read loaded, between).
  if (args.text) await drawn();
  // Opened again, as a press above may have drawn the page again.
  if (args.unfold)
    await page.evaluate(() => document.querySelectorAll('details').forEach((d) => (d.open = true)));
  const text = args.text ? await page.locator('body').innerText() : null;
  // Every link on the page, its words and where it opens (start-home).
  const links = await page
    .locator('a')
    .evaluateAll((as) => as.map((a) => ({ text: a.textContent, target: a.target, href: a.href })));
  const timed = Object.fromEntries(await timing);
  const lines = await page.evaluate(() => window.__lines ?? null);
  console.log(
    JSON.stringify({
      heading,
      read,
      all,
      look,
      after,
      values,
      later,
      clipboard,
      links,
      timed,
      text,
      opened,
      labelled,
      sent,
      logs,
      loads,
      lines,
    }),
  );
} catch (e) {
  console.error(`the page did not finish: ${e}\n${logs.join('\n')}`);
  process.exitCode = 1;
} finally {
  await close();
}
