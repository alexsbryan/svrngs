// A terminal's words as a picture, for the changelog (install-pictures.sh):
// the text file named first, drawn as a terminal draws it, light on dark in
// the system's monospace, kept as the PNG named second.
//
//   node crates/svrngs/tests/terminal.mjs <words.txt> <picture.png>
import { readFileSync } from 'node:fs';
import { launch } from '../../../web/tests/page.mjs';

const [words, picture] = process.argv.slice(2);
if (!words || !picture) {
  console.error('node terminal.mjs <words.txt> <picture.png>');
  process.exit(2);
}
const text = readFileSync(words, 'utf8').trimEnd();
const { context, close } = await launch('chromium', { unopened: true });
const page = await context.newPage();
await page.setViewportSize({ width: 1100, height: 200 });
await page.setContent('<pre></pre>');
await page.evaluate((said) => {
  Object.assign(document.body.style, { margin: '0', background: '#1e1e1e' });
  const pre = document.querySelector('pre');
  pre.textContent = said;
  Object.assign(pre.style, {
    margin: '0',
    padding: '20px 24px',
    color: '#e8e8e8',
    font: '15px/1.45 ui-monospace, Menlo, monospace',
    whiteSpace: 'pre-wrap',
    overflowWrap: 'anywhere',
  });
}, text);
await page.screenshot({ path: picture, fullPage: true });
await close();
