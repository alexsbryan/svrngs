// Each person's browser for the hold scene (hold.rs): a computer's
// Chromium each, one browser a person, kept for the whole scene. It speaks
// the borrow scene's protocol (borrow.mjs): it prints `{"ready": true}`,
// then reads one JSON command a line on stdin and prints one JSON answer a
// line:
//
//   {"do": "open", "who", "engine"}             the person's browser
//   {"do": "steps", "who", "steps": [...]}      each step in turn, on the
//                                               person's page now:
//     {"goto": url}                             open it; answered with the
//                                               status it landed on and the
//                                               kind of svrngs's refusal
//     {"again": true}                           load the page again, answered
//                                               as `goto` is
//     {"wait": re, "within"?: ms}               until the page's words match
//     {"gone": re, "within"?: ms}               until they no longer do
//     {"click": words, "at"?: selector, "in"?: words, "until"?: re}
//                                               press the button with those
//                                               words (inside `at`, or in
//                                               the list item holding `in`,
//                                               as borrow.mjs finds it), then
//                                               wait for `until`
//     {"pick": re, "at"?: selector, "until"?: re}
//                                               as `click`, the button's
//                                               words matching `re`
//     {"unfold": selector}                      open the <details> it names,
//                                               by its summary, if it is shut
//     {"check": selector}                       tick it
//     {"see": selector, "within"?: ms}          until it is on the page
//     {"shown": selector}                       until it is on the page and
//                                               a person can see it
//     {"fill": selector, "value"}               type into it, as a paste
//     {"press": key, "on": selector}            a key pressed in it
//     {"tab": words, "until"?: re}              follow the link with those
//                                               words to the tab it opens,
//                                               the person's page from then
//                                               on; answered as `goto` is
//     {"grows": ms}                             until the page's words grow
//                                               twice, read every 250 ms
//     {"shot": name, "say", "at"?: selector}    the page as a person sees it,
//                                               as borrow.mjs takes one
//   {"do": "film", "who", "account", "password", "film", "server"}
//                                               on Jellyfin's page, signed in
//                                               as `account` if it asks, the
//                                               film `film` played until its
//                                               bytes arrive (person.mjs
//                                               `streamed`)
//   {"do": "net", "who", "match": re}           every answer and failure the
//                                               person's browser has had for
//                                               a path matching `re`, each
//                                               with when its request was
//                                               sent and when it ended, in ms
//                                               since 1970, by this computer's
//                                               clock
//
// Every step's answer is the page's words then; a step that fails ends the
// command, said with the words as they were. A page's errors are answered
// with each command, each after the host of the page that raised it, and
// its console's last 60 lines.
//
//   node hold.mjs
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { arrived, launch } from '../../../../web/tests/page.mjs';
import { streamed } from '../../../../apps/jellyfin/check/person.mjs';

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

/** Until `page`'s words match `re` (or, `gone`, no longer do), read every 200 ms, or `within` ms pass. */
async function until(page, re, within = 30_000, gone = false) {
  const t0 = Date.now();
  for (;;) {
    const text = await words(page);
    if (new RegExp(re).test(text) !== gone) return text;
    if (Date.now() - t0 > within)
      throw new Error(`the page ${gone ? 'still said' : 'never said'} ${re} within ${within} ms`);
    await pause(200);
  }
}

const inside = (page, { at, in: item }) => {
  if (at) return page.locator(at).first();
  return item ? page.locator('main li, li, section', { hasText: item }).last() : page;
};

/** The status a navigation landed on, and svrngs's kind of refusal, if it was one. */
const landed = (r) => ({
  status: r?.status() ?? null,
  refused: r?.headers()['x-svrngs-refused'] ?? null,
});

async function step(person, s) {
  const { page } = person;
  if (s.goto) {
    await page.goto('about:blank');
    await page.goto(s.goto);
    return landed(await arrived(page, 90_000));
  }
  if (s.again) {
    await page.reload();
    return landed(await arrived(page, 90_000));
  }
  if (s.wait) return until(page, s.wait, s.within);
  if (s.gone) return until(page, s.gone, s.within, true);
  if (s.click || s.pick) {
    const name = s.click ?? new RegExp(s.pick);
    await inside(page, s)
      .getByRole('button', { name, exact: s.click !== undefined })
      .first()
      .click({ timeout: 30_000 });
    if (s.until) return until(page, s.until, s.within);
    return;
  }
  if (s.unfold) {
    const fold = page.locator(s.unfold).first();
    await fold.waitFor({ timeout: 30_000 });
    if (!(await fold.evaluate((d) => d.open)))
      await fold.locator('> summary').click({ timeout: 30_000 });
    return;
  }
  if (s.check) return page.locator(s.check).first().check({ timeout: 30_000 });
  if (s.see)
    return page
      .locator(s.see)
      .first()
      .waitFor({ timeout: s.within ?? 30_000 });
  if (s.shown) return page.locator(s.shown).first().waitFor({ state: 'visible', timeout: 30_000 });
  if (s.fill) return page.locator(s.fill).first().fill(s.value, { timeout: 30_000 });
  if (s.press) return page.locator(s.on).first().press(s.press, { timeout: 30_000 });
  if (s.tab) {
    const [tab] = await Promise.all([
      page.context().waitForEvent('page', { timeout: 30_000 }),
      page.getByRole('link', { name: s.tab, exact: true }).first().click({ timeout: 30_000 }),
    ]);
    watched(person, tab);
    const got = landed(await arrived(tab, 90_000));
    person.page = tab;
    if (s.until) await until(tab, s.until, s.within ?? 90_000);
    return got;
  }
  if (s.grows) {
    const t0 = Date.now();
    let [last, grew] = [(await words(page)).length, 0];
    while (grew < 2) {
      if (Date.now() - t0 > s.grows)
        throw new Error(`the page's words did not grow within ${s.grows} ms`);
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
      await at.waitFor({ timeout: 30_000 });
      await at.evaluate((e) => e.scrollIntoView({ block: 'center' }));
    }
    shots += 1;
    const name = `${String(shots).padStart(2, '0')}-${s.shot}.png`;
    // The caption as borrow.mjs sets it: by the CSSOM, at the top, two
    // frames before the shot, taken away after.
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
  throw new Error(`no such step: ${JSON.stringify(s)}`);
}

/** `page`'s errors kept, each after its page's host: svrngs's own pages are judged, a lent program's are not. */
function watched(person, page) {
  page.on('pageerror', (e) => {
    let host = '';
    try {
      host = new URL(page.url()).host;
    } catch {
      host = page.url();
    }
    person.errors.push(`${host} ${String(e).slice(0, 400)}`);
  });
}

/** A URL's path as the scene matches it: lower case, with no dashes, as Jellyfin writes an id both ways. */
const pathOf = (url) => {
  try {
    return new URL(url).pathname.toLowerCase().replace(/-/g, '');
  } catch {
    return '';
  }
};

/** Every answer and failure `context` has, kept on `net`: when each request was sent and when it ended. */
function recorded(context, net) {
  const sent = new WeakMap();
  const keep = (entry) => {
    net.push(entry);
    if (net.length > 50_000) net.splice(0, 10_000);
  };
  context.on('request', (q) => sent.set(q, Date.now()));
  context.on('response', (r) =>
    keep({
      sent: sent.get(r.request()) ?? null,
      at: Date.now(),
      path: pathOf(r.url()),
      status: r.status(),
      refused: r.headers()['x-svrngs-refused'] ?? null,
    }),
  );
  context.on('requestfailed', (q) =>
    keep({
      sent: sent.get(q) ?? null,
      at: Date.now(),
      path: pathOf(q.url()),
      failed: q.failure()?.errorText ?? 'failed',
    }),
  );
}

/** On Jellyfin's page: signed in as `account` if it asks, then the film played until its bytes arrive. */
async function film(person, c) {
  const { page } = person;
  await page.waitForSelector('#txtManualName, .manualLoginForm, .btnManual, .card', {
    timeout: 60_000,
  });
  // As person.mjs `enter` reads it: the page settles on a sign-in or home.
  await page.waitForTimeout(1500);
  const asked =
    (await page
      .locator('#txtManualName:visible, .manualLoginForm:visible, .btnManual:visible')
      .count()) > 0;
  if (asked) {
    const manual = page.locator('.btnManual:visible');
    if (await manual.count()) await manual.first().click();
    await page.fill('#txtManualName', c.account);
    await page.fill('#txtManualPassword', c.password);
    await page.locator('.manualLoginForm button[type=submit]').click();
    await page.waitForSelector('.card', { timeout: 30_000 });
  }
  await page.evaluate(
    ([id, s]) => {
      location.hash = `#/details?id=${id}&serverId=${s}`;
    },
    [c.film, c.server],
  );
  const bytes = streamed(page.context(), c.film, 60_000);
  const play = page.locator('.mainDetailButtons .btnPlay:visible');
  await play.first().waitFor({ timeout: 30_000 });
  await play.first().click({ force: true });
  return { asked, streamed: await bytes };
}

async function act(c) {
  const t0 = Date.now();
  if (c.do === 'open') {
    const { context, close } = await launch(c.engine);
    const page = await context.newPage();
    const person = { close, page, errors: [], logs: [], net: [] };
    watched(person, page);
    recorded(context, person.net);
    context.on('console', (m) => person.logs.push(`${m.type()}: ${m.text()}`.slice(0, 400)));
    people[c.who] = person;
    return { ms: Date.now() - t0 };
  }
  const person = people[c.who];
  const said = () => ({ errors: person.errors.splice(0), logs: person.logs.splice(0).slice(-60) });
  if (c.do === 'steps') {
    const done = [];
    for (const s of c.steps) {
      let got;
      try {
        got = await step(person, s);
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
      const answered = got !== null && typeof got === 'object' ? got : {};
      done.push({
        step: s,
        ms: Date.now() - t0,
        text: await words(person.page),
        url: person.page.url(),
        ...answered,
      });
    }
    return { ms: Date.now() - t0, done, ...said() };
  }
  if (c.do === 'film') {
    try {
      return { ...(await film(person, c)), text: await words(person.page), ...said() };
    } catch (e) {
      const text = await words(person.page);
      return { failed: String(e).slice(0, 600), text, ...said() };
    }
  }
  if (c.do === 'net') {
    const re = new RegExp(c.match);
    return { net: person.net.filter((e) => re.test(e.path)) };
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
