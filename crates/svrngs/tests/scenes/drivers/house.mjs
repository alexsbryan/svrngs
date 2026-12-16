// Each person's browser for run.py here (PREDICTIONS.md §1): Chromium for
// each computer, WebKit as an iPhone for the phone (web/tests/page.mjs), one
// browser each, kept for the whole run so what a phone keeps stays. It
// prints `{"ready": true}`, then reads one JSON command a line on stdin and
// prints one JSON answer a line:
//
//   {"do": "open", "who", "engine"}             the person's browser
//   {"do": "join", "who", "link", "name"}       the phone: open its link,
//                                               type the name if asked
//   {"do": "steps", "who", "steps": [...]}      each step in turn, on the
//                                               person's one page:
//     {"goto": url}                             open it
//     {"wait": re, "within"?: ms}               until the page's words match
//     {"poll": url, "re", "within"?, "every"?}  open it again until they do
//     {"click": words, "in"?: words, "until"?: re}
//                                               press the button with those
//                                               words (in the item of the
//                                               page's list holding `in`),
//                                               then wait until the words
//                                               match `until`, else change
//     {"summary": words}                        open a shown <details> by its words
//     {"check" | "uncheck": selector}           tick or untick
//     {"fill": selector, "value"}               type into it
//     {"select": selector, "label"}             choose the option saying it
//     {"shot": path}                            the whole page, as a PNG there
//     {"lent": words, "until": re}              the phone: open the app with
//                                               those words from the group's
//                                               list, until its words match
//     {"count": selector}                       how many match, as `value`
//     {"read": true}                            the page's words now
//     {"clock": ms}                             the page's clock held `ms`
//                                               ahead of this computer's
//                                               from now on, its timers
//                                               running (Give's scene 4:
//                                               the page read as it reads
//                                               fifteen minutes later);
//                                               0 holds it at now
//
// Every step's answer is how long after the command began it ended and the
// page's words then; a step that fails ends the command, said with the
// words as they were. A page's errors are kept and answered with each
// command, and its console's last 60 lines.
//
//   node people.mjs
import { createInterface } from 'node:readline';
import { arrived, launch } from '../../../../../web/tests/page.mjs';
import { HANG_GUARD_MS } from '../../../../../web/tests/timing.mjs';

const people = {};
const words = async (page) => {
  try {
    return await page.evaluate(() => document.body?.innerText ?? '');
  } catch {
    return '';
  }
};

/**
 * Until `page`'s words match `re`, read every 200 ms through any navigation,
 * or the hang guard passes: a step's `within`, its old bar, is raised to it,
 * so load only makes a step later, never failed.
 */
async function until(page, re, bar) {
  const within = Math.max(bar ?? 0, HANG_GUARD_MS);
  const t0 = Date.now();
  for (;;) {
    const text = await words(page);
    if (new RegExp(re).test(text)) return text;
    if (Date.now() - t0 > within) throw new Error(`the page never said ${re} within ${within} ms`);
    await new Promise((r) => setTimeout(r, 200));
  }
}

async function step(page, s) {
  if (s.goto) {
    await page.goto('about:blank');
    await page.goto(s.goto);
    // Through an open, on to where it leads (page.mjs `arrived`).
    await arrived(page, HANG_GUARD_MS);
    return;
  }
  if (s.wait) return until(page, s.wait, s.within);
  if (s.poll) {
    const t0 = Date.now();
    for (;;) {
      await page.goto('about:blank');
      await page.goto(s.poll);
      await arrived(page, HANG_GUARD_MS);
      const got = await until(page, s.re, Math.min(10_000, s.every ?? 10_000)).catch(() => null);
      if (got) return got;
      const within = Math.max(s.within ?? 0, HANG_GUARD_MS);
      if (Date.now() - t0 > within)
        throw new Error(`${s.poll} never said ${s.re} within ${within} ms`);
    }
  }
  if (s.click) {
    const before = await words(page);
    const at = s.in
      ? page.locator('main li, #home section, #shelf p', { hasText: s.in }).last()
      : page;
    await at
      .getByRole('button', { name: s.click, exact: true })
      .first()
      .click({ timeout: HANG_GUARD_MS });
    if (s.until) return until(page, s.until, s.within);
    const t0 = Date.now();
    while ((await words(page)) === before) {
      if (Date.now() - t0 > HANG_GUARD_MS)
        throw new Error(`nothing changed after pressing ${s.click} within ${HANG_GUARD_MS} ms`);
      await new Promise((r) => setTimeout(r, 100));
    }
    return;
  }
  if (s.summary)
    return page
      .locator('summary:visible', { hasText: s.summary })
      .first()
      .click({ timeout: HANG_GUARD_MS });
  if (s.check) return page.locator(s.check).first().check({ timeout: HANG_GUARD_MS });
  if (s.uncheck) return page.locator(s.uncheck).first().uncheck({ timeout: HANG_GUARD_MS });
  if (s.fill) return page.locator(s.fill).first().fill(s.value, { timeout: HANG_GUARD_MS });
  if (s.select)
    return page
      .locator(s.select)
      .first()
      .selectOption({ label: s.label }, { timeout: HANG_GUARD_MS });
  if (s.shot) return page.screenshot({ path: s.shot, fullPage: true, animations: 'disabled' });
  if (s.lent) {
    await page
      .locator('#lent button', { hasText: s.lent })
      .first()
      .click({ timeout: HANG_GUARD_MS });
    return until(page, s.until, s.within);
  }
  if (s.count) return page.locator(s.count).count();
  if (s.read) return;
  if (s.clock !== undefined) return page.clock.setFixedTime(Date.now() + s.clock);
  throw new Error(`no such step: ${JSON.stringify(s)}`);
}

async function act(c) {
  const t0 = Date.now();
  if (c.do === 'open') {
    const { context, close } = await launch(c.engine);
    const page = await context.newPage();
    const errors = [];
    const logs = [];
    page.on('pageerror', (e) => errors.push(String(e).slice(0, 400)));
    context.on('console', (m) => logs.push(`${m.type()}: ${m.text()}`.slice(0, 400)));
    people[c.who] = { close, page, errors, logs };
    return { ms: Date.now() - t0 };
  }
  const { page, errors, logs } = people[c.who];
  if (c.do === 'join') {
    await page.goto(c.link);
    await page.waitForFunction(
      () =>
        !document.getElementById('join').hidden ||
        /good|bad/.test(document.getElementById('status').className),
      null,
      { timeout: HANG_GUARD_MS },
    );
    const asked = await page.evaluate(() => !document.getElementById('join').hidden);
    if (asked) {
      await page.fill('#name', c.name);
      await page.click('#join button');
    }
    await page.waitForSelector('#status.good, #status.bad', { timeout: HANG_GUARD_MS });
    return {
      ms: Date.now() - t0,
      asked,
      status: await page.textContent('#status'),
      errors: errors.splice(0),
      logs: logs.splice(0).slice(-60),
    };
  }
  if (c.do === 'steps') {
    const done = [];
    for (const s of c.steps) {
      let value;
      try {
        value = await step(page, s);
      } catch (e) {
        done.push({
          step: s,
          ms: Date.now() - t0,
          error: String(e).slice(0, 600),
          text: await words(page),
          url: page.url(),
        });
        return {
          ms: Date.now() - t0,
          done,
          failed: true,
          errors: errors.splice(0),
          logs: logs.splice(0).slice(-60),
        };
      }
      done.push({
        step: s,
        ms: Date.now() - t0,
        text: await words(page),
        url: page.url(),
        ...(s.count ? { value } : {}),
      });
    }
    return { ms: Date.now() - t0, done, errors: errors.splice(0), logs: logs.splice(0).slice(-60) };
  }
  return { error: `no such command: ${c.do}` };
}

console.log(JSON.stringify({ ready: true }));
const input = createInterface({ input: process.stdin });
for await (const line of input) {
  if (!line.trim()) continue;
  const c = JSON.parse(line);
  let answer;
  try {
    answer = await act(c);
  } catch (e) {
    answer = { error: String(e).slice(0, 600) };
  }
  console.log(JSON.stringify(answer));
}
for (const p of Object.values(people)) await p.close();
