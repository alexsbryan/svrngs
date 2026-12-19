// What the pages step (crates/svrngs/tests/pages/) held of each page read
// again, with no browser. The home page over its twin (twin.mjs, harness
// 5), each route answered from a recording in the shape its writer makes,
// named beside it; the home page as a person has it, at `/`. The phone's page composed from its flows
// and drawn by them (`phone` below), each effect that leaves the page
// answered by the law. Each law names the pages test whose claim it holds.
// "No reload" is the twin's `went`, a reload, a form or a link followed
// kept there, and each home law asserts it empty; the phone's page loads
// again only at its edge, as the tab's lock is taken (enter.js:533-535) or
// its address changes (web/app.js:80-83), so each phone law asserts no
// effect opened it again (`again(at)`).
//
// A long timer, a visit's end or a screen's next read, waits on `clock()`
// below, not on the real one: held until a law lets it go, so a law says
// what was drawn before and after, in order (docs/CHECKS.md seam C).
//
// Plants, each watched failing in a product module, then put back: named
// in the commit that brought these laws.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { afterFrame, dueNow, given, ledger } from './owed.mjs';
import { open, shown, words } from './twin.mjs';

const HOME = new URL('../../../crates/svrngs-node/src/home/', import.meta.url);
const q = await import(new URL('question.js?v=__VERSION__', HOME).href);

const AT = 'http://svrngs.localhost:4000';
const [ADA, BO, CY] = ['a1', 'b2', 'c3'].map((k) => k.repeat(32));
// A person as /v1/rail/people lists them (rail.rs `standing_json`).
const row = (person, key, joined = { at: 1_791_000_000 }) => ({
  person,
  person_key: key,
  key,
  device: 'computer',
  joined,
});
// A lend as /v1/lends lists it (group.js `Lent`) and /lent too (home.rs
// `lent`), as home.test.mjs `lend` records it.
const lend = (name, more = {}) => ({
  key: ADA,
  name,
  kind: 'k',
  person: 'ada',
  group: null,
  origin: `http://${name}0lbl.localhost:4000/`,
  limit: 3,
  using: 0,
  groups: ['house'],
  reads: [],
  version: 9,
  ...more,
});
// A group as /v1/groups answers it (surface.rs `Held`).
const group = (more = {}) => ({
  id: 'house',
  name: 'house',
  person: 'ada',
  removed: false,
  removals: [],
  left: false,
  keeps: true,
  made: null,
  folders: [],
  waiting: [],
  visiting: [],
  fallback: null,
  ...more,
});
// What /v1/lends answers (group.js `Lends`, surface.rs `lends`).
const lends = (more = {}) => ({
  lent: [],
  unanswered: [],
  unheard: [],
  refused: [],
  older: [],
  shelf: [],
  changed: [],
  ...more,
});

// Ada's computer in house, lending `lent`, each answer replaced by `more`.
const ada = ({
  groups = [group()],
  people = [row('ada', ADA, 'started')],
  lent = [],
  ...more
} = {}) => ({
  'GET /v1/groups': { groups, key: ADA },
  ...Object.fromEntries(
    groups.flatMap((g) => [
      [`GET /v1/rail/people?namespace=${g.id}`, { people }],
      [`GET /v1/lends?namespace=${g.id}`, lends({ lent })],
      [`GET /publication?group=${g.id}`, { published: false }],
    ]),
  ),
  'GET /lent': { lent, signing: [], readers: {} },
  'GET /reaching': {},
  'GET /v1/room': [],
  'GET /v1/direct': { on: false, said: 'Direct connections are off for this WiFi.' },
  'GET /v1/play': [],
  'GET /update': { state: 'current' },
  ...more,
});

const home = (answers, path = '/') => open(`${AT}${path}`, answers);
// A lend's own page, where its settings are (grouped.js `lendShown`).
const own = (/** @type {string} */ name) => `/?view=computer&lend=${name}`;
// The trace lines that start with `start`, and where the first does.
const traced = (page, start) => page.lines().filter((line) => line.startsWith(start)).length;
const first = (page, start) => page.lines().findIndex((line) => line.startsWith(start));
// A refusal of the node's, as the door says one (door.rs `refuse`).
const refused = (status, error, kind) => ({ status, body: { error, kind } });

// A clock for the page's long timers, a visit's Stop waiting for its time
// (home/page/visit.js `wait`) or a screen's next read (on-screen.js
// `tick`): each of `ms` or more held until `run` lets it go, the shorter,
// a frame or Preact's effects (vendor/hooks.js, 35 ms), on the real one;
// `run(some)` lets go the oldest `some` alone.
// `restore` puts the real clock back.
const clock = (ms = 500) => {
  const real = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout };
  const held = new Map();
  globalThis.setTimeout = (run, wait = 0, ...args) => {
    if (wait < ms) return real.setTimeout(run, wait, ...args);
    const id = { wait };
    held.set(id, () => run(...args));
    return id;
  };
  globalThis.clearTimeout = (id) => (held.has(id) ? held.delete(id) : real.clearTimeout(id));
  return {
    held: () => [...held.keys()].map((id) => id.wait),
    run: (some = held.size) => {
      const due = [...held].slice(0, some);
      for (const [id] of due) held.delete(id);
      for (const [, run] of due) run();
    },
    restore: () => Object.assign(globalThis, real),
  };
};

// ---- What can act for you (pages/acts.rs) ----

// Ada's page, which reads kind `k`, and her shelf, which asks (acts.rs
// `ada`); her yes to her page using the shelf, as /choices?lend= answers
// it for her own lend (door/choices.rs `kept`: `{choices}`, each `Choice`
// with its `lends` always written, :61-82).
const page = lend('page', { reads: ['k'] });
const shelf = lend('shelf', { asks: 'the page reads the shelf' });
const AT_YES = 1_791_000_000;
const yes = { said: 'yes', at: AT_YES, lends: [] };
const using = (said) => ({ choices: { [q.label(page)]: { ...yes, said } } });
const uses = (at) =>
  at.text('#acts p').filter((p) => p.includes(' uses ') || p.includes(' was stopped using '));

// pages::acts::a_stop_on_what_apps_use_is_read_again_in_place: "What can act
// for you" says ada's page uses her shelf, with Stop; pressed, its stop is
// posted (home.rs `choose`), the groups and the section read again, and
// the line says the page was stopped using the shelf, with no reload
// (home.js@19b63b2b:221 reloaded).
test('a Stop on what apps use is read again in place, with no reload', async () => {
  const kept = { said: 'yes' };
  const stops = [];
  const answers = ada({
    lent: [page, shelf],
    [`GET /choices?lend=${q.label(shelf)}`]: () => using(kept.said),
    'POST /choices': (body) => {
      stops.push(body);
      kept.said = 'stop';
      return { app: body.app, choice: { ...yes, said: 'stop' } };
    },
  });
  const at = await home(answers);
  await at.press('#acts summary', 'Security');
  assert.deepEqual(uses(at), ['ada’s page (k) uses ada’s shelf (k). Stop']);
  const groups = at.asked.filter(([, path]) => path === '/v1/groups').length;
  await at.press('#acts p button', 'Stop');
  assert.deepEqual(stops, [{ lend: q.label(shelf), app: q.label(page), said: 'stop' }]);
  assert.deepEqual(uses(at), ['ada’s page (k) was stopped using ada’s shelf (k).']);
  assert.equal(at.asked.filter(([, path]) => path === '/v1/groups').length, groups + 1);
  assert.ok(first(at, 'ACTS: stopped') < first(at, 'HOME: again: '), at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// pages::acts::a_refused_stop_on_what_apps_use_is_said_beside_it: the
// Stop refused as the lender's door refuses a choice it cannot keep
// (door/choices.rs `keep`, :240-242, a 500 `fault`); ACTS traces it
// unstopped once, and the line with that Stop says why after it, with no
// reload (4b7160c0 kept it under "undefined undefined").
test('a refused Stop on what apps use is said beside it', async () => {
  const why = 'this could not be kept on the computer that lends it';
  const at = await home(
    ada({
      lent: [page, shelf],
      [`GET /choices?lend=${q.label(shelf)}`]: using('yes'),
      'POST /choices': refused(500, why, 'fault'),
    }),
  );
  await at.press('#acts summary', 'Security');
  await at.press('#acts p button', 'Stop');
  assert.equal(traced(at, 'ACTS: unstopped'), 1, at.lines().join('\n'));
  const [line] = uses(at);
  assert.ok(line.includes('Stop') && line.includes(why), line);
  assert.ok(line.indexOf('Stop') < line.indexOf(why), line);
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// pages::acts::a_yes_in_another_tab_is_shown_on_visible: the page open,
// ada's page said yes to nowhere; she says yes to it in another tab, and
// /reaching, read again as the page is shown again, answers it as the
// door keeps it (door/choices.rs `reachings`, a yes whose file named no
// lend read as `lends: []`, :61-75); "What can act for you" says her page
// opens nothing yet, with no reload (v1 read /reaching once a load).
test('a yes in another tab is shown when the page is shown again', async () => {
  const reaching = { said: {} };
  const at = await home(
    ada({
      lent: [page, shelf],
      'GET /reaching': () => reaching.said,
      [`GET /choices?lend=${q.label(shelf)}`]: { choices: {} },
    }),
  );
  await at.press('#acts summary', 'Security');
  const said = 'ada’s page (k) → nothing yet';
  assert.ok(!at.text('#acts').join().includes(said), at.text('#acts').join());
  reaching.said = { [q.label(page)]: yes };
  await at.shown();
  assert.ok(
    at.text('#acts p').some((p) => p.startsWith(said)),
    at.text('#acts p').join('\n'),
  );
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// ---- The index and "What you lend" (pages/index.rs) ----

// A node's answers that change as its writes land: `held` the state the
// routes read, each a function of it.
const changing = (held, routes) =>
  Object.fromEntries(
    Object.entries(routes).map(([key, answer]) => [key, (body) => answer(held, body)]),
  );

// pages::index::a_lend_from_what_runs_here_is_in_the_index_at_once:
// "Apps on this computer" looked at, saying nothing beside its button
// before or after, something unknown on a port, one line (home.rs
// `running`, each row `shown`, :632-638), named notes and said notes, its
// group ticked, and lent (home.rs `lend_one`, answered `shown` with its
// name); the row says so, and HOME's `again`, after LEND's `lent`, reads
// the groups and the list, so the index lists ada's notes and "What you
// lend" lists it too, with no reload (home.js@19b63b2b:247 redrew only
// "What you lend"). Its first press reviews it: the button is then Yes,
// lend it, never the review's own label, beside who can use it and when
// and, its terms letting apps send, one line that says so, the paths under
// Details with its group's own rows and who wrote them, so a readers: row
// kept is a row shown before the yes; the second posts its terms and token
// back. Lent, the row says to
// whom, and the lend's row under What you lend opens and takes the focus.
test('a lend from what runs here is in the index and in What you lend at once', async () => {
  const port = 21000;
  const shown = (kind, name) => ({ port, kind, name, signs: null, keeps: [], unknown: null });
  const notes = lend('notes', {
    kind: 'notes',
    limit: null,
    origin: 'http://notes0lbl.localhost:4000/',
  });
  const posted = [];
  const terms = '- notes readers: key x-notes-key\n';
  const at = await home({
    ...ada(),
    ...changing(
      { lent: [] },
      {
        'GET /v1/lends?namespace=house': (held) => lends({ lent: held.lent }),
        'GET /lent': (held) => ({ lent: held.lent, signing: [], readers: {} }),
        'GET /running': (held) => ({
          running: held.lent.length ? [] : [shown(null, null)],
          named: [],
        }),
        'POST /running': (_, body) => {
          posted.push(body);
          return {
            token: 'reviewed',
            terms,
            review: { promise: 'house can use it while it’s running.', button: 'Share this run' },
            details: {
              sends: ['/v1/embeddings'],
              keeps: ['/slots'],
              rows: ['readers: key x-notes-key'],
              by: ', as ben wrote in house’s programs/notes.txt',
            },
          };
        },
        'POST /running/confirm': (held, body) => {
          posted.push(body);
          held.lent = [notes];
          return shown('notes', 'notes');
        },
      },
    ),
  });
  // Before a look, what the button beside What you lend is for (the
  // operator, 2026-12-06); after one that found something, the lines say
  // it all: no words under it (#25).
  assert.deepEqual(at.text('#lent > header button'), ['Lend apps']);
  const hint = 'Click here to search your machine for apps you can share';
  assert.deepEqual(at.text('#running > p'), [hint]);
  await at.press('#lent > header button', 'Lend apps');
  assert.deepEqual(at.text('#running > p'), ['']);
  // What it found, one line, its form folded under it until she opens it.
  const row = `#running li`;
  assert.deepEqual(at.text(`${row} summary`), [`Something at localhost:${port}`]);
  assert.deepEqual(at.all(`${row} details[open]`), []);
  await at.type(`${row} input[name=name]`, 'notes');
  await at.type(`${row} input[name=kind]`, 'notes');
  // Who can open it is asked before the boxes that answer it. Planted,
  // watched failing: running-here.js without "Who can open ${kind}?".
  assert.ok(
    at.text(`${row} details > p`).some((p) => p.endsWith('Who can open it?')),
    at.text(`${row} details > p`).join('\n'),
  );
  await at.tick(`${row} input[type=checkbox]`);
  // GIVE_BUT_BOUNDED D: how many at a time and until when are chosen before the first press, the end a week out.
  assert.deepEqual(
    [at.all(`${row} input[name=many]`)[0].value, at.all(`${row} select[name=until]`)[0].value],
    ['', 'week'],
  );
  await at.type(`${row} input[name=many]`, '2');
  await at.press(`${row} button`, 'Lend it to house');
  assert.deepEqual(at.text(`${row} button`), ['Yes, lend it']);
  assert.deepEqual(at.text(`${row} [role=status]`), [
    'house can use it while it’s running. Apps your friends open can also send it requests, each after that friend says yes.',
  ]);
  assert.deepEqual(at.text(`${row} details details > *`), [
    'Details',
    'Apps can send requests to /v1/embeddings.',
    'Kept private: /slots.',
    'Your group’s terms, as ben wrote in house’s programs/notes.txt: readers: key x-notes-key.',
  ]);
  assert.equal(posted.length, 1);
  assert.deepEqual(at.text('#lent > p'), ['You lend nothing yet.']);
  await at.press(`${row} button`, 'Yes, lend it');
  const [{ ends }, yes] = posted;
  assert.ok(ends > Date.now() / 1000 + 6 * 86_400, `a week out: ${ends}`);
  assert.equal(yes.ends, ends, 'the yes posts the end the review read back');
  assert.deepEqual(posted, [
    {
      port,
      raw: null,
      name: 'notes',
      kind: 'notes',
      groups: ['house'],
      terms: null,
      pid: null,
      start: null,
      keeps: null,
      save: false,
      says: null,
      limit: 2,
      ends,
      allowances: [],
      requires: [],
      conditions: [],
    },
    {
      port,
      raw: null,
      name: 'notes',
      kind: 'notes',
      groups: ['house'],
      terms,
      pid: null,
      start: null,
      token: 'reviewed',
      keeps: null,
      save: false,
      says: null,
      limit: 2,
      ends,
      allowances: [],
      requires: [],
      conditions: [],
    },
  ]);
  assert.deepEqual(at.text(`${row} p.lit`), ['Lent to house.']);
  assert.deepEqual(at.text(row), ['Lent to house.']);
  // Its line's Change takes the focus, the way to its settings (lent-row.js
  // `Lent`). Compared by identity, said by words: the twin's elements are
  // circular.
  const [change] = at.all('#lent > ul > li > a');
  const focused = at.document.activeElement;
  assert.ok(focused === change, `the focus at its line’s Change, not ${words(focused)}`);
  assert.ok(at.text('#home .index').join().includes('your notes'), at.text('#home .index').join());
  assert.ok(
    at.text('#lent > ul > li')[0].startsWith('notes · Group house · 0 usingConfigure'),
    at.text('#lent > ul > li').join('\n'),
  );
  const lent = first(at, 'LEND: lent');
  assert.ok(lent >= 0 && lent < first(at, 'HOME: again: '), at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// A program found that svrngs's table knows by the name of what answers
// (home.rs `running`'s `named`) has its fields filled with that name, both
// left to change; one it doesn't know by name has them empty. Each line
// names what answers and its address, not its folder. A found row's one act
// is lending it: no link, nor a way to run it from there.
test('a program found that svrngs knows by name has its fields filled, and lending is its one act', async () => {
  const answer = (pid, program) => ({ pid, start: 7, program, folder: '/Users/ada/models' });
  const found = (port, program) => ({
    port,
    kind: null,
    name: null,
    signs: null,
    keeps: [],
    unknown: null,
    answer: answer(port, program),
  });
  const at = await home({
    ...ada(),
    'GET /running': {
      running: [found(21001, 'llama-server'), found(21002, 'python3')],
      named: ['kokoro', 'llama-server'],
    },
  });
  await at.press('#lent > header button', 'Lend apps');
  assert.deepEqual(at.text('#running li summary'), [
    'llama-server, at localhost:21001',
    'python3, at localhost:21002',
  ]);
  // Each row's fields, in its order: its name, then which program.
  const typed = (field) => at.all(`#running li input[name=${field}]`).map((input) => input.value);
  assert.deepEqual(typed('name'), ['llama-server', '']);
  assert.deepEqual(typed('kind'), ['llama-server', '']);
  assert.deepEqual(at.text('#running li a'), [], 'a found row links nowhere');
  assert.deepEqual(
    at.all('#running li button').map(words),
    ['Lend it', 'Lend it'],
    'lending is a found row’s one act',
  );
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// A lend shared only while its program runs (home.rs `lent`'s `sharing`,
// its port; plan/words.rs `shared_while`) offers, under its line, to have
// svrngs keep it running, read from /lent alone: first the line to put in
// front of the person's own command in the terminal they started it in,
// `svrngs keep <port> --`, with its Copy; then, for anyone who didn't,
// Keep it running. Pressed, it asks the command and folder, empty: nothing
// is read of the running copy, the command's example made of its kind and
// port; off a Mac, when it comes back, at login unless the person chooses
// boot. Then Start, posted with the lend's own name and port and that
// choice (home.rs `run_one`). What then answers is held, a job named for the lend (job.rs
// `of`), approved at once by the token /lent lists it with, asked only as
// the job svrngs keeps (`keep: true`, surface.rs `approve`), and the list
// read again shares it no longer only while it runs: one line says so, and
// the offer is gone.
test('a lend shared while it runs offers to keep it running, and Start carries it over', async () => {
  const port = 21000;
  const notes = lend('notes', { kind: 'llama-server' });
  const command = `llama-server --model m.gguf --host 127.0.0.1 --port ${port}`;
  const job = { unit: 'svrngs-keeper-notes.service', description: 'notes, kept by svrngs-keeper' };
  const posted = [];
  const at = await home(
    {
      ...ada({ lent: [notes] }),
      ...changing(
        { lent: [notes], sharing: { notes: port } },
        {
          'GET /lent': (held) => ({
            lent: held.lent,
            signing: [],
            readers: {},
            sharing: held.sharing,
          }),
          'POST /run': (held, body) => {
            posted.push(['/run', body]);
            held.lent = [{ ...notes, held: 'another', token: 'its job', answers: [job] }];
            return 'svrngs runs notes now. It comes back when this computer starts.';
          },
          'POST /v1/lends/notes/approve': (held, body) => {
            posted.push(['approve', body]);
            [held.lent, held.sharing] = [[notes], {}];
            return { name: 'notes', answers: [job] };
          },
        },
      ),
    },
    own('notes'),
  );
  const row = () => at.text('#lent')[0];
  const offer =
    'house can open it only while it’s running. If it starts again on its own, like an app you open, skip this. Otherwise svrngs can keep it running, even after a restart.';
  const terminal = ` Stop your copy. In the terminal you started it in, press Up to bring its command back and Ctrl+A to go to its start, paste this, and press Enter:svrngs keep ${port} -- Copy`;
  assert.deepEqual(at.text('#lent [role=group]'), [
    `${offer}${terminal}Didn’t start it in a terminal? Keep it running`,
  ]);
  assert.deepEqual(at.text('#lent [role=group] code'), [`svrngs keep ${port} --`]);
  // The offer is a group named by its lend, so its Copy and Keep it
  // running say which lend they keep. Planted, watched failing:
  // keep-running.js's `role="group"` with no aria-label.
  assert.deepEqual(
    at.all('#lent [role=group]').map((part) => part.attributes['aria-label']),
    ['notes'],
  );
  await at.press('#lent [role=group] button', 'Copy');
  assert.deepEqual(at.copied, [`svrngs keep ${port} -- `]);
  globalThis.navigator.platform = 'Linux x86_64';
  await at.press('#lent button', 'Keep it running');
  const inputs = () => at.all('#lent [role=group] input');
  assert.deepEqual(
    inputs().map((input) => [input.value, input.getAttribute('placeholder')]),
    [
      ['', `llama-server --port ${port}`],
      ['', null],
    ],
    'nothing is filled in',
  );
  await at.type('#lent [role=group] input[name=command]', command);
  await at.type('#lent [role=group] input[name=folder]', '/Users/ada/models');
  const boot = '#lent [role=group] select[name=boot]';
  assert.equal(at.all(boot)[0].value, '', 'at login unless she chooses');
  await at.type(boot, 'yes');
  assert.ok(row().includes('Quit the copy you started, then press Start.'), row());
  assert.deepEqual(posted, [], 'nothing started before Start');
  await at.press('#lent [role=group] button', 'Start');
  assert.deepEqual(posted, [
    ['/run', { name: 'notes', port, folder: '/Users/ada/models', command, boot: true }],
    ['approve', { token: 'its job', keep: true }],
  ]);
  assert.ok(
    row().endsWith('svrngs runs notes now. It comes back when this computer starts.'),
    row(),
  );
  assert.ok(!at.text('#lent button').includes('Keep it running'), row());
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// On a Mac what answers once svrngs's copy does is its processes, never a
// unit (uid.rs `shown`): asked to be approved the same way, by the token
// /lent lists and only as the job svrngs keeps, which there is the launch
// agent svrngs runs the lend under (job/mac.rs `kept`), so the list read
// again shares it no longer only while it runs. The person types the
// command and its folder; Start with one empty says so, a refusal, the
// person's own copy on the port (svrngs-keeper native_run.rs `run`), is
// said in one line, Start still there, and Start then says Starting… until
// the keeper answers.
test('Start with typed fields carries over a Mac job’s process', async () => {
  const port = 21000;
  const notes = lend('notes', { kind: 'notes' });
  const busy = `Port ${port} is in use by python3, the copy you started: stop it, then press Start.`;
  const process = { pid: 9, start: 3, program: 'python3', folder: '/srv/notes' };
  const posted = [];
  /** @type {(said: string) => void} */
  let answer = () => {};
  const at = await home(
    {
      ...ada({ lent: [notes] }),
      ...changing(
        { lent: [notes], sharing: { notes: port }, tries: 0 },
        {
          'GET /lent': (held) => ({
            lent: held.lent,
            signing: [],
            readers: {},
            sharing: held.sharing,
          }),
          'POST /run': (held, body) => {
            posted.push(body);
            if (held.tries++ === 0) return refused(400, busy, 'closed');
            held.lent = [{ ...notes, held: 'another', token: 'a process', answers: [process] }];
            return new Promise((resolve) => (answer = resolve));
          },
          'POST /v1/lends/notes/approve': (held, body) => {
            posted.push(body);
            [held.lent, held.sharing] = [[notes], {}];
            return { name: 'notes', answers: [process] };
          },
        },
      ),
    },
    own('notes'),
  );
  await at.press('#lent button', 'Keep it running');
  const labels = at.all('#lent [role=group] label').map(words);
  assert.deepEqual(labels, ['The command you started it with:', 'The folder you started it from:']);
  await at.press('#lent [role=group] button', 'Start');
  assert.deepEqual(at.text('#lent [role=status]'), ['Fill in both, then press Start.']);
  await at.type('#lent [role=group] input[name=command]', 'python3 -m http.server 21000');
  await at.type('#lent [role=group] input[name=folder]', '/srv/notes');
  await at.press('#lent [role=group] button', 'Start');
  assert.deepEqual(at.text('#lent [role=status]'), [busy]);
  // At rest with the keeper's answer held: the twin owes no answer a law holds.
  await at.press('#lent [role=group] button', 'Start');
  assert.deepEqual(at.text('#lent [role=status]'), ['Starting…']);
  answer('svrngs runs notes now. It comes back when you log in.');
  await at.settle();
  const body = {
    name: 'notes',
    port,
    folder: '/srv/notes',
    command: 'python3 -m http.server 21000',
    boot: false,
  };
  assert.deepEqual(posted, [body, body, { token: 'a process', keep: true }]);
  const row = at.text('#lent')[0];
  assert.ok(row.endsWith('svrngs runs notes now. It comes back when you log in.'), row);
  assert.ok(!at.text('#lent button').includes('Keep sharing it'), row);
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// Where what answers once svrngs's copy does is no job svrngs keeps, the
// approve route refuses what `keep: true` asks and approves nothing
// (surface.rs `approve`): the row says why and to press its one button,
// beside what answers, as any held lend's does: held as another program's,
// Share this program instead (question.js `approving`).
test('Start leaves the approve button to press where what answers is no job svrngs keeps', async () => {
  const port = 21000;
  const notes = lend('notes', { kind: 'notes' });
  const other = { unit: 'notes-by-hand.service' };
  const unkept =
    "svrngs doesn't run what answers on notes's port, so it wasn't approved. Check what answers there, then approve it.";
  const posted = [];
  const at = await home(
    {
      ...ada({ lent: [notes] }),
      ...changing(
        { lent: [notes], sharing: { notes: port } },
        {
          'GET /lent': (held) => ({
            lent: held.lent,
            signing: [],
            readers: {},
            sharing: held.sharing,
          }),
          'POST /run': (held) => {
            held.lent = [{ ...notes, held: 'another', token: 'another', answers: [other] }];
            return 'svrngs runs notes now.';
          },
          'POST /v1/lends/notes/approve': (_, body) => {
            posted.push(body);
            return refused(403, unkept, 'closed');
          },
        },
      ),
    },
    own('notes'),
  );
  await at.press('#lent button', 'Keep it running');
  await at.type('#lent [role=group] input[name=command]', 'notes --serve');
  await at.type('#lent [role=group] input[name=folder]', '/srv/notes');
  await at.press('#lent [role=group] button', 'Start');
  const row = at.text('#lent')[0];
  assert.deepEqual(posted, [{ token: 'another', keep: true }]);
  const said = `svrngs runs notes now. ${unkept} Press Share this program instead so they can open it.`;
  assert.ok(row.endsWith(said), row);
  assert.ok(row.includes('notes-by-hand'), `what answers is shown: ${row}`);
  assert.ok(at.text('#lent button').includes('Share this program instead'), row);
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// No offer where it can't be kept running, or is: a lend kept to a job's
// restarts, which /lent's `sharing` leaves out (plan/words.rs
// `shared_while`), on a Mac as on Linux once its copy is svrngs's; and
// nothing asked of svrngs's programs to say so, as /lent alone does.
test('a lend svrngs keeps offers nothing', async () => {
  const kept = lend('kept');
  const at = await home(
    {
      ...ada({ lent: [kept] }),
      'GET /lent': { lent: [kept], signing: [], readers: {}, sharing: {} },
    },
    own('kept'),
  );
  assert.equal(at.text('#lent > h1').length, 1);
  assert.ok(!at.text('#lent').join('\n').includes('Keep it running'), at.text('#lent').join('\n'));
  assert.deepEqual(at.text('#lent [role=group]'), []);
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// What /lent answers once a change lands (home.rs `change`: 204, no body,
// :497-500), the declaration as `lend::mutate` or `withdraw` leaves it.
const NONE = { status: 204, body: undefined };

// pages::index::three_changes_to_a_lend_are_read_again_in_place: ada lends
// shelf to one at once; she sets four, then everyone, then stops lending
// it; each change posted, CHANGE answered, and "What you lend" read again
// by LENDING through HOME's `again`, never a load of the page
// (home.js@19b63b2b:283 loaded it again after each). The stop opens This
// computer by that `again`, its address put in place, and says so once.
test('three changes to a lend are each read again in place', async () => {
  const posted = [];
  const answers = changing(
    { lent: [lend('shelf', { kind: 'books', limit: 1 })] },
    {
      'GET /lent': (held) => ({ lent: held.lent, signing: [], readers: {} }),
      'POST /lent': (held, { lend: name, to }) => {
        posted.push(to);
        held.lent =
          to === 'stop'
            ? []
            : held.lent.map((one) => (one.name === name ? { ...one, ...to } : one));
        return NONE;
      },
    },
  );
  const at = await home({ ...ada(), ...answers }, own('shelf'));
  // What its page is headed by, or, stopped, that it is not lent (the
  // twin's selectors take no comma).
  const listed = () => [...at.text('#lent > p.bad'), ...at.text('#lent > h1')];
  const said = [];
  const press = async (words) => {
    const read = traced(at, 'LENDING: answered');
    await at.press('#lent button', words);
    assert.equal(traced(at, 'LENDING: answered'), read + 1, `${words}: ${at.lines().join('\n')}`);
    said.push(listed()[0]);
  };
  await at.type('#lent input[type=number]', '4');
  await press('Let in this many');
  await press('Let everyone in');
  await press('Stop lending');
  assert.equal(said[0], 'shelf · Group house · 0 of 4 using');
  assert.equal(said[1], 'shelf · Group house · 0 using');
  assert.deepEqual(listed(), []);
  assert.equal(at.text('#home > p')[0], 'You stopped lending shelf.');
  assert.equal(traced(at, 'CHANGE: changed (stopped, This computer opened)'), 1);
  assert.equal(traced(at, 'HOME: unlent said, once, so the address is /?view=computer'), 1);
  assert.deepEqual(posted, [{ limit: 4 }, { limit: null }, 'stop']);
  assert.equal(traced(at, 'HOME: again: '), 3, at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[['replace', '/?view=computer']], []]);
});

// GIVE_BUT_BOUNDED C: a lend's page says it has no end, when it ends, or that it ended (the door's word, door/mine.rs
// `ended`), and one press adds an end, changes it, or lends it again; lending again starts everyone's amount again and
// its button says so. Each is posted as home.rs `change` takes it (`ends`) and read again in place. Planted, watched
// failing: the ended lend's press posting no restart.
test('a lend’s end is added, changed, and lent again once it ended, each read again in place', async () => {
  const posted = [];
  const set = [{ measure: 'http-body-out', per_person: 10e9, reset: 'explicit' }];
  const can = [{ measure: 'http-body-out', unit: 'GB', per: 1e9 }];
  const measured = { can, set, readings: [], conditions: [] };
  const answers = changing(
    { lent: [lend('shelf', { kind: 'books', measured })] },
    {
      'GET /lent': (held) => ({ lent: held.lent, signing: [], readers: {} }),
      'POST /lent': (held, { lend: name, to }) => {
        posted.push(to.ends);
        const ends = to.ends[0] ?? undefined;
        // Its door says it ended once its end is past: a minute on, here.
        const ended = posted.length === 2 ? true : undefined;
        held.lent = held.lent.map((one) => (one.name === name ? { ...one, ends, ended } : one));
        return NONE;
      },
    },
  );
  const at = await home({ ...ada(), ...answers }, own('shelf'));
  const said = () => at.text('#lent p').join('\n');
  const heading = () => at.text('#lent > h1')[0];
  const buttons = () => at.text('#lent button');
  assert.ok(said().includes('Lent until you stop it.'), said());
  assert.ok(!buttons().some((words) => words.startsWith('Lend again')), buttons().join());
  const week = Math.floor(Date.now() / 1000) + 7 * 86_400;
  await at.press('#lent button', 'Add an end');
  const [[first, again]] = posted;
  assert.ok(first >= week && first <= week + 60, `a week from now by default: ${first - week}`);
  assert.equal(again, false);
  assert.ok(said().includes(`Ends ${q.clock(first)}.`), said());
  assert.equal(heading(), `shelf · Group house · 0 of 3 using · ends ${q.clock(first)}`);
  await at.type('#lent select[name=ends]', 'tonight');
  await at.press('#lent button', 'Change the end');
  const tonight = new Date().setHours(24, 0, 0, 0) / 1000;
  assert.deepEqual(posted[1], [tonight, false]);
  // Ended, as its door says: marked on its line, nobody can open it, and lending again says what else it does.
  assert.equal(heading(), 'shelf · Ended · Group house');
  assert.deepEqual(at.text('#lent > h1 strong.bad'), ['Ended']);
  assert.ok(said().includes(`Ended ${q.clock(tonight)}. Nobody can open it.`), said());
  await at.type('#lent select[name=ends]', 'none');
  await at.press('#lent button', 'Lend again, and start everyone again');
  assert.deepEqual(posted[2], [null, true]);
  assert.ok(said().includes('Lent until you stop it.'), said());
  assert.equal(traced(at, 'HOME: again: '), 3, at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// A lend's row says whether it is for programs, a tick its lender changes
// (home.rs `change`, `for-programs`): ticked, it posts yes, "What you lend"
// is read again and the box stays ticked; unticked, it posts no. A port's
// own row has none, being Play's already. Planted, watched failing: the
// tick posting what it was, not what it is now.
test('a lend’s row ticks whether it is for programs, read again in place', async () => {
  const posted = [];
  const answers = changing(
    { lent: [lend('coder', { kind: 'llama-server' }), lend('game', { raw: 'udp' })] },
    {
      'GET /lent': (held) => ({ lent: held.lent, signing: [], readers: {} }),
      'POST /lent': (held, { lend: name, to }) => {
        posted.push(to);
        const on = to['for-programs'];
        held.lent = held.lent.map((one) =>
          one.name === name ? { ...one, for_programs: on } : one,
        );
        return NONE;
      },
    },
  );
  const BOX = '#lent label input';
  const boxes = (/** @type {any} */ page) =>
    page.all(BOX).filter((box) => words(box.parentNode).includes('For programs'));
  const game = await home({ ...ada(), ...answers }, own('game'));
  assert.equal(boxes(game).length, 0, 'the port’s lend has none');
  const at = await home({ ...ada(), ...answers }, own('coder'));
  const nth = () => at.all(BOX).indexOf(boxes(at)[0]);
  assert.equal(boxes(at).length, 1);
  await at.tick(BOX, nth());
  assert.equal(boxes(at)[0].checked, true, 'ticked, read again');
  await at.tick(BOX, nth());
  assert.deepEqual(posted, [{ 'for-programs': true }, { 'for-programs': false }]);
  assert.equal(traced(at, 'HOME: again: '), 2, at.lines().join('\n'));
});

// pages::index::the_secret_stays_shown_when_the_page_is_read_again: signing
// people in with svrngs turned on for shelf (home.rs `sign_in`, its fill
// :586-593), the secret is shown in the row; the page hidden and shown,
// "What you lend" read again (/lent's `signing` names shelf now, home.rs
// `lent` :424-426): the row says credentials are made and the app is still
// to set up, its button gone, and still shows the secret, which no
// request, link or trace line carries (SIGN_IN_WITH_SVRNGS §5).
test('the secret stays shown when the page is read again, and nothing carries it', async () => {
  const secret = 'S3CR3T-of-the-shelf-client';
  const answers = changing(
    { signing: [] },
    {
      'GET /lent': (held) => ({
        lent: [lend('shelf', { kind: 'books' })],
        signing: held.signing,
        readers: {},
      }),
      'POST /lent': (held, { to }) => {
        assert.equal(to, 'sign-in');
        held.signing = ['shelf'];
        return {
          issuer: 'http://svrngs.localhost:4000/oidc/shelf',
          client_id: 'shelf-client',
          client_secret: secret,
          deviations: 'It is plain http on this computer, not https.',
        };
      },
    },
  );
  const at = await home({ ...ada(), ...answers }, own('shelf'));
  await at.press('#lent button', 'Sign people in with svrngs');
  assert.equal(traced(at, 'CHANGE: signed'), 1, at.lines().join('\n'));
  assert.ok(at.text('#lent')[0].includes(secret), at.text('#lent')[0]);
  const read = traced(at, 'LENDING: answered');
  await at.shown();
  assert.equal(traced(at, 'LENDING: answered'), read + 1, at.lines().join('\n'));
  const [later] = at.text('#lent');
  assert.ok(later.includes('Sign-in credentials created; app setup still required.'), later);
  assert.ok(!later.includes('Sign people in with svrngs'), later);
  assert.ok(later.includes(secret), later);
  const links = at.all('a').map((a) => a.attributes.href);
  for (const carried of [at.asked, links, at.lines()])
    assert.ok(!JSON.stringify(carried).includes(secret), JSON.stringify(carried));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// The shelf as /v1/lends lists it (surface.rs `lends`, `shelf`: what
// shelf.txt offers, each `Shelved`), and Money, brought to house, as the
// group's own lend (group.js `Lent`, `group` its id).
const SHELVED = [
  { name: 'Money', words: 'who owes whom, and for what.' },
  { name: 'Events', words: 'the get-togethers people post.' },
];
const money = lend('house Money', {
  kind: 'Money',
  about: 'Who owes whom, and for what.',
  group: 'house',
  limit: null,
  origin: 'http://money0lbl.localhost:4000/',
});
// House's lends, Money in them once `held.brought`; /shelf answering each
// app brought as home.rs's /shelf does (folder.rs `bring`, `Brought`),
// `hold` holding its answer when given.
const shelved = (held, hold) =>
  changing(held, {
    'GET /v1/lends?namespace=house': (h) =>
      lends({ lent: h.brought ? [money] : [], shelf: SHELVED }),
    'POST /shelf': (h, body) => {
      h.posts.push(body);
      const answer = () => ((h.brought = true), body[1].map((app) => ({ app })));
      return hold ? hold.then(answer) : answer();
    },
  });

// pages::index::a_bring_is_in_the_home_s_index_with_no_reload: ada ticks
// Money and brings it; house's index lists Money, read again by HOME's
// `again`, with no reload (question.js@19b63b2b:207 redrew only the
// shelf).
test('a bring is in the home’s index, read again, with no reload', async () => {
  const held = { brought: false, posts: [] };
  const at = await home({ ...ada(), ...shelved(held) });
  assert.ok(!at.text('#home .index li').join().includes('Money'));
  await at.tick('#home label input');
  await at.press('#home button', 'Bring the ticked ones');
  assert.ok(
    at.text('#home .index li').some((tr) => tr.includes('Money “Who owes')),
    at.text('#home .index li').join('\n'),
  );
  assert.ok(first(at, 'SHELF: brought (') < first(at, 'HOME: again: '), at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// ---- The shelf (pages/shelf.rs) ----

// pages::shelf::the_home_page_s_bring_is_answered_beside_its_button: Money
// ticked, the button pressed twice at once, as a quick thumb does: held
// while it brings, given back once answered, the second press refused by
// SHELF, so /shelf is posted once; the answer the button's next sibling;
// then the group read again, HOME's `again` and the group's people read a
// second time (group-reading.js) after SHELF's `brought`, which says Money is already in house and offers it no more, with
// no reload (question.js@19b63b2b:207 replaced the words above the boxes).
test('the home page’s bring is answered beside its button, the button held while it brings', async () => {
  let give;
  const hold = new Promise((resolve) => (give = resolve));
  const held = { brought: false, posts: [] };
  const at = await home({ ...ada(), ...shelved(held, hold) });
  await at.tick('#home label input');
  const button = () =>
    at.all('#home button').find((b) => words(b).startsWith('Bring the ticked ones'));
  await Promise.all([1, 2].map(() => at.press('#home button', 'Bring the ticked ones')));
  const busy = ['disabled' in button().attributes];
  give();
  await at.settle();
  busy.push('disabled' in button().attributes);
  assert.deepEqual(busy, [true, false]);
  assert.equal(traced(at, 'SHELF: bring: idle -> bringing'), 1, at.lines().join('\n'));
  assert.equal(traced(at, 'SHELF: bring refused in bringing'), 1, at.lines().join('\n'));
  assert.deepEqual(held.posts, [['house', ['Money']]]);
  assert.equal(
    words(button().nextSibling ?? { textContent: '' }),
    'You brought Money to house: everyone in it can open it in a few seconds.',
  );
  const brought = first(at, 'SHELF: brought (');
  assert.ok(brought >= 0, at.lines().join('\n'));
  for (const again of ['HOME: again: ', 'HOME: answered (people 2)'])
    assert.ok(first(at, again) > brought, `${again}: ${at.lines().join('\n')}`);
  const shelf = at.text('#home section section').find((s) => s.startsWith('Bring things')) ?? '';
  assert.ok(shelf.includes('Money is already in house.'), shelf);
  assert.ok(!shelf.includes('Money: who owes'), shelf);
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// ---- A group joined while the page is open (pages/join.rs) ----

// pages::join::a_group_joined_by_the_running_svrngs_is_on_the_page_when_shown_again:
// ada's page open on house; her running svrngs joins Sam's Trip as Dee
// (as `svrngs join` asks it, /v1/joins), so /v1/groups answers Trip too
// (surface.rs `Held`); the page, hidden and shown again, reads its groups
// (HOME's `visible`) and draws Trip's section beside house's, with no
// reload. Planted at the time: a page that read its groups once drew
// house alone.
test('a group joined by the running svrngs is on the page when it is shown again', async () => {
  const trip = group({
    id: 'trip',
    name: 'Trip',
    person: 'Dee',
    keeps: false,
    made: { maker: 'Sam', since: 1_791_000_000 },
  });
  const held = { groups: [group()] };
  const answers = ada({ groups: [group(), trip] });
  answers['GET /v1/groups'] = () => ({ groups: held.groups, key: ADA });
  const at = await home(answers);
  const heads = () => at.text('#home section[data-colour] > h1');
  assert.ok(
    heads().some((h) => h.includes('house')),
    heads().join('\n'),
  );
  assert.ok(!heads().some((h) => h.includes('Trip')), heads().join('\n'));
  held.groups = [group(), trip];
  await at.shown();
  assert.equal(traced(at, 'HOME: visible:'), 1, at.lines().join('\n'));
  assert.ok(
    heads().some((h) => h.includes('house')),
    heads().join('\n'),
  );
  assert.ok(
    heads().some((h) => h.includes('Trip')),
    heads().join('\n'),
  );
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// upgrade::journey::a_friend_joins_by_the_line_and_the_page_left_open_shows_it:
// the same join made from a group's line pasted in the Terminal, the page
// left open behind it; its window in front again says a blur and a focus
// and no visibilitychange, and the page reads its groups once and draws
// Trip, with no reload. Planted: home.js listening for
// visibilitychange alone (as before ui/view.js `onBack`) drew house alone.
test('a group joined from the line is on the page when its window is in front again', async () => {
  const trip = group({ id: 'trip', name: 'Trip', person: 'Dee', keeps: false });
  const held = { groups: [group()] };
  const answers = ada({ groups: [group(), trip] });
  answers['GET /v1/groups'] = () => ({ groups: held.groups, key: ADA });
  const at = await home(answers);
  const heads = () => at.text('#home section[data-colour] > h1');
  assert.ok(!heads().some((h) => h.includes('Trip')), heads().join('\n'));
  held.groups = [group(), trip];
  await at.focused();
  assert.equal(traced(at, 'HOME: visible:'), 1, at.lines().join('\n'));
  assert.ok(
    heads().some((h) => h.includes('Trip')),
    heads().join('\n'),
  );
  await at.shown();
  assert.equal(traced(at, 'HOME: visible:'), 2, 'a tab shown again reads once more');
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// A person back from an app's tab: the page, in front again, reads house
// again, and while that read is out the door stays as it was last judged,
// ada lit and bo off, no window dark and reading "asking…" until it lands
// (the operator, 2026-12-03: coming back "always does this flashy
// reload"). Landed, bo answering now, both are lit.
test('the door keeps what it last judged while the page, in front again, reads again', async () => {
  const people = [row('ada', ADA, 'started'), row('bo', BO)];
  const off = { person: 'bo', person_key: BO, joined: { at: 1_791_000_000 } };
  const held = { lends: lends({ unanswered: [off] }) };
  const answers = ada({ people });
  answers['GET /v1/lends?namespace=house'] = () => held.lends;
  const at = await home(answers);
  const door = () => at.all('#home .door > li').map((li) => [li.className, shown(li)]);
  const judged = [
    ['on', 'you on now'],
    ['off', 'bo did not answer'],
  ];
  assert.deepEqual(door(), judged);
  let answer;
  held.lends = new Promise((resolve) => (answer = resolve));
  await at.focused();
  assert.equal(traced(at, 'HOME: visible:'), 1, at.lines().join('\n'));
  assert.deepEqual(door(), judged, 'the read out, the door is as it was');
  answer(lends());
  await at.settle();
  assert.deepEqual(door(), [
    ['on', 'you on now'],
    ['on', 'bo on now'],
  ]);
});

// pages::members::a_page_left_open_learns_a_lender_went_off: cy lit "on
// now", the page left open in view; cy's computer goes off, and with
// nothing done the page reads again by itself (ui/view.js `whileShown`)
// and draws cy "did not answer", as "Lit: answered just now" says. Hidden,
// its time come reads nothing. Planted: home.js with no `whileShown`, cy
// stays lit; `whileShown` reading while hidden, two reads where one is.
test('a page left open in view reads again by itself, and hidden reads nothing', async () => {
  const people = [row('ada', ADA, 'started'), row('cy', CY)];
  const held = { unanswered: [] };
  const answers = ada({ people });
  answers['GET /v1/lends?namespace=house'] = () => lends({ unanswered: held.unanswered });
  const at = await home(answers);
  const door = () => at.all('#home .door > li').map(shown);
  assert.ok(door().at(-1).startsWith('cy'), door().join('\n'));
  assert.ok(!door().at(-1).endsWith('did not answer'), door().join('\n'));
  held.unanswered = [{ person: 'cy', person_key: CY, joined: { at: 1_791_000_000 } }];
  await at.every();
  assert.equal(traced(at, 'HOME: visible:'), 1, at.lines().join('\n'));
  assert.ok(door().at(-1).endsWith('cy did not answer'), door().join('\n'));
  at.document.visibilityState = 'hidden';
  await at.every();
  assert.equal(traced(at, 'HOME: visible:'), 1, 'a hidden tab reads nothing');
  assert.equal(traced(at, 'VIEW: the tab is hidden'), 1, at.lines().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// What the people of every group lend is asked once a round (HOME's
// `begin`, surface.rs `lends_each`): ada in house, trip and camp, bo and cy
// in each, a person in three groups that share computers; the page opened,
// then shown again, asks the lends of all three once each round, never once
// a group, and each group's section draws its own answer: bo did not
// answer in house alone. Planted: a read of the lends for each group of the
// round, three a round.
test('a round asks what every group lends once, never once a group', async () => {
  const people = [row('ada', ADA, 'started'), row('bo', BO), row('cy', CY)];
  const groups = ['house', 'trip', 'camp'].map((id) => group({ id, name: id }));
  const answers = ada({ groups, people });
  const bo = { person: 'bo', person_key: BO, joined: { at: 1_791_000_000 } };
  answers['GET /v1/lends?namespace=house'] = lends({ unanswered: [bo] });
  const at = await home(answers);
  const asked = () =>
    at.asked.map(([, path]) => path).filter((path) => path.startsWith('/v1/lends'));
  assert.deepEqual(asked(), ['/v1/lends/each?namespaces=house,trip,camp']);
  const off = (id) => at.all(`#group-${id} .door > li.off`).map(shown);
  assert.deepEqual([off('house'), off('trip'), off('camp')], [['bo did not answer'], [], []]);
  await at.shown();
  assert.equal(asked().length, 2, asked().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// Coming back to the page while a group's read is out starts no round
// (HOME's `visible` while `sections` is `reading`), so alt-tabbing stacks
// no reads: house's lends held unanswered, the window brought to the front
// and the tab shown again, and the groups and the lends are asked no more;
// once answered, coming back reads again. Planted: the guard removed, two
// more reads of the groups and of the lends while the first is out.
test('coming back while a group is read starts no new round', async () => {
  const gives = [];
  const answers = ada();
  answers['GET /v1/lends?namespace=house'] = () =>
    new Promise((give) => gives.push(() => give(lends())));
  const at = await home(answers);
  const asked = (start) => at.asked.filter(([, path]) => path.startsWith(start)).length;
  assert.deepEqual([asked('/v1/groups'), asked('/v1/lends')], [1, 1]);
  await at.focused();
  await at.shown();
  assert.equal(traced(at, 'HOME: visible refused'), 2, at.lines().join('\n'));
  assert.deepEqual([asked('/v1/groups'), asked('/v1/lends')], [1, 1]);
  gives.splice(0).forEach((give) => give());
  await at.settle();
  await at.focused();
  assert.deepEqual([asked('/v1/groups'), asked('/v1/lends')], [2, 2]);
  gives.splice(0).forEach((give) => give());
  await at.settle();
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// ---- The door, visits and the screen (pages/members.rs) ----

// pages::members::a_guest_s_stop_ends_the_visit_with_no_reload: Sam is
// ada's guest for an hour, listed under "Who you have over" with Stop
// (/v1/groups' `visiting`, rail.rs `visiting`, :185-193); Stop posts the
// visit's id (home.rs `stop`, answered as rail.rs `append_act` answers,
// its `ts_unix` a second on, :250-257); VISITS waits for that time, and
// only then has HOME read the groups again, which list Sam nowhere, with
// no reload (home.js@19b63b2b:163 reloaded).
test('a guest’s Stop waits for its time, then the groups are read again and the guest is gone', async () => {
  const time = clock();
  try {
    // Its Stop's time a second past the next whole second, so its wait is
    // one at least, whenever in a second the law runs.
    const now = Math.ceil(Date.now() / 1000);
    const visit = {
      id: 'v1',
      guest: 'Sam',
      host: 'ada',
      host_key: ADA,
      until: now + 3600,
      yours: true,
    };
    const held = { visiting: [visit] };
    const stops = [];
    const answers = ada();
    answers['GET /v1/groups'] = () => ({ groups: [group({ visiting: held.visiting })], key: ADA });
    answers['POST /visits'] = (body) => {
      stops.push(body);
      held.visiting = [];
      return { id: 'stop1', seq: 2, actor: ADA, ts_unix: now + 1, namespace: 'house', op: {} };
    };
    const at = await home(answers);
    const [listed] = at.text('#home .yours li');
    assert.ok(listed.startsWith('Sam, until ') && listed.endsWith('Stop Sam’s visit'), listed);
    assert.equal(at.text('#home .yours li').length, 1);
    const reads = at.asked.filter(([, path]) => path === '/v1/groups').length;
    await at.press('#home .yours button', 'Stop Sam’s visit');
    assert.deepEqual(stops, [['house', 'v1']]);
    assert.equal(time.held().length, 1, 'the Stop waits for its time');
    assert.equal(traced(at, 'VISITS: waited'), 0);
    assert.equal(at.asked.filter(([, path]) => path === '/v1/groups').length, reads);
    time.run();
    await at.settle();
    assert.equal(traced(at, 'VISITS: waited'), 1, at.lines().join('\n'));
    assert.equal(at.asked.filter(([, path]) => path === '/v1/groups').length, reads + 1);
    assert.deepEqual([...at.text('#home .yours li'), ...at.text('#home .visiting li')], []);
    assert.deepEqual([at.went, at.unanswered], [[], []]);
  } finally {
    time.restore();
  }
});

// pages::members::the_door_is_judged_again_when_shown_again: cy in ada's
// house, lit "on now", bo drawn off beside, bo's computer never
// answering (/v1/lends' `unanswered`, node.rs `Unlisted`); cy's computer
// goes off while the page is open; hidden and shown again, the page reads
// the group again and its door draws cy "did not answer", with no reload
// (v1 judged its door once).
test('the door is judged again when the page is shown again', async () => {
  const people = [row('ada', ADA, 'started'), row('bo', BO), row('cy', CY)];
  const off = (person, key) => ({ person, person_key: key, joined: { at: 1_791_000_000 } });
  const held = { unanswered: [off('bo', BO)] };
  const answers = ada({ people });
  answers['GET /v1/lends?namespace=house'] = () => lends({ unanswered: held.unanswered });
  const at = await home(answers);
  const door = () => at.all('#home .door > li').map(shown);
  assert.deepEqual(
    at.all('#home .door > li.off').map(shown),
    ['bo did not answer'],
    door().join('\n'),
  );
  assert.ok(
    at
      .all('#home .door > li.on')
      .map(shown)
      .some((li) => li.startsWith('cy')),
    door().join('\n'),
  );
  held.unanswered = [off('bo', BO), off('cy', CY)];
  await at.shown();
  assert.equal(traced(at, 'HOME: answered (lends 2)'), 1, at.lines().join('\n'));
  assert.ok(
    !at
      .all('#home .door > li.on')
      .map(shown)
      .some((li) => li.startsWith('cy')),
    door().join('\n'),
  );
  assert.ok(door().at(-1).endsWith('cy did not answer'), door().join('\n'));
  assert.deepEqual([at.went, at.unanswered], [[], []]);
});

// scenes::unheard::unheard::chromium: bo's computer
// has not heard of ada's yet, so what bo lends is "not listed yet"; with
// nothing done on the page, the group is asked again (group-reading.js `later`,
// held here on `clock`) until bo's has heard, and the line is gone, no
// read waiting after. The page shown again while one wait is held reads
// at once, and the older wait let go asks nothing; after the page's third
// read the wait is a minute. Planted: group-reading.js with no `later`,
// the line stays and nothing waits to ask again; `later` taken before
// `late`, the older wait reads and two waits are held; its wait always
// 5000, the fourth read's is not a minute.
test('a computer that has not heard of yours yet is asked again until it has', async () => {
  const time = clock();
  try {
    const people = [row('ada', ADA, 'started'), row('bo', BO)];
    const unheard = { person: 'bo', person_key: BO, joined: { at: 1_791_000_000 } };
    const held = { unheard: [unheard] };
    const answers = ada({ people });
    answers['GET /v1/lends?namespace=house'] = () => lends({ unheard: held.unheard });
    const at = await home(answers);
    const said = () => at.all('#home p').map(shown).join('\n');
    assert.match(said(), /bo’s computer has not heard of yours yet/);
    assert.deepEqual(time.held(), [5000], `asked again later: ${at.lines().join('\n')}`);
    await at.shown();
    assert.deepEqual(time.held(), [5000, 5000], 'the read on being shown has its own wait');
    time.run(1);
    await at.settle();
    assert.deepEqual(time.held(), [5000], 'the older wait asked nothing');
    time.run();
    await at.settle();
    assert.deepEqual(time.held(), [5000], 'the third read waits as the first');
    time.run();
    await at.settle();
    assert.deepEqual(time.held(), [60000], 'after three reads the next waits a minute');
    held.unheard = [];
    time.run();
    await at.settle();
    assert.doesNotMatch(said(), /has not heard of yours yet/);
    assert.deepEqual(time.held(), [], 'nothing is asked again once every computer has heard');
    assert.deepEqual([at.went, at.unanswered], [[], []]);
  } finally {
    time.restore();
  }
});

// pages::members::ten_screen_ticks_never_read_asking_again: house on a
// screen, `/?screen=house`; once its door is drawn, ada lit and bo off,
// the screen reads the group ten times more by itself (SCREEN's `tick`, a
// second after each read began, held here on `clock`), and while each
// tick's read is out, and once it lands, no window reads "asking…": each
// door is judged before it takes the last one's place
// (home.js@19b63b2b:299-301).
test('ten screen ticks never read asking again, each read out or landed', async () => {
  const time = clock();
  try {
    const people = [row('ada', ADA, 'started'), row('bo', BO)];
    const off = { person: 'bo', person_key: BO, joined: { at: 1_791_000_000 } };
    const gives = [];
    const answers = ada({ people });
    // Answered at once until the screen is first drawn, then held, each read.
    const held = { on: false };
    answers['GET /v1/lends?namespace=house'] = () =>
      held.on
        ? new Promise((give) => gives.push(() => give(lends({ unanswered: [off] }))))
        : lends({ unanswered: [off] });
    const at = await home(answers, '/?screen=house');
    assert.ok(
      at.all('#home .door > li.on').map(shown)[0].startsWith('ada'),
      at.text('#home').join(),
    );
    assert.deepEqual(at.all('#home .door > li.off').map(shown), ['bo did not answer']);
    const asking = [];
    held.on = true;
    for (let tick = 0; tick < 10; tick++) {
      assert.equal(time.held().length, 1, `tick ${tick}: the next read waits on the clock`);
      time.run();
      // At rest with the tick's read out: its answer is held, so not owed.
      await at.settle();
      assert.equal(gives.length, 1, `tick ${tick}: its read is out`);
      asking.push(at.text('#home').join().includes('asking…'));
      gives.shift()();
      await at.settle();
      asking.push(at.text('#home').join().includes('asking…'));
    }
    assert.equal(traced(at, 'SCREEN: tick'), 10, at.lines().join('\n'));
    assert.deepEqual(asking, Array(20).fill(false));
    assert.deepEqual([at.went, at.unanswered], [[], []]);
  } finally {
    time.restore();
  }
});

// ---- The phone's page (pages/*.rs, WebKit) ----

// PAGE composed from the flows as web/app.js composes it (:45-58), its
// machine ui/machine.js's, so each step is traced as the browser traces it;
// its io the flows' own `send` and, for each effect that leaves the page
// (the wasm, the store, the clock), the law's answer (`answers`), or none,
// held. Its places drawn as Page draws them (page.js:369-371), each
// component called, but those that hold hooks: Ends and AskWhenRead, which
// draw nothing and send from an effect, rendered by Preact for real into a
// parent of their own; the shelf, ui/shelf.js `drawn` over a SHELF kept
// here as `Shelf` keeps its own (ui/shelf.js:201-210), its `bring` the
// law's, as dial.js `through` would answer it; and "What can act for you" and
// a Copy, which no law here reads.
const PHONE = ['enter', 'computer', 'join', 'ask', 'index', 'door', 'shelf'];
const parts = (await import('../../page/page.js?v=__VERSION__')).compose(
  Object.fromEntries(
    await Promise.all(
      [...PHONE, 'visit', 'among', 'acts', 'uses'].map(async (f) => [
        f,
        await import(`../../page/${f}.js?v=__VERSION__`),
      ]),
    ),
  ),
);
const UI = '../../../crates/svrngs-node/src/home/ui/';
const { machine } = await import(`${UI}machine.js?v=__VERSION__`);
const { html, render } = await import(`${UI}view.js?v=__VERSION__`);
// The Preact ui/view.js draws with, served beside it (layout.mjs).
const { options } = await import('../../vendor/preact.js?v=__VERSION__');
const { SHELF, Shelf, drawn } = await import(`${UI}shelf.js?v=__VERSION__`);
const { Copy } = await import(`${UI}copy.js?v=__VERSION__`);
const { Ends } = await import('../../page/ends.js?v=__VERSION__');
const { AskWhenRead } = await import('../../page/ask-when-read.js?v=__VERSION__');
const { WhatActsAsYou } = await import('../../page/what-acts-as-you.js?v=__VERSION__');
// ui/shelf.js's first state (:181).
const SHELF_FIRST = { at: { bring: 'idle' }, ticked: [], brought: [], open: false, said: '' };

// A drawing as plain nodes, `{ tag, props, kids }`, words as strings.
const tree = (v, hooked) => {
  if (v == null || typeof v === 'boolean') return [];
  if (Array.isArray(v)) return v.flatMap((one) => tree(one, hooked));
  if (typeof v !== 'object') return [String(v)];
  if (typeof v.type === 'function')
    return hooked.has(v.type) ? hooked.get(v.type)(v.props) : tree(v.type(v.props), hooked);
  return [{ tag: v.type, props: v.props, kids: tree(v.props.children, hooked) }];
};
const said = (node) => (typeof node === 'string' ? node : node.kids.map(said).join(''));
const spaced = (node) => said(node).replace(/\s+/g, ' ').trim();
// Each node under `nodes` that `holds`, in the order a reader meets them.
const among = (nodes, holds) =>
  nodes.flatMap((node) =>
    typeof node === 'string' ? [] : [...(holds(node) ? [node] : []), ...among(node.kids, holds)],
  );
const byId = (nodes, id) => among(nodes, (node) => node.props.id === id)[0];
const NOT_REAL = { preventDefault() {}, currentTarget: {} };

/**
 * The phone's page from `state`, each effect run answered by `answers`
 * (by its `run`, a function of the effect answering a message or a
 * promise of one), and the shelf's bring by `answers.bring`.
 */
function phone(state, answers = {}) {
  const lines = [];
  globalThis.__trace = (line) => lines.push(line);
  const ran = [];
  // What this stand-in owes the page, each by name (owed.mjs): an answer
  // the law gives, a step not yet drawn, the effects Preact runs after a
  // frame, a timer due now.
  const { owe, settle } = ledger();
  dueNow(owe);
  const frame = {};
  afterFrame(frame, owe);
  const answering = (run, ask) => given(owe, `an answer to ${run}`, ask);
  const io = Object.fromEntries(
    Object.keys(parts.io).map((run) => [
      run,
      (effect) => {
        if (run === 'send') return effect.m;
        ran.push(effect);
        return answers[run] ? answering(run, () => answers[run](effect)) : new Promise(() => {});
      },
    ]),
  );
  const page = machine('PAGE', { states: parts.states, step: parts.step, io }, state);
  // Page draws on each step (page.js `useStore`): a step is owed a drawing
  // until drawn, the first state too.
  const DRAWING = 'a drawing of the page as it stands';
  let undrawn = owe(DRAWING);
  const stepped = () => (undrawn ??= owe(DRAWING));
  page.subscribe(stepped);
  const parents = new Map();
  const real = (Component) => (props) => {
    if (!parents.has(Component)) parents.set(Component, { nodeType: 1, childNodes: [] });
    // Its effects owed to this phone, the one drawing now.
    Object.assign(options, frame);
    render(html`<${Component} ...${props} />`, parents.get(Component));
    return [];
  };
  let shelf;
  const hooked = new Map([
    [Ends, real(Ends)],
    [AskWhenRead, real(AskWhenRead)],
    [WhatActsAsYou, () => []],
    [Copy, ({ words }) => [words.copy]],
    [
      Shelf,
      (props) => {
        if (!shelf) {
          const bring = answers.bring
            ? (...asked) => answering('bring', () => answers.bring(...asked))
            : () => new Promise(() => {});
          shelf = machine('SHELF', SHELF(bring, props.after), SHELF_FIRST);
          shelf.subscribe(stepped);
        }
        return tree(drawn(shelf.get(), shelf.dispatch, props), hooked);
      },
    ],
  ]);
  const draw = () => {
    undrawn?.();
    undrawn = null;
    return tree(
      parts.places.map((Place) => html`<${Place} s=${page.get()} send=${page.dispatch} />`),
      hooked,
    );
  };
  const at = {
    page,
    ran,
    lines: () => [...lines],
    draw,
    heading: () => parts.heading(page.get()),
    // The page come to rest: after a hop, and a drawing of any step not
    // yet drawn, this stand-in owes it nothing. An answer the law holds
    // is the law's to give, and what waits on the clock the law's to wait
    // for (visit.js `over`, ends.js `Ends`).
    settle: async () => (await settle(() => undrawn && draw()), at),
    send: (message) => (page.dispatch(message), at.settle()),
    // A button pressed by the words it holds, as a browser runs its onClick.
    press: (words) => {
      const [button] = among(draw(), (n) => n.tag === 'button' && spaced(n).includes(words));
      if (!button?.props.onClick) throw new Error(`nothing to press: ${words}`);
      button.props.onClick(NOT_REAL);
      return at.settle();
    },
    // A form sent, as its button sends it.
    submit: (id) => (byId(draw(), id).props.onSubmit(NOT_REAL), at.settle()),
    type: (id, value) => (
      byId(draw(), id).props.onInput({ currentTarget: { value } }),
      at.settle()
    ),
  };
  return at.settle();
}

// The read's body (enter.test.mjs `body`) as a group's computer answers
// it (surface.rs `lends`, rail.rs `standing_json` and `visiting`).
const body = (more = {}) => ({
  version: 3,
  lent: [],
  unanswered: [],
  unheard: [],
  refused: [],
  older: [],
  removals: [],
  visiting: [],
  people: [row('ada', ADA, 'started'), row('bo', BO)],
  shelf: [],
  changed: [],
  ...more,
});
// Bo's phone in house, held, opened and read through ada's computer, as
// enter.test.mjs steps it, `wants` what its address asks (enter.js `hold`):
// the state its first read leaves.
const PHONE_HOUSE = { id: 'house', name: 'house', person: 'bo', token: 'TOKEN', addresses: [] };
const via = { key: ADA, person: 'ada', relay: null };
const readOnce = (b, lent = [], wants = null) => {
  const steps = [
    { type: 'hold', group: PHONE_HOUSE, wants },
    { type: 'held' },
    { type: 'opened', group: PHONE_HOUSE },
    { type: 'read', n: 1, ok: true, via, body: b, lent },
  ];
  return steps.reduce(
    (s, m) => {
      const r = parts.step(s, m);
      assert.equal(r.refused, undefined, `${m.type}: ${r.refused}`);
      return r.state;
    },
    parts.first({ fine: false }),
  );
};
// A lend as the phone's read gives it (enter.js `Lent`: the edge's
// readLends, its `label` the wasm's).
const lentHere = (name, more = {}) => ({
  key: ADA,
  name,
  kind: 'k',
  person: 'ada',
  group: null,
  relay: null,
  label: `${name}0lbl`,
  limit: 3,
  using: 0,
  reads: [],
  version: 9,
  ...more,
});
// A read as enter.js `readLends` answers it (:577-590).
const answered = (n, b, lent) => ({
  type: 'read',
  n,
  ok: true,
  via,
  body: b,
  lent,
  older: false,
  why: `200, at version ${b.version}, ${lent.length} lent`,
});
// The effects that would open the page again, a look at its address or a
// hold of its tab (enter.js `look`, `lock`): none, drawn again in place.
const again = (at) => at.ran.filter((effect) => ['look', 'lock'].includes(effect.run));
const rows = (nodes) => among(byId(nodes, 'lent')?.kids ?? [], (n) => n.tag === 'tr').map(spaced);

// ---- A guest's visit, on the phone (pages/members.rs) ----

// The visit ada's computer answers a guest's redeem, as visit.js `stay`
// makes it of the node's /visit answer (:148-165, the lends by name and
// kind, each its label the wasm's), until `until`.
const visited = (until) => ({
  type: 'redeemed',
  ended: false,
  why: `a guest of ada until ${until}, opening notes`,
  stay: {
    host: 'ada',
    until,
    lent: [
      {
        key: ADA,
        relay: null,
        name: 'notes',
        kind: 'k',
        person: 'ada',
        version: 9,
        label: 'notes0lbl',
      },
    ],
  },
});
// Sam at ada's guest's link, in a browser holding nothing (no visit kept,
// visit.js `recalling`), their name given once asked.
const guest = async (until, more = {}) => {
  const redeems = [];
  const at = await phone(parts.first({ fine: false }), {
    recall: () => ({ type: 'unkept', why: 'no visit is kept for this link' }),
    redeem: (effect) => (redeems.push(effect), visited(until)),
    ...more,
  });
  await at.send({ type: 'looked', fragment: 'visit=VISIT', kept: [], linked: true });
  const asking = at.heading();
  const asked = byId(at.draw(), 'join');
  await at.type('name', 'Sam');
  await at.submit('join');
  return { at, asking, asked, redeems };
};

// pages::members::a_guest_at_their_link_is_asked_their_name_once_and_is_in:
// "You’re invited over as a guest", the name asked in #join; given, the
// link is redeemed once, as Sam; "You’re ada’s guest until …", ada's notes
// listed for Sam to open, and the name asked no more.
test('a guest at their link is asked their name once, and is in, ada’s notes listed', async () => {
  const until = Math.floor(Date.now() / 1000) + 3600;
  const { at, asking, asked, redeems } = await guest(until);
  assert.deepEqual(asking, ['You’re invited over as a guest']);
  assert.equal(asked.props.hidden, false);
  assert.deepEqual(
    redeems.map(({ token, guest: name }) => [token, name]),
    [['VISIT', 'Sam']],
  );
  const [heading, tone] = at.heading();
  assert.ok(heading.startsWith('You’re ada’s guest until '), heading);
  assert.equal(tone, 'good');
  assert.deepEqual(rows(at.draw()), ['ada’s notes (k)']);
  assert.equal(byId(at.draw(), 'join').props.hidden, true, 'the name is asked no more');
  assert.deepEqual(again(at), []);
});

// pages::members::a_guest_s_visit_of_5_s_ends_while_shown: Sam in,
// ada's notes listed; the visit's end waited for (visit.js `over`, dial.js
// `when`), held until the law lets it come; come, "PAGE: ended" once, the
// heading says the visit has ended and nothing is listed, the page drawn
// again in place (web/app.js@19b63b2b:221-224 listed them until the link
// was opened again).
test('a guest’s visit ends while shown: said ended, nothing listed', async () => {
  const until = Math.floor(Date.now() / 1000) + 5;
  let end;
  const over = [];
  const { at } = await guest(until, {
    over: (effect) => (over.push(effect.until), new Promise((come) => (end = come))),
  });
  assert.deepEqual(rows(at.draw()), ['ada’s notes (k)']);
  assert.deepEqual(over, [until], 'the end waited for is the visit’s');
  assert.equal(traced(at, 'PAGE: ended'), 0);
  end({ type: 'ended', why: `the visit ended at ${until}` });
  await at.settle();
  assert.equal(traced(at, 'PAGE: ended'), 1, at.lines().join('\n'));
  const [heading, tone] = at.heading();
  assert.ok(heading.startsWith('Your visit as ada’s guest ended '), heading);
  assert.equal(tone, 'bad');
  assert.deepEqual(rows(at.draw()), []);
  assert.deepEqual(again(at), []);
});

// pages::members::a_visit_ended_while_open_drops_on_the_phone: Sam is
// ada's guest; bo's phone reads house and lists Sam visiting, and waits
// for the visit's end (ends.js `Ends`, door.js `end`, dial.js `when`),
// held until the law lets it come; come, the page reads the group again
// by itself, "PAGE: reread (a visit ended" once, and lists nobody (v1
// read the group once).
test('a visit that ends while the phone’s page is open drops from it', async () => {
  const until = Math.floor(Date.now() / 1000) + 20;
  const sam = { id: 'v1', guest: 'Sam', host: 'ada', host_key: ADA, until, yours: false };
  let end;
  const ends = [];
  const at = await phone(readOnce(body({ visiting: [sam] })), {
    end: (effect) => (ends.push(effect.until), new Promise((come) => (end = come))),
    read: ({ n }) => answered(n, body(), []),
  });
  const visiting = () =>
    among(at.draw(), (n) => n.tag === 'li' && n.kids.length && /guest, until/.test(said(n))).map(
      spaced,
    );
  const [line] = visiting();
  assert.ok(line.startsWith('Sam, ada’s guest, until '), line);
  assert.deepEqual(ends, [until], 'the end waited for is Sam’s');
  end({ type: 'reread', why: `a visit ended at ${until}` });
  await at.settle();
  assert.equal(traced(at, 'PAGE: reread (a visit ended'), 1, at.lines().join('\n'));
  assert.deepEqual(visiting(), []);
  assert.deepEqual(again(at), []);
});

// ---- The phone's index and shelf (pages/index.rs, shelf.rs) ----

// Money, brought to house, as the phone's read lists it: the group's own.
const moneyHere = lentHere('house Money', {
  kind: 'Money',
  group: 'house',
  label: 'money0lbl',
  limit: null,
});
// Bo's phone reading house with the shelf offered; /shelf, through ada's
// computer, answering each app brought (folder.rs `bring`), and the group
// read again listing Money, each held until `holds` gives it when given.
const bringing = async (holds = {}) => {
  const brings = [];
  const at = await phone(readOnce(body({ shelf: SHELVED })), {
    bring: (group, apps) => {
      brings.push([group.id, apps]);
      return (holds.bring ?? Promise.resolve()).then(() => apps.map((app) => ({ app })));
    },
    read: ({ n }) =>
      (holds.read ?? Promise.resolve()).then(() =>
        answered(n, body({ shelf: SHELVED }), [moneyHere]),
      ),
  });
  const shelf = () => byId(at.draw(), 'shelf');
  const [money] = among([shelf()], (n) => n.tag === 'input' && n.props.type === 'checkbox');
  money.props.onChange({ currentTarget: { checked: true } });
  await at.settle();
  return { at, brings, shelf };
};

// pages::index::a_bring_is_in_the_phone_s_index_with_no_reload: bo ticks
// Money and brings it; the shelf's `after` has the page read the group
// again (`reread`, shelf.js), and #lent > ul > lists Money, drawn again in place.
test('a bring is in the phone’s index, read again by the page', async () => {
  const { at } = await bringing();
  assert.deepEqual(rows(at.draw()), []);
  await at.press('Bring the ticked ones');
  assert.ok(rows(at.draw())[0]?.startsWith('Money'), rows(at.draw()).join('\n'));
  const brought = first(at, 'SHELF: brought (');
  assert.ok(brought >= 0 && first(at, 'PAGE: reread: ') > brought, at.lines().join('\n'));
  assert.deepEqual(again(at), []);
});

// pages::shelf::the_phone_s_bring_is_answered_beside_its_button: Money
// ticked, the button pressed twice at once while the bring is out: held,
// then given back; the second press refused by SHELF; one bring; the
// answer the button's next sibling; then the page reads the group again,
// which says Money is already in house and offers it no more
// (question.js@19b63b2b:207 replaced the words above the boxes).
test('the phone’s bring is answered beside its button, the button held while it brings', async () => {
  const [hold, give] = [{}, {}];
  for (const what of ['bring', 'read']) hold[what] = new Promise((go) => (give[what] = go));
  const { at, brings, shelf } = await bringing(hold);
  const button = (drawing = shelf()) =>
    among([drawing], (n) => n.tag === 'button' && spaced(n).startsWith('Bring the ticked ones'))[0];
  // Both on the button as drawn, before the page draws again, as a quick
  // thumb's two presses land.
  const pressed = button();
  pressed.props.onClick(NOT_REAL);
  pressed.props.onClick(NOT_REAL);
  await at.settle();
  const busy = [button().props.disabled];
  give.bring();
  await at.settle();
  // Answered, while the group's read again is out.
  const now = shelf();
  const answered = button(now);
  busy.push(answered.props.disabled);
  assert.deepEqual(busy, [true, false]);
  assert.equal(traced(at, 'SHELF: bring: idle -> bringing'), 1, at.lines().join('\n'));
  assert.equal(traced(at, 'SHELF: bring refused in bringing'), 1, at.lines().join('\n'));
  assert.deepEqual(brings, [['house', ['Money']]]);
  const [line] = among([now], (n) => n.kids.includes(answered));
  assert.equal(
    said(line.kids[line.kids.indexOf(answered) + 1] ?? '').trim(),
    'You brought Money to house: everyone in it can open it in a few seconds.',
  );
  give.read();
  await at.settle();
  const brought = first(at, 'SHELF: brought (');
  assert.ok(brought >= 0 && first(at, 'PAGE: reread: ') > brought, at.lines().join('\n'));
  assert.ok(spaced(shelf()).includes('Money is already in house.'), spaced(shelf()));
  assert.ok(!spaced(shelf()).includes('Money: who owes'), spaced(shelf()));
  assert.deepEqual(again(at), []);
});

// pages::index::a_lend_filled_while_shown_reads_full_now_on_coming_back:
// ada lends shelf to one at once; bo's phone lists it, open to him; cy
// opens it meanwhile, so ada's computer counts one using it (door/limit.rs
// `ask`; /lends' `using`, door.rs `offered`); the page hidden and shown
// again (web/app.js:77-79 `shown`) reads the group again, "PAGE: read"
// once more, and its line says "Full now.", drawn again in place.
test('a lend filled while shown reads Full now on coming back', async () => {
  const one = lentHere('shelf', { kind: 'books', limit: 1 });
  const at = await phone(readOnce(body(), [one]), {
    read: ({ n }) => answered(n, body(), [{ ...one, using: 1 }]),
  });
  const [shown] = rows(at.draw());
  assert.ok(shown.includes('shelf') && !shown.includes('Full now.'), shown);
  const reads = traced(at, 'PAGE: read');
  await at.send({ type: 'shown' });
  assert.equal(traced(at, 'PAGE: read'), reads + 1, at.lines().join('\n'));
  assert.ok(rows(at.draw())[0].includes('Full now.'), rows(at.draw()).join('\n'));
  assert.deepEqual(again(at), []);
});

// GIVE_BUT_BOUNDED A, on the phone: bo's line of ada's shelf says what bo has left of what ada gives each person,
// read again as the page is shown; used, it says whose it is to start again and offers a message for the chat.
test('a friend’s line says what they have left, and offers a message once it is used', async () => {
  const given = (left) => [{ unit: 'GB', per: 1e9, limit: 10e9, left }];
  const one = lentHere('shelf', { kind: 'books', given: given(6.2e9) });
  const at = await phone(readOnce(body(), [one]), {
    read: ({ n }) => answered(n, body(), [{ ...one, given: given(0) }]),
  });
  const [some] = rows(at.draw());
  assert.ok(some.includes('You have 6.2 of 10 GB left.'), some);
  assert.ok(!some.includes('Copy a message'), some);
  await at.send({ type: 'shown' });
  const [none] = rows(at.draw());
  const used = 'You’ve used the 10 GB ada gives each person. Copy a message to ada';
  assert.ok(none.includes(used), none);
  assert.deepEqual(again(at), []);
  // GIVE_BUT_BOUNDED C, on the phone: ended, by its door's word, the line says whose it was and offers the message.
  const over = { ...one, ends: 1_900_000_000, ended: true };
  const ended = await phone(readOnce(body(), [over]));
  const [line] = rows(ended.draw());
  const said = `ada lent it until ${q.clock(1_900_000_000)}. Copy a message to ada`;
  assert.ok(line.includes(said), line);
});

// A lend whose program is not running on its lender's computer is said so
// on its line, from /lends' `answering` (door.rs `answering`): "Not running
// now.", and nothing for one that answers or an svrngs that does not say.
test('a lend whose program is not running says so on its line', async () => {
  const down = lentHere('shelf', { kind: 'books', answering: false });
  const at = await phone(readOnce(body(), [down]));
  assert.ok(rows(at.draw())[0].includes('Not running now.'), rows(at.draw()).join('\n'));
  for (const answering of [true, undefined]) {
    const up = await phone(readOnce(body(), [lentHere('shelf', { kind: 'books', answering })]));
    assert.ok(!rows(up.draw())[0].includes('Not running'), rows(up.draw()).join('\n'));
  }
});

// A lend whose own page told someone 503 says what was seen and when on its
// line, from /lends' `unready` (door.rs `unready`), never a claim about
// now; one with no such time says nothing.
test('a lend whose page told someone it can’t serve yet says when on its line', async () => {
  const unset = lentHere('shelf', { kind: 'books', answering: true, unready: 1_700_000_000 });
  const at = await phone(readOnce(body(), [unset]));
  const [line] = rows(at.draw());
  assert.match(
    line,
    /Wasn’t ready when opened at \w+, \w+ \d+ at \d+:\d\d.*: open it to see why\./,
  );
  const up = await phone(readOnce(body(), [lentHere('shelf', { kind: 'books' })]));
  assert.ok(!rows(up.draw())[0].includes('ready'), rows(up.draw()).join('\n'));
});

// ---- The ask, on the phone (pages/acts.rs) ----

// pages::acts::a_refused_yes_keeps_the_ask_shown: bo's phone at
// `#ask=<shelf>&app=<page>&at=/` asks, once the group is read
// (AskWhenRead), whether ada's page may use her shelf; ada stops lending
// the shelf, and bo's Yes is refused at her computer's door, as uses.js
// `door` says a refused answer (:133-135); the heading says so with the
// ask still shown, so bo can say it again (web/app.js@19b63b2b:316 hid
// the form and left it so).
test('a refused yes is said in the heading, and the ask stays shown', async () => {
  const appLent = lentHere('page', { reads: ['k'] });
  const lendLent = lentHere('shelf', { asks: 'the page reads the shelf' });
  const answers = [];
  const wants = { ask: lendLent.label, app: appLent.label, at: '/' };
  const at = await phone(readOnce(body(), [appLent, lendLent], wants), {
    answer: (effect) => (
      answers.push([effect.l.label, effect.app]),
      { type: 'unsaid', said: 'ada’s computer did not keep your answer.', why: 'answered 404' }
    ),
  });
  const [asked, tone] = at.heading();
  assert.ok(asked.startsWith('Let '), asked);
  assert.equal(tone, 'good');
  assert.equal(byId(at.draw(), 'ask').props.hidden, false);
  await at.submit('ask');
  assert.deepEqual(answers, [[lendLent.label, appLent.label]]);
  assert.deepEqual(at.heading(), ['ada’s computer did not keep your answer.', 'bad']);
  assert.equal(byId(at.draw(), 'ask').props.hidden, false, 'the ask stays shown');
  assert.deepEqual(again(at), []);
});
