// On an Android phone, while the group's name is asked, the page offers
// svrngs's app beside joining in the browser (web/page/phone-app.js): the
// APK on the page host, the browser's install prompt allowed, and the
// same link in svrngs's own scheme, in one line. Nowhere else: not on another phone,
// not before the name is asked, not without a token. Called as a function
// with no DOM, as fallback.test.mjs does. Planted: `shown` true whatever
// the browser, and the iPhone assertion failed.

import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';

register('./pages/layout.mjs', import.meta.url);
const { APK, PhoneApp } = await import('../page/phone-app.js?v=__VERSION__');

// Every string a vnode tree holds, its words and its attributes' values.
const held = (v) =>
  v == null || typeof v === 'boolean'
    ? ''
    : typeof v !== 'object'
      ? String(v)
      : Array.isArray(v)
        ? v.map(held).join('')
        : [
            ...Object.values(v.props ?? {}).filter((p) => typeof p === 'string'),
            held(v.props?.children),
          ].join(' ');

const asked = (fields) =>
  held(
    PhoneApp({
      s: {
        at: { join: 'naming' },
        joining: { token: 'tok_en-1', group: { name: 'House' } },
        android: true,
        ...fields,
      },
      send: () => {},
    }),
  );

test('an Android phone asked its name is offered the app, the page host’s APK and the link in svrngs’s scheme', () => {
  const said = asked({});
  assert.ok(said.includes('To open House in your other apps,'), said);
  assert.ok(said.includes(APK), said);
  assert.equal(APK, 'https://group.svrnme.sh/get/svrngs-android.apk');
  assert.ok(said.includes('svrngs://join/tok_en-1'), said);
  assert.ok(said.includes('allow the install'), said);
  assert.ok(
    !/vpn|tunnel|relay|node|\bkey\b/i.test(said),
    'none of the words DESIGN §1 keeps from people',
  );
  assert.ok(
    asked({ at: { join: 'taken' } }).includes(APK),
    'a taken name asks again, the app still beside it',
  );
});

test('an iPhone, a page not yet asking a name, and a link with no token are offered no app', () => {
  assert.ok(!asked({ android: false }).includes(APK), 'an iPhone');
  assert.ok(!asked({ at: { join: 'asking' } }).includes(APK), 'before the name is asked');
  assert.ok(!asked({ joining: undefined }).includes(APK), 'no link');
});
