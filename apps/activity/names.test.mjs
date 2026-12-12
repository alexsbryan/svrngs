// SPDX-License-Identifier: AGPL-3.0-or-later
// What groups and lends are called: read from svrngs's answers and from the
// file kept of them, and what an ask names that has no name yet.
import assert from 'node:assert/strict';
import test from 'node:test';
import { beside, ids, label, learned, merged, none, read, unknown, written } from './names.mjs';

const HOUSE = 'f15cb92ae0af6d8ce791aece958a434c422e78655edd56955768f9a533606c14';
const SHED = '0a'.repeat(32);
const TELLY = '6mhk2n01ugkxw5959t5n4w8l9jf4ztcamqq2kl1ctsp2qf28wj7t9m7f0djg91';
const RADIO = 'p555h9prv3pkfvczmrm9cwtqwzfu2hg6213f5z09pa52bshj0rbah9hmlm2j4g';
const at = (name) => `http://${name}.localhost:4200/`;

test('a lend’s label is the first word of its address on this computer, and of no other address', () => {
  assert.equal(label(at(TELLY)), TELLY);
  assert.equal(label(`http://${TELLY}.localhost/`), TELLY);
  for (const other of [
    'http://127.0.0.1:4200/',
    'http://localhost:4200/',
    'http://.localhost:4200/',
    `http://${TELLY}.example.com/`,
    'not an address',
    undefined,
    null,
  ])
    assert.equal(label(other), null, String(other));
});

test('the names are each group’s by its id, and each lend’s by the label in its address', () => {
  const groups = {
    key: 'k1me',
    groups: [
      { id: HOUSE, name: 'House', keeps: true },
      // A group svrngs has no name for, and what is not a group at all.
      { id: SHED, name: null },
      { name: 'No id' },
      null,
    ],
  };
  assert.deepEqual(ids(groups), [HOUSE, SHED]);
  const lends = {
    [HOUSE]: {
      namespace: HOUSE,
      lent: [
        { name: 'telly', origin: at(TELLY), person: 'sam', kind: 'jellyfin' },
        // Not reachable from here, so it has no address, and so no label to know it by.
        { name: 'films' },
        { name: '', origin: at('unnamed') },
        null,
      ],
    },
    // A group this computer does not stand in is refused, and has no lends to name.
    [SHED]: { error: `this computer is not in ${SHED}`, kind: 'closed', refused: 'not_in_roster' },
    another: { lent: [{ name: 'radio', origin: at(RADIO) }] },
  };
  assert.deepEqual(learned(groups, lends), {
    groups: new Map([[HOUSE, 'House']]),
    lends: new Map([
      [TELLY, 'telly'],
      [RADIO, 'radio'],
    ]),
  });
  assert.deepEqual(learned({ groups: [] }, {}), none());
});

test('an answer that is not the shape svrngs gives is refused, with what is wrong', () => {
  for (const groups of [null, {}, { groups: 'House' }, []])
    assert.throws(() => ids(groups), {
      message: "svrngs's answer to /v1/groups has no list of groups",
    });
  for (const lends of [null, 'none', [], 7])
    assert.throws(() => learned({ groups: [] }, lends), {
      message: "svrngs's answer to /v1/lends/each is not an answer for each group",
    });
});

test('names learned are added over those known, and say whether anything changed', () => {
  const known = { groups: new Map([[HOUSE, 'House']]), lends: new Map([[TELLY, 'telly']]) };
  const same = merged(known, { groups: new Map([[HOUSE, 'House']]), lends: new Map() });
  assert.equal(same.changed, false);
  assert.deepEqual(same.names, known);
  // A name not told again is kept; one told anew is taken; one new is added.
  const more = merged(known, {
    groups: new Map([[HOUSE, 'Home']]),
    lends: new Map([[RADIO, 'radio']]),
  });
  assert.equal(more.changed, true);
  assert.deepEqual(more.names, {
    groups: new Map([[HOUSE, 'Home']]),
    lends: new Map([
      [TELLY, 'telly'],
      [RADIO, 'radio'],
    ]),
  });
  // Those given are left as they were.
  assert.deepEqual([...known.groups], [[HOUSE, 'House']]);
  assert.equal(known.lends.size, 1);
});

test('an ask names its group, and its lend by a label only when this computer sent it', () => {
  const known = { groups: new Map([[HOUSE, 'House']]), lends: new Map([[TELLY, 'telly']]) };
  const sent = { direction: 'you-asked', group: HOUSE, lend: TELLY };
  const got = { direction: 'asked-of-you', group: HOUSE, lend: 'trees' };
  assert.deepEqual(unknown(known, sent), []);
  assert.deepEqual(unknown(known, got), []);
  assert.deepEqual(unknown(none(), sent), [`group ${HOUSE}`, `lend ${TELLY}`]);
  // An ask of this computer says the lend's own name, which is never looked up.
  assert.deepEqual(unknown(none(), got), [`group ${HOUSE}`]);
  // One the door refused before it knew a group names none.
  assert.deepEqual(unknown(none(), { direction: 'asked-of-you', lend: 'radio' }), []);
  // A name is looked up as a name, never as something every object has.
  assert.deepEqual(unknown(none(), { ...sent, group: 'constructor', lend: 'toString' }), [
    'group constructor',
    'lend toString',
  ]);
});

test('the names file reads back as it was written, and what is not names is refused', () => {
  const known = {
    groups: new Map([[HOUSE, 'House']]),
    lends: new Map([
      [TELLY, 'telly'],
      [RADIO, 'radio'],
    ]),
  };
  const text = written(known);
  assert.equal(
    text,
    `{\n  "groups": {\n    "${HOUSE}": "House"\n  },\n  "lends": {\n    "${TELLY}": "telly",\n    "${RADIO}": "radio"\n  }\n}\n`,
  );
  assert.deepEqual(read(text), known);
  assert.deepEqual(read(written(none())), none());
  assert.equal(beside('events.jsonl'), 'events.jsonl.names.json');
  for (const [bad, why] of [
    ['', 'it is not JSON'],
    ['{"groups":{}', 'it is not JSON'],
    ['null', 'it has no "groups", each name by its id'],
    ['{"lends":{}}', 'it has no "groups", each name by its id'],
    ['{"groups":{},"lends":[]}', 'it has no "lends", each name by its label'],
    [`{"groups":{"${HOUSE}":7},"lends":{}}`, `in "groups", "${HOUSE}" is not a name`],
    [`{"groups":{},"lends":{"${TELLY}":""}}`, `in "lends", "${TELLY}" is not a name`],
  ])
    assert.throws(() => read(bad), { message: why }, bad);
});
