// SPDX-License-Identifier: AGPL-3.0-or-later
// A lend in "What you lend", one line (`line`): its name, Closed or Not
// running first where friends can't open it, marked, a GROUP badge for
// each group it is lent to, and how many use it now, of how many it lets
// in at once when that is limited; then, not running, svrngs's Start of it
// where svrngs runs it; then Configure, a link to its own page
// (`LendPage`), which reads Needs you, lit as what to do is, where the
// lend waits on its lender (`undone`), as each group has one (the operator, 2026-12-05:
// a lend's settings opened in place made This computer thousands of
// pixels tall at scale, and nothing said whose they were); and I'm using
// it (`Mine`), shown and not offered where nobody can open the lend (the
// operator, 2026-12-06: no act that leads nowhere). A lend going with it
// (GIVE §6.1) is a line under it: its name and whether it is held, as
// the groups, count and hold are its main's. Just lent from its found row, whose line still holds the
// focus (running-here.js `Found`), its Configure takes the focus: the way to
// its settings and the offer to keep its program running, and the page
// is not moved from under the person.
// Its page: the line as its heading, I'm using it under it, then why
// friends can't open it, Keep sharing it when it is held; then, each part under its own heading, side
// by side where there is room (look.css `.parts`), who can open it, one box
// a group of HOME's, each by its stable id, and whether it is for programs,
// so friends see its address first; and lending by a link (lent-borrow.js);
// then the apps' account, a button for each change (lend-change.js CHANGE). A lend bundled with
// another says so, in place of I'm using it, who can open it and how many at once. What is seldom changed
// is folded under More settings: how many at once, its bundle (`GoesWith`), a header, and
// signing people in with svrngs, with the app form's fill once that is
// turned on (`SigningOn`). Then Stop lending, the offer to keep its
// program running, where it is shared only while that runs
// (keep-running.js), where svrngs runs it, its Start or Stop and rules
// (running-here.js `Run`), and last its activity, read after what changes
// it (the operator, 2026-12-05).
import { html, useMachine } from '../ui/view.js?v=__VERSION__';
import { Act, displayed, Field, Tick } from '../ui/parts.js?v=__VERSION__';
import { CHANGE } from './lend-change.js?v=__VERSION__';
import { GroupChoice, called } from './group-choice.js?v=__VERSION__';
import {
  UNTIL,
  clock,
  list,
  many,
  nextAt,
  notReady,
  notRunning,
} from '../question.js?v=__VERSION__';
import { answered } from './running-look.js?v=__VERSION__';
import { KeepRunning, approving } from './keep-running.js?v=__VERSION__';
import { Borrowing } from './lent-borrow.js?v=__VERSION__';
import { LendCode } from './lend-code.js?v=__VERSION__';
import { Conditions, Run } from './running-here.js?v=__VERSION__';
import { Badge } from '../ui/badge.js?v=__VERSION__';
import { Copy } from '../ui/copy.js?v=__VERSION__';
import { address } from './grouped.js?v=__VERSION__';
/** @import { Lend } from '../question.js?v=__VERSION__' */
/** @import { AppsAccount } from './lent-read.js?v=__VERSION__' */
/** @import { State, Message } from './lend-change.js?v=__VERSION__' */
/** @import { Choice } from './group-choice.js?v=__VERSION__' */
/** @import * as HOME from './home-reading.js?v=__VERSION__' */
/** @import { Targeted } from '../ui/view.js?v=__VERSION__' */

/**
 * A lend's line and its page: the lend, whether it signs people in with svrngs, HOME's
 * groups to lend it to, and HOME's `dispatch`, told to read again once it
 * changes.
 * @typedef {object} LentProps
 * @property {Lend & { sharing?: number, borrowing?: import('./lent-borrow.js?v=__VERSION__').Borrower[], activity?: { since: number, requests: number, errors: number, in_bytes: number, out_bytes: number, last_at: number } | null }} l
 * @property {boolean} [signs]
 * @property {AppsAccount} [account]
 * @property {string[]} [headers]
 * @property {Choice[]} groups
 * @property {HOME.PlaceProps['home']} home
 * @property {import('./running-here.js?v=__VERSION__').RunRow} [run] svrngs's run of it
 * @property {import('./running-here.js?v=__VERSION__').Runs} runs
 * @property {string} [me] this computer's key, for its code as its group reads it
 * @property {LentProps[]} [going] the lends going with it, each drawn as it is
 * @property {string[]} [can] the lends it may go with (what-you-lend.js `of`)
 */

/** @import { Signed } from './lend-change.js?v=__VERSION__' */

// What a lend's app form is filled with, the one time its lender turns
// signing people in with svrngs on: the issuer, the client and its secret,
// and the deviations in their words. The secret is shown here once and
// nowhere else, never in a request, a link or a trace line
// (SIGN_IN_WITH_SVRNGS §5 "Turning it on"): a read again keeps its row, so
// keeps it shown, and a load of the page, which reads none, shows it no
// more.
/** @param {{ c: Signed }} props */
function SigningOn({ c: fill }) {
  const after = `. ${fill.deviations} Copy the secret now: it is not shown again. `;
  return html`<p>Sign-in credentials created; app setup still required. Follow the app’s OpenID Connect setup guide: install any required OpenID Connect plugin, then configure it with issuer <code>${fill.issuer}</code>, client id <code>${fill.client_id}</code>, client secret <code>${fill.client_secret}</code>. Reach the issuer from the app server on this computer, not the computer of the person opening the app; a container has its own loopback. Test sign-in through the group’s app list after setup. <a href="https://github.com/alexsbryan/svrngs/tree/main/apps">App setup guides</a>${after}</p>`;
}

// The names of the groups a lend is lent to, "House and Trip", every id
// named, one this computer holds no group for by its start; '' for none.
/**
 * @param {Lend} lend
 * @param {Choice[]} groups
 */
const groupNames = (lend, groups) =>
  (lend.groups ?? []).map((id) => nameOf(id, groups)).join(' and ');

/** @param {string} id @param {Choice[]} groups */
const nameOf = (id, groups) => {
  const group = groups.find((held) => held.id === id);
  return group ? called(group, groups) : `a group this computer does not hold (${id.slice(0, 8)})`;
};

// Whoever a lend's trusted keys let in, by its lender's words for each
// (`Lend.trusts`), as `svrngs share` says it (cli.rs `open_to`); '' for none.
const passes = (/** @type {Lend} */ { trusts = [] }) =>
  trusts.length > 0 ? `whoever holds a pass from ${trusts.join(' or ')}` : '';

// Who the row says can open it: the names of the groups it is lent to,
// then whoever its keys let in, paused when neither, and a choice to make
// when the answer gave no groups.
/**
 * @param {Lend} lend
 * @param {Choice[]} groups
 */
export const lentTo = (lend, groups) => {
  // Absent is read as legacy, needing selection: never as every group.
  if (!lend.groups) return 'choose which groups can open it';
  const keys = passes(lend);
  if (lend.groups.length === 0) return keys ? `open to ${keys}` : 'paused, no group can open it';
  return `lent to ${groupNames(lend, groups)}${keys && `, and to ${keys}`}`;
};

/**
 * Each person a house must also agree for (door.rs `request`): what it agreed, in words, or the request to copy for
 * them alone, so no one else's name or ID goes with it (house-review).
 * @param {{ ask: NonNullable<NonNullable<Lend["measured"]>["requests"]>[number], groups: Choice[] }} props
 */
const HouseAsks = ({ ask, groups }) => {
  const house = nameOf(ask.group, groups);
  if (ask.unread)
    return html`<p>${house} can’t approve commands right now: ${ask.unread}. Asking again won’t change that.</p>`;
  return ask.people.map((who) => {
    const verbs = (ask.agreed?.[who.key] ?? []).map((verb) => verb.replaceAll('_', ' '));
    const copy = JSON.stringify({ ...ask, people: [who], agreed: undefined });
    const agreed =
      verbs.length > 0 && html`<p>${house} agreed: ${who.name} may ${verbs.join(' and ')}.</p>`;
    // A command still to agree, or none yet: the request again, so asking for the rest is never hidden.
    const asking =
      verbs.length < ask.commands.length &&
      html`<div><p>${house} must also agree before ${who.name} can use its commands: copy this request, then paste it into the app ${house} decides with. <${Copy} text=${copy} words=${{ copy: 'Copy the request', copied: 'Copied.', unwritten: ' Open Show the request and copy it from there.' }} /></p>
          <details><summary>Show the request</summary><label>About ${who.name} (…${who.key.slice(-6)} there): <input readonly value=${copy} /></label></details></div>`;
    return html`${agreed}${asking}`;
  });
};

// What a group agreed, by the part of its setting its record names, said after "agreed".
/** @type {Record<string, (said: import('../question.js?v=__VERSION__').Unbound) => string>} */
const AGREED = {
  at_once: (said) => `that at most ${said.at_once} of its people may use it at once`,
  members: ({ members }) =>
    `that only ${members.length > 0 ? list(members) : 'some of its people'} may use it`,
  job: () => 'what someone in a role may do with it',
  seat: () => 'who of its people holds a role for it',
  together: () => 'that some things with it are done only together',
  sanction: () => 'to pause or lower what someone may ask of it',
  delegates: () => 'to hand questions about it to one of its rooms',
};

// Why it isn't enforced, by the reason its record gives, said of the group.
/** @type {Record<string, (group: string) => string>} */
const UNENFORCED = {
  not_given: (group) =>
    `that’s your choice, not ${group}’s. Say yes to it where ${group} agrees its rules, and it holds`,
  outside_house: (group) => `it was put where nobody in ${group} decides`,
  no_ladder: (group) => `${group} hasn’t agreed its steps for pausing someone`,
  not_member: (group) => `it gives a role to someone who wasn’t one of ${group}’s people`,
  other_room: (group) => `${group} gave this question to another of its rooms`,
};

/**
 * Each setting a group has in force on this lend that binds only on its lender's yes (door.rs `request`): what it
 * agreed, and why it isn't enforced.
 * @param {{ lend: Lend, groups: Choice[] }} props
 */
const Unbound = ({ lend, groups }) =>
  (lend.measured?.unbound ?? []).map((said) => {
    const group = nameOf(said.group, groups);
    const agreed = AGREED[said.part]?.(said) ?? 'a rule on it';
    return html`<p>${group} agreed ${agreed}. It isn’t enforced on ${lend.name}: ${UNENFORCED[said.why]?.(group) ?? 'svrngs can’t say why'}.</p>`;
  });

/**
 * @typedef {{ name: string, account: AppsAccount, state: State, doing: { state: string }, send: (message: Message) => void }} AppsProps
 */

// What a password box hides and the browser never offers to fill.
const HIDDEN = { type: 'password', autocomplete: 'off' };

/**
 * How apps read a lend through its lender: whether an account or key is
 * made, how to make it, and its name and password, or the key its lender
 * makes in it (home.rs `readers`, `change`, `lent`; share.rs `key_of`),
 * typed here once, sent to this computer, and never drawn back.
 * @param {Omit<AppsProps, 'account'> & { account?: AppsAccount }} props
 */
function Apps({ name, account, state, doing, send }) {
  if (!account) return null;
  if (account.why) return html`<p>${account.why}</p>`;
  const what = account.key ? 'key' : 'account';
  const [typed, password] = [state.account ?? '', state.password ?? ''];
  const { make, how, field, to } = READS[what](name, typed, password);
  const said = account.kept
    ? `Apps your friends open can read your ${name} with the ${what} you made. They can’t change anything.`
    : `Apps can’t read your ${name} yet. To let them, ${make}.`;
  return html`
    <p>${said}</p>
    <details>
      <summary>${account.kept ? `Use a different ${what}` : `How to make the ${what}`}</summary>
      <p>In ${name}${account.by}: ${account.signs?.accounts}. ${how}</p>
      ${what === 'account' && html`<${Field} words="Account name: " name="account" value=${typed} send=${send} />`}
      <${Field} words=${field} name="password" value=${password} attrs=${HIDDEN} send=${send} />
      <${Act} words=${`Save the ${what}`} doing=${doing} on=${{ type: 'change', to }} send=${send} />
    </details>
  `;
}

// What Apps says and sends for each way apps read a lend: a key its lender
// makes and pastes, or an account's name and password, which svrngs signs
// in with once.
/** @type {Record<'key' | 'account', (name: string, typed: string, password: string) => { make: string, how: string, field: string, to: import('./lend-change.js?v=__VERSION__').To }>} */
const READS = {
  key: (name, _, password) => ({
    make: `make a key in ${name} and paste it here`,
    how: `Paste the key here. It stays on this computer and goes only to ${name}.`,
    field: 'The key: ',
    to: { key: password },
  }),
  account: (name, typed, password) => ({
    make: 'make one account for your group',
    how: `Then type that account’s name and password here. svrngs signs in once and keeps only what ${name} gives it, not the password.`,
    field: 'Its password: ',
    to: { readers: { name: typed, password } },
  }),
};

// What svrngs adds to each request it carries to a lend (home.rs `lent`,
// `change`; share.rs `adds_headers`): the names of the headers kept, never
// what they say, each with a button to stop it, and a header to add, its
// value sent once to this computer and kept there. A header of a name kept
// replaces it.
/** @param {Omit<AppsProps, 'account'> & { kept?: string[] }} props */
function Headers({ name, kept, state, doing, send }) {
  if (kept === undefined) return null;
  const header = state.header ?? 'Authorization';
  const said = kept.length
    ? `svrngs gives ${name} its key (${kept.join(' and ')}) with each request your friends make. They never see it.`
    : `Does ${name} ask for a key or password? Paste it here once: svrngs gives it to ${name} with each request your friends make, and they never see it. For llama-server started with --api-key abc123, that is Bearer abc123.`;
  /** @param {string} named @param {string} value */
  const to = (named, value) => ({ type: 'change', to: { header: { name: named, value } } });
  return html`
    <p>${said}</p>
    ${kept.map((named) => html`<${Act} words=${`Stop sending ${named}`} doing=${doing} on=${to(named, '')} send=${send} />`)}
    <${Field} words="Sent as (most use Authorization): " name="header" value=${header} send=${send} />
    <${Field} words="The key: " name="secret" value=${state.secret ?? ''} attrs=${HIDDEN} send=${send} />
    <${Act} words="Save the key" doing=${doing} on=${to(header, state.secret ?? '')} send=${send} />
  `;
}

// Why nobody can open a held lend (door.rs `answering`, SHARE_BINDING
// §5.5), said after its line's Closed, so none says closed again; then what
// answers on its port now, which Keep sharing it approves. A program
// svrngs can't tell is the one chosen took the port: the same program
// started again is followed by svrngs itself (door/bound.rs `adopted`).
const HELD = {
  unapproved: 'Nobody can open it until you approve what answers on its port now.',
  another: 'A program you haven’t chosen took its port, so svrngs closed it.',
  unjudged: 'svrngs can’t tell what answers on its port. Start it again.',
  changed: 'What runs it changed since you chose to keep sharing it when it starts again.',
};
// What svrngs read answering on a held lend's port now: nothing answering
// said apart from a read that failed, which the row names in `unread`
// (door.rs `offered`), with no `answers`.
/** @param {Lend} lend */
const answering = ({ answers = [], unread }) => {
  if (unread) return 'svrngs couldn’t read what answers on its port. Reload to look again.';
  const now = answers.map(answered).join(' and ');
  return now ? `Now answering: ${now}.` : 'Nothing answers on its port now.';
};

// A lend's line, on This computer and as its page's heading: where
// friends can't open it, Closed when it is held, else Not running
// (question.js `notRunning`), marked and in words, so the color is not
// the only sign; who can open it, a group's badge each, or the words for
// none (`lentTo`); and, open, how many use it now, of how many it lets in
// at once when that is limited. Why friends can't open it is said on its
// page (`why`).
// What each person has used of what its lender gives each (door.rs `measured`): who has used it all, for its row,
// and everyone's, for its page. Nothing where no amount is set or its count can't be read.
/** @param {Lend} lend */
const usedBy = ({ measured }) => {
  const { unit, per, limit, people } = measured?.used ?? { unit: '', per: 1, limit: 0, people: [] };
  const all = limit / per;
  const out = people.filter((one) => one.used >= limit).map((one) => one.person);
  const each = people.map(({ person, used }) => {
    if (used >= limit) return `${person} ${all} of ${all} ${unit}`;
    return `${person} ${used ? `${Number((used / per).toPrecision(2))} ${unit}` : 'none yet'}`;
  });
  return {
    all: out.length
      ? `${out.join(' and ')} ${out.length > 1 ? 'have' : 'has'} used all ${all} ${unit}`
      : '',
    each: each.length ? `${each.join(' · ')}.` : '',
  };
};

/** @param {Lend} lend */
const spent = (lend) =>
  !lend.part_of && usedBy(lend).all !== '' && html` · <strong>${usedBy(lend).all}</strong>`;

// What a lend friends can't open is marked: ended (door/mine.rs `ended`) before closed, before its program not
// running or not ready; '' when they can.
/** @param {Lend} lend */
const marked = (lend) => {
  if (lend.ended) return 'Ended';
  return lend.held ? 'Closed' : why(lend) && (notReady(lend) ? 'Not ready' : 'Not running');
};

/** @param {Lend} lend @param {Choice[]} groups */
const line = (lend, groups) => {
  const state = marked(lend);
  const using = (lend.limit ?? 0) > 0 ? `${lend.using} of ${lend.limit}` : lend.using;
  const own = !lend.part_of;
  return html`<span>${titled(lend)}${state && html` · <strong class="bad">${state}</strong>`}${own && whoOf(lend, groups)}${own && !state && ` · ${using} using`}${own && !state && lend.ends !== undefined && ` · ends ${clock(lend.ends)}`}${spent(lend)}${codeOf(lend)}</span>`;
};

// What a set of pages and ports says once: raw admission lets in members alone (door/udp.rs `admitted`).
/** @param {Lend[]} set */
const linked = (set) =>
  set.some((lend) => lend.raw) &&
  set.some((lend) => !lend.raw) &&
  html`<p>A guest with a link opens its pages, not its ports.</p>`;

// A lend's name, and a device lent by its ticket said so by its key (home.rs `lent`).
/** @param {Lend} lend */
const titled = (lend) =>
  html`<strong>${displayed(lend, lend.name)}</strong>${lend.device && ` · a device, ${lend.device}`}`;

// Whether a lend's code is shown, or an agent's share suggested showing
// it (lend-code.js), said inside its line; nothing else lit by it.
/** @param {Lend} lend */
const codeOf = ({ source, proposed }) => {
  if (source) return ' · code shown';
  return proposed ? ' · code suggested' : '';
};

// Who can open a lend, for its line: a group's badge each, and whoever its
// keys let in; or, lent to no group, `lentTo`'s words.
/** @param {Lend} lend @param {Choice[]} groups */
const whoOf = (lend, groups) => {
  const ids = lend.groups ?? [];
  if (ids.length === 0) return ` · ${lentTo(lend, groups)}`;
  const badges = ids.map((id) => html` · <${Badge}>Group<//> ${nameOf(id, groups)}`);
  return [...badges, passes(lend) && ` · and ${passes(lend)}`];
};

// Why friends can't open a lend: held, what it is held for and what answers
// now; not answering, how to start it; '' when they can.
/** @param {Lend} lend */
const why = (lend) => {
  if (lend.ended) return `Ended ${clock(lend.ends ?? 0)}. Nobody can open it.`;
  return lend.held
    ? `${HELD[lend.held]} ${answering(lend)}`
    : notRunning(lend, 'Start it yourself, or have svrngs keep it running, below.') ||
        notReady(lend, 'Its own page said it can’t work yet', 'what it needs');
};

// Keep sharing it, offered by the token alone: svrngs lists one only where
// approving it would be taken (share.rs `approve`), so the page doesn't
// judge the hold itself. It approves everything the line says answers now,
// by that token, with the first process shown, if one (lend-change.js
// `approve`). Where another program took the port, it shares that instead.
/** @param {{ lend: Lend, doing: { state: string }, send: (message: Message) => void }} props */
function Keep({ lend, doing, send }) {
  if (!lend.token) return null;
  const first = lend.answers?.[0];
  const shown = { token: lend.token, pid: first?.pid, start: first?.start };
  return html`<${Act} words=${approving(lend)} doing=${doing} on=${{ type: 'approve', shown }} send=${send} />`;
}

// How friends' cells lead with a lend that opens in a tab: its name, or,
// ticked, for a program such as a chat app or a coding tool, Play and the
// address it copies (lend-name.js). The lender's to say, since what answers
// on its port never says which its friends want; a tick is said as one to
// a screen reader, ticked or not, and posts as it changes.
/** @param {{ lend: Lend, doing: { state: string }, send: (message: Message) => void }} props */
function Programs({ lend, doing, send }) {
  if (lend.raw) return null;
  /** @param {Targeted<HTMLInputElement>} box */
  const change = (box) =>
    send({ type: 'change', to: { 'for-programs': box.currentTarget.checked } });
  const words = ' For programs, such as a chat app: your friends see its address first.';
  return html`<${Tick} on=${Boolean(lend.for_programs)} disabled=${doing.state === 'busy'} change=${change}>${words}<//>`;
}

// I'm using it (svrn-docs LENDER_HOLD §3.7), on the lend's line, and
// under its heading on its page: first what it will do, as the node decided
// (`holds`), then its three ends; while held, what it does now, I'm done
// and Change end time. A time picked is this computer's, the page's clock
// the node's, and one already past today is tomorrow's, said on its button
// before it is pressed, and its instant taken when it is (lend-change.js
// `until`). A hold the node can't read says so, and I'm done stays its way
// out.

// What a held lend's row says it does now, from the node's decision.
/** @param {NonNullable<Lend['mine']>} mine */
const holding = ({ back, held }) => {
  if (back === null)
    return 'svrngs can’t read whether you’re using it, so nobody else can open it.';
  const until = back === 'done' ? 'until you’re done' : `until ${clock(back.at)}`;
  if (held === 'lock') return `You’re using it. Sharing is paused ${until}.`;
  return `You’re using one of its ${held.place + 1} places ${until}. Your group can still use the rest.`;
};

/** @param {{ lend: Lend, shut: string, state: State, doing: { state: string }, send: (message: Message) => void }} props */
function Mine({ lend: { name, mine, holds }, shut, state, doing, send }) {
  if (mine === undefined && holds === undefined) return null;
  // Nobody can open it, so there is no sharing to pause: shown, not offered.
  if (!mine && shut) return html`<button disabled>I’m using it</button>`;
  const at = state.until ? nextAt(state.until) : 0;
  /** @param {{ at: number } | 'done' | null} back */
  const to = (back) => ({ type: 'change', to: { mine: back } });
  const ends = html`
    <${Act} words="For an hour" doing=${doing} on=${{ type: 'hour' }} send=${send} />
    <${Field} words="Until: " name="until" value=${state.until ?? ''} attrs=${{ type: 'time' }} send=${send} />
    ${at > 0 && html`<${Act} words=${`Until ${clock(at)}`} doing=${doing} on=${{ type: 'until' }} send=${send} />`}
    <${Act} words="Until I’m done" doing=${doing} on=${to('done')} send=${send} />
  `;
  if (!mine) {
    const does =
      holds === 'lock'
        ? `Sharing will pause while you use ${name}.`
        : 'You’ll keep one place. Your group can still use it.';
    return html`<details><summary>I’m using it</summary><p>${does}</p>${ends}</details>`;
  }
  return html`
    <p>${holding(mine)}</p>
    <${Act} words="I’m done" doing=${doing} on=${to(null)} send=${send} />
    <details><summary>Change end time</summary>${ends}</details>
  `;
}

// How many people at once, on a lend's page: a companion's is its main's, so not shown (GIVE §6.1 #2).
/** @param {{ lend: Lend, state: State, doing: { state: string }, send: (message: Message) => void }} props */
function HowMany({ lend, state, doing, send }) {
  if (lend.part_of) return null;
  const value = state.many ?? String(lend.limit ?? '');
  const everyone = { type: 'change', to: { limit: null } };
  return html`
    <${Field} words="How many people at once: " value=${value} attrs=${{ type: 'number', min: 1 }} send=${send} />
    <${Act} words="Let in this many" doing=${doing} on=${{ type: 'many', value }} send=${send} />
    ${(lend.limit ?? 0) > 0 && html`<${Act} words="Let everyone in" doing=${doing} on=${everyone} send=${send} />`}
  `;
}

// Each person's allowance of what its door can count (home.rs `measured`), typed in the unit the node names: no measure
// is known here, so the next app's shows the same. Start again gives everyone a new balance; a new amount keeps theirs;
// Remove limit is its own press, never 0 or blank.
/** @param {{ lend: Lend, state: State, doing: { state: string }, send: (message: Message) => void }} props */
function Allowances({ lend: { measured }, state, doing, send }) {
  return (measured?.can ?? []).map(({ measure, unit, per }) => {
    const set = measured?.set.find(
      (one) => JSON.stringify(one.measure) === JSON.stringify(measure),
    );
    const value = state[`allowance ${unit}`] ?? (set ? String(set.per_person / per) : '');
    const to = { type: 'allowance', measure, value, per };
    const again = { type: 'change', to: { reset: measure } };
    const off = { type: 'change', to: { allowance: [measure, null] } };
    return html`<p>
      <${Field} name=${`allowance ${unit}`} words=${`Each person may use, in ${unit}: `} value=${value} attrs=${{ type: 'number', min: 0 }} send=${send} />
      <${Act} words="Set what each may use" doing=${doing} on=${to} send=${send} />
      ${set && html`<${Act} words="Start everyone again" doing=${doing} on=${again} send=${send} />`}
      ${set && html`<${Act} words="Remove limit" doing=${doing} on=${off} send=${send} />`}
    </p>`;
  });
}

// A lend's end (door/mine.rs `ended`): none, when, or that it ended, which its page says above (`why`); one press adds
// it, changes it, or lends again, which starts everyone's amount again and says so where one is set. Its instant is
// this computer's clock's as it is pressed (question.js `endAt`).
/** @param {{ lend: Lend, state: State, doing: { state: string }, send: (message: Message) => void }} props */
function Ends({ lend: { ends = 0, ended, measured }, state, doing, send }) {
  const again = ended && measured?.set[0] ? ', and start everyone again' : '';
  const press = ended ? `Lend again${again}` : `${ends > 0 ? 'Change the' : 'Add an'} end`;
  const said = ends > 0 ? !ended && `Ends ${clock(ends)}. ` : 'Lent until you stop it. ';
  return html`<p>${said}<${Field} name="ends" words="Until: " value=${state.ends ?? 'week'} options=${UNTIL} send=${send} />
    <${Act} words=${press} doing=${doing} on=${{ type: 'ends', again: Boolean(ended) }} send=${send} /></p>`;
}

// Bundles (GIVE §6.1 #7): a companion unbundles; a lend alone bundles with another alone, which then decides
// who can open it and how many at once. Each asks first what changes (`Asking`). No "…": here it means still at work.
/** @param {{ lend: Lend, can: string[], state: State, doing: { state: string }, send: (message: Message) => void }} props */
function GoesWith({ lend, can, state, doing, send }) {
  /** @param {string | null} main */
  const to = (main) => ({ type: 'change', to: { with: main } });
  if (lend.part_of)
    return html`<${Act} words="Unbundle" doing=${doing} on=${to(null)} send=${send} />`;
  // One list however many lends there are, its likeliest first (what-you-lend.js `can`), as typed into `state.with`.
  const main = state.with && can.includes(state.with) ? state.with : can[0];
  const options = can.map((name) => /** @type {[string, string]} */ ([name, name]));
  return (
    main !== undefined &&
    html`<p><${Field} name="with" words="Bundle with " value=${main} options=${options} send=${send} />
      <${Act} words="Bundle" doing=${doing} on=${to(main)} send=${send} /></p>`
  );
}

// What a change the node asked about first says (home.rs `change`): its
// words, its yes, and Cancel: Pause sharing for a limit, for a bundle the one it joins or Unbundle.
/** @param {{ state: State, doing: { state: string }, send: (message: Message) => void }} props */
function Asking({ state: { asking }, doing, send }) {
  if (!asking) return null;
  const pause = { type: 'pause', to: asking.to };
  const set = typeof asking.to === 'object' && 'with' in asking.to ? asking.to.with : undefined;
  const yes =
    set === undefined ? 'Pause sharing' : `Yes, ${set ? `bundle with ${set}` : 'unbundle'}`;
  return html`<p>${asking.words}</p>
    <${Act} words=${yes} doing=${doing} on=${pause} send=${send} />
    <${Act} words="Cancel" doing=${doing} on=${{ type: 'changed', why: 'not paused' }} send=${send} />`;
}

const activityDetail = (/** @type {LentProps['l']['activity']} */ activity) => {
  if (activity === null) return html`<p class="activity">Shared HTTP activity cannot be read.</p>`;
  if (!activity) return null;
  const mb = (/** @type {number} */ bytes) => `${(bytes / 1_000_000).toFixed(2)} MB`;
  const date = (/** @type {number} */ at) => new Date(at * 1000).toLocaleString();
  return html`<p class="activity">Shared HTTP activity since ${date(activity.since)}: ${many(activity.requests, 'request')}, ${many(activity.errors, 'error')} or unanswered; ${mb(activity.in_bytes)} received, ${mb(activity.out_bytes)} sent. ${activity.last_at ? `Last request ${date(activity.last_at)}.` : 'No requests yet.'}</p>`;
};

// The CHANGE a lend's line and its page each send through, and whether
// one is being sent, which its acts show.
/** @param {Lend} lend @param {HOME.PlaceProps['home']} home */
const useChange = (lend, home) => {
  /** @type {() => State} */
  const first = () => ({ at: { change: 'idle' }, said: '', groups: lend.groups ?? [] });
  const [state, send] = useMachine('CHANGE', CHANGE(lend.name, home), first());
  return { state, send, doing: { state: state.at.change === 'changing' ? 'busy' : 'idle' } };
};

/** @param {Pick<LentProps, 'l' | 'account' | 'groups' | 'home' | 'run' | 'runs' | 'going'>} props */
export function Lent({ l: lend, account, groups, home, run, runs, going = [] }) {
  const { state, send, doing } = useChange(lend, home);
  // Not running: svrngs's Start of it here, where svrngs runs it.
  const start = run?.presses.find(([press]) => press === 'start');
  // Needs you where the lend waits on its lender: an account or key for apps to make, or what answers on its port to approve.
  const undone = (account !== undefined && !account.kept) || Boolean(lend.held);
  const words = undone ? 'Needs you' : 'Configure';
  return html`
    <li>
      ${line(lend, groups)}
      ${start && html`<button disabled=${runs.busy} onClick=${() => runs.act(lend.name, 'start')}>${start[1]}</button>`}
      <a class=${words === 'Needs you' ? 'lit' : ''} href=${address('computer', '', lend.name)} aria-label=${`${words}: ${lend.name}`}>${words}</a>
      ${!lend.part_of && html`<${Mine} lend=${lend} shut=${why(lend)} state=${state} doing=${doing} send=${send} />`}
      ${going.length > 0 && html`<ul>${going.map((props) => html`<${Lent} key=${props.l.name} ...${props} />`)}</ul>`}
      ${linked([lend, ...going.map((props) => props.l)])}
    </li>
  `;
}

// The symbol is part of the text. A person can also type or paste one of their own.
const icons = { '★': 'Star', '♥': 'Heart', '♫': 'Music', '◆': 'Gem', '✿': 'Flower', '☀': 'Sun' };
/** @param {Lend} lend @param {ReturnType<typeof useChange>} edit */
function appearance(lend, { state, send, doing }) {
  const display = state.display ?? lend.display ?? '';
  const mark = display.match(/^[\p{S}\p{M}\u200d]+(?=\s|$)/u)?.[0] ?? '';
  const choose = (/** @type {string} */ symbol) => {
    if (!symbol) return;
    const plain = display.slice(mark.length).trimStart();
    const value = symbol === mark ? plain : `${symbol} ${plain}`;
    send({ type: 'typed', field: 'display', value });
  };
  const icon = (/** @type {[string, string]} */ [symbol, name]) =>
    html`<button type="button" disabled=${doing.state === 'busy'} aria-label=${name} aria-pressed=${symbol === mark} onClick=${() => choose(symbol)}>${symbol}</button>`;
  const add = (/** @type {Targeted<HTMLFormElement>} */ event) => {
    event.preventDefault();
    const form = event.currentTarget;
    choose(/** @type {HTMLInputElement} */ (form.elements.namedItem('symbol')).value.trim());
    form.reset();
    if ('hidePopover' in form) form.hidePopover();
  };
  const save = { type: 'change', to: { display: display.trim() || null } };
  return html`<details class="appearance">
      <summary>Name and icon</summary>
      <${Field} name="display" words="Display name for everyone" value=${display} attrs=${{ placeholder: lend.name }} send=${send} />
      <div>${Object.entries(icons).map(icon)}<button type="button" disabled=${doing.state === 'busy'} aria-label="Custom icon" title="Custom icon" popovertarget="custom-icon">⋯</button></div>
      <form id="custom-icon" popover="auto" aria-label="Custom icon" onSubmit=${add}>
        <label>Type or paste a symbol<input name="symbol" autofocus autocomplete="off" required /></label>
        <button>Add icon</button>
      </form>
      <${Act} words="Save name" doing=${doing} send=${send} on=${save} />
      ${lend.display && html`<${Act} words="Reset" doing=${doing} send=${send} on=${{ type: 'change', to: { display: null } }} />`}
      <span class="bad" aria-live="polite">${state.displayError}</span>
    </details>`;
}

/** @param {LentProps} props */
export function LendPage(props) {
  const { l: lend, signs, account, headers, groups, home, run, runs, me, can = [] } = props;
  const edit = useChange(lend, home);
  const { state, send, doing } = edit;
  // What two of the page's acts send, named so each act is one line.
  const [sign, audience] = [{ type: 'sign' }, { type: 'audience' }];
  const signIn = signs
    ? html`Sign-in credentials created; app setup still required. Follow the app’s OpenID Connect setup guide, then test sign-in through your group’s app list. <a href="https://github.com/alexsbryan/svrngs/tree/main/apps">App setup guides</a>. `
    : html`<${Act} words="Sign people in with svrngs" doing=${doing} on=${sign} send=${send} />`;
  return html`
    <h1 aria-live="polite">${line(lend, groups)}</h1>
    ${!lend.part_of && appearance(lend, edit)}
    ${
      lend.part_of
        ? html`<p>Bundled with ${lend.part_of}, which decides who can open it and how many at once.</p>`
        : html`<${Mine} lend=${lend} shut=${why(lend)} ...${edit} />`
    }
    <p hidden=${!why(lend)}>${why(lend)}</p>
    <${Keep} lend=${lend} doing=${doing} send=${send} />
    <div class="parts">
      ${
        !lend.part_of &&
        html`<div>
          <h3>Who can open it</h3>
          <${GroupChoice} groups=${groups} ticked=${state.groups} waiting=${doing.state === 'busy'} send=${send} />
          <${Act} words="Save who can open this" doing=${doing} on=${audience} send=${send} />
          <${Programs} lend=${lend} doing=${doing} send=${send} />
          <${Ends} lend=${lend} ...${edit} />
          <${Allowances} lend=${lend} ...${edit} />
          ${usedBy(lend).each !== '' && html`<p>${usedBy(lend).each}</p>`}
          <${Conditions} lend=${lend} ...${edit} />
          ${(lend.measured?.requests ?? []).map((ask) => html`<${HouseAsks} ask=${ask} groups=${groups} />`)}
          <${Unbound} lend=${lend} groups=${groups} />
        </div>`
      }
      <${Borrowing} lend=${lend} groups=${groups} ...${edit} />
      <${LendCode} lend=${lend} who=${groupNames(lend, groups)} me=${me} home=${home} />
    </div>
    <${Apps} name=${lend.name} account=${account} ...${edit} />
    <details>
      <summary>More settings</summary>
      <${HowMany} lend=${lend} ...${edit} />
      <${GoesWith} lend=${lend} can=${can} ...${edit} />
      <${Asking} ...${edit} />
      <${Headers} name=${lend.name} kept=${headers} ...${edit} />
      ${signIn}
      ${state.shown && html`<${SigningOn} c=${state.shown} />`}
    </details>
    <${Act} words="Stop lending" doing=${doing} on=${{ type: 'change', to: 'stop' }} send=${send} />
    ${state.said}
    <${KeepRunning} lend=${lend} who=${groupNames(lend, groups)} home=${home} />
    <${Run} row=${run} runs=${runs} home=${home} />
    ${activityDetail(lend.activity)}
  `;
}
