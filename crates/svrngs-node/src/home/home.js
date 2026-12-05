// SPDX-License-Identifier: AGPL-3.0-or-later
// The home page's edge, served at /home.js (home.rs `served`): it imports
// each feature's file (home-reading.js FILES), starts HOME with the groups'
// first read, draws the page (home-page.js `Home`) into
// home/index.html's #home, keeps the address to the page drawn, and
// reads the groups again when the page is back in front (ui/view.js
// `onBack`).
//
// It imports every file once it runs, none before, so a file that does not
// load stops none of this: the page says so and loads again once svrngs
// answers (the `.catch`). A file falls short when a restart cuts it off,
// and when the browser ends the session worker's process as the file is
// asked: WebKit then asks the network for it itself, with no proof, and
// svrngs refuses it (home.rs `only_itself`), the session and svrngs fine.
/** @import { Effect, Flows } from './page/home-reading.js?v=__VERSION__' */

// The epoch of the svrngs this tab last loaded the page again under, for a
// file that did not load; forgotten once the page loads whole.
const AGAIN = 'svrngs-home-again';

// Never awaited at the module's top, as the phone's web/app.js is not: a
// page left while its module still awaited, then opened again, spun
// WebKit's module loader at most of a core and never loaded (its
// cpu_resource reports, JSModuleLoader::evaluate from a microtask).
Promise.all([
  import('./ui/trace.js?v=__VERSION__'),
  import('./ui/view.js?v=__VERSION__'),
  import('./ui/machine.js?v=__VERSION__'),
  import('./page/home-reading.js?v=__VERSION__'),
  import('./page/home-page.js?v=__VERSION__'),
  import('./page/groups-left.js?v=__VERSION__'),
  import('./page/grouped.js?v=__VERSION__'),
])
  .then(async ([{ trace }, view, { machine }, reading, { Home }, { GroupsLeft }, { address }]) => {
    const { html, onBack, render } = view;
    const { FILES, HOME, first } = reading;
    const mods = await Promise.all(FILES.map((file) => import(`./page/${file}.js?v=__VERSION__`)));
    sessionStorage.removeItem(AGAIN);
    // Each module imported by its name in FILES, so each name is there.
    const flows = /** @type {Flows} */ (
      Object.fromEntries(FILES.map((file, i) => [file, mods[i]]))
    );
    const places = Object.assign({ left: GroupsLeft }, ...mods.map((flow) => flow.view));
    const store = machine(
      'HOME',
      HOME(flows),
      first(location),
      /** @type {Effect[]} */ ([{ run: 'groups', n: 1, failed: 'unread' }]),
    );
    const { grouped } = store.get();
    document.body.classList.toggle('layout-b', grouped);
    trace(`HOME: layout ${grouped ? 'b' : 'a'}`);
    // The address is the page drawn, less what was done here, which is
    // said once: a reload, or the page opened again, says it no more.
    // Replaced, never pushed: a write here is no place the person went,
    // and the page draws nothing anew on Back (it has no `popstate`), so
    // Back goes where they were before, not to the page the write was
    // made on, such as the group they left.
    let shown = store.get().q;
    const kept = () => {
      const to = grouped ? address(shown.view, shown.group) : `${location.pathname}?ui=a`;
      trace(`HOME: ${store.get().at.said} said, once, so the address is ${to}`);
      history.replaceState(null, '', to);
    };
    if (store.get().at.said !== 'none') kept();
    // A write here moves the page (HOME's `again`, with its `q`), and the
    // address with it.
    store.subscribe(() => {
      if (store.get().q === shown) return;
      shown = store.get().q;
      kept();
    });
    // home/index.html holds #home, as it does where its files fail below.
    render(
      html`<${Home} store=${store} flows=${flows} places=${places} />`,
      /** @type {HTMLElement} */ (document.getElementById('home')),
    );
    onBack(() => store.dispatch({ type: 'visible' }));
  })
  .catch(async (error) => {
    // Neither ui/trace.js nor ui/view.js may have loaded: said with neither.
    const trace = globalThis.__trace ?? console.debug;
    trace(`HOME: its files did not load: ${error}`);
    const home = /** @type {HTMLElement} */ (document.getElementById('home'));
    home.textContent = `This computer cannot read your groups: ${error.message}`;
    // Loaded again once svrngs answers, each half second for a minute, and
    // once under each epoch: one a start draws (session.rs `Sessions::new`)
    // after a restart's cut, or the same after a file WebKit asked with no
    // worker. A file failing again under an epoch it was loaded again for
    // would fail each time: the words stay.
    for (let turn = 0; turn < 120; turn++) {
      await new Promise((resolve) => setTimeout(resolve, 500));
      const answer = await fetch('/svrngs-session-epoch', { cache: 'no-store' }).catch(() => null);
      if (!answer?.ok) continue;
      const now = await answer.text();
      if (sessionStorage.getItem(AGAIN) === now)
        return trace('HOME: loaded again under this svrngs already, so the words stay');
      sessionStorage.setItem(AGAIN, now);
      return location.reload();
    }
    trace('HOME: svrngs did not answer in a minute, so the words stay');
  });
