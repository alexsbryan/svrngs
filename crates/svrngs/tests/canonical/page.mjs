// A computer's list of lends as a page reads it (canonical/lends.rs): one
// release's own web/page/hand.js `holderOf`, cut from its text as
// web/tests/hand.test.mjs cuts it, run on each lend of the list. It says
// whether the page would hand the lend's holder as bytes (`raw`), which it
// does only for a lend on a computer too old to take a holder's link.
//
//   node page.mjs <that release's hand.js> <the list, as /v1/lends answered>
//
// Prints one JSON line a lend. A hand.js that declares no `holderOf` prints
// `{"never": ...}` alone: the gate says never-ran, naming the release.
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const [handFile, listFile] = process.argv.slice(2);
const hand = readFileSync(handFile, 'utf8');
const at = hand.search(/^async function holderOf\(/m);
if (at < 0) {
  console.log(JSON.stringify({ never: `${handFile} declares no holderOf` }));
  process.exit(0);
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
// The page's wasm: `links` is svrngs-node version.rs `links` (web/src/lib.rs),
// handed a number as wasm-bindgen hands an Option<u32> (absent is none, else
// the value as u32); `actor` makes the holder's key, which nothing here reads.
const core = {
  links: (version) => version != null && version >>> 0 >= 2,
  actor: () => 'holder',
};
const { lent } = JSON.parse(readFileSync(listFile, 'utf8'));
for (const lend of lent) {
  const { raw } = await holderOf(core, lend.label, [lend]);
  const { person, name, version } = lend;
  console.log(JSON.stringify({ person, name, version, raw }));
}
