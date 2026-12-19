// The browser half of the home page on a group of 25
// (crates/svrngs-node/tests/browser/group_of_25.rs): one group's page,
// `/?group=<id>`, as a person now has it, opened at `args.at`.
// No event is sent to the page but where `go` says.
//
//   node web/tests/group-of-25.mjs '{"engine": "chromium", "at": "<url>",
//     "group": "<id>", "ready": "<file>", "go"?: true, "guard"?: <ms>,
//     "asleep"?: ["<name>", ...]}'
//
// The page is read (`shown`) once it has first drawn the group's door
// judged (no person's cell "asking…") from HOME's first answered read of
// the group's lends (page/group-reading.js), and the file `ready` written. Then:
//
// - with `go`, a line `go` on stdin is awaited, which the Rust half sends
//   once the record this computer reads holds a new member; the page is
//   read as it then stands (`still`), then shown again, hidden then
//   visible, as a person comes back to its tab (ui/view.js `onBack`), and
//   read once HOME has answered a newer read of the lends and is at rest
//   (`back`);
// - without, it is read once at rest (`rest`): HOME's last step, by its
//   trace (ui/machine.js `NAME: type (why): from -> to, running …`),
//   running nothing and leaving no region reading or waiting (HOME's
//   `sections`: a group's reads, and its `later`), so a page that reads
//   again by itself is read once it has stopped.
//
// Each reading: `cells`, each person's cell in the door (the name drawn,
// its class, `on` or `off`, and its words); `index`, the lines of the
// group's index outside its cells; `unheard`, whether those say a computer
// has not heard of this one (page/index.js UNLISTED); `outside`, every word
// of the group's section but those in its lists' cells, the door's and the
// index's; and `guard`, set only when the page did not reach what it was
// waited for within the hang guard, read anyway so the Rust half says what
// it showed; and `again`, how many times the page was shown again because
// it drew a computer not in `asleep` "did not answer": one slower than the
// page's read waits (node.rs ANSWER_WITHIN, 3 s) on a loaded host, read
// again so the Rust half judges what it answers, never the host's load
// (AGAIN times at most). It answers the readings, `lines` (window.__lines,
// every machine's trace) and `logs`.
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { launch } from './page.mjs';

const args = JSON.parse(process.argv[2]);
const guard = args.guard ?? 150_000;
const asleep = new Set(args.asleep ?? []);
const AGAIN = 3;
const { context, close } = await launch(args.engine);
const logs = [];
context.on('console', (m) => logs.push(`${m.type()}: ${m.text()}`));

// The door judged from more than `after` of HOME's answered reads of the
// lends; with `still`, HOME at rest too.
const drawn = ([id, after, still]) => {
  const section = document.getElementById(`group-${id}`);
  const cells = section ? [...section.querySelectorAll('ul.door > li')] : [];
  if (cells.length === 0 || cells.some((li) => li.textContent.includes('asking…'))) return false;
  const lines = (window.__lines ?? []).filter((l) => l.startsWith('HOME: '));
  const answered = lines.filter((l) => /^HOME: answered \(lends \d+\)/.test(l)).length;
  if (answered <= after) return false;
  if (!still) return true;
  const last = lines.filter((l) => !l.includes(' refused in ')).at(-1) ?? '';
  const step = last.match(/ -> ([^\s,]+)(, running .*)?$/);
  return Boolean(
    step && !step[2] && !step[1].split('/').some((r) => r.endsWith('reading') || r === 'waiting'),
  );
};
const answeredSoFar = (page) =>
  page.evaluate(
    () => (window.__lines ?? []).filter((l) => /^HOME: answered \(lends \d+\)/.test(l)).length,
  );

// The page as it stands, read whatever its state: a reading.
const read = (page) =>
  page.evaluate((id) => {
    const section = document.getElementById(`group-${id}`);
    if (!section) return { cells: [], index: [], unheard: false, outside: '' };
    const cells = [...section.querySelectorAll('ul.door > li')].map((li) => {
      const name = li.querySelector('strong')?.textContent ?? '';
      const dot = li.querySelector(':scope > span[title]');
      const words = dot?.title ?? li.querySelector(':scope > small')?.textContent ?? '';
      // A mark only counts if it is visible and the button names the same status.
      const label = li.querySelector(':scope > button')?.getAttribute('aria-label');
      const shown = dot ? dot.innerText === '●' && dot.getClientRects().length > 0 : true;
      return {
        name,
        drawn: li.className,
        words: shown && label === `${name}, ${words}` ? words : null,
      };
    });
    const index = [...section.querySelectorAll('.index > p')].map((p) => p.textContent);
    const unheard = index.some((p) => p.includes('not heard of yours'));
    const bare = section.cloneNode(true);
    bare.querySelectorAll('ul.door > li, .index li').forEach((li) => li.remove());
    const outside = bare.textContent.replace(/\s+/g, ' ').trim();
    return { cells, index, unheard, outside };
  }, args.group);

// Hidden, then visible, as a person comes back to its tab (ui/view.js
// `onBack`): the page reads again.
const showAgain = async (page) => {
  for (const state of ['hidden', 'visible']) {
    await page.evaluate((v) => {
      Object.defineProperty(document, 'visibilityState', { value: v, configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    }, state);
  }
};

// Read once `drawn` holds, or once the hang guard is spent, said so; shown
// again while an awake computer is drawn "did not answer", AGAIN at most.
const once = async (page, after, still) => {
  for (let again = 0; ; again += 1) {
    const why = await page
      .waitForFunction(drawn, [args.group, after, still], { timeout: guard })
      .then(() => null)
      .catch((e) => `not reached within ${guard} ms: ${e.message.split('\n')[0]}`);
    const seen = { ...(await read(page)), guard: why, again };
    const slow = seen.cells.some(
      (c) => c.drawn === 'off' && c.name !== 'you' && !asleep.has(c.name),
    );
    if (why || !slow || again === AGAIN) return seen;
    after = await answeredSoFar(page);
    await showAgain(page);
  }
};

try {
  const page = await context.newPage();
  page.on('pageerror', (e) => logs.push(`pageerror: ${e}`));
  const go =
    args.go &&
    new Promise((done) =>
      createInterface({ input: process.stdin }).on('line', (l) => l.includes('go') && done()),
    );
  await page.goto(args.at);
  const shown = await once(page, 0, false);
  writeFileSync(args.ready, '');
  const said = { shown, still: null, back: null, rest: null };
  if (go) {
    await go;
    said.still = await read(page);
    const before = await answeredSoFar(page);
    await showAgain(page);
    said.back = await once(page, before, true);
  } else said.rest = await once(page, 0, true);
  const lines = await page.evaluate(() => window.__lines ?? null);
  console.log(JSON.stringify({ ...said, lines, logs }));
} catch (e) {
  console.error(`the page did not finish: ${e}\n${logs.join('\n')}`);
  process.exitCode = 1;
} finally {
  process.stdin.destroy();
  await close();
}
