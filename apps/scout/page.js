// SPDX-License-Identifier: AGPL-3.0-or-later
// Scout's page (page.html): its own file, so a policy of script-src 'self'
// runs it. Everything a search or a model wrote is drawn as text, node by
// node; a link goes only to an http or https address.

const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
const svg = (tag, attrs) => {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  return node;
};
const link = (url, props, ...children) => {
  const ok = /^https?:\/\//.test(url);
  return el(
    ok ? 'a' : 'span',
    ok ? { href: url, rel: 'noopener noreferrer', ...props } : props,
    ...children,
  );
};
const ago = (iso) => {
  const mins = Math.round((Date.now() - new Date(iso)) / 60000);
  if (mins < 60) return `${Math.max(mins, 1)} min ago`;
  return mins < 1440 ? `${Math.round(mins / 60)} h ago` : new Date(iso).toLocaleDateString();
};

let running = null; // the AbortController of the search in flight
let shown = null; // the result on the page

let lender = false; // whether this is its lender, at its own address

// Its lender's settings, filled from what is saved; open at once when something is missing.
async function settings(open) {
  const saved = await (await fetch('settings', { cache: 'no-store' })).json();
  for (const input of $('set').elements) {
    if (!input.name) continue;
    if (input.name !== 'searchKey') input.value = saved[input.name] ?? '';
    else input.placeholder = saved.searchKey ? 'set: type a new one to change it' : 'tvly-…';
  }
  $('settings').hidden = false;
  $('settings').open = open;
}
$('set').addEventListener('submit', async (e) => {
  e.preventDefault();
  const sent = Object.fromEntries(new FormData($('set')));
  const r = await fetch('settings', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(sent),
  });
  $('set-said').textContent = r.ok ? 'Saved.' : `Not saved: ${(await r.json()).error}.`;
  $('set').elements.searchKey.value = '';
  $('settings').hidden = r.ok;
  await standing();
  $('settings').open = true;
});
$('try').addEventListener('click', async () => {
  $('set-said').textContent = 'Asking the model for one small answer…';
  const t = await (await fetch('settings/try', { method: 'POST' })).json();
  $('set-said').textContent = t.ok
    ? `${t.name} answered in ${t.seconds} s. A search’s results are much longer to read: give it several times that.`
    : `No answer after ${t.seconds} s: ${t.why}.`;
});

async function standing() {
  try {
    const r = await fetch('scout.json', { cache: 'no-store' });
    if (!r.ok) throw new Error(`${r.status}`);
    const s = await r.json();
    // Not ready: say why before a question is typed, and where its lender sets it up.
    const why =
      (!s.keyed && 'Scout has no search key yet, so it can’t search.') ||
      (!s.model && 'Scout’s model isn’t answering, so it can’t read what a search finds.');
    for (const at of document.querySelectorAll('.home')) at.textContent = s.home;
    $('unready').hidden = !why;
    $('unready-why').textContent = why || '';
    $('unready-friend').hidden = s.owner;
    $('q').disabled = $('ask').querySelector('button').disabled = !!why;
    if (s.owner && $('settings').hidden) await settings(!!why);
    lender = s.owner;
    if (why) {
      $('standing').textContent = s.owner ? 'Set it up below.' : '';
      return;
    }
    const parts = [];
    if (s.each !== null) parts.push(`You: ${s.yours} of ${s.each} searches today`);
    if (s.budget !== null) parts.push(`everyone: ${s.spent} of ${s.budget}`);
    parts.push(`Its lender’s computer and ${s.search} read what you search`);
    $('standing').textContent = s.ended ? `${s.ended}.` : `${parts.join(' · ')}.`;
    $('standing').classList.toggle('over', !!s.ended);
  } catch (e) {
    $('standing').textContent = `The lender's computer did not answer (${e.message}).`;
    $('standing').classList.add('over');
  }
}

async function shelf() {
  try {
    const kept = await (await fetch('kept', { cache: 'no-store' })).json();
    $('kept').hidden = kept.length === 0;
    $('kept')
      .querySelector('ul')
      .replaceChildren(
        ...kept.map((k) =>
          el(
            'li',
            {},
            el('a', { href: `#kept=${encodeURIComponent(k.id)}` }, k.question),
            el('span', { className: 'dim' }, ` · ${k.by}, ${ago(k.at)}`),
          ),
        ),
      );
  } catch {
    $('kept').hidden = true;
  }
}

// A step of the search, in a person's words.
function said(s) {
  if (s.step === 'planned')
    return s.unplanned ? `No plan (${s.unplanned}): searching your words as they are.` : null;
  if (s.step === 'searching') return `Searching: ${s.q}`;
  if (s.step === 'found') return null;
  if (s.step === 'failed') return `“${s.q}” failed: ${s.why}.`;
  if (s.step === 'out') return `Stopped before “${s.q}”: ${s.why}.`;
  if (s.step === 'reading') return `Reading ${s.count} results…`;
  return null;
}

const row = (r) =>
  el(
    'li',
    {},
    el('div', { className: 'host' }, new URL(r.url).hostname),
    link(r.url, { className: 'title' }, r.title),
    el(
      'p',
      {},
      ...(r.why ? [el('span', { className: 'why' }, `${r.why}. `)] : []),
      r.snippet.slice(0, 260),
    ),
  );

// An answer's text, each [n] a link to the result it names.
function cited(text, results) {
  return text.split(/(\[\d+\])/).map((part) => {
    const n = Number(part.match(/^\[(\d+)\]$/)?.[1]);
    const r = n && results.find((x) => x.n === n);
    return r ? link(r.url, { title: r.title }, part) : part;
  });
}

const widgets = {
  weather: (w) => [
    el('h2', {}, `${w.place} · ${w.source}`),
    el('div', { className: 'big' }, `${Math.round(w.now.temp)}${w.units.temp} ${w.now.sky}`),
    el('div', { className: 'dim' }, `Wind ${Math.round(w.now.wind)} ${w.units.wind}`),
    el(
      'div',
      { className: 'days' },
      ...w.days.map((d) =>
        el(
          'div',
          {},
          el(
            'strong',
            {},
            new Date(`${d.date}T12:00`).toLocaleDateString([], { weekday: 'short' }),
          ),
          el('br'),
          d.sky,
          el('br'),
          `${Math.round(d.high)}° / ${Math.round(d.low)}°`,
        ),
      ),
    ),
  ],
  chart(c) {
    const [first, last] = [c.points[0].v, c.points.at(-1).v];
    const change = ((last - first) / first) * 100;
    const vs = c.points.map((p) => p.v);
    const [low, high] = [Math.min(...vs), Math.max(...vs)];
    const [W, H] = [600, 160];
    const at = (p, i) =>
      `${((i / (c.points.length - 1)) * W).toFixed(1)},${(H - 4 - ((p.v - low) / (high - low || 1)) * (H - 8)).toFixed(1)}`;
    const picture = svg('svg', { viewBox: `0 0 ${W} ${H}`, class: 'line', role: 'img' });
    picture.setAttribute(
      'aria-label',
      `${c.symbol} over ${c.range}: from ${first.toFixed(2)} to ${last.toFixed(2)}`,
    );
    picture.append(
      svg('polyline', {
        points: c.points.map(at).join(' '),
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': 2,
        'vector-effect': 'non-scaling-stroke',
      }),
    );
    const way = change >= 0 ? 'up' : 'down';
    const date = (t) => new Date(t).toLocaleDateString([], { month: 'short', day: 'numeric' });
    return [
      el('h2', {}, `${c.name} (${c.symbol}) · ${c.source}`),
      el('span', { className: 'big' }, `${c.price.toFixed(2)} ${c.currency} `),
      el(
        'span',
        { className: way },
        `${change >= 0 ? '+' : ''}${change.toFixed(2)}% over ${c.range}`,
      ),
      el('div', { className: way }, picture),
      el(
        'div',
        { className: 'dim' },
        `${date(c.points[0].t)} to ${date(c.points.at(-1).t)} · low ${low.toFixed(2)}, high ${high.toFixed(2)}`,
      ),
    ];
  },
  money: (m) => [
    el('h2', {}, `${m.source}, ${m.date}`),
    el('div', { className: 'dim' }, `${m.amount.toLocaleString()} ${m.from} is`),
    el(
      'div',
      { className: 'big' },
      `${m.result.toLocaleString([], { maximumFractionDigits: 2 })} ${m.to}`,
    ),
  ],
};

function draw(r) {
  shown = r;
  document.body.classList.remove('start');
  document.title = `${r.question} · Scout`;
  $('q').value = r.question;
  $('found').hidden = false;
  const notes = [];
  if (r.out) notes.push(`It stopped early: ${r.out}.`);
  if (r.uncurated)
    notes.push(
      `Nobody chose among these (${r.uncurated}): the search’s own order.` +
        (lender ? ' Give the model longer, or test it, in Settings below.' : ''),
    );
  if (r.picks.length + r.rest.length === 0) notes.push('Nothing was found.');
  $('notes').textContent = notes.join(' ');
  const w = r.widget;
  $('widget').hidden = !w;
  if (w)
    $('widget').replaceChildren(
      ...(w.error || !widgets[w.kind]
        ? [
            el(
              'p',
              { className: 'warn' },
              `No ${w.kind} to show: ${w.error ?? 'this page is older'}.`,
            ),
          ]
        : widgets[w.kind](w)),
    );
  const all = [...r.picks, ...r.rest];
  $('answer').hidden = !r.answer;
  $('answer')
    .querySelector('p')
    .replaceChildren(...cited(r.answer ?? '', all));
  // Chosen results first; with none chosen, everything found is the list.
  const [top, under] = r.picks.length ? [r.picks, r.rest] : [r.rest, []];
  $('picks').replaceChildren(...top.map(row));
  $('rest').replaceChildren(...under.map(row));
  $('more').hidden = under.length === 0;
  $('more').open = false;
  $('more').querySelector('summary').textContent = `${under.length} more it left out`;
  $('keep').hidden = !!r.by || all.length === 0;
  $('keep').disabled = false;
  $('keep').textContent = 'Keep for the group';
  $('again').hidden = !r.by;
  $('kept-by').textContent = r.by
    ? `Kept by ${r.by}, ${ago(r.at)}. Nothing was spent to show it.`
    : `${r.searches.length} search${r.searches.length === 1 ? '' : 'es'} spent.`;
  if (r.by && r.yours)
    $('kept-by').append(
      ' ',
      el('button', { type: 'button', onclick: () => unkeep(r.id) }, 'Stop keeping it'),
    );
}

async function search(q, again = false) {
  running?.abort();
  running = new AbortController();
  const mine = running;
  $('found').hidden = true;
  $('steps').replaceChildren(el('li', {}, 'Planning…'));
  document.body.classList.remove('start');
  try {
    const r = await fetch('search', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ q, again }),
      signal: mine.signal,
    });
    if (!r.ok) throw new Error((await r.json().catch(() => null))?.error ?? `${r.status}`);
    // Read the lines as they come; if a hop between gathers them, they read the same, at once.
    const reader = r.body.pipeThrough(new TextDecoderStream()).getReader();
    let buffer = '';
    for (;;) {
      const { value, done } = await reader.read();
      buffer += value ?? '';
      const lines = buffer.split('\n');
      buffer = done ? '' : lines.pop();
      for (const line of lines.filter(Boolean)) {
        const s = JSON.parse(line);
        if (s.error) throw new Error(s.error);
        if (s.done) {
          $('steps').replaceChildren();
          draw(s.done);
        } else if (said(s)) $('steps').replaceChildren(el('li', {}, said(s)));
      }
      if (done) break;
    }
  } catch (e) {
    if (e.name !== 'AbortError')
      $('steps').replaceChildren(el('li', { className: 'warn' }, `No answer: ${e.message}.`));
  } finally {
    if (running === mine) running = null;
    standing();
  }
}

async function keep() {
  $('keep').disabled = true;
  const r = await fetch('keep', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: shown.id }),
  });
  $('keep').textContent = r.ok
    ? 'Kept: your group sees it below'
    : ((await r.json().catch(() => null))?.error ?? 'Could not keep it');
  shelf();
}
async function unkeep(id) {
  await fetch('unkeep', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id }),
  });
  location.hash = '';
  shelf();
}

// The address says what is on the page, so a friend's link opens the same.
async function route() {
  const at = new URLSearchParams(location.hash.slice(1));
  if (at.get('kept')) {
    const r = await fetch(`kept?id=${encodeURIComponent(at.get('kept'))}`, { cache: 'no-store' });
    if (r.ok) return draw(await r.json());
    $('steps').replaceChildren(el('li', { className: 'warn' }, 'That is no longer kept.'));
  } else if (at.get('q')) return search(at.get('q'));
  running?.abort();
  document.body.classList.add('start');
  $('found').hidden = true;
  $('q').value = '';
}

$('ask').addEventListener('submit', (e) => {
  e.preventDefault();
  const q = $('q').value.trim();
  if (!q) return;
  const to = `#q=${encodeURIComponent(q)}`;
  if (location.hash === to) search(q);
  else location.hash = to;
});
$('keep').addEventListener('click', keep);
$('again').addEventListener('click', () => search(shown.question, true));
addEventListener('hashchange', route);

standing();
shelf();
route();
