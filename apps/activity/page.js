// SPDX-License-Identifier: AGPL-3.0-or-later
// Activity's page: places what activity.mjs sends. It makes no words of its
// own: a row's sentences, each count and each note come as text (words.mjs),
// and what it says on its own is already in page.html.

const SVG = 'http://www.w3.org/2000/svg';
// The picture, in its own units: a column of names each side of this computer.
const WIDE = 760;
const NAME_WIDE = 287;
const ROW_HIGH = 22;
const NAME_HIGH = 18;
const HERE_WIDE = 116;
// The lists' counts are said aloud this often at most, and only when they
// changed: about as long as saying them takes, so one is never cut by the next.
const SAID_EVERY_MS = 5000;

const at = (id) => document.getElementById(id);
const clock = new Intl.DateTimeFormat(undefined, { timeStyle: 'medium' });

function set(node, attributes) {
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
}

/** One row of a list, new at the top, or drawn again where it stands. */
function row(shown) {
  const id = `row-${shown.list}-${shown.n}`;
  let item = at(id);
  if (!item) {
    item = document.createElement('li');
    item.id = id;
    at(`rows-${shown.list}`).prepend(item);
  }
  item.className = shown.stands;
  const lead = document.createElement('span');
  lead.textContent = shown.lead;
  const end = document.createElement('span');
  end.className = 'end';
  end.textContent = shown.end;
  const parts = [lead, ' ', end];
  if (shown.at !== null) {
    const time = document.createElement('time');
    time.dateTime = shown.at;
    time.textContent = clock.format(new Date(shown.at));
    parts.unshift(time, ' ');
  }
  item.replaceChildren(...parts);
}

/** A person in the picture: a line to this computer, a box, a name and a tally. */
function person(index) {
  const id = `person-${index}`;
  let group = at(id);
  if (!group) {
    group = document.createElementNS(SVG, 'g');
    group.id = id;
    const tally = document.createElementNS(SVG, 'text');
    tally.setAttribute('class', 'tally');
    group.append(
      document.createElementNS(SVG, 'line'),
      document.createElementNS(SVG, 'rect'),
      document.createElementNS(SVG, 'text'),
      tally,
    );
    at('picture').append(group);
  }
  return group;
}

/** The picture: people down each side in the order met, this computer between. */
function picture(people) {
  const high = Math.max(60, Math.ceil(people.length / 2) * ROW_HIGH + 12);
  const middle = high / 2;
  const svg = at('picture');
  svg.setAttribute('viewBox', `0 0 ${WIDE} ${high}`);
  at('here').setAttribute('y', middle - 12);
  at('here-name').setAttribute('y', middle);
  for (const stale of svg.querySelectorAll('g[id]')) {
    if (Number(stale.id.slice('person-'.length)) >= people.length) stale.remove();
  }
  people.forEach((shown, index) => {
    const right = index % 2 === 1;
    const left = right ? WIDE - NAME_WIDE - 1.5 : 1.5;
    const top = 6 + Math.floor(index / 2) * ROW_HIGH;
    const group = person(index);
    const [line, box, name, tally] = group.children;
    group.setAttribute('class', shown.running ? 'running' : '');
    set(line, {
      x1: right ? left : left + NAME_WIDE,
      y1: top + NAME_HIGH / 2,
      x2: WIDE / 2 + (right ? HERE_WIDE / 2 : -HERE_WIDE / 2),
      y2: middle,
    });
    set(box, { x: left, y: top, width: NAME_WIDE, height: NAME_HIGH });
    set(name, { x: left + 6, y: top + NAME_HIGH / 2 });
    set(tally, { x: left + NAME_WIDE - 6, y: top + NAME_HIGH / 2 });
    name.textContent = shown.name;
    tally.textContent = shown.tally;
  });
}

function place(message) {
  at('about').textContent = message.about;
  for (const gone of message.gone) at(`row-${gone.list}-${gone.n}`)?.remove();
  for (const shown of message.rows) row(shown);
  for (const [list, words] of Object.entries(message.counts))
    at(`count-${list}`).textContent = words;
  for (const [list, words] of Object.entries(message.capped)) {
    at(`capped-${list}`).textContent = words ?? '';
    at(`capped-${list}`).hidden = words === null;
  }
  at('notes').replaceChildren(
    ...message.notes.map((words) => {
      const note = document.createElement('p');
      note.textContent = words;
      return note;
    }),
  );
  picture(message.people);
}

/** The lists' names and counts as one sentence, for the line read aloud. */
function counts() {
  return [...document.querySelectorAll('main section')]
    .map(
      (list) => `${list.querySelector('h2').textContent}: ${list.querySelector('p').textContent}`,
    )
    .join(' ');
}

const feed = new EventSource('/events');
feed.addEventListener('open', () => (at('lost').hidden = true));
feed.addEventListener('error', () => (at('lost').hidden = false));
// The whole page, sent as its stream opens: after a break it replaces what is here.
feed.addEventListener('all', (event) => {
  for (const list of document.querySelectorAll('main ol')) list.replaceChildren();
  place(JSON.parse(event.data));
});
feed.addEventListener('change', (event) => place(JSON.parse(event.data)));

setInterval(() => {
  const now = counts();
  if (at('said').textContent !== now) at('said').textContent = now;
}, SAID_EVERY_MS);
