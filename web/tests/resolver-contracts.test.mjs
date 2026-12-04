// Isolated cases extracted from the Redis suite. The real handler/signature code
// runs; unavailable providers and rejected ingress require no persistence process.
import assert from 'node:assert/strict';
import { sign } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createResolver, phrase, read, words } from '../../resolver/handler.mjs';
import { GENERATION, MISSES, OPEN, PREFIX, SCRIPT } from '../../resolver/store.mjs';
import {
  ownerKey,
  owner,
  hash,
  pepper,
  index,
  fixed,
  old,
  body,
  mutation,
  refused,
} from './resolver-fixture.mjs';

// The space of the phrases the handler issues, read from the shape of one: each
// word drawn from `words`, then a number of that many digits.
const issued = phrase().split('-');
const SPACE = words.length ** (issued.length - 1) * 10 ** issued.at(-1).length;

// Levenshtein distance by the textbook table, an instrument apart from
// handler.mjs's `near`, which the pruned list is held against.
function distance(a, b) {
  let row = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++)
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    row = next;
  }
  return row[b.length];
}

test('phrase source, pruned list, space and Rust signing-key vector are pinned', () => {
  const eff = readFileSync(new URL('../../resolver/words.txt', import.meta.url), 'utf8')
    .trim()
    .split(/\s+/);
  assert.equal(eff.length, 1295);
  assert.equal(new Set(eff).size, 1295);
  assert.equal(
    hash(eff.join('\n')),
    'd2ee5adec14a5e9a63ab145e169bbb052091c4d8b5fae9d36a55099f76cf3072',
  );
  // Shortest first, then alphabetically: each word kept is two edits or more
  // from every word kept, and each word dropped is one edit from a word kept
  // before it.
  const order = eff.toSorted((a, b) => a.length - b.length || (a < b ? -1 : 1));
  assert.deepEqual(
    words,
    order.filter((w) => words.includes(w)),
  );
  assert.equal(words.length, 818);
  for (const [i, a] of words.entries())
    for (const b of words.slice(i + 1)) assert.ok(distance(a, b) >= 2, `${a} ${b}`);
  for (const w of order.filter((w) => !words.includes(w))) {
    const before = words.filter((k) => order.indexOf(k) < order.indexOf(w));
    assert.ok(
      before.some((k) => distance(k, w) === 1),
      `${w} was dropped but no earlier word is near it`,
    );
  }
  assert.equal(SPACE, 818 ** 3 * 10 ** 4);
  assert.equal(Math.log2(SPACE).toFixed(1), '42.3');
  assert.equal(owner, '8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c');
  assert.equal(
    sign(null, Buffer.from('svrngs-app:notes:line 812'), ownerKey).toString('hex'),
    '6296480dc80a73a3f3872dac92fb777835e837829b20c7f818ab7ea922abdf401452e404d04f7a39cf613161bdb80a89ba55bfc43700b0a678f63b5c4110440f',
  );
  for (let i = 0; i < 1000; i++) {
    const drawn = phrase();
    const [, ...parts] = drawn.match(/^([a-z]+)-([a-z]+)-([a-z]+)-([0-9]{4})$/);
    assert.ok(
      parts.slice(0, 3).every((word) => words.includes(word)),
      drawn,
    );
    assert.equal(read(drawn).phrase, drawn);
  }
});

// A store that counts what reached it, by the index a phrase is found by,
// and answers one result.
function store(result = { state: 'ended', phrase: '', secret: false }) {
  const asked = [];
  return {
    handle: createResolver({
      token: 'fixture',
      pepper,
      fetch: async (_url, options) => {
        asked.push(JSON.parse(JSON.parse(options.body).at(-1)).index);
        return Response.json({ result: JSON.stringify(result) });
      },
    }),
    asked,
  };
}
const html = { accept: 'text/html' };

test('an address is read forgivingly, before any store call, as one canonical phrase', async () => {
  for (const [typed, meant] of [
    [fixed, fixed],
    ['Acorn-BASIL-Robin-0042', fixed],
    ['acorn%20basil%20robin%200042', fixed],
    ['acorn.basil_robin+0042/', fixed],
    ['acorn basil robin0042', fixed],
    ['acorn-basil-robin-00-42', fixed],
    ['acorm-basil-robin-0042', fixed],
    ['acorns-basil-robin-0042', fixed],
    ['acorn-basil-robbin-0042', fixed],
    ['aocrn-basil-rboin-0042', fixed],
    [`${fixed}?ref=chat`, fixed],
    [old, old],
    ['ACID acorn acre acts afar/', old],
  ]) {
    const { handle, asked } = store();
    const answer = await handle(new Request(`https://join.example/${typed}`), '192.0.2.1');
    assert.equal(answer.status, 200, typed);
    assert.deepEqual(asked, [index(meant)], `${typed}: one lookup of the canonical phrase`);
  }
});

test('an address that cannot be read names what is wrong, and asks the store nothing', async () => {
  const shape = /An invitation address is three words and a four-digit number/;
  for (const [typed, said] of [
    ['', shape],
    ['list', shape],
    ['favicon.ico', shape],
    ['acorn-basil-robin', shape],
    ['acorn-basil-robin-042', shape],
    ['acorn-basil-robin-eagle-0042', shape],
    [`${fixed}-${fixed}-${fixed}`, shape],
    // apron and acorn are each one slip from it, acre and acorn too.
    ['acron-basil-robin-0042', /“acron” isn't one of the words/],
    ['acrn-basil-robin-0042', /“acrn” isn't one of the words/],
    ['acorn-basil-zzzzz-0042', /“zzzzz” isn't one of the words/],
  ]) {
    const { handle, asked } = store();
    const json = await handle(new Request(`https://join.example/${typed}`), '192.0.2.1');
    assert.equal(json.status, 404, typed);
    const answer = await json.json();
    assert.equal(answer.state, 'wrong');
    assert.match(answer.message, said);
    assert.match(answer.message, /with whoever gave it to you/);
    const page = await handle(
      new Request(`https://join.example/${typed}`, { headers: html }),
      '192.0.2.1',
    );
    assert.equal(page.status, 404);
    assert.match(page.headers.get('content-security-policy'), /^default-src 'none'/);
    assert.match(await page.text(), said);
    assert.deepEqual(asked, [], `${typed}: the store is never asked`);
  }
});

test('each answer says what happened: never issued, ended, or unavailable', async () => {
  for (const [result, status, said] of [
    [
      { state: 'missing', phrase: '', secret: false },
      404,
      /No invitation has this address\. Check each word and the number/,
    ],
    [{ state: 'ended', phrase: '', secret: false }, 200, /This invitation has ended/],
    [{ state: 'unavailable', reason: 'pending' }, 503, /Joining is temporarily unavailable/],
    [
      { state: 'unavailable', reason: 'lookup_limit' },
      503,
      /send the link in a chat or show its QR code/,
    ],
    [
      { state: 'unavailable', reason: 'miss_hour' },
      429,
      /Too many addresses from here didn't match an invitation\. Check yours with whoever gave it to you, and try again in an hour, or ask them to send the link in a chat or show its QR code/,
    ],
    [{ state: 'unavailable', reason: 'miss_day' }, 429, /and try again tomorrow, or ask them/],
  ])
    for (const headers of [{}, html]) {
      const { handle, asked } = store(result);
      const answer = await handle(
        new Request(`https://join.example/${fixed}`, { headers }),
        '192.0.2.1',
      );
      assert.equal(answer.status, status, result.state);
      const text = await answer.text();
      assert.match(text, said);
      assert.doesNotMatch(text, /<script|ordinary-invitation/);
      if (status !== 503) assert.doesNotMatch(text, /temporarily unavailable/);
      assert.deepEqual(asked, [index(fixed)]);
    }
});

test('a guesser spending every miss for a month finds an open invitation one time in a million or fewer', () => {
  // The worst case: every miss the month allows spent guessing, and every open
  // slot open all month. The store's values are the ones its script runs.
  assert.match(SCRIPT, new RegExp(`'missMonth', q\\.monthStart, ${MISSES}, miss\\)`));
  assert.match(SCRIPT, new RegExp(`local activeCap, mutationCap = ${OPEN}, `));
  const chance = (MISSES * OPEN) / SPACE;
  assert.ok(chance <= 1e-6, `1 in ${Math.round(1 / chance)} a month`);
  console.log(`worst case a month: ${chance.toExponential(2)}, 1 in ${Math.round(1 / chance)}`);
});

test('a budget is kept per network: IPv4 by address, IPv6 by its /56', async () => {
  const subject = async (ip) => {
    let key;
    const handle = createResolver({
      token: 'fixture',
      pepper,
      fetch: async (_url, options) => {
        key = JSON.parse(options.body)[7];
        return Response.json({ result: JSON.stringify({ state: 'missing' }) });
      },
    });
    await handle(new Request(`https://join.example/${fixed}`), ip);
    return key;
  };
  const same = [
    ['2001:db8::1', '2001:db8::2'],
    ['2001:db8::1', '2001:db8:0:ff:ffff:ffff:ffff:ffff'],
    ['2001:db8::1', '2001:DB8:0:0:0:0:0:1'],
  ];
  const apart = [
    ['2001:db8::1', '2001:db8:0:100::1'],
    ['2001:db8::1', '2001:db8:1::1'],
    ['203.0.113.7', '203.0.113.8'],
    ['::ffff:203.0.113.7', '::ffff:203.0.113.8'],
  ];
  for (const [a, b] of same) assert.equal(await subject(a), await subject(b), `${a} ${b}`);
  for (const [a, b] of apart) assert.notEqual(await subject(a), await subject(b), `${a} ${b}`);
  assert.equal(await subject('203.0.113.7'), `${PREFIX}:quota:ip:${hash('203.0.113.7')}`);
  assert.equal(await subject('2001:db8::1'), `${PREFIX}:quota:ip:${hash('2001:db8:0:0/56')}`);
});

test('provider failures are unavailable with one attempt and no false ended', async () => {
  for (const response of [
    () => new Response('', { status: 429 }),
    () => new Response('bandwidth', { status: 509 }),
    () => new Response('', { status: 500 }),
    () => new Response('', { status: 401 }),
    () => Response.json({ error: 'ERR max requests limit exceeded' }),
    () => Response.json({ error: 'daily command quota exhausted' }),
    () => Response.json({ error: 'bandwidth quota exhausted' }),
    () => Response.json({ error: 'OOM storage exhausted' }),
    () => Response.json({ result: null }),
    () => new Response('{'),
    () => new Response('x'.repeat(8193)),
    () => {
      throw new Error('TLS/DNS/timeout');
    },
  ]) {
    let attempts = 0;
    const failed = createResolver({
      token: 'fixture',
      pepper,
      fetch: async () => {
        attempts++;
        return response();
      },
    });
    for (const request of [
      new Request(`https://join.example/${fixed}`),
      mutation(body()),
      mutation(body({ action: 'close', token: null })),
    ])
      await refused(await failed(request, '127.0.0.1'));
    assert.equal(attempts, 3, 'one store attempt per explicit request');
  }
});

function untouched() {
  let calls = 0;
  return {
    handle: createResolver({
      token: 'fixture',
      pepper,
      fetch: async () => {
        calls++;
        throw new Error('rejected ingress reached the store');
      },
    }),
    calls: () => calls,
  };
}

test('ingress bounds, authentication, trusted IP and no public directory', async () => {
  const store = untouched();
  for (const request of [
    mutation('x'.repeat(8193)),
    mutation(JSON.stringify(body()) + ' '.repeat(8193)),
    mutation(body(), ownerKey, 'wrong-domain'),
    new Request('https://join.example/', { method: 'POST', body: JSON.stringify(body()) }),
    new Request(`https://join.example/${fixed}`, { method: 'PUT' }),
    mutation({ ...body(), unexpected: 'field' }),
    new Request(mutation(body()), {
      body: JSON.stringify(body({ token: 'tampered-after-signing' })),
    }),
  ])
    await refused(await store.handle(request, '127.0.0.1'));
  await refused(await store.handle(mutation(body()), undefined));
  assert.equal(store.calls(), 0);
});

test('a UTF-8 BOM cannot change the bytes whose signature is checked', async () => {
  const store = untouched();
  const q = body();
  const signed = mutation(q);
  await refused(
    await store.handle(new Request(signed, { body: `\ufeff${JSON.stringify(q)}` }), '127.0.0.1'),
  );
  assert.equal(store.calls(), 0);
});

test('resolver refuses provider failure with retry guidance, never ended', async () => {
  const handle = createResolver({
    token: 'fixture',
    pepper,
    fetch: async () => new Response('', { status: 429 }),
  });
  const answer = await handle(
    new Request('https://join.example/acid-acid-acid-acid-acid'),
    '127.0.0.1',
  );
  await refused(answer);
});

test('debug events name codes and store reasons, never foreign text', async () => {
  const seen = async (reply, request = new Request(`https://join.example/${fixed}`)) => {
    const events = [];
    const handle = createResolver({
      token: 'fixture',
      pepper,
      fetch: async () => reply(),
      debug: (e) => events.push(e),
    });
    await handle(request, '127.0.0.1');
    return events;
  };
  const refusing = (reason) => () =>
    Response.json({ result: JSON.stringify({ state: 'unavailable', reason }) });
  assert.deepEqual(await seen(() => new Response('', { status: 500 })), [
    'read:phrase',
    'unavailable:provider_status',
  ]);
  assert.deepEqual(await seen(() => new Response(`{"result": ${fixed}`)), [
    'read:phrase',
    'unavailable:transport_or_decode',
  ]);
  assert.deepEqual(
    await seen(() => {
      throw new Error(`TLS ${fixed}`);
    }),
    ['read:phrase', 'unavailable:transport_or_decode'],
  );
  for (const reason of ['generation', 'lookup_limit', 'pending', 'missing_secret'])
    assert.deepEqual(await seen(refusing(reason)), [
      'read:phrase',
      `store:${reason}`,
      'lookup:unavailable',
      'unavailable:store_refusal',
    ]);
  assert.deepEqual(await seen(refusing(fixed)), [
    'read:phrase',
    'store:refused',
    'lookup:unavailable',
    'unavailable:store_refusal',
  ]);
  assert.deepEqual(await seen(refusing(), mutation('x'.repeat(8193))), ['unavailable:body_limit']);
  assert.deepEqual(await seen(refusing(), new Request('https://join.example/acron-x')), [
    'read:wrong',
  ]);
  // 6,200 letters fit the 8 KiB body, but sealed, as base64url in the store's reply, they do not.
  assert.deepEqual(await seen(refusing(), mutation(body({ token: 'x'.repeat(6200) }))), [
    'unavailable:secret_response_limit',
  ]);
  assert.deepEqual(await seen(refusing('lookup_limit'), mutation(body())), [
    'store:lookup_limit',
    'publish:unavailable',
    'unavailable:store_refusal',
  ]);
});

test('a publication leaves sealed, and only its phrase or its owner opens it', async () => {
  const events = [];
  let given;
  let reply;
  const handle = createResolver({
    token: 'fixture',
    pepper,
    phrase: () => fixed,
    debug: (event) => events.push(event),
    fetch: async (_url, options) => {
      given = JSON.parse(JSON.parse(options.body).at(-1));
      return Response.json({ result: JSON.stringify(reply(given)) });
    },
  });
  const ask = async (request) => {
    const answer = await handle(request, '192.0.2.1');
    return [answer.status, await answer.json()];
  };
  const visit = (name = fixed) => ask(new Request(`https://join.example/${name}`));
  const q = body();
  const opened = { id: q.id, phrase: fixed, state: 'open' };
  const invitation = { state: 'open', token: q.token, page: q.page, until: q.until };
  const open = (fields) => ({ state: 'open', sealed: '', secret: false, plain: false, ...fields });
  // The store answers a publication with what it was given, as store.mjs does.
  reply = (asked) => open({ sealed: asked.sealed });
  assert.deepEqual(await ask(mutation(q)), [200, opened]);
  const published = given;
  assert.equal(published.index, index(fixed));
  for (const text of [fixed, hash(fixed), q.token, 'svrnme.sh'])
    assert.ok(!JSON.stringify(published).includes(text), `the store was given ${text}`);
  await ask(mutation(q));
  assert.notEqual(given.secret, published.secret, 'each sealing has its own nonce');
  // The owner asking again carries no invitation and still reads the phrase.
  reply = () => open({ sealed: published.sealed });
  assert.deepEqual(await ask(mutation({ ...q, action: 'status', token: null })), [200, opened]);
  // Sealed for another group, the phrase does not open: unavailable.
  assert.equal((await ask(mutation(body({ group: 'other' }))))[0], 503);
  assert.deepEqual(events.slice(-2), ['publish:open', 'unavailable:sealed']);
  // The phrase opens its invitation; another phrase's key, or a changed secret, does not.
  reply = () => open({ secret: published.secret });
  events.length = 0;
  assert.deepEqual(await visit(), [200, invitation]);
  assert.deepEqual(events, ['read:phrase', 'lookup:open', 'secret:sealed']);
  assert.equal((await visit('acorn-basil-robin-0043'))[0], 503);
  assert.equal(events.at(-1), 'unavailable:sealed');
  const changed = published.secret.replace(/.$/, (last) => (last === 'A' ? 'B' : 'A'));
  reply = () => open({ secret: changed });
  assert.equal((await visit())[0], 503);
  // A secret found by its index is only unsealed, and an owner's phrase only
  // unsealed: plain text in either place is refused, whatever it names.
  const plain = (page) => JSON.stringify({ token: q.token, page, until: q.until });
  reply = () => open({ secret: plain('https://elsewhere.example') });
  assert.equal((await visit())[0], 503);
  assert.equal(events.at(-1), 'unavailable:sealed');
  reply = () => open({ phrase: 'acorn-basil-robin-0043' });
  assert.equal((await ask(mutation(q)))[0], 503);
  assert.equal(events.at(-1), 'unavailable:sealed');
  // Found by its phrase, a reservation made while the store held invitations reads as it was.
  reply = () => open({ plain: plain(q.page) });
  events.length = 0;
  assert.deepEqual(await visit(), [200, invitation]);
  assert.deepEqual(events, ['read:phrase', 'lookup:open', 'secret:plain']);
});

test('the pepper decides every name and key, and without one nothing is served', async () => {
  let given;
  let reply;
  const under = (secret) =>
    createResolver({
      token: 'fixture',
      pepper: secret,
      phrase: () => fixed,
      fetch: async (_url, options) => {
        given = JSON.parse(JSON.parse(options.body).at(-1));
        return Response.json({ result: JSON.stringify(reply(given)) });
      },
    });
  const q = body();
  reply = (asked) => ({ state: 'open', phrase: '', sealed: asked.sealed, secret: false });
  assert.equal((await under(pepper)(mutation(q), '192.0.2.1')).status, 200);
  const published = given;
  assert.equal(published.index, index(fixed));
  // Another pepper finds the phrase under another name, and opens neither
  // the invitation nor the phrase kept for its owner.
  const other = Buffer.alloc(32, 8).toString('base64url');
  const visit = new Request(`https://join.example/${fixed}`);
  reply = () => ({ state: 'open', phrase: '', sealed: published.sealed, secret: published.secret });
  assert.equal((await under(pepper)(visit, '192.0.2.1')).status, 200);
  assert.equal(given.index, published.index);
  await refused(await under(other)(visit, '192.0.2.1'));
  assert.equal(given.index, index(fixed, other));
  assert.notEqual(given.index, published.index);
  assert.equal((await under(pepper)(mutation(q), '192.0.2.1')).status, 200);
  await refused(await under(other)(mutation(q), '192.0.2.1'));
  // Absent, empty, a byte short, or not base64url: refused before the store.
  for (const secret of [undefined, '', pepper.slice(1), `${pepper.slice(1)}=`]) {
    given = undefined;
    for (const request of [visit, mutation(q)])
      await refused(await under(secret)(request, '192.0.2.1'));
    assert.equal(given, undefined, `${secret}: the store was asked`);
  }
});

test('a lookup is one EVAL of five keys under one hash tag', async () => {
  const sent = [];
  const handle = createResolver({
    token: 'fixture',
    pepper,
    fetch: async (_url, options) => {
      sent.push(JSON.parse(options.body));
      return Response.json({
        result: JSON.stringify({ state: 'ended', phrase: '', secret: false }),
      });
    },
  });
  await handle(new Request(`https://join.example/${fixed}`), '127.0.0.1');
  assert.equal(sent.length, 1);
  const [command] = sent;
  assert.deepEqual(command.slice(0, 2), ['EVAL', SCRIPT]);
  assert.deepEqual(command.slice(2, 9), [
    '5',
    `${PREFIX}:generation`,
    `${PREFIX}:reservations`,
    `${PREFIX}:active`,
    `${PREFIX}:quotas`,
    `${PREFIX}:quota:ip:${hash('127.0.0.1')}`,
    GENERATION,
  ]);
  assert.equal(JSON.parse(command[9]).index, index(fixed));
  assert.equal(command.length, 10);
});

test('whole-response timeout cancels stalled streams and cannot later publish', async (t) => {
  // node:test's mocked setTimeout holds the handler's 8 s bound, so the
  // bound is an order (not before 8000 ms, at it), never a wait.
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let canceled = false;
  let attempts = 0;
  let asked;
  const reached = new Promise((resolve) => (asked = resolve));
  const stalled = createResolver({
    token: 'fixture',
    pepper,
    fetch: async () => {
      attempts++;
      asked();
      return new Response(
        new ReadableStream({
          cancel() {
            canceled = true;
          },
        }),
      );
    },
  });
  let settled = false;
  const answer = stalled(new Request(`https://join.example/${fixed}`), '127.0.0.1').finally(
    () => (settled = true),
  );
  await reached;
  await new Promise((resolve) => setImmediate(resolve));
  t.mock.timers.tick(7999);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(settled, false, 'the whole-response bound is 8000 ms, not less');
  t.mock.timers.tick(1);
  await refused(await answer);
  assert.equal(attempts, 1);
  assert.equal(canceled, true);
});
