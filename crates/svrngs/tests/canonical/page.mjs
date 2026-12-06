// A computer's list of lends as a page reads it (canonical/lends.rs): one
// release's page as it shipped, built by its own scripts/build-web.sh
// (canonical/page.sh), its web/page/hand.js `holderOf` cut from its text as
// web/tests/hand.test.mjs cuts it, given that build's own wasm, and run on
// each lend of the list. It says whether the page would hand the lend's
// holder as bytes (`raw`), which it does only for a lend on a computer too
// old to take a holder's link (the wasm's `links`).
//
//   node page.mjs <that release's built page> <the list, as /v1/lends answered>
//
// Prints one JSON line a lend. A page whose hand.js declares no `holderOf`,
// or whose wasm does not load, prints `{"never": ...}` alone: the gate says
// never-ran, naming the release.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { runInNewContext } from 'node:vm';

const [site, listFile] = process.argv.slice(2);
const never = (why) => {
  console.log(JSON.stringify({ never: why }));
  process.exit(0);
};
const handFile = join(site, 'page/hand.js');
const hand = readFileSync(handFile, 'utf8');
const at = hand.search(/^async function holderOf\(/m);
if (at < 0) never(`${handFile} declares no holderOf`);
const core = await import(pathToFileURL(join(site, 'wasm/svrngs_web.js')).href).catch((e) =>
  never(`its wasm's glue does not load: ${e}`),
);
try {
  core.initSync({ module: readFileSync(join(site, 'wasm/svrngs_web_bg.wasm')) });
} catch (e) {
  never(`its wasm does not load: ${e}`);
}
const kept = new Map();
// The page's store of a holder by its lend's label (web/store.js `holder`).
const store = {
  holder: async (label, holder) => {
    if (holder === undefined) return kept.get(label);
    kept.set(label, holder);
    return undefined;
  },
};
const holderOf = runInNewContext(`${hand.slice(at, hand.indexOf('\n}\n', at) + 2)}\nholderOf`, {
  store,
  trace: () => {},
  crypto,
});
const { lent } = JSON.parse(readFileSync(listFile, 'utf8'));
for (const lend of lent) {
  const { raw } = await holderOf(core, lend.label, [lend]);
  const { person, name, version } = lend;
  console.log(JSON.stringify({ person, name, version, raw }));
}
