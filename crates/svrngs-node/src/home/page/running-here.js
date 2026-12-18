// SPDX-License-Identifier: AGPL-3.0-or-later
// What runs on this computer, for "What you lend" (what-you-lend.js): what
// the look says while it looks, when it found nothing or when it could not
// look (running-look.js RUNNING, `SAID`), and each program it found, one
// line of its own (`Found`); and the programs svrngs runs, read as they are
// drawn and on each of HOME's rounds (`useRuns`), each with Start or Stop
// and, where it can be held to any, its rules (`Run`, `Rules`); and the
// box for lending from this computer (`LendHere`). A program
// is set to run with svrngs from its lend's page (keep-running.js), or
// `svrngs run`.
import { html, useEffect, useMachine, useRef, useState } from '../ui/view.js?v=__VERSION__';
import { assertNever, go, no } from '../ui/machine.js?v=__VERSION__';
import { Act, Field, Tick } from '../ui/parts.js?v=__VERSION__';
import { LEND, boundOf } from './lend-found.js?v=__VERSION__';
import { called, GroupChoice } from './group-choice.js?v=__VERSION__';
import { UNTIL } from '../question.js?v=__VERSION__';
import { address } from './grouped.js?v=__VERSION__';
import { answered, needs } from './running-look.js?v=__VERSION__';
import { again, get, post } from './routes.js?v=__VERSION__';
/** @import { Home } from './group.js?v=__VERSION__' */
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import { Message as Lending, Paths, State as Lend } from './lend-found.js?v=__VERSION__' */
/** @import { Shown, State } from './running-look.js?v=__VERSION__' */
/** @import { Drawn, Targeted } from '../ui/view.js?v=__VERSION__' */
/** @import { Machine } from '../ui/machine.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */

// Said under the look's button: before a look, `way`, the same look as a
// link whose words say what it does, where there is a button (the operator,
// 2026-12-06: nothing said it is how to find what to share); nothing after
// a look that found something.
/** @type {Record<State['at']['running'], (s: State, way?: Drawn) => Drawn>} */
export const SAID = {
  unlooked: (_, way) => way,
  looking: () => 'Looking for apps on this computer…',
  unread: (state, way) =>
    way === ''
      ? state.why
      : `You looked, and what runs on this computer cannot be read: ${state.why}`,
  // `state.found` is the look's, which set 'looked' with it.
  looked: (state) => {
    const missed = state.unlisted ? ` UDP ports can’t be listed here: ${state.unlisted}.` : '';
    const found = /** @type {Shown[]} */ (state.found).length > 0;
    if (state.device) return '';
    if (state.kept && !state.kept.name) {
      if (!found)
        return `Nothing available to share on port ${state.kept.port}. Check the app and This computer.`;
      return state.kept.path ? 'The group can use the whole app. The page path was discarded.' : '';
    }
    const none = state.kept
      ? `Nothing on port ${state.kept.port} can be lent now. Start ${state.kept.name}, then press Lend again.`
      : 'No other apps found. Start one, then look again.';
    return `${found ? '' : none}${missed}`;
  },
};

// A program found running here, one line under "What you lend": what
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
// own line's Configure takes it (lent-row.js `Lent`); refused, it says why.
/** @type {[field: 'name' | 'kind', words: string][]} */
const FIELDS = [
  ['name', 'Its name: '],
  ['kind', 'Which program: '],
];
// A TCP port's choice, which a connect can't make: a page, or a port as it is (GIVE §6.1).
/** @type {[string, string][]} */
const AS = [
  ['', 'A page, opened in a browser'],
  ['tcp', 'A port, for a program to connect to'],
];

/**
 * A program found: it, HOME's groups to lend it to, and HOME's
 * `dispatch`, told once it is lent.
 * @typedef {{ r: Shown, groups: Choice[], home: Home, open?: boolean, to?: string, share?: boolean, page?: boolean }} FoundProps
 */

// The names of the groups ticked, "House and Trip", for the lend's button.
/**
 * @param {Choice[]} groups
 * @param {string[]} ticked
 */
export const groupNames = (groups, ticked) =>
  groups.filter((group) => ticked.includes(group.id)).map((group) => called(group, groups));

// A program found, unlent: its fields filled with the program the table knows by name, a UDP port a port, and the
// process the look showed and its start, so one that changed since is refused (SHARE_BINDING §5.1).
/** @param {Shown} shown @param {string} [to] @returns {import('./lend-found.js?v=__VERSION__').State} */
const unlent = ({ port, raw, name, program, answer }, to) => ({
  at: { lend: 'unlent' },
  port,
  raw: raw ?? '',
  name: name ?? program ?? '',
  kind: program ?? '',
  said: '',
  groups: to ? [to] : [],
  pid: answer?.pid ?? null,
  start: answer?.start ?? null,
});

// A TCP port svrngs doesn't know asks which it is, page or port; a UDP one is a port (GIVE §6.1).
/** @param {{ shown: Shown, raw: string, page?: boolean, send: (message: import('./lend-found.js?v=__VERSION__').Message) => void }} props */
const PageOrPort = ({ shown, raw, send, page }) =>
  !page &&
  !shown.kind &&
  !shown.raw &&
  html`<${Field} name="raw" words="What is it? " value=${raw} options=${AS} send=${send} />`;
// A program found's line: the kind svrngs knows, else the program the look
// read answering on its port, by name, and its address.
/** @param {Shown} shown */
const line = ({ kind, answer, port, raw }) => {
  const what = kind ?? answer?.program ?? (answer && answered(answer));
  const at = raw ? `UDP port ${port}` : `localhost:${port}`;
  return what ? `${what}, at ${at}` : `Something at ${at}`;
};

/** @param {Shown} shown */
const processOf = ({ answer }) =>
  answer && html`<small>${answer.folder} ${answer.pid != null && `· PID ${answer.pid}`}</small>`;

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

// The one question of a program svrngs ships no terms for (lend-found.js
// `Ask`), none where it asks none: what its group's file dropped, the paths
// to keep back, filled with what it offers and named by the question, and a
// tick to save them as the group's terms.
/** @param {{ state: Lend, kind: string, waiting: boolean, send: (m: Lending) => void }} props */
const KeepBack = ({ state, kind, waiting, send }) => {
  const { ask } = state;
  if (!ask) return null;
  const hint = `keeps-${state.port}`;
  const ticked = (/** @type {Targeted<HTMLInputElement>} */ event) =>
    send({ type: 'save', on: event.currentTarget.checked });
  return html`
    ${ask.reopened && html`<p>${ask.reopened}</p>`}
    <p>
      <${Field}
        name="keeps"
        words=${`${ask.question} `}
        value=${state.keeps ?? ''}
        attrs=${{ disabled: waiting, 'aria-describedby': hint }}
        send=${send}
      />
    </p>
    <p id=${hint}>Separate paths with spaces. Empty keeps nothing private.</p>
    <${Tick} on=${state.save ?? false} disabled=${waiting} change=${ticked}>
      Save as group defaults for the next person lending ${state.kind.trim() || kind}
    </${Tick}>
  `;
};

// A lend made, said in its line with what became of a save of its paths.
/** @param {{ state: Lend, names: string, share?: boolean, done: { current: HTMLParagraphElement | null } }} props */
const Lit = ({ state, names, done, share }) => {
  // `state.l` is the lend 'lent' made, which set 'lent' with it.
  const lent = /** @type {Shown} */ (state.l);
  const saved = lent.saved ? ` ${lent.saved}` : '';
  return html`<li><p class="lit" tabindex="-1" data-lent=${lent.name} ref=${done}>Lent to ${names}.${saved}</p>${share && html`<a href=${address('computer', '', lent.name)}>Name it or manage access</a>`}</li>`;
};

/** @param {import('../question.js?v=__VERSION__').Bound | undefined} set the number a condition holds @param {number} per */
const keptOf = (set, per) =>
  set === undefined ? '' : String(('at_least' in set ? set.at_least : set.more_than) / per);

// Each reading its service declares (home.rs `measured`), in its service's words and unit: a request starts only while
// it is at least, or more than, the number typed. No reading's meaning is known here; its service holds the condition.
// At a share's review there is no lend yet: the same inputs, posted with its yes (no `doing`, no press of their own).
/** @param {{ lend: { measured?: import('./lend-found.js?v=__VERSION__').Measured | null }, state: any, doing?: { state: string }, send: (message: any) => void }} props */
export function Conditions({ lend: { measured }, state, doing, send }) {
  return (measured?.readings ?? []).map(({ reading, says, unit, per }) => {
    const set = measured?.conditions?.find((one) => one.reading === reading)?.bound;
    const how = state[`how ${reading}`] ?? (set && 'more_than' in set ? 'more_than' : 'at_least');
    const value = state[`when ${reading}`] ?? keptOf(set, per);
    const bound = boundOf(how, value, per);
    const to = { type: 'change', to: { condition: [reading, bound] } };
    const options = [
      ['at_least', 'at least'],
      ['more_than', 'more than'],
    ];
    return html`<p>Start each person's request only while ${says} is
      <${Field} name=${`how ${reading}`} value=${how} options=${options} send=${send} />
      <${Field} name=${`when ${reading}`} value=${value} attrs=${{ type: 'number', min: 0 }} send=${send} /> ${unit}
      ${doing && html`<${Act} words=${bound === null ? 'Drop this condition' : 'Set this condition'} doing=${doing} on=${to} send=${send} />`}
    </p>`;
  });
}

// What it counts and commands, as it says of itself (home.rs `lend_one`), once reviewed: each person's allowance in its
// own unit, and whose agreement its commands need as well as yours, chosen with the yes so they hold from its first use.
/** @param {{ state: Lend, groups: FoundProps['groups'], send: (message: Lending) => void }} props */
const Terms = ({ state, groups, send }) => {
  if (!state.measured) return null;
  const commands = /** @type {{ verb: string }[]} */ (state.says?.governed?.commands ?? []);
  const allowance = (/** @type {{ unit: string }} */ { unit: counted }) => {
    const name = /** @type {`allowance ${string}`} */ (`allowance ${counted}`);
    return html`<p><${Field} name=${name} words=${`${counted} per person (empty for no limit) `} value=${state[name] ?? ''} attrs=${{ type: 'number', min: 0 }} send=${send} /></p>`;
  };
  return html`
    ${state.measured.can.map(allowance)}
    <${Conditions} lend=${state} state=${state} send=${send} />
    ${
      commands.length > 0 &&
      html`<details><summary>More settings</summary><p>Before anyone can use its commands (${commands.map((cmd) => cmd.verb.replaceAll('_', ' ')).join(', ')}), these groups must also agree:</p>
      <${GroupChoice} groups=${groups} ticked=${state.requires ?? []} send=${(/** @type {{ id: string, on: boolean }} */ tick) => send({ ...tick, type: 'require' })} /></details>`
    }`;
};

// How many at a time and until when (GIVE_BUT_BOUNDED D): chosen before the first press, whose review reads them back.
/** @param {{ state: Lend, send: (message: Lending) => void }} props */
const Bounds = ({ state, send }) =>
  html`<p><${Field} name="many" words="How many at a time (empty: any number): " value=${state.many ?? ''} attrs=${{ type: 'number', min: 1 }} send=${send} />
    <${Field} name="until" words="Until: " value=${state.until ?? 'week'} options=${UNTIL} send=${send} /></p>`;

/** @param {FoundProps} props */
export function Found({ r: shown, groups, home, open = false, to, share, page }) {
  const [state, send] = useMachine('LEND', LEND(home), unlent(shown, to));
  // An explicit address for a known app and a single group has all the facts to draw the review.
  useEffect(() => {
    if (page && shown.kind && to) send({ type: 'lend', preview: true });
  }, []);
  const names = groupNames(groups, state.groups).join(' and ');
  const done = useRef(/** @type {HTMLParagraphElement | null} */ (null));
  useEffect(() => done.current?.focus(), [state.at.lend]);
  if (state.at.lend === 'lent')
    return html`<${Lit} state=${state} names=${names} done=${done} share=${share} />`;
  const fields =
    !shown.kind &&
    FIELDS.map(
      ([name, words]) =>
        html`<${Field} name=${name} words=${words} value=${state[name]} attrs=${{ disabled: state.at.lend === 'lending' }} send=${send} />`,
    );
  const busy = state.at.lend === 'lending' ? 'busy' : 'idle';
  const kind = shown.kind ?? 'it';
  const words = () => {
    if (share) return names ? `Review → ${names}` : 'Review';
    return names ? `Lend ${kind} to ${names}` : `Lend ${kind}`;
  };
  return html`
    <li>
      <details open=${open}>
        <summary>${line(shown)}${share && processOf(shown)}</summary>
        <${PageOrPort} page=${page} shown=${shown} raw=${state.raw} send=${send} /> ${fields}
        <p>${needs(shown)} Who can open ${kind}?</p>
        <${GroupChoice} groups=${groups} ticked=${state.groups} waiting=${busy === 'busy'} send=${send} />
        <${Bounds} state=${state} send=${send} />
        <${KeepBack} state=${state} kind=${kind} waiting=${busy === 'busy'} send=${send} />
        <${Terms} state=${state} groups=${groups} send=${send} />
        <${Act} words=${state.review ? 'Yes, lend it' : words()} doing=${{ state: busy }} on=${{ type: 'lend' }} send=${send} />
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
// HOME read again: a round, on which `useRuns` reads the rows, whose words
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

// Allow your groups to run apps on this computer (keeping.rs `lending`): while it is on, the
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

// The box for lending from this computer, under "What you lend"
// (what-you-lend.js), drawn from GET /run's `lending` on each read, with one line that says what turning it on does, and the
// node's words beside it when it refuses. While a turn is answered the box
// is said busy and a press does nothing, so it keeps the focus a disabled
// box would drop.
/** @param {{ on: boolean, home: Home }} props */
export function LendHere({ on, home }) {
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
      <label><input type="checkbox" checked=${state.on} aria-disabled=${turning ? 'true' : 'false'} aria-describedby="lending-does" onClick=${held} onChange=${turn} /> Allow your groups to run apps on this computer</label>
      <span role="status">${state.said}</span>
    </p>
    <p id="lending-does"><small>Each app asks you before it starts.</small></p></div>`;
}

// The programs svrngs runs (GET /run's rows), read as it is drawn and on
// each of HOME's rounds, so one started from a lend's page is listed: the
// rows and whether this computer lends, what the last press said, whether
// one is under way, and the press.
/** @param {HOME.State['round']} round */
export function useRuns(round) {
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
  return { rows, lending, said, busy, act };
}

/** @typedef {ReturnType<typeof useRuns>} Runs */

// A program svrngs runs: what its line says (`children`, else how it
// runs), its Start or Stop, then Remove, and its rules where any can be set; none for
// no row; `home` is HOME's `dispatch`, told once they are saved.
/** @param {{ row: RunRow | undefined, runs: Runs, home: Home, children?: Drawn }} props */
export function Run({ row, runs, home, children = row?.text }) {
  if (!row) return null;
  const presses = row.presses.map(
    ([action, words]) =>
      html`<button disabled=${runs.busy} onClick=${() => runs.act(row.name, action)}>${words}</button>`,
  );
  return html`<p>${children} ${presses}</p>
    ${(row.can ?? []).length > 0 && html`<${Rules} row=${row} home=${home} />`}`;
}
