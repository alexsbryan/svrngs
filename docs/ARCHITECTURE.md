# Architecture

The map of svrngs as it is built today. What it is built toward is
`docs/DESIGN.md`. This file says what exists, and it changes in the same commit
as what it describes.

## Bird's eye

svrngs owns the group's code, forked from commonwealth-ai's ring slice (DESIGN
§4): the record, the journal on disk, sync over iroh with its round and
route, the routes and the member door, each forked the same way (PLAN §4,
U1-U3), and since then the page a phone opens (`web/`). The `svrngs` command
runs a node: it makes a group, mints its link, joins one by a link, removes
someone and leaves one, and runs for every group the computer holds, serving
the record to the computer's apps over loopback (U3, `rail.rs`).

## Code map

**`crates/svrngs-core`**: the group's record — signed acts (`Record`,
`Correct`, `Seal`, `Admit`, `Remove`, `HandOn`, `Accept`, `Invite`, `Synced`, `Relay`), the lines a computer holds as
a set (`ActSet`, `act_set.rs`), admission of that set into one total order
(`admit.rs`; only `admit` makes an `Admission`), whose state leaves the core
only as a fold made there (`Admission::membership`, `Admission::invites`, `Admission::current_invite`
in `project.rs`) or as
`Wire` for the full log and `Admission::app_wire` for one app's entries and corrections.
The read and budget folds share `AdmittedOp::app`. For a correction,
`Admission::write_app` looks up the original entry for permission before
payload validation. `Admission::charged_app` prefers the replacement for
local pacing of signed writes. Both use the same target lookup and kind parser. The core also owns membership (`membership.rs`, the
interpreter's facts as every consumer reads them), the per-actor sync digest
(`sync.rs`, `view.rs`), the write side (`command.rs`: `Command`, `commit`, the
`Store` port, `Authored` and `Recorded`, which only `commit` makes), the
register's commands (`register.rs`: `MintInvite`, `Redeem`), the
record's (`record.rs`: `Append`); upstream's guest attestation
(`attest.rs`) and roster warrant (`introduce.rs`, `Roster.vouches`, with
`short_stamp`) were deleted in core-0, nothing of svrngs using them, and its
seal, its compaction and the effects that ran it (`process.rs`) in arch-seal:
a `Seal` an older build wrote is held as an act that does nothing. `no_std`, so the
compiler refuses filesystem, clock, network, threads and `HashMap`; time and
keys arrive as arguments. It is commonwealth-ai's
`commonwealth-rail-core` at `e1a43bcd2`, with `oplog-types` (`op.rs`) and
`ContentHash` (`hash.rs`) inlined, and `hash.rs`'s wire test asserting the
JSON form directly rather than through kernel-types' `wire` module, which the
fork does not carry. Every source file carries its `ported from` line (the
JSON fixtures came over unchanged);
`scripts/ports.py` lists each beside its original. It keeps upstream's edition,
rustfmt policy and clippy allowances so a diff against upstream shows only
what svrngs changed. Then it changed (U2, DESIGN §6 "Ids cover everything
signed"): an act's id is the whole BLAKE3 hash, 64 hex, of its namespace,
actor, seq, previous act, timestamp and body (`sig.rs`'s `act_id`), and the
signature is over the id, where upstream signed the fields and kept 64 bits
of a hash of the line, signature included; `OpId` holds the whole hash, so a
line whose id is not 64 hex does not parse. Every domain the core signs or
hashes under is written in `sig.rs`, and none begins another, which
`sig_tests.rs` reads from the sources (onair-sign). An app's name and what a computer's key signs for it,
`"svrngs-app:" || app || ":" || bytes`, are `app.rs`'s (`App`, onair-sign),
new code. Each act names its author's act
at seq − 1 (`SignedOp::prev`), and admission names one that does not a
`WrongPrevious` gap and admits it not. Membership, the view and sync take the
id admission derived (`derive_id`), never the line's. A link is in the record
(DESIGN §6 "A link admits each person once"): an `Invite` names its key and
lapse. Who stands, and which act counts, is decided by one interpreter,
Eudoxia's (`eudoxia-community`), through the adapter
`authority/evidence.rs`, which projects its facts once into `Membership`;
a group an older svrngs made, its seed naming no policy (`Roster::older`),
stands nobody and counts no act (`RailGap::Older`). The interpreter counts
an `Admit` only redeeming an `Invite`, under its issuer's open link, with
the joiner's consent covering its device; an issuer's newer `Invite`
closes their older one, and what the older link admitted keeps standing. A
redemption names what holds the new key (`Device`, u4-1): a browser's ships
at line version 4, and `Membership::device` answers each standing key. A
person is their first key in the group (bash-devices): a seed row's first,
or the key a redemption binds, so two people of one name are two people; a
device link — an `Invite` naming that person (`device_of`, line version 8)
— counts only from a key standing as them, and a key it admits is theirs,
under their name. `Membership::person_of` answers each key's first key and
name, `joined` when a person joined — the time on the `Admit` that made
their first key a person, or that they started the group (bash-same-name)
— and `one_named` the one person a name and, of two people of one name,
that time name; `Removal` and `HandOnTo` take it, refusing an ask that
names no one person with when each person of the name joined (`Which`),
never guessing. Forks void nothing (U7): both branches of a member's data
count, the fork named a `SequenceFork` beside a complete answer; a keeper's
fork freezes the office. Removal has one decider (DESIGN §6): the group's
keeper — the seed's key, moved by its `HandOn` once the recipient's
computer signs an `Accept` — cuts by its `Remove`; anyone else's is an ask
that cuts nobody. The cut names the removed key's acts by id
(`Remove::through`) and covers them and their ancestors by `prev`; any
other act of the key is `Removed`, and a cut naming an act a copy lacks is
`UnheldCut`. A `Correct` voids nothing that moves
the register, so nothing undoes a cut: Eudoxia's `Facts::voided` decides,
with a relay's word and an older keeper's cutover as acts of their own
(`Act::Relay`, `Act::Cutover`, `authority/evidence.rs`). Each
key's relay is its own newest `Relay` act (relay-in-record): the fold
answers it for a standing key (`Membership::relay`, read by `relay::parse`),
and `RelayAt` writes it only when the record says otherwise.

`Pass` distinguishes reach from exact-entry approval (`pass.rs`, `grant.rs`):
the person signs a pass naming its open's `approver`; `approving` names one
entry's id without its grant (`op`), and the approver signs pass and id
(`approval`). The holder signs the resulting line; `admit` verifies all
three. The signer checks expiry by its own clock at approval, so a later
delivery doesn't trust the holder's clock. Every group starts cut over:
Eudoxia's `pass::entry` refuses a holder's entry no approver approved
(`NoApproval`), as `admit` judges each granted line, before voids or
membership can depend on it, and `/carry` refuses one (`not_approved`). The
approved shape uses line version 13.
The node/page protocol is v4.

**`crates/svrngs-runtime`**: the journal, its write index, the open-journal map
(`RingRail`) and the register's standing (`register.rs`), split out of
svrngs-node. The journal is crate-private: an adapter reaches a group only
through `RingRail`'s queries (`admission`, `standing`, `invite_for`, `current_invite`,
`group_dir`), its `commit`, `set_seed`, and the replication port
(`digest`, `ops_missing_from_within`, `ingest_all`). What follows
about the journal describes this crate.

The journal (svrngs-runtime's, as said above): a group's journal on disk — one append-only JSONL
log per group under `<root>/rings/<ns>/` (`journal.rs`), the single-writer
door that signs and the peer-ingest path that does not; upstream's checkpoint
(`ring_checkpoint.rs`), which nothing of svrngs composed, went in lean-3.
The writer underneath is `oplog.rs`. It
is commonwealth-ai's `commonwealth-rail` and `oplog` at `e1a43bcd2`, forked the
same way as the core; its one edit is gating `oplog.rs`'s test-only serde
import. Upstream's shape stays: `RingRail` keeps its open journals in a map
behind a `Mutex` (`lib.rs`), which an actor per journal replaces when the node
becomes ours (DESIGN §5). Then it changed (U2): the write index holds the
ids each act's content derives, so a line claiming a held act's id is not
skipped as held; the door names, as the previous act, the line at its newest
seq whose signature verifies under its own key; and the journal is the `Store` adapter `commit`
appends through: under the write lock it hands over the lines held and
appends only the `Authored` lines `commit` returns. Then (ceiling-2) the
write index keeps the digest's fold too (svrngs-core `DigestFold`, which
`digest` is over a whole journal), caught up from the log's tail with each
act's signature checked as the tail brings it in; and a peer whose digest is
ours is answered unread when it holds nothing the slow path would send
(`DigestFold::missing_nothing`), from the whole log otherwise. Then
(ceiling-3) the write index keeps each signature that passed as its line
entered, and the offer read whole judges by those (`Checked`), checking
again only a line it did not see enter. Then (ceiling-4) the write index
kept the register last folded, with the seed it was folded from
(`RingJournal::folded`); since release 2 that is the interpreter's fold of
every line held, kept until any line arrives or the seed changes (P8), and
the write index keeps every `Remove` held beside it, which the register
shows, judged by `Ed25519Verifier`, which `standing` no longer takes. Then (northstar) an id is held once a line of it verifies,
a line that does not kept by id and signature, so a forged copy that lands
first never stands for the act (#189); an append after a torn last line
ends it first, so the act it writes is read whole (#191); and
`RingRail::own_removes` answers the `Remove`s this computer signed, the
leave its round tells (#190).

**`crates/svrngs-node`**: beside the journals, it holds the dialling half of sync over iroh
(PLAN §4, U1's inventory), forked at `e1a43bcd2` the same way:
`peer_wire.rs` is `sovereign-peer-wire` whole (the sync bodies, the body limit
and the exchange budget); `alpn.rs` is `mesh-reach`'s `alpn.rs` with its one
`ALPN`, then the enum it promised (`Alpn`, U2), moved whole into svrngs-core
(u4-2) so a browser's page spells each protocol as the node does, and
re-exported as `svrngs_node::alpn`; `guest.rs` is `mesh-reach`'s guest dialer and
the relayed endpoint, its one loopback bridge (`HttpBridge`, `pump`) cut in
arch-peer (a27e688b); `iroh.rs` is `commonwealth-transport`'s client side
(`IrohTransport`; `format_dial_string` went when a trace was its one
caller; `preferred_bridge_port` went with the bridge). Its edits: no IP transport;
one ALPN, so the per-class ALPNs (`RPC_ALPN`, `CLIENT_ALPN`, `GUEST_ALPN`,
`OFFER_ALPN`, `MEDIA_ALPN`, `APP_ALPN`) and `alpn_for_class` go, and the guest
tunnel dialled `ALPN` until lean-3 deleted it (`guest/tunnel.rs`,
`parse_dial_string`), nothing of svrngs reaching it; no bench relay pin (`relay_pin_active`,
`build_relay_only_endpoint`); no `PeerTransport`, `PeerContact`,
`PeerEndpoint` or `TrafficClass`, so the transport is a concrete type that
sends a request to a `Contact` (a key with optional dial hints) on a
bi-stream of the one connection kept per computer and protocol
(`IrohTransport::send`; arch-peer, groups-tabs (c)); `NodePubkey` becomes
iroh's `PublicKey`; the sync
bodies import the record from `svrngs-core`. Then it changed: a bare key, with
no address in its contact or seeded, is dialled when the endpoint has an
address lookup (n0's DNS under `RelayConfig::n0_services`), where upstream
refused it (PLAN §4, U1's "A bare key is dialled"); and `RelayConfig::loopback_only`
binds the endpoint to 127.0.0.1 alone, for nodes that share one computer in
a test (svrn-docs rings/ralph/REVIEW_FINDINGS.md #33); and the endpoint's rustls provider is
aws-lc's with the hybrid key exchange X25519MLKEM768 offered first and the
classical groups after it (`guest.rs` `crypto_provider`, where upstream
handed ring's), the group each handshake settled on read by `dial.rs`
`kx_group` and traced by the dial and the accept loop (`kx=`;
`tests/hybrid_kx.rs`). `iroh.rs` also holds the
serving half, upstream's accept loop (`IrohAcceptor`) forked without its
`Forward` kinds and then changed: `IrohAcceptor::spawn` takes an admit decision
on each connection's ALPN and verified key (`Admit`), closing a refused
connection and naming, for an admitted one, the `axum::Router` that hyper's
HTTP/1 server serves on its every bi-stream, each request carrying the verified key as a
`Dialer` extension. There is no loopback listener on the serving side and no
request head parsed but by hyper. A test drives raw HTTP or a socket at a
door through a stand-in splice (`node/tests_support.rs`), which the product
has not; `tests/accept.rs` tests the acceptor.
iroh is pinned at `=1.0.2`; transitive lockfile versions include security
updates rather than retaining vulnerable upstream-era resolutions.

Ring sync came over the same way: `ring_sync.rs` is `commonwealth-rails`' round, chunked exchange and responder (`answer`),
and the seam the round reads (`RingSyncHost`, `RingSyncJournal`, implemented
for `RingRail`); `ring_routes.rs` is its sync route, with `rail.rs`'s `err`.
Their edits cut the mesh ties: `RoundMembers` lost its walk of the mesh and
then its seam (`ring_sync/journal.rs`), a round's members now a list of
`OnlinePeer`s built from named keys, which the node
reads from the register (PLAN §4, U1); the mesh proof stamp the exchange
carried goes; `RingSyncHost::transport` is the concrete `IrohTransport`, and a
contact's addresses were its one `base_url`, cut with the bridge for a
request on the connection kept to it (`ring_sync::post`). The record API
routes directly to `rail::append`. Node startup installs the rail's one
write callback before startup writes: every non-empty commit and fresh
peer ingestion wakes both folder application and the sync round; no-op
commits, refusals and duplicate ingestion wake neither. The live route
(`ring_live`) came over in U3, with `RingInbound`'s live buffer; it refused
an envelope for a group the rail does not hold, where upstream asked the
origin registry's live registrations, which did not come over. Then it
changed: it asks the sync route's question (`standing_asker`), so a dialer
not standing in the group its envelope names — one the acceptor admitted
for another group — is refused 403, as is a request off the stream. The
checkpoint route stays behind; the routes are an `axum::Router` where
upstream's was a `RouteBundle`. Then it
changed: the route reads the asker from the acceptor's `Dialer` extension,
where upstream read an `X-Mesh-Pubkey` header, and refuses (403) a request
with no `Dialer`, where upstream served it as a local process — the route is
served only on the iroh stream. Its tests are served there too, through
`iroh::tests::serve_on_stream`. Of the tests,
`ring_sync/tests.rs` came over but for the derived-roster prune test, which
installs upstream's `MembershipRosterSource` over a mesh, and
`ring_routes/tests.rs` kept only its sync test; `round_tests.rs` is U1's to
rewrite.

What runs is the node (`node.rs`), new code in place of upstream's
`RailsDaemon` and `RailsNode` wiring, which did not come over. `Node::start`
takes a data dir, a signing key, a `RelayConfig` and the loopback address
it serves the record to this computer's apps on (`api::bind`, refusing any
other, before the endpoint; `api::serve` once the endpoint's transport,
which the live lane dials through, exists; `Node::api_addr` answers the port bound); it binds the endpoint
with that key, so the key that signs a group's acts is the key iroh verifies
when the node dials (PLAN §4, U1's "One key signs and dials"), and holds the `RingRail`
signed by it, an `IrohTransport` over the endpoint, which the round and the
live lane share, the accept loop serving
the sync route's router on the members' ALPN and the redemption route on
the second, and the round, which runs at start, every sixty seconds and at
once after an app's append (one `Notify`, held by the round and the record
API), and when the member door meets a pass whose signer stands in no
group held here, which waits up to 10 s for a round begun after its ask to
end before it answers (`ring_sync::AskRound`, mnp-1)
(`Host::sync_with` runs one exchange with a peer the register may not name
yet; a test runs a round now with `Node::round`, which with `transport` and
`api_routes` is test support since lean-3, `node/tests_support.rs` behind
svrngs-node's `test-support` feature).

Redemption is `redeem.rs` (DESIGN §6, "A link admits each person once"), new code in the shape
of commonwealth-rails' mesh join. A link carries only the issuer's key and the
link's secret, so the joiner first asks: `AskRequest`, the link's key and
its own, signed by the link's key, answered (`Asked`) with the group whose
`Invite` of this node's names that key, its seed as the command keeps it
(read through the `SeedText` function `Node::start` is handed, since the
seed is the command's), the `Invite`'s id and, for a device link, its
person by name (`Asked::person`, bash-devices; `RingRail::invite_for`), whom
`svrngs join` and the page join as, asked no name. Then `RedeemRequest` — the group's id, the
`Invite`'s id, a person's name, the new key, its consent, what holds it
(`Device`) and the link's key, signed by the link's secret — posted on `Alpn::Redeem`, which the
accept loop serves to any dialer with these two routes. The two requests,
their signing and the check of the link's signature are svrngs-core's
(`joining.rs`, moved from here in u4-2 so a browser's page signs with the
command's body; `Asked` followed in u4-5, so the page reads the answer as the
command does), re-exported from `redeem`. Each route is an
adapter: `parse_redeem` and `parse_ask` judge what arrived (the dialer is the
new key and the link's key signed), so a refused request reads nothing; the
redemption is then svrngs-core's `Redeem` command, which `commit` decides
under the journal's write lock (the `Invite` is held, is this node's and names
the link's key; the key not standing already) and writes only when the
register, folded with the `Admit` in it, counts it. `own_invite` decides the
ask over each group's acts.

Every write is a command through `commit`: an app's act is svrngs-core's
`Append` (records and corrections only, and the person it speaks for must
stand, decided under the lock; a seal, refused as `NotAnAppAct`), and
`svrngs link` mints with `MintInvite`. The journal's own `append` exists only
in tests, as a fixture that also goes through `commit`.
Every refusal answers `REFUSAL`, one sentence naming no group, but a name
that does not parse, answered with why, and a name a standing person goes by
(`RedeemRefusal::NameTaken`), answered `409` with theirs; a key that already
stands is answered `AlreadyIn`, nothing written.

Who is in a group is the register's (`register.rs`, DESIGN §6, "The group decides who is in it"):
`RingRail::standing` answers a group's standing keys from the interpreter
over its seed — the group's `roster.json`, the founder's key alone — and the
acts admission authenticates; a group the node does not hold answers
`NotHeld`, one with no seed `NoSeed`, which refuses everyone, and one an
older svrngs made `Older`, in which nobody stands. Each standing key
comes with its person and what holds it (`Member`, u4-1). Its four callers: the
round dials every computer's key standing in a group the node holds — never
a browser's, by `Device::dialled` — by key, through
addresses a caller seeds on the transport or iroh's lookup finds, and offers
each group to its own; the accept loop admits a dialer standing in any group
the node holds, a browser's key as a computer's, and closes the rest; the sync route refuses (403) a dialer not
standing in the group its request names, and a group the node does not hold
in the same words; and `commit` signs only for a key standing in the seed
and the acts the journal holds, under its write lock.
`tests/group_not_mesh.rs` runs a founder, a member it admits, a stranger and
a member of another group in one process. `tests/scale.rs` is an instrument,
not a check: ignored, and run by hand in release, it stands up one group of
any size in one process and prints what an idle round, a write's round, an
asleep member, an append and an act on disk cost (its module docs say how to
read them), and each round's own account: members dialled, reached and
asleep, acts moved, processor and wall time, and each fold of the journal
kept or rebuilt, counted from the debug line each fold traces; that account's
hand count, a four-member round with one member killed mid-round, is not
ignored and runs with the tests. `Node::start_every` gives each of its nodes a round once a day, so
no node's own round runs inside one it times. The round reads the node's `Host` and the
`RingRail` directly: upstream's round read them through the `RingSyncHost`
and `RingSyncJournal` traits, and with one implementor of each here the
traits went (RUST_ARCH 7). Upstream's other answers to who is in a ring —
`RosterSource`, `RingRail::derive_roster` and `default_roster`, which let a
ring's roster be derived from the mesh, `RingRail::roster` and
`roster_origin`, which chose between them and the file, the core's
`RosterOrigin`, and `ring_sync::roster_names` — went once the register had
taken their callers. Compaction and the prune after a peer's seal went in
arch-seal: nothing deletes a line from a journal.

The record over loopback (PLAN §4, U3's inventory, the rail.rs row) is
`rail.rs` and `api.rs`, commonwealth-rails' `rail.rs` and `api.rs` at
`e1a43bcd2`: the append door (`append_act`) and the log (`log_answer`), with
`RailQuery`, `namespace_of` and `journal_of`, served as an `axum::Router`
(`api::router`) by `api::serve`, which refuses any address but loopback
(`check_loopback`). Then it changed: every request's caller is asked the
same (`from_this_computer`), so a caller elsewhere, or one whose address is
unknown, is refused 403 `not_loopback`, naming it. Then it changed
(give-token): loopback is not proof of the person, since a container on a
Mac running podman reaches it, so every record route also asks a program
for a code that the token in `<data dir>/token` (`api::TOKEN_FILE`),
minted once, owner-only and kept across restarts, makes for one
connection once svrngs has proved itself on it (`api::proof`,
`api::ask`), and refuses one without it 401, saying how to ask
(`holds_the_token`). Then it changed ("Never send the key", V1.13.3): the
token itself is refused wherever a program shows it (`as_whom`). Its edits: the doors read the journals from a `RailApi`
where upstream's read `RailsDaemon`; the roster they read is the group's
seed file, since upstream's `RingRail::roster` went in U1, and so the
not-in-roster sentence is the rail's own, where upstream chose it by the
roster's origin; `err` is the one `ring_routes.rs` carries; `serve`
answers the address it bound with the task (`Serving`, which stops the
listener when dropped), where upstream's answered the task alone; `bind`
takes ::1 at 127.0.0.1's port too, served by the same router, so
`<label>.localhost`'s first address, ::1 on a Mac and on Linux, reaches a
lend's origin. The live
lane came over in U3: `LiveBuffer`, bounded per group, which the live route
fills and `GET /v1/rail/live` drains, and `POST /v1/rail/live`; `live.rs`
is the inference daemon's fan-out (`routes_rail_live.rs`, `push_ephemeral`
and `offer_peer`), its walk of the mesh's Online members cut, so its caller
names the peers (`LivePeer`), each dialled by its key. Then it
changed: the push door, which buffered locally and answered `peers: []`,
offers the payload to every computer's key standing in the group but this
node's (`live_peers`, from the register; u4-1 skips a browser's), over the node's `IrohTransport`, held
by `RailApi`, and answers each peer and whether it took it. Then it
changed (onair-live): the live route keeps the key that dialled in and its
person's first key with each payload (`Live`), from the register row the
standing check hands back (`standing_asker`), and the drain answers them
with it. The sync
doors and `attest` stay behind, and with them the other routes beside them
in upstream's `api.rs`. Then it changed: the append door's
attestation branch went with `attest`, and `GuestAttestation` from the
core in core-0. An append's `on_behalf_of` is the
person an app names when it serves someone else — whom the member door
verified (DESIGN §3, "The person's own programs are the trust boundary") — signed by this
computer, and refused (`not_a_name`, `not_in_group`) unless it parses as a
person standing in the group; upstream dropped a bare one.
The register stands where the roster stood: `journal_of` asks
`RingRail::standing` before a journal is opened, refusing a group this
computer does not hold (`not_held`, under `unlent`, 404) and one held with
no seed (`no_seed`, under `fault`, 500); the door's own fold refuses a
computer that does not stand (`not_in_roster`, under `closed`, in DESIGN
§1's words), each the record's finer word in `refused`
(`rail::refused`, by the contract's `RecordWord`); and the log answers the
people standing after its one read (`people_json`: each key, its person
and the person's first key), where upstream's answered the roster. `GET /v1/rail/people` is new:
the same people, through the same gate (`standing_of`), so an app needs no
second source for who is in its group or a key to seal to (DESIGN §3).

The member door (PLAN §4, U3's inventory) starts from `declared.rs`,
commonwealth-media's `declared.rs` at `e1a43bcd2` (:51-77, 164-247): a
lender's credential for its own service, a header value in a 0600 file
under a 0700 dir, the file named by its header, never logged. Its house
store (`house_dir_under`, `read_house_in`, `write_viewer_in`) and rails'
data-dir helpers stay behind with their two tests, and with `dir_under` the
`PathBuf` import.
Then it changed: a hardening that fails fails the write, where upstream
ignored it and reported a secret readable by others as stored; the file is
created 0600; and that a credential is set is traced at debug, since the door
reads the store on every request.
`declared::write_secret` also persists the command's identity: a private parent,
fresh exclusive random partial born 0600, fsync, then rename. `secret_dir` creates
directories privately and removes group/other rights without broadening existing
owner rights. Node startup and the command's claim use it before other files.

The door is `door.rs`, new code holding upstream's rules (PLAN §4, U3's
inventory, its identity and forward_stream rows), merged into the members'
protocol's router beside sync and live. `/lend/<lend>/<path>` reaches the
lend's port on 127.0.0.1 as `/<path>`, one hyper HTTP/1 connection per
request, both bodies streamed and neither buffered. It strips the hop-by-hop
headers both ways, every client header under `x-svrngs-` and every one the
lend's secret names (compared as `rewrite_head` compared,
`iroh_identity_forward.rs:297-328`), then sets `x-svrngs-person` — the
dialer's name in the first group held that they stand in — and
`x-svrngs-key`, that person's first key there (`Member::person_key`,
bash-devices), then the secret; every other header,
`Range`, `If-Range` and `Content-Range` among them, passes untouched. A
response header holding the secret is dropped. It refuses, by name, a
request off the stream, a dialer standing in no group held, a path with a
`..` segment or an encoded `.` or `/` (`route_by_prefix`'s guard), a lend
not declared, a path the lend refuses, and a newcomer past the lend's
limit; each answer it makes in a lend's place, the lend's origin's and the
room's too, carries `x-svrngs-refused` and the body's `kind`, one of the
app contract's `Kind` (`door::refuse`), and a service's own
`x-svrngs-refused` is dropped (mnp-1). The contract's version,
`x-svrngs-contract`, goes on every request it carries and on its own
answers at a lend's origin, a refusal or a call the contract names
(`door::paged`), and a service's own is dropped; the loopback API says it
on each route the contract names (`api::contracted`), never on svrngs's own.
The lender uses one declaration (`door::bound::Target`) for opening a
stream and diagnosing an unanswered request. A device uses its peer key
for both. Only programs have a port that the target probes at startup
or when listing lends. A device's local pipe never proves program identity.
Each connection to a lent program's port is asked whose program answers it
(LEND_OWNER §3): `Net::service` gives the connection's two ends,
`Net::owner` the account at its far end (`uid::owner` off the runtime; the
test wire's `Wire::owns` per port), and `door::bound`, the one decider,
carries it when that is the account the lend recorded (`Lend::owner`, kept
by `svrngs share` and the home page from `share::owner_at`), records the one
read for a lend from before owners, and else holds it: 502 `away` in
`door::held_words`, and `Offered::held` on its lender's list
(`door::answering`). Raw TCP and UDP ask it of the live declaration.
Who is let in is `door/limit.rs` (u3-6), a pure decision with the
time an argument, in `fair_share_cap`'s shape counted in people: a person is
counted on a lend while a request of theirs is in flight or within
`limit::WINDOW` (30 s) of one, a viewer whose path ends at a private,
link-local or unique-local address is guessed home and not counted, and a
newcomer past the limit is refused 503 with the reason and `using`. Under
a key a lend lists, each computer holding a pass it signed is counted
while an answer of theirs is open, against the key's own limit
(`Key::at_once`), and kept after, with when it last asked, so the lender's
row on the home page says how many computers used it and how long ago,
never which (`Counts::used`, home.rs `lent`). A
person let in is told the lend's declared upload over the people counted,
in `x-svrngs-declared-share-bps` on the request and on its answer, none
when the lend declares no upload; each verdict is traced at info with the
path iroh reports (`iroh::Via::observe`: the selected path's address,
whether it is relayed, RTT and bytes). A lend is `lend.rs`: its
declaration, `<data dir>/lends/<lend>.json` (the port, an opaque kind, how
many people may use it at once, the refused paths and the declared upload,
`upload_bps`, if any; unknown fields refused, and a kind or limit absent
too), read per request, so a running
node sees a lend come and go; its secret is `declared.rs`'s store under
`<data dir>/secrets/lends/<lend>/`. `lend::declare` and `lend::withdraw`
are the one writer of both, which `svrngs share` calls. `GET /lends` on the
members' protocol answers a dialer standing in a group held here what this
computer lends (`lend::Offered`: name, kind, limit, upload) read from the
declarations at each ask, and how many people use each now: `door::Using`,
a task owning `limit::Counts` and the clock, told by messages, the answer's
body holding a use until it ends. A lender using their own lend keeps
`<data dir>/mine/<lend>.json` beside the declaration (`lend::keep_mine`,
under the lend's lock; read by `lend::mine` alone), and `door/mine.rs`
meets it at each request by Eudoxia's rules: `lend::Held::of` the limit,
a lock or one place, `lend::facing` how a request meets it, and
`lend::cut`, in `past_grace`, the sweeps' fact that cuts a lock's other
uses after `WINDOW`; `lenders_own` reads the lender's person by the group
the request came through; `Offered` carries it as `mine`, and `holds` in the lender's own
list.

A lend may also open to keys its lender trusts (DESIGN §3, "A lend opens
only to who its lender listed"): the declaration's `keys`, each a
`lend::Key { key, name, longest, since }`, made only by `lend::trust` inside
the lend's locked change, which stamps the revision that change takes, and
not written when empty. Its `longest` is `origin::OWN_PASS_FOR`, the pass a
member's computer signs, set by `lend::trust` and never typed. `svrngs trust
<lend> <key> --name <words>` adds one, `svrngs unshare <lend> --key <key or
name>` takes it away, and `svrngs share <port>` with no `--group` lends a
page to no one yet, until a group is added or a key trusted (a lend already
made keeps its groups, cli.rs `answer`). How a request was let in is one closed set chosen
once in `lend_for`, `door::Opened { ByGroup(Asker), ByKey(Vouched) }`: on the
pass holders' protocol `listed` finds the entry whose key signed the pass,
and that entry alone judges it, never falling through to a group;
`vouched_by` checks the pass through `authority::resolve` and states the
facts to Eudoxia's `lend::vouch` (the pass's app and end, the entry's
longest, and whether a group held here removed the signer or the holder,
`removed_anywhere`), nothing of what the request asks. `carry_vouched`
carries it as nobody, any method and path a member's may: without the
lend's secret, never to a path its `keeps:` hold back or svrngs's sign-in,
the service told only `x-svrngs-vouched`, `x-svrngs-ask`
and `x-svrngs-label`. The use is watched as `Watched::Vouched` from
admission to its end, before the service's head as after it, held to that
exact entry, to removal and to the pass's end; every watch ticks on each
whole `udp::SWEEP` of the clock (`interval_at`), so taking a key away cuts
all its uses in one pass, and another key's go on.

A library lends to a group it is not in by a borrow link (`borrow.rs`;
docs/guide/borrow.md): `borrow::lend_to` draws a link as any is drawn
(`invite::draw`) and lists the key its secret derives (`Token::key`) on
the one lend with `lend::trust`, under the group's name. The link is
`svrngs://borrow/<token>?lend=&from=&to=`, the lend's label and the two
names the librarian typed (`borrow::said`), so the member's computer asks
nobody what it is for. `svrngs trust <lend> --name <group> --from
<library>` and the home page's `POST /lent` `{"borrow": …}` make one; a stop
is `unshare --key` or the row's Stop lending, and New link is a stop and a
fresh link. A key may carry `at_once`, the computers it may use the lend
from at once, absent unless the librarian sets it, counted by `door/limit.rs`
while an answer is open. A member's computer keeps a pasted link whole at
`<data>/borrowed/<label>` (`borrow::keep`, 0600), in no group's record and
handed to no app: `svrngs borrow <link>` and the home page's `POST /join`
both keep it, `GET /join` lists what is kept, and `POST /join` `{"remove":
<label>}` (Remove on its row) takes the link and its stopped mark off
(`borrow::remove`), telling the library nothing. `origin::Serving::Borrowed`
is read after this computer's own lend and, unless the link is marked
stopped, before a lender in a group held here; `reach` signs the pass with the link's key, this computer the holder,
for `BORROWED_PASS_FOR`, a minute short of the `longest` the library sets,
and carries it on `Alpn::Lend` through `Net::send`, one connection to the
library. The library's door judges it as any listed key's. A refusal kind
`pass` (no such key listed) marks the link stopped
(`borrowed/stopped-<key>`), and the library is not dialled for it again;
`unvouched` (a listed key's pass refused, most often a clock) marks nothing.
No route, listener or ALPN is added.

A phone borrows from the group's page (`web/page/borrow.js`): a pasted link
is read by the core's one reader (`svrngs_core::borrow::Link`, through the
wasm `borrow_of`) and kept in the page's `seal` store under
`borrow <group> <label>`, the link sealed, never in a group's row. Open signs
one pass with the link's key (`borrow_key`) for the open, a minute short of
`borrow::LINK_PASS_FOR`, to a holder whose bytes the lend's worker dials as
(hand.js `holderOf`, raw), since the library's door refuses a holder's link
for a listed key. The worker reaches the library at the relays the link
carries; one that admits only its groups' keys refuses the phone, an open
one such as svrngs's takes it.

A lend may be a port, not a page (give-udp, give-tcp): its declaration's
`"raw": "udp"` or `"raw": "tcp"` makes its source `lend::Source::Raw`, and
it travels on a protocol of its own, `Alpn::Port` (`svrngs-core`'s
`alpn.rs`, dispatched in `node.rs`'s accept), never through the door's
HTTP. `door/udp.rs` holds both halves of the UDP door and what the TCP one
shares: the member's computer opens one connection for one lend
(`udp::carried`), and the lender's `serve` lets each use in by the same
standing and limit (`admitted`) and asks the dialer's standing again every
sweep, 1 s, closing the connection once they no longer stand (give-cut).
Each flow is a socket of its own on 127.0.0.1:0, connected to the lent
port, closed after `IDLE` idle; its packets cross as QUIC datagrams, one
larger than a datagram cut into a frame of flow, number, index and count
(`framed`) and made whole on the far side (`take`), a packet with a
fragment lost lost whole: each sweep, 1 s, drops one waiting past
`WHOLE_WITHIN` and says so at `door=debug` (`sweep`). `door/tcp.rs` carries each TCP connection on a
QUIC bi-stream of its own on that connection (`tcp::carried`), a side's
close its stream's finish. Play (`play.rs`, give-play) is the member's
half on a person's own computer: one owner on the room's model, binding
`127.0.0.1:<room::port_of(label)>` for each lend whose Play is on, kept in
`<data dir>/play.json`, while this computer's person and the lender stand
in a group held here together, read every 5 s; `/v1/play` turns it, for
the home page's Play and Stop. A lend at an address binds nothing: its
owner tells the lends' origins what it has on, as it last looked
(`Played`), and `origin.rs`'s `lent` asks `play::shown` of a request that
shows neither a session nor the token, which lets in a program of this
account (`play::ours`, the socket's owner read by `Sessions::whose`), its
`Authorization` taken off.

Sign in with svrngs (SIGN_IN_WITH_SVRNGS §5, §6; DESIGN §3, "The room",
call 6): `crates/svrngs-core/src/token.rs` makes an app's claims from the
door's identity headers, one `token::Subject` that the one-time code holds
too — `sub` the person's key, `preferred_username` their
account, `name` their name, `groups` `["member"]` or `["guest"]`, with
`iss`, `aud`, `exp` and `iat`, and no `email` — their JSON, the
`{"alg":"ES256","typ":"JWT","kid":…}` header and the base64url signing
input, pure and `no_std`. `crates/svrngs-node/src/oidc.rs` keeps one ES256
key per lender's computer at `<data dir>/oidc/key.pk8`, 0600 through
`declared::write_secret`, signs that input through `ring`, and answers the
JWKS from the same key pair: the key a client verifies is the key that
signed. `oidc/provider.rs` answers discovery, the keys, the token and
userinfo on the record API's listener, its one-time codes kept in this run's
memory and bound to the person, the client, the redirect, the PKCE challenge
(S256's alone, its `S256Challenge`, so no method is checked twice) and the
nonce, its codes and tokens held to the door's clock (`door::unix_now`) and
none minted, redeemed, issued or verified while that cannot be read; `oidc/front.rs` and `door::lend_for` answer the authorize
path on the lend's own origin, after the asker is known and never carried to
the service, accepting the app's redirect on its own address or on the
lend's own origin (the browser's `X-Forwarded-Host`/`-Proto`). What the
redirect leaves after that origin is a `door::LendPath`, the one parse the
door's rewrite of a service's own `Location` reads too: the service's hosts
are `door::OWN_HOSTS` (`localhost`, `127.0.0.1`, `[::1]`), and a rest a
browser would read as another host's (`//`, `\`) or holding a control byte
is refused, so the `Location` built from it is a header by construction. The
door asks a lend's service at the service's own `Host` but tells it the
browser's origin in those two headers (`door::tell_origin`), displacing any a
client typed, so a proxy-trusting app builds its pages on the lend's origin.
The key is never in the record and never synced; a token is on
no wire but the app's. The sign-in hook a lender's program once answered is
gone, and no program per app stands beside a lend: the well-known table's
one `helper` row went with the app it named (`oidc-retire`), and a kind is
a port or its lender's word, never a program to run.
Turning it on is the lender's: the home page's `/lent` (its `POST` with
`to: sign-in`) makes a client id and secret with `oidc::client`, checks
them against `lend::client_alphabet` (`[A-Za-z0-9-._~]` only), and keeps
them in the lend's declaration at 0600 through `lend::declare`; the answer
names the one issuer string and the deviations once, and `GET /lent` says
only that the lend signs people in. `svrngs share --sign-in-with-svrngs`
does the same for scripts. A lend declares its own password or this, never
both.

A lend may ask (sup-2; DESIGN §3, "What an app gets"): `asks` in its
declaration, its lender's words, set by `svrngs share --ask`, carried in
`lend::Offered.asks` on every list and never read. `door/choices.rs` holds
what its door keeps and decides: each person's `Choice { said: Yes | Stop,
at }` per app at `<data dir>/choices/<lend>.json` (`lend::choices_path`),
written through `Choices`, one task, read on each request for a lend that
asks; `judge`, the one check in `lend_for` before the path check, carries a
lend asking nobody and its own pages, and refuses `unasked` or `stopped`.
`POST /choices/<lend>` on the members' protocol takes the dialler's person's
`{app, said}`; with a pass, on either protocol, only `{said: "stop"}` (the
type `Stopping`). `GET /choices/<lend>` answers the dialler's own. Every
choice and count of who uses a lend is keyed by
`door::PersonKey`, which only the door makes, from the register's person
key, so a person's devices are one person to each. `lend::withdraw` removes them with the lend.

The home page (`home.rs`, sup-2), `http://svrngs.localhost:<api port>/`, is
routed by its `Host` (`api::to_a_lend`) beside the lends' origins and
served only at its exact host and port: a read only from its own origin, a
typed address or a navigation, a write only from its own origin with its
exact `Origin` (`only_itself`), and only to a browser showing its session
or a program showing the token, every answer `default-src 'self';
frame-ancestors 'none'`. `door/usage.rs`
keeps shared HTTP request counts, errors, and streamed body bytes by lend
in `<data dir>/usage.sqlite`, through one writer thread, counted from each
ask's one event (`door/feed.rs`), made as the door begins to carry it and
again as it ends. `feed.rs` also sends each event to whoever listens at
`GET /v1/activity` (the token's routes, refused to a page): a line of JSON
as an ask begins and as it ends, for asks of this computer's lends
(`door.rs` `forward`, and `asked_by` for a refusal given before carrying)
and its asks of others' (`origin.rs` `carried`), from memory only, a slow
listener told how many it missed. `GET /lent` reads
that local snapshot for the owner's lend rows; a failed read is reported
as unavailable rather than zero. `session.rs` holds this computer's opens and
sessions for the home page and every lend's origin alike: `POST /v1/open`
behind the token (`svrngs open`), the home page's `/to`, and `/svrngs-open`
whose bootstrap redeems a one-use code by own-origin POST, only from a
connection whose far end is a socket of the account svrngs runs as
(`Sessions::ours`, read before the code is spent), and imports a
nonextractable HMAC key into that exact origin/port's IndexedDB. Cookies no
longer authorize. `home/session.js`, `session-worker.js` and `session-client.js`
prove each request's host/port, method, path/query, write intent, boot epoch and
nonce; home writes also bind the body digest before effects. The worker checks
the browser's actual client, or a navigation's referrer where WebKit shows no
client or `Origin` (`browserAuthority`), and a proved fetch mints a path-bound
one-use WebSocket open. A proved request's same-origin redirect keeps the
onward request for that proof, once, by the method the redirect leaves
(`session::Onwards`). The separate read credential (`/svrngs-as/<cap>/`, stripped in
`origin.rs`) grants reach as its named app, never signing a reply. Programs
must explicitly accept `x-svrngs-append: <kind>` to authorize response entries;
the token alone does not. Upgrading a cookie-only browser requires a new open.
It serves `home/index.html`, its root `home/home.js`, the
modules it imports, `home/page/` at `/page/`, `home/ui/` at `/ui/` and
`web/vendor/` at `/vendor/`, from one table (`served`), and
`home/look.css`, the record API's `/v1/groups`, `/v1/lends` and
`/v1/rail/people` from the same routers, and `/choices`, kept by this
computer's door for its own lends and dialled to the lender's otherwise
(`origin::dialled`). A lend's page stops itself at its origin, `POST
/svrngs-reads/<label>/svrngs-stop`, carried the same way with the pass its
origin signs. `/svrngs-reads` gives each asked lend's `asks` and its `ask`
address there.

Native short-invitation publication (`publication.rs`) is routed under that
same home-page guard, at `/publication` and `/publication/close`. A receipt
beside the group's journal is kept atomically owner-only by
`declared::write_secret`; its pending/open/closing/closed lifecycle survives
restarts. Resolver I/O uses the shared `http::builder` outside the invitation
sequencer, with no redirect or automatic retry. `RingRail::current_invite`
rechecks the issuer's current invitation before a response is accepted or
a close supersedes it. The resolver mutation protocol and executable
fake-resolver proof are recorded in
svrn-docs `rings/demo/runs/onboarding/2026-11-04-native/README.md`; the hosted adapter and
the home page's controls remain queued in `docs/ONBOARDING.md`.

`Node::lends` asks every other computer's key standing in a group held, at once, and
answers each lend with whose it is and where this computer reaches it, its
origin here (`origin.rs`); a computer that does not answer is named, and
nothing is kept between asks.
`GET /people/lends` (`node::PEOPLE_LENDS_ROUTE`, u4-5) answers a member the
same of the groups it stands in, this computer's own lends (`door::offered`)
among them and the asker's computer not asked, each lend with its lender's
key (`node::Lending`), so a phone dials each lender itself (DESIGN §3, call 4).
An app on this computer asks the same of one group on the record API,
`GET /v1/lends?namespace=` (`surface.rs`, u5-1, new code), through the one
body (`node::Asking::lent`), with no asker left out; beside it `GET
/v1/groups` answers each group held, its name from the seed the command
keeps (the `SeedText` the redeem routes read), this computer's person
from the register, and which files no member gave, by their writer
(`waiting`, `synced.rs`); and `POST /v1/sign?app=` (onair-sign) has this
computer's key sign an app's bytes, the bytes and their checking
svrngs-core's (`app.rs`, `App`); and `PUT /v1/blob?group=&keep=` and
`GET /v1/blob/<hash>?group=` (onair-blob, `blob.rs`, a module of
`folder.rs`) put an app's bytes in the folders' iroh-blobs store and get
them from it or, verified, from a computer of the group holding them,
each hash held on every computer only until `keep` seconds after its put:
a getter first asks the group's other computers on the members' protocol
(`GET /internal/ring/blob/<hash>`) who holds it and for how long yet, and
the provider's one rule (`Folders::serves`) serves a dialer a hash a
synced folder or an app placed in a group it stands in. One fetch guard
owns each scope and hash. A group waits for its prior fetch to finish
tagging. Playback skips duplicate background work and releases its
claim even when the task is cancelled.

Incoming synced-folder operations and shelf writes resolve beneath an opened
`cap_std::fs::Dir` (`folder::confined::Root`), including metadata and deletes;
symlink parents cannot escape that authority. Blob installation streams into an
exclusive random partial, checks length, flushes/fsyncs, rechecks expected local
metadata and renames relative to the root. Failure is not recorded as a completed
export (`synced.rs`). This is separate from the group's pure `SyncPath` parse.

Removal as the command asks it (`removal.rs`, U7):
`POST /v1/removals` commits svrngs-core's `Removal` and `POST
/v1/handovers` its `HandOnTo`, each answering an `Outcome` the command
words; each written wakes the round (`AskRound::wake`), so every
computer of the group holds it now, and a cut is told to the computers it
cut once, with the signer's acts before it and the hand-ons each lacks,
until each one's digest covers it (`removal::tell`, `ring_routes::told_with`, #211). `POST
/v1/leaves` commits `Leave`, the person's own `Remove` of each of their
keys, as `svrngs leave` and the home page's "Leave this group" ask it;
from then on this computer stands in the group for nobody, and its round
tells the leave to each computer its copy says stands until each answers
(`ring_sync.rs` `leave_told`, #190). A dialer the
keeper cut is served, on the members' protocol, only svrngs's refusal
`removed` (`door::gone`, chosen in `node.rs`'s accept by
`removed_anywhere`), and a pass it signed is refused the same; `/v1/groups`
says `removed` for this computer, `null` when its register cannot be read,
and the home page and the group's page word it. All are merged
into `api::router` before its loopback check, and the node writes the address it serves on to `<data dir>/api`
(`api::API_FILE`) at each start. Each lend carries the upload its lender
declares (`lend::Offered`'s `upload_bps`, required on read, `null` when
none). At a lend's origin on this computer (`origin.rs`), `GET
/svrngs-reads` (`surface::READS_PATH`, mnp-2) answers that lend's pages
the lends of each kind its lender declared it reads, in the groups its
lender and this computer stand in, through the same body: each one's kind,
name, lender's person and origin here, and whose computer did not answer,
no key (`surface::reads`). A refused path covers what is under it
at a segment boundary, as upstream's `covers`, compared percent-decoded,
case-blind and with repeated slashes as one. `tests/door/` runs a lender
and a member through it, with upstream's `picky_origin` and Range origin
forked as fixtures. `tests/canaries.rs` stands up Sam's computer and Alex's
in one group, in one process with no relay, and runs each canary of DESIGN
§5 under Node against their loopback record APIs; `scripts/check.sh` runs it
as its own step, and a canary that cannot start fails.
The room (`room.rs`, u6-1, new code in the shape of upstream's LAN door
and `advertised_base`, PLAN §4, U6's inventory) is the running node's.
`room.rs` is the room as a person turns it, pure: each lend on with the
network it was turned on at (`room::On`), a turn of them
(`room::Turn::made`), and whether each is served, `room::serves`: at
`<private address>:<room::port_of(label)>` only on the network it was
turned on at, else `Elsewhere`, `Unread` or `NoAddress`; `Taken` when the
bind fails; each in a person's words, `Served::said`, the one wording the
page and the command show. Its edges are modules of their own:
`room/kept.rs`, `<data dir>/room.json`, by key and name with each one's
network (one that cannot be read answers `/v1/room` 500 with why, serving
nothing, until a turn writes it over; none there is an empty room);
`room/owner.rs`, the one task that owns the room (`owner::spawn`, told by
messages), reading the network every 5 s and at each turn while anything
is on, and binding each lend's listener by its label alone, its router
the origin's body (`origin::reach`, as this computer's person) behind
`from_this_network`, whose predicate is `network::guess`, dropped when the
decision changes or the node stops; and `room/route.rs`, `/v1/room`
(`route::router`, in the record's routes and the home page's), where the
home page's button, in each lend's line below its group's things, and
`svrngs room` open a lend to this WiFi or close it ("Open it to this
WiFi", for every lend, any app on a port), which
translates and decides nothing: a name to the lends of it offered now or
on already, the network read now to a lend turned on there, the owner's
answer to JSON or a refusal in its words. `src/room_tests.rs` plants the
picker's interface lists, the networks and a caller off the network;
`tests/room.rs` runs Sam's canary through Alex's room from this host's
private address, with Sam away and back, and on another network;
`crates/svrngs/tests/share.rs` runs `svrngs room` against svrngs running,
then the bare command again over the same data, the room open as it
starts.

Where this computer is, and on which network, is `network.rs`, beside
the room and the door: `network::HardwareAddress`, six bytes parsed from
what each platform prints and said padded; `network::Network`, a router's;
`network::here`, the one read of the world, netdev's default-route
interface and the router's hardware address from configd's state on
macOS, `scutil`, since a program not let find devices on the network is
shown no ARP table there, or from `/proc/net/arp` on Linux
(`network::hardware_in`, pure), with `network::Unread` saying why not,
and this computer's address for the devices beside it, `network::pick`'s,
over the interface's addresses and the outward route's (`network::route`,
a UDP socket connected, nothing sent): the route's when private and
listed, else the one private one, else none; `network::now`, the same off
the async runtime. `network::guess` is a caller's address home or away,
for the door's count and the room's listeners. `src/network_tests.rs`
plants configd's state, Linux's ARP table and a hardware address's
spellings.

Whose a socket on this computer is, is `uid.rs` (svrn-docs LEND_OWNER §2):
`uid::owner`, for a connection named by its two ends (`uid::Conn`) and
the end asked about (`uid::Side`), the account holding that socket, or a
UDP flow's, read at each ask and never kept. On Linux, any account's:
`/proc/net/tcp`, `tcp6`, `udp` and `udp6`'s uid column, only sockets whose
addresses are the end's, none or two accounts `Owner::Unjudged`. On a Mac,
this account's alone, by libproc: this uid's pids, each one's files, each
socket's `socket_fdinfo`; found, `Owner::Uid` of this account, else
`Owner::NotMine`. A Mac shows a program signed as svrngs is no other
account's sockets, neither in the table nor in a `netstat` it runs. A TCP
end is looked for again until `uid::ACCEPT_WITHIN` (100 ms), since a
connection is in no process's files until its listener accepts it.
Elsewhere `Owner::NoReader`. `uid::mine` is this process's own uid.
`kernel`, the libproc calls, is svrngs's one `unsafe` (DESIGN §5).
`src/uid_tests.rs` reads a captured `/proc/net` table, captured
`socket_fdinfo` and `proc_bsdinfo` records, and this computer's own
sockets, a late accept among them.

**`crates/svrngs-db`**: an app's database in a group, beside the record and
never in it (PLAN §1, "Persistence for carried apps"). `build.rs` builds
cr-sqlite from its source, the submodule `vendor/cr-sqlite`, into one object
whose one global symbol is `shim.c`'s, checked by `nm`, for the release's
four targets and the Linux gate's; SQLite, as rusqlite
bundles it, calls that shim as it starts (`SQLITE_EXTRA_INIT`,
`.cargo/config.toml`), so cr-sqlite is on every connection and no Rust calls
it (`tests/crsqlite.rs`). `src/lib.rs` is a computer's copy: `States`
opens one file per group and app under `<data dir>/state/`, from the
`schema.sql` that runs as the person asking, and makes its tables
cr-sqlite's, refusing out loud where cr-sqlite's functions are missing
(`Refused::Unbuilt`). `Db::read` runs a page's SQL under SQLite's
authorizer (`page_rule`, the one decider of what SQL may do) and a progress
handler that stops it at `QUERY_MOST`, each installed once at open and told
the statement at hand by a `Gate`, and refuses a statement that writes in
words that name the write form. `Db::write` takes that form, a list of ops
each naming its row by key, made statements in `form.rs` from the names
`pragma_table_info` gives, every value bound, and runs them as one
transaction (`tests/db.rs`). The node owns it, one `States` on its `Host`,
and serves it at each carried app's origin, `svrngs/sql`
(`svrngs-node/src/carried.rs`): a POST's read or write, a write as this
computer's person alone and never as an app that reads others' lends, whose
verdict the door hands it, and a GET's subscription, the read again each time
the database changes. A read is said `syncing` while another computer of the
group stands, since no copy syncs yet. Change sets, their signing and their sync are not
built yet. Its
tests came first. `tests/w1/` holds the
reference model every copy of a database is checked against (`reference.rs`,
the join of every admissible change set); the model copy, cr-sqlite's
merge as Fly's fork does it (`replica.rs`), behind the trait the database's
own copies will meet; and a seeded simulator of deliveries (`sim.rs`). The
gate runs 1,000 of its seeds, and `seeds::soak`, ignored, runs as many as
it is given.

The service a lend's program runs in is `job.rs` (svrn-docs
KEEP_SHARING_ON_RESTART §2). On Linux `job::of` names a holder by
its `/proc/<pid>/cgroup` when it lies in a service of this account's user
manager (`lend::Answer::Job`, with its `Description`), and `job::now`
reads a unit through `/usr/bin/systemctl --user show`: refused when
transient, without a file under `~/.config` or not running, else the grant
(`job::Keep`, a hash of those files) and its subtree's cgroup ids, the
inodes under `/sys/fs/cgroup`. `Net::job` reads it off the runtime, kept
for the cgroup that took the door's connection. `share::kept` makes the
grant at a Linux approval. On macOS `job/mac.rs` reads the exact keeper
label named by the share and hashes the registered plist. `door::bound`
witnesses the agent's current lineage on explicit Share and at renewal;
legacy Approve on Mac grants only the current listener.

`plan.rs` folds the current app and door observations, chosen terms, share
revision, and job or publication reports without reading the host. It reuses
an observed service or shares just the listener that's running. `plan/run.rs`
asks the packaged keeper to handle explicit `svrngs run`, without
publishing access, naming the folders this computer syncs
(`folder::synced`), which the keeper keeps nothing in. On explicit Share it replays the review and witnesses a
service's listeners and connection taker again before publishing its grant with
the audience and limit through the same locked mutation
as other declaration edits. The revision advances before the declaration is
changed, so a failed write can spend a revision without publishing access.
`locks/<lend>.rev` survives withdrawal and is outside `lend::all`.
`plan/words.rs` renders the review and reports. The preview token binds the
target, how it runs, terms and revision; the terminal uses this fold
(svrn-docs `KEEP_IT_RUNNING_RELEASE.md` §3).

**`crates/svrngs-kx`**: the phone page's key exchange (DESIGN §5), one file.
`provider` is ring's rustls provider with `X25519MLKEM768` put first: the
group's X25519 half is ring's, its ML-KEM-768 half RustCrypto's `ml-kem`, in
Rust alone so it builds for wasm32, laid out on the wire as rustls lays out
its own. Both halves draw ring's randomness; what is drawn and the ML-KEM
secrets are wiped when dropped. A peer's share it refuses is traced
(`refused`). `web/` takes the crate by path, as it takes svrngs-core, and
the node links it only in its tests: `tests/interop.rs` holds it to rustls's
aws-lc group, which a computer offers, in memory, and svrngs-node's
`tests/hybrid_kx.rs` over QUIC.

**`crates/svrngs-contract`**: the app contract's names in Rust, made by
`cargo xtask contract` from `contract/svrngs.yaml` (`src/generated.rs`), the
one home of every header, route, refusal word and rule an app relies on
(svrn-docs `INTERFACE.md` §15). A leaf, serde alone and no I/O. Its
`loopback!` macro requires each active loopback operation exactly once
in `api.rs`. The document supplies the verb and path. The node groups
handlers by state and audience. The home page reuses the people and
shared routes behind its own checks. The node still owns
the layers around those handlers, with proof before a token is shown. The node
re-exports its names under the node's own (`door::KEY_HEADER`,
`surface::READS_PATH`), refuses by its `Kind`, each word at its one
status (`door::refuse`), tells its version (`CONTRACT`,
`door::told`), serves the document (`DOCUMENT`, at `/v1/contract`), and
answers in its structs, one for each object schema, whose field names the
compiler holds a handler to and whose fields' types are the handler's own,
an `allOf`'s `$ref` a field flattened (`Lent`'s `lend`, a lend as its
lender's computer listed it);
and `crates/svrngs-node/src/home/contract.js`, made
beside it, gives the same names to the home page, the phone's page and its
lend worker, whose own refusals take the same shape and statuses
(`web/lend.js` `say`, by `STATUS`), and a JSDoc typedef of each of the
document's schemas, which the home page's types of its answers are
(`home/question.js`, `home/page/group.js`).

**`crates/svrngs`**: the command (DESIGN §5), the one crate with a binary.
`refusal.rs` is why it stops, in a person's words, and each stop's exit code
(`Refusal`, `Refused`, `Unjudged`), as the node's `update/refusal.rs` is
`update`'s (`UpdateError`); both, and `help.txt`, are held by the
interface's record (`scripts/interface_check.py`, docs/CHECKS.md).
`identity.rs` is the device key, commonwealth-transport's `identity.rs`
:1-126 at `e1a43bcd2`, its join proof and dial-info signing left behind, its
`node_pubkey` answering hex until svrngs-core's `actor_of`, the one hex
spelling of a key, took its callers; then changed: a key file that cannot be read,
and a fresh key that cannot be written, refuse naming the file, where
upstream fell back to a key nobody keeps, and the file is `identity`, a word
a person may read. `link.rs`, now svrngs-core's, is mesh-join-vocab's https guest link
(`deep_link.rs:228-300`) and its `sovereign://join/` form (`:421-436`),
made one short base64url `Token` (u2-8): a `Format` byte, the issuer's key,
16 secret bytes the link's signing key is derived from, and the issuer's
relay only from a computer without address lookup. It is printed as the
client's link, `svrngs://join/<token>`, and as `<origin>#<token>` beside
it for a group that keeps a page origin; `Link::parse` reads either or the
bare token. u4-2 moved it whole, with its tests, into svrngs-core
(`svrngs_core::link`), so a browser's page parses a link with the command's
body: there the issuer's key is the ed25519 key iroh's `PublicKey` checks and
its relay the `Url` iroh's `RelayUrl` parses. What the core cannot do stays
here in `issuer.rs`: `mint` draws a fresh token's secret, and `key` and `addr`
name the issuer as iroh dials it. `group.rs` is new: a group's `Seed` — its
name, the founder's name and key, 16 random bytes — whose BLAKE3 hash is
the group's id and so its directory; `seed.json` holds it beside the
record, and `Seed::roster` writes the register's seed, `roster.json`, the
founder's key bound to the founder's name; `answered` believes a
seed an issuer answers only when it hashes to the group named. u4-5 moved
the `Seed`, its id, its text and `answered` into svrngs-core
(`svrngs_core::seed`), so a browser's page believes an issuer's answer with
the command's body; `group.rs` keeps drawing a seed's salt (`group::draw`)
and keeping it on disk, and re-exports the rest; start-group moved it
into the node (`crates/svrngs-node/src/group.rs`), with `cli::keep_group`
as `Host::keep_group`, so a running svrngs makes a group for the home page,
and the command re-exports it as `svrngs::group`. `cli.rs` is new, in the shape of
commonwealth-rails' `cli.rs` and `main.rs`: verbs parsed by hand (`svrngs`,
`new <name> [--as] [--origin]`, `join <link> [--as]`, `link <group>
[--origin]`, `share <port> [--name] [--program] [--limit] [--refuse]...
[--upload]`,
`unshare <name>`, `room <name>...`); one svrngs per
data dir (`$SVRNGS_DIR`, else `~/.svrngs`), held by a lock on
`<dir>/lock`; `new` and `link` append an `Invite` through the group's door
that lapses in a day and print the link; `join` asks a link's issuer what
it is for and redeems it there (`svrngs_node::redeem`), writes the group's
seed only once let in, and the origin only of an https link, syncs once from the issuer (`Host::sync_with`) and prints "You're in
<group>", or, where the data dir's lock is held, asks the svrngs running
there to join at `/v1/joins` (`svrngs_node::join`) and leaves, as `room`
asks, and `new` asks it to make the group at `/v1/new`
(`svrngs_node::group::NEW_ROUTE`), its `--origin` checked by the command
first; each verb then runs the node until Ctrl-C, serving the record
on `127.0.0.1` at a free port (`cli::API`), which the bare command prints,
with what the people of its groups lend (`Node::lends`): "Sam's <name>"
and an address on this computer. `share.rs` is `svrn publish`'s
`resolve_target` and `svrn mesh media offer`'s `probe_origin` at
`e1a43bcd2`, then changed (u3-5): `share <port>` takes a port alone
(a `host:port` is refused naming the step that works: a port here for
a container, svrngs on another computer), probes it, names its kind from `src/programs/` (data, so the infra holds
no app's noun; each row may say how the kind signs a person in, `Signs`:
with accounts its lender makes, or from the door's `x-svrngs-user`, and
then no password is asked; or the paths every lend of it keeps back,
`kept_of`, added to `--refuse`'s; or the headers the door takes off a
request to it, `dropped_of(kind, terms)`, the table's read by
`door::lend_for` as each request is and a group's own copied by `lend_of`
into the lend's `drops`; a row with `-` for its port is a kind
known by `--program` alone, as llama-server is) or `--program`, its name from
`--name` or the program's, its limit from `--limit` or none, its upload from `--upload` in Mbit/s or none (u3-6),
and decides the lend in `lend_of`, which touches
nothing; `cli` reads the password from a prompt, never argv, declares the
lend through `svrngs_node::lend::declare`, and runs the node unless the
data dir's lock is held, when it says svrngs is running already and
leaves. `unshare <name>` withdraws one. `room <name>...` asks
`/v1/room` of svrngs running here to turn the lends named on, as `remove`
asks, or of the one it starts when none runs, and says who can open them
and where each is served or why not. What a verb prints is a
closed `Said`, and refusals a closed `Refusal`, both in a person's words,
exit 1 for a refusal and 3 for a precondition absent. `tests/new.rs` runs
one node in process; `tests/join_by_link.rs`, U2's bar, runs Sam and six
others; `tests/share.rs` runs Sam lending to Alex in process, and the
program itself for `share` with svrngs running and not.

**`web/`**: the page a group's link opens on a phone, `<origin>#<token>`
(DESIGN §3, "Joining"; U4): the crate `svrngs-web`, wasm only, in a
workspace of its own with upstream's measured pins (iroh =1.0.2,
wasm-bindgen =0.2.128, wasm-bindgen-futures =0.4.78, js-sys =0.3.105) and
lock, and the static shell beside it — `index.html`, its root `app.js`
and the flows it composes in `page/`, drawn with the home page's `ui/` and
the vendored Preact and htm (DESIGN §5, "The pages draw one way"),
`store.js`, `sw.js`, and for a lend's own origin `open.html`, `open.js`,
`lend.js`, `shim.js`.
Forked from commonwealth-ai's `sovereign/apps/ring-runtime` at `e1a43bcd2`
with `kernel-types` replaced by svrngs-core, then changed (u4-3, u4-4,
u4-5). `src/lib.rs` binds a browser endpoint with the person's key, 32
bytes, parses the token with svrngs-core's `Token::decode`, and dials by
key — through the relay the token carries, else by the resolver iroh's N0
preset adds in a browser — every layer traced to the page's `__trace` as it
happens: `connect` dials the link's issuer on the members' protocol,
`connect_to_join` the issuer on the redeem protocol, and `endpoint`'s
`dial` a lender by its key (DESIGN §3, call 4). The dialled computer's `fetch` is HTTP over
one bi-stream per request by hyper's HTTP/1 client (`src/http.rs`, u4-4), its
body a `ReadableStream` either way. Both of the page's endpoints, the one it
binds and a direct path's data endpoint, are handed svrngs-kx's provider, and
each dial says the key exchange group it settled on (`LAYER tls/kx`, read by
the node's `dial.rs` `kx_group`, compiled here). `src/join.rs` (u4-5) signs and believes
with svrngs-core's bodies, as `svrngs join` does: `ask`, `believe` (the seed
hashing to the group, `seed::answered`) and `redemption`, naming a browser.
`store.js` (u4-5) is the page's store: IndexedDB `svrngs` v2, a
non-extractable AES-GCM key under `seal`, and under `groups` each group
joined — its name, the person's, the link's token, and the person's key
sealed with the group's id as additional data (call 1). The page reads the
fragment as the token (`page/enter.js`): a link joined by, or the page alone, is in; a new
link is asked of its issuer, and a group kept already is in; else it asks the
person's name once, redeems, keeps the group, and lists `GET /people/lends`
as the bare command prints it ("Sam's shelf"); it keeps the layers on the
console at debug and says only DESIGN §1's words. `sw.js` caches the shell
and serves no lend: this origin holds the key. A lend opens at an origin of
its own (u5-2; DESIGN §7): `<label>.<the page's host>`. The page signs a
pass (`pass`, svrngs-core's `Pass`) to a fresh key for that lend and the
lends it reads, and opens the lend's `open.html` with the pass, the key,
the lends, the relay (`relay_of`, never the token) and itself in the
fragment; `open.js` keeps them in that origin's store (`store.js`
`changePass`), registers `lend.js` over the lend's address and hands it the
pass in memory. A fresh pass preserves the latest pending entries, and the
tip only for the same holder. The worker checks that the pass and tip it
signed against are still current in the transaction that queues the line.
The group page signs version approvals against the tip in its own
transaction. Every writer edits the current record. A delivery removes
only a matching ID the peer reports counted, leaving newer choices and
pending entries alone. The phone returns `Written` from the submitted
line, with `counted` for older callers. IndexedDB versions 3 (group)
and 2 (lend) keep the previous stores intact and bar earlier writers
that overwrite a whole snapshot. Older tabs must reload the new code.
The lend worker's registration URL includes the lend store version.
When an update fails, the page hands the pass to a previous worker
only if it can still write this version of the store.

Before state is installed, `open.js` asks the group
origin's `sign.html` whether this browser's group page issued the open: the
signer adopts the open's approver from its seal and the page's
`__Host-svrngs-<label>` cookie, or finds the one it adopted
(`authority.js`, `sign.js`); the private key separately proves the named
holder. `lend.js`, a module, is the runtime: it serves every
request at the lend's address, and at the address of a lend the pass also
names, by `fetch` over a dial to the lender's door, `/lend/<label>/<path>`,
on the pass holders' protocol (`holder_endpoint`, `dial_lend`), the pass
on every request; keeps each lend's cookies in a jar of its own (the
dial's `fetch` hands `Set-Cookie` over as `x-svrngs-set-cookies`, since a
page's `Response` drops it); reads a redirect to a path under the lend;
asks for another pass through the page when the door refuses one; and puts
`shim.js` in each lent page, which gives the page its lend's cookies,
carries `WebSocket` to the worker (`socket`, the door switching a raw
stream) and starts an app's own service worker in a realm of its own, a
dedicated worker the worker hands that page's subresource fetches alone
(`home/session.js` `realmKept`), never beside the pass; every page, frame
and worker comes from the lend, with the shim in it. At `/svrngs-reads` (mnp-2,
`told`) it tells its pages the lends they read from what the page handed —
each one's kind, name and lender, the people whose computer did not
answer, and an address under `/svrngs-reads/<label>/` of this origin to
ask it at, never the pass or its key; a navigation to such an address is
sent to the group's page at `#open=<label>&at=<path>`, which signs that
lend's pass and opens its `open.html?back=<path>` in its own place, so
Back skips it (`opening`). A lend that asks is told with its lender's
words, `asks`, and `ask`, `<this origin>/svrngs-ask?lend=<label>&app=<this
lend>`, a computer's shape (sup-3); navigated with `&back=<path>`, it
sends the page to the group's page at `#ask=<lend>&app=<label>&at=<path>`
(`asking`, through `onward`, as `opening` goes). There the page asks "Let
Sam's night use Ana's taste?" around the lender's words; Yes posts
`{app, said: "yes"}` to the lender's door, `POST /choices/<label>`, on a
dial from `endpoint` as the person; yes or not, it opens the app again at
the path. Its "What apps use", when opened, asks each lender that asks
`GET /choices/<label>` and gives each yes a Stop. A page stops its own
app, `POST /svrngs-reads/<label>/svrngs-stop`, which the worker sends to
that lend's door with the pass, `{said: "stop"}` (`stopping`). The page
host is told to send `frame-ancestors 'none'` (`web/vercel.json`), which
a `<meta>` policy cannot, and the tests' server sends `vercel.json`'s
headers (`web/tests/page.mjs`). Its sole exception is `sign.html`, a separate
page with no app code: `sign.js` takes the app's label from its parent's
origin, keeps that app's approver in its own store, and calls `approve_line`
on only a grant the open issued while it is live, signing with a key it
can't export. `authority::maySign` first checks the actual same-origin
browser Client, refusing navigation-driven writes. The worker serializes
appends and receives exact-entry approval through the page's shim and hidden
signer frame; stable approval storage avoids two ids for one entry across
refreshed opens. The frame URL derives from the app's own host, never
handoff data. With no pass in memory and
none it can read, it sends a navigation to `open.html?for=<label>`, which
reads the pass and hands it over again. Its look is the home page's
`look.css`, which `build-web.sh` copies beside it as it copies
`question.js`, `ui/` and `vendor/`, each module stamped with the build's
version, and the worker's shell listed from what it copied. The shell's paths are relative, and
the CSP admits a relay on 127.0.0.1. `scripts/build-web.sh` (upstream's
`build-ring-runtime.sh`) builds it into `target/web/site` with Homebrew's
LLVM on a Mac, and `--lint` holds it to rustfmt and clippy for wasm32.
`crates/svrngs-node/tests/browser/` is its test: iroh's relay server and a
node on 127.0.0.1 (`harness.rs`), an `Admit` written directly and a joined
group held in the page's store, and `web/tests/drive.mjs` serving the built
page and driving Playwright 1.59.1's headless Chromium (`web/package.json`,
`web/tests/page.mjs`); without Playwright or its browsers it fails naming
the install command. `crates/svrngs/tests/join_page.rs`, with
`web/tests/join.mjs`, is joining's: a link `svrngs new --origin` printed,
opened, a name typed, Sam's journal read for the one `Admit`, every
storage the page writes scanned for the key's bytes, and the first lend
opened at its own origin, `svrngs new` deciding that itself for a page on
`localhost` (u5-2). The runtime's test, `web/tests/runtime.mjs` in the
browser binary, plays and seeks an H.264 film ffmpeg makes at its lend's
origin, stops the worker through Chromium's DevTools protocol, and reads a
second computer's lend, which the first reads, at its origin.
`web/tests/ask.mjs` is the phone's ask (sup-3): a lent page asking, the
group's page's Yes, "What apps use" and its Stop, the page's own stop,
the group's page framed by the lent page, and the page's pass and holder
key handed to the test, which posts a yes with them at the lender's door.

**`resolver/`**: the short-invitation resolver, a Node Fetch-API handler without
a public deployment or listener. `handler.mjs` verifies the host's existing
domain-separated Ed25519 signature, samples the attributed EFF wordlist and
uses one concrete Upstash REST transport. `store.mjs` owns the generation pin,
atomic reservation/commit/close lifecycle and shared request/capacity limits.
Redis holds TTL-bound capabilities, each sealed under a key of its phrase
and the hosting's pepper, and permanent digest-bound reservations found by
an index of the same two, never a phrase, a group record or a shared file. The hosting adapter must provide a trusted
IP; missing configuration and every provider refusal return unavailable with
retry guidance. `web/tests/resolver.integration.test.mjs` owns a local Unix-socket
Redis child and plants errors around every write. Isolated signature/ingress and
provider-error contracts live in `web/tests/resolver-contracts.test.mjs`; the
hosting adapter's isolated checks are `resolver/adapter.test.mjs`. The Node
catalog runs those without services in the quick tier and keeps actual Redis
checks in page integration (`docs/CHECKS.md`). `resolver/README.md` names the
native/arrival HTTP contract.

**`apps/expenses/`**: the Expenses fold (`expenses.js`) and its tests, from E0,
the bot at tag `e0-bot`. Its reducer (`init`, `reduce`) folds the acts
`actsOf` reads from the record's log, `by` the person an app wrote for, else
the person whose computer wrote it. `canary.mjs` is the Expenses canary of
DESIGN §5: apps on two computers write, a correction voids, and both copies
fold to the same balances, the ones the acts say, or it names both and what
each says. Its chat handlers went with the bot and are at that tag.

**`apps/web-conformance/`**: the conformance canary (DESIGN §5; u5-2), a
Node service with no dependency (`serve.mjs`), one route per thing a
self-hosted app leans on, and the checks its page runs (`checks.js`).
`crates/svrngs-node/tests/conformance.rs` lends two of it and opens both
from a computer and from a phone, each at an address of its own (DESIGN
§7), through `web/tests/conformance.mjs`, and keeps each route's verdict in
`target/conformance/`, which `scripts/check.sh` prints. Given the lender's
key, `serve.mjs` keeps accounts and a token each.

**`apps/jellyfin/`**: whatever knows Jellyfin's API (DESIGN §3, "Lent apps",
call 3): its `nouns.txt`, the program the retired sign-in hook ran (`mw/`,
its README), kept until `oidc-retire` removes it, and the drivers of its
measured runs (`check/`, `folders/`).
**`apps/holyarrs/`**: setup instructions and the request-to-play scene's
app-specific helpers. `check/services.mjs` owns a scratch pod with stock
HolyArrs, a real torrent seed and downloader, and `check/fixture.mjs`'s
metadata, release-search and tracker fixtures. `check/scene.mjs` drives the
request, approval, Movie Night search, Jellyfin playback and access removal.
`crates/svrngs/tests/scenes/holyarrs.rs` supplies isolated svrngs participants,
the existing scratch Jellyfin and the credential scan, on computers and through
the phone's hosted page in WebKit. `check/plants.py` requires each broken scene
to fail at its named bar. Account advice alone ships in
`crates/svrngs-node/src/programs/holyarrs.txt`; the run-of-show is
svrn-docs `rings/demo/holyarrs.md`.
**`apps/club/`**: the lending club, a library's one model opened to whole
rings by their keys. `server.mjs` is the allocator in front of the model,
keying each key's slots, allowance and line by `x-svrngs-vouched` and
refusing a request without it; `backend.mjs` is the fixture model its tests
start, hold, feed and end. It links no svrngs crate. `tests/door/club/`
runs the proof's bars C1–C4 through the door (`club::scene`, on the
fixture) and against llama-server (`club::model`, ignored), recorded in
svrn-docs `rings/demo/runs/lending-club/`.
**`apps/tap/`**: only Tap's `nouns.txt`. Tap is a canary PLAN §4 plans,
after U3, and is not built: nothing runs it (#196).
**`apps/give/`**: Give (DESIGN §3, "Give"), which svrngs's node keeps
(`crates/svrngs-node/src/custody`). `fold/` is who keeps each app, from
give's acts in the record's order, and `plan`, what a computer that keeps
does about it; the node links it, and `build.sh` builds it to
`page/vendor/fold.js`, both held to `fold/cases.json`. `page/` is Give's
page and its shelf, `cards.json`, brought into a group's folder from the
home page's shelf; `cards/` its two cards. Its acceptance scenarios and
scenes are svrngs's (`crates/svrngs/tests/acceptance/give*.rs`,
`crates/svrngs/tests/scenes/give*.rs`).
**`apps/svrngs-keeper/`**: a card kept running on this computer, the local
runtime svrngs's node keeps programs from images by, as a package of its own
(svrn-docs `HOSTING_AND_GIVE_BOUNDARY.md`); it links no svrngs crate and no
Give (`tests/surface.rs`). `src/card.rs` reads a
card once, each refusal naming its field; its privately constructed
`ContainerPath` rejects mount option/source delimiters and path traversal.
`src/runtime.rs` starts, checks, snapshots, restores and stops one on Podman's
command line (`src/podman.rs`, `src/machine.rs` for a Mac's machine), with
explicit `--mount type=volume` and a `--` before the image, so a target cannot
become a host mount; `src/check.rs` is an author's check of a card. `src/systemd.rs` writes
and drives a user unit, and asks for linger: commonwealth-ai host-kit's
`service.rs` and its tests at `8ed8d99b0`, forked with only its tests' path
changed, under upstream's stock rustfmt and one clippy allowance
(`src/lib.rs`). A native card (`x-svrngs.native`, refused by the runtime)
renders to `svrngs-keeper-<name>.service` in `src/unit.rs`. There is no
`svrngs-keeper` command now: svrngs keeps a person's programs itself, by
Keeper's one controller (`src/keep.rs`, its plan; `keep/control.rs`, its
loop; `keep/systemd.rs` and `keep/launchd.rs`, the service managers at its
edge, `src/launchctl.rs` how launchd is asked), which the node drives
(`crates/svrngs-node/src/keep.rs`) and tells only what its seam asks: who
answers on a port (`keep/os.rs` `Answers`) and on a Mac its account and
labels (`keep/launchd.rs` `Mac`); the node's `keep/mine.rs` is Run, Start,
Stop, Remove and rules as its person's intent. On a Mac a program of images is a launch
agent running `podman run` attached, its container in Podman's machine
(`keep/render.rs` `images_agent`); with no machine running, or an Intel
build and the machine's Rosetta off, it waits and says why and the fix. `src/kept.rs` reads where an earlier Keeper
kept a card, its rules and its unit's seal, and the slice what is kept
runs in; the node's `keep/adopt.rs` takes each such card into the controller's intent
as svrngs starts, a native unit as it runs, a program of images moved off
Keeper's own unit once, and then removes Keeper's files of it.
`crates/svrngs-node/src/custody.rs` keeps a group's apps on this computer
as its Give fold names it for them, by Give's one plan
(`apps/give/fold/src/plan.rs`); `custody/run.rs` does each step, each
app a program of the controller (`give-<app>`), its acts said in the
record, its door lent in process once healthy; `custody/cards.rs` reads
the card a start names from the group's folder, as this computer's
person said yes to it. Nothing runs until its person lends from this
computer (`custody/lending` in the data dir).
`src/given.rs` checks the command a person gives before anything is
written; nothing reads how a program was started, so the person gives the
command and folder. `scripts/lean_check.py` guards against direct process
signaling (svrn-docs `KEEP_IT_RUNNING_RELEASE.md` N1). Whether a kept
program alone answers on its port is one decision, `job.rs` `alone`, over
the kernel's sockets as `uid.rs` reads them (sock_diag on Linux, libproc on
a Mac): every socket made in the unit's cgroups, or held below the launch
agent; a Mac's program of images is held by gvproxy, its one branch
(the node's `keep/mine.rs` `answers`, which Keeper's executors ask). Keep's witness and a lend's grant both ask it. The
node verifies its own and the app's login registrations in `job/mac.rs`,
which reads `launchctl print` for both, a failed read never taken as no
agent.

Demos and their recorded runs are not here: they live in svrn-docs
`rings/demo/`, and `/demo/` is ignored. Nor are the work loop's queues:
they live in svrn-docs `rings/ralph/next/<queue>/`, each a `queue.toml`, a
`STATE.md` of rows and a `PROMPT.addendum.md` the driver renders over
`rings/ralph/PROMPT.base.md`. The driver is commonwealth-ai's
`scripts/ralph.py`, process tooling svrngs never links. `/ralph/` is ignored
here, so a loop's plans are never committed to this repository.

**`scripts/`**: `check.sh` is the definition of done; `lean_check.py` keeps the
repository standalone and within budget; `vocab_check.py` keeps every app's
nouns (`apps/<app>/nouns.txt`) out of infra code; `trust_check.py` holds every
page's policy and every listener to `trust_floor.txt`, their one home, and
the floor to a reason for each change; `ports.py` lists the fork's pairs;
`principles_check.py` keeps `docs/principles/` pinned; `advisories.py` checks
both Rust lockfiles against a fresh RustSec database through cargo-deny, missing
tools reported never-ran. `deny.toml` contains four maintenance-only exceptions
due for review by 2026-12-01; vulnerability and unsoundness findings remain
fatal. Pinned, yanked `iroh-blobs 0.103.0` remains a warning, not a fixed finding.
`build-web.sh` builds
and lints the page (`web/`).

**`xtask/`**: the developer's commands, in Rust so they need no installed
tool: `cargo xtask build`, `test` (check.sh `--touched`), `check`
(check.sh), `fmt`, `lint` (check.sh's `lint` and `clippy` steps, by
name), `comments`, the gate's comment length, and `contract`, which makes
the app contract's Rust and JavaScript from `contract/svrngs.yaml`
(`contract.rs`; `--check`, the gate's `contract` step). `cargo dev` runs this
checkout's svrngs over `~/.svrngs-dev`, its launchd names taking the
`SVRNGS_TEST_LABELS` prefix `dev-` as a test's computers do (job.rs
`label`), and builds and restarts it when a file it is built from
changes, which it finds by `git ls-files` and modification times
(`watch.rs`). `cargo xtask dev --mine` points the login svrngs at this
build instead (`dev.rs`).

**`docs/diagrams/`**: the three pictures `docs/OVERVIEW.md` shows, drawn by
`src/build.mjs` from scenes as data over one kit of shapes (`src/kit.mjs`);
no check runs it, and oxlint lints it with every other script.
