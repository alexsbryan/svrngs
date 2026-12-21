// SPDX-License-Identifier: AGPL-3.0-or-later
// Native authenticated shell; synthetic three-group reads and recorded writes.
// The home page's one layout (A, `/?ui=a`, went 2026-12-04).
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
const { context, close } = await launch(args.engine, { device: 'Desktop Chrome' });
const logs = [];
context.on('console', (message) => logs.push(message.text()));
try {
  const ids = [args.group, '2'.repeat(64), '3'.repeat(64)];
  await context.addInitScript(
    ({ ids }) => {
      const people = ['Alex', 'Sam', 'Kim', 'Ana'].map((person, i) => ({
        key: `person-${i}`,
        person_key: `person-${i}`,
        person,
        device: 'computer',
        joined: i === 0 ? 'started' : { at: 1793404800 + i },
      }));
      const shelf = [
        { name: 'Money', words: 'Who paid for what and who owes whom.' },
        { name: 'Events' },
      ];
      const groups = ids.map((id, i) => ({
        id,
        name: i === 2 ? 'Welcome room' : 'House',
        person: 'Alex',
        removed: false,
        left: false,
        keeps: true,
        folders: [`/fixture/${id}`],
        fallback: null,
        made: { name: 'House', maker: i === 1 ? 'Kim' : 'Sam', since: 1793404800 },
        removals: [],
        visiting: [
          {
            id: 'visit',
            guest: 'Pat',
            host: 'Alex',
            host_key: 'person-0',
            until: 1893404800,
            yours: true,
          },
        ],
      }));
      const hosted = {
        key: 'person-0',
        person: 'Alex',
        name: 'library',
        kind: 'books',
        origin: 'http://library.localhost:1234',
        limit: 2,
        using: 0,
      };
      const usual = (id) => ({
        lent: [
          {
            key: 'person-0',
            person: 'Alex',
            name: `Money-${id}`,
            kind: 'Money',
            group: id,
            origin: `http://money-${id}.localhost:1234`,
            limit: null,
            using: 0,
          },
          {
            ...hosted,
            key: 'person-1',
            person: 'Sam',
            reads: ['taste'],
            asks: 'May I read your taste?',
          },
          {
            key: 'person-1',
            person: 'Sam',
            name: 'played',
            kind: 'echo',
            raw: 'udp',
            origin: 'http://played.localhost:1234',
            limit: 3,
            using: 0,
          },
        ],
        shelf,
        unanswered: [{ person: 'Ana', person_key: 'person-3' }],
        unheard: [],
        refused: [],
        older: [],
        changed: [{ group: id, app: 'Money', by: 'Kim', by_key: 'person-2', at: 1793404900 }],
      });
      const lends = (id) => {
        const size = sessionStorage.getItem('grouped-size');
        const listed = usual(id);
        if (size === null || id !== ids[1]) return listed;
        const lent = Array.from({ length: Number(size) }, (_, i) => ({
          ...hosted,
          key: i === 0 ? 'person-2' : 'person-1',
          person: i === 0 ? 'Kim' : 'Sam',
          display: 'W'.repeat(64),
          name: 'library-' + i,
          origin: 'http://library-' + i + '.localhost:1234',
        }));
        return { ...listed, lent, unanswered: [] };
      };
      const original = window.fetch;
      const writes = JSON.parse(sessionStorage.getItem('grouped-writes') ?? '[]');
      window.fetch = async (input, init) => {
        const url = new URL(String(input), location.href);
        const path = url.pathname;
        const mode = sessionStorage.getItem('grouped-mode');
        const json = (body) => Response.json(body);
        if (
          init?.method === 'POST' &&
          [
            '/folder',
            '/group',
            '/join',
            '/link',
            '/publication',
            '/publication/close',
            '/lent',
            '/runs',
            '/choices',
            '/visits',
            '/v1/leaves',
            '/v1/handovers',
            '/v1/removals',
          ].includes(path)
        ) {
          const body = JSON.parse(init.body);
          writes.push({ path, body });
          sessionStorage.setItem('grouped-writes', JSON.stringify(writes));
          if (path === '/group') return json([body[0], null, []]);
          if (path === '/join') return json(['House', 'Alex', null]);
          if (path === '/link')
            return json({ client: 'svrngs://fixture', https: 'https://group.test/#fixture' });
          if (path === '/publication')
            return json({
              id: 'pub',
              state: 'open',
              address: 'https://join.test/fixture',
              until: 1893404800,
            });
          if (path === '/publication/close')
            return json({ id: 'pub', state: 'closed', address: null, until: 1893404800 });
          if (path === '/lent') return json({});
          if (path === '/v1/removals') return json({ outcome: 'uncounted' });
          return json({});
        }
        if (path === '/v1/groups') {
          if (mode === 'unread') return new Response('fixture unavailable', { status: 503 });
          const rows = mode === 'empty' ? [] : groups.map((g) => ({ ...g }));
          if (mode === 'left') rows[2].left = true;
          if (mode === 'removed') rows[2].removed = true;
          return json({ groups: rows, key: 'person-0' });
        }
        if (path === '/v1/rail/people') return json({ people });
        if (path === '/v1/lends') {
          if (mode === 'lends-unread') return new Response('fixture unavailable', { status: 503 });
          return json(lends(url.searchParams.get('namespace')));
        }
        if (path === '/v1/lends/each') {
          if (mode === 'lends-unread') return new Response('fixture unavailable', { status: 503 });
          const ids = url.searchParams.get('namespaces').split(',');
          return json(Object.fromEntries(ids.map((id) => [id, lends(id)])));
        }
        if (path === '/v1/room' || path === '/v1/play') return json([]);
        if (path === '/running') {
          sessionStorage.setItem('grouped-lookup', url.search);
          const port = Number(url.searchParams.get('port'));
          const running = Array.from({ length: port ? 1 : 29 }, (_, i) => ({
            port: port || 5700 + i,
            answer: {
              program: i < 9 ? 'node' : 'server',
              folder: '/project/' + i,
              pid: 420 + i,
              start: 22,
            },
          }));
          return json({ running, named: [], unlisted: null });
        }
        if (path === '/reaching') return json({ library: { said: 'yes', at: 1793404800 } });
        if (path === '/choices') return json({ choices: [] });
        if (path === '/lent') return json({ lent: [hosted], signing: [] });
        if (path === '/update') return json({ state: 'current' });
        if (path === '/publication') return json(null);
        if (path === '/group') return json([]);
        // A link is asked of what it is for; no link lists the borrow links
        // kept here (home.rs `asked`), none in this fixture.
        if (path === '/join')
          return json(url.searchParams.has('link') ? ['House', null, 'fixture'] : []);
        return original(input, init);
      };
    },
    { ids },
  );
  const page = await context.newPage();
  page.on('pageerror', (error) => logs.push(`pageerror: ${error}`));
  await page.goto(args.open);
  // A hang guard (timing.mjs): load only makes the page later.
  await page.getByRole('navigation', { name: 'Your groups' }).waitFor({ timeout: HANG_GUARD_MS });
  assert.equal(await page.getByRole('link', { name: 'All your groups', exact: true }).count(), 1);
  const origin = new URL(page.url()).origin;
  const nav = page.locator('.grouped-nav');
  // Each place's drawn sign: A's foot, B's navigation.
  const visit = async (path) => {
    await page.goto(`${origin}/${path}`);
    await nav.waitFor();
  };
  const links = () => nav.locator('a').allTextContents();
  // The page's foot, and #intro, where B shows them and nowhere else.
  const shows = async (name, { intro = false, foot = false }) => {
    // Drawn last, once no feature's file holds it while it reads (home-page.js `Foot`).
    if (foot) await page.locator('#home p.address').waitFor();
    const button = page.getByRole('button', { name: 'Check the connection', exact: true });
    assert.equal(await page.locator('#intro').isVisible(), intro, `${name}: intro`);
    assert.equal(
      await button.count(),
      name === 'settings' ? 1 : 0,
      `${name}: the connection button`,
    );
    assert.equal(await page.locator('#home p.address').count(), foot ? 1 : 0, `${name}: address`);
    assert.equal(
      await page.locator('#again').isVisible(),
      name === 'computer',
      `${name}: how it opens again`,
    );
  };
  const ROOTS = ['All your groups', 'Share', 'This computer', 'Settings'];
  const inventory = async (selector) => {
    await page.locator(selector).evaluateAll((roots) => {
      for (const root of roots) {
        for (const detail of root.querySelectorAll('details')) detail.open = true;
        // Each lend's popover too (wifi.js `Address`), all at once: as the
        // page makes them only one is open at a time, so each is opened by
        // hand here, which the browser lets stand beside the others.
        for (const pop of root.querySelectorAll('[popover]:not(:popover-open)')) {
          pop.popover = 'manual';
          pop.showPopover();
        }
      }
    });
    return page.locator(selector).evaluateAll((roots) =>
      roots
        .flatMap((root) =>
          [...root.querySelectorAll('a,button,input,select')]
            .filter((el) => el.getAttribute('type') === 'hidden' || el.checkVisibility())
            // B's link to a new version is its own, pressed below, never one
            // of A's controls: it is drawn under the group's banner, inside
            // the section inventoried here.
            .filter((el) => !el.closest('.grouped-notice'))
            .map((el) => [
              el.tagName,
              el.getAttribute('type'),
              el.getAttribute('name'),
              el.tagName === 'INPUT' ? '' : el.textContent.trim(),
              el.getAttribute('href'),
              el.getAttribute('action'),
            ])
            .map((entry) => JSON.stringify(entry)),
        )
        .sort(),
    );
  };
  assert.equal(await page.locator('#home > section[id^="group-"]:visible').count(), 0);
  await page.locator('.group-list a').nth(2).waitFor();
  assert.equal(await page.locator('.group-list a').count(), 3);
  assert.deepEqual(
    (await links()).filter((name) => !/^(House|Welcome room) /.test(name)),
    [...ROOTS, 'Join a group', 'Make a group', 'Open a link', 'Groups you left'],
    'the overview offers these and no way back to A',
  );
  assert.equal(await page.locator('#home details:visible').count(), 0, 'nothing to unfold');
  assert.equal(await page.getByText('Choose a group', { exact: false }).count(), 0);
  await shows('overview', { intro: true });
  const overview = await page.screenshot({
    path: `${args.artifacts ?? 'target'}/grouped-overview.png`,
    fullPage: true,
  });
  assert.ok(overview.length > 0);

  // A long name must never sit behind Address. A narrow screen can skip the list without opening an app.
  const original = page.viewportSize();
  await page.locator('.group-list a').nth(1).click();
  const shared = page.locator(`#group-${ids[1]} .shared`);
  const opener = shared.locator('.index a[id^="at-"]').first();
  const address = opener.locator('..').getByRole('button', { name: /^Address of/ });
  await address.waitFor();
  for (const width of [320, 390, 960, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
    const box = await opener.boundingBox();
    assert.ok(
      box.x + box.width <= (await address.boundingBox()).x,
      `Address overlaps a name at ${width}`,
    );
    // Names remain available to assistive technology even when a dot carries the visual status.
    const person = page
      .locator(`#group-${ids[1]} .door`)
      .getByRole('button', { name: 'Sam, on now' });
    const target = await person.boundingBox();
    assert.ok(target.width >= 24 && target.height >= 24, `small person button at ${width}`);
    assert.equal(await person.locator('..').locator('span[title="on now"]').isVisible(), true);
    const skip = shared.getByRole('link', { name: 'People' });
    if (width < 960) {
      await skip.click();
      assert.equal(await page.evaluate(() => document.activeElement.id), `people-${ids[1]}`);
    } else assert.equal(await skip.count(), 0);
  }
  // Repeated names stress the layout without granting any one of them another's destination.
  for (const count of [0, 1, 3, 8, 9, 40, 120]) {
    // A return reads the list again, without requesting every module afresh for each size.
    await page.evaluate((n) => {
      sessionStorage.setItem('grouped-size', String(n));
      window.dispatchEvent(new Event('blur'));
      window.dispatchEvent(new Event('focus'));
    }, count);
    const links = shared.locator('.index a[id^="at-"]');
    if (count) await links.nth(count - 1).waitFor({ timeout: HANG_GUARD_MS });
    else
      await shared
        .getByText('Nobody lends anything here yet.', { exact: false })
        .waitFor({ timeout: HANG_GUARD_MS });
    assert.equal(await links.count(), count);
    assert.equal(await shared.locator('.index bdi').count(), count);
    assert.equal(await links.evaluateAll((all) => new Set(all.map((a) => a.href)).size), count);
    const find = shared.getByRole('searchbox');
    assert.equal(await find.count(), count > 8 ? 1 : 0);
    if (count === 120) {
      const app = links.filter({ hasText: 'library-119' });
      const original = await app.getAttribute('href');
      await shared.locator('.browse summary').click();
      await shared.locator('.browse button').filter({ hasText: 'Kim' }).click();
      assert.equal(await shared.locator('.index a[id^="at-"]:visible').count(), 1);
      assert.equal(await app.isVisible(), false);
      await shared.getByRole('button', { name: 'All apps' }).click();
      assert.equal(await app.getAttribute('href'), original);
      await find.fill('sAm library-119');
      assert.equal(await shared.locator('.index a[id^="at-"]:visible').count(), 1);
      assert.equal(await app.getAttribute('href'), original);
      await find.fill('no matches here');
      await shared.getByText('No matches', { exact: true }).waitFor();
      await page.getByRole('button', { name: 'Sam, on now' }).click();
      await page.getByRole('link', { name: 'library-119', exact: true }).click();
      assert.equal(await find.inputValue(), '');
      assert.equal(await app.isVisible(), true);
      assert.equal(await app.evaluate((a) => a.matches(':target')), true);
      await page.keyboard.press('Escape');
    }
    for (const width of [320, 390, 959, 960, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      const fits = await links.evaluateAll((all) =>
        all.every((a) => {
          const link = a.getBoundingClientRect();
          const button = a.closest('li').querySelector('button').getBoundingClientRect();
          return (
            link.width >= 24 &&
            link.height >= 24 &&
            link.right <= button.left &&
            button.width >= 24 &&
            button.height >= 24 &&
            button.right <= innerWidth
          );
        }),
      );
      assert.ok(fits, `${count} app links and addresses at ${width}px`);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
    }
  }
  await page.evaluate(() => sessionStorage.removeItem('grouped-size'));
  await page.reload();
  await address.waitFor();
  await page.setViewportSize(original);
  await shared.locator('.share').click();
  await page.getByRole('button', { name: 'Find apps' }).waitFor();
  assert.equal(await page.locator('#network:visible, #acts:visible, #lending:visible').count(), 0);
  const back = page.locator('[data-home-place="lent"] h1 a');
  assert.match(await back.textContent(), /House .Kim’s/);
  assert.equal(await back.getAttribute('href'), `/?group=${ids[1]}`);
  const looked = () => page.evaluate(() => sessionStorage.getItem('grouped-lookup'));
  assert.equal(await looked(), null);
  await page.setViewportSize({ width: 320, height: 800 });
  const source = page.locator('#share-source');
  await source.evaluate((el) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', 'http://localhost:5190/album?secret=private');
    el.dispatchEvent(
      new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }),
    );
  });
  await page.locator('#running summary').filter({ hasText: '5190' }).waitFor();
  assert.equal(await looked(), '?port=5190');
  assert.equal(await source.inputValue(), '');
  assert.equal(await page.locator('#running input:checked').count(), 1);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
  await page.getByRole('button', { name: 'Find apps' }).click();
  const node = page.locator('#running summary').filter({ hasText: 'node · 9 ports' });
  await node.click();
  await page.locator('#running summary').filter({ hasText: '5708' }).click();
  assert.equal(await looked(), '');
  assert.equal(await page.locator('#running summary:visible').count(), 11);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
  await source.fill(':5708');
  assert.equal(await page.locator('#running summary').count(), 1);
  await source.press('Enter');
  assert.equal(await page.locator('#running summary:focus').count(), 1);
  assert.equal(await page.locator('#running details[open]').count(), 0);
  assert.equal(await looked(), '');
  await page.locator('#running output').getByText('1 / 29').waitFor();
  await page.setViewportSize(original);
  await back.click();
  await shared.waitFor();

  // Each place's controls, counted as drawn (`drawn`), said at the end.
  const controls = {};

  // The plants, each a file of the page served changed. `no-focus` and
  // `no-person-focus`: a lend's
  // popover, or a person's, is served without `autofocus`, so opening it
  // leaves the focus on its button, and the keyboard walks below must say so.
  const [file, ...change] =
    {
      'no-focus': ['wifi.js', ' tabindex="-1" autofocus>', '>'],
      'no-person-focus': ['people.js', ' tabindex="-1" autofocus>', '>'],
    }[process.env.GROUPED_HOME_PLANT] ?? [];
  if (file) {
    await context.route(`**/page/${file}*`, async (route) => {
      const source = await readFile(
        new URL(`../../crates/svrngs-node/src/home/page/${file}`, import.meta.url),
        'utf8',
      );
      const body = source.replace(...change);
      assert.notEqual(body, source, 'the plant found what it removes');
      await route.fulfill({ contentType: 'text/javascript', body });
    });
  }

  // The page has no foot to wait on: a place's controls are read until
  // some are drawn, up to a hang guard (timing.mjs): load only makes them
  // later. With A gone (2026-12-04) there is no other layout to hold them
  // to, so each count is said for a reader to compare across runs.
  const drawn = async (selector, why) => {
    const by = Date.now() + HANG_GUARD_MS;
    let seen = await inventory(selector);
    while (seen.length === 0 && Date.now() < by) {
      await page.waitForTimeout(100);
      seen = await inventory(selector);
    }
    assert.ok(seen.length > 0, why);
    controls[selector] = seen.length;
  };

  for (const id of ids) {
    await visit(`?group=${id}`);
    const group = page.locator(`#group-${id}`);
    assert.equal(await page.locator('#home > section[id^="group-"]:visible').count(), 1);
    assert.equal(await group.isVisible(), true);
    await group.locator('.index').waitFor();
    await group
      .getByRole('button', { name: /^Open shared files in (Finder|your file manager)$/ })
      .waitFor();
    assert.deepEqual(await links(), ROOTS, 'a group page has no Switch group, no tools row');
    assert.equal(await group.locator('h1').isVisible(), true, 'its banner heads the page');
    await shows('a group', {});
    assert.equal(await group.getByRole('button', { name: /^Leave / }).isVisible(), false);
    await drawn(`#group-${id}`, 'a group page draws its controls');
    await group
      .getByRole('button', { name: /^Open shared files in (Finder|your file manager)$/ })
      .click();
    await group.getByText('Opened, in a window of its own.', { exact: false }).waitFor();
    const sent = await page.evaluate(() => JSON.parse(sessionStorage.getItem('grouped-writes')));
    assert.deepEqual(sent.at(-1), { path: '/folder', body: { group: id, dir: `/fixture/${id}` } });
    await page.reload();
    await group.waitFor();
    assert.equal(await group.isVisible(), true, 'refresh retains selected stable id');
  }

  // By the keyboard alone, on the page as it was just loaded: Tab from a
  // thing's link reaches its Address, named with the thing; Enter opens its
  // popover and the focus goes into it, so a screen reader says what
  // opened; Escape closes it and the focus is back on the button.
  const shown = page.locator(`#group-${ids[2]} .index > ul > li`).first();
  await shown.locator('> a').focus();
  await page.keyboard.press('Tab');
  const focused = () => page.evaluate(() => document.activeElement.getAttribute('aria-label'));
  const name = await shown.locator('> button[popovertarget]').getAttribute('aria-label');
  assert.match(name, /^Address of ./);
  assert.equal(await focused(), name, 'Tab from a link reaches its Address');
  await page.keyboard.press('Enter');
  const pop = page.locator(':popover-open');
  await pop.waitFor();
  assert.equal(await pop.getAttribute('aria-label'), name, 'the popover says what it is');
  assert.equal(
    await pop.evaluate((el) => el.contains(document.activeElement)),
    true,
    'the focus goes into the popover it opened',
  );
  await page.keyboard.press('Escape');
  await pop.waitFor({ state: 'detached' });
  assert.equal(await focused(), name, 'Escape gives the focus back to its button');
  // Its Close, the browser's own, does the same, pressed by the keyboard.
  await page.keyboard.press('Enter');
  await pop.getByRole('button', { name: `Close: ${name}`, exact: true }).press('Enter');
  await pop.waitFor({ state: 'detached' });
  assert.equal(await focused(), name, 'Close gives the focus back to its button');

  // A person, by the keyboard alone. Tab from the first person reaches the
  // second, in reading order, named with how they stand; Enter opens their
  // popover and the focus goes into it; Escape gives it back. Opened again,
  // a thing they share is a jump: Enter on it moves the focus to that
  // thing's own way in, under its caption in the index.
  const door = page.locator(`#group-${ids[2]} .door > li > button`);
  await door.first().focus();
  await page.keyboard.press('Tab');
  assert.equal(await focused(), 'Sam, on now', 'Tab goes from a person to the next');
  await page.keyboard.press('Enter');
  await pop.waitFor();
  assert.equal(await pop.getAttribute('aria-label'), 'Sam, on now');
  assert.equal(
    await pop.evaluate((el) => el.contains(document.activeElement)),
    true,
    'the focus goes into the person’s popover',
  );
  await page.keyboard.press('Escape');
  await pop.waitFor({ state: 'detached' });
  assert.equal(await focused(), 'Sam, on now', 'Escape gives the focus back to the person');
  await page.keyboard.press('Enter');
  await pop.getByRole('link').first().press('Enter');
  const landed = await page.evaluate(() => [
    `#${document.activeElement.id}` === location.hash,
    document.activeElement.textContent.trim(),
    Boolean(document.activeElement.closest('.index')),
  ]);
  assert.deepEqual(
    landed,
    [true, 'Open Sam’s library (books)', true],
    'a jump lands on the way in',
  );
  await page.keyboard.press('Escape');
  await pop.waitFor({ state: 'detached' });
  // Removing them is two presses by the keyboard, against this file's
  // stubbed node alone: Enter on the fold's summary, then on the button it
  // held, which was not there to press before. What was asked names the
  // person by when they joined, and its answer is said in the popover.
  await door.nth(1).press('Enter');
  const remove = pop.getByRole('button', { name: 'Remove Sam', exact: true });
  assert.equal(await remove.isVisible(), false, 'the button waits in its fold');
  await pop.locator('summary').press('Enter');
  await remove.press('Enter');
  await pop.getByRole('status').getByText('would not count that').waitFor();
  const removal = await page.evaluate(() => JSON.parse(sessionStorage.getItem('grouped-writes')));
  assert.deepEqual(removal.at(-1), {
    path: '/v1/removals',
    body: { group: ids[2], person: 'Sam', joined: { at: 1793404801 } },
  });
  assert.equal(await pop.evaluate((el) => el.contains(document.activeElement)), true);
  await page.keyboard.press('Escape');

  // Normal links, Back, and rereads retain the selected group. Up by the
  // breadcrumb's root, its own landmark on a group's page (grouped.js
  // `Trail`), as the navigation above holds a link of the same name.
  const crumb = page.getByRole('navigation', { name: 'Breadcrumb' });
  await crumb.getByRole('link', { name: 'All your groups', exact: true }).click();
  await page.locator(`.group-list a[href$="group=${ids[0]}"]`).click();
  await page.locator(`#group-${ids[0]}`).waitFor();
  await page.goBack();
  await page.goBack();
  await page.locator(`#group-${ids[2]}`).waitFor();
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  assert.equal(await page.locator(`#group-${ids[2]}`).isVisible(), true);

  await page.locator('.grouped-notice a').click();
  await page.locator('#home p.address').waitFor();
  assert.equal(await page.locator('#acts').isVisible(), true);
  assert.equal(await page.locator('#acts details').first().getAttribute('open'), '');
  assert.equal(
    await page
      .getByRole('button', { name: 'Open the new version', exact: true })
      .first()
      .isVisible(),
    true,
  );
  await shows('settings', { foot: true });
  assert.equal(
    await page.locator('#home p.address').textContent(),
    `Your home page, the same address each time svrngs starts: ${origin}/`,
  );
  for (const [view, names] of Object.entries({
    computer: ['lent'],
    settings: ['acts', 'network', 'lending'],
    share: ['lent'],
    open: ['open'],
    join: ['join'],
    make: ['make'],
  })) {
    await visit(`?view=${view}`);
    assert.deepEqual(await links(), ROOTS, `${view} has no Switch group, no tools row`);
    for (const name of names) {
      await page.locator(`#${name}`).waitFor();
      await drawn(`#${name}`, `${name} draws its controls`);
    }
    if (view === 'computer') {
      assert.equal(
        await page
          .locator('#network:visible, #acts:visible, #lending:visible, #share-source')
          .count(),
        0,
      );
      assert.equal(await page.locator('#lent a.share').getAttribute('href'), '/?view=share');
    }
    await shows(view, { foot: ['settings', 'computer'].includes(view) });
    assert.equal(await page.locator('#home > section[id^="group-"]:visible').count(), 0);
  }

  await page.locator('#make input[name="name"]').fill('New group');
  await page.locator('#make input[name="person"]').fill('Alex');
  await page.locator('#make button').click();
  await page.getByText('You made New group.', { exact: false }).waitFor();
  assert.equal(await nav.isVisible(), true);
  await visit('?view=join');
  await page.locator('#join input[name="link"]').fill('fixture');
  await page.locator('#join input[name="person"]').fill('Alex');
  await page.locator('#join button').click();
  await page.getByText('You’re in House', { exact: false }).waitFor();
  assert.equal(await nav.isVisible(), true);

  // The button's answer lands in Settings, beside the button, said once.
  await visit('?view=settings');
  await page.getByRole('button', { name: 'Check the connection', exact: true }).click();
  await page.waitForURL(`${origin}/?view=settings`);
  const answer = page.locator('#network [role="status"]');
  // Its answer is a state, in a badge (#25); case aside, as a badge is drawn
  // in capitals.
  await answer.getByText(/^(connected|reconnected|backup|not connected)/i).waitFor();
  assert.equal(
    await page
      .locator('#home > p')
      .getByText(/connection/)
      .count(),
    0,
    'not at the top',
  );
  await page.locator('#home p.address').waitFor();
  await shows('settings', { foot: true });
  await page.reload();
  await page.locator('#home p.address').waitFor();
  assert.equal(await answer.textContent(), '', 'said once');

  await visit('?view=computer&lend=library');
  const editor = page.locator('#lent .appearance');
  await editor.locator('summary').click();
  const display = editor.getByLabel('Display name for everyone');
  await display.fill('Archive');
  await editor.getByRole('button', { name: 'Star' }).click();
  const symbol = editor.locator('input[name=symbol]');
  assert.equal(await symbol.isVisible(), false);
  await editor.getByRole('button', { name: 'Custom icon' }).click();
  await symbol.fill('👩🏽‍🚀');
  await symbol.press('Enter');
  assert.equal(await display.inputValue(), '👩🏽‍🚀 Archive');
  assert.equal(await symbol.isVisible(), false);
  await editor.getByRole('button', { name: 'Music' }).click();
  assert.equal(await display.inputValue(), '♫ Archive');

  // An old bookmark of either layout opens the one page, and nothing links
  // to one.
  for (const old of ['?ui=b', '?ui=a']) {
    await visit(old);
    await page.locator('.group-list a').nth(2).waitFor();
    assert.equal(await page.locator('a[href*="ui="]').count(), 0);
  }

  await page.goto(`${origin}/#group-${ids[2]}`);
  await page.getByRole('heading', { name: 'Welcome to Welcome room', exact: true }).waitFor();
  assert.deepEqual(
    await page.locator('#home a').evaluateAll((all) => all.map((a) => a.getAttribute('href'))),
    [`/?group=${ids[2]}`, '/'],
  );
  await page.getByRole('link', { name: 'Continue to Welcome room', exact: true }).click();
  await page.locator(`#group-${ids[2]}`).waitFor();

  for (const view of ['constructor', '__proto__', 'not-a-view']) {
    await visit(`?view=${view}`);
    await page.getByText('This page is not available.', { exact: false }).waitFor();
    assert.equal(await page.locator('#lent').isVisible(), false);
  }
  await visit('?group=missing');
  await page.getByText('Group unavailable.', { exact: false }).waitFor();
  assert.equal(await page.locator('#home > section[id^="group-"]:visible').count(), 0);

  for (const mode of ['left', 'removed', 'lends-unread', 'empty']) {
    await page.evaluate((mode) => sessionStorage.setItem('grouped-mode', mode), mode);
    await page.goto(`${origin}/?group=${ids[2]}`);
    await page.reload();
    const expected = {
      left: 'Group unavailable.',
      removed: 'You are no longer in Welcome room.',
      'lends-unread': 'cannot read what Welcome room lends',
      empty: 'You’re in no group yet.',
    };
    await page.getByText(expected[mode], { exact: false }).waitFor();
    if (mode === 'left') {
      await page.getByRole('link', { name: 'All your groups', exact: true }).click();
      await page.getByRole('link', { name: 'Groups you left', exact: true }).click();
      await page.locator('#left').waitFor();
      assert.ok((await page.locator('#left').textContent()).includes('Welcome room'));
    }
  }
  await page.evaluate(() => sessionStorage.setItem('grouped-mode', 'unread'));
  await page.reload();
  await page.getByText('This computer cannot read your groups:', { exact: false }).waitFor();
  await page.evaluate(() => sessionStorage.removeItem('grouped-mode'));
  await visit('');
  await page.setViewportSize({ width: 390, height: 844 });
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
  await page.screenshot({
    path: `${args.artifacts ?? 'target'}/grouped-narrow.png`,
    fullPage: true,
  });
  await visit(`?group=${ids[2]}`);
  await page.locator(`#group-${ids[2]} .index`).waitFor();
  assert.equal(
    await page.evaluate(() => document.documentElement.scrollWidth > innerWidth),
    false,
    'workspace has no horizontal overflow',
  );
  await page.screenshot({
    path: `${args.artifacts ?? 'target'}/grouped-workspace.png`,
    fullPage: true,
  });
  assert.ok(!logs.some((line) => line.startsWith('pageerror:')), logs.join('\n'));
  console.log(
    JSON.stringify({
      navigation: true,
      controls,
    }),
  );
} catch (error) {
  console.error(`${error}\n${logs.join('\n')}`);
  process.exitCode = 1;
} finally {
  await close();
}
