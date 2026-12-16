// SPDX-License-Identifier: AGPL-3.0-or-later
// The phone's page, its edge: served as /app.js (scripts/build-web.sh),
// where the browser tests find ./wasm/ and ./store.js from the module's
// address. What no state can hold stays here: the browser read once into
// PAGE's first state, the worker's registration, an address changed in
// place, and the wasm, whose init is the first effect, run after this
// module has ended, never awaited at its top: WebKit wedged the tab for
// good when a person left while the module awaited the wasm's fetch.
// Everything else is PAGE's (web/page/page.js), drawn into
// web/index.html's #page.
import init, { trace_iroh } from './wasm/svrngs_web.js?v=__VERSION__';
import * as store from './store.js?v=__VERSION__';
import { trace } from './ui/trace.js?v=__VERSION__';
import { html, onBack, render, whileShown } from './ui/view.js?v=__VERSION__';
import { machine } from './ui/machine.js?v=__VERSION__';
import { Page, compose } from './page/page.js?v=__VERSION__';
import * as acts from './page/acts.js?v=__VERSION__';
import * as among from './page/among.js?v=__VERSION__';
import * as ask from './page/ask.js?v=__VERSION__';
import * as borrow from './page/borrow.js?v=__VERSION__';
import * as computer from './page/computer.js?v=__VERSION__';
import { windowsRelease } from './page/windows-release.js?v=__VERSION__';
import * as door from './page/door.js?v=__VERSION__';
import * as enter from './page/enter.js?v=__VERSION__';
import * as index from './page/index.js?v=__VERSION__';
import * as join from './page/join.js?v=__VERSION__';
import * as shelf from './page/shelf.js?v=__VERSION__';
import * as uses from './page/uses.js?v=__VERSION__';
import * as visit from './page/visit.js?v=__VERSION__';
/** @import { Flow } from './page/page.js?v=__VERSION__' */

// The wasm by its one URL, from the cache the worker reads it from too
// (store.js `runtime`); then the address's fragment, to open.
/** @type {Flow} */
const edge = {
  io: {
    init: () =>
      init({ module_or_path: store.runtime() }).then(() => {
        try {
          const iroh = localStorage.getItem('svrngs-iroh');
          if (iroh) trace_iroh(iroh);
        } catch {}
        return { type: 'start', fragment: location.hash.slice(1) };
      }),
  },
};
const parts = compose({
  edge,
  enter,
  computer,
  join,
  ask,
  index,
  door,
  shelf,
  visit,
  among,
  acts,
  uses,
  borrow,
});
const page = machine(
  'PAGE',
  parts,
  parts.first({
    fine: matchMedia('(pointer: fine)').matches,
    windows: /Windows/.test(navigator.userAgent),
    android: /Android/.test(navigator.userAgent),
    windowsRelease,
    // iPhone Safari's own: false outside a Home Screen web app, absent in
    // every other browser (web/page/name-form.js `NameForm`), so no lib declares it.
    standalone: /** @type {Navigator & { standalone?: boolean }} */ (navigator).standalone,
  }),
  [{ run: 'init', failed: 'failed' }],
);
// web/index.html holds #page.
render(
  html`<${Page} parts=${parts} store=${page} />`,
  /** @type {HTMLElement} */ (document.getElementById('page')),
);

// Back on screen, and while it stays there, the group is read again
// (web/page/enter.js `shown`).
onBack(() => page.dispatch({ type: 'shown' }));
whileShown(() => page.dispatch({ type: 'shown' }));
// An address typed or tapped on this page is a new fragment on the same
// page, which the browser opens without loading it, so it is loaded here.
window.addEventListener('hashchange', () => {
  trace('PAGE: the address changed here, so the page opens it');
  location.reload();
});
if ('serviceWorker' in navigator) {
  // Before the worker registers, so its first `controllerchange` is heard.
  store.reloadsOnUpdate(navigator.serviceWorker, location);
  window.addEventListener('load', () => {
    const registered = navigator.serviceWorker.register('./sw.js', { type: 'module' });
    registered.catch((error) => trace(`PAGE: the service worker did not register: ${error}`));
    // A phone left on this page is resumed, not reloaded, so it never asks
    // whether a newer build exists. Ask as it comes back on screen, or a
    // computer's window to the front (ui/view.js `onBack`): a worker that
    // installs then has it load again on the build it kept (store.js
    // `reloadsOnUpdate`).
    onBack(() =>
      registered
        .then((registration) => registration.update())
        .catch((error) => trace(`PAGE: no update check: ${error}`)),
    );
  });
}
