// The home page's twin (docs/CHECKS.md harness 5), with no browser: the
// page's own edge, crates/svrngs-node/src/home/home.js, run in Node as the
// browser runs it, its features imported by home-reading.js FILES, HOME
// started and `Home` drawn by Preact into a document of plain objects, its
// routes answered from recorded answers in the shapes this computer's node
// writes. A reader, never a decider: nothing here says what the page draws
// or which route it asks; a law reads what was drawn (`text`, `all`), what
// was asked (`asked`), and what the page tried to do outside itself
// (`opened`, `copied`, `went`), as data.
//
// The shapes each answer is recorded in, and their writers:
// - GET /v1/groups: `{ groups: Group[], key }`, surface.rs `Held` (group.js `Group`);
// - GET /v1/rail/people?namespace=: `{ people: PeopleRow[] }`, rail.rs `standing_json`;
// - GET /v1/lends?namespace=: group.js `Lends`, surface.rs `lends`, its
//   `unanswered`/`unheard`/`refused` by node.rs `Unlisted`;
// - GET /lent: `{ lent, signing, readers }`, home.rs `lent` (lent-read.js);
//   GET /reaching, home.rs `reached`; GET /update, home.rs `update_check`;
// - GET /join: the borrow links kept here, `[label, lend, from, to, stopped]`
//   each, home.rs `row`;
// - GET and POST /v1/room: `InRoom[]`, room/route.rs, its `said` room.rs `Served::said`;
// - a refusal: its status and `{ error }`, lend.rs `LendRefusal::say`; a
//   lapsed session's 401, session.rs `refused`.
// A route with no recorded answer is answered 404 with its name, and kept
// in `unanswered`, so a law sees what it did not record.

import { register } from 'node:module';

register('./layout.mjs', import.meta.url);

const HOME = new URL('../../../crates/svrngs-node/src/home/', import.meta.url);

// A document of plain objects, as much of one as Preact 11's diff and the
// page's edge touch: elements and words, their attributes, a `value` and
// `checked` set as properties, and listeners a law fires (`press`, `type`).
class Words {
  constructor(data) {
    Object.assign(this, { nodeType: 3, data, parentNode: null });
  }
  get nextSibling() {
    return sibling(this, 1);
  }
  get textContent() {
    return this.data;
  }
  remove() {
    this.parentNode?.removeChild(this);
  }
}
class Element {
  constructor(name, document) {
    Object.assign(this, {
      nodeType: 1,
      localName: name,
      nodeName: name.toUpperCase(),
      namespaceURI: 'http://www.w3.org/1999/xhtml',
      ownerDocument: document,
      parentNode: null,
      childNodes: [],
      attributes: {},
      listeners: {},
      style: { cssText: '', setProperty() {} },
    });
  }
  get firstChild() {
    return this.childNodes[0] ?? null;
  }
  get nextSibling() {
    return sibling(this, 1);
  }
  get textContent() {
    return this.childNodes.map((child) => child.textContent).join('');
  }
  set textContent(words) {
    while (this.firstChild) this.removeChild(this.firstChild);
    if (words) this.appendChild(new Words(words));
  }
  get id() {
    return this.attributes.id ?? '';
  }
  get className() {
    return this.attributes.class ?? '';
  }
  set className(name) {
    this.attributes.class = name;
  }
  get classList() {
    const names = () => this.className.split(' ').filter(Boolean);
    return {
      contains: (name) => names().includes(name),
      toggle: (name, on) => {
        const kept = names().filter((n) => n !== name);
        this.className = (on ? [...kept, name] : kept).join(' ');
      },
    };
  }
  get value() {
    return this.typed ?? this.attributes.value ?? '';
  }
  set value(words) {
    this.typed = String(words);
  }
  get checked() {
    return Boolean(this.ticked);
  }
  set checked(on) {
    this.ticked = Boolean(on);
  }
  // An HTML element's attributes are named in lower case (Preact sets `colSpan`).
  setAttribute(name, value) {
    this.attributes[name.toLowerCase()] = String(value);
  }
  removeAttribute(name) {
    delete this.attributes[name.toLowerCase()];
  }
  getAttribute(name) {
    return this.attributes[name] ?? null;
  }
  addEventListener(type, listener) {
    this.listeners[type.toLowerCase()] = listener;
  }
  removeEventListener(type) {
    delete this.listeners[type.toLowerCase()];
  }
  appendChild(child) {
    return this.insertBefore(child, null);
  }
  insertBefore(child, before) {
    child.parentNode?.removeChild(child);
    const at = before ? this.childNodes.indexOf(before) : -1;
    this.childNodes.splice(at < 0 ? this.childNodes.length : at, 0, child);
    child.parentNode = this;
    return child;
  }
  removeChild(child) {
    const at = this.childNodes.indexOf(child);
    if (at < 0) throw new Error(`removeChild: not a child of <${this.localName}>`);
    this.childNodes.splice(at, 1);
    child.parentNode = null;
    return child;
  }
  remove() {
    this.parentNode?.removeChild(this);
  }
  // The first element under this one a selector names (`select`), and the
  // focus taken, which the document then names (`activeElement`).
  querySelector(selector) {
    return select(this, selector)[0] ?? null;
  }
  focus() {
    this.ownerDocument.activeElement = this;
  }
}
const sibling = (node, step) => {
  const kin = node.parentNode?.childNodes ?? [];
  return kin[kin.indexOf(node) + step] ?? null;
};

// Every element under `root`, in the order a reader meets them.
const under = (root) =>
  root.childNodes.flatMap((child) => (child.nodeType === 1 ? [child, ...under(child)] : []));

// A selector's one compound, `tag#id.class[attr]`, held to an element.
const compound = (part) => {
  const tag = part.match(/^[a-z][a-z0-9]*/)?.[0];
  const ids = [...part.matchAll(/#([\w-]+)/g)].map(([, id]) => id);
  const classes = [...part.matchAll(/\.([\w-]+)/g)].map(([, name]) => name);
  const attrs = [...part.matchAll(/\[([\w-]+)(?:="?([^\]"]*)"?)?\]/g)];
  return (el) =>
    (!tag || el.localName === tag) &&
    ids.every((id) => el.id === id) &&
    classes.every((name) => el.classList.contains(name)) &&
    attrs.every(([, name, value]) =>
      value === undefined ? name in el.attributes : el.attributes[name] === value,
    );
};

// Each element under `root` a selector of compounds names, each compound
// a descendant of the one before it, or a child after `>`.
const select = (root, selector) => {
  const parts = selector
    .trim()
    .split(/\s*(>)\s*|\s+/)
    .filter(Boolean);
  let found = [root];
  for (let i = 0; i < parts.length; i++) {
    const child = parts[i] === '>';
    const holds = compound(parts[child ? ++i : i]);
    found = [
      ...new Set(
        found.flatMap((at) =>
          (child ? at.childNodes : under(at)).filter((el) => el.nodeType === 1 && holds(el)),
        ),
      ),
    ];
  }
  return found;
};

// What a person reads of an element: its words, each run of space one.
export const words = (el) => el.textContent.replace(/\s+/g, ' ').trim();
// An element's words as a person reads them before pressing anything: less
// those of each popover in it, which a browser draws only once its button
// is pressed (home/page/wifi.js `Address`, people.js `Person`).
export const shown = (el) =>
  el.childNodes
    .filter((kid) => kid.attributes?.popover)
    .reduce((all, pop) => all.replace(words(pop), ''), words(el))
    .replace(/\s+/g, ' ')
    .trim();

const EVERY = { 'GET /run': { rows: [] }, 'GET /join': [] };

// One hop of the loop: every microtask queued before it has run. An
// immediate, never a timer, so a law holding the clock (again.test.mjs
// `clock`) holds neither this nor the effects run on it.
const hop = () => new Promise((resolve) => setImmediate(resolve));
// A hang guard, never the condition: a page still owed something this many
// hops on loops, and `settle` fails naming what it is owed.
const HOPS = 10_000;
// The timer a page's twin wraps, kept on its wrapper.
const UNDER = Symbol('the timer under the twin');

let opened = 0;

/**
 * The home page opened at `address`, answered from `answers`: each route,
 * by `METHOD path` (its query too), a recorded body, `{ status, body }`, or
 * a function of the request's body answering either, or a promise of one,
 * which a law may hold unanswered. Answers once its first reads settle.
 */
export async function open(address, answers) {
  const url = new URL(address);
  const twin = ++opened;
  const document = {
    title: '',
    visibilityState: 'visible',
    listeners: {},
    createElement: (name) => new Element(name, document),
    createElementNS: (_space, name) => new Element(name, document),
    createTextNode: (data) => new Words(data),
    getElementById: (id) => select(document.body, `#${id}`)[0] ?? null,
    // Where the focus is is a browser's to say (people.js `Person` asks it
    // as a person's cell goes; web/tests/grouped.mjs walks it): here, nowhere.
    querySelector: () => null,
    addEventListener: (type, listener) => (document.listeners[type] = listener),
  };
  document.body = new Element('body', document);
  // A page as opened: nothing focused, so the body, as a browser says it.
  document.activeElement = document.body;
  document.body.className = 'layout-b';
  // home/index.html's #home, the one place the edge draws into.
  document.body.appendChild(document.createElement('main')).setAttribute('id', 'home');

  const page = { asked: [], unanswered: [], opened: [], copied: [], went: [] };
  // What the page waits on that the twin owes it, each by name: a request
  // not yet answered, a body not yet read, the effects Preact runs after a
  // frame. An answer a law holds (a promise it has not given) is the law's
  // to give, so it is owed again only once given.
  const owed = new Set();
  const owe = (what) => {
    const debt = { what };
    owed.add(debt);
    return () => owed.delete(debt);
  };
  const answer = async (method, path, body) => {
    const key = `${method} ${path}`;
    page.asked.push(body === undefined ? [method, path] : [method, path, body]);
    let paid = owe(`an answer to ${key}`);
    // Two reads every page makes, answered as a computer with none of
    // them has them: no job kept, and no library's link kept (home.rs
    // `borrowed`).
    let given = answers[key] ?? EVERY[key];
    if (given === undefined) {
      page.unanswered.push(key);
      given = { status: 404, body: { error: `no recorded answer for ${key}` } };
    }
    try {
      if (typeof given === 'function') given = given(body);
      if (typeof given?.then === 'function') {
        paid();
        try {
          given = await given;
        } finally {
          paid = owe(`an answer to ${key}`);
        }
      }
    } finally {
      // The answer is the page's from here: what it does with it runs in
      // the microtasks before the next hop.
      paid();
    }
    const { status, body: out } =
      given && typeof given === 'object' && 'status' in given
        ? given
        : { status: 200, body: given };
    return {
      ok: status >= 200 && status < 300,
      status,
      json: async () => {
        const read = owe(`the body of ${key}`);
        try {
          return out === undefined ? Promise.reject(new Error('no body')) : out;
        } finally {
          read();
        }
      },
    };
  };
  // Node 21 on gives globalThis a `navigator` with a getter alone, so it is
  // defined over, not assigned (configurable, as Node's is).
  Object.defineProperty(globalThis, 'navigator', {
    value: {
      platform: 'MacIntel',
      clipboard: { writeText: async (text) => void page.copied.push(text) },
    },
    configurable: true,
    writable: true,
  });
  // The window's own listeners, its focus and blur (ui/view.js `onBack`).
  const windowed = {};
  Object.assign(globalThis, {
    window: globalThis,
    addEventListener: (type, listener) => (windowed[type] ??= []).push(listener),
    document,
    location: {
      ...Object.fromEntries(
        ['href', 'origin', 'pathname', 'search', 'hash'].map((k) => [k, url[k]]),
      ),
      assign: (to) => page.went.push(['assign', String(to)]),
      reload: () => page.went.push(['reload']),
    },
    history: { replaceState: (_s, _t, to) => page.went.push(['replace', String(to)]) },
    open: (to, target) => void page.opened.push([String(to), target]),
    requestAnimationFrame: (run) => setTimeout(run, 0),
    cancelAnimationFrame: (id) => clearTimeout(id),
    fetch: async (path, init = {}) => {
      const body = init.body === undefined ? undefined : JSON.parse(init.body);
      return answer(init.method ?? 'GET', String(path), body);
    },
  });
  // Preact runs a render's effects after the next frame (vendor/hooks.js,
  // its `options.requestAnimationFrame`, the hook preact/test-utils sets):
  // here on the next hop, owed until run. Set on this page's own Preact,
  // the module its pages import, before any of them is.
  const { options } = await import(
    new URL(`../../vendor/preact.js?v=__VERSION__&twin=${twin}`, import.meta.url).href
  );
  // A timer due now is the page's next turn, owed until it runs or is
  // cleared: ui/shelf.js `after` at 0 ms reads the group again so, and
  // visit.js `wait` for a Stop answered with no `ts_unix`. Due now is a
  // wait that is no number, under 1 ms or past a 32-bit int, which Node
  // runs at 1 ms. One that waits on the clock is the law's to wait for.
  // The timers wrapped are the ones on the window as the page opens, a
  // law's held clock among them (again.test.mjs `clock`), never an
  // earlier page's twin.
  const timers = {
    set: globalThis.setTimeout[UNDER] ?? globalThis.setTimeout,
    clear: globalThis.clearTimeout[UNDER] ?? globalThis.clearTimeout,
  };
  const due = new Map();
  const setTimeout = (run, wait = 0, ...args) => {
    const ms = Number(wait);
    if (ms >= 1 && ms <= 2 ** 31 - 1) return timers.set(run, wait, ...args);
    const ran = owe('a timer the page set for its next turn');
    const id = timers.set(() => (ran(), due.delete(id), run(...args)), 0);
    due.set(id, ran);
    return id;
  };
  const clearTimeout = (id) => {
    due.get(id)?.();
    due.delete(id);
    return timers.clear(id);
  };
  Object.assign(globalThis, {
    setTimeout: Object.assign(setTimeout, { [UNDER]: timers.set }),
    clearTimeout: Object.assign(clearTimeout, { [UNDER]: timers.clear }),
  });
  options.requestAnimationFrame = (run) => {
    const ran = owe("the effects of Preact's last render");
    setImmediate(() => {
      ran();
      run();
    });
  };
  // ui/trace.js keeps each line on `window.__lines` and says it at debug,
  // which a law reads, not its output.
  console.debug = () => {};
  // home.js and every module it imports anew for each page (layout.mjs).
  await import(new URL(`home.js?v=__VERSION__&twin=${twin}`, HOME).href);
  const root = document.getElementById('home');
  Object.assign(page, {
    document,
    root,
    lines: () => [...(globalThis.__lines ?? [])],
    all: (selector) => select(document.body, selector),
    text: (selector = '#home') => page.all(selector).map(words),
    // The page come to rest: after a hop, the twin owes it nothing. Every
    // request is answered and its body read, but those a law holds, and
    // every render's effects have run; what the page does with each runs
    // in microtasks, all run before a hop ends. What it waits on the
    // clock for (a screen's next read, a retry) is not owed: a law waits
    // for that itself.
    settle: async () => {
      for (let hops = 0; hops < HOPS; hops++) {
        await hop();
        if (!owed.size) return page;
      }
      const waits = [...owed].map((debt) => debt.what).join('; ');
      throw new Error(`the page never came to rest in ${HOPS} hops, still owed: ${waits}`);
    },
    // A button or link pressed, by its selector and the words it holds.
    press: (selector, holding = '') => {
      const el = page.all(selector).find((at) => words(at).includes(holding));
      if (!el) throw new Error(`nothing to press: ${selector} holding ${holding}`);
      // As a browser does: a link not taken by the page is followed, and a
      // button in a form sends it, which the form's address takes if the
      // page does not.
      const form = ancestor(el, 'form');
      if (fire(el, 'click')) {
        if (el.localName === 'a')
          page.went.push(['link', el.attributes.href, el.attributes.target]);
        else if (form && el.localName === 'button' && el.attributes.type !== 'button')
          if (fire(form, 'submit')) page.went.push(['submit', form.attributes.action]);
      }
      return page.settle();
    },
    // Words typed into a field, as a person types them.
    type: (selector, value) => {
      const [el] = page.all(selector);
      if (!el) throw new Error(`nothing to type in: ${selector}`);
      el.value = value;
      fire(el, 'input');
      fire(el, 'change');
      return page.settle();
    },
    // The `nth` box a selector names ticked, or unticked, as a person does.
    tick: (selector, nth = 0) => {
      const el = page.all(selector)[nth];
      el.checked = !el.checked;
      fire(el, 'change');
      fire(el, 'click');
      return page.settle();
    },
    // Its window behind another app's, then in front again, as a computer
    // says it: a blur and a focus, the tab never hidden.
    focused: () => {
      for (const type of ['blur', 'focus'])
        for (const listener of windowed[type] ?? []) listener({ type });
      return page.settle();
    },
    // Hidden, then shown again, as a person comes back to the tab.
    shown: () => {
      for (const state of ['hidden', 'visible']) {
        document.visibilityState = state;
        document.listeners.visibilitychange?.({ type: 'visibilitychange' });
      }
      return page.settle();
    },
  });
  // Its features' modules load as a browser loads them, off the loop: the
  // page has started once it has drawn into #home.
  for (let waited = 0; !root.childNodes.length; waited += 5) {
    if (waited > 10_000) throw new Error('the home page drew nothing in 10 s');
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
  return page.settle();
}

const ancestor = (el, name) =>
  !el ? null : el.localName === name ? el : ancestor(el.parentNode, name);

// An event as Preact's handler is handed it, carried up to each element
// that listens for it, as a browser carries it: whether nothing prevented
// what the browser does next.
function fire(el, type) {
  const event = {
    type,
    target: el,
    defaultPrevented: false,
    preventDefault() {
      event.defaultPrevented = true;
    },
    stopPropagation() {},
  };
  for (let at = el; at; at = at.parentNode) {
    const listener = at.listeners?.[type];
    if (listener) listener.call(at, Object.assign(event, { currentTarget: at }));
  }
  return !event.defaultPrevented;
}
