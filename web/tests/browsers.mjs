// SPDX-License-Identifier: AGPL-3.0-or-later
// One browser of each engine for a run of browser tests
// (crates/svrngs-node/tests/browser/harness.rs `browsers`): each test's
// driver connects to it and opens a context of its own (page.mjs `launch`),
// so a run starts two browsers where it started one a test, each as
// page.mjs `starting` has it start. Prints their
// addresses as one line, {"chromium": "<ws>", "webkit": "<ws>", "proxy":
// "<http>"}, the proxy every context reaches the page's names through
// (page.mjs `proxied`), and closes
// both when its stdin ends, as the test binary that started it exits.
//
//   node web/tests/browsers.mjs

import { createInterface } from 'node:readline';
import { chromium, webkit } from 'playwright';
import { IGNORING, proxied, starting } from './page.mjs';

const types = { chromium, webkit };
const options = { chromium: { ...starting(chromium), args: IGNORING }, webkit: starting(webkit) };
let ending = false;
const servers = {};
// A browser that exits before stdin ends crashed (a Chromium CHECK, a
// SIGSEGV: ~/Library/Logs/DiagnosticReports/chrome-headless-shell-
// 2026-11-23-134118.ips, -2026-11-25-145645.ips), and every test after it
// then failed to connect, 15 of 24 scenes. It starts again at the address
// it had, the one each driver is given: the tests driving it as it
// crashed fail, and the tests after find it there.
// On 127.0.0.1, which its address then names: `localhost` reached ::1
// first on Windows, where the server did not listen (ECONNREFUSED ::1,
// run 46498345419).
async function serve(name, at) {
  const server = await types[name].launchServer({ ...options[name], host: '127.0.0.1', ...at });
  const url = new URL(server.wsEndpoint());
  if (at) console.error(`browsers.mjs: the run's ${name} is back at ${url}`);
  ended(name, server.process().stderr);
  server.on('close', (code, signal) => {
    if (ending) return;
    console.error(
      `browsers.mjs: the run's shared ${name} crashed (exit ${code}, signal ${signal}), failing any test driving it; starting it again at ${url} for the tests after`,
    );
    servers[name] = serve(name, { port: Number(url.port), wsPath: url.pathname }).catch((e) =>
      console.error(
        `browsers.mjs: the run's ${name} did not start again, so no test after can drive it: ${e}`,
      ),
    );
  });
  return server;
}
// A process of the browser's that ends while the browser goes on, a page's,
// a worker's or its network's, fails every test using it at that moment,
// and Playwright says so only of a page's (`page.on('crash')`): three
// WebKit tests failed together with no line saying why, "Service Worker
// context closed" in one. Each line of the browser's own output that names
// a process ending is said here, with WebKit's process log on Linux
// (page.mjs `starting`). Whether WebKit writes one there for a worker's
// process is not yet seen: a web process killed 45 s into the step, by
// `pgrep -n`, printed nothing. A page's process ending its driver says
// (page.mjs `watched`); the plant of both is page.mjs `planted`.
const ENDED = /terminat|unresponsive|\b(crash(ed|es)?|killed)\b/i;
/** @param {string} name @param {import('node:stream').Readable | null} output */
function ended(name, output) {
  if (!output) return;
  createInterface({ input: output }).on('line', (line) => {
    if (ENDED.test(line)) console.error(`browsers.mjs: the run's ${name} says: ${line}`);
  });
}
// What an engine lacks of what the page needs, asked of a page of its own
// at a secure origin (`PROBE`, served by the route here, so it has
// IndexedDB): Ed25519 keys as the page keeps them, a private key imported
// as a JWK, kept in IndexedDB, read back and signed with (web/sign.js
// `answered`), and RTCPeerConnection, its direct path's. Playwright's
// WebKit on Windows refused the page's every signature ("SIGN: refused:
// The operation is not supported", run 46579519201) though it imports and
// signs (runs 46596187921, 46607549033, the probe without IndexedDB), and
// has no RTCPeerConnection (run 46550434905); a test needing one there
// says it could not judge (harness.rs `unable`). Only NotSupportedError
// counts as lacking: anything else, the probe's own failure among them,
// lacks nothing, said, and the tests run. The key's seed is 32 sevens.
const PROBE = 'https://probe.invalid/';
async function lacking(name) {
  const browser = await types[name].connect(servers[name].wsEndpoint());
  try {
    const page = await browser.newPage();
    await page.route(PROBE, (r) =>
      r.fulfill({ contentType: 'text/html', body: '<!doctype html>' }),
    );
    await page.goto(PROBE);
    return await page.evaluate(async () => {
      const lacks = typeof RTCPeerConnection === 'function' ? [] : ['RTCPeerConnection'];
      const d = 'BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc';
      const jwk = {
        kty: 'OKP',
        crv: 'Ed25519',
        d,
        x: '6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw',
      };
      const kept = (/** @type {CryptoKey} */ key) =>
        new Promise((done, failed) => {
          const open = indexedDB.open('probe', 1);
          open.onupgradeneeded = () => open.result.createObjectStore('keys');
          open.onerror = () => failed(open.error);
          open.onsuccess = () => {
            try {
              const keys = open.result.transaction('keys', 'readwrite').objectStore('keys');
              keys.put(key, 'k');
              const got = keys.get('k');
              got.onsuccess = () => done(got.result);
              got.onerror = () => failed(got.error);
            } catch (e) {
              failed(e);
            }
          };
        });
      const signed = async () => {
        const key = await crypto.subtle.importKey('jwk', jwk, 'Ed25519', false, ['sign']);
        await crypto.subtle.sign('Ed25519', key, new Uint8Array([1]));
        await crypto.subtle.sign('Ed25519', await kept(key), new Uint8Array([1]));
      };
      const refused = await signed().then(
        () => null,
        (/** @type {Error} */ e) => e.name,
      );
      return refused === 'NotSupportedError' ? [...lacks, 'Ed25519'] : lacks;
    });
  } catch (e) {
    console.error(
      `browsers.mjs: ${name} could not be asked what it lacks, so it lacks nothing: ${e}`,
    );
    return [];
  } finally {
    await browser.close();
  }
}
for (const name of Object.keys(types)) servers[name] = await serve(name);
const lacks = { chromium: await lacking('chromium'), webkit: await lacking('webkit') };
console.error(`browsers.mjs: what each engine lacks of the page's needs: ${JSON.stringify(lacks)}`);
console.log(
  JSON.stringify({
    chromium: servers.chromium.wsEndpoint(),
    webkit: servers.webkit.wsEndpoint(),
    proxy: await proxied(),
    lacks,
  }),
);
process.stdin.on('end', () => {
  ending = true;
  const closing = Object.values(servers).map(async (s) => (await s)?.close());
  Promise.all(closing).then(() => process.exit(0));
});
process.stdin.resume();
