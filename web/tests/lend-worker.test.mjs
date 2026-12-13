// A lend's worker (web/lend.js) and its start page (web/open.js), with no
// browser: what the browser step's lend-worker tests held of their logic.
// Each is a page or a worker whose imports are a browser's, so their
// functions are cut from their text, as lost-answer.test.mjs and
// hand.test.mjs cut them, and run over stand-ins for what only a browser
// gives: a worker run, a page's load, the origin's store, a dial.
//
// - The hand-over, as Safari on an iPhone loses every key handed its worker
//   (browser/main.rs
//   `a_lend_worker_that_loses_every_key_handed_it_takes_the_holders_bytes_in_memory`):
//   open.js `start` → store.js `handOver` → lend.js's `message` and
//   `messageerror` listeners and `holdPass`, then the worker the browser
//   stopped (`holding`, `lent`, `unheldAt`), the start page again
//   (`handedKept`, `handedOn`), and the group's page signing to a new
//   holder (among.js `wanted`, hand.js `holderOf`). That a real WebKit
//   worker, stopped by closing the browser, comes back through its start
//   page with a real CryptoKey kept stays in
//   `a_lend_worker_that_reads_no_store_dials_with_the_pass_its_start_page_hands_it`.
// - A lent film's ranges and its lenders (`a_lent_film_comes_under_the_worker_which_reaches_each_lender_itself`):
//   `lent` → `proxied` → `headersFor`/`bounded` → a door's answer →
//   `served`. That a `<video>` plays, and its own ranges reach the door as
//   parts, is the playback step's (playback.rs).
// - A lend that answers only in gzip asked for gzip, and its page unpacked
//   (`a_phone_opens_a_lend_that_answers_only_in_gzip`, which keeps the
//   browser's DecompressionStream in WebKit's worker).
// - A lend's computer that did not answer shown as its person's window,
//   dark (`a_phone_is_shown_a_lend_s_computer_that_did_not_answer_as_its_window_dark`):
//   `away` filling away.html as built.
// - A socket opened again once its lender answers again
//   (`a_phone_s_socket_opens_again_once_its_lender_answers_again`):
//   `socket`/`switched` letting go of the dial a socket failed on.
// - What a lent page is told of the lends it reads (`told`, `toldOf`), of
//   `a_lent_page_is_told_the_lends_it_reads_and_opens_one_at_a_path`, which
//   keeps the navigation and its Back.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { register } from 'node:module';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { gzipSync } from 'node:zlib';
import { ed25519, framing, fromHex, holderMatches, signerFor } from '../authority.js?v=__VERSION__';
import { LEND_VERSION } from '../store.js?v=__VERSION__';
import { silent, unreached } from '../../crates/svrngs-node/src/home/question.js?v=__VERSION__';
import { wholePage } from '../../crates/svrngs-node/src/home/session.js?v=__VERSION__';

register('./pages/layout.mjs', import.meta.url);
const { takes: among } = await import('../page/among.js?v=__VERSION__');

const text = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const LEND = text('../lend.js');
// A start page's script is a module: `import.meta.url` names it, as `META`.
const OPEN = text('../open.js').replaceAll('import.meta.url', 'META');
const STORE = text('../store.js').replaceAll(/^export /gm, '');
const HAND = text('../page/hand.js').replaceAll(/^export /gm, '');
// The names lend.js imports from contract.js, as consts beside what is cut from it.
const CONTRACT = text('../../crates/svrngs-node/src/home/contract.js').replaceAll(/^export /gm, '');
// The page a lend's worker shows a tab when its computer did not answer, as
// scripts/build-web.sh:107 copies it beside the worker.
const AWAY = text('../../crates/svrngs-node/src/home/away.html');

// `name`, a function in `source`, up to its closing brace.
const defined = (source, name) => {
  const at = source.search(new RegExp(`^(async )?function ${name}\\(`, 'm'));
  assert.notEqual(at, -1, `declares ${name}`);
  return source.slice(at, source.indexOf('\n}\n', at) + 2);
};
// `name`, a constant in `source`, to its first statement's end.
const constant = (source, name) => {
  const found = new RegExp(`^const ${name} = [^]*?;\\n`, 'm').exec(source)?.[0];
  assert.ok(found, `declares ${name}`);
  return found;
};
// lend.js's listener for `type`, as it adds it to the worker.
const listener = (type) => {
  const found = new RegExp(`^scope\\.addEventListener\\('${type}', [^]*?\\n\\}\\);\\n`, 'm').exec(
    LEND,
  )?.[0];
  assert.ok(found, `lend.js listens for ${type}`);
  return found;
};

const OWN = 'page-label';
const ORIGIN = `https://${OWN}.page.example`;
const PAGE = 'https://page.example/';
const hex = (bytes) => Buffer.from(bytes).toString('hex');

// ── the hand-over ────────────────────────────────────────────────────────

const WORKER = [
  'let handed = null;',
  'const dials = new Map();',
  'const directs = new Map();',
  'const dataLinks = new Map();',
  'let asks = 0;',
  'let endpoint = null;',
  CONTRACT,
  ...[
    'handedNow',
    'PLAIN',
    'REOPEN',
    'TOLD',
    'marked',
    'say',
    'unheld',
    'fromHere',
    'handsPass',
  ].map((name) => constant(LEND, name)),
  ...['holding', 'lent', 'unheldAt', 'holdPass'].map((name) => defined(LEND, name)),
  listener('message'),
  listener('messageerror'),
  '({ lent, held: () => handed })',
].join('\n');

const HANDOVER = [
  constant(STORE, 'LOST'),
  constant(STORE, 'HANDING'),
  defined(STORE, 'handOver'),
  '({ LOST, handOver })',
].join('\n');

const START = [
  constant(OPEN, 'holderKey'),
  defined(OPEN, 'running'),
  ...['decode', 'start', 'handedHere', 'handedKept', 'handedOn'].map((name) => defined(OPEN, name)),
  'start',
].join('\n');

// A port pair that delivers at once, in turn, as the browser's does.
class Channel {
  port1 = {};
  port2 = { postMessage: (data) => this.port1.onmessage?.({ data }) };
}

// Any CryptoKey in `value`, as Safari's worker loses one (web/tests/
// handover.mjs `KEYS_LOST`; svrn-docs rings/demo/runs/ios/2026-10-30-observe/keyprobe/phone.log).
const holdsKey = (value) =>
  value instanceof CryptoKey ||
  (value !== null && typeof value === 'object' && Object.values(value).some(holdsKey));

// A lend's origin on a phone: its store, its pages' log, its worker's runs
// and where its pages went. Its worker reads nothing of the store (Safari's
// on an iPhone, 2026-10-05; handover.mjs `PLANT`); with `keysLost` it loses
// every message that holds a key, `messageerror` fired in its place.
function lendOrigin({ keysLost, failedUpgrade = false }) {
  const kept = new Map();
  const logs = [];
  const traced = [];
  const went = [];
  const pages = [];
  const client = {
    url: `${ORIGIN}/open.html`,
    postMessage: (data) => pages.forEach((heard) => heard({ data })),
  };
  const { LOST, handOver } = runInNewContext(HANDOVER, {
    navigator: { serviceWorker: { addEventListener: (_, heard) => pages.push(heard) } },
    MessageChannel: Channel,
    // HANDING passes once all that is pending has run: a worker's answer,
    // or its word that a message was lost, comes in microtasks before it,
    // and one that never comes is a no at once, not five seconds on.
    setTimeout: (passed) => setTimeout(passed, 0),
    console: { debug: (line) => logs.push(line) },
  });
  let worker = null;
  let run = null;
  // A run of the worker, as the browser starts one: nothing held.
  const started = () => {
    const on = {};
    const lines = [];
    run = runInNewContext(WORKER, {
      scope: {
        addEventListener: (type, heard) => (on[type] = heard),
        clients: { matchAll: async () => [client] },
      },
      store: { lendKept: async () => undefined, LOST },
      SCOPE: new URL(`${ORIGIN}/`),
      SITE: '/',
      OWN,
      trace: (line) => (lines.push(line), traced.push(line)),
      crypto,
      Uint8Array,
      Response,
      URL,
      encodeURIComponent,
      cookieKept: () => assert.fail('no cookie here'),
      realmKept: () => false,
      socket: () => assert.fail('no socket here'),
    });
    worker = {
      state: 'activated',
      scriptURL: `${ORIGIN}/lend.js`,
      postMessage(data, [port]) {
        if (keysLost && holdsKey(data)) void on.messageerror();
        else void on.message({ source: client, ports: [port], data, waitUntil: () => {} });
      },
    };
    return { ...run, lines };
  };
  // The start page loaded at `search` and `hash`, run to its end.
  const opened = (search, hash = '') =>
    runInNewContext(START, {
      store: {
        LEND_VERSION,
        labelOf: (hostname) => hostname.split('.')[0],
        lendKept: async (name) => kept.get(name),
        // IndexedDB keeps a clone, a CryptoKey as itself.
        changePass: async (label, update) => {
          const name = `pass ${label}`;
          const next = update(kept.get(name));
          kept.set(name, structuredClone(next));
          return next;
        },
        whole: async () => false,
        handOver,
      },
      location: {
        hash,
        search,
        pathname: '/open.html',
        hostname: new URL(ORIGIN).hostname,
        origin: ORIGIN,
        href: `${ORIGIN}/open.html${search}${hash}`,
        replace: (to) => went.push(to),
      },
      history: { replaceState: () => {} },
      navigator: {
        serviceWorker: {
          register: async (script) => {
            assert.equal(new URL(script, ORIGIN).href, `${ORIGIN}/lend.js?store=${LEND_VERSION}`);
            if (!failedUpgrade) {
              worker.scriptURL = script;
              return { active: worker };
            }
            return {
              active: worker,
              installing: {
                state: 'installing',
                addEventListener(_, changed) {
                  this.state = 'redundant';
                  changed();
                },
              },
            };
          },
        },
      },
      // The group's signer, framed, said this browser issued the open.
      checked: async () => true,
      say: (words) => logs.push(`said: ${words}`),
      console: { debug: (line) => logs.push(line) },
      META: `${ORIGIN}/open.js?v=__VERSION__`,
      holderMatches,
      fromHex,
      ed25519,
      crypto,
      atob,
      URL,
      URLSearchParams,
      TextDecoder,
      Uint8Array,
      JSON,
      encodeURIComponent,
    })();
  return { kept, logs, traced, went, started, opened, held: () => run.held() };
}

// What the group's page hands for `seed`, a new holder's (web/page/hand.js
// `handing`), as the fragment it opens the start page with.
async function handoff(seed) {
  const pkcs8 = Uint8Array.from([...fromHex('302e020100300506032b657004220420'), ...seed]);
  const key = await crypto.subtle.importKey('pkcs8', pkcs8, 'Ed25519', true, ['sign']);
  const { x } = await crypto.subtle.exportKey('jwk', key);
  const handed = {
    label: OWN,
    lends: [{ label: OWN, key: 'ada', person: 'ada', name: 'page', kind: 'k' }],
    pass: 'PASS',
    writes: null,
    group: 'g',
    holder: Buffer.from(x, 'base64url').toString('hex'),
    seed: hex(seed),
    raw: false,
    relays: [],
    page: PAGE,
    unanswered: [],
  };
  return {
    holder: handed.holder,
    hash: `#${Buffer.from(JSON.stringify(handed)).toString('base64url')}`,
  };
}

// A navigation to `url`, which a page's `fetch` cannot make, with `init`'s
// headers as the browser sends its own.
const navigating = (url, init) => {
  const request = new Request(url, init);
  return new Proxy(request, {
    get: (target, name) => {
      if (name === 'mode') return 'navigate';
      const value = target[name];
      return typeof value === 'function' ? value.bind(target) : value;
    },
  });
};

const BYTES = 'and its holder’s bytes, imported here and kept nowhere';
const NEW_HOLDER = 'no bytes of it are here: the group’s page signs a pass to a new holder';
const HEARD_LOST = 'STORE: the worker said a message was lost';

// The browser step's hand-over, both of its runs (handover.mjs): opened
// from the group's page, the worker stopped, a page's fetch, the lend's
// address opened again; and, its key lost there, the group's page asked
// for a new holder.
async function handedOver(keysLost) {
  const origin = lendOrigin({ keysLost });
  const first = origin.started();
  const seed = crypto.getRandomValues(new Uint8Array(32));
  const { holder, hash } = await handoff(seed);
  await origin.opened('?v=__VERSION__', hash);
  const handed = origin.held();
  const keptPass = origin.kept.get(`pass ${OWN}`);

  // The browser stops the worker; one starts again, holding nothing.
  const stopped = origin.started();
  const probe = new URL(`${ORIGIN}/probe`);
  const unheld = await stopped.lent(new Request(probe), probe, { label: OWN, path: '/probe' });
  const home = new URL(`${ORIGIN}/`);
  const sent = await stopped.lent(navigating(home), home, { label: OWN, path: '/' });
  const back = new URL(sent.headers.get('location'));
  await origin.opened(back.search);
  // Its key lost again, the start page asked the group's page for a new
  // holder: the group's page forgets the one it held and signs anew.
  const anew = origin.went.at(-1).startsWith(PAGE)
    ? await handoff(crypto.getRandomValues(new Uint8Array(32)))
    : null;
  if (anew) await origin.opened('?v=__VERSION__&back=%2F', anew.hash);
  return {
    origin,
    holders: [holder, anew?.holder ?? holder],
    handed,
    keptPass,
    firstTrace: first.lines.join('\n'),
    stoppedTrace: stopped.lines.join('\n'),
    unheld,
    sent,
    back,
  };
}

test('a failed storage upgrade never hands a pass to a worker that cannot save its entries', async () => {
  const origin = lendOrigin({ keysLost: false, failedUpgrade: true });
  origin.started();
  const { hash } = await handoff(crypto.getRandomValues(new Uint8Array(32)));
  await assert.rejects(origin.opened('?v=__VERSION__', hash), /update/);
  assert.equal(origin.held(), null);
  assert.equal(origin.went.length, 0);
});

for (const keysLost of [false, true]) {
  test(`the worker dials with the pass its start page hands it${keysLost ? ', its keys lost: as the holder’s bytes' : ''}`, async () => {
    const run = await handedOver(keysLost);
    const { origin, firstTrace, stoppedTrace } = run;
    const logged = (words) => origin.logs.some((line) => line.includes(words));
    assert.match(firstTrace, /the page handed over the pass/);
    assert.equal(
      firstTrace.includes(BYTES),
      keysLost,
      'the first run takes bytes only where the key was lost',
    );
    assert.ok(run.handed.key instanceof CryptoKey, 'the worker holds the holder as a key');
    assert.equal(run.handed.key.extractable, false, 'a key no script can copy');
    assert.ok(
      await holderMatches(run.handed.key, run.holders[0]),
      'the key the pass names as its holder',
    );
    assert.equal(
      logged(HEARD_LOST),
      keysLost,
      'the start page hears at once that its key was lost',
    );
    // What the lend's origin keeps (store.js `lendKeep`): the holder as a
    // key, never its bytes.
    assert.ok(run.keptPass.key instanceof CryptoKey);
    assert.ok(
      !Object.keys(run.keptPass)
        .filter((k) => run.keptPass[k] !== undefined)
        .includes('seed'),
    );

    // The stopped worker reads nothing and holds nothing: a page's fetch is
    // answered by the worker itself, marked svrngs's (mnp-1), a navigation
    // sent to its start page. 503, `unheld`'s one status, which Magnets and
    // Saturday copies in groups read as no computer answering.
    assert.equal(run.unheld.status, 503);
    assert.equal(run.unheld.headers.get('x-svrngs-refused'), 'unheld');
    // The fix, in its one set of words (lend.js `unheld`), in the one shape
    // a computer's door answers (lend.js `say`). Planted, watched failing:
    // `say` answering its words as text/plain, as it did.
    assert.equal(run.unheld.headers.get('content-type'), 'application/json');
    assert.deepEqual(await run.unheld.clone().json(), {
      error: 'Open this again from your group’s page.',
      kind: 'unheld',
    });
    assert.equal(run.sent.status, 302);
    assert.equal(
      `${run.back.origin}${run.back.pathname}${run.back.search}`,
      `${ORIGIN}/open.html?v=__VERSION__&for=${OWN}&back=%2F`,
    );
    assert.match(stoppedTrace, /is not kept here/);
    assert.match(stoppedTrace, /its start page reads it again/);
    assert.match(stoppedTrace, /the page handed over the pass/);
    assert.equal(
      logged(NEW_HOLDER),
      keysLost,
      'a new holder asked for only where the key was lost',
    );
    assert.equal(
      stoppedTrace.includes(BYTES),
      keysLost,
      'the stopped run takes bytes only where the key was lost',
    );
    const held = origin.held();
    assert.ok(
      await holderMatches(held.key, run.holders[1]),
      'the restarted worker holds the holder',
    );
    // The lend's address opened again, where it was.
    assert.equal(origin.went.at(-1), `${ORIGIN}/`);
    if (keysLost) assert.equal(origin.went.at(-2), `${PAGE}#open=${OWN}&anew&at=%2F`);
  });
}

// The group's page, asked by a start page holding no bytes of its key
// (open.js `handedOn`, `&anew`): it forgets the holder it kept (among.js
// `wanted`, its io `forget`), so `holderOf` makes a new one, its seed
// handed with the pass (hand.js).
test('a start page with no key the worker takes has the group’s page sign to a new holder', async () => {
  const state = {
    at: { among: 'unasked' },
    group: { name: 'house' },
    lent: [{ label: OWN, name: 'page', person: 'ada', key: 'ada', kind: 'k' }],
    people: [],
  };
  const asked = (wants) => among.wanted(state, { type: 'wanted', wants }).effects[0];
  assert.deepEqual(
    [asked({ open: OWN, at: '/', anew: '' }).run, asked({ open: OWN, at: '/' }).run],
    ['forget', 'send'],
  );
  const holders = new Map([[OWN, 'the one kept']]);
  const holderOf = runInNewContext(`${defined(HAND, 'holderOf')}\nholderOf`, {
    store: {
      holder: async (label, key) => {
        if (key === undefined) return holders.get(label) ?? undefined;
        holders.set(label, key);
      },
    },
    crypto,
    Uint8Array,
    trace: () => {},
  });
  const core = { links: () => true, actor: (seed) => `holder of ${hex(seed)}` };
  const kept = await holderOf(core, OWN, [{ version: 2 }]);
  assert.deepEqual([kept.holder, kept.seed], ['the one kept', null]);
  holders.delete(OWN);
  const anew = await holderOf(core, OWN, [{ version: 2 }]);
  assert.equal(anew.seed.length, 32);
  assert.equal(anew.holder, `holder of ${hex(anew.seed)}`);
  assert.equal(holders.get(OWN), anew.holder, 'kept for the next open');
});

// What a window hands the worker, each traced once, as what it is: every
// `message` listener lend.js adds, run as the browser runs them all, is
// handed the shim's direct-path announcement (shim.js `{webrtc: 'here'}`,
// its port), which tries the direct path and is said as itself, as is a
// window's word that it has no RTCPeerConnection (`{webrtc: 'none'}`); one with
// no port, and one handing nothing, are each refused once. Planted,
// watched failing: the listener's refusal asked before `directAsked`, so
// the announcement is traced "a message that hands over nothing, refused:
// webrtc,label", as it was while a second listener took it.
test('a direct path’s announcement is traced as itself, never as a message refused', async () => {
  const heard = [];
  const traced = [];
  const tried = [];
  const listeners = LEND.match(/^scope\.addEventListener\('message', [^]*?\n\}\);\n/gm);
  const source = [
    ...['fromHere', 'handsPass'].map((name) => constant(LEND, name)),
    defined(LEND, 'directAsked'),
    ...listeners,
  ].join('\n');
  runInNewContext(source, {
    scope: { addEventListener: (type, on) => type === 'message' && heard.push(on) },
    SCOPE: new URL(`${ORIGIN}/`),
    OWN,
    URL,
    String,
    trace: (line) => traced.push(line),
    direct: async (label, port) => void tried.push([label, port]),
    realmKept: () => false,
  });
  const port = { postMessage: () => assert.fail('the worker answers the shim’s port itself') };
  const handed = async (data, ports) => {
    traced.length = 0;
    const event = { source: { url: `${ORIGIN}/x` }, ports, data, waitUntil: () => {} };
    for (const on of heard) await on(event);
    return [...traced];
  };
  const announced = await handed({ webrtc: 'here', label: OWN }, [port]);
  assert.deepEqual(announced, [`RUNTIME: a window can hold the direct path for ${OWN}`]);
  assert.deepEqual(tried, [[OWN, port]]);
  const none = [`RUNTIME: ${OWN}'s window has no RTCPeerConnection: relayed`];
  assert.deepEqual(await handed({ webrtc: 'none', label: OWN }, [port]), none);
  const refused = 'RUNTIME: a message that hands over nothing, refused: ';
  assert.deepEqual(await handed({ webrtc: 'here', label: OWN }, []), [`${refused}webrtc,label`]);
  assert.deepEqual(await handed({}, []), [refused]);
  assert.equal(tried.length, 1, 'no port, no attempt');
});

// ── a lend's requests through its door ───────────────────────────────────

const SERVED = [
  CONTRACT,
  ...[
    'PLAIN',
    'HTML',
    'REOPEN',
    'QUIET',
    'UNSURE',
    'READS',
    'ASK',
    'PAGE_COOKIES',
    'PART',
    'FIRST',
    'SLICE',
    'baseOf',
    'TOLD',
    'marked',
    'say',
    'closed',
    'unheld',
    'posts',
    'live',
    'cookieFor',
  ].map((name) => constant(LEND, name)),
  'let walled = null;',
  'const dials = new Map();',
  'const directs = new Map();',
  // This run's link, and a direct path's data endpoint's, by lender
  // (`passed`), set by `links`.
  'let linked = null;',
  'const dataLinks = new Map();',
  'let asks = 0;',
  ...[
    'whereOf',
    'told',
    'toldOf',
    'lent',
    'proxied',
    'headersFor',
    'bounded',
    'ranged',
    'counted',
    'ranOn',
    'following',
    'bodyFor',
    'doorAnswer',
    'sent',
    'refusedAppend',
    'redirected',
    'served',
    'inert',
    'unpacked',
    'shimmed',
    'shim',
    'away',
    'dialFor',
    'lenderOf',
    'dialAt',
    'letGo',
    'socket',
    'switched',
    'relayed',
    'frameAt',
    'closedBy',
    'gathered',
    'frame',
    'headOf',
    'passed',
  ].map((name) => defined(LEND, name)),
  '({ whereOf, lent, told, bounded, socket,',
  '  links: (own, lender, data) => { linked = own; dataLinks.set(lender, data); } })',
].join('\n');

// The worker at `own`'s origin, holding `lends` (the first its own), each
// lender's door answering as `door({ lender, method, path, headers })`
// says, a Response or thrown; a lender in `unreached` never dialled at all,
// as web/src/lib.rs:353 refuses a computer silent past the dial's cap.
function lendWorker({ lends, door = () => assert.fail('no door asked'), unreached: lost = [] }) {
  const own = lends[0].label;
  const scope = new URL(`https://${own}.page.example/`);
  const held = { lends, pass: 'PASS', holder: 'HOLDER', page: PAGE, unanswered: ['dee'] };
  const asked = [];
  const dialled = [];
  const traced = [];
  let shut = false;
  const made = [];
  const run = runInNewContext(SERVED, {
    SCOPE: scope,
    OWN: own,
    SITE: '/',
    SIGNER: signerFor(scope, '/'),
    self: { location: { origin: scope.origin } },
    store: { lendOrigin: (protocol, label, host) => `${protocol}//${label}.${host}` },
    holding: async () => held,
    handedNow: () => held,
    jarOf: async () => [],
    keepCookies: async () => {},
    appended: () => assert.fail('no acts here'),
    actsPosted: () => assert.fail('no acts posted here'),
    opening: () => assert.fail('no lend it reads opened here'),
    unheldAt: () => assert.fail('the pass is held'),
    bound: async () => {},
    awayPage: async () => AWAY,
    failed: new Set(),
    // A dial to `lender`, as the wasm's `dial_lend` answers one.
    dialled: async (lender) => {
      dialled.push(lender);
      if (shut || lost.includes(lender))
        throw new Error('LAYER tls/alpn+relay: REFUSED — not answered in 4s: asleep');
      const dial = {
        alive: true,
        fetch: async (method, path, headers, body) => {
          asked.push({ lender, method, path, headers: Object.fromEntries(headers) });
          if (!dial.alive) throw new Error('connection lost');
          return door({ lender, method, path, headers: new Headers(headers), body });
        },
        socket: async (path) => {
          asked.push({ lender, method: 'SOCKET', path });
          if (!dial.alive) throw new Error('connection lost');
          return {
            status: 101,
            headers: [],
            readable: new ReadableStream({ start: (c) => c.close() }),
            writable: new WritableStream(),
          };
        },
      };
      made.push(dial);
      return dial;
    },
    trace: (line) => traced.push(line),
    framing,
    wholePage,
    silent,
    unreached,
    crypto,
    btoa,
    Response,
    Headers,
    Blob,
    ReadableStream,
    WritableStream,
    DecompressionStream,
    TextEncoder,
    TextDecoder,
    URL,
    Date,
  });
  // What the page at `url` is answered, by the path the fetch listener takes.
  const fetched = (url, init, request = new Request(url, init)) => {
    const at = new URL(url);
    const where = run.whereOf(at);
    assert.ok(where, `${url} is a lend's`);
    return run.lent(request, at, where, !where.read);
  };
  // The way to every lender shut, as a closed lid leaves a computer reached
  // through it, each dial through it gone; and open again.
  const lid = (open) => {
    shut = !open;
    if (shut) for (const dial of made) dial.alive = false;
  };
  return { ...run, fetched, asked, dialled, traced, lid };
}

const page = { label: OWN, key: 'ada', person: 'ada', name: 'page', kind: 'k' };
const shelf = { label: 'shelf-label', key: 'cy', person: 'cy', name: 'shelf', kind: 'k' };
const SHELF = 'https://shelf-label.page.example';

// A file of `size` bytes at a door, its range answered 206 as upstream's
// Range origin answers (tests/door/origins.rs), the whole 200.
const FILM = 3 * 1024 * 1024;
const OTHER = 16 * 1024 * 1024;
const byteAt = (i) => (i * 7 + (i >> 10)) & 255;
const file = (size) => Uint8Array.from({ length: size }, (_, i) => byteAt(i));
const FILES = { 'title.mp4': file(FILM), 'title.bin': file(OTHER) };
function ranges({ path, headers }) {
  const bytes = FILES[path.split('/').at(-1)];
  const type = path.endsWith('.mp4') ? 'video/mp4' : 'application/octet-stream';
  const [, from, to] = /^bytes=(\d+)-(\d*)$/.exec(headers.get('range') ?? '') ?? [];
  if (from === undefined) return new Response(bytes, { headers: { 'content-type': type } });
  const end = Math.min(to ? Number(to) : bytes.length - 1, bytes.length - 1);
  return new Response(bytes.slice(Number(from), end + 1), {
    status: 206,
    headers: { 'content-type': type, 'content-range': `bytes ${from}-${end}/${bytes.length}` },
  });
}

// What a page's fetch of a range read: page.mjs `fetched`, runtime.mjs `range`.
async function read(res) {
  const bytes = new Uint8Array(await res.arrayBuffer());
  return {
    status: res.status,
    type: res.headers.get('content-type'),
    contentRange: res.headers.get('content-range'),
    bytes,
  };
}

test('a lend’s ranges are its own lender’s, asked as the page asked them, the answer whole', async () => {
  const worker = lendWorker({ lends: [page, shelf], door: ranges });
  const MIB = 1 << 20;
  const film = await read(
    await worker.fetched(`${ORIGIN}/title.mp4`, { headers: { range: `bytes=0-${MIB - 1}` } }),
  );
  assert.deepEqual(
    { ...film, bytes: film.bytes.length },
    { status: 206, type: 'video/mp4', contentRange: `bytes 0-${MIB - 1}/${FILM}`, bytes: MIB },
  );
  assert.deepEqual(
    film.bytes,
    FILES['title.mp4'].slice(0, MIB),
    'the film’s first MiB, byte for byte',
  );
  // A range of cy's shelf, which ada's page reads, at the shelf's own
  // origin: asked of cy's computer, never through ada's.
  const [from, to] = [1_000_000, 1_000_000 + 4 * MIB - 1];
  const other = await read(
    await worker.fetched(`${SHELF}/title.bin`, { headers: { range: `bytes=${from}-${to}` } }),
  );
  assert.equal(other.status, 206);
  assert.equal(other.contentRange, `bytes ${from}-${to}/${OTHER}`);
  assert.deepEqual(other.bytes, FILES['title.bin'].slice(from, to + 1));
  assert.deepEqual(
    worker.asked.map(({ lender, path, headers }) => [lender, path, headers.range]),
    [
      ['ada', `/lend/${OWN}/title.mp4`, `bytes=0-${MIB - 1}`],
      ['cy', '/lend/shelf-label/title.bin', `bytes=${from}-${to}`],
    ],
  );
  assert.deepEqual(worker.dialled, ['ada', 'cy'], 'each lender dialled itself');
});

// An open-ended range, as a page's fetch asks it and as a `<video>`'s seek
// does in Chromium and in WebKit on Linux, which takes the end of an
// answer as the end of the film (browser/playback.rs).
const K = 1024;
const openRange = (worker, from) =>
  worker.fetched(`${SHELF}/title.bin`, { headers: { range: `bytes=${from}-` } });
const doorRanges = (worker) =>
  worker.asked.map(({ headers }) => /^bytes=(\d+)-(\d+)$/.exec(headers.range).slice(1).map(Number));
// The worker's turns after a read, so an ask it would make has been made.
const settled = () => new Promise((done) => setTimeout(done, 20));

test('an open range is answered to the file’s end, every byte, the door asked in parts of at most 2 MiB', async () => {
  const worker = lendWorker({ lends: [page, shelf], door: ranges });
  const from = 1_000_000;
  const whole = await read(await openRange(worker, from));
  assert.equal(whole.status, 206);
  assert.equal(whole.contentRange, `bytes ${from}-${OTHER - 1}/${OTHER}`);
  assert.equal(whole.bytes.length, OTHER - from, 'every byte to the end');
  assert.deepEqual(whole.bytes, FILES['title.bin'].slice(from));
  // The first part small, each after it twice the last up to PART, the
  // last to the file's end; each from where the last ended.
  const parts = doorRanges(worker);
  assert.deepEqual(
    parts.slice(0, 5).map(([at, to]) => to + 1 - at),
    [256 * K, 512 * K, 1024 * K, 2048 * K, 2048 * K],
  );
  assert.ok(parts.every(([at, to]) => to + 1 - at <= 2048 * K, 'no part over 2 MiB'));
  assert.deepEqual(
    parts.map(([at]) => at),
    [from, ...parts.slice(0, -1).map(([, to]) => to + 1)],
  );
  assert.equal(parts.at(-1)[1], OTHER - 1);
  assert.ok(
    worker.asked.every(({ headers }) => headers['x-svrngs-pass'] === 'PASS'),
    'each part asked with the pass',
  );
  assert.ok(worker.traced.some((line) => /RANGE \d+: runs on: the door asked bytes=/.test(line)));
});

test('an open range’s next part is asked only once its reader has read the last through', async () => {
  const worker = lendWorker({ lends: [page, shelf], door: ranges });
  const answer = await openRange(worker, 0);
  await settled();
  assert.equal(worker.asked.length, 1, 'unread, nothing is asked past the first part');
  const reader = answer.body.getReader();
  let read = 0;
  while (read < 256 * K) read += (await reader.read()).value.byteLength;
  await settled();
  assert.equal(read, 256 * K);
  assert.equal(worker.asked.length, 1, 'the first part read, and no more asked for: none fetched');
  read += (await reader.read()).value.byteLength;
  await settled();
  assert.deepEqual(doorRanges(worker), [
    [0, 256 * K - 1],
    [256 * K, 768 * K - 1],
  ]);
  // A reader that stops: no part is asked after it.
  await reader.cancel('a seek');
  await settled();
  assert.equal(worker.asked.length, 2, 'cancelled, nothing more is asked');
  assert.ok(
    worker.traced.some((line) => /cancelled by the browser after \d+ bytes: a seek/.test(line)),
  );
});

// A reader that stops while the next part is on its way: the part is let
// go of when it comes, unread, and nothing is asked after it.
test('an open range let go of while its next part is asked lets that part go unread', async () => {
  let came;
  const coming = new Promise((done) => (came = done));
  let letGo = null;
  const slow = async (ask) => {
    await coming;
    const part = await ranges(ask);
    const body = new ReadableStream({
      pull: (c) => c.enqueue(new Uint8Array(1)),
      cancel: (why) => void (letGo = why),
    });
    return new Response(body, part);
  };
  let asks = 0;
  const worker = lendWorker({
    lends: [page, shelf],
    door: (ask) => ((asks += 1) === 2 ? slow(ask) : ranges(ask)),
  });
  const reader = (await openRange(worker, 0)).body.getReader();
  await reader.read();
  const next = reader.read();
  await settled();
  assert.equal(asks, 2, 'the next part is asked');
  await reader.cancel('a seek');
  came();
  await next;
  await settled();
  assert.equal(asks, 2, 'nothing asked after it');
  assert.notEqual(letGo, null, 'the part that came is let go of, unread');
});

// A next part that is lost, refused or not the part asked: the answer
// fails where it stands, so its reader asks again; it never ends as if
// the file ended there.
test('an open range whose next part does not come fails, and never ends early as if whole', async () => {
  for (const [what, door] of [
    ['refused', () => new Response('no', { status: 403 })],
    ['another part', (ask) => ranges({ ...ask, headers: new Headers({ range: 'bytes=0-9' }) })],
    [
      'short',
      async (ask) => {
        const part = await ranges(ask);
        return new Response((await part.arrayBuffer()).slice(0, 100), part);
      },
    ],
  ]) {
    let asks = 0;
    const worker = lendWorker({
      lends: [page, shelf],
      door: (ask) => ((asks += 1) === 2 ? door(ask) : ranges(ask)),
    });
    const answer = await openRange(worker, 0);
    assert.equal(answer.headers.get('content-range'), `bytes 0-${OTHER - 1}/${OTHER}`);
    await assert.rejects(answer.arrayBuffer(), `${what}: the reading fails`);
    assert.ok(
      worker.traced.some((line) => /RANGE \d+: the body failed after \d+ bytes/.test(line)),
      `${what}: traced`,
    );
  }
});

// The asks that are not ranges: answered as the lender's service answers
// them, whole and as it sends them.
test('a large body asked with no range is answered whole, the door asked once', async () => {
  const worker = lendWorker({ lends: [page, shelf], door: ranges });
  const whole = await read(await worker.fetched(`${SHELF}/title.bin`));
  assert.equal(whole.status, 200);
  assert.equal(whole.contentRange, null);
  assert.deepEqual(whole.bytes, FILES['title.bin']);
  assert.deepEqual(
    worker.asked.map(({ headers }) => headers.range),
    [undefined],
  );
});

// An answer its lender's service sends a piece at a time and ends when it
// chooses, a model's words as it writes them: each piece reaches the page
// when it is sent, with the answer still open, and nothing waits for more.
// Asked plainly, and as a player asks a stream with no end, `bytes=0-`,
// which its service answers 200 with no part named.
test('an answer sent a piece at a time arrives a piece at a time, before it ends', async () => {
  for (const headers of [{}, { range: 'bytes=0-' }]) {
    let sends;
    const events = new ReadableStream({ start: (c) => void (sends = c) });
    const worker = lendWorker({
      lends: [page],
      door: () => new Response(events, { headers: { 'content-type': 'text/event-stream' } }),
    });
    const answer = await worker.fetched(`${ORIGIN}/v1/chat/completions`, { headers });
    assert.equal(answer.status, 200);
    const reader = answer.body.pipeThrough(new TextDecoderStream()).getReader();
    for (const piece of ['data: one\n\n', 'data: two\n\n', 'data: three\n\n']) {
      sends.enqueue(new TextEncoder().encode(piece));
      assert.deepEqual(await reader.read(), { value: piece, done: false });
    }
    sends.close();
    assert.equal((await reader.read()).done, true);
    assert.equal(worker.asked.length, 1, 'asked once');
  }
});

// What a `<video>` asks, which a page's fetch cannot: `bytes=N-` in
// Chromium and in WebKit on Linux, `bytes=N-<the end>` in a phone's Safari
// (playback.rs). Each reaches the door a part of at most PART, 2 MiB; a
// closed range within it as asked.
test('a <video>’s every range reaches the door a part of at most 2 MiB', () => {
  const { bounded } = lendWorker({ lends: [page] });
  const asked = (range) => bounded([['Range', range]], 'video')[0][1];
  const PART = 2 * 1024 * 1024;
  assert.equal(asked('bytes=0-'), `bytes=0-${256 * 1024 - 1}`);
  assert.equal(asked('bytes=5000000-29999999'), `bytes=5000000-${5000000 + PART - 1}`);
  assert.equal(asked('bytes=100-199'), 'bytes=100-199');
  for (const range of ['bytes=0-', 'bytes=262144-', 'bytes=7-29999999']) {
    const [, from, to] = /^bytes=(\d+)-(\d+)$/.exec(asked(range));
    assert.ok(to - from + 1 <= PART, `${range} asked as ${asked(range)}`);
  }
});

test('whose word a refusal is goes through the worker as the door said it', async () => {
  const worker = lendWorker({
    lends: [page, shelf],
    door: ({ path }) =>
      path.endsWith('/private/x')
        ? new Response('lent without /private', {
            status: 403,
            headers: { 'x-svrngs-refused': 'kept' },
          })
        : new Response('no', { status: 403 }),
  });
  const seen = [];
  for (const path of ['x', 'private/x']) {
    const res = await worker.fetched(`${SHELF}/${path}`);
    seen.push({ path, status: res.status, refused: res.headers.get('x-svrngs-refused') });
  }
  assert.deepEqual(seen, [
    { path: 'x', status: 403, refused: null },
    { path: 'private/x', status: 403, refused: 'kept' },
  ]);
});

// The share's words (door.rs `spent_words`; share-refusal; RELAY_COMMONS
// design 3, "The words"): a tab whose lend's door refused it is shown
// svrngs's own page, as the door drew it (door.rs `paged`), and a
// subresource goes through marked `share`, its words for the shim's banner
// (shim.js). Planted, watched failing: the refusal page taken as the
// lend's and shimmed, and the page carried the shim of a lend it is not.
const SPENT =
  'Sam’s computer hit its sharing limit for now. It plays at full speed on Sam’s WiFi, or in the svrngs app, soon.';
test('a share refusal to a tab is svrngs’s own page, with the words', async () => {
  const worker = lendWorker({
    lends: [page],
    door: ({ headers }) =>
      /text\/html/.test(headers.get('accept') ?? '')
        ? new Response(`<!doctype html><meta charset=utf-8><p>${SPENT}`, {
            status: 429,
            headers: { 'content-type': 'text/html; charset=utf-8', 'x-svrngs-refused': 'share' },
          })
        : new Response(JSON.stringify({ error: SPENT, kind: 'share' }), {
            status: 429,
            headers: { 'content-type': 'application/json', 'x-svrngs-refused': 'share' },
          }),
  });
  const tab = await worker.fetched(
    `${ORIGIN}/title.mp4`,
    undefined,
    navigating(`${ORIGIN}/title.mp4`, { headers: { accept: 'text/html,application/xhtml+xml' } }),
  );
  assert.equal(tab.status, 429);
  assert.equal(tab.headers.get('x-svrngs-refused'), 'share');
  assert.equal(tab.headers.get('content-type'), 'text/html; charset=utf-8');
  const html = await tab.text();
  assert.ok(html.includes(SPENT), html);
  assert.ok(!html.includes('shim.js'), 'svrngs’s own page carries no shim of the lend’s');
  assert.match(worker.traced.join('\n'), /svrngs's own share refusal, shown as its page/);
  // A subresource's refusal is the door's own answer, marked, its words in
  // its body for the shim to show (shim.js).
  const part = await worker.fetched(`${ORIGIN}/title.mp4`, {
    headers: { accept: '*/*', range: 'bytes=0-1023' },
  });
  assert.equal(part.status, 429);
  assert.equal(part.headers.get('x-svrngs-refused'), 'share');
  assert.equal((await part.json()).error, SPENT);
});

// llama-server's chat page, 415 unless asked gzip (browser/main.rs
// `gzip_only`, svrn-docs rings/demo/runs/start/2026-10-13-story/ 9).
const CHAT = '<!doctype html><title>llama chat</title><p>Unpacked on the phone.';
test('a lend answering only in gzip is asked for it, but for a range, and its page unpacked', async () => {
  const worker = lendWorker({
    lends: [page],
    door: ({ headers }) =>
      /gzip/.test(headers.get('accept-encoding') ?? '')
        ? new Response(gzipSync(CHAT), {
            headers: { 'content-type': 'text/html; charset=utf-8', 'content-encoding': 'gzip' },
          })
        : new Response('gzip is not supported by this one', { status: 415 }),
  });
  const res = await worker.fetched(`${ORIGIN}/`);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get('content-encoding'), null);
  const html = await res.text();
  assert.match(html, /<title>llama chat<\/title>/);
  assert.match(html, /Unpacked on the phone\./);
  await worker.fetched(`${ORIGIN}/`, { headers: { range: 'bytes=0-9' } });
  assert.deepEqual(
    worker.asked.map(({ headers }) => headers['accept-encoding'] ?? null),
    ['gzip', null],
  );
});

test('a tab whose lend’s computer did not answer is shown its person’s window, dark', async () => {
  const worker = lendWorker({ lends: [{ ...shelf }], unreached: ['cy'] });
  const res = await worker.fetched(`${SHELF}/`, undefined, navigating(`${SHELF}/`));
  assert.equal(res.status, 502);
  assert.equal(res.headers.get('x-svrngs-refused'), 'away');
  assert.equal(res.headers.get('content-type'), 'text/html; charset=utf-8');
  const html = await res.text();
  assert.equal(/<title>(.*)<\/title>/.exec(html)?.[1], 'cy’s window is dark');
  // What stopped, why (it may be off), and what to do: it opens again once
  // it answers, and Try again reloads this address (`href=""`).
  for (const words of [
    'cy’s computer didn’t answer, so cy’s shelf can’t open right now.',
    'It may be off, and it opens again once it answers.',
    '<a href="">Try again</a>',
    'Goodnight from cy.',
  ])
    assert.ok(html.includes(words), `the page lacks ${words}`);
  // Never that it sleeps, nor since when (DESIGN §3, "Who went off is never a line").
  assert.doesNotMatch(html.replace(/<!--[^]*?-->/g, ''), /asleep|sleeping|since/i);
  // Asleep past the dial's cap, it is not dialled again (lend.js
  // `doorAnswer`), so the tab waits one cap: DIAL_WITHIN, which the
  // computer's `lend_origin::a_lend_s_computer_asleep_is_said_away_within_the_cap`
  // holds, web/src/lib.rs:36 dialling by the same dial.rs.
  assert.deepEqual(worker.dialled, ['cy']);
});

// A tab whose pass the door refused (`pass`, door.rs `holder_of`) is sent
// to its start page with `&again`, which asks the group's page for another
// (lend.js `redirected`, open.js); a page's own request is given the
// door's refusal as it came, never a redirect it cannot follow.
test('a tab whose pass the door refused goes to its start page to ask for another', async () => {
  const worker = lendWorker({
    lends: [page],
    door: () =>
      new Response('page is not open to you here', {
        status: 403,
        headers: { 'x-svrngs-refused': 'pass' },
      }),
  });
  const tab = await worker.fetched(`${ORIGIN}/x`, undefined, navigating(`${ORIGIN}/x`));
  assert.equal(tab.status, 302);
  assert.equal(tab.headers.get('location'), `${ORIGIN}/open.html?v=__VERSION__&for=${OWN}&again`);
  const part = await worker.fetched(`${ORIGIN}/x`);
  assert.equal(part.status, 403);
  assert.equal(part.headers.get('x-svrngs-refused'), 'pass');
});

// One of the page's files neither saved nor fetched, offline: the person is
// told what to do (lend.js `saved`), never a bare network error.
test('a page file this phone never saved, offline, says to open it once while online', async () => {
  const saved = runInNewContext(
    `${CONTRACT}${constant(LEND, 'TOLD')}${constant(LEND, 'marked')}${constant(LEND, 'say')}${defined(LEND, 'saved')}\nsaved`,
    {
      SITE: '/',
      store: { CACHE: 'c', savedAt: (file) => `${ORIGIN}/${file}?v=__VERSION__` },
      caches: { open: async () => ({ match: async () => undefined }) },
      fetch: async () => {
        throw new TypeError('Load failed');
      },
      trace: () => {},
      URL,
      String,
      Response,
    },
  );
  // 503, `unsaved`'s one status, which Magnets and Saturday copies in
  // groups read as no computer answering, as before 1.0's contract.
  const res = await saved(new Request(`${ORIGIN}/open.html?v=__VERSION__`));
  assert.equal(res.status, 503);
  assert.equal(res.headers.get('x-svrngs-refused'), 'unsaved');
  assert.deepEqual(await res.json(), {
    error: 'This phone has not saved this app. Open it once while online.',
    kind: 'unsaved',
  });
});

// A write a computer on an older svrngs did not take is kept, and the page
// told so (lend.js `judged`) at `older`'s one status, 503, as before 1.0's
// contract, which those copies read as no computer answering.
test('a write an older svrngs did not take is said kept, at 503', async () => {
  const judged = runInNewContext(
    `${CONTRACT}${constant(LEND, 'TOLD')}${constant(LEND, 'marked')}${constant(LEND, 'say')}${defined(LEND, 'judged')}\njudged`,
    { links: (version) => version >= 9, Response },
  );
  const res = await judged({ person: 'cy', version: 8 }, new Response('', { status: 404 }));
  assert.equal(res.status, 503);
  assert.equal(res.headers.get('x-svrngs-refused'), 'older');
  assert.deepEqual(await res.json(), {
    error:
      'cy’s computer runs an older svrngs: what you write here reaches your group when a computer on the new svrngs is on.',
    kind: 'older',
  });
});

// The group's page loaded at a lend's address from the page's host, as
// WebKit loads a navigation when it stops the worker before it answers,
// under the worker still in control: its own files, stamped with this
// build's version, come from the page's host, so its app.js runs and sends
// the tab on (among.js `cold`). The lend answered them with its own page
// before, and the tab stayed at "Opening…". A lend's own file of the same
// name, at its own version, is the lend's.
test('a file stamped with this build is the page’s from its host, never the lend’s', async () => {
  const listeners = {};
  const to = { page: [], lend: [] };
  const at = (url) => `${url.pathname}${url.search}`;
  runInNewContext(
    [
      CONTRACT,
      ...['PLAIN', 'TOLD', 'marked', 'say', 'shellAt'].map((name) => constant(LEND, name)),
      defined(LEND, 'saved'),
      defined(LEND, 'ownAnswer'),
      listener('fetch'),
    ].join(''),
    {
      scope: { addEventListener: (type, listened) => (listeners[type] = listened) },
      self: { location: { origin: ORIGIN } },
      SITE: '/',
      TRACE: '/svrngs-trace',
      READS: '/svrngs-reads',
      ASK: '/svrngs-ask',
      STOP: /^$/,
      store: {
        CACHE: 'c',
        SAVED: ['open.html', 'open.js'],
        savedAt: (file) => `${ORIGIN}/${file}?v=__VERSION__`,
      },
      caches: { open: async () => ({ match: async () => undefined }) },
      fetch: async (request) => (to.page.push(at(new URL(request.url))), new Response('page')),
      whereOf: (url) => ({ label: OWN, path: at(url) }),
      answered: async (_, url) => (to.lend.push(at(url)), new Response('lend')),
      trace: () => {},
      URL,
      String,
      Response,
    },
  );
  const asked = async (path) => {
    let answer;
    listeners.fetch({
      request: new Request(`${ORIGIN}${path}`),
      respondWith: (given) => (answer = given),
    });
    return (await answer).text();
  };
  for (const path of [
    '/app.js?v=__VERSION__',
    '/look.css?v=__VERSION__',
    '/page/enter.js?v=__VERSION__',
  ])
    assert.equal(await asked(path), 'page', path);
  for (const path of ['/', '/app.js?v=2', '/look.css', '/app.js?v=__VERSION__x'])
    assert.equal(await asked(path), 'lend', path);
  assert.equal(await asked('/open.js?v=older'), 'page', 'a saved file, any version');
  assert.deepEqual(to.lend, ['/', '/app.js?v=2', '/look.css', '/app.js?v=__VERSION__x']);
});

// The shim carries a page's WebSocket to the worker (shim.js), which asks
// the lend's door to switch a socket over a dial (`switched`). One that
// fails lets go of its dial, as `lent` does, so the next dials afresh once
// the computer answers again (svrn-docs rings/demo/runs/doc/2026-10-20/found/lid-45s.jsonl).
test('a socket opens again once its lender answers again, the page never loaded again', async () => {
  const worker = lendWorker({ lends: [page, shelf] });
  const opened = async () => {
    const told = [];
    await worker.socket(
      { url: 'wss://shelf-label.page.example/sync' },
      { postMessage: (m) => told.push(m) },
    );
    // Told in the worker's realm, read into this one.
    return { ...told[0] };
  };
  assert.deepEqual(await opened(), { open: '' }, 'a socket opens');
  worker.lid(false);
  const stopped = await opened();
  assert.notDeepEqual(stopped, { open: '' }, 'and does not while its computer cannot be reached');
  assert.equal(stopped.closed, 1006);
  worker.lid(true);
  assert.deepEqual(await opened(), { open: '' }, 'and opens again once it can');
  assert.deepEqual(
    worker.dialled,
    ['cy', 'cy'],
    'the dial it failed on let go, the next dialled afresh',
  );
});

// A request names the link of the endpoint it goes through (`passed`): a
// lender's data endpoint's once a direct path went through it. A dial let
// go (`letGo`) lets that link go with it, so the next request, dialled
// afresh from this run's endpoint, names this run's: one naming a data
// endpoint it does not come from the door refuses (an offer's 403, 4d905564).
test('a dial let go lets its data endpoint’s link go, so the next names this run’s', async () => {
  const worker = lendWorker({ lends: [page, shelf], door: ranges });
  worker.links('RUN-LINK', 'ada', 'DATA-LINK');
  const linkOf = async () => {
    const res = await worker.fetched(`${ORIGIN}/title.mp4`, { headers: { range: 'bytes=0-1' } });
    await res.arrayBuffer();
    return worker.asked.at(-1).headers['x-svrngs-link'];
  };
  assert.equal(await linkOf(), 'DATA-LINK', 'while the data endpoint carries it');
  worker.lid(false);
  await worker.fetched(`${ORIGIN}/title.mp4`, { headers: { range: 'bytes=0-1' } });
  worker.lid(true);
  assert.equal(await linkOf(), 'RUN-LINK', 'dialled afresh from this run');
});

test('a lent page is told the lends it reads and who did not answer, never the pass or its holder', async () => {
  const worker = lendWorker({ lends: [page, shelf] });
  const res = await worker.told();
  const body = await res.text();
  assert.equal(res.status, 200);
  for (const secret of ['PASS', 'HOLDER']) assert.ok(!body.includes(secret), body);
  assert.deepEqual(JSON.parse(body), {
    lends: [
      { kind: 'k', name: 'shelf', lender: 'cy', address: `${ORIGIN}/svrngs-reads/shelf-label/` },
    ],
    unanswered: ['dee'],
  });
});

// A part of a lend's page, a 206, names the bytes it holds, so it is
// passed on as it came: the shim goes in a whole page alone (session.js
// `wholePage`).
test('a part of a page is passed on as it came, and a whole page takes the shim', async () => {
  const html = '<!doctype html><html><head><title>t</title></head><body>hello</body></html>';
  const worker = lendWorker({
    lends: [page],
    door: ({ headers }) =>
      headers.has('range')
        ? new Response(html.slice(0, 40), {
            status: 206,
            headers: { 'content-type': 'text/html', 'content-range': `bytes 0-39/${html.length}` },
          })
        : new Response(html, { headers: { 'content-type': 'text/html' } }),
  });
  const part = await read(
    await worker.fetched(`${ORIGIN}/a.html`, { headers: { range: 'bytes=0-39' } }),
  );
  assert.equal(part.status, 206);
  assert.equal(part.contentRange, `bytes 0-39/${html.length}`);
  assert.equal(new TextDecoder().decode(part.bytes), html.slice(0, 40));
  const whole = new TextDecoder().decode(
    (await read(await worker.fetched(`${ORIGIN}/a.html`))).bytes,
  );
  assert.match(whole, /<head><script src="\/shim\.js/);
});
