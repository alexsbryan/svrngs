// SPDX-License-Identifier: AGPL-3.0-or-later
// svrngs's words: its question, what apps use, who was removed from the
// group, who is visiting, who is on now and what is in it, in
// one wording for the two pages that ask a person, the home page on a
// computer (home.rs serves this file) and the group's page on a phone
// (scripts/build-web.sh gives it this file). Its words are DESIGN §1's, a
// lend named as the bare command names it (svrngs cli.rs `lends`). Words
// only: the parts in ui/ draw them, and each page keeps how it
// asks a lend's choices and posts a yes or a stop (REVIEW_FINDINGS #110,
// #113).

/** @import * as Contract from './contract.js?v=__VERSION__' */

/**
 * A lend, as a computer's node lists it to either page (/people/lends,
 * /v1/lends): the app contract's `Lend` (contract/svrngs.yaml), what a
 * computer finds of it there, `Lent`'s, and what svrngs's own pages read of
 * it beside, `Shown`. `called` is `apart`'s.
 * @typedef {Contract.Lend & Partial<Contract.Lent> & Shown} Lend
 */

/**
 * Each measure a lend's door can count, with the unit its lender types and how many it counts, and the allowances set.
 * @typedef {string | { service: string }} Measure
 * @typedef {{ at_least: number } | { more_than: number }} Bound
 * @typedef {{ can: { measure: Measure, unit: string, per: number }[], set: { measure: Measure, per_person: number }[],
 *   readings: { reading: string, says: string, unit: string, per: number }[], conditions: { reading: string, bound: Bound }[], requests?: { group: string, commands: unknown[], people: { key: string, name: string }[], agreed?: Record<string, string[]>, unread?: string | null }[],
 *   used?: { unit: string, per: number, limit: number, people: { person: string, used: number }[] }, unbound?: Unbound[] }} Measured
 * @typedef {{ group: string, part: string, why: string, at_once: number | null, members: string[] }} Unbound
 */

/**
 * What svrngs's own pages read of a lend beside the app contract's.
 * @typedef {object} Shown
 * @property {'another' | 'unjudged' | 'unapproved' | 'changed'} [held] why nobody can
 *   open it, in its lender's own `/lent` (door.rs `answering`)
 * @property {import('./page/running-look.js').Answer[]} [answers] what
 *   answers on its port now, there too, when it is held (door.rs `offered`):
 *   `[]` nothing, absent where svrngs couldn't read it (`unread`)
 * @property {{ why: 'no_reader' | 'failed', detail?: string }} [unread] why
 *   svrngs couldn't read what answers on a held lend's port (uid.rs `Unread`)
 * @property {string} [token] what `answers` shows, which approving it sends
 *   back so what changed since is refused (door.rs `offered`); listed only
 *   where approving it would be taken, so it alone offers Keep sharing it
 * @property {{ unit: string, per: number, limit: number, left?: number }[]} [given] what its lender gives the asker (door.rs `given`)
 * @property {number} [ends] when it ends, a Unix second (lend.rs `Terms::ends`)
 * @property {boolean} [ended] whether its lender's door reads that as past (door/mine.rs `ended`)
 * @property {string[] | null} [groups] the stable ids of the groups that may
 *   open it, in the owner's own `/lent` answer: `[]` paused, `null` legacy
 *   and needing selection (SCOPE_PARALLEL.md, owner `GET /lent`)
 * @property {string[]} [trusts] its lender's words for each key it trusts, in
 *   its lender's own `/lent` alone (door.rs `offered`)
 * @property {Measured} [measured] what its door can count of each person, in the unit its lender types, and the
 *   allowances set, in its lender's own `/lent` alone (home.rs `measured`)
 * @property {string} [called] its lender, as `called` tells namesakes apart
 * @property {boolean} [yours] whether its lender is the person looking (`lentBy`)
 * @property {string} [proposed] the folder an agent's share suggested showing its
 *   code from, in its lender's own list alone (home.rs `lent`)
 * @property {string} [device] the key, short, of the device it is lent from
 *   by its ticket, in its lender's own list alone (home.rs `lent`)
 * @property {Held} [holds] what I'm using it would do now, in `/lent` alone
 */

/** @typedef {Contract.Held} Held */

/** @typedef {Contract.Joined} Joined */

/** @typedef {Contract.Named} Named */

/** @typedef {Contract.PeopleRow} PeopleRow */

/** @typedef {Contract.Removal} Removal */

/** @typedef {Contract.Shelved} Shelved */

// A lend as a person reads it: "Ana’s taste", and "Sam’s tonights-picks
// (movie-night)" when its name and kind differ; an app the group carries
// by the name its page gives itself, its `title`, else by its kind,
// "Money", its lend name holding the group's id (lend.rs `carried`) and
// its copies everyone's, a `-` in it said as a space: a kind is one word
// (declared.rs `valid_header_name`), and "House-rules" reads "House rules". On your own page yours is "your
// navidrome", by key (`lentBy`), never by a name anyone can take.
/** @param {string} kind */
export const spoken = (kind) => kind.replaceAll('-', ' ');
// A lend's label, the first name of its origin here: what /to, /choices
// and /reaching name it by. A split answers one part at least, so its
// first is there.
/**
 * @param {{ origin: string }} lend
 * @returns {string}
 */
export const label = (lend) => /** @type {string} */ (new URL(lend.origin).hostname.split('.')[0]);
/** @param {Pick<Lend, 'name' | 'kind' | 'person' | 'group' | 'called' | 'yours' | 'title'>} lend */
export const named = (lend) => {
  if (lend.group) return lend.title ?? spoken(lend.kind);
  const name = lend.name === lend.kind ? lend.name : `${lend.name} (${lend.kind})`;
  return `${lend.yours ? 'your' : `${lend.called ?? lend.person}’s`} ${name}`;
};

// What opening `lend` in `group` agrees to, said beside its open on
// both pages. The open names the app, and pressing it is the yes
// (svrn-docs WHAT_CAN_ACT_AS_YOU §9); said on the button,
// these words read as a grant asked of the person, Ana's 5 of 5 times
// (svrn-docs rings/demo/xenia/findings/first-set/after-join-reads-as-permissions.md; the
// operator, 2026-10-26). An app the group carries reads and writes its own
// part of the group's record, and says what it is for in its own line,
// `about`, in quotes, as its words and never svrngs's; an
// app on a port may write its own part as you, by naming it
// (capability-signed's F1), which svrngs cannot know it does until it does,
// so the words say what opening it allows, never that it writes (one agent
// run, 2026-11-09: the page said a guestbook that wrote nothing "writes what
// you say there into Friends’s record"); a lend declared to read kinds (`--reads`, or a
// carried app's reads.txt) opens your friends' lends of them as you. Made
// from what the lend declares, never its kind of app. A carried app's says
// what it is for first, then what opening it lets it do: led by "It reads and writes", Ana read it as
// done on her behalf without her yes ("Money can read and write who owes
// whom on my behalf, and I never agreed to that", the fifth set, `together`
// run 1; svrn-docs rings/demo/xenia/findings/said-too-much-the-group-s-page.md).
// An app whose page says no line says none beside its open, where "this
// app's shared entries" told nobody anything.
// What opening `lend` lets it do, in one sentence: `agreed` says it beside
// the open, and the home page's index says it once, as the caption of the
// apps that share it (home/page/index.js).
/**
 * @param {Lend} lend
 * @param {{ name?: string | null }} group
 */
export const may = (lend, group) => {
  const name = group.name ?? 'your group';
  if (!lend.group) return `Opening it lets it write its own part of ${name}’s record, as you.`;
  const reads = (lend.reads ?? []).length > 0;
  return `Opening it lets it ${reads ? 'read but never write' : 'read and write only its own entries'}, as you in ${name}.`;
};
// `above`: the sentences of `may` already said over the list this is said
// in, which it does not say again.
/**
 * @param {Lend} lend
 * @param {{ name?: string | null }} group
 * @param {string[]} [above]
 */
export const agreed = (lend, group, above = []) => {
  const reads = lend.reads ?? [];
  // The open's own line names them (`readLine`) where it was told what it
  // reads; this computer's own app, which needs no yes, says it by kind.
  const also =
    reads.length > 0 &&
    !lend.reading &&
    `It also opens your friends’ ${reads.map(spoken).join(' and ')} as you, and they can see what it asks.`;
  const what = lend.group && lend.about && `“${lend.about}”`;
  const opening = may(lend, group);
  // What its page asks that apps can't load, before anyone opens it
  // (EXTENSION_POINT §6.3): else a blank page says nothing.
  const told = lend.group && lend.check;
  return [what, !above.includes(opening) && opening, also, told].filter(Boolean).join(' ');
};

// Until when a guest visits (svrn-docs GUESTS §5 "The pages"), as
// every member's page shows them (ui/visitors.js): a day and an hour.
/** @param {{ until: number }} visit */
export const until = (visit) =>
  new Date(visit.until * 1000).toLocaleString([], {
    weekday: 'long',
    hour: 'numeric',
    minute: '2-digit',
  });

// One copy of each app a group carries, the first listed, and every other
// lend as it is: each computer holding the app lends its copy
// (svrn-docs COMMUNITY_APPS §7, found 4).
/**
 * @template {Lend} L
 * @param {L[]} lent
 */
export const once = (lent) =>
  lent.filter(
    (lend, i) =>
      !lend.group ||
      lent.findIndex((other) => other.group === lend.group && other.kind === lend.kind) === i,
  );

// The main a lend goes with, where its lender lists it (GIVE §6.1); an older svrngs's row never has one.
/** @template {Lend} L @param {L[]} lent @param {Lend} lend */
export const main = (lent, lend) =>
  lent.find((one) => one.key === lend.key && one.name === lend.part_of && !one.group);

// svrngs's question: may the app lent as `app` use the lend `lend`?
/**
 * @param {Lend} app
 * @param {Lend} lend
 */
export const question = (app, lend) => `Let ${named(app)} use ${named(lend)}?`;

// A removal, a leave or an ask to remove, as everyone in the group is
// shown it: "cy asked to remove dee on
// 12 Oct 2026, 14:03", "ana left on …", the time in the browser's own words.
// Each is told apart among the people rows and the two the removal names.
/**
 * @param {Removal} gone
 * @param {Named[]} [rows]
 */
export const removal = (gone, rows = []) => {
  const all = [
    ...rows,
    { person: gone.by, person_key: gone.by_key, joined: gone.by_joined },
    { person: gone.of, person_key: gone.of_key, joined: gone.of_joined },
  ];
  const of = called(all, gone.of_key) ?? gone.of;
  const at = new Date(gone.at * 1000).toLocaleString([], {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
  if (gone.said === 'left') return `${of} left on ${at}`;
  const by = called(all, gone.by_key) ?? gone.by;
  const did = gone.said === 'removed' ? 'removed' : 'asked to remove';
  return `${by} ${did} ${of} on ${at}`;
};

// The line said when what apps use of `lend` cannot be asked of its
// lender's computer.
/** @param {Lend} lend */
export const unasked = (lend) =>
  `${lend.person}’s computer cannot say now what apps use ${named(lend)}.`;

// The line said when an ask names an app or a lend not lent, or not
// asking, on the page asked: the home page all your groups', the group's
// page its group's (REVIEW_FINDINGS #113).
export const unlent = 'That app, or what it asks to use, is not lent here now.';

const MONTHS = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');

// `count` of a thing, as `one` or, any other count, `more`, an s added
// unless said.
/** @param {number} count @param {string} one @param {string} [more] */
export const many = (count, one, more = `${one}s`) => `${count} ${count === 1 ? one : more}`;

// A day, from seconds, in this computer's or phone's time, or in UTC when
// `utc`: its number and its month's first three letters, "3 Oct", as the
// command says it (chrono's `%-d %b`, cli.rs `namesakes_said`), never the
// browser's locale, which differs from it (#157).
/**
 * @param {number} seconds
 * @param {boolean} [utc]
 */
export const day = (seconds, utc) => {
  const date = new Date(seconds * 1000);
  const month = utc ? date.getUTCMonth() : date.getMonth();
  return `${utc ? date.getUTCDate() : date.getDate()} ${MONTHS[month]}`;
};

// When someone joined, as both pages tell two of one name apart: its day
// in UTC, one for everyone, as a lend's alias carries it from one person's
// browser to another's (`alias`), where two browsers' own days near
// midnight differ, one at UTC+14 and one at UTC-11 always. So the name the
// page shows beside a lend and the alias it gives to keep say one day.
/** @param {Joined} joined */
export const joinedSaid = (joined) =>
  joined === 'started' ? 'started the group' : `joined ${day(joined.at, true)}`;

// The person whose first key is `key`, as the people rows `rows`
// (/v1/rail/people) name them (svrn-docs WHAT_CAN_ACT_AS_YOU §9): their name, and where someone else in `rows`
// shares it, when they joined, `when` saying it, "ada (joined 3 Oct)" (its
// day in UTC, `joinedSaid`), as the command tells them apart (cli.rs
// `joined_said`); undefined for a key no row holds. Who did something is
// told by key, never by name.
// `you`, the first key of the person looking, says them "you" on their
// own pages (ui/door.js), so "you" tells them from a namesake already.
/**
 * @param {Named[]} rows
 * @param {string | undefined} key
 * @param {(joined: Joined) => string} [when]
 * @param {string} [you]
 */
export const called = (rows, key, when = joinedSaid, you) => {
  const person = rows.find((row) => row.person_key === key);
  if (!person) return undefined;
  if (key === you) return 'you';
  const namesake = rows.some(
    (row) => row.person === person.person && ![key, you].includes(row.person_key),
  );
  return namesake ? `${person.person} (${when(person.joined)})` : person.person;
};

// The first key of the person whose device key is `key`, of the people
// rows: who a computer or phone is, by key, never by name.
/** @param {PeopleRow[]} rows @param {string | undefined} key */
export const personOf = (rows, key) => rows.find((row) => row.key === key)?.person_key;

// `lend` given `called`, its lender as `called` says them by the key of
// the computer lending it, so `named` tells two lenders of one
// name apart: the one way a lend read from a group is given whose it is.
// Given `me`, this device's key, one its person lends is `yours`.
/**
 * @template {{ key: string }} T
 * @param {T} lend
 * @param {PeopleRow[]} rows
 * @param {string} [me]
 * @returns {T & { called: string | undefined, yours: boolean }}
 */
export const lentBy = (lend, rows, me) => {
  const by = personOf(rows, lend.key);
  return {
    ...lend,
    called: called(rows, by),
    yours: by !== undefined && by === personOf(rows, me),
  };
};

// Each of `lent` given `called` in place, as `lentBy` gives it.
/**
 * @param {Lend[]} lent
 * @param {PeopleRow[]} rows
 */
export const apart = (lent, rows) => {
  for (const lend of lent) {
    lend.called = lentBy(lend, rows).called;
  }
};

// A lend's alias (svrn-docs rings/current/IN_THE_BROWSER.md, "Decided";
// DESIGN §3, "Lent apps", call 1), what the group's page opens by name at
// `#open=<alias>`: its name at whose it is, "films@Sam", whose as `apart`
// says it, so two lenders of one name are told apart by when each joined,
// "films@Sam (joined 24 Oct)", and two computers of one person lending one
// name by when each computer joined, "films@Sam (computer joined 25 Oct)";
// an app the group carries by its kind, "Money", as `once` lists one copy.
// Every page reads the same record, so an alias names the same lend on
// each, its day in UTC (`joinedSaid`) whatever the browser's time zone.
// `rows` the people rows.
/**
 * @param {Lend} lend
 * @param {Lend[]} lent
 * @param {PeopleRow[]} rows
 */
export const alias = (lend, lent, rows) => {
  const at = (/** @type {Lend} */ one) => `${one.name}@${one.called ?? one.person}`;
  const computer = rows.find((row) => row.key === lend.key);
  if (lend.group) return lend.kind;
  const shared = lent.some(
    (other) => !other.group && other.key !== lend.key && at(other) === at(lend),
  );
  if (shared && computer) return `${at(lend)} (computer ${joinedSaid(computer.joined)})`;
  return at(lend);
};

// The lends of `lent` the alias `wanted` names: one, else none or more than
// one, which the page says, never a nearest match.
/**
 * @template {Lend} L
 * @param {string} wanted
 * @param {L[]} lent
 * @param {PeopleRow[]} rows
 */
export const aliased = (wanted, lent, rows) =>
  once(lent).filter((lend) => alias(lend, lent, rows) === wanted);

// Who made a group and since when this computer or phone has held it, so
// two of one name are told apart (#138): "sam’s, since 14 Oct".
/** @param {{ maker?: string | null, since?: number | null }} group */
export const whose = (group) => {
  const maker = group.maker ? `${group.maker}’s` : 'yours';
  const since = group.since != null && group.since > 0 ? `, since ${day(group.since)}` : '';
  return `${maker}${since}`;
};

// A group's name, and whose it is when someone else made it, as the phone
// titles it.
/** @param {{ name: string, maker?: string | null, since?: number | null }} group */
export const titled = (group) => `${group.name}${group.maker ? ` (${whose(group)})` : ''}`;

// The computer a dial went through, or the link's when none is named.
/** @param {{ person: string } | undefined} computer */
export const whoseComputer = (computer) =>
  computer ? `${computer.person}’s computer` : 'The computer that sent your link';

// Whose computer did not answer, when the way to it did: all a page can know
// of it, so never that it sleeps, nor since when (DESIGN §3).
export const silent = (/** @type {string} */ whom) => `${whom} did not answer, so it may be off.`;

// Why a dial failed: what the runtime refused with (web/src/lib.rs `refuse!`)
// or the browser did, each try's when several failed, each cause in its own
// words; `quiet` when only the computer was silent. The one mapping both a
// page and a lend's worker say a dial's failure by (KEEP_GOING_AT_HOME 18).
/**
 * @param {any} error
 * @param {string} quiet
 */
export const unreached = (error, quiet) => {
  const why = String(error?.errors?.join(' ') ?? error);
  if (/NotAllowedError|SecurityError/.test(why))
    return 'This browser refused what svrngs needs to reach your group. Allow it in the browser’s settings and try again.';
  if (why.includes('names no relay this page'))
    return 'This link names no way in this page can use. Ask whoever sent it for a new one.';
  if (why.includes('no relay answered'))
    return 'Nothing on the way to your group answered, so no computer was asked. Check your connection and try again.';
  if (/LAYER (parse|key|wasm-bindgen)/.test(why))
    return 'This page could not start the connection, so no computer was asked. Reload it and try again.';
  return quiet;
};

// The groups a new one shares its name with (/group, the node's one rule;
// #138), each said as `whose`, in the command's words (cli.rs
// `namesakes_said`): `verb` says it before the group is made or after.
/**
 * @param {{ name: string, maker?: string, since?: number }[]} same
 * @param {string} name
 * @param {string} verb
 */
export const namesakes = (same, name, verb) => {
  if (!same.length) return '';
  const groups = same.map((group) => `${group.name} (${whose(group)})`).join(' and ');
  const which = same.length > 1 ? 'another' : 'a second';
  return `You’re already in ${groups}. ${verb} ${which} group called ${name}.`;
};

// Who brought a carried app, and on which day: "Brought by you on 3 Oct.",
// by first key, as `called` names a person of the people `read` holds, "you"
// to the person of `me`, this device's key; the day alone where nobody in
// `rows` holds that key now, and nothing where the record says none.
/**
 * @param {Lend} lend
 * @param {{ people: PeopleRow[] } | null | undefined} read
 * @param {string} me
 */
export const brought = ({ brought: by }, read, me) => {
  const rows = read?.people ?? [];
  if (!by) return '';
  const who = called(rows, by.by_key, joinedSaid, personOf(rows, me));
  return ` Brought${who ? ` by ${who}` : ''} on ${day(by.at)}.`;
};

// What `lend` opens of friends' lends with your access, by what the
// person said, `said`: what they chose, or every friend's of its kinds;
// `lend` undefined when it is not lent now.
/**
 * @param {(Lend & { reads: string[] }) | undefined} lend
 * @param {{ lends?: string[] }} said
 */
const opened = (lend, said) => {
  if (!lend) return 'things friends share with you';
  const kinds = lend.reads.map(spoken).join(' and ');
  return said.lends ? `the ${kinds} you chose` : `your friends’ ${kinds}`;
};

/** @param {(Lend & { reads: string[] }) | undefined} lend */
const app = (lend) => (lend ? named(lend) : 'An app not lent now');

// Both pages' row under "Apps using your access", from what the person
// said of `lend`: the app, then what it opens, since or on its day (#25:
// the "apps with access" row a person knows from their phone). A yes from
// before yeses named lends reads as nothing until the next open.
/**
 * @param {(Lend & { reads: string[] }) | undefined} lend
 * @param {{ said: string, at: number, lends?: string[] }} said
 */
export const reading = (lend, said) => {
  if (said.said === 'yes' && said.lends?.length === 0)
    return `${app(lend)} → nothing yet · open it to choose `;
  const since = said.said === 'yes' ? `since ${day(said.at)} ` : `access removed ${day(said.at)}`;
  return `${app(lend)} → ${opened(lend, said)} · ${since}`;
};

// The Remove access button's name, for a screen reader, beside `reading`:
// given what `reading` is given, a choice whether or not it named lends.
/**
 * @param {(Lend & { reads: string[] }) | undefined} lend
 * @param {{ said: string, at: number, lends?: string[] }} said
 */
export const removing = (lend, said) => `Remove ${app(lend)}’s access to ${opened(lend, said)}`;

// What the line beside a reading app's Open says: who it names, by person,
// or by how many past a handful (`HANDFUL`, within the 20-word budget a
// line was read to, svrn-docs rings/demo/xenia findings); then what its last yes didn't
// name, or who can see it. Kinds, `spoken`, say what it reads: svrngs
// cannot say "films" for a program it does not know.
const HANDFUL = 4;
/** @param {string[]} words */
export const list = (words) =>
  words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : `${words[0]}`;
// What several share, said once: each of `pairs`' sayings, in order, with
// the names it was said of listed. Said per name, the same sentence read as
// volume, and the one that differed was hard to find.
/**
 * @param {[said: string, name: string][]} pairs
 * @returns {[said: string, names: string][]}
 */
export const shared = (pairs) => {
  /** @type {Map<string, string[]>} */
  const by = new Map();
  for (const [said, name] of pairs) by.set(said, [...(by.get(said) ?? []), name]);
  return [...by].map(([said, names]) => [said, list(names)]);
};
/** @param {string[]} people */
const owners = (people) => list(people.map((person) => `${person}’s`));
// Whose computers, in one phrase however many, each person by name: "Ana’s
// and Bo’s computers". People are bounded by their group, and a name left
// out is one nobody can go and ask.
/** @param {string[]} people */
export const computers = (people) => `${owners(people)} computer${people.length > 1 ? 's' : ''}`;
/** @typedef {Contract.ReadLend} ReadLend */
/**
 * @param {ReadLend[]} on  the lends left ticked
 * @param {number} lent  how many it could read
 * @param {string[]} kinds  what it reads, the program's names
 */
export const readLine = (on, lent, kinds) => {
  const read = kinds.map(spoken).join(' and ');
  if (lent === 0) return `Reads your friends’ ${read}. Nobody lends one now.`;
  if (on.length === 0) return `Reads none of your friends’ ${read}.`;
  /** @param {ReadLend[]} lends */
  const persons = (lends) => [...new Set(lends.map((one) => one.person))];
  const byKind = [...new Set(on.map((one) => one.kind))].map(
    (kind) => `${owners(persons(on.filter((one) => one.kind === kind)))} ${spoken(kind)}`,
  );
  const said =
    persons(on).length > HANDFUL ? `${read} from ${persons(on).length} friends` : list(byKind);
  const fresh = persons(on.filter((one) => one.new));
  const after = fresh.length
    ? `${owners(fresh)} ${fresh.length > 1 ? 'are' : 'is'} new since you last opened it.`
    : 'They can see it’s you, and what it asks for.';
  return `Reads ${said}. ${after}`;
};

// The line under a send's tick (svrn-docs CONTRACTS §7), in its words:
// where the app sends, by each row's path, and who can see it.
/** @param {ReadLend} one */
export const sendLine = (one) => {
  const paths = (one.sends ?? []).map((row) => row.slice(row.indexOf(' ') + 1));
  return `Sends to ${named(one)} at ${list(paths)}. ${one.person} can see what it sends.`;
};

// Who can decide for you (§4): the devices holding a key of the person
// whose device key is `me`, of the people rows, this one, a `here`, first
// and nobody else's, a namesake's included, by key, never by name.
/**
 * @param {PeopleRow[]} rows
 * @param {string} me
 * @param {'computer' | 'browser'} here
 */
export const deciders = (rows, me, here) => {
  const first = rows.find((row) => row.key === me)?.person_key;
  /** @param {'computer' | 'browser'} device */
  const own = (device) =>
    rows.filter((row) => row.person_key === first && row.key !== me && row.device === device)
      .length;
  /**
   * @param {number} count
   * @param {'computer' | 'browser'} device
   * @param {string} one
   */
  const said = (count, device, one) =>
    count ? [`your ${here === device ? 'other ' : ''}${count > 1 ? `${count} ${one}s` : one}`] : [];
  return [
    `This ${here === 'computer' ? 'computer' : 'phone'}`,
    ...said(own('computer'), 'computer', 'computer'),
    ...said(own('browser'), 'browser', 'phone'),
  ]
    .join(', ')
    .replace(/, ([^,]*)$/, ', and $1');
};

// Who can decide for you in each of `groups`, by name and people rows, a
// row: groups with the same deciders share theirs, the groups named, then
// who, "House and Trip", "this computer, and your phone" (#25: "House:"
// alone read as a person or a device; the page marks the names a group's).
/**
 * @param {[name: string, rows: PeopleRow[]][]} groups
 * @param {string} me
 * @param {'computer' | 'browser'} here
 * @returns {[names: string, who: string][]}
 */
export const deciding = (groups, me, here) =>
  shared(groups.map(([name, rows]) => [deciders(rows, me, here), name])).map(([who, names]) => [
    names,
    who.replace(/^This/, 'this'),
  ]);

// Whether `lend` is full now: the index's row
// as both pages judge it, so a change to either lands on both (#158).
// A lend with no count of who is using it is not full: `undefined >=` is
// false. Nor is one with no limit (`null` on the wire; never 0, lend.rs
// `Offered::limit` is a `NonZeroU16`): none reaches `Infinity`.
/**
 * @param {Lend} lend
 * @returns {'full' | 'on'}
 */
export const opens = (lend) =>
  /** @type {number} */ (lend.using) >= (lend.limit ?? Infinity) ? 'full' : 'on';

/**
 * `words` when the lend's program is not running on its lender's computer
 * (door.rs `answering`), else nothing: never said of one that does not say.
 * @param {Pick<Lend, 'answering'>} lend
 * @param {string} [words]
 */
export const notRunning = (lend, words = ' Not running now.') =>
  lend.answering === false ? words : '';

/**
 * When the lend's own page told someone it can't serve yet, by 503 (door.rs `unready`), else nothing: what was
 * `said` then and `what` opening it shows, never a claim about now.
 * @param {Pick<Lend, 'unready'>} lend
 * @param {string} [said]
 * @param {string} [what]
 */
export const notReady = ({ unready: at }, said = ' Wasn’t ready', what = 'why') =>
  at === undefined ? '' : `${said} when opened at ${clock(at)}: open it to see ${what}.`;

/**
 * What a friend is told of what a lend's lender gives each person (door.rs `given`): what they have left; used, whose
 * it is to start again; the limit alone where its service counts. Then when it ends; ended, that alone, and whose
 * it was. Nothing where none is set.
 * @param {Pick<Lend, 'given' | 'person' | 'ends' | 'ended'>} lend
 */
export const left = ({ given = [], person, ends = 0, ended }) => {
  if (ended) return ` ${person} lent it until ${clock(ends)}.`;
  const each = given.map((one) => {
    if (one.left === undefined) return ` ${all(one)} each.`;
    if (one.left === 0) return ` You’ve used the ${all(one)} ${person} gives each person.`;
    return ` You have ${Number((one.left / one.per).toPrecision(2))} of ${all(one)} left.`;
  });
  return `${each.join('')}${ends > 0 ? ` Lent until ${clock(ends)}.` : ''}`;
};
/** @param {{ unit: string, per: number, limit: number }} given */
const all = ({ unit, per, limit }) => `${(limit / per).toLocaleString()} ${unit}`;

/**
 * The message a friend copies for their group's chat once `lend` has ended, or what it gives them is used; none before.
 * @param {Pick<Lend, 'given' | 'person' | 'name' | 'ends' | 'ended'>} lend
 */
export const askAgain = ({ given = [], person, name, ends = 0, ended }) => {
  if (ended) return `${person}, ${name} ended ${clock(ends)}. Could you lend it again?`;
  const used = given.find((one) => one.left === 0);
  const start = 'you give each of us. Could you start it again?';
  return used && `${person}, I’ve used the ${all(used)} of ${name} ${start}`;
};

/**
 * A Unix second as this reader's clock says it: "9:00 PM" today, "tomorrow
 * at 9:00 PM", else its day first, "Wed, Dec 2 at 9:00 PM".
 * @param {number} at
 */
export const clock = (at) => {
  const when = new Date(at * 1000);
  const time = when.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const midnight = (/** @type {Date} */ date) => new Date(date).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(when) - midnight(new Date())) / 86_400_000);
  if (days === 0) return time;
  if (days === 1) return `tomorrow at ${time}`;
  const date = when.toLocaleDateString([], { weekday: 'short', month: 'short', day: 'numeric' });
  return `${date} at ${time}`;
};

/**
 * The ends a lender picks from (`UNTIL`: lent-row.js `Ends`, running-here.js `Found`), and the one picked as a Unix
 * second by this computer's clock: midnight tonight, a month (30 days) or a week from `now`; none for until they stop it.
 * @param {string} [picked]
 */
export const UNTIL = /** @type {[string, string][]} */ ([
  ['week', 'a week from now'],
  ['month', 'a month from now'],
  ['tonight', 'tonight'],
  ['none', 'I stop it'],
]);
export const endAt = (picked = 'week', now = Date.now()) => {
  if (picked === 'none') return null;
  const days = picked === 'month' ? 30 : 7;
  const at = picked === 'tonight' ? new Date(now).setHours(24, 0, 0, 0) : now + days * 86_400_000;
  return Math.floor(at / 1000);
};

/**
 * The time typed, "HH:MM", as the next instant it names after `now`, in
 * Unix seconds: today's, else tomorrow's.
 * @param {string} typed
 */
export const nextAt = (typed, now = new Date()) => {
  const [hour = 0, minute = 0] = typed.split(':').map(Number);
  const picked = new Date(now);
  picked.setHours(hour, minute, 0, 0);
  if (picked <= now) picked.setDate(picked.getDate() + 1);
  return Math.floor(picked.getTime() / 1000);
};

/**
 * What a member is told of a lend its lender is using (LENDER_HOLD §3.7),
 * from the node's decision, else nothing.
 * @param {Pick<Lend, 'mine' | 'person'>} lend
 */
export const inUse = ({ mine, person }) => {
  if (mine === undefined) return '';
  if (mine.held !== 'lock') return ` ${person} is using one of its ${mine.held.place + 1} places.`;
  const at = typeof mine.back === 'object' && mine.back !== null ? mine.back.at : null;
  return at !== null
    ? ` ${person} is using it. Try again after ${clock(at)}.`
    : ` ${person} is using it.`;
};
