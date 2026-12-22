// SPDX-License-Identifier: AGPL-3.0-or-later
// House rules' glue (row canon-house; svrn-docs rings/current/CANON_IN_SVRNGS.md
// §3): what the group's record holds, handed to the build the door asks, and
// its answers handed back to the page. It decides nothing about a house's
// rules. What is in force, what is proposed and how each stands, who has a
// say, and each command approval are Eudoxia's group fold of the record
// (`call({call: 'group'})`, vendor/canon.js), canon judging each proposal
// inside it: the same build svrngs's door asks (crates/svrngs-node/src/door/
// governed/house.rs), so the page never shows what the door would not hold.
//
// **Membership is standing.** svrngs-core decides who is in the house and
// when; it tells the page as `spans`, `{person, joined, left, person_key}`
// (crates/svrngs-node/src/carried.rs `acts`), and the fold gives each person
// a say from joining to leaving. Nobody writes a say: an entry that gives or
// takes one is not counted, and said.
//
// **Who said it is the record's person, by their first key.** The fold names
// people by first key; the page says the name the record gives that key.
// Whose computer wrote an entry, when it was someone else's, is said as `via`.
// Each act the page writes names others as every House rules page always has:
// by the id canon makes from the act, its time and its writer's name.

/** The only kinds of canon act the page writes (OFFERS): a rule proposed, a
 * position on one, how the house decides. No draw, rotation or subsidiarity,
 * whose pools canon 0.5.0 counted the house among (draw.rs:179-183,
 * allot.rs:200-205, policy.rs:537-552), and no grant, which membership alone
 * gives. */
export const OFFERS = Object.freeze(['assert', 'position', 'ratification', 'retract', 'scoped']);
/** The house's room for approving exact commands on shared things, read as the door reads it (reader/src/lib.rs). */
export const ROOM = 'house.commands';
/** What an act's envelope holds, which canon builds and the record never gives. */
const ENVELOPE = ['id', 'v', 'ts_unix', 'actor', 'refs', 'sig'];

/** The first question, "How does your house decide its rules?" (CANON_IN_SVRNGS
 * §3), each answer a canon rule. "Most of you" and "everyone" are canon's
 * share of the house, more than half of it and all of it, counted against
 * whoever had a say when each proposal was written: a later joiner never
 * moves the count, and once the share can no longer be reached, because
 * enough of them objected or left, the proposal is refused, so a house that
 * shrinks still decides, a change of its rule included (canon
 * ratify.rs:1291-1303). canon spells those two shares `majority` and
 * `unanimous`, its one spelling of `share:>1/2` and `share:100%`
 * (ratify.rs:345-350, :525-528). Never a count of the house on the day it
 * chose, which outlives the house when it shrinks. */
export const CHOICES = Object.freeze({
  consent: {
    words: 'Anyone proposes a rule, and it holds after two days unless someone objects',
    rule: { rule: 'consent', days: 2 },
  },
  most: { words: 'Most of you agree', rule: { rule: 'majority' } },
  everyone: { words: 'Everyone agrees', rule: { rule: 'unanimous' } },
});

/** The act that says how the house decides, chosen as `choice`: the whole
 * house's rule, written with no scope, since a rule for a scope never
 * reaches a rule proposed with none (ratify.rs:812-816), and itself a rule
 * the house can change, judged by the rule it replaces. There is no
 * default: until someone answers, the page asks. */
export function decide(choice) {
  const c = CHOICES[choice];
  if (!c) throw new Error(`no way to decide called ${choice}`);
  return { op: 'ratification', text: `${c.words}.`, rule: { ...c.rule } };
}

/** How the house approves commands in ROOM, chosen as `choice`: adopted by the house's own rule, then the room's. */
export const approves = (choice) => ({ ...decide(choice), scope: ROOM, governs: 'all' });
/** Proposing to withdraw `id`, an approval, decided as the room decides (reader/cases.json). */
export const withdraw = (id) => ({ op: 'retract', target: id, rationale: '' });

/** `v` as JSON with every object's keys in order: the one form the door's reader takes (reader `exact`). */
const canonical = (v) =>
  v && typeof v === 'object' && !Array.isArray(v)
    ? `{${Object.keys(v)
        .sort()
        .map((k) => `${JSON.stringify(k)}:${canonical(v[k])}`)
        .join(',')}}`
    : Array.isArray(v)
      ? `[${v.map(canonical).join(',')}]`
      : JSON.stringify(v);
/** The approval a lend's `request` asks for one of its `commands`, as its exact words (reader `Command`). */
export function approval(request, { verb, key }) {
  const k = key && { name: key.name, unit: key.unit, min: key.min, max: key.max };
  const { lender, resource, people, names } = request;
  return {
    op: 'assert',
    text: canonical({
      'svrngs.command': { v: 1, lender, resource, verb, key: k ?? null, people, names },
    }),
  };
}
/** `text` read as JSON, or null when it isn't. */
export const parsed = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
};
/** An approval proposed, `id`, put before the house: placed in ROOM, where only the room's procedure decides it. */
export const place = (id) => ({ op: 'scoped', commitment: id, scope: ROOM });

/** A rule proposed, `text` its words. */
export const propose = (text) => ({ op: 'assert', text });
/** Agreeing to `about`, a proposal's id; objecting to it, `why` required. */
export const agree = (about) => ({ op: 'position', about, pull: 'toward', because: '' });
export function object(about, why) {
  if (!String(why ?? '').trim()) throw new Error('say why you object');
  return { op: 'position', about, pull: 'against', because: String(why).trim() };
}

/** The record's payload for `act`, which must be one the page offers. */
export function payload(act) {
  if (!OFFERS.includes(act?.op)) throw new Error(`House rules never writes ${act?.op}`);
  return { kind: 'act', app: 'canon', act };
}

/** Why an entry counts for nothing, as Eudoxia's fold reads it (`state.entries`) and why, in the house's words. */
const NOT_COUNTED = {
  uncounted: {
    before_house: 'it is dated before your house began',
    no_key: 'it doesn’t say whose key wrote it',
    nobody_named: 'it is written for someone nobody here was called then',
    several_named: 'it is written for a name more than one person here had then',
    not_its_writer: 'it speaks as someone other than who wrote it',
    membership: 'it gives or takes a say in the house, which only joining or leaving it does',
    undoes_membership: 'it undoes who is in your house, which only joining or leaving it does',
    nothing_undone: 'it corrects something that isn’t a rule or an answer',
  },
  set_aside: {
    unverified: 'it ties a sign-in to a name, which House rules never checks',
    early: 'it answers something written after it',
    undoes_procedure: 'it undoes how your house decides, which only choosing another way does',
    ahead: 'it is dated later than now, and counts from then',
    unsure: 'it reads two ways, so it isn’t counted yet',
  },
  no_effect: {
    outside_house: 'it is about something nobody in your house decides',
    not_holder: 'whoever wrote it had no say there then',
  },
};
/** What a proposal's state is said as: the page's lists, by the fold's state. */
const STATUS = { proposed: 'proposed', agreed: 'active', unfollowable: 'active', unsure: 'unsure' };

/** Everything the page shows, read from what `svrngs/acts` answered
 * (`read`) at `asked`, or at the newest entry when that is later: svrngs
 * times a new act after every act it holds (crates/svrngs-core/src/
 * command.rs:243-250), so one written in the second of another is ahead of
 * the browser's clock (#206). The commands room is read at `asked` itself,
 * as the door reads at its now, never at a newer entry's time: a yes dated
 * ahead must not read as approved before the door would. `{unsettled}` when
 * svrngs cannot say who stood when (#124), its `spans` null, never an empty
 * house; an answer with no `spans` at all is said as unread (#209). Each
 * decision is handed to `trace`, `(what, fields)`, at debug (AGENTS.md 1;
 * #210). */
export function fold(call, read, asked, trace = () => {}) {
  if (read.spans === null) return (trace('unsettled', { group: read.group }), { unsettled: true });
  if (!Array.isArray(read.spans))
    throw new Error('this computer’s answer doesn’t say who is in your house');
  const ops = read.ops ?? [];
  const now = Math.max(asked, ...ops.map((o) => o.ts_unix));
  const at = (t) =>
    call({ call: 'group', group: read.group, entries: ops, spans: read.spans, at: t });
  const g = at(now);
  trace('fold asked', { asked, at: now });
  const name = (key) => read.spans.find((s) => s.person_key === key)?.person ?? null;
  const stand = (x) => ({ by: name(x.by), via: x.via ? name(x.via) : null });
  const said = (p) =>
    (p.answers ?? []).map((a) => ({ ...stand(a), agrees: a.agrees, why: a.because, at: a.at }));
  const person = (id) => ops.find((o) => o.id === id);
  // Each act by the id a page before Eudoxia made for it, from its writer's name (house.js at e87c00941:279):
  // the id the page shows and writes, so an older page on another computer reads every answer this one writes.
  const named = (e) => {
    const o = person(e.id);
    const kind = Object.fromEntries(
      Object.entries(o.payload.act).filter(([k]) => !ENVELOPE.includes(k)),
    );
    const actor = `human:${o.on_behalf_of ?? o.person}`;
    return [e.act.id, JSON.parse(call({ call: 'act', kind, ts_unix: o.ts_unix, actor })).id];
  };
  // Eudoxia leaves an empty list out of its state.
  const readings = g.state.entries ?? [];
  const older = new Map(readings.filter((e) => e.act).map(named));
  const id = (act) => older.get(act) ?? act;
  const entry = (p) => ({ id: id(p.act), at: p.filed, ...stand(p), said: said(p) });
  // Refused: by whose objection, or too many said no or left (`by` none).
  const status = (p) => {
    if (p.state.state !== 'not_in_effect') return { status: STATUS[p.state.state] };
    if (p.state.why !== 'refused') return { status: p.state.why };
    const objector = p.refused?.why === 'objection' ? p.refused.by[0] : null;
    const why = p.answers?.find((a) => a.by === objector && !a.agrees)?.because;
    return { status: 'refused', by: objector && name(objector), why };
  };
  // An approval placed in the room is a setting; one not yet placed is words the fold decides nothing from.
  const words = (p) =>
    p.text?.startsWith('{"svrngs.command"') ? parsed(p.text)?.['svrngs.command'] : null;
  const command = (p) => p.setting?.value?.command ?? words(p);
  const main = (p) => p.adopts && p.adopts.scope == null;
  const rule = g.state.procedures.find(([scope]) => scope == null)?.[1] ?? null;
  trace('how the house decides', { rule });
  const proposals = g.state.proposals;
  // A proposal that binds nothing here is said once, with the entries that count for nothing.
  const rules = proposals
    .filter((p) => p.text != null && !p.adopts && !command(p))
    .filter((p) => !NOT_COUNTED.no_effect[p.state.why])
    .map((p) => ({ ...entry(p), text: p.text, status: status(p) }));
  const changes = proposals.filter(main).map((p) => ({
    ...entry(p),
    rule: p.adopts.procedure,
    verdict: { ...status(p), verdict: status(p).status },
  }));
  // Each entry that counts for nothing, and why, as Eudoxia's fold says it.
  const dropped = readings
    .filter((e) => NOT_COUNTED[e.read])
    .map((e) => {
      const o = person(e.id);
      const via = o?.on_behalf_of != null && o.on_behalf_of !== o.person ? o.person : null;
      const why = NOT_COUNTED[e.read][e.why] ?? 'this version of House rules can’t read it';
      return { id: e.id, by: o?.on_behalf_of ?? o?.person ?? null, via, why };
    });
  for (const d of dropped) trace('not counted', d);
  return {
    rule,
    rules,
    room: room(asked === now ? g : at(asked), read, {
      id,
      entry,
      status,
      command,
      proposals,
      trace,
    }),
    changes,
    deciding: read.spans.filter((s) => s.left == null).map((s) => s.person),
    spans: read.spans,
    dropped,
  };
}

/** The house's commands room, as the door reads it: whether it chose how it approves there and that rule, the
 * choice proposed, each approval and how it stands, each withdrawal proposed of it, and each approval you proposed
 * and haven't put before the house. */
function room(g, read, { id, entry, status, command, proposals, trace }) {
  if (g.room.unread) {
    // Unread, nothing is shown approved: the door refuses what it can't read.
    trace('commands room unread', { error: g.room.unread });
    return { unread: g.room.unread, proposed: [], approvals: [], unplaced: [] };
  }
  const here = (p) => p.adopts?.scope === ROOM;
  const placed = new Set(g.room.approvals.map((a) => a.act));
  trace('commands room', {
    adopted: g.room.adopted,
    approvals: g.room.approvals.map((a) => a.status),
  });
  return {
    adopted: g.room.adopted,
    rule: g.state.procedures.find(([scope]) => scope === ROOM)?.[1],
    proposed: proposals
      .filter((p) => here(p) && status(p).status === 'proposed')
      .map((p) => ({ ...entry(p), rule: p.adopts.procedure })),
    // An approval of your lend not yet before the house: never one, until you put it there (no write without you).
    unplaced: proposals
      .filter((p) => command(p)?.lender === read.you_key && !placed.has(p.act))
      .map((p) => ({ id: id(p.act), command: command(p) })),
    approvals: g.room.approvals.map((a) => {
      const p = proposals.find((x) => x.act === a.act);
      const out = proposals.filter((x) => x.removes === a.act && status(x).status === 'proposed');
      return {
        id: id(a.act),
        command: a.command,
        status: a.status,
        ...(p ? entry(p) : {}),
        out: out.map(entry),
      };
    }),
  };
}
