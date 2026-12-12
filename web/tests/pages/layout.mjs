// The sites' layout, for node: the pages' modules import each other as they
// are served, `/ui/`, `/vendor/` and `/page/` side by side on each page
// (scripts/build-web.sh; home.rs `served`), while in the source tree `ui/`
// is crates/svrngs-node/src/home/ui/ and `vendor/` is web/vendor/.
// A test registers this (`register('./pages/layout.mjs', import.meta.url)`)
// before it imports a page's module, and each relative import resolves where
// the file is kept. The bytes are the ones served, `?v=__VERSION__` kept.

const UI = '/crates/svrngs-node/src/home/ui/';
const KEPT = [
  ['/crates/svrngs-node/src/home/vendor/', '/web/vendor/'],
  ['/web/ui/', UI],
  // question.js and contract.js are served beside app.js on the phone, kept with the home page.
  ['/web/question.js', '/crates/svrngs-node/src/home/question.js'],
  ['/web/contract.js', '/crates/svrngs-node/src/home/contract.js'],
];

// A module a page of the home page's twin imports (twin.mjs) carries that
// page's number, as its importer does, so each page loads its modules, and
// the state some keep as they load (wifi.js ROOM), anew, as a browser does.
//
// Each of the pages' own .js files is said to be a module, as a browser
// takes it. Left for Node to tell, a file no package.json types is read as
// CommonJS first and then as a module, and an `import()` in it then names
// its importer by path, its query dropped, so what it imports carried
// neither the page's number nor its cut (Node v24.22.3; home.js's imports
// of its parts, 2026-12-04).
export async function resolve(spec, ctx, next) {
  const got = await placed(spec, ctx, next);
  const own = got.url.startsWith('file:') && !got.url.includes('/node_modules/');
  return own && /\.js(\?|$)/.test(got.url) ? { ...got, format: 'module' } : got;
}
async function placed(spec, ctx, next) {
  if (!spec.startsWith('.') || !ctx.parentURL?.startsWith('file:')) return next(spec, ctx);
  const url = new URL(spec, ctx.parentURL);
  for (const [served, kept] of KEPT) url.pathname = url.pathname.replace(served, kept);
  const twin = new URL(ctx.parentURL).searchParams.get('twin');
  if (twin) url.searchParams.set('twin', twin);
  // A twin's `cut` file fails to import, as a browser says a module whose
  // fetch a restart cut off; every other carries the cut on.
  const cut = new URL(ctx.parentURL).searchParams.get('cut');
  if (cut && url.pathname.endsWith(`/page/${cut}.js`))
    throw new TypeError(`Failed to fetch dynamically imported module: ${url.pathname}`);
  if (cut) url.searchParams.set('cut', cut);
  return next(url.href, ctx);
}
