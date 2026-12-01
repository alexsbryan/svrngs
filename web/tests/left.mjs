// The browser half of a page left while it streams (crates/svrngs-node/
// tests/browser/left.rs): a lend's own page on a computer, `args.url`,
// under svrngs's session worker, POSTs a question whose answer streams
// forever, reads its first piece and goes on reading, as a chat page reads
// a model's words; then the tab goes to `about:blank`. The Rust half judges
// whether the service's connection closed. This half stays open, its
// browser with it, until `go` arrives on stdin, so its closing frees
// nothing early.
//
//   node web/tests/left.mjs '{"engine": "chromium"|"webkit", "url": "<the lend's origin>"}'
//
// Exit 0 with the JSON line; 3, naming the install command, when Playwright
// or its browser is absent; 1 on anything else.
import { arrived, launch } from './page.mjs';
import { HANG_GUARD_MS } from './timing.mjs';

const args = JSON.parse(process.argv[2]);
const told = new Promise((done) =>
  process.stdin.on('data', (line) => String(line).includes('go') && done(undefined)),
);
const { context, close } = await launch(args.engine);
try {
  const page = await context.newPage();
  await page.goto(args.url);
  await arrived(page);
  const controlled = await page.evaluate(() => navigator.serviceWorker.controller !== null);
  const first = await page.evaluate(async (guard) => {
    const answer = await fetch('/v1/chat/completions', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ stream: true }),
    });
    const reader = /** @type {ReadableStream<Uint8Array>} */ (answer.body).getReader();
    const none = new Promise((done) => setTimeout(() => done(null), guard));
    const piece = await Promise.race([reader.read(), none]);
    // Read on, as long as the page lasts.
    void (async () => {
      for (let read = await reader.read(); !read.done; read = await reader.read());
    })();
    const said = piece ? new TextDecoder().decode(piece.value) : 'no piece within the hang guard';
    return { status: answer.status, piece: said };
  }, HANG_GUARD_MS);
  await page.goto('about:blank');
  const left = page.url();
  await told;
  console.log(JSON.stringify({ controlled, first, left }));
} catch (e) {
  console.error(`the page did not finish: ${e}`);
  process.exitCode = 1;
} finally {
  await close();
  // stdin, read while the Rust half holds it open, would keep this process
  // alive (drive.mjs).
  process.stdin.destroy();
}
