// SPDX-License-Identifier: AGPL-3.0-or-later
// page.mjs `said`: what a browser the tests start says of its own internal
// error reaches the run's output, with the site WebKit names on the next line.
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { PassThrough } from 'node:stream';
import test from 'node:test';
import { said } from './page.mjs';

test('WebKit’s internal error and its site are said, and nothing else is', async () => {
  const output = new PassThrough();
  const heard = [];
  said('webkit', output, (line) => heard.push(line));
  // As WTFReportError prints it (WTF Assertions.cpp), among lines of other kinds.
  output.end(
    [
      'libEGL warning: DRI3 not available',
      'ERROR: WebKit encountered an internal error. This is a WebKit bug.',
      'WebLoaderStrategy.cpp(691) : void WebKit::WebLoaderStrategy::internallyFailedLoadTimerFired()',
      'libEGL warning: DRI3 not available',
      '',
    ].join('\n'),
  );
  await once(output, 'end');
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(heard, [
    'page.mjs: the webkit browser says: ERROR: WebKit encountered an internal error. This is a WebKit bug.',
    'page.mjs: the webkit browser says: WebLoaderStrategy.cpp(691) : void WebKit::WebLoaderStrategy::internallyFailedLoadTimerFired()',
  ]);
});

test('a browser with no output to read is said nothing of', async () => {
  const heard = [];
  said('webkit', null, (line) => heard.push(line));
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(heard, []);
});
