// SPDX-License-Identifier: AGPL-3.0-or-later
// "Already running here" on the home page: the programs svrngs runs, each
// with Start or Stop and, where it can be held to any, its rules (`Runs`,
// `Rules`), and, once the person is in a group, the
// look's button, after what the look says while it looks, when it found
// nothing or when it could not look (running-look.js RUNNING), and each
// program it found, one line of its own (`Found`). A program is set to run
// with svrngs from its lend's row (keep-running.js), or `svrngs run`.
import { html, useEffect, useMachine, useRef, useState } from '../ui/view.js?v=__VERSION__';
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { Act, Field, Tick } from '../ui/parts.js?v=__VERSION__';
import { LEND } from './lend-found.js?v=__VERSION__';
import { GroupChoice } from './group-choice.js?v=__VERSION__';
import { answered, needs, RUNNING } from './running-look.js?v=__VERSION__';
import { again, get, post } from './routes.js?v=__VERSION__';
/** @import { Home } from './group.js?v=__VERSION__' */
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Paths } from './lend-found.js?v=__VERSION__' */
/** @import { Shown, State } from './running-look.js?v=__VERSION__' */
/** @import { Drawn, Targeted } from '../ui/view.js?v=__VERSION__' */
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

// Said before the look's button: nothing before a look, as the button says
// what it does, nor after one that found something, whose lines say it.
/** @type {Record<State['at']['running'], (s: State) => string>} */
const SAID = {
  unlooked: () => '',
  looking: () => 'Looking for programs running on this computer…',
  unread: (state) => `You looked, and what runs on this computer cannot be read: ${state.why}`,
  // `state.found` is the look's, which set 'looked' with it.
  looked: (state) =>
    /** @type {Shown[]} */ (state.found).length
      ? ''
      : 'Nothing else on this computer is running at an address. Start a program, then look again.',
};

// A program found running here, one line of "Already running here": what
// it is, the kind svrngs knows or else what the look read answering, and
// its address. Folded under that line until the person opens it: fields
// for the name and the program of a kind svrngs does not know by its port,
// filled with the program answering where the table knows it by that name
// (running-look.js `program`), what a kind it knows needs first, and who
// can open it, one box a group of HOME's, each by its stable id, so it is
// lent to the groups ticked and never to everyone by default
// (SCOPE_PARALLEL.md, "Shared API shape"); one button lends it
// (lend-found.js LEND): pressed, it reviews it, the button then Yes, lend
// it beside who can use it and when, and the paths under Details. Lent, the
// row is one line that says to whom, which takes the focus until the lend's
// own row takes it (lent-row.js `Lent`); refused, it says why.
/** @type {[field: 'name' | 'kind', words: string][]} */
const FIELDS = [
  ['name', 'Its name: '],
  ['kind', 'Which program: '],
];

/**
 * A program found: it, HOME's groups to lend it to, and HOME's
 * `dispatch`, told once it is lent.
 * @typedef {{ r: Shown, groups: Choice[], home: Home }} FoundProps
 */

// The names of the groups ticked, "House and Trip", for the lend's button.
/**
 * @param {Choice[]} groups
 * @param {string[]} ticked
 */
const chosen = (groups, ticked) =>
  groups.filter((group) => ticked.includes(group.id)).map((group) => group.name ?? 'this group');

// The process the look showed on a port and its start, which the lend
// sends, so a program that changed since is refused (SHARE_BINDING §5.1).
/** @param {Shown} shown */
const shownProcess = ({ answer }) => ({ pid: answer?.pid ?? null, start: answer?.start ?? null });
// A program found's line: the kind svrngs knows, else the program the look
// read answering on its port, by name, and its address.
/** @param {Shown} shown */
const line = ({ kind, answer, port }) => {
  const what = kind ?? answer?.program ?? (answer && answered(answer));
  return what ? `${what}, at localhost:${port}` : `Something at localhost:${port}`;
};

// What svrngs keeps private of it and, once reviewed, the paths apps may
// send to it by its terms and its groups' own rows besides, by whom, folded
// under Details; none, no fold.
/** @param {Paths} paths */
const Details = ({ keeps, sends, rows = [], by = '' }) =>
  keeps.length + sends.length + rows.length > 0 &&
  html`<details>
    <summary>Details</summary>
    ${sends.length > 0 && html`<p>Apps can send requests to ${sends.join(' and ')}.</p>`}
    ${keeps.length > 0 && html`<p>Kept private: ${keeps.join(', ')}.</p>`}
    ${rows.length > 0 && html`<p>Your group’s terms${by}: ${rows.join('; ')}.</p>`}
  </details>`;

/** @param {FoundProps} props */
function Found({ r: shown, groups, home }) {
  const program = shown.program ?? '';
  const [state, send] = useMachine('LEND', LEND(home), {
    at: { lend: 'unlent' },
    port: shown.port,
    name: program,
    kind: program,
    said: '',
    groups: [],
    ...shownProcess(shown),
  });
  const names = chosen(groups, state.groups).join(' and ');
  const done = useRef(/** @type {HTMLParagraphElement | null} */ (null));
  useEffect(() => done.current?.focus(), [state.at.lend]);
  if (state.at.lend === 'lent') {
    // `state.l` is the lend 'lent' made, which set 'lent' with it.
    const lent = /** @type {Shown} */ (state.l);
    return html`<li><p class="lit" tabindex="-1" data-lent=${lent.name} ref=${done}>Lent to ${names}.</p></li>`;
  }
  const fields =
    !shown.kind &&
    FIELDS.map(
      ([name, words]) =>
        html`<${Field} name=${name} words=${words} value=${state[name]} attrs=${{ disabled: state.at.lend === 'lending' }} send=${send} />`,
    );
  const busy = state.at.lend === 'lending' ? 'busy' : 'idle';
  const kind = shown.kind ?? 'it';
  const words = names ? `Lend ${kind} to ${names}` : `Lend ${kind}`;
  return html`
    <li>
      <details>
        <summary>${line(shown)}</summary>
        ${fields}
        <p>${needs(shown)} Who can open ${kind}?</p>
        <${GroupChoice}
          groups=${groups}
          ticked=${state.groups}
          waiting=${busy === 'busy'}
          send=${send}
        />
        <${Act}
          words=${state.review ? 'Yes, lend it' : words}
          doing=${{ state: busy }}
          on=${{ type: 'lend' }}
          send=${send}
        />
        <span role="status">${state.said}</span>
        <${Details} ...${state.review ?? { keeps: shown.keeps ?? [], sends: [] }} />
      </details>
    </li>
  `;
}

/**
 * A rule a program svrngs runs can be held to (plan/words.rs `Rule`).
 * @typedef {'first' | 'cores' | 'memory'} Rule
 */
/**
 * A row of GET /run: a program svrngs runs, its presses, Start or Stop and
 * then Remove, each with its button's words; its rules set, each in its
 * word, and those its person can set here.
 * @typedef {'start' | 'stop' | 'remove'} Press
 * @typedef {{ name: string, text: string, port?: number, presses: [Press, string][], rules?: Partial<Record<Rule, string>>, can?: Rule[] }} RunRow
 */
/**
 * GET /run: its rows, and whether this computer lends (keeping.rs `run`).
 * @typedef {{ rows: RunRow[], lending: boolean }} RunView
 */

/**
 * A program's rules as its person has them in the boxes, '' for no limit,
 * and what saving them last said.
 * @typedef {{ at: { rules: 'shown' | 'saving' }, first: string, cores: string, memory: string, said: string }} Ruling
 */
/**
 * The messages RULES takes: a box changed; Save rules pressed; and what
 * saving answered, the line after the rules or the refusal, as `why`.
 * @typedef {{ type: 'typed', field: Rule, value: string } | { type: 'save' } | { type: 'said', why: string }} Ruled
 */
/** @typedef {{ run: 'save', rules: Record<string, string>, failed: 'said' }} Save */

// The rules of the program `name`, of which its person can set `can` here.
// Save sends each of those as typed, an empty box as `none` (POST
// /run/rules, where the rules' one parser reads a count or a size), then has
// HOME read again: a round, on which `Runs` reads the rows, whose words
// say the rules now, and each lend's row says how it stands.
/**
 * @param {string} name
 * @param {Rule[]} can
 * @param {Home} home
 * @returns {Machine<Ruling, Ruled, Save>}
 */
const RULES = (name, can, home) => ({
  states: { rules: ['shown', 'saving'] },
  io: {
    save: ({ rules }) =>
      post('/run/rules', [name, rules]).then(again(home, (why) => ({ type: 'said', why }))),
  },
  step: (state, message) => {
    switch (message.type) {
      case 'typed':
        return go(state, {}, { [message.field]: message.value, said: '' });
      case 'save': {
        if (state.at.rules === 'saving') return no(state, 'it is saving');
        const rules = Object.fromEntries(can.map((rule) => [rule, state[rule] || 'none']));
        return go(state, { rules: 'saving' }, { said: '' }, { run: 'save', rules, failed: 'said' });
      }
      case 'said':
        return go(state, { rules: 'shown' }, { said: message.why });
      default:
        return assertNever(state, message, 'a program’s rules');
    }
  },
});

// A program's rules, folded under its row: a box for each its person can
// set here, filled with what is set, and one button that saves them all.
/** @param {{ row: RunRow, home: Home }} props */
function Rules({ row: { name, rules = {}, can = [] }, home }) {
  const { first = 'on', cores = '', memory = '' } = rules;
  /** @type {Ruling} */
  const set = { at: { rules: 'shown' }, first, cores, memory, said: '' };
  const [state, send] = useMachine('RULES', RULES(name, can, home), set);
  const disabled = state.at.rules === 'saving';
  /** @param {Targeted<HTMLInputElement>} box */
  const ticked = ({ currentTarget: { checked } }) =>
    send({ type: 'typed', field: 'first', value: checked ? 'on' : 'off' });
  const boxes = {
    first: html`<${Tick} on=${state.first === 'on'} disabled=${disabled} change=${ticked}>
      Your own work comes first <br />
      <small>It steps back while you use this computer, and stops first if memory runs short.</small>
    <//>`,
    cores: html`<p><${Field} name="cores" words="Most cores: " value=${state.cores} attrs=${{ inputmode: 'decimal', placeholder: 'no limit', disabled }} send=${send} /></p>`,
    memory: html`<p><${Field} name="memory" words="Most memory: " value=${state.memory} attrs=${{ placeholder: '4g', disabled }} send=${send} /> An empty box is no limit.</p>`,
  };
  return html`<details>
    <summary>Rules for ${name}</summary>
    ${can.map((rule) => boxes[rule])}
    <${Act} words="Save rules" doing=${{ state: disabled ? 'busy' : 'idle' }} on=${{ type: 'save' }} send=${send} />
    <span role="status">${state.said}</span>
  </details>`;
}

/**
 * Lending from this computer as the page has it: on or off, while a turn
 * is answered or not, and the node's words for a turn it refused.
 * @typedef {{ at: { lending: 'shown' | 'turning' }, on: boolean, said: string }} Lends
 */
/**
 * The messages LENDS takes: what GET /run said, `read`; the box ticked or
 * unticked, `turn`; and what POST /run/lending answered, `turned` or
 * `refused` with the node's words as `why`.
 * @typedef {{ type: 'read', on: boolean } | { type: 'turn', on: boolean } | { type: 'turned' } | { type: 'refused', why: string }} Lent
 */
/** @typedef {{ run: 'turn', on: boolean, failed: 'refused' }} Turn */

// Lend from this computer (keeping.rs `lending`): while it is on, the
// person's groups can have this computer keep their apps running, each
// only after the person's own yes (ui/changes.js, under "changed"). A turn
// posts the box as ticked to POST /run/lending and has HOME read again,
// as turning it off stops what this computer keeps; refused, the box is
// put back and the node's words said. A read while a turn is answered is
// refused, so the box never jumps back before the node answers.
/**
 * @param {Home} home
 * @returns {Machine<Lends, Lent, Turn>}
 */
const LENDS = (home) => ({
  states: { lending: ['shown', 'turning'] },
  io: {
    turn: ({ on }) => post('/run/lending', on).then(again(home, () => ({ type: 'turned' }))),
  },
  step: (state, message) => {
    switch (message.type) {
      case 'read':
        if (state.at.lending === 'turning') return no(state, 'a turn is being answered');
        return go(state, {}, { on: message.on });
      case 'turn': {
        if (state.at.lending === 'turning') return no(state, 'a turn is being answered');
        /** @type {Turn} */
        const turn = { run: 'turn', on: message.on, failed: 'refused' };
        return go(state, { lending: 'turning' }, { on: message.on, said: '' }, turn);
      }
      case 'turned':
        return go(state, { lending: 'shown' });
      case 'refused':
        return go(state, { lending: 'shown' }, { on: !state.on, said: message.why });
      default:
        return assertNever(state, message, 'lending from this computer');
    }
  },
});

// The box for lending from this computer, drawn from GET /run's `lending`
// on each read, with one line that says what turning it on does, and the
// node's words beside it when it refuses. While a turn is answered the box
// is said busy and a press does nothing, so it keeps the focus a disabled
// box would drop.
/** @param {{ on: boolean, home: Home }} props */
function Lending({ on, home }) {
  const [state, send] = useMachine('LENDS', LENDS(home), {
    at: { lending: 'shown' },
    on,
    said: '',
  });
  useEffect(() => send({ type: 'read', on }), [on]);
  const turning = state.at.lending === 'turning';
  /** @param {Targeted<HTMLInputElement>} box */
  const turn = ({ currentTarget: { checked } }) => send({ type: 'turn', on: checked });
  /** @param {Event} press */
  const held = (press) => turning && press.preventDefault();
  return html`<div id="lending"><p>
      <label><input type="checkbox" checked=${state.on} aria-disabled=${turning ? 'true' : 'false'} aria-describedby="lending-does" onClick=${held} onChange=${turn} /> Lend from this computer</label>
      <span role="status">${state.said}</span>
    </p>
    <p id="lending-does"><small>Your groups can keep their apps running on this computer. Each app asks you before it starts.</small></p></div>`;
}

// The programs svrngs runs (GET /run's rows), read as it is drawn and on
// each of HOME's rounds, so one started from a lend's row is listed; each
// with Start or Stop, and its rules where any can be set. Drawn with
// `shares`, the look, once in a group; `home` is HOME's `dispatch`, told
// once a program's rules are saved.
/** @param {{ shares: Drawn | null, round: HOME.State['round'], home: Home }} props */
function Runs({ shares, round, home }) {
  const [{ rows, lending }, set] = useState(/** @type {RunView} */ ({ rows: [], lending: false }));
  const [said, say] = useState('');
  const [busy, wait] = useState(false);
  const refresh = () => get('/run').then(set);
  /** @param {Error} error */
  const refused = (error) => say(error.message);
  useEffect(() => void refresh().catch(refused), [round]);
  /** @param {RunRow['name']} name @param {Press} action */
  const act = (name, action) => {
    wait(true);
    say('');
    return post('/run/action', [name, action])
      .catch(refused)
      .then(() => refresh().catch(refused))
      .finally(() => wait(false));
  };
  if (shares === null && rows.length === 0 && !lending) return null;
  return html`<section id="running"><h2>Already running here</h2>
  <${Lending} on=${lending} home=${home} />
  <div id="runs">
    <p role="status">${said}</p>
    ${rows.map(
      (row) => html`<div key=${row.name}>
      <p>${row.name} ${row.port} · ${row.text}
      ${row.presses.map(([action, words]) => html`<button disabled=${busy} onClick=${() => act(row.name, action)}>${words}</button>`)}</p>
      ${(row.can ?? []).length > 0 && html`<${Rules} row=${row} home=${home} />`}
    </div>`,
    )}
  </div>${shares}</section>`;
}

/** @param {HOME.PlaceProps} props */
function Running({ s, home }) {
  const groups = /** @type {Choice[]} */ (s.groups);
  const [state, send] = useMachine('RUNNING', RUNNING, { at: { running: 'unlooked' } });
  // Each row's key carries its look's number, so a look again draws each
  // program it finds as a new row, with nothing typed or said in it.
  const found =
    state.at.running === 'looked' &&
    /** @type {Shown[]} */ (state.found).map(
      (row) =>
        html`<${Found}
          key=${`${state.asked?.running}:${row.port}`}
          r=${row}
          groups=${groups}
          home=${home}
        />`,
    );
  const look = html`
    <p>
      ${SAID[state.at.running](state)}
      <${Act}
        words="Look for programs running on this computer"
        doing=${{ state: state.at.running === 'looking' ? 'busy' : 'idle' }}
        on=${{ type: 'look' }}
        send=${send}
      />
    </p>
    <ul>${found}</ul>
  `;
  return html`<${Runs} shares=${groups.length > 0 ? look : null} round=${s.round} home=${home} />`;
}

/** @type {{ running: (props: HOME.PlaceProps) => Drawn }} */
export const view = { running: Running };
