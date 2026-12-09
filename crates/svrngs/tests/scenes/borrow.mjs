// Each person's browser for the borrow scene (borrow.rs): a computer's
// Chromium each, one browser a person, kept for the whole scene. It speaks
// the House rules run's protocol (svrn-docs rings/demo/runs/canon/2026-10-17-house/
// people.mjs): it prints `{"ready": true}`, then reads one JSON command a
// line on stdin and prints one JSON answer a line:
//
//   {"do": "open", "who", "engine"}             the person's browser
//   {"do": "steps", "who", "steps": [...]}      each step in turn, on the
//                                               person's page now:
//     {"goto": url}                             open it
//     {"wait": re, "within"?: ms}               until the page's words match
//     {"click": words, "in"?: words, "until"?: re}
//                                               press the button with those
//                                               words (in the list item
//                                               holding `in`), then wait for
//                                               `until`
//     {"unfold": selector}                      open the <details> it names,
//                                               by its summary, if it is shut
//     {"check": selector}                       tick it
//     {"see": selector, "within"?: ms}          until it is on the page
//     {"fill": selector, "value"}               type into it, as a paste
//     {"press": key, "on": selector}            a key pressed in it
//     {"tab": words, "until"?: re}              follow the link with those
//                                               words to the tab it opens,
//                                               the person's page from then on
//     {"reload": true, "until": re}             load the page again
//     {"grows": ms}                             until the page's words grow
//                                               twice, read every 250 ms
//     {"shot": name, "say", "at"?: selector}    the page as a person sees it,
//                                               `at` scrolled to its middle, `say`
//                                               written across its top, kept
//                                               as NN-name.png in the folder
//                                               SVRNGS_PICTURES names; with
//                                               none named, nothing
//   {"do": "cut", "who", "click", "in", "watch": [who...], "ends": who,
//    "changes": n}                              each watched person's page's
//                                               words, their length read every
//                                               100 ms: from once each has
//                                               changed `changes` times, when
//                                               `click` is pressed on `who`'s
//                                               page (in the item holding
//                                               `in`), until every other
//                                               watched page has changed
//                                               `changes` times since `ends`'s
//                                               last changed, or the hang
//                                               guard: [ms from the first
//                                               read, length], and `pressed`
//                                               in the same ms
//
// A wait's `within` (and a `grows`'s ms) is its old bar, raised to the
// tests' hang guard (web/tests/timing.mjs): load only makes a step later.
//
// Every step's answer is the page's words then; a step that fails ends the
// command, said with the words as they were. A page's errors are answered
// with each command, and its console's last 60 lines.
//
// The changelog's pictures are these shots (borrow-pictures.sh): the
// scene's own pages, taken where its story is told, in the order taken.
//
//   node borrow.mjs
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { arrived, launch } from '../../../../web/tests/page.mjs';
import { HANG_GUARD_MS } from '../../../../web/tests/timing.mjs';

const people = {};
const words = async (page) => {
  try {
    return await page.evaluate(() => document.body?.innerText ?? '');
  } catch {
    return '';
  }
};
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const pictures = process.env.SVRNGS_PICTURES;
if (pictures) mkdirSync(pictures, { recursive: true });
let shots = 0;

/** Until `page`'s words match `re`, read every 200 ms, or the hang guard passes. */
async function until(page, re, bar) {
  const within = Math.max(bar ?? 0, HANG_GUARD_MS);
  const t0 = Date.now();
  for (;;) {
    const text = await words(page);
    if (new RegExp(re).test(text)) return text;
    if (Date.now() - t0 > within) throw new Error(`the page never said ${re} within ${within} ms`);
    await pause(200);
  }
}

const within = (page, item) =>
  item ? page.locator('main li, li, section', { hasText: item }).last() : page;

async function step(person, s) {
  const { page } = person;
  if (s.goto) {
    await page.goto('about:blank');
    await page.goto(s.goto);
    await arrived(page, HANG_GUARD_MS);
    return;
  }
  if (s.wait) return until(page, s.wait, s.within);
  if (s.click) {
    await within(page, s.in)
      .getByRole('button', { name: s.click, exact: true })
      .first()
      .click({ timeout: HANG_GUARD_MS });
    if (s.until) return until(page, s.until, s.within);
    return;
  }
  if (s.unfold) {
    const fold = page.locator(s.unfold).first();
    await fold.waitFor({ timeout: HANG_GUARD_MS });
    if (!(await fold.evaluate((d) => d.open)))
      await fold.locator('> summary').click({ timeout: HANG_GUARD_MS });
    return;
  }
  if (s.check) return page.locator(s.check).first().check({ timeout: HANG_GUARD_MS });
  if (s.see)
    return page
      .locator(s.see)
      .first()
      .waitFor({ timeout: Math.max(s.within ?? 0, HANG_GUARD_MS) });
  if (s.fill) return page.locator(s.fill).first().fill(s.value, { timeout: HANG_GUARD_MS });
  if (s.press) return page.locator(s.on).first().press(s.press, { timeout: HANG_GUARD_MS });
  if (s.tab) {
    const [tab] = await Promise.all([
      page.context().waitForEvent('page', { timeout: HANG_GUARD_MS }),
      page
        .getByRole('link', { name: s.tab, exact: true })
        .first()
        .click({ timeout: HANG_GUARD_MS }),
    ]);
    watched(person, tab);
    await arrived(tab, HANG_GUARD_MS);
    person.page = tab;
    if (s.until) return until(tab, s.until, s.within);
    return;
  }
  if (s.grows) {
    const [t0, within] = [Date.now(), Math.max(s.grows, HANG_GUARD_MS)];
    let [last, grew] = [(await words(page)).length, 0];
    while (grew < 2) {
      if (Date.now() - t0 > within)
        throw new Error(`the page's words did not grow within ${within} ms`);
      await pause(250);
      const now = (await words(page)).length;
      if (now > last) grew += 1;
      last = now;
    }
    return;
  }
  if (s.shot) {
    if (!pictures) return;
    if (s.at) {
      const at = page.locator(s.at).first();
      await at.waitFor({ timeout: HANG_GUARD_MS });
      await at.evaluate((e) => e.scrollIntoView({ block: 'center' }));
    }
    shots += 1;
    const name = `${String(shots).padStart(2, '0')}-${s.shot}.png`;
    // The caption is set by the CSSOM, which a page's policy lets through
    // where a style attribute would be refused, and taken away after. It
    // is at the top, and two frames pass before the shot: llama-server's
    // chat page, scrolling as its answer grows, was caught shifted down,
    // a caption at the foot cut off.
    await page.evaluate(async (say) => {
      const caption = document.createElement('div');
      caption.id = 'svrngs-picture-caption';
      caption.textContent = say;
      Object.assign(caption.style, {
        position: 'fixed',
        left: '0',
        right: '0',
        top: '0',
        zIndex: '2147483647',
        padding: '14px 24px',
        font: '600 22px/1.35 system-ui, sans-serif',
        background: 'black',
        color: 'white',
      });
      document.documentElement.append(caption);
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      await frame();
      await frame();
    }, s.say);
    await page.screenshot({ path: join(pictures, name), animations: 'disabled' });
    await page.evaluate(() => document.getElementById('svrngs-picture-caption')?.remove());
    return;
  }
  if (s.reload) {
    await page.reload();
    await arrived(page, HANG_GUARD_MS);
    return until(page, s.until, s.within);
  }
  throw new Error(`no such step: ${JSON.stringify(s)}`);
}

function watched(person, page) {
  page.on('pageerror', (e) => person.errors.push(String(e).slice(0, 400)));
}

async function act(c) {
  const t0 = Date.now();
  if (c.do === 'open') {
    const { context, close } = await launch(c.engine);
    const page = await context.newPage();
    const person = { close, page, errors: [], logs: [] };
    watched(person, page);
    context.on('console', (m) => person.logs.push(`${m.type()}: ${m.text()}`.slice(0, 400)));
    people[c.who] = person;
    return { ms: Date.now() - t0 };
  }
  const person = people[c.who];
  const said = () => ({ errors: person.errors.splice(0), logs: person.logs.splice(0).slice(-60) });
  if (c.do === 'steps') {
    const done = [];
    for (const s of c.steps) {
      try {
        await step(person, s);
      } catch (e) {
        const text = await words(person.page);
        done.push({
          step: s,
          ms: Date.now() - t0,
          error: String(e).slice(0, 600),
          text,
          url: person.page.url(),
        });
        return { ms: Date.now() - t0, done, failed: true, ...said() };
      }
      done.push({
        step: s,
        ms: Date.now() - t0,
        text: await words(person.page),
        url: person.page.url(),
      });
    }
    return { ms: Date.now() - t0, done, ...said() };
  }
  if (c.do === 'cut') {
    const t0 = Date.now();
    const seen = Object.fromEntries(c.watch.map((who) => [who, []]));
    // Each watched page's words' length, read once more, then 100 ms on.
    const read = async () => {
      for (const who of c.watch)
        seen[who].push([Date.now() - t0, (await words(people[who].page)).length]);
      await pause(100);
    };
    // The ms of each change of `who`'s words.
    const changed = (who) =>
      seen[who].filter((l, i) => i > 0 && l[1] !== seen[who][i - 1][1]).map((l) => l[0]);
    const since = (who, ms) => changed(who).filter((t) => t > ms).length;
    const guarded = () => Date.now() - t0 < HANG_GUARD_MS;
    // Pressed once every watched answer is streaming: counts, not a window,
    // so a slow page is waited for, never taken for a still one.
    while (c.watch.some((who) => since(who, -1) < c.changes) && guarded()) await read();
    // A cut means nothing of answers that never streamed: stopped there.
    const still = c.watch.filter((who) => since(who, -1) < c.changes);
    if (still.length)
      return {
        failed: true,
        error: `${still.join(' and ')}'s answer did not stream within the hang guard, so Stop was not pressed`,
        seen,
        ...said(),
      };
    const button = within(person.page, c.in).getByRole('button', { name: c.click, exact: true });
    await button.first().click({ timeout: HANG_GUARD_MS });
    const pressed = Date.now() - t0;
    // Then until every other answer changed `changes` times since `ends`'s
    // last changed past the press: `ends` still changing moves that on.
    const last = () => Math.max(pressed, ...changed(c.ends));
    const others = c.watch.filter((who) => who !== c.ends);
    while (others.some((who) => since(who, last()) < c.changes) && guarded()) await read();
    const texts = await Promise.all(c.watch.map((who) => words(people[who].page)));
    return {
      pressed,
      seen: Object.fromEntries(
        c.watch.map((who, i) => [who, { lengths: seen[who], text: texts[i] }]),
      ),
      text: await words(person.page),
      ...said(),
    };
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
