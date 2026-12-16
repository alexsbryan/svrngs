// SPDX-License-Identifier: AGPL-3.0-or-later
// Group rules' glue (svrn-docs rings/current/CONCENTRIC_ACCESS.md): the group's record handed to eudoxia's lean
// engine, the door's own (vendor/decide/, `bindGroup`), and its answers said in the group's words. It decides nothing.
// `fold` reads the record once, every proposal and answer with it; `layers` and `check` answer for each shared thing;
// every setting is one typed proposal whose words are made here from its decoded terms, never from what was written.

import { bindGroup } from './vendor/decide/call.mjs';
import * as build from './vendor/decide/decide.js';

/** eudoxia's lean engine: `{fold}`, `{layers}`, `{check}` (community src/group.rs `group_json`). */
export const group = bindGroup(build);

/** The scope membership grants a say in; a procedure adopted for it alone decides the group's shared-thing settings. */
export const ROOT = 'house';
/** How a proposal's text begins when it carries a setting (eudoxia community `SETTING`). */
export const SETTING = 'eudoxia.group-setting/1 ';
/** The kind of entry by which someone chosen for a job accepts that exact choice (eudoxia community `ACCEPTS`). */
const ACCEPTS = 'svrngs.accepts/1';
/** The only kinds of canon act the page writes: one per intention. */
export const OFFERS = Object.freeze([
  'assert',
  'supersede',
  'retract',
  'position',
  'ratification',
  ACCEPTS,
]);
/** What a page writes beside an act whose references are canon's ids by first key (eudoxia `KEYED`). */
export const KEYED = 2;

/** The ways to decide, each a canon rule. "Most" and "everyone" count those with a say when each was proposed. */
export const CHOICES = Object.freeze({
  consent: {
    words: 'Anyone proposes a rule, and it holds after two days unless someone objects',
    rule: { rule: 'consent', days: 2 },
  },
  most: { words: 'Most of you agree', rule: { rule: 'majority' } },
  everyone: { words: 'Everyone agrees', rule: { rule: 'unanimous' } },
});
/** How the group decides, chosen as `choice`; with `scope` ROOT, how it decides its shared things apart. */
export function decide(choice, scope = null) {
  const c = CHOICES[choice];
  if (!c) throw new Error(`no way to decide called ${choice}`);
  const apart = scope ? { scope, governs: 'all' } : {};
  return { op: 'ratification', text: `${c.words}.`, rule: { ...c.rule }, ...apart };
}
/** How a way of deciding reads, from the procedure in force (eudoxia `Procedure`, canon's rule shape). */
export function how(rule) {
  if (rule?.rule === 'consent')
    return `Anyone proposes a rule, and it holds after ${rule.days === 1 ? 'a day' : `${rule.days} days`} unless someone objects.`;
  if (rule?.rule === 'majority')
    return 'A rule holds once more than half of the people in your group when it was proposed agree, whoever proposed it among them.';
  if (rule?.rule === 'unanimous')
    return 'A rule holds once everyone in your group when it was proposed agrees, and one objection stops it.';
  if (rule?.rule === 'share')
    return `A rule holds once ${rule.more_than ? 'more than' : 'at least'} ${rule.numerator} in ${rule.denominator} of the people in your group when it was proposed agree, whoever proposed it among them.`;
  if (rule?.rule === 'threshold')
    return `A rule holds once ${rule.approve} of you agree, whoever proposed it among them, and ${rule.block === 1 ? 'one objection stops it' : `${rule.block} objections stop it`}.`;
  if (rule?.rule === 'standing') return 'Anyone in your group makes a rule at once.';
  return 'Your group decides in a way this page can’t say yet.';
}

// ── writing: one act per intention ──

const sorted = (xs) => [...new Set(xs)].sort();
/** Each value's fields in eudoxia's order, absent ones left out, so the page's text is the one `Setting::text` writes. */
const FIELDS = Object.freeze({
  limit: (l) => ({
    thing: l.thing ?? undefined,
    at_once: l.at_once ?? undefined,
    no_guests: l.no_guests || undefined,
    members: l.members ? sorted(l.members) : undefined,
    most: Object.keys(l.most ?? {}).length
      ? Object.fromEntries(
          Object.keys(l.most)
            .sort()
            .map((op) => [op, { value: l.most[op].value, unit: l.most[op].unit }]),
        )
      : undefined,
  }),
  job: (j) => ({
    thing: j.thing ?? undefined,
    name: j.name,
    may: sorted(j.may),
    starts: j.starts ?? 'on_decision',
    takes: j.takes ?? 'named',
  }),
  seat: (s) => ({ job: s.job, member: s.member }),
  together: (t) => ({ thing: t.thing ?? undefined, op: t.op, jobs: sorted(t.jobs) }),
});
/** The proposal text carrying `value` ({limit|job|seat|together: …}), decided by `scope`'s procedure (none: the main). */
export function settingText(value, scope = null) {
  const [[kind, v]] = Object.entries(value);
  const body = JSON.parse(JSON.stringify(FIELDS[kind](v)));
  return `${SETTING}${JSON.stringify({ ...(scope ? { scope } : {}), value: { [kind]: body } })}`;
}

const whole = (x, why) => {
  if (!Number.isInteger(x) || x < 1) throw new Error(why);
  return x;
};
/** A limit on `thing` from the page's pickers, or why not: how many at once, no guests, who may (keys among `keys`),
 * and each change's most. Only what the door keeps can be chosen, so nothing else can be written. */
export function limitOf(
  { thing, at_once = null, no_guests = false, members = null, most = {} },
  keys,
) {
  if (at_once != null && whole(at_once, 'how many has to be a whole number, 1 or more') > 65535)
    throw new Error(`${at_once} is more than a group can set`);
  if (members?.some((m) => !keys.includes(m)))
    throw new Error('someone ticked has left your group: untick them');
  for (const m of Object.values(most))
    whole(m.value, 'the most has to be a whole number, 1 or more');
  if (at_once == null && !no_guests && members == null && !Object.keys(most).length)
    throw new Error('set how many at once, no guests, or who may use it');
  return { limit: { thing, at_once, no_guests, members, most } };
}
export function jobOf({ thing, name, may, starts, takes }) {
  if (!may?.length) throw new Error('choose what the job may do');
  if (!String(name ?? '').trim()) throw new Error('name the job');
  if (![undefined, 'on_decision', 'on_acceptance'].includes(starts))
    throw new Error('choose when someone chosen starts');
  if (![undefined, 'named', 'held'].includes(takes))
    throw new Error('choose whether holding the job is enough');
  return { job: { thing, name: name.trim(), may, starts, takes } };
}
export function seatOf({ job, member }, keys) {
  if (!keys.includes(member)) throw new Error('choose someone in your group');
  return { seat: { job, member } };
}

/** A setting proposed; a change replaces `old`, the settings in force it supersedes, never stands beside them. */
export const proposeSetting = (text, old = []) =>
  old.length ? { op: 'supersede', text, old } : { op: 'assert', text };
export const propose = (text) => ({ op: 'assert', text });
/** Proposing to take back setting `id` (a choice of someone for a job): agreed the way the group agrees it. */
export const withdraw = (id) => ({ op: 'retract', target: id });
/** Accepting choice `seat`, the asker's own: it counts only once the group agreed that exact choice. */
export const accept = (seat) => ({ op: ACCEPTS, appointment: seat });
export const agree = (about) => ({ op: 'position', about, pull: 'toward', because: '' });
export function object(about, why) {
  if (!String(why ?? '').trim()) throw new Error('say why you object');
  return { op: 'position', about, pull: 'against', because: String(why).trim() };
}
/** The record's payload for `act`, which must be one the page offers. */
export function payload(act) {
  if (!OFFERS.includes(act?.op)) throw new Error(`Group rules never writes ${act?.op}`);
  return { kind: 'act', app: 'canon', act, refs: KEYED };
}

// ── reading: the record, once ──

/** The record as eudoxia reads it (contract/svrngs.yaml `Entry`, `Span`): each entry's own fields only. */
const entryOf = (o) => ({
  id: o.id,
  actor: o.actor ?? '',
  person: o.person,
  person_key: o.person_key ?? null,
  seq: o.seq ?? 0,
  ts_unix: o.ts_unix,
  corrects: o.corrects ?? null,
  voided: !!o.voided,
  payload: o.payload ?? null,
  on_behalf_of: o.on_behalf_of ?? null,
});
/** What svrngs says is shared with the group (`svrngs/acts` `shared`); null from an svrngs before it. */
const sharedOf = (read) => (Array.isArray(read?.shared?.lends) ? read.shared : null);
/** What shared lend `s` offers, as door/house.rs `offer` asks it; null where svrngs doesn't say. */
const offerOf = (s) =>
  'at_once' in s
    ? {
        thing: s.thing ?? '',
        at_once: s.at_once,
        guests: s.guests,
        ops: Object.fromEntries(
          (s.governed ?? []).map((g) => [
            g.verb,
            g.unit ? { amount: { unit: g.unit, most: g.most ?? null } } : 'no_amount',
          ]),
        ),
      }
    : null;

/** The engine's states, as the page says them. */
const STATES = Object.freeze({
  proposed: 'proposed',
  agreed: 'agreed',
  unfollowable: 'agreed, can’t apply',
  not_in_effect: 'not in effect',
  unsure: 'can’t tell',
});

/**
 * Everything the page shows, read from `svrngs/acts`' answer `read` at this computer's clock `at`: the engine's state
 * (`fold`), each shared thing with its two layers and the check of a use by you, its jobs and holders, and every
 * proposal with its words' terms. `{unsettled}` when svrngs can't say who stood when.
 */
export function view(read, at, trace = () => {}) {
  if (read.spans === null) return (trace('unsettled', { group: read.group }), { unsettled: true });
  if (!Array.isArray(read.spans))
    throw new Error('this computer’s answer doesn’t say who is in your group');
  const ops = read.ops ?? [];
  const record = {
    group: read.group,
    app: 'canon',
    entries: ops.map(entryOf),
    spans: read.spans,
    gaps: [],
  };
  const { state } = group({ fold: { record, at } });
  trace('folded', {
    proposals: state.proposals.length,
    unknown: state.unknown,
    recheck: state.recheck,
  });
  const settings = state.views.length === 1 ? state.views[0].settings : [];
  const held = new Map(settings.map((h) => [h.act, h]));
  // Each proposal, the engine's: a setting, a removal of one, a rule in prose, or a change of how the group decides.
  // `by` and `via` are first keys, and `answers` each yes or no with its reason.
  const proposals = state.proposals
    .filter((p) => p.state.why !== 'already_proposed')
    .map((p) => {
      const text = p.text ?? '';
      return {
        id: p.act,
        kind: p.adopts
          ? 'procedure'
          : p.removes
            ? 'removal'
            : text.startsWith(SETTING)
              ? 'setting'
              : 'prose',
        text,
        setting: p.setting ?? null,
        removes: p.removes ?? null,
        replaces: p.replaces ?? [],
        rule: p.adopts?.procedure ?? null,
        scope: p.adopts?.scope ?? null,
        thing: held.get(p.removes ?? p.act)?.thing ?? null,
        state: STATES[p.state.state],
        why: p.state.why ?? null,
        at: p.filed,
        since: p.since ?? null,
        deadline: p.deadline ?? null,
        unanswered: p.unanswered,
        needs: p.needs ?? null,
        refused: p.refused ?? null,
        by: p.by,
        via: p.via ?? null,
        answers: p.answers ?? [],
      };
    });
  // Each job in force and who holds it, by the engine's standings: a seat starts once agreed, or once accepted.
  const jobs = settings
    .filter((h) => h.standing === 'in' && h.value?.job)
    .map((h) => {
      const j = h.value.job;
      const seats = settings.filter((s) => s.standing === 'in' && s.value?.seat?.job === h.act);
      const seat = (s) => ({ key: s.value.seat.member, seat: s.act, accepted: s.accepted ?? null });
      const started = (s) => j.starts === 'on_decision' || s.accepted;
      return {
        id: h.act,
        thing: j.thing ?? null,
        name: j.name,
        may: j.may,
        starts: j.starts,
        takes: j.takes,
        holders: seats.filter(started).map(seat),
        awaiting: seats.filter((s) => !started(s)).map(seat),
      };
    });
  const procedures = Object.fromEntries(
    state.procedures.map(([scope, rule]) => [scope ?? '', rule]),
  );
  // Each shared thing as svrngs lists it, then each thing a setting names that it doesn't (its name unknown here).
  const listed = sharedOf(read)?.lends ?? [];
  const named = new Set(listed.map((s) => s.thing));
  const unlisted = sorted(settings.map((h) => h.thing).filter((t) => t && !named.has(t)));
  const me = (s) => (s.lender_key === read.you_key ? 'owner' : { member: read.you_key });
  const things = [...listed, ...unlisted.map((thing) => ({ thing, name: null }))].map((s) => {
    const offer = offerOf(s);
    const asked = offer ?? { thing: s.thing ?? '', at_once: null, guests: true, ops: {} };
    const layers = group({ layers: { state, offer: asked } });
    const you = group({ check: { state, offer: asked, use: { who: me(s), thing: asked.thing } } });
    trace('shared thing', {
      thing: s.thing,
      basis: layers.basis,
      you: you.decision,
      reason: you.reason ?? null,
    });
    const on = (t) => t == null || t === s.thing;
    return {
      id: s.thing,
      name: s.name,
      lender: s.lender ?? null,
      lender_key: s.lender_key ?? null,
      lent: offer,
      layers,
      you,
      jobs: jobs.filter((j) => on(j.thing)),
      verbs: (s.governed ?? []).map((g) => g.verb),
      // Unknowns that shut it: the engine's, for this thing or every thing.
      shut: state.unknown.filter((u) => on(u.thing)).map((u) => u.reason),
    };
  });
  return {
    state,
    procedures,
    // Settings are proposed under the scope with a procedure of its own, if the group adopted one.
    scope: ROOT in procedures ? ROOT : null,
    proposals,
    jobs,
    things,
    held,
    unsure: state.views.length !== 1,
    // How far the newest entry is past this computer's clock, for a warning only.
    behind: Math.max(0, ...ops.map((o) => o.ts_unix ?? 0)) - at,
    spans: read.spans,
  };
}

// ── saying: the group's words, from the terms ──

export const upper = (s) => `${s[0].toUpperCase()}${s.slice(1)}`;
export const day = (t) =>
  new Date(t * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
/** `names` in a sentence: "a", "a and b", "a, b and c". */
export const list = (names, and = 'and') =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} ${and} ${names.at(-1)}`;
/** `amount` as said: "1 day", "2 days". */
const sayAmount = ({ value, unit }) => `${value} ${value === 1 ? unit.replace(/s$/, '') : unit}`;
/** The person whose first key is `key`, to the reader `you`: "you", their name, or someone who left. */
export const person = (key, names, you) =>
  key === you ? 'you' : (names[key] ?? 'someone who left');
/** Person `key` named in a proposal: a name two people here share carries the start of their key. */
const named = (key, names, you) => {
  const n = person(key, names, you);
  const twice =
    names[key] != null && Object.values(names).filter((x) => x === names[key]).length > 1;
  return key !== you && twice ? `${n} (${key.slice(0, 8)})` : n;
};
/** Thing `id` as a proposal says it: "Films"; a name not all lowercase in quotes; with its owner where two share a
 * name; one no longer listed by the start of its id. `things` each listed thing by id. */
function thingOf(id, things) {
  if (id == null) return 'Everything shared';
  const t = things.get(id);
  if (!t?.name) return `A shared thing (${String(id).slice(0, 8)})`;
  const name = t.name === t.name.toLowerCase() ? upper(t.name) : `“${t.name}”`;
  const twins = [...things.values()].filter((x) => x.name === t.name).length > 1;
  return twins ? `${name} (${t.lender ?? 'someone'}’s)` : name;
}
const STARTS = Object.freeze({
  on_decision: 'whoever your group chooses starts as soon as it agrees',
  on_acceptance: 'whoever your group chooses starts once they accept',
});
const TAKES = Object.freeze({
  named: (name) => `each change says it’s made as ${name}`,
  held: () => 'holding the job is enough',
});
/** Setting `s` ({scope, value}) in words, made from its terms alone and saying every term, so no two read alike.
 * `ctx`: {names, you, things, jobs}, `jobs` each job revision's value by act id. */
export function saySetting(s, ctx) {
  const v = s.value;
  const on = (t) => thingOf(t, ctx.things);
  const apart = s.scope ? ' Agreed the way your group agrees its shared things.' : '';
  if (v.limit) {
    const l = v.limit;
    const only = (ks) =>
      ks.length ? `only ${list(ks.map((k) => named(k, ctx.names, null)))}` : 'no one in your group';
    const parts = [
      l.at_once && `up to ${l.at_once} at once`,
      l.no_guests && 'no guests',
      l.members && only(l.members),
    ].filter(Boolean);
    const most = Object.entries(l.most ?? {}).map(
      ([op, m]) => `whoever may ${op} it, up to ${sayAmount(m)} at a time`,
    );
    const said = [parts.join(', '), ...most].filter(Boolean).join('; ');
    return `${on(l.thing)}: ${said || 'no limits'}.${apart}`;
  }
  if (v.job) {
    const j = v.job;
    const may = j.may.length ? `who may ${list(j.may, 'or')} it` : 'who may do nothing with it';
    return `${on(j.thing)}: a job, ${j.name}, ${may}; ${STARTS[j.starts]}, and ${TAKES[j.takes](j.name)}.${apart}`;
  }
  if (v.seat) {
    const job = ctx.jobs.get(v.seat.job);
    const who = upper(named(v.seat.member, ctx.names, ctx.you));
    return job
      ? `${on(job.thing)}: ${who} as ${job.name}.${apart}`
      : `${who} for a job this computer doesn’t have (${v.seat.job.slice(4, 12)}).${apart}`;
  }
  if (v.together) {
    const t = v.together;
    return `${on(t.thing)}: only ${list(t.jobs)} together may ${t.op} it.${apart}`;
  }
  return 'A setting this copy of Group rules can’t say.';
}

/** What proposal `p` asks, said from its decoded terms; a prose rule as written; a change of how the group decides. */
export function sayWhat(p, ctx) {
  if (p.kind === 'prose') return p.text;
  if (p.kind === 'procedure')
    return `${p.scope ? 'Agree shared things this way' : 'Change how your group decides'}: ${how(p.rule)}`;
  if (p.kind === 'removal') {
    const s = ctx.held.get(p.removes)?.value;
    const job = s?.seat && ctx.jobs.get(s.seat.job);
    return job
      ? `take ${person(s.seat.member, ctx.names, ctx.you)} off the ${job.name} job`
      : 'take back something your group agreed';
  }
  return p.setting ? saySetting(p.setting, ctx) : 'A setting this copy of Group rules can’t read.';
}

/** `people` (keys) as a person reads them. */
const whom = (keys, { names, you }, and) =>
  list(
    keys.map((k) => person(k, names, you)),
    and,
  );
/** How many more yeses carry it, and from whom, as the engine counts them (`needs`). */
export function sayNeeds(needs, ctx) {
  if (!needs) return [];
  const { yeses: n, from } = needs;
  if (n === 1) return [`Needs one more yes, from ${whom(from, ctx, 'or')}.`];
  const of = n === from.length ? '' : `${n} of `;
  return [`Needs ${n} more yeses, from ${of}${whom(from, ctx, 'and')}.`];
}
/** Who turned `p` down and why, by the engine's record of it (`refused`), in a clause. */
const turned = (p, ctx) => {
  const r = p.refused;
  if (r?.why === 'objection') {
    const o = p.answers?.find((x) => x.by === r.by[0] && !x.agrees);
    return `${whom(r.by, ctx, 'and')} objected${o?.because ? `: “${o.because}”` : ''}`;
  }
  if (r?.why === 'cant_carry') return `too many said no (${whom(r.by, ctx, 'and')})`;
  if (r?.why === 'nobody_decides') return 'nobody in your group could decide it';
  return 'your group turned it down';
};
/** Why a proposal doesn't count, by the engine's reason, in a clause. */
const WHY = Object.freeze({
  refused: (p, ctx) => turned(p, ctx),
  superseded: () => 'a newer one replaced it',
  withdrawn: () => 'your group took it back',
  no_procedure: (p, ctx) =>
    `it was proposed before your group chose how it decides, so ${p.by === ctx.you ? 'propose it again' : `${person(p.by, ctx.names)} can propose it again`}`,
});
/** Why it can't be told what the group agreed, by the engine's reason, in a clause. */
const DOUBTS = Object.freeze({
  unsure:
    'an older answer could be about this or about another rule, and the two say different things',
  incomplete: 'some of your group’s answers haven’t reached this computer yet',
  unread: 'this copy of Group rules can’t read your group’s answers',
  limit: 'too many older answers could each mean two things',
  unreadable: 'your group agreed a setting for it this computer can’t read',
});
const doubt = (reason) => DOUBTS[reason] ?? 'this computer can’t tell what your group agreed';

/** What a person reads of proposal `p`, a line each, by its state. */
export function sayRule(p, ctx) {
  const what = sayWhat(p, ctx);
  // A rule in prose is said as its writer wrote it; every other is a sentence made here.
  const end = p.kind === 'prose' || /[.?!]$/.test(what) ? '' : '.';
  const why = (WHY[p.why] ?? (() => ''))(p, ctx);
  return {
    proposed: () => [`Waiting: ${what}${end}`],
    agreed: () => [`${what}${end}`],
    'can’t tell': () => [
      `Can’t tell yet whether your group agreed: ${what}${end}`,
      `${upper(doubt('unsure'))}.`,
    ],
    'not in effect': () => [
      `${p.why === 'refused' ? 'Turned down' : 'Not counted'}: ${what}${end} ${upper(why)}.`,
    ],
    'agreed, can’t apply': () => [
      `${what}${end} Your group agreed this, but this computer can’t apply it, so ${p.thing ? 'it' : 'everything shared'} is closed for now.`,
    ],
  }[p.state]();
}

/** Whose setting a thing's is: "Ada allows", "you allow". */
export const allows = (t, you) =>
  t.lender_key === you ? 'you allow' : `${t.lender ?? 'its owner'} allows`;
/** Who holds job `j`, in a clause: "Kim is curator", "you are curator", "nobody is curator now". */
const holding = (j, { names, you }) => {
  const who = j.holders.map((h) => person(h.key, names, you));
  if (!who.length) return `nobody is ${j.name} now`;
  return `${list(who)} ${who.length > 1 || who[0] === 'you' ? 'are' : 'is'} ${j.name}`;
};
/** The most anyone may `op` thing `t`, its owner's and its group's, and the one that applies: never compared across
 * units, a group's in another unit unreadable. */
const mostOf = (t, op) => {
  const d = t.layers.owner.ops?.[op];
  const lent =
    d?.amount && d.amount.most != null ? { value: d.amount.most, unit: d.amount.unit } : null;
  const house = t.layers.group.most[op] ?? null;
  const unreadable = !!(house && d?.amount && house.unit !== d.amount.unit);
  const upTo = unreadable
    ? null
    : house && lent
      ? house.value <= lent.value
        ? house
        : lent
      : (house ?? lent);
  return { lent, house, upTo, unreadable };
};
/** Each change on `t` with a most, its owner's or its group's. */
const limited = (t) =>
  sorted([
    ...Object.keys(t.layers.owner.ops ?? {}).filter((op) => mostOf(t, op).lent),
    ...Object.keys(t.layers.group.most),
  ]);
/** The group's own count, at home or away. */
const HOUSE = (n) => `up to ${n} of your group at once, at home or away`;

/** What applies to shared thing `t`, in one line: "Up to 4 at once from away · up to 2 of your group at once, at home or
 * away · guests welcome · feature up to 3 days at a time · Kim is curator". */
export function line(t, ctx) {
  // A setting agreed for it that can't be read closes it (the engine refuses `unreadable`): said, never the layers.
  const shut = t.shut[0] ?? (t.you.reason === 'unreadable' ? 'unreadable' : null);
  if (shut) return `Closed for now: ${doubt(shut)}`;
  const { owner, group: g } = t.layers;
  const parts = [
    t.lent && owner.at_once != null && `up to ${owner.at_once} at once from away`,
    g.at_once != null && HOUSE(g.at_once),
  ].filter(Boolean);
  if (!parts.length) parts.push('any number at once');
  parts.push(owner.guests && !g.no_guests ? 'guests welcome' : 'no guests');
  if (g.members)
    parts.push(g.members.length ? `only ${whom(g.members, ctx, 'and')}` : 'no one in your group');
  for (const op of limited(t)) {
    const { upTo } = mostOf(t, op);
    parts.push(
      upTo ? `${op} up to ${sayAmount(upTo)} at a time` : `${op}: your group’s most can’t be read`,
    );
  }
  parts.push(...t.jobs.map((j) => holding(j, ctx)));
  return upper(parts.join(' · '));
}

/** Why what applies to `t` is so, by layer, saying only what `line` doesn't: the owner's and the group's numbers,
 * each part the group set, each change's most, and why you can't use it now, if you can't. */
export function reasons(t, ctx) {
  if (t.shut.length) return [];
  const { you } = ctx;
  const { owner: o, group: g } = t.layers;
  const owner = t.lender_key === you ? 'you' : (t.lender ?? 'its owner');
  const ownerS = owner === 'you' ? 'your' : `${owner}’s`;
  const only = g.members?.length ? `only ${whom(g.members, ctx, 'and')}` : 'no one';
  const out = [
    !t.lent && `What ${owner} allows hasn’t reached this computer yet.`,
    g.at_once != null &&
      t.lent &&
      o.at_once != null &&
      `Up to ${o.at_once} at once from away: ${allows(t, you)} ${o.at_once}; anyone at ${ownerS} home isn’t counted.`,
    g.at_once != null &&
      `${upper(HOUSE(g.at_once))}: your group agreed ${g.at_once}${t.lent && o.at_once == null ? `; ${allows(t, you)} any number` : ''}.`,
    g.no_guests &&
      `No guests: ${t.lent && o.guests ? `${owner} ${owner === 'you' ? 'welcome' : 'welcomes'} guests, ` : ''}your group agreed none.`,
    g.members &&
      `${upper(only)}: ${t.lent ? `${allows(t, you)} everyone in your group, ` : ''}your group agreed ${only}.`,
  ].filter(Boolean);
  if (t.lent && !out.length && !Object.keys(g.most).length)
    out.push(`As ${owner} set it: your group hasn’t set any limits on ${t.name}.`);
  for (const op of limited(t)) {
    const { house, lent, upTo, unreadable } = mostOf(t, op);
    if (unreadable) {
      out.push(
        `${upper(op)}: your group agreed a most in ${house.unit}, which ${owner} no longer counts it in, so it can’t be read until your group agrees again.`,
      );
      continue;
    }
    const said = `${upper(op)} up to ${sayAmount(upTo)} at a time`;
    out.push(
      !house
        ? `${said}, as ${owner} set it.`
        : !lent
          ? `${said}: ${t.lent ? `${allows(t, you)} any amount, ` : ''}your group agreed ${sayAmount(house)}.`
          : upTo === house
            ? `${said}: ${allows(t, you)} ${lent.value}, your group agreed ${house.value}.`
            : `${said}: ${allows(t, you)} ${lent.value} (your group agreed ${house.value}, so ${ownerS} ${lent.value} applies).`,
    );
  }
  // Why a use by you would be turned away now, by the engine's own check.
  const r = t.you.reason;
  if (r === 'members') out.push(`You can’t use it now: your group agreed ${only}.`);
  else if (t.you.decision === 'unknown') out.push(`You can’t use it now: ${doubt(r)}.`);
  return out;
}

/** Job `j`: who holds it and what it may do, in one line; then whom the group waits on to accept. */
export function sayJob(j, ctx) {
  const who = (h) => person(h.key, ctx.names, ctx.you);
  const may = j.may.map((op) => `${op} it`);
  return [
    `${upper(holding(j, ctx))}: ${j.holders.length ? '' : `the ${j.name} `}may ${list(may)}.`,
    ...j.awaiting.map(
      (h) => `Your group chose ${who(h)} as ${j.name}, and is waiting for ${who(h)} to accept.`,
    ),
  ];
}
/** How job `j` differs from a new job's default, said in "How your group works", or null where it doesn't. */
export function jobWays(j, ctx) {
  const ways = [
    j.starts === 'on_acceptance' &&
      `whoever your group chooses as ${j.name} starts once they accept`,
    j.takes === 'held' && `holding the ${j.name} job is enough to make its changes`,
  ].filter(Boolean);
  return ways.length ? `${thingOf(j.thing, ctx.things)}: ${ways.join(', and ')}.` : null;
}
