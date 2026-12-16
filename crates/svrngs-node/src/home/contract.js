// Made by `cargo xtask contract` from contract/svrngs.yaml 1.2: edit that, never this.

export const CONTRACT = '1.2';

export const HEADER = Object.freeze({
  PREFIX: 'x-svrngs-',
  PERSON: 'x-svrngs-person',
  KEY: 'x-svrngs-key',
  DEVICE: 'x-svrngs-device',
  USER: 'x-svrngs-user',
  APP: 'x-svrngs-app',
  LABEL: 'x-svrngs-label',
  CONTRACT: 'x-svrngs-contract',
  PAGES: 'x-svrngs-pages',
  DECLARED_SHARE_BPS: 'x-svrngs-declared-share-bps',
  VOUCHED: 'x-svrngs-vouched',
  ASK: 'x-svrngs-ask',
  REFUSED: 'x-svrngs-refused',
  APPEND: 'x-svrngs-append',
  HOLDER: 'x-svrngs-holder',
});

export const ROUTE = Object.freeze({
  LEND_HEAD: '/svrngs-lend',
  LEND: '/svrngs-lend/{label}/{path}',
  READS: '/svrngs-reads',
  READS_STOP_HEAD: '/svrngs-reads',
  READS_STOP_TAIL: '/svrngs-stop',
  READS_STOP: '/svrngs-reads/{label}/svrngs-stop',
  TO: '/svrngs-to',
  ACTS: '/svrngs/acts',
  SQL: '/svrngs/sql',
  ACTIVITY: '/v1/activity',
  CONTRACT: '/v1/contract',
  GROUPS: '/v1/groups',
  LENDS: '/v1/lends',
  LENDS_EACH: '/v1/lends/each',
  PROOF: '/v1/proof',
  RAIL_APPEND: '/v1/rail/append',
  RAIL_LIVE: '/v1/rail/live',
  RAIL_LOG: '/v1/rail/log',
  RAIL_PEOPLE: '/v1/rail/people',
  SIGN: '/v1/sign',
  SOURCE: '/v1/source',
});

export const LEND_INERT = Object.freeze({
  'cache-control': 'no-store',
  'content-security-policy': 'sandbox',
  'x-content-type-options': 'nosniff',
});

export const LEND_DATA = Object.freeze([
  'application/json',
  'image/jpeg',
  'image/png',
  'image/webp',
  'text/plain',
]);

export const STATUS = Object.freeze({
  away: 502,
  pass: 403,
  unvouched: 403,
  closed: 403,
  unlent: 404,
  path: 400,
  full: 503,
  fault: 500,
  unasked: 403,
  stopped: 403,
  removed: 403,
  ended: 403,
  limit: 429,
  share: 429,
  using: 503,
  kept: 403,
  gone: 410,
  unproven: 401,
  room: 507,
  unheld: 503,
  older: 503,
  unsaved: 503,
});

/**
 * A header svrngs sets on what it carries to a lent service or reads from its answer. Every one begins with the prefix, and svrngs strips any header under it that a client sends.
 * @typedef {string} HeaderName
 */

/**
 * svrngs's answer in an app's or a service's place: why, in words and as a word, and what it says beside, each where it says it.
 * @typedef {object} Refusal
 * @property {string} error What stopped, a short why, and the fix, in a person's words.
 * @property {Kind} kind
 * @property {string} [refused] the finer word, the record's, the gate's, /v1/blob's or the database's, where there is one
 * @property {string} [words] the database's words, as `error`
 * @property {string} [namespace] the group the record refused something in
 * @property {string} [actor] this computer's key, where the group does not count it
 * @property {Record<string, unknown>} [asked] each computer /v1/blob asked, by its key, and what it said
 * @property {number} [using] how many have the lend open, where it is `full`
 * @property {number} [limit] how many it lets in at once, where it is `full`
 * @property {{ at: number } | "done"} [back] when the lender using it is done with it, where it is `using`: at a Unix second, or `done`, when they say
 * @property {string} [lender] whose it is, by name, where it is `using`
 */

/**
 * Why svrngs answered in an app's or a service's place. An app meeting a word it doesn't know reads it as a refusal and shows its `error`.
 * @typedef {string} Kind
 */

/**
 * An app's database's finer word for a refusal at `svrngs/sql`, in its `refused`, beside its `Kind`, which has the status, and `words`, as `error`.
 * @typedef {string} SqlWord
 */

/**
 * The record's finer word for a refusal, in its `refused`, beside its `Kind`, which has the status. An app meeting one it doesn't know reads the `Kind`.
 * @typedef {string} RecordWord
 */

/**
 * /v1/blob's finer word for a refused get, in its `refused`, beside its `Kind`, which has the status, and `asked`, what each computer asked said.
 * @typedef {string} BlobWord
 */

/**
 * The loopback API's gate's finer word for a refusal, in its `refused`, beside its `Kind`, which has the status.
 * @typedef {string} GateWord
 */

/**
 * The proof, the nonce, this build, and the version of this document it answers under.
 * @typedef {object} Proof
 * @property {string} proof
 * @property {string} nonce
 * @property {string} build the release, and the commit it was built from
 * @property {string} contract this document's `info.version`, as `x-svrngs-contract` says it
 */

/**
 * The groups this computer holds, its key, when the door last refused a large answer over a shared relay, and how many answers its groups' members gave since svrngs came up.
 * @typedef {object} Groups
 * @property {Array<Group>} groups
 * @property {string} key
 * @property {number | null} share when the door last refused a large answer over a shared relay, in seconds, `null` unless its share there is spent
 * @property {number | null} answered the members' answers in its rounds over its groups, `null` until its first round has ended
 */

/**
 * A group this computer holds. Each `null` is what this computer cannot read of it, never none.
 * @typedef {object} Group
 * @property {string} id
 * @property {string | null} name
 * @property {string | null} person this computer's person in it, `null` when it stands in it as nobody
 * @property {boolean | null} removed whether its keeper removed this computer
 * @property {Array<Removal> | null} removals
 * @property {boolean | null} left whether this computer's person left it
 * @property {boolean | null} keeps whether they keep its order of removals
 * @property {{ name: string, maker: string | null, since: number | null } | null} made who made it, `null` for this computer's key, and since when it is held here
 * @property {Array<string> | null} folders
 * @property {Array<[string | null, number]> | null} waiting a fetch that found no holder, by writer's person
 * @property {Array<string>} [vanished] its folders whose directory is gone from this computer, so nothing was deleted
 * @property {Array<[string, Waits]>} [waits] its folders whose changes wait, and why
 * @property {number | null} [paced] when this computer may write in it again (Unix seconds), having written a lot this hour; absent when now, `null` when that cannot be read
 * @property {Array<Conflict> | null} [conflicts] each file with several versions in its folders here, `null` when unread
 * @property {Array<Visit> | null} visiting
 * @property {number | null} [slots] how many each computer can have visiting at once, the keeper's say or the default
 * @property {"fallback" | "unanswered" | "emergency" | null} fallback why it is met the backup way, `null` at its own relay
 * @property {true} [vacates] whether they keep its order of removals and leaving without handing it on leaves nobody keeping it
 * @property {{ to_you: boolean, person: string | null }} [offered] a hand-on of its order of removals waiting on its Accept, to this computer or from it, and who is at its other end
 * @property {string} [older] what is said of a group an older svrngs made, which nothing changes now
 */

/**
 * Why a folder's changes wait: a path that changes often goes once each `every` seconds; this computer, having written a lot, sends them as one at `at` (Unix seconds).
 * @typedef {{ why: "often", every: number } | { why: "paced", at: number }} Waits
 */

/**
 * A file with several versions, its folder here, its path, and each version's place, the one at the path first.
 * @typedef {object} Conflict
 * @property {string} dir
 * @property {string} path
 * @property {Array<string>} copies
 */

/**
 * A guest visiting now, whose guest, by name and first key, and until when, in seconds.
 * @typedef {object} Visitor
 * @property {string} guest
 * @property {string} host
 * @property {string} [host_key]
 * @property {number} until
 */

/**
 * Someone visiting now, as `Visitor` says them, the visit's id, which its host's Stop names, and whether this computer's person hosts them.
 * @typedef {object} Visit
 * @property {string} id
 * @property {string} guest
 * @property {string} host
 * @property {string} host_key
 * @property {number} until
 * @property {boolean} yours
 */

/**
 * When someone joined, the group's maker started it, everyone else joined at `at`, in seconds.
 * @typedef {"started" | { at: number }} Joined
 */

/**
 * A person, by their name, their first key, and when they joined.
 * @typedef {object} Named
 * @property {string} person
 * @property {string} person_key
 * @property {Joined} joined
 */

/**
 * One key of a person's, a device's, `key`, and the person it is a key of, as `Named` says them.
 * @typedef {object} PeopleRow
 * @property {string} person
 * @property {string} key
 * @property {string} person_key
 * @property {Joined} joined
 * @property {"computer" | "browser"} [device]
 */

/**
 * A group's people, a row for each key.
 * @typedef {object} People
 * @property {string} namespace
 * @property {Array<PeopleRow>} people
 */

/**
 * A removal, a leave or an ask to remove, by whom and of whom, each by name, key and when they joined, and when, in seconds.
 * @typedef {object} Removal
 * @property {string} said 'left', 'removed', or else an ask to remove
 * @property {string} by
 * @property {string} by_key
 * @property {Joined} by_joined
 * @property {string} of
 * @property {string} of_key
 * @property {Joined} of_joined
 * @property {number} at
 */

/**
 * What a group's people lend, the computers that did not say, by how, the group's shelf, and the apps whose files changed, `null` when that cannot be read.
 * @typedef {object} Lends
 * @property {string} namespace
 * @property {Array<Lent>} lent
 * @property {Array<Named>} unanswered
 * @property {Array<Named>} unheard
 * @property {Array<Named>} refused
 * @property {Array<Named>} older
 * @property {Array<Shelved>} shelf
 * @property {Array<Change> | null} changed
 */

/**
 * Each group's lends, or its refusal's words, by the group's id.
 * @typedef {Record<string, Lends | { error: string }>} LendsEach
 */

/**
 * A lend, at its origin here, with what this computer finds of it for the person asking: a carried app's check, its own words and who brought it, and what its open names.
 * @typedef {Lend & { origin: string, reading?: Array<ReadLend>, check?: string | null, title?: string | null, about?: string | null, brought?: Brought | null }} Lent
 */

/**
 * Who first placed a carried app's files, by first key, and when, in seconds.
 * @typedef {object} Brought
 * @property {string} by_key
 * @property {number} at
 */

/**
 * A lend, whose computer lends it, its name and kind, and what it declares. `group` is the group's id, for an app the group carries.
 * @typedef {object} Lend
 * @property {string} key the lending computer's key
 * @property {string | null} [relay]
 * @property {string} name
 * @property {string} kind
 * @property {string} person the lender's name
 * @property {string | null} [group]
 * @property {string} [asks] the lender's words, asking for a yes
 * @property {Array<string>} [reads] the kinds it opens as you (`--reads`)
 * @property {number | null} [version] the lending computer's svrngs
 * @property {number} [limit] how many may have it open at once
 * @property {number} [using] how many have it open now
 * @property {boolean} [answering] whether its program took a connection as its lender listed it; absent from an svrngs from before
 * @property {number} [unready] since when its own page has answered a person's `GET /` with 503
 * @property {{ since: number, files: string } | null} [source] its code, where its lender shows it, since when, and the route its list is read at
 * @property {number} [since] when a lend was first lent, in seconds, where its lender's declaration says
 * @property {boolean} [for_programs] its lender's choice that it is for programs: its cell leads with Play and the address it copies
 * @property {"udp" | "tcp" | null} [raw] a port's own bytes, not a page's
 * @property {{ back: { at: number } | "done" | null, held: Held }} [mine] its lender using it themselves, `back` null when that can't be read
 * @property {string} [part_of] the main lend it goes with
 * @property {number} [usual] its program's own port, on every lend in a set
 * @property {Governed} [governed] what its app lets its groups govern, as its app declares it, each `max` its range's top; absent for none
 * @property {Record<string, { value: number, unit: string }>} [most] its lender's most for each of those, by verb, within the declared range; absent for none, so each range's top
 */

/**
 * A lend its open names, `sends`, the rows it may send to, ticked apart, `sending` when the last yes named it.
 * @typedef {object} ReadLend
 * @property {string} label
 * @property {string} person
 * @property {string} name
 * @property {string} kind
 * @property {boolean} [ticked]
 * @property {boolean} new
 * @property {Array<string>} [sends]
 * @property {boolean} [sending]
 */

/**
 * What a lender's hold does to others.
 * @typedef {"lock" | { place: number }} Held
 */

/**
 * An app on the group's shelf, by its kind, its own page's line, null where its page says none, and its page's own title, which people see it as, null where its page gives none.
 * @typedef {object} Shelved
 * @property {string} name
 * @property {string | null} [words]
 * @property {string | null} [title]
 */

/**
 * An app whose files changed in a group, who changed them, by name and first key, and when, in seconds.
 * @typedef {object} Change
 * @property {string} group
 * @property {string} app
 * @property {string} by
 * @property {string} by_key
 * @property {number} at
 */

/**
 * An entry in a group's record, as an app reads it: who signed it and when, in its signer's own order, and what it says.
 * @typedef {object} Entry
 * @property {string} id what a correction names
 * @property {string} actor the key that signed it, in lowercase hex
 * @property {string} person whose key it is, by name
 * @property {string} [person_key] that person's first key, the same from each of their devices; absent from an svrngs from before
 * @property {number} seq its place in its signer's own order
 * @property {number} ts_unix when its signer's clock said it was signed, in seconds
 * @property {string} [corrects] the entry it replaces or voids, already applied
 * @property {boolean} voided whether a later entry voided it, kept so history can be shown; a fold skips it
 * @property {Record<string, unknown>} [payload] what it says, its `kind` first; absent from a correction that only voids, and from the group's own entries in the log
 * @property {string} [on_behalf_of] whom its writer said it was for, carried as written and never checked
 */

/**
 * One person's time in the group, by name and first key, each end in seconds or `null`.
 * @typedef {object} Span
 * @property {string} person
 * @property {number | null} joined
 * @property {number | null} left
 * @property {string} person_key
 */

/**
 * A folder app's own entries, each `kind` without the app's name, and who reads them: the person asking, the group, its people's names and their times in it, and the group's page and the app's link there, each a string, `null` where none, or `{unread}` with why.
 * @typedef {object} Acts
 * @property {string} you
 * @property {string} you_key
 * @property {string} group
 * @property {unknown} page
 * @property {unknown} link
 * @property {Array<string>} people
 * @property {Array<Span> | null} spans each person's time in the group, `null` while its record is unread
 * @property {Shared} shared
 * @property {Array<Entry>} ops
 */

/**
 * What the group's people share with it from their own computers, as this computer last heard it, asked again once that is 20 seconds old: each lend that reaches the group, and whose computers didn't say. Nothing about another group, nor a lend that reaches only another. A carried app is not one.
 * @typedef {object} Shared
 * @property {Array<SharedLend>} lends
 * @property {Array<{ person: string, person_key: string }>} unlisted each person whose computer didn't say what it shares, so what they share isn't listed
 */

/**
 * One lend that reaches the group: its name, its id, as the group's settings name it, its label, who lends it, how many its lender lets in at once and whether guests, and each operation its app lets the group govern.
 * @typedef {object} SharedLend
 * @property {string} name
 * @property {string | null} thing its id, minted when first lent and kept through every change; one lent again under the same name gets a new one. `null` for one lent before ids, or by an older svrngs
 * @property {string} label
 * @property {string} lender the person who lends it, by name
 * @property {string} lender_key that person's first key
 * @property {number | null} at_once how many its lender lets in at once, `null` for no limit
 * @property {boolean} guests whether its lender lets a member's guests open it
 * @property {Array<Governs> | null} governed each operation its app declares, `[]` for none; `null` where its lender's computer said them in a way this svrngs can't read
 */

/**
 * One operation a lend's app lets the group govern, and the most its lender lets one ask for.
 * @typedef {object} Governs
 * @property {string} verb as the app declares it, `POST /ops/v1/<verb>`
 * @property {string} [unit] what its amount is counted in; absent for an operation with no amount
 * @property {number} [most] the most its lender lets one ask for, in `unit`; absent with `unit`
 */

/**
 * What a lend's app lets its groups govern, `governed` in its head (svrn-docs APP_CONTRACT.md v1): one entry per `POST /ops/v1/<verb>`, read whole or the lend refused. Its verbs are each named once, and there is at least one; a key written twice, or `null` where a field is absent, is refused.
 * @typedef {object} Governed
 * @property {1} v the one version svrngs reads; any other refuses the lend
 * @property {Array<GovernedOp>} ops
 */

/**
 * One governed operation, its verb, and the amount it carries, if any.
 * @typedef {object} GovernedOp
 * @property {GovernedWord} verb
 * @property {GovernedAmount} [key]
 */

/**
 * An operation's one amount: its body key, its unit, the range the lender offers, from `min` to `max` and never ending before it begins, its step, and whether the app may run lower. None defaults.
 * @typedef {object} GovernedAmount
 * @property {GovernedWord} name
 * @property {GovernedWord} unit
 * @property {number} min
 * @property {number} max
 * @property {number} step
 * @property {boolean} may_lower
 */

/**
 * A verb, key or unit, compared byte for byte; no alias reads as it.
 * @typedef {string} GovernedWord
 */

/**
 * An entry just written, as its line was signed, `op` whole.
 * @typedef {object} Written
 * @property {string} id
 * @property {number} seq
 * @property {string} actor
 * @property {number} ts_unix
 * @property {string} namespace
 * @property {Record<string, unknown>} op
 */

/**
 * A group's record as this computer holds it: every entry, the group's own with no `payload` and voided ones with `voided: true`; what it lacks, each with its `message`; how many lines it holds, whether it holds them all, and its people.
 * @typedef {object} Log
 * @property {string} namespace
 * @property {Array<Entry>} ops
 * @property {Array<{ message: string }>} gaps
 * @property {number} held
 * @property {boolean} complete
 * @property {Array<PeopleRow>} people
 */

/**
 * A read's rows, at most its bounds; `more` when there were more; `syncing` while this computer's copy hasn't caught up with the group's.
 * @typedef {object} SqlRead
 * @property {Array<Record<string, unknown>>} rows
 * @property {boolean} more
 * @property {true} [syncing]
 */

/**
 * The rows a write changed.
 * @typedef {object} SqlWritten
 * @property {number} count
 */

/**
 * The lends a page reads that its person said yes to; those new since, with no address; and the lenders whose computers did not answer, by name. `new` is there only when one is.
 * @typedef {object} Reads
 * @property {Array<Readable>} lends
 * @property {Array<Unread>} [new]
 * @property {Array<string>} unanswered
 */

/**
 * A lend a page reads that its person hasn't said yes to yet.
 * @typedef {object} Unread
 * @property {string} kind
 * @property {string} name
 * @property {string} lender
 */

/**
 * A lend a page reads. Each address is one to ask or open as given, the lend's own path after `address`, never taken apart: its form differs between a computer and a phone.
 * @typedef {object} Readable
 * @property {string} kind
 * @property {string} name
 * @property {string} lender
 * @property {string} address where the page asks the lend
 * @property {string} [to] where a carried app's page opens the lend's own page, on a computer
 * @property {string} [asks] its lender's words asking for a yes, where the lend asks for one
 * @property {string} [ask] where to send the person to say yes, where the lend asks for one
 * @property {string} [stop] where to post to take the yes back, where the lend asks for one
 */

/**
 * An ask through this computer's door, as it began or ended: never what was asked. `group` is the group's id, absent with `person` `null` where svrngs can't say who asked.
 * @typedef {object} Event
 * @property {number} id
 * @property {string} at
 * @property {"asked-of-you" | "you-asked"} direction
 * @property {{ name: string, key: string } | null} person
 * @property {string} [group]
 * @property {string} lend
 * @property {"began" | "ended"} state
 * @property {"answered" | "refused" | "cut" | "unreached"} [outcome]
 * @property {number} [status]
 * @property {Kind} [refusal]
 * @property {"no-path" | "not-admitted" | "asleep" | "late" | "failed"} [why]
 * @property {number} [in]
 * @property {number} [out]
 * @property {number} [ms]
 * @property {"direct" | "relayed" | "unknown"} path
 */

/**
 * A live payload's bytes, each computer it was offered to, and how many took it.
 * @typedef {object} LiveSent
 * @property {number} bytes
 * @property {Array<{ node: string, name: string | null, delivered: boolean, error?: string }>} peers
 * @property {number} delivered
 */

/**
 * The live payloads offered this computer since it last asked, each with who sent it, by key and first key, and how many the buffer dropped.
 * @typedef {object} LiveHeard
 * @property {Array<{ payload: string, key: string, person_key: string }>} payloads
 * @property {number} dropped
 */

/**
 * Bytes signed for an app, by this computer's key, each in lowercase hex.
 * @typedef {object} Signed
 * @property {string} key
 * @property {string} sig
 */

/**
 * A lend's code, whose it is, the files, and how many wait for its lender's yes.
 * @typedef {object} Source
 * @property {string} person
 * @property {string} name
 * @property {number} read_at
 * @property {Array<SourceFile>} files
 * @property {number} waiting
 */

/**
 * A file of a lend's code, shown, with the route it is read at, or not, and why.
 * @typedef {object} SourceFile
 * @property {string} path
 * @property {number} bytes
 * @property {number} changed
 * @property {boolean} [shown]
 * @property {"binary" | "too-big" | "link" | "other-name"} [why]
 * @property {string} [read]
 */
