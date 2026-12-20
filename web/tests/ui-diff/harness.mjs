// Serves the home page's own files statically; every read is a synthetic fixture, every write is swallowed.
//
//   SCALE=house|large node web/tests/ui-diff/harness.mjs <out dir> [width] [height]
//
// compare.mjs runs it once for each side. Ported from svrn-docs
// rings/current/home-density/harness.mjs.
import http from 'node:http';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

import { HANG_GUARD_MS } from '../timing.mjs';

// As web/tests/page.mjs `launch`: Playwright or its browser absent exits 3
// with the command that installs it, so a CI step fails, never skips.
const INSTALL = 'npm ci --prefix web && npx --prefix web playwright install chromium';
let chromium;
try {
  ({ chromium } = await import('playwright'));
} catch (e) {
  console.error(`Playwright is not installed: ${INSTALL}\n${e}`);
  process.exit(3);
}
// SVRNGS_ROOT: a tree to draw in place of the working one (compare.mjs gives a commit's).
const repo =
  process.env.SVRNGS_ROOT ??
  fileURLToPath(new URL('../../../', import.meta.url)).replace(/\/$/, '');
// Which side of compare.mjs this draws, and from which ref. Drawn alone, it
// is held to the after side's rule (route words, below).
const SIDE = process.env.UI_DIFF_SIDE ?? 'after';
const REF = process.env.UI_DIFF_REF ?? repo;
const SCALE = process.env.SCALE;
if (
  !['before', 'after'].includes(SIDE) ||
  !['house', 'large'].includes(SCALE) ||
  !process.argv[2]
) {
  console.error(
    `SCALE=house|large [UI_DIFF_SIDE=before|after] node web/tests/ui-diff/harness.mjs <out dir> [width] [height]\n(SCALE ${SCALE}, UI_DIFF_SIDE ${SIDE})`,
  );
  process.exit(2);
}
// What a route says, in the tree's own words, so each side shows the line
// its own node would send. A before side whose file lacks `anchor` predates
// those words: it is drawn with the line the study drew then, and says so.
// Any other miss is `pattern` gone stale, and nothing is drawn: a page
// beside words its node never sends would be a picture of nothing real.
async function words({ file, anchor, pattern, older }) {
  const text = await readFile(`${repo}/${file}`, 'utf8').catch(() => null);
  const found = text?.match(pattern)?.[1];
  if (found) return found;
  if (SIDE === 'before' && !anchor.test(text ?? '')) {
    const why = text === null ? 'is not in that tree' : `has no ${anchor}`;
    console.error(
      `before (${REF}): ${file} ${why}, so it predates these words: drawn with "${older}"`,
    );
    return older;
  }
  console.error(
    `${SIDE} (${REF}): ${file} does not match ${pattern}; harness.mjs reads the route's words with it, so it must follow the file`,
  );
  process.exit(1);
}
// What /v1/direct says of the setting (webrtc/direct.rs: OFF on main, NAMED
// on #25's branch).
const DIRECT = await words({
  file: 'crates/svrngs-node/src/webrtc/direct.rs',
  anchor: /const (?:NAMED|OFF): &str/,
  pattern: /const (?:NAMED|OFF): &str =\s*"([^"]+)"/,
  older: 'Phones on your WiFi connect directly',
});
// And what /v1/room says of a lend exposed at an address, in room.rs `Served::said`'s words.
const ROOM = (
  await words({
    file: 'crates/svrngs-node/src/room.rs',
    anchor: /Served::At\b/,
    pattern: /Served::At\(at\) => format!\("([^"]+)"\)/,
    older: 'Type http://{at}/ on a device on this WiFi.',
  })
).replace('{at}', '192.168.1.4:48719');
const home = `${repo}/crates/svrngs-node/src/home`;
const out = process.argv[2];
const width = +(process.argv[3] ?? 1280);
const height = +(process.argv[4] ?? 800);
await mkdir(out, { recursive: true });
const types = { js: 'text/javascript', css: 'text/css', html: 'text/html', svg: 'image/svg+xml' };
const server = http
  .createServer(async (req, res) => {
    const path = new URL(req.url, 'http://x').pathname;
    const file =
      path === '/'
        ? `${home}/index.html`
        : path.startsWith('/vendor/')
          ? `${repo}/web${path}`
          : path === '/favicon.svg'
            ? `${repo}/docs/brand/favicon.svg`
            : `${home}${path}`;
    try {
      const body = await readFile(file);
      res.writeHead(200, { 'content-type': types[file.split('.').pop()] ?? 'text/plain' });
      res.end(body);
    } catch {
      res.writeHead(404, { 'content-type': 'application/json' });
      res.end('{}');
    }
  })
  .listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const base = `http://localhost:${server.address().port}/`;
const browser = await chromium.launch().catch((e) => {
  console.error(`Chromium could not start: ${INSTALL}\n${e.message}`);
  process.exit(3);
});
const ctx = await browser.newContext({ viewport: { width, height } });
const logs = [];
const counts = {};
await ctx.addInitScript(
  ({ SCALE, DIRECT, ROOM }) => {
    // SCALE: 'house' is the study's fixture (3 groups; 8 people and 8 apps in the largest). 'large' is the
    // size the page must hold: 9 groups, 28 people and 40 apps in the largest, 12 things lent from here.
    const large = SCALE === 'large';
    const first = [
      'Alex',
      'Sam',
      'Kim',
      'Ana',
      'Bo',
      'Cy',
      'Di',
      'Eve',
      'Pat',
      'Raj',
      'Lu',
      'Mo',
      'Noor',
      'Ola',
      'Paz',
      'Quin',
      'Rae',
      'Sol',
      'Tam',
      'Uma',
      'Val',
      'Wen',
      'Xan',
      'Yul',
      'Zed',
      'Ari',
      'Bea',
      'Cal',
      'Dov',
      'Eli',
    ];
    const mk = (n) =>
      first.slice(0, n).map((person, i) => ({
        key: `person-${i}`,
        person_key: `person-${i}`,
        person,
        device: i % 4 === 3 ? 'phone' : 'computer',
        joined: i === 0 ? 'started' : { at: 1793404800 + i },
      }));
    const G = (
      large
        ? [
            ['Maple St house', 28, null],
            ['Film club', 12, 'Kim'],
            ['Family', 6, 'Sam'],
            ['Climbing gym crew', 19, 'Bo'],
            ['Book circle', 9, 'Ana'],
            ['Garden rota', 14, null],
            ['Work friends', 7, 'Di'],
            ['Sunday football', 22, 'Raj'],
            ['Neighbors on Elm', 11, 'Lu'],
          ]
        : [
            ['Maple St house', 8, null],
            ['Film club', 5, 'Kim'],
            ['Family', 3, 'Sam'],
          ]
    ).map(([name, n, maker], i) => ({
      id: String(i + 1)
        .repeat(64)
        .slice(0, 64),
      name,
      n,
      maker,
    }));
    const groups = G.map((g, i) => ({
      id: g.id,
      name: g.name,
      person: 'Alex',
      removed: false,
      left: false,
      keeps: i === 0,
      folders: [`/Users/alex/svrngs/${g.name}`],
      fallback: i === 1 ? 'fallback' : null,
      made: { name: g.name, maker: g.maker, since: 1793404800 },
      removals: [],
      visiting:
        i === 0
          ? [
              {
                id: 'visit',
                guest: 'Jo',
                host: 'Alex',
                host_key: 'person-0',
                until: 1893404800,
                yours: true,
              },
            ]
          : [],
    }));
    const shelf = [
      { name: 'Money', words: 'Who paid for what and who owes whom.' },
      { name: 'Events', words: 'Plan something together.' },
      { name: 'Doc', words: 'Write one page together.' },
    ];
    const L = (i, person, name, kind, extra = {}) => ({
      key: `person-${i}`,
      person,
      name,
      kind,
      origin: `http://${name}.localhost:1234`,
      limit: null,
      using: 0,
      ...extra,
    });
    const lends = {
      [G[0].id]: [
        L(0, 'Alex', 'money', 'Money', { group: G[0].id }),
        L(0, 'Alex', 'jellyfin', 'jellyfin', { limit: 4, using: 1 }),
        L(1, 'Sam', 'library', 'books', {
          limit: 2,
          reads: ['taste'],
          asks: 'May I read your taste?',
        }),
        L(1, 'Sam', 'minecraft', 'minecraft', { raw: 'tcp', limit: 8, using: 2 }),
        L(2, 'Kim', 'events', 'Events', { group: G[0].id }),
        L(2, 'Kim', 'home-assistant', 'home-assistant', { limit: 3 }),
        L(4, 'Bo', 'house-rules', 'Doc', { group: G[0].id }),
        L(5, 'Cy', 'played', 'echo', { raw: 'udp', limit: 3 }),
      ],
      [G[1].id]: [
        L(0, 'Alex', 'jellyfin', 'jellyfin', { limit: 4 }),
        L(2, 'Kim', 'movie-night', 'Movie night', { group: G[1].id }),
        L(1, 'Sam', 'requests', 'holyarrs', { limit: 2 }),
      ],
      [G[2].id]: [L(1, 'Sam', 'photos', 'immich', { limit: 2 })],
    };
    const hosted = [
      L(0, 'Alex', 'jellyfin', 'jellyfin', { limit: 4, using: 1 }),
      L(0, 'Alex', 'money', 'Money', { group: G[0].id }),
    ];
    if (large) {
      // Programs people really lend, on any port, a few by raw port, one at its limit.
      const kinds = [
        'immich',
        'navidrome',
        'paperless',
        'grafana',
        'vaultwarden',
        'gitea',
        'mealie',
        'audiobookshelf',
        'freshrss',
        'syncthing',
        'kiwix',
        'calibre',
        'pihole',
        'nextcloud',
        'wiki',
        'photoprism',
        'node-red',
        'octoprint',
        'frigate',
        'miniflux',
        'ollama-ui',
        'dev-5173',
        'factorio',
        'valheim',
        'terraria',
        'mumble',
        'linkding',
        'tandoor',
        'kanboard',
        'etherpad',
        'znc',
        'plex',
      ];
      kinds.forEach((kind, k) => {
        const i = 1 + (k % 14);
        const raw = ['factorio', 'valheim', 'terraria', 'mumble'].includes(kind)
          ? { raw: 'udp' }
          : {};
        lends[G[0].id].push(
          L(i, first[i], kind, kind, {
            limit: 2 + (k % 5),
            using: k % 7 === 0 ? 2 + (k % 5) : 0,
            ...raw,
          }),
        );
      });
      G.slice(3).forEach((g, j) => {
        lends[g.id] = kinds
          .slice(j * 3, j * 3 + 4 + j)
          .map((kind, k) => L(1 + k, first[1 + k], kind, kind, { limit: 3 }));
      });
      [
        'navidrome',
        'paperless',
        'grafana',
        'gitea',
        'mealie',
        'freshrss',
        'kiwix',
        'calibre',
        'wiki',
        'dev-5173',
      ].forEach((kind) => hosted.push(L(0, 'Alex', kind, kind, { limit: 3 })));
    }
    const json = (b) => Response.json(b);
    // What the page has asked and not yet been answered, so the harness
    // waits until the page has drawn what it asked for (`settled`), not for
    // a time. Each fetch counts, the fixture's and the files passed
    // through; `quiet` is the animation frames since one last started or
    // was in flight, which the harness sets to 0 before it waits. `groups`:
    // the page's read of its groups was answered, before which it can show
    // only index.html's "Reading your groups…".
    const asking = { asked: 0, inFlight: 0, quiet: 0, groups: false };
    window.uiDiffAsking = asking;
    let seen = 0;
    const frame = () => {
      asking.quiet = asking.inFlight || asking.asked !== seen ? 0 : asking.quiet + 1;
      seen = asking.asked;
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
    const original = window.fetch;
    window.fetch = async (input, init) => {
      asking.asked++;
      asking.inFlight++;
      try {
        return await answer(input, init);
      } finally {
        asking.inFlight--;
        asking.groups ||= new URL(input.url ?? input, location.href).pathname === '/v1/groups';
      }
    };
    const answer = async (input, init) => {
      const url = new URL(String(input), location.href);
      const path = url.pathname;
      if (url.origin !== location.origin || /\.(js|css|svg)$/.test(path))
        return original(input, init);
      if (init?.method === 'POST') {
        if (path === '/link')
          return json({
            client: 'svrngs://join/fixturefixturefixturefixture',
            https: 'https://group.svrnme.sh/#fixturefixturefixturefixturefixture',
          });
        return json({});
      }
      if (path === '/v1/groups')
        return json({ groups: groups.map((g) => ({ ...g })), key: 'person-0' });
      if (path === '/v1/rail/people') {
        const g = G.find((g) => url.search.includes(g.id)) ?? G[0];
        return json({ people: mk(g.n) });
      }
      const lendsOf = (id) => ({
        lent: lends[id] ?? [],
        shelf,
        unanswered:
          id === G[0].id
            ? [
                { person: 'Ana', person_key: 'person-3' },
                ...(SCALE === 'large'
                  ? [
                      { person: 'Eve', person_key: 'person-7' },
                      { person: 'Wen', person_key: 'person-21' },
                    ]
                  : []),
              ]
            : [],
        unheard: [],
        refused: [],
        older: [],
        changed:
          id === G[0].id
            ? [{ group: id, app: 'Money', by: 'Kim', by_key: 'person-2', at: 1793404900 }]
            : [],
      });
      if (path === '/v1/lends') return json(lendsOf(url.searchParams.get('namespace')));
      // Today's page reads every group's lends in one ask (node `lends_each`), each by its id.
      if (path === '/v1/lends/each')
        return json(
          Object.fromEntries(
            url.searchParams
              .get('namespaces')
              .split(',')
              .map((id) => [id, lendsOf(id)]),
          ),
        );
      // One lend exposed to this WiFi, one with Play on, as a person who uses both has (room.rs `InRoom`, play.rs `Playing`).
      if (path === '/v1/room')
        return json([
          {
            person: 'Alex',
            key: 'person-0',
            name: 'jellyfin',
            served: { at: '192.168.1.4:48719' },
            said: ROOM,
          },
        ]);
      if (path === '/v1/play')
        return json([
          {
            person: 'Sam',
            key: 'person-1',
            name: 'minecraft',
            at: '127.0.0.1:25565',
            open: { is: 'at', words: null },
            said: 'Connect to 127.0.0.1:25565.',
          },
        ]);
      if (path === '/reaching') return json({ library: { said: 'yes', at: 1793404800 } });
      if (path === '/choices') return json({ choices: {} });
      // As home.rs `lent` answers: each part present, none of it in use.
      if (path === '/lent')
        return json({
          lent: hosted,
          signing: [],
          readers: {},
          headers: {},
          sharing: {},
          borrowing: {},
          usage: { since: 1793404800, lends: {} },
        });
      // One program svrngs runs, as /run lists it (home.rs `run_rows`).
      if (path === '/run')
        return json({
          rows: [
            {
              name: 'coder',
              port: 8101,
              text: 'Run by svrngs',
              presses: [['stop', 'Stop coder']],
            },
          ],
        });
      if (path === '/v1/direct') return json({ on: false, turns: true, said: DIRECT });
      if (path === '/update') return json({ state: 'current' });
      if (path === '/publication') return json(null);
      if (path === '/port') return json(null);
      if (['/group', '/asks', '/going'].includes(path)) return json([]);
      // GET /join is the links kept to borrow by (home.rs `asked`): none here.
      if (path === '/join') return json([]);
      if (path === '/running') return json({ running: [], named: [] });
      return json({});
    };
  },
  { SCALE, DIRECT, ROOM },
);
const page = await ctx.newPage();
page.on('pageerror', (e) => logs.push(`pageerror: ${e}`));
page.on('console', (m) => m.type() === 'error' && logs.push(m.text()));
// Settled: the page's groups are read, nothing it asked is unanswered, and
// nothing has started for two animation frames, so what the last answer
// drew is on the page. "Asked anything" was not enough: run 47749364845's
// before side measured Join at index.html's placeholder, 0 controls to 5. A page that never settles fails
// naming the view, after the hang guard (timing.mjs).
const settled = async (name) => {
  const began = Date.now();
  await page.evaluate(() => {
    if (window.uiDiffAsking) window.uiDiffAsking.quiet = 0;
  });
  await page
    .waitForFunction(() => window.uiDiffAsking?.groups && window.uiDiffAsking.quiet >= 2, null, {
      timeout: HANG_GUARD_MS,
      polling: 'raf',
    })
    .catch(async (e) => {
      const asking = await page.evaluate(() => JSON.stringify(window.uiDiffAsking ?? null));
      throw new Error(`${name}: the page never settled (asking ${asking}): ${e.message}`);
    });
  return Date.now() - began;
};
const measure = async (name) => {
  const began = Date.now();
  const settling = await settled(name);
  const m = await page.evaluate(() => {
    const vis = (e) => e.checkVisibility();
    const words = (t) => (t.trim().match(/\S+/g) ?? []).length;
    const fold = innerHeight;
    const all = [
      ...document.querySelectorAll('button, a[href], input:not([type=hidden]), select, summary'),
    ].filter(vis);
    const top = (e) => e.getBoundingClientRect().top + scrollY;
    const firstText = [
      ...document.querySelectorAll('h1,h2,h3,p,li,td,th,summary,label,button,a,small'),
    ].filter((e) => vis(e) && top(e) < fold);
    const seen = new Set();
    let w = 0;
    for (const e of firstText) {
      if ([...seen].some((s) => s.contains(e))) continue;
      seen.add(e);
      w += words(e.innerText);
    }
    return {
      px: document.documentElement.scrollHeight,
      screens: +(document.documentElement.scrollHeight / fold).toFixed(1),
      words: words(document.body.innerText),
      wordsFirstScreen: w,
      controls: all.length,
      controlsFirstScreen: all.filter((e) => top(e) < fold).length,
      buttons: all.filter((e) => e.tagName === 'BUTTON').length,
      links: all.filter((e) => e.tagName === 'A').length,
      inputs: all.filter((e) => e.tagName === 'INPUT' || e.tagName === 'SELECT').length,
      folds: all.filter((e) => e.tagName === 'SUMMARY').length,
      hscroll: document.documentElement.scrollWidth > innerWidth,
      outline: [...document.querySelectorAll('h1,h2,h3,summary')]
        .filter(vis)
        .map((e) => `${Math.round(top(e))}px ${e.tagName} ${e.innerText.trim().slice(0, 80)}`),
      text: document.body.innerText,
    };
  });
  await page.screenshot({ path: `${out}/${name}.png`, fullPage: true });
  // What assistive technology is given: the page's accessibility tree, and each control's accessible name with what describes it.
  const tree = await page
    .locator('body')
    .ariaSnapshot()
    .catch((e) => `could not read the accessibility tree: ${e.message}`);
  const named = await page.evaluate(() =>
    [...document.querySelectorAll('a[href], button, summary, input:not([type=hidden]), select')]
      .filter((e) => e.checkVisibility())
      .map((e) => {
        const text = (ids) =>
          (ids ?? '')
            .split(/\s+/)
            .filter(Boolean)
            .map((id) => document.getElementById(id)?.innerText.trim() ?? `(missing #${id})`)
            .join(' ');
        const label =
          e.getAttribute('aria-label') ||
          text(e.getAttribute('aria-labelledby')) ||
          e.labels?.[0]?.innerText?.trim() ||
          e.innerText.trim() ||
          e.getAttribute('title') ||
          '(no name)';
        const r = e.getBoundingClientRect();
        return {
          role:
            e.tagName === 'A'
              ? 'link'
              : e.tagName === 'SUMMARY'
                ? 'fold'
                : e.tagName === 'BUTTON'
                  ? 'button'
                  : 'field',
          name: label.replace(/\s+/g, ' '),
          described: text(e.getAttribute('aria-describedby')).replace(/\s+/g, ' '),
          small: r.width < 24 || r.height < 24,
        };
      }),
  );
  const dup = Object.entries(
    named.reduce(
      (n, c) => ({ ...n, [`${c.role} "${c.name}"`]: (n[`${c.role} "${c.name}"`] ?? 0) + 1 }),
      {},
    ),
  ).filter(([, n]) => n > 1);
  m.a11y = {
    sameName: dup.reduce((n, [, c]) => n + c, 0),
    unnamed: named.filter((c) => c.name === '(no name)').length,
    under24px: named.filter((c) => c.small).length,
    described: named.filter((c) => c.described).length,
  };
  await writeFile(
    `${out}/${name}.a11y.txt`,
    `Controls that share a role and a name (a screen reader's list cannot tell them apart):\n${dup.map(([k, n]) => `  ${n} x ${k}`).join('\n') || '  none'}\n\nEach control, in tab order: role, name, and what describes it\n${named.map((c) => `  ${c.role} "${c.name}"${c.described ? `\n      described by: ${c.described}` : ''}${c.small ? '   [under 24x24 px]' : ''}`).join('\n')}\n\nThe accessibility tree\n${tree}\n`,
  );
  const { text, ...rest } = m;
  counts[name] = rest;
  console.log(`\n===== ${name} =====\n${JSON.stringify(rest, null, 1)}\n--- text ---\n${text}`);
  // A reading, never a claim: how long the page took to settle, and the view in all.
  console.error(`${SIDE} ${name}: settled in ${settling} ms, ${Date.now() - began} ms in all`);
};
// Every visible fold opened, then those that opening showed, as the page
// draws them: four rounds as the study had, each settled before the next,
// ending early when a round finds none closed.
const openAll = async (name) => {
  for (let round = 0; round < 4; round++) {
    const opened = await page.evaluate(() => {
      const closed = [...document.querySelectorAll('details')].filter(
        (d) => !d.open && d.checkVisibility(),
      );
      for (const d of closed) d.open = true;
      return closed.length;
    });
    if (!opened) return;
    await settled(`${name}, round ${round + 1} of opening`);
  }
};
await page.goto(base);
await measure('1-overview');
let i = 0;
for (const id of ['1', '2', '3']) {
  i++;
  await page.goto(`${base}?group=${id.repeat(64)}`);
  await measure(`2-group${i}-closed`);
  await openAll(`2-group${i}-open`);
  await measure(`2-group${i}-open`);
}
await page.goto(`${base}?view=computer`);
await measure('3-computer-closed');
await openAll('3-computer-open');
await measure('3-computer-open');
for (const v of ['join', 'make', 'open']) {
  await page.goto(`${base}?view=${v}`);
  await measure(`4-${v}`);
}
await page.goto(`${base}?ui=a`);
await measure('5-layout-a');
console.log('\nLOGS', JSON.stringify(logs.slice(0, 20), null, 1));
await writeFile(`${out}/counts.json`, JSON.stringify(counts, null, 1));
await browser.close();
server.close();
