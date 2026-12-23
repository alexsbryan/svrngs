# Check the contract at its smallest real boundary

The default edit loop runs the actual decision/formatting code with explicit
inputs. Start a browser, native process, relay or service only when that mechanism
is part of the claim. A fixture supplies observations or inputs; it does not
reimplement authorization. Fast presentation tests are not signing/I/O evidence.

## Commands and ownership

| Check | Command | Required mechanism |
|---|---|---|
| One UI contract | `node --test web/tests/creator-consent.test.mjs` | Node, actual shared formatter |
| All isolated Node laws | `node web/tests/run.mjs unit` | Node; source files, crypto and bounded shell/Git checks; no browser, native build or service |
| Node resource/browser integration | `node web/tests/run.mjs integration` | Actual Redis/Lua persistence, expiry and restart; actual WebKit/CSS application |
| Seek judgment calibration | `cargo test -p svrngs-node --test seek_judgment` | Actual pure Rust instrument, explicit recorded measurements; no browser/host sampling |
| One real creator workflow | `cargo test -p svrngs --test scenes creator -- --test-threads=1` | Native publication/signing/version routes and computer/phone browsers |
| That the shipped binary reaches svrngs's relay | `cargo test -p svrngs --test internet` (check.sh `internet`) | `relay.svrnme.sh` on the internet, the shipped `svrngs` as built; could-not-judge when it does not answer iroh alone |
| That a browser decodes a lent film | `cargo test --test browser playback:: && cargo test --test conformance seeks_back_to_back:: && cargo test -p svrngs --test scenes night_played::` (check.sh `playback`) | Actual Chromium and WebKit media decoders, and Jellyfin's player on the night scene's TV through a lend's worker; the one place a test waits on playback |
| That a film's bytes arrive over the relay after its WebRTC channel closes | `cargo test --quiet --workspace --test browser -- --skip playback::` (check.sh `browser`) | Chromium and WebKit: selected WebRTC path, observed channel close, lender trace switching to the relay, and exact range and digest. Time is logged, with a hang guard on the fetch. |
| That a seek waits behind only bounded lookahead, and never behind an unread answer | `cargo test -p svrngs-node --test relay_tiers a_seek_over_the_share` (check.sh `tests`) | Over a rate-limited relay, one unread stream fills its QUIC credit (`dial::QUEUED`) and takes no more, while another stream writes at once. Through the real door, two lookaheads start and stay unread, and the seek is answered beside them, before their gated tails. Both the ordinary page dial and the data endpoint use this check. |
| First group, first lend, update and keep using both | `sh crates/svrngs/tests/upgrade/gate.sh` (check.sh `upgrade`) | Fresh profiles on this build; then the previous tagged release updates to this build while a friend stays on the old one. Real home pages in Chromium and WebKit as Desktop Safari (journey.rs `in_both_engines!`), a prior-release Magnets database in Chromium, two computers at a local relay, signed download, simulated login service; also retains the V1.13.3 CLI-to-Keeper migration |
| Run, Keep it running, Share and Linux renewal | `keeper e2e` in `scripts/check.sh` | `svrngs-gate` (rebuild from `scripts/gate/Containerfile`), each case in a private systemd user manager with the cgroup's controllers handed on: two real WebKit scenes, a real systemd restart/cgroup test, and two listeners in systemd scopes; what svrngs keeps, its rules among it, is judged by the acceptance suite (`crates/svrngs/tests/acceptance`). Each exact selection must pass once. |
| What each computer of the acceptance suite stands on | `gate image` in `scripts/check.sh` | `svrngs-gate`, one private systemd user manager as `keeper e2e`'s (scripts/gate/README.md, "A computer in the gate"): a program past its MemoryMax killed, `Result=oom-kill` in the unit and its `UNIT_RESULT` from `journalctl --user`; a unit's CPUWeight, CPUQuota, IOWeight, MemoryMax and OOMScoreAdjust read back from the kernel; the stand-in kept as a unit, its arguments at `/started`, its stop by SIGTERM its own exit 0 with `saved` written; the stand-in run from the shared image store with no pull, the same; the gate's `loginctl` holding linger. |
| Keep and Give as a person meets them (the acceptance suite, each scenario by its catalog id) | `acceptance` in `scripts/check.sh` (`crates/svrngs/tests/acceptance/gate.sh`) | `svrngs-gate`: each scenario's computers a private systemd user manager, D-Bus, cgroup (its controllers handed on), home and boot of their own (its id new at each boot, named to svrngs by `SVRNGS_TEST_BOOT`, uid.rs), svrngs running in each as its login keeps it, and Give where a scenario turns it on: Allow your groups to run apps on this computer and its person's yes to Give's shelf, the node keeping what its group gives it (a release's computer runs that release's Give beside it until it is updated); scenarios drive only `svrngs`, the home page's routes, Give's page's `svrngs/acts` and the group, and read only what a person sees and `systemctl --user show`, `ss --cgroup` and `podman ps` say. Give's 60 s RETRY and EARLY are waited out on the wall, each wait an event under the hang guard; a scenario refuses a folder to the node's writes, or holds a command of the podman a release's Give runs (computer.rs `unwritable`, `give_faults`); K-UP-01, 03, 05 and 07 start on the last release's svrngs, Give and Keeper, made by `last-release.sh last`, `last give` and `last keeper`, after `upgrade`. A scenario needing what the image or step lacks says never-ran with what; off Linux the step is could-not-judge, nothing built (the Mac's launchd tier is not built). A behaviour today's code gets wrong is a known failure. The touched tier runs none. |
| Another account, ::1 off, curl and Node, a real model's embeddings and the club on it; the last release's pacman packages updated to this build's | `linux host` in `scripts/check.sh` | `svrngs-gate`: a uid of the gate user's range in /etc/subuid (`unshare --map-auto`), a network namespace of the test's own, curl and Node on `PATH`, llama-server and its model; podman, which boots an archlinux container by systemd (install.rs `an_arch_computer_on_the_last_release_s_packages_updates_to_this_one`, tests/arch-update.sh), reaching Arch's mirrors and the release's download. Each named test must pass once; one whose model is missing is never-ran. |
| A new container behind a Mac's Podman forwarder, held | `podman forwarder` in `scripts/check.sh` | A Mac with Podman's machine running, and busybox, which Podman pulls; could-not-judge on Linux and on a Mac with no machine running. The named test must pass once. |
| A program of images kept on a Mac by its agent, in Podman's machine | `mac images` in `scripts/check.sh` | As `podman forwarder`: a Mac with Podman's machine running and busybox; its launch agent has a label of its own and a scratch folder, and is removed as it ends. The named test must pass once. |
| What v1.18.0's Keeper kept on a Mac, carried by this build | `mac upgrade` in `scripts/check.sh` | A Mac; v1.18.0's `svrngs-keeper`, made by `crates/svrngs/tests/scenes/last-release.sh v1.18.0 keeper`, keeps a program running, one stopped and one failing as launch agents in its person's own launchd, under names of the run's own, from a scratch home; could-not-judge on Linux. The named test must pass once. |
| That a borrowed lend carries a real model's chat | `cargo test -p svrngs-node --test door borrow::chat` (check.sh `tests`) and `cargo test -p svrngs --test scenes borrow::` (check.sh `scenes`) | llama-server and Qwen2.5-0.5B-Instruct Q4_K_M, found by `crates/svrngs-node/tests/common/model.rs` alone; each asserts what the door carried (a status, events counted, a stop), never the model's words; never-ran without them, and the check fails |
| That an app reads live activity from a real node | `cargo test -p svrngs-node --test lend_origin a_programs_client_streams_the_real_activity_feed` (check.sh `tests`) | Two nodes on one in-process wire, real loopback APIs, the copied `apps/client/svrngs.mjs` in a Node process, and a lent HTTP service. The program receives an ask's began and ended lines with one ID, status and body bytes, then a held lend's `using` refusal before the service is asked again. Dropping the client's response body made this test fail before the restored client passed. |
| This build in one group with v1.13.3 and with v1.17.1 | `mixed releases` in `scripts/check.sh` | Each release's own test binary, made by `crates/svrngs/tests/scenes/last-release.sh <tag>`; never-ran without it, and the check fails |
| That this build and the releases before it read each other's lends and open them | `sh crates/svrngs/tests/canonical/gate.sh`, on demand before a release; never in `scripts/check.sh` | Each release's own test binary and page, built from its tag (`last-release.sh`, `canonical/page.sh`), the group v1.13.3 made (`canonical/v1.13.3/`), up to three computers at a relay on 127.0.0.1, Node for the stand-ins and each page reader; no browser ("The canonical group gate", below) |
| What each ignored test is run by, and every crate built | `python3 scripts/reach.py` (check.sh `reach`) | The tree's files and check.sh's steps alone |
| That a release's commit passed the whole check on both systems | `python3 scripts/verdicts.py judge <commit>` | The commit's notes under `refs/notes/checks*`, which each whole run of check.sh writes |
| The home page before and after a change: what a person reads and handles, and what assistive technology is given | `SCALE=house node web/tests/ui-diff/compare.mjs <before ref> <after ref \| worktree> [out dir]` (or `SCALE=large`; not a step of check.sh) | Playwright's Chromium, each tree's home page served as files on one synthetic fixture (`harness.mjs`), every route answered by it. Writes the pictures side by side (`index.html`), `summary.md` and `summary.json` under `target/ui-diff/<scale>`; `summary.json` lists each view whose controls with no name or under 24 px grew. Exits 0 whatever the counts; nonzero only when a side cannot be drawn, its route words unread included |
| A pull request's report: each tier's verdicts, the line budget on both sides, what needs the operator's yes, the home page before and after | `python3 scripts/pr_report.py --base <sha> --head <sha> [--tier fast\|touched\|whole=<dir>]... [--lean-base <file>] [--lean-head <file>] [--renders <ui-diff out dir>]... [--earlier whole=<sha>:<conclusion>:<url>]` (CI's; not a step of check.sh; its laws in `script laws`) | Each tier's `runs.tsv` and `exit`, `scripts/lean_check.py`'s output on each tree, compare.mjs's out dirs, and `git diff <base>...<head>`. A tier with no `runs.tsv` is never-ran, one not given is said not run on this push, with how `--earlier` says it last ended; which files hold a policy or a listener is `scripts/trust_check.py`'s. Exits 0 whatever it reports; 2 on bad arguments |
| Every deterministic test a change reaches | `scripts/check.sh --touched` (or `--touched --files <path>...`) | The cheap steps, clippy, and each test `docs/seams.tsv` does not call fragile; no browser, scene, relay or service |
| Complete regression gate | `scripts/check.sh` | Every tier, before shipping |

### What the whole check needs

`scripts/check.sh` is whole only in the gate image, `svrngs-gate`
(`scripts/gate/Containerfile`, run as `scripts/gate/README.md` says): it
holds, pinned, everything the steps reach past this checkout — Rust and
cargo-deny, oasdiff, Node, Playwright's Chromium and WebKit, the wasm tools,
Jellyfin, Redis, podman, a private systemd and journald for `keeper e2e`
and `gate image`, a range in
/etc/subuid for `linux host`, and
llama-server with its model, and OpenSSH's client and GnuPG for the
release's signatures. An install path is tested with only what each target
system ships on `PATH` (`install.rs` `stock`). No test names a path on anyone's computer: a
test finds what it needs on `PATH` or by an environment variable the image
sets. On another computer, a step whose test finds something missing says
never-ran with what was missing and how to get it, and the check exits 1
on it: an absence is never a pass. A step's time short of its limit is
none of these verdicts: it is a row on the scoreboard ("The scoreboard", below), which warns
and never fails.

A step fails when a file git does not ignore is new in the checkout as it
ends (`step` in check.sh): every program a test starts runs in a folder of
its own. A container's conmon, started in `crates/svrngs`, left an empty
`oom` there once the gate had counted an OOM, `gate image`'s (Fedora gate,
2026-12-05).
Steps run at once, so the file is named and may be a neighbour's. A test
starts podman only by `crates/svrngs-node/tests/common/podman.rs` or
`apps/holyarrs/check/podman.mjs`, each in a folder under the temp dir
(`script laws`, test_lean_check.py `Podman`); svrngs's own podman runs in
Keep's folder (svrngs-keeper `Podman::at`, `Podman::local`).

On a Mac it exits 0 when every step a Mac can judge passes. It takes
`.nvmrc`'s Node from nvm when the shell's is another, and says so.
`keeper e2e` and `gate image` judge systemd's units, and `linux host` another account's
sockets and a network namespace, which are Linux's: on a Mac each is said
`could-not-judge`, with that reason, and the gate image judges them. On
Linux outside the gate image each is never-ran. A test only the gate
image can run is `#[ignore]`d with the reason "run by name by
scripts/check.sh: <step>, in the gate image", and that step's line names it.
`podman forwarder` judges gvproxy, which only a Mac's Podman puts in front
of a container: on Linux, the gate image's included, it is
`could-not-judge`, and a Mac with Podman's machine running judges it; on a
Mac with none running it is `could-not-judge` with the fix, `podman
machine start`. Since a release needs every step judged on one system or
the other (`verdicts.py judge`), its Mac's run is one with the machine up.
The model's tests want llama-server on `PATH` and `SVRNGS_CLUB_MODEL`
naming the model: set once for a computer in `.cargo/local.toml`, which
git ignores (`.cargo/config.toml` says how); without them they are
never-ran.

The native Windows x64 [workflow](../.github/workflows/windows-probe.yml)
builds the MSVC binary and runs setup on pushes to `windows`. It checks for
a limited sign-in task, a Start shortcut, a local home address, and an
empty group list. The `svrngs-windows-x64-preview` artifact is an unsigned
test build. Dispatch the workflow without inputs for the full socket,
command, node and browser diagnostics, or with `probe=setup` for setup
alone. `probe=another-account` makes a second standard user and runs
play.rs's two Windows tests as it: its program is refused at a lend's
port, and it binds 127.0.0.1 at no port svrngs holds. No step of the
check runs them: the runner's verdict is read from that run.
The runner checks registration and startup. Sign-in as a standard user,
the browser handoff, and File Explorer require the [desktop release
run](../RELEASES.md#signing-windows). Browser laws exercise page builds
with and without a Windows release, both kinds of invite, and names as
literal data.

`--fast` keeps its static checks and isolated Node laws: the pre-commit hook,
under a minute. A trust floor change staged whole is the commit's own, so
there its trust floor step says could-not-judge, and the commit-msg hook
refuses a message with no `Trust floor:` line (`scripts/trust_check.py` rule 7).
The complete gate also runs Node integration and the apps' tests.
`--touched` is a conservative regression selector, not an excuse to erase
another session's work. Unknown reach still runs the complete tier. Shared
instrument changes are held to all their consumers. The whole gate remains the gate.

### One check a checkout

A run of check.sh, whole, `--touched`, `--fast` or `--steps`, locks
`target/check.lock` before it deletes or starts anything, and holds it
until it ends, however it ends: the lock is the shell's open fd 9
(`scripts/one_check.py take`, `flock`, the same on macOS and Linux), and
each step, its watcher and its sampler run with fd 9 closed, so a program a
step leaves running never keeps it. The steps scripts/schedule.py runs
(`SVRNGS_ONE`) are the run's own and take none. A second run in the same
checkout refuses at once, never waiting: `never-ran  check: another check
is running in this checkout (pid N, since T): wait for it, or run in
another worktree`, and exits 1. On 2026-12-10 two whole runs started 28 s
apart in one worktree: the scenes empty `target/scenes/<name>-<engine>` as
they start, check.sh empties `target/scenes/night_played-*` and Jellyfin's
check its folder, so the second destroyed the first's scenes as they ran.
Another checkout has a lock of its own; the Mac's one heavy run at a time
is still `lockf -k /tmp/svrngs-gate.lock` around it.

The pre-commit hook's `check.sh --fast` takes the same lock, and refuses
the commit while a check holds it, rather than wait: a commit mid-run
changes the files that run is judging. Commit when the run ends, or work in
another worktree. `python3 scripts/one_check.py free` asks the lock without
keeping it: exit 0 when no check runs here, else the refusal.

### A known failure

A behaviour watched wrong and not yet fixed keeps its test, asserting what
is right, run and said, never passed: a Node law as node:test's `todo`
(its failure fails no run, and node prints it under `todo`), a Rust test
`#[ignore]`d with a reason opening "known failure" and its `docs/seams.tsv`
row `ignored`, which `reach` says on every run, run by name with
`--ignored`. The fix's commit drops the mark.

### What the gate reaches

A test nothing runs, and a crate nothing builds, fail unseen: V1.18.0
shipped with ignored tests no step ran and a crate of its own three
changes had broken (e1ce2353). The cheap step `reach`
(`scripts/reach.py`) holds both:

- each `#[ignore]` in a tracked `.rs` file gives a reason opening as a row
  of its `WHY` does, the one closed set of why a test is ignored, and that
  row's rule holds. *Run by name by scripts/check.sh*: a step, or a file a
  step runs, names it, with `--ignored`. *Run on demand by* a script: that
  tracked script names it, with `--ignored`. *A process of its own*: a test of
  its crate starts it by its quoted name. *Beside \`test\`*: a long run
  of what a test the gate runs claims. *An instrument* and *fixture
  generator*: readings and files, no claim. *Known failure*: above. A
  reason that says "by hand" is refused: what needs Linux runs by name in
  a step of the gate image's, and what needs a Mac's Podman in `podman
  forwarder`.
- each `Cargo.toml` and `package.json`, but under `vendor/` or
  `node_modules/`, is a member of the workspace or in a folder a step
  names, in its command or a file it runs, which builds it: `canon's page` (`apps/house-rules/build.sh --check`)
  and `doc bundle` (`apps/doc/bundle/build.sh --check`, the vendored bytes
  held to what the pins build).
  A crate no host can build, such as an ESP32's firmware, is named in
  `ELSEWHERE` in `reach.py`, with why; no other folder is let off. Its
  Cargo.lock holds iroh, iroh-base, iroh-dns, iroh-relay and noq's crates
  (`WIRE`) at the workspace's versions, so a bump of svrngs's iroh names
  each device lock to update.

The touched tier reaches such a step from a file in the folder it builds,
and the tunnel's from svrngs-node, which it builds on.

### Comments

No comment in a tracked Rust file is over 150 characters. The cheap step
`comments` (`cargo xtask comments`, `xtask/src/main.rs`) holds it. A comment
is a run of comment lines of one kind (`//`, `///`, `//!`) with no blank or
code line between, a comment after code on its line, or one `/* */` block;
its length is its text without the markers. A Rust doctest in a doc comment
is code and is not counted; a `text`, `json` or `sh` fence is. An
`SPDX-License-Identifier:` line and a `ported from <source>@<commit>` line
are attribution, not prose: each is its own comment and counts nothing, so
the rule never rewrites what a license scanner or rule 11 reads. What a
comment cannot say in 150 characters, a type, a test or a doc it points to
says. The planted input: a 151-character `//` line at the end of
`crates/svrngs-core/src/sig.rs` fails the step; 150 passes.

### Workflows

Every file in `.github/workflows` parses as YAML. The cheap step
`workflows` (`cargo xtask workflows`, `xtask/src/tasks.rs`) reads each one
with serde_yaml, the reader Cargo.lock already pins for svrngs-keeper, so
it runs wherever cargo does, and names a file that does not parse with its
line and column; a folder with no workflow fails. GitHub fails a workflow
it cannot parse on every push, while every check of a pull request stays
green: windows-probe.yml did so from 89e524d59. The planted input: that
commit's line 410, a plain `run:` scalar holding `'^exit: 0$'`, fails the
step ("mapping values are not allowed in this context at line 410 column
74"); as `run: |` it passes.

### The app contract

In a full `tests` step, `contract_case!` in the node integration harness
records the operation ID and assertion location only after the assertion
passes. Each run gets a fresh directory under `target/`. After the tests
and any isolated rerun, `scripts/contract.py --cases` compares that run
with the verbs under both `paths` and `webhooks` of the generated JSON.
A missing or unknown case, an empty inventory or a duplicate declaration
fails the step. A filtered touched run makes no whole-contract claim.
The plant omits the `source` assertion's receipt while keeping the test.

`contract/svrngs.yaml`, OpenAPI 3.1 written by hand, is the one home of
every name, route, word and limit an app relies on (svrn-docs
`rings/current/INTERFACE.md` §15). The `tests` step holds it two ways
(`crates/svrngs-node/src/surface_list_tests.rs`, reading it with
serde_yaml): its folder calls, limits and refusal words are the code's
(each `AppRoute`, each `Kind`, each limit's const), and the code's
are its; and they are the guide's reference tables (`docs/guide/build.md`,
"The reference", which `svrngs guide` prints), each word with its one
status, each of the database's finer words with the word it is said
with, and the guide's are its. The planted inputs: a word in the
document and not in `Kind`; `/svrngs-to` taken out of the document while
`AppRoute::To` stays; a word in the guide's table and not in the
document; `kept` at 404 in the guide's table; `not-here` said as `closed`
there; the database's reads an hour at 3,601 in the document. Each fails a
test. The headers the door tells a lent service, read from what
`person_headers`, `vouched_told`, `tell_origin` and `tell_share` set
(`crates/svrngs-node/src/door/tests.rs`), are the document's `lentRequest`
headers and the guide's table of them ("What your server gets"), each way,
and each header the document names is in its `HeaderName` list. The planted
inputs: `x-svrngs-group` told a person's ask; `x-svrngs-ask` out of
`HeaderName`; `x-svrngs-app` out of the guide's table. Each path svrngs
answers at an app's origin, the folder calls and a lend page's open,
capability and sign-in paths, is under one prefix the document reserves
(`x-svrngs-reserved`); the planted input: `/svrngs-` out of that list. A
refusal takes no status (`door::refuse`), so a site that passes one does
not compile.

Every answer of a loopback route the document names carries its version
in `x-svrngs-contract`, and svrngs's own routes none (record_api.rs
`each_route_the_contract_names_says_its_version_and_svrngs_own_say_none`,
which asks each `/v1` path in `svrngs_contract::PATHS`). The planted
inputs: the API's layer taken off, and `/v1/contract` answered without
it; every `/v1` route told, and `/v1/removals` answered with it. At a
lend's origin, lend_origin.rs and carried.rs hold the request a service
gets, svrngs's refusals, `svrngs-reads` and a service's own copy taken
off; the planted input, `door::paged` telling nothing and the door
keeping a service's copy, fails all three.

svrngs's two implementations, the computer and the phone's worker, are
held to one set of cases under `contract/recordings/app/<operation>/<slug>/`,
in the one form svrn-docs INTERFACE §8 gives (`state.json`, `message.json`,
`refusal.json` or `answer.json`, `effects.json`, `provenance`). They are
tests: written by hand until a signed tag holds them, and not counted.
lend_origin.rs
`the_contract_s_cases_of_a_service_s_answer_replay_on_a_computer` replays
each of `lentRequest` through a lend on the wire, and
`web/tests/contract-cases.test.mjs` replays the same files over lend.js's
answering functions cut from its text; a case the phone does not answer
there is skipped as "not answered here", never passed. The planted input:
the phone's append refusal put back to `{error}` with no `kind`, which
fails each of the three the phone answers.

The size budget counts neither the document nor a generated file, and
counts what makes one (ruling B, `can-1b38c6ff0615`). Each row of
`GENERATED` in `scripts/lean_check.py` names its generator: a file or
folder here, counted wherever it lives, `xtask/` and `scripts/` included,
or another project's release, `<crate> at <project> <version>`. A row that
names neither is broken. The planted input: `web/lend.js` listed as made
`by hand`, which also took its 1,038 lines out of the count
(`script laws`, test_lean_check.py `Generated`).

What is made from the document is checked in, and the cheap step
`contract` (`cargo xtask contract --check`, `xtask/src/contract.rs`) makes
it again in memory and fails on any difference, naming the file:
`crates/svrngs-contract/src/generated.rs`, the names and refusal words the
node takes and a serde struct of each object schema, and
`crates/svrngs-node/src/home/contract.js`, the same names, each
refusal word's status (`STATUS`), and a JSDoc typedef of each schema,
for the home page and the phone's page and worker, and
`contract/svrngs.json`, the document as JSON, which Node reads with no
YAML parser. `cargo xtask contract` writes them.
The planted input: `REFUSED` edited by hand in `contract.js`. The `types`
step holds the pages to the typedefs: `Visitor`'s `host` renamed in
`contract.js` failed it three times (`node scripts/types.mjs`).

The stand-ins for svrngs are held to the document too, by one reading of
it in `apps/client/standin.mjs`: `says` sends an answer only where the
operation declares its status and the schema there takes it, else a
`fault` naming what broke, and `refused` is the one refusal shape. The
loopback stand-in's proof answers through it, and so does
`apps/preview.mjs`, the stand-in a folder app previews in, whose people
are the document's example of `GET svrngs/acts` and which checks an act
against `writeAct`'s request schema. `apps/preview.contract.test.mjs`
(the `apps` tier) asks it each call in memory. The planted input: the
old preview's `{saved: true}` put back as a write's answer, refused
`fault` for lacking `id`.

A piece the document marks `deprecated: true` carries `x-svrngs-deprecated`,
its `since` and its `migration`, and `cargo xtask contract` refuses a mark
without both, naming the piece; it makes `DEPRECATED` of them. A path whose
every operation is deprecated is not in `PATHS`. Each mark's day and
migration are the guide's "What's going" rows word for word, and the guide
has no other (`crates/svrngs-contract/tests/deprecated.rs`). The planted
inputs: `GET /v1/folders`' migration taken out of the document; a word of
its row in the guide changed. A route marked going answers each use with `Deprecation`,
that day in Unix seconds, and a `Link` to the guide's table, and counts it
in the data directory's `going.json` (api.rs `contracted`, going.rs);
`POST /v1/folders`, svrngs's own beside it, is told nothing (record_api.rs
`a_deprecated_route_says_so_on_each_use_and_is_counted`). The planted
input: the layer telling nothing. The home page's `/going` answers each use
with its migration (tests/home.rs
`the_home_page_says_who_here_uses_what_is_going`), drawn below Security
(`web/tests/pages/home-acts.test.mjs`), and `svrngs check` warns on a
description naming a piece going (check/tests.rs
`a_description_naming_what_is_going_is_warned_of`). The planted inputs: no
row shown; the section drawn with no uses; the warning never said.

### The app contract's releases

Each version of `contract/svrngs.yaml` a release ships is frozen as
`contract/released/<major>.<revision>.yaml`, and never edited (svrn-docs
`rings/current/INTERFACE.md` §15.2, §15.3, §15.5). The cheap step
`contract history` (`scripts/contract.py`) holds five things:

- Every file ever added under `contract/released/` is there, named by its
  number, byte for byte as first added.
- The document says the last released number while it is that document,
  byte for byte, and otherwise the next: one revision past it, or the next
  major. Until 1.0 is released it says `0.<revision>`, and with nothing
  released the step is could-not-judge, since nothing is promised yet.
- Against the last released document before its own number, a break is
  what oasdiff's `breaking` calls an error (it reads webhooks with the
  roles reversed), and what svrngs's own rule finds in oasdiff's `diff`
  (`scripts/contract_rule.py`). oasdiff never looks inside a header's
  value, so the rule does: an enum there, open or closed, only grows, and
  the JSON a header carries, `x-svrngs-append`'s, changes only as an ask
  may, by an optional field. A change there the rule cannot classify is
  could-not-judge, and a release refuses a step neither system could judge:
  teach the rule that case, with its plant.
- Each commit since that release that changes the document says its class
  on a line of its body: `Interface: growth, <what changes, for whom>`, or
  `fix`, or `break`. A break no commit says fails; so does a break whose
  major did not move, and a new major with no break. A change not committed
  yet is could-not-judge until its commit says it.
- Each piece marked `deprecated: true`, anywhere in the document, carries
  `x-svrngs-deprecated` with its `since` and `migration`.

oasdiff 1.43.0 (Apache-2.0, offline) also reads the YAML for the step, as
JSON, so it needs no YAML library. The gate image pins it by its sha256;
elsewhere, `brew install oasdiff`. Without it the step is never-ran, and
the check fails. The size budget counts svrngs's own rule (`RULES` in
lean_check.py, ruling B) and not the step's other tooling.

The planted inputs, each a law in `script laws`
(`scripts/tests/test_contract.py`) over a contract released as 1.0 in a
repository of its own: `released/1.0.yaml` edited, renamed and taken out;
a changed document still saying 1.0; a revision skipped, 1.2; report 3's
four, `x-svrngs-key` made optional, `x-svrngs-person` renamed,
`x-svrngs-refused` dropped from a refusal and a field retyped; a word taken
out of `x-svrngs-refused`'s words and a required field added to an append,
which oasdiff passes; a header's value bounded, which the rule cannot
classify; a removed field whose line says growth; a break said and still
1.1; a new major with no break; a commit with no line; a deprecation mark
with no migration; oasdiff not installed. Each check taken out turned its
law red.

To freeze a version, prepare the release with
`python3 scripts/contract.py --freeze`: it writes the document as its
number when that number follows the last released (1.0 first), and the
release's prepare commit holds what it wrote. `scripts/release.sh build`
refuses a commit whose document is not frozen as its number, so no number
names two documents.

### Times are readings

A test claims that a thing happens, never how soon (the operator,
2026-11-30: a time under load is a warning at most). It waits for it
inside a hang guard, one constant a harness, far past anything load
reaches (`HANG_GUARD`, 120 s, in `crates/svrngs-node/tests/common/timing.rs`;
`HANG_GUARD_MS` in `web/tests/timing.mjs`), or under a product interval
that bounds the claim, by name. How long it took is said in one form,

    TIMING <test> <what> <seconds>s (line <bar>s)[ WARNING over its line]

on stdout and appended to `target/timings/<step>.txt` for a scoreboard to
read across runs; `(line …)` is the product's own bar where it has one,
and over it the line warns and nothing fails. A read a loaded host could
not judge (an awake computer slower than its answer's bound) is read
again, then said could-not-judge through `common/unjudged.rs`, never
failed.

### A fragile test is run again alone

A test `docs/seams.tsv` calls `fragile` crosses a seam a loaded host
makes late or loses, so one failure of it among a whole run's tests is not
yet a verdict (of 17 failed runs of `check.yml` to 2026-12-08, 10 failed
on fragile tests alone, a different few each time). When a step fails, `scripts/again.py`
reads cargo's list of the tests that failed and runs each again, alone and
one at a time, through the step's own command:

| The failed tests | The step |
|---|---|
| each fragile, each passes alone | could-not-judge, each named; the failed run's output kept in `target/again/<step>.log`, and its scenes' logs in `target/again/<step>-scenes/` before the run alone writes over them |
| one fails again | failed |
| one not fragile by seams.tsv, or more than 5 | failed, nothing run again |
| not cargo's list (a Node suite, a limit reached) | failed, nothing run again |

A flake is named on every run it shows in, never passed and never
dropped: its row is the list of what to move to a deterministic path
next (§"Seam migration ledger"). `again.py` adds a row for each test to
`target/scoreboard/flaked.tsv` (the run's start, the step, the test), and
the whole run's verdict note on its commit carries each as a part,
`; flaked <step> <test>`, so it outlives `target/`. `python3
scripts/flakes.py [--since <date>]` tallies every note in every
`refs/notes/checks*` ref, a Fedora's or a gate image's fetched beside the
Mac's: each test, its step, how many runs it flaked in, on which machines,
and the run and commit it was last seen at, most often first. A note
before 2026-12-11 names no test; it says so once, with the steps that
were could-not-judge then. The plants: a fragile test that fails
once then passes, and one that always fails (`scripts/tests/test_again.py`,
and each in `crates/svrngs-node/tests/room.rs` against cargo itself).
Before an acceptance rerun, `again.py` copies `target/acceptance/**/*.log` into
`target/again/first/acceptance/`, preserving the failed run's
computer logs even when the same scenario overwrites them in the rerun.
The plant overwrites a computer log during the rerun and reads its first copy
(`scripts/tests/test_again.py`).

### The group of 25

check.sh's `group of 25` holds a group's core size (svrn-docs
rings/current/RING_OF_25.md §3): 25 real nodes in one process over
loopback, 5 asleep, in release, each workflow a test in
`crates/svrngs-node/tests/scale.rs` run by name. N and the asleep are
constants in `tests/common/ring_of_25.rs`, never read from the
environment, so every run asserts the
same counts; times and bytes are printed as `RING` readings and never
asserted, and the only waits are the product's own. A read that names an
awake computer unanswered, slower than node.rs `ANSWER_WITHIN` (3 s) as
one is now and then on a loaded host, judges nothing of it: it is read
again, three reads at most, and then the claim it stands for is said
could-not-judge (scale.rs `judged_read`), never failed. Unheard, refused
and older are answers, so a read naming them is judged. W3's reads about
the woken computer and W4's about the lender still ask the whole group,
but only that computer's silence leaves their claim unjudged (`reads_about`).
So with a lone
round that reached fewer awake computers than it dialled, a dial past
dial.rs `DIAL_WITHIN` (scale.rs `dials_missed`; each recorded one read
`unreachable` exactly its asleep), and with the browser's home page,
shown again while it draws an awake person "did not answer". Every round is one the
test runs, each computer's own loop stopped, so a count of exchanges is
those rounds, not what a stored act wakes in the product (node.rs
`on_write`). A join with its admitter away right after it (W2) is heard
when the admitter is back: until then every awake round moves no act, and
the admitter's one round on return carries it to all. Its tests cross Q, P
and C (a read's 3 s for each ask): `fragile`, so the touched tier never
runs them. Its counts and one day's readings, to compare a run against,
are in svrn-docs `rings/demo/runs/group-of-25/2026-11-30/README.md`.

A home page on a group of 25 (W6) needs a browser, so it is the `browser`
step's, which runs every test of that target with no list to keep and
builds in debug beside the page and Playwright it already has; the `group
of 25` step names its tests and counts their readings, and its release
build has no browser. `crates/svrngs-node/tests/browser/group_of_25.rs`
stands up the same group, 25 nodes in the test's process at the step's
relay on 127.0.0.1, the last 5 asleep, each computer's own loop stopped;
web/tests/group-of-25.mjs reads the group's page in Chromium. It holds, in
the page's words and counts: one member's door with all 25, the 20 awake
"on now" and the 5 asleep "did not answer", the 5 named in the index's one
line; a 26th computer let in by a link while that page is open, drawn on
once the page is shown again, an act the page reads again on
(ui/view.js `onBack`), beside its interval while visible (`whileShown`);
the joiner's own page, which says computers have not heard of it until
the admitter's one round, then reads again by itself
(group-reading.js `later`) until it draws the 20 awake and itself on and
the 5 off; and the words of the group's page outside its lists' cells the
same at 25 and at 26 people. Its waits are hang guards that say what the
page showed; `fragile` (B, Q, R, P, C).

### The interface's record

A commit that changes what a person types or reads of the command says so
on a line of its message, `Interface: <what changes, for whom>`. The
commit-msg hook refuses one without it, the `interface` step holds every
commit since the last release's tag to it, and `scripts/release.sh publish`
prints the changes and their lines before the passphrase
(`scripts/interface_check.py --page`). History starts at the commit that
made the check: what came before is shown on the page, never broken.

What is held is three files, `HELD` in the script, each narrow enough that
a change to it is a change a person sees:

- `crates/svrngs/src/help.txt`, the verbs and flags `svrngs --help` says,
  which `tests/words.rs` holds the parser to.
- `crates/svrngs/src/refusal.rs`, why the command stops, in a person's
  words, and each stop's exit code.
- `crates/svrngs-node/src/update/refusal.rs`, why `svrngs update` stops,
  and whether that is exit 1 or 3.

cli.rs and update.rs are not held: their refusals moved out so the rest,
hundreds of commits to the parser and the updater, needs no line. So the
record does not see a flag the parser takes and the help never names, a
verb `tests/words.rs`'s list leaves out, what a verb prints when it
succeeds (cli.rs `Said`), refusals in other files (share.rs, the node's
api.rs, `install.sh`), or the node's routes and pages that apps rely on.
Those change with no line.

### The touched tier

`--touched` runs no fragile test. `scripts/touched.py` folds each slow step
that runs named test binaries (browser, keeper e2e, scenes, canaries, playback, internet...) into
`tests`; `touched.py --run` builds the binaries, lists each, and gives libtest
`--exact --skip` for each test whose `docs/seams.tsv` row says `fragile`, the one
decider: a row moved to `deterministic` joins with no second list. A test with
no row runs, as do the doctests; a Node file runs whole, or not at all when a
row of it is fragile. Each skipped test is named in
`target/could-not-judge/<step>.txt` and the step said could-not-judge, never
passed. A step that runs a script in a test binary's own folder (`upgrade`,
`sh crates/svrngs/tests/upgrade/gate.sh`) is reached as that binary is and
never folded, since `tests` would run the binary without what its script
sets up. All of the upgrade tests need those seams, so its script reports
them could-not-judge in the touched tier without launching the browser.
`podman forwarder` runs its one test by name with no `--test`, so it is
never folded either, and says it could-not-judge there before asking
Podman anything.
The `gate image` step also reports could-not-judge there before asking its
private systemd manager; the whole gate judges it.
Not nextest (no dependency here), nor a binary per kind (moves tests).
It shares `target/` with the gate, so either warms the other; its own would
start cold and double the disk.
Its shell plan quotes step names as data, including `canon's page`: a planted
unquoted apostrophe made `eval` try to run step names as commands before the
fixed plan evaluated and selected the intended steps.

Timed on this Mac (12 cores, load under 8, CARGO_BUILD_JOBS=12, the gate's
lock), a one-line change to crates/svrngs-node/src/node.rs: 377 s cold (empty
target, CARGO_INCREMENTAL=0; clippy 77 s, tests 274 s); 172 s and 168 s warm as
a developer runs it (incremental on; cheap steps 27 s, clippy 12 s, tests
133 s). It ran 409 tests and the doctests and skipped 172. Running the binaries
one after another is most of `tests`: 104 s at a load of 35, of which 41 s the
browser binary's one deterministic test, which builds the page. Before, the
change reached every slow step, about 25 min.

### The scoreboard

A time is logged, not asserted (the operator, 2026-11-30: "If we need
timings we log them throughout the whole suite and look at them like a
scoreboard with percentiles. Failures are significant; under load we can hit
warnings; most of the time we should be green."). Every step check.sh runs,
`--fast` included, appends a row to `target/scoreboard/runs.tsv`, which git
ignores: when the run began (UTC), the commit, the host, the 1-minute load
at the step's end, the step, its verdict and its seconds, then its cost:
the processor seconds of what it ran (user and system, as the shell's
`times` counts the children it waited for, so a server a test leaves to
the end's kill is not counted), its peak memory in MiB (its process
group's resident sizes summed, read every 2 s; WebKit's processes on macOS
are launchd's, outside it) and its peak cores (from the same reading, each
process's processor time less what it had the reading before, summed,
over the narrowest span at least 10 s wide: `peaks` in scoreboard.py, which
says why not ps's `%cpu`). Rows from before 2026-12-03 have no cost, or no
peak cores, and still read. Beside it goes a
`reading` row for each line of the step's output of the form `TIMING <test>
<what> <seconds>s (line <bar>s)`, which a test prints for a time it no
longer asserts (the line part is optional), and for the ceiling canary's
`CEILING idle round` reading.

A whole or `--touched` run ends with `python3 scripts/scoreboard.py`, the
board: each step of that run, with its cost, and each reading only when it
warns, its seconds beside the p50 and p95
of the same host's earlier passing rows of that name, n, and the load. A row
past p95, or a reading past its own line, says `WARNING`; under 5 earlier
rows it says `no history` and judges nothing against p95. Run it by hand for
the last run, or with `--all` for every name's percentiles on this host,
readings too.

A warning fails nothing: the board always exits 0 with a file to read. It
is a question for a person (was the host loaded? did this commit slow
it?), and a run that is green most of the time is the bar. A failure is a
claim the code broke, so a time belongs in a test's assertion only when
missing it is a fault whatever the host's load; otherwise it is a reading
here. A step's limit (`slowest` in check.sh) is still a constant, since a
fresh clone has no history. When a person sets a limit or a test's line from
the board, they copy what they read (`scoreboard.py --all`, and the rows it
rests on) into svrn-docs `rings/demo/runs/scoreboard/<date>/README.md` with the host and
why, and cite it where the number lives, as the step limits cite
svrn-docs `rings/demo/runs/step-limit/`.

### The slow steps, at once

Past `script laws`, check.sh declares each step rather than running it, a
line of a queue, and `scripts/schedule.py` runs them. First it builds, one
after another, each `cargo test` a declared command runs (as `--no-run`),
so a step's cost on the board is its run, not a build; and the page, once,
into `target/web/gate-<pid>`, which every step is handed as
`SVRNGS_TEST_SITE` and which goes when the steps end. Before, each test
process built its own (harness.rs `site`), about nine a gate, each left
behind; `types` reads the same build, so its declarations are the bytes the
browser steps loaded. Each step then runs as `SVRNGS_ONE=<step> bash
scripts/check.sh`, a check.sh of its own in a session of its own, so its
limit, its kill, its verdict, its scoreboard row and the checks after it
(the CEILING and RING readings, the scenes' summary, playback's never-ran)
are the ones the step always had, on its own output, printed whole when it
ends.

When a step may start is one pure decision (`decide`, held by
scripts/tests/test_schedule.py). A step's cost is its history on the
board, the p95 over this host's passed and could-not-judge rows of its
peak cores (never under its average, processor seconds over seconds) and
of its peak MiB; there is no number set by hand and no count of lanes. A
step packs by its peak, not its average: on 2026-12-03 `tests` averaged
1.2 cores and `scenes` 1.5, and packed together by those each took over
twice its time alone (1314 s against 528 to 593, 1333 against 526 to 629),
three tests failing on time guards. A row with no peak cores is no cost,
so a step with only such rows has no history (below). What is free is read from the
whole computer at each 2 s tick, other sessions' load with it: idle cores
from the processor's own tick counters (macOS `host_statistics`, Linux
`/proc/stat`), not the 1-minute load average, which lags a step by about a
minute, and available memory (macOS `kern.memorystatus_level`, Linux
`MemAvailable`). A step started in the last 20 s counts at its whole cost
against that reading, as it has not seen it yet; and every running step's
peak is held against the computer's whole cores and memory for its whole
run, as a reading in one step's lull, between two test binaries, is no room
for another that bursts beside it. A step starts when its cost fits; with
nothing of the gate running, the next starts at any load and says so, so a
loaded computer slows the gate and never stops it. A step with no history
runs with nothing of the gate beside it, so the first run on a checkout is
the old serial one and collects the costs the next one packs by. `alone`
declares a step that always runs so: `playback`, whose decoding is what
varies with load. `after` declares one that waits for another to end:
`typed lint` reads the wasm declaration `types` builds into
target/web/site/. Those that run alone go first, then the longest first.
For manual Linux gate runs, add
`--hostname "gate-$(hostname -s)-$(nproc)-core"` to the command in
`scripts/gate/README.md` so a second run in the same clone sees those costs;
podman's random container id makes every run look like the first.
CI pins its runner kind's hostname and restores the board across clones.
Give's acceptance cases and HolyArrs's scenes check Podman's own `info`
before making their computers or film fixture. If it cannot answer, their
claims say never-ran with Podman's error; the other cases still run. This
is a failed gate, never a passing replacement for a capable Linux host.
Every start and every change in why a step waits is a line.

Why build first, though cargo does not hold its build lock while tests
run (cargo 1.95: a `cargo test --no-run` that rebuilt finished in 0.49 s
while another `cargo test` of the same target directory sat in a 15 s
test, and relinking a test binary while it ran gave a new inode and left
the running one to pass): steps that each build would wait on each other's
builds, and their rows would cost a build.

What steps running at once could share, and how each is held:

- Ports: the only fixed one a step binds is Jellyfin's 8096
  (browser/main.rs `the_home_page_lends_what_runs_here`, which waits for it
  and else says could-not-judge); the scenes' Jellyfin takes a free port
  (scenes/films.rs). The room's ports (room.rs `port_of`, 40000-48999) are
  by a lend's label, whose key is each test's own. `share::listening`
  probes 1024-49151 and connects to what answers, other steps' servers
  included; on macOS a port the system hands out is 49152-65535
  (`sysctl net.inet.ip.portrange`), outside it, while on Linux
  (32768-60999) it reaches them, as it already reached its own binary's
  (home/publication.rs `followed` reads such a look as no request).
- Files under target/: could-not-judge, never-ran, timings and traces are
  by step name; target/scenes/ by scene and engine; target/conformance/ is
  the conformance canary's alone and target/playback/ and
  target/seeks-webkit.log playback's; target/web/site/ is `types`' (the
  browser binaries build site-<pid>), held by `after`. The scratch file
  /tmp/svrngs-check.$$ is each step's check.sh's own. The board's rows
  go in by one `cat` of the step's rows, never line by line from awk.
- cargo's target directories lock their builds; the upgrade gate builds in
  target/upgrade/, and the old releases are kept by tag (last-release.sh).
- Playwright starts browsers per test process, each with its own profile.

## Pull requests

A pull request's reviewer reads where it stands before pulling it: every
push to one runs check.sh on GitHub's runners (`.github/workflows/check.yml`),
and one comment on it, kept up to date, says what came of it
(`pr-report.yml`). CI calls check.sh and the scripts beside it, and never
does a step's work itself, so a contributor runs the same with the same
commands.

| When | What runs | On the trial runner |
|---|---|---|
| Every push | `windows-build.yml`: `cargo check` of svrngs, svrngs-node and svrngs-db for Windows, tests among it, on a Windows runner; it runs nothing | 11 min |
| A push that changes a Cargo manifest, the lock, a build script, the toolchain or `vendor/` | `windows-build.yml`'s `release` job: the Windows release linked, as `windows-release.yml` does | 24 min |
| Every push | `--fast`, and `lean_check.py` on the base tree too, for the change in each count | 4 min |
| Every push | `--touched <the fork point>`; a fragile test is could-not-judge, never passed | 20 min, 10 of them the build |
| Ready for review; a maintainer's `whole-check` label; a push to main whose code did not pass on its pull request | The whole check, as three jobs at once | 105 min, every step alone; 98 in one job |
| A change to the home page or what its fixture reads | `web/tests/ui-diff/compare.mjs`, house and large, base against head | under 1 min |

The trial (run 47566441068, 2026-12-05) ran on a standard runner: 4
cores, 16 GB, 145 GB of disk; the whole check's target/ took 51 GB of it.
Each tier runs in the gate image, as `scripts/gate/README.md` runs it
(`scripts/ci/gate-run.sh`, its volumes and flags; `scripts/ci/tier.sh`,
what each tier runs and keeps), on a runner with a user manager whose
cgroup holds every controller (`.github/actions/gate`). The image is
published to ghcr.io under the hash of `scripts/gate/`, built once from a
branch of this repository; a fork's change to `scripts/gate/` builds its
own in each job. The container's hostname is the runner's kind
(`github-4-core`), and each tier's board is cached between runs, a
branch reading its own and main's, so `schedule.py` packs the slow steps
by their cost there and `scoreboard.py` warns against that runner's
percentiles. The trial's whole check had no history and ran each step
alone.

The whole check runs as three jobs, each on a runner of its own
(`scripts/ci/tier.sh`'s shards): `browsers`, `computers` (scenes, upgrade
and acceptance; its scenes compile while HolyArrs's images pull, and no
scene starts until every pull ends; a pull is stopped after ten minutes
and tried once more, and one that fails twice fails the shard by name) and
`rest`, which runs every step the other two do not name, so a new step is
never left out. Each runs `check.sh --steps` with its step names, and
all three share one start (`SVRNGS_RUN_BEGAN`, from the plan job), so the
report reads their rows as one whole tier, whose exit is theirs only when
all three ended. Every job's Rust compiles through one sccache, kept in
GitHub's cache (`scripts/ci/gate-run.sh`), so a crate compiled by one job,
or by main's last run, is fetched by the rest; each tier's log ends with
its hits.

The whole check runs once as a pull request becomes ready, not on each
push after: an hour a push would restart is churn for its author. A
maintainer adds the `whole-check` label when they would merge it but
for the final gates, their provisional yes; it runs the whole check on
that head, and a push takes the label off (`pr-report.yml`), as the yes
was for the commits they read. Between, the report says how the whole
check last ended on the pull request, on which commit and how many
commits back, from GitHub's check runs.

The report (`scripts/pr_report.py`) says, in this order: one line of
what stands; each tier's verdict and each step not passed; the line
budget on both trees, and any count past its cap, which only the
operator raises; what needs the operator's yes (the trust floor or a
page's served policy or a listener's binds, a cap raised, `docs/DESIGN.md`,
`.canon/`, a package new to a lockfile); and the home page before and
after, with the pictures of each view whose picture changed. That is the
run's page; the pull request's comment is its first line and the
pictures alone, since the pictures are what saves a reviewer time. Words, screens and
controls are readings for the reviewer and fail nothing; a view where
controls with no name, or under 24 px, grew fails the ui-diff job, as
an accessibility fault is one whatever the design.

A pull request's code runs only on GitHub's runners, with a read-only
token and no secrets, never on a maintainer's computer: the repository
is public. Two workflows write to a pull request, and neither runs
anything of its: `cla.yml` asks for signatures (`scripts/cla.py`), and
`pr-report.yml` posts the report. That one reads the report as text and the
pictures as PNG bytes at checked paths, takes the pull request's number
from GitHub's record of the run, and keeps the pictures on the
`ui-renders` branch, one commit with no parent holding open pull
requests' latest; a closed one's go as the next pictures are posted. Both
start on `check`'s own runs, since GitHub refuses `pull_request_target` on
public repositories by default.

### GitHub's passes

CI's whole check is Linux's, and a release takes it as Linux's. As a run
ends with every shard passed, `passes.yml` notes it on its commit, in
`refs/notes/checks-github` on origin, in the form a computer's own run is
noted (`scripts/verdicts.py`), its host `github-<run>`: each step it could
not judge and each test that flaked is there by name. `scripts/release.sh
build` fetches the ref. Only a run of this repository's own branches is
noted, by main's script (`scripts/ci/passes.py`): a fork's could say
anything.

Code that passed is not checked again. A push to main that leaves it with
the code its pull request passed on runs no whole check, and takes that
pass as its own; one merged beside other work has code nobody checked, so
it runs. A release's commit takes the pass of a commit it differs from by
`RELEASES.md`, `contract/released/` and svrngs's version in `Cargo.toml` and
`Cargo.lock` alone (`verdicts.py` `alike`). Any other file, a dependency's
version among them, needs a pass of its own. Main's boards and compile cache
are then as old as its last whole run, which costs time and no verdict.

A release still needs a whole check from a Mac too (`verdicts.py judge`),
on any commit with its code: `podman forwarder` and launchd are a Mac's.

## The release tier

### First use and ordinary updates

The core journey starts with the [install line](guide/start.md), gets a friend
from a chat link into the group, and gets them to something useful: a file and
an app running on the host's localhost. It still works after a normal update.
The source audit found these separate checks and field gaps:

| What a newcomer expects | Evidence in the gate | What still needs field evidence |
|---|---|---|
| One install line, no `sudo`, the browser opens, and there's a way back | `install.rs`: founder install, browser bootstrap and interrupted join recovery; `web/tests/release*.test.mjs`: signed bootstrap and release handoff | Clean Mac and Linux machines, including a Mac without `gpg`; find and use the launcher in a fresh login session. The audit found the install prerequisite only in the guide; it is now in the README too. |
| Make the group, paste the invite into chat, and join under your own name | `upgrade/journey.rs`: make, Copy read back from Chromium's clipboard (in WebKit, which refuses a test's read, the link the page hands to `writeText`), paste and join as the friend; `install.rs`: computer arrival retries with one admission; `scenes/life.rs`: phone join and first open | Find the right arrival path from the real chat app, especially Safari vs. iPhone Home Screen and computer join vs. browser join. |
| Lend one running thing to the people you chose; the friend opens it as themselves | The upgrade journey uses discovery, audience review and an actual HTTP app that observes the friend's name and key. `scenes/life.rs` also checks denial after removal; `scenes/films.rs` uses a real media app. | Can a lightly technical host find the right program and recognize who has access? Does a friend know what to do when the host's computer is asleep? |
| Files and useful addresses survive; friends needn't update in lockstep | The upgrade journey checks file bytes on both disks, then a new file crossing back after one computer updates, and reopens the original bookmark with the same app-observed identity. `scenes/life.rs` separately checks serving files from another member's copy when one computer stops. | Two machines on separate networks, the actual shared directory in the file manager, a physical sleep/wake, and a previously joined phone opening its saved page after the update. |
| A group keeps state made in its apps | `scenes/money.rs` exercises the shared record; `scenes/magnets.rs` keeps a sentence across a same-build restart; `scenes/mixed.rs` checks the boundary between clients that do and don't support app databases. `upgrade/journey.rs` starts the prior release with its own Magnets files, writes a row, checks the old friend's copy, updates one node from the signed candidate, reads the saved row, writes another and checks that the old friend receives it. | A carried app with saved edits on two physical computers across a candidate update, including a real sleep and wake. |
| An update refuses a bad download, says what happened and leaves a retry; a good one reloads home without a second command | Real `/update`, signed manifest with substituted archive followed by the correct archive, restart on exit 75, installed binary hash and automatic reload. The archive/key are fixtures; the native updater and checks are real. Package ownership and rollback protections are covered separately in `svrngs-node/tests/update.rs`. The terminal's `svrngs update` of this build: `upgrade/main.rs` puts a release signed by the tests' key in place and runs it as `svrngs restart`; `upgrade/journey.rs` `a_home_page_left_open_comes_back_after_svrngs_update` with a home page open; the last release's own `svrngs update` in a Terminal, svrngs kept by a login entry in that release's form and restarted through it, launchctl and systemctl stubbed, then the group, its files and a friend's bookmark: `upgrade/journey.rs` `the_last_release_s_own_svrngs_update_restarts_it_by_its_login_entry`; `tests/updating.rs` refuses a release the release key did not sign (exit 1) and says a page that does not answer could not be judged (exit 3), nothing replaced; `words.rs` decides its words and restart with no download. | Exact release artifacts and real launchd/systemd restart; an Arch package tells people who updates it and does not offer self-update; try the failed-download copy with a newcomer. |

The browser journey skips the shell installation itself: the test lays out
two scratch installs, then uses the home pages. The drivers wait for the new
node to answer the Node client; a CLI readiness probe can itself restart a
node that is still starting and leave the test supervising the wrong process.
Run it on the exact candidate through the complete gate. Its predecessor is
the latest reachable release tag selected by `upgrade/gate.sh`, not whatever
the live download serves on the day. Positive control: both browser journeys
and the legacy migration passed on macOS. Negative control: move the scratch
install's `lends/` aside between exit 75 and service restart; the group and files
returned, but the old bookmark failed with HTTP 404. Restore the non-mutating
supervisor and rerun.

In the mixed release scene, the pinned older node is asked through the app
client. The current CLI's client requires its own build in the proof, while
V1.13.3 proves possession of the token without naming a build.

For the people run, hand a lightly technical host the public start link and a
friend the resulting chat link. Ask them to share a file and open the host's
running app, then take the offered update and reopen the same bookmark. Record
the release, OS/browser, where either person stops, and every hint they need.
End with both people able to find the same group and open the original app
address. Confirm the people bar before running, and keep it separate from the
automated verdict. Use the onboarding run-of-show (svrn-docs `rings/demo/onboarding-room.md`)
for recording and capability redaction.

Before releasing the keeper, run the field proofs in order against the clean
candidate checkout. Their drivers live in svrn-docs `rings/demo/runs/` and
find the checkout by their own place, so copy them into it first (`/demo/`
is ignored, so the checkout stays clean). On the Fedora host (from the
toolbox, use `flatpak-spawn --host` before `python3`):

```sh
cp -R ~/dev/svrn-docs/rings/demo demo && python3 -B demo/runs/release/run.py /tmp/opencode/keeper-release-candidate
```

Use a new evidence directory for each run. It holds `summary.txt` and the
individual transcripts. The command builds one Linux x86-64 release archive
in the toolbox, verifies the `svrngs version` commit, and uses that archive or
its extracted pair for every Fedora VM replay: packaged reboot and unchanged
link/data, busy port, failed save, concurrent withdrawal and Stop sharing;
native Run; plain Podman, recovery, Actual, and Stop during restart delay;
terminal consent; and installation, Home Stop and uninstall. The prepared
Fedora guest and model are in `/tmp/keeper-demo`; the WebKit checks run in
`svrngs-gate` under its lock (Ship uses `/tmp/keeper-audit/gate.sh`).

On `beefymac`, the archived candidate is checked before the scratch build.
The native keeper and node suites, native Run and the lifecycle proofs use
unmodified source. The node suite's browser tests use a checksummed Node 24
download and the candidate's locked Playwright, with Chromium and WebKit
downloaded into the same scratch folder. If that setup fails, the node
suite is `never-ran`. Renewal and the six plist cases use the recorded scratch
instrumentation, with separate build fingerprints. The tier uses only its
scratch folder and named test agents and does not reboot or sign out. Cleanup
checks that the test agents are gone, then retries scratch removal if Finder
writes metadata during deletion. Anything still left fails the tier.

Each case reports `passed`, `failed`, `could-not-judge` or `never-ran` with
its commit, build, and transcript. Candidate mismatch is a failure; missing
work (including an unreachable host) is `never-ran`. Either makes the command
nonzero. A `could-not-judge` is not a pass; review any evidence still owed.
The release needs this tier on the final candidate as well as the complete
regression gate. The operator then records the physical-host reboots and the
people sessions separately.

### The canonical group gate

`sh crates/svrngs/tests/canonical/gate.sh` checks that this build and the
releases before it can share a group without breaking each other's lends.
It is a release's gate: it must pass on Mac and Linux before that release.
`scripts/check.sh` never runs it. On Linux GitHub runs it as a release's
notes reach main, or when asked (`gh workflow run canonical.yml --ref main`),
and notes its pass beside the whole check's. On a Mac, run the command with
no arguments in a clean checkout of the release's code. It has three parts,
each a test of the scenes binary, run in this order when none is named:

    sh crates/svrngs/tests/canonical/gate.sh [fresh|jump|walk]...

Only the no-argument run writes a commit verdict. It checks for tracked and
untracked changes before the run and again before writing its verdict, and
requires HEAD to stay on the same commit. Its line in
`refs/notes/checks` is `<system> <host> <began> canonical <verdict> fresh jump walk`.
An explicit part selection is useful while iterating but cannot attest a
release. Bring the other computer's note into this checkout under a
`refs/notes/checks*` ref, as for the whole check. `scripts/release.sh build`
requires both whole-check and canonical `passed` lines from Mac and Linux on
the commit it builds or one with the same code ("GitHub's passes"). Missing, partial and failed lines cannot qualify.

- `fresh` (`canonical::lends::both_ways`): a new group of two, this
  build and the last release, each way round. Two rounds.
- `jump` (`canonical::walk::jump`): the canonical group v1.13.3 made
  (below), straight to this build beside the last release, each way
  round. Two rounds.
- `walk` (`canonical::walk::walk`): one copy of that group through every
  release since v1.13.3 and on to this build, one computer at a time,
  since friends update on different days: a round with all three on
  v1.13.3, then for each later release Ana's computer moves to it and a
  round runs, then Bo's, then Cy's. Today 22 rounds.

The last release is the tag of the version HEAD^ builds as, its
`Cargo.toml`'s, found as the acceptance suite finds it
(`last-release.sh last tag`); a clone without that tag says never-ran and
`git fetch --tags`, never an older tag it holds. The walk's releases are
every tag `HEAD^` holds from v1.13.3 on, from `git tag --merged`, never a
list kept by hand, and they must end at the last release. Each one's
svrngs is that tag's own code, built as a test binary by
`crates/svrngs/tests/scenes/last-release.sh <tag>` and meeting at a relay
on 127.0.0.1, never the signed download. Its page is the tag's own too,
built by the tag's `scripts/build-web.sh` in
`crates/svrngs/tests/canonical/page.sh <tag>`. The first run builds them,
about 270 s for each svrngs cold and under a minute for its page (45 s
for v1.13.3's); later runs copy them from `~/.cache/svrngs/last-release/`
(under `$XDG_CACHE_HOME` when that is set), about 100 MB a release. The
walk's first run builds six releases; `fresh` and `jump` need the last
alone.

**What `fresh` proves.** It plays two rounds, each in a new group, House. In the first, Ana's computer runs this
build and Cy's runs the last release; in the second, the other way round.
Ana lends notes, a plain web page that answers a GET with fixed bytes and
sends a POST's body back. In each round, for each computer:

1. **As a computer.** Its `/v1/lends?namespace=<House>` lists Ana's notes
   and names nobody under `unanswered`, `unheard`, `refused` or `older`.
   On Cy's computer that list is what it read from Ana's.
2. **No key twice.** A strict reader refuses the answer if any object in
   it holds one key twice. JavaScript's `JSON.parse` and serde_json's
   `Value` both keep the last of two, so neither notices.
3. **As a page.** Each release's own built page (this tree's, as the page
   tests build it, and the tag's) reads the same bytes: its
   `web/page/hand.js` `holderOf`, cut from the file and run in Node by
   `canonical/page.mjs` with that build's own wasm, must take no lend for
   one on an older svrngs (`raw`), since every computer here takes a
   holder's link.
4. **Opened.** The computer opens notes at its origin, as a program on it
   does (`apps/client/svrngs.mjs`): a GET gets the exact bytes back, a
   POST its own body.

**What a round of `jump` and `walk` proves** (`walk.rs` `Canon::round`).
Each lender first approves what answers on its lends' ports, as a person
does after a restart, by its own build's approve route; `spare` never.
Then on every computer, for each group it stands in: its list is read as
in `fresh`, by the strict reader and by the page of every release in the
round, and must name every lend `MANIFEST.tsv` gives that group and no
other, with nobody `unanswered`, `unheard`, `refused` or `older`; and
every lend of another's in that group which it may open is opened by
`canonical/open.mjs` and must answer as its stand-in does, while `spare`
must be refused by its kind. In the walk, a round after each move puts
two neighbouring releases in one group, each lender and each friend in
turn on each.

Why both readers: a lend whose lender's release was named `version`, beside
the `version` a member's lend carries for the page (`node.rs` `Lending`),
put two keys of one name in one object. A page read the last and took
every lend for an older svrngs's. An svrngs reading the lender's list
skips a field it doesn't know, so a gate of computers alone passed it.
Planted, every part must fail on it: `#[serde(rename = "version")]` on
`Offered::release` (`crates/svrngs-node/src/lend.rs`). A second plant
breaks one kind of lend, for `jump` and `walk`: the lender's half of a TCP
lend copying a member's bytes to the lent port and none back
(`crates/svrngs-node/src/door/tcp.rs` `connection`), so board's echo
never comes back once Cy's computer runs this build.

**The canonical group.** `crates/svrngs/tests/canonical/v1.13.3/` holds a
group made once by v1.13.3's own code (its test binary, from
`last-release.sh v1.13.3`) and frozen: Ana's, Bo's and Cy's homes, House
holding all three and Trip Ana and Cy, and the seven lends its
`MANIFEST.tsv` lists, one of each kind a friend opens: notes, a page
that echoes a POST; tiles, gzip alone; films, a 206 for a range, 16 MiB
whole by its hash, and a WebSocket's echo; walkie, UDP, and board, TCP,
each with one friend's Play on (Play opens a lend at the same port on
every computer, `play.rs` `port_of`, and here every computer is one
host); away, lent to Trip alone, which Bo never lists; and spare, whose
stand-in its lender never approves again, so every friend is refused it
by its kind, `away`, with words the transcript keeps. Each lend's
stand-in (`canonical/stand-in.mjs`) is started fresh on the manifest's
port each run, and `canonical/open.mjs` opens each as a program on a
friend's computer does. A home is frozen without what svrngs makes
again each start or holds of one host alone (`walk.rs` `runtime`): the
locks, the API's address and token, the log, the empty store of files
(a 1 MB database, the same on each), and `synced.json`, which names the
host's own folder paths. What is left is 32 files, 30 KB. The record
still names the relay the three met at when made; a run meets at its
own. A run copies the fixture, never writes to it, and fails first if
a file differs from `SHA256SUMS` or is not listed there
(`canonical::walk::the_fixture_is_as_it_was_made` holds it in the
scenes step too). It is made by
`sh crates/svrngs/tests/canonical/v1.13.3/make.sh` (`walk.rs` `make`),
19 s once v1.13.3 is built, which writes the homes, takes them again as
git checks them out, at another relay with new stand-ins, plays a round
on them, and sums them last. Remaking it changes what every later
release is held to, so it is a decision, never a fix.

**Its verdict** is its last line, `canonical gate: <verdict>: <why>`:

- `passed`: every part named ran every round and every check held.
  Exit 0.
- `failed`: a check broke, a release's computer would not start on the
  data the one before left, or the fixture is not as it was made. The
  line names the part and quotes the first failure: whose computer, on
  which build, read by which release's page or opening whose lend, and
  where the answer is kept. Exit 1.
- `never-ran`: git names no release tag before this commit or no
  v1.13.3, `node` isn't on `PATH`, a release's svrngs or page didn't
  build (`target/canonical/last-release.log` or `page.log` says why), a
  release's `hand.js` or wasm couldn't be loaded, the fixture is missing,
  or no test ran by its name. The line says what to do. Exit 1.
- `could-not-judge`: a round met off this host. When the test relay on
  127.0.0.1 does not answer a computer, it meets its groups at n0's
  relays on the internet, the emergency tier behind ours
  (`crates/svrngs-node/src/tiers.rs` `behind`), and whatever that round
  says is not this host's to judge. Each computer traces its tier
  (`tiers=debug`, `scenes/people.rs` `TRACED`); a round whose computer
  moved `to=Emergency`, or traced no tier at all, is said could-not-judge,
  passed or failed, with that log's line. See that nothing on the
  computer keeps a program from 127.0.0.1, then run again. A manifest
  port (47301 to 47307) another program holds is could-not-judge too,
  naming the port. Exit 1.

**Reading a failure.** `target/canonical/<part>.log` is each part's
transcript: which build each computer ran in each round, each lend opened
and what it answered (a refusal's words among them), then the failure.
Each run's place is under `target/scenes/` (the scenes' naming; no
browser opens): `canonical-ana-this-chromium/` and
`canonical-ana-last-chromium/` for `fresh`, whose `ana-lends.json` and
`cy-lends.json` are the last bytes each list answered;
`canonical-jump-a-chromium/`, `canonical-jump-b-chromium/` and
`canonical-walk-chromium/`, whose `<round>-<computer>-<group>.json` is
the last list of that group a computer answered in that round. Each
computer's debug log is `<computer>/svrngs.log` there, appended to across
the walk's moves. "the
key `version` twice in one object" means two fields of one lend are
written under one name. A page that "takes Ana's notes ... for a lend on
an older svrngs" would hand the lend's holder as bytes: read what version
it read, in the kept list.

**Where it runs.** On a Mac or a Linux computer with Rust, Node and git,
and the page's build tools, which `scripts/build-web.sh` names with the
line that installs each (the wasm target, wasm-bindgen, on a Mac an LLVM
clang), as is, from the checkout. On Linux it is judged in the gate image
(`scripts/gate/README.md`), from a clone of its own, with that README's
`podman run` flags and this command in place of the image's own, which
fetches cr-sqlite as the image's own command does, then runs the gate:

    bash -c 'git submodule update --init &&
      cargo fetch --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml &&
      sh crates/svrngs/tests/canonical/gate.sh'

## Structural classification

Node tests that require a browser/service use `*.integration.test.mjs`.
Other `*.test.mjs` files under `web/tests/` and `resolver/` are isolated laws. `web/tests/run.mjs`
owns discovery, classification and execution; the touched planner reads its
integration catalog rather than maintaining a second list. `apps/` tests remain
the apps' own tier. Unknown tier names and empty selections report never-ran and
fail. The union of unit and integration must equal the previous complete Node
test set, with no overlap or missing cases.
The already-isolated `resolver/adapter.test.mjs` is now included in the unit
catalog; the old page-laws glob had not covered it.

## Extraction ledger — implemented and verified

| Previous location / claim | New owner | What must be preserved |
|---|---|---|
| `browser/acts.rs::what_acts_as_you_is_said_in_one_wording` | Direct question contract | All carrying/reading/Stop/selected-lend/decider outputs; independent expected dates |
| `browser/opens.rs::the_open_says_what_an_app_does_in_one_wording` | Direct question contract | Four exact examples; both pages call the shared formatter |
| `browser/main.rs::the_index_s_row_is_judged_once_for_both_pages` | Direct question contract | Full/on results; neither page owns competing full/sign-in rules; both call opens |
| `browser/main.rs::a_lends_alias_never_collides_within_a_group` | Direct question contract | Namesake/device distinctions, one carried copy, UTC+14/UTC-11 equality and all nine exact/ambiguous lookup results |
| `browser/main.rs::film_seeks_by_load` | `seek_judgment` Rust target | A seek with no time, or an unreadable page, fails naming each; seeks that played again pass however long they took, past 5,000 ms included |
| Isolated phrase/vector, provider-failure and rejected-ingress cases from resolver tests | Direct resolver contract | Original assertions and actual signature bytes; rejected ingress makes zero store calls |
| Resolver lifecycle/consumption/limits/expiry/restart | Node integration | Actual Redis and original Lua, concurrent races, before/after write faults, AOF restart and timeout behavior |
| Page server stylesheet check | Node integration | Real HTTP content type and WebKit computed style; not merely a string or stub |
| `browser/main.rs` runtime test's play, three seeks and play again after the worker stops | `browser/playback.rs::a_lent_film_plays_and_seeks_under_its_worker`, both engines, check.sh `playback` | Each seek playing again within the hang guard, judged by `seeks_judged`, how long a TIMING reading against Demo A's 5 s; each play and seek playing on 2 s past where it started, not ended; Chromium's worker stopped and run again; the `<video>`'s ranges at most 2 MiB naming bo (#53) |
| Plays in the runtime, the no-store hand-over test and guests.rs (the runtime's own film test retired: its ranges, bounding and refusal marks are `lend-worker.test.mjs`'s laws, its bytes `door::a_range_is_served_206_and_416_through_the_door_sha_exact`'s) | `main.rs::film_answered`: the film's first MiB through the lend's worker, 206, `video/mp4`, its part named, sha-exact, before and after the worker stops | Every non-playback assertion of each test; the hand-over's trace read after the worker has answered |
| films scene's play, Demo A's seeks and the other's watch | person.mjs `streamed`: each person's own film's stream, 200/206 `video/*`, from their own computer's lend address; Sam's copied `apps/client/svrngs.mjs` reads `/v1/activity` while both play and matches each friend's begun/ended answer and body bytes; `usage::demo` asks a real model and film through lends, reads both `/lent` rows before and after Sam restarts, then checks answers, body bytes and growing counts; seeking's bar is `playback.rs`'s, Demo A's numbers its recorded instrument's (check.sh `pair`) | Signed in as themselves, devices apart, Sam's password in nothing received, token, zero-byte activity and lost-model-bytes plants |
| holyarrs H5's play, `seek(50)` and Jellyfin's now-playing | `streamed` through Bo's lend, by its worker on the phone, not Jellyfin's own address; `/Sessions` names Bo | H1-H4, H6-H8 |
| night scene's TV playing, paused, sought and played on from Ana's phone, inside the hang guard; how soon a TIMING reading against three minutes and 10 s | `night.rs::night_played`, check.sh `playback`; `night` in the scenes step asserts the TV received Ana's film from the room's address, 200/206 `video/*`, and asked nothing else off it but jellyfin-web's Chromecast sender script | Quick Connect sign-in as the room, nobody made an account |
| `conformance.rs` canary's `seeks` route | `conformance.rs::seeks_back_to_back`, both ways and engines, check.sh `playback` | Chromium a gate on the last seek playing again within the hang guard, how long a TIMING reading against 5 s; WebKit a rate kept in `target/seeks-webkit.log`; the canary keeps its other ten routes |

Keep these integration checks: actual HTML build/CSP, native ingress/signing,
per-person accepted code, real folder replication, withdrawals, resource limits,
long-lived connection closure, media playback and browser-origin behavior.
Media playback has one home, the `playback` step: decoding is what varies with
the host's load and its media stack, so every other test asserts the bytes a
film is answered (`film_answered`, or a scene's stream responses, person.mjs
`streamed`) and none waits on `currentTime` (svrn-docs rings/demo/runs/flakes/2026-11-12).
`#[test]` alone does not imply purity: publication's test restarts real processes.
Exact writer/reader row text formerly repeated in two native workflows now has
independent golden assertions in the direct question contract. The native cases
still compare their actual DOM to the shared formatter, plus all their original
signing, reach, response and ownership observations. Copy edits have one golden
home without removing the real rendering check.

## Verification contract

Run the migrated contracts before retiring their original copies. Keep every
original assertion and all legitimate controls. Observe the moved contracts fail
on a relevant source fault, and the tier classifier fail on a misclassified
integration suite; compilation failure or zero tests is not that witness. Check
the touched planner's unit/integration/helper/service reach. Measure isolated
and service-backed runs separately. Complete the full gate once after those
focused checks pass; do not use it as the wording edit loop.

The first extraction is recorded in svrn-docs `rings/demo/runs/check-tiers/2026-11-11/`:
isolated Node laws 0.652 s, real Node integration 15.822 s, warm Rust calibration
1.418 s, and the complete gate exit 0 in 1,794.463 s. The unit tier also passed
with Redis absent from PATH and an unavailable Playwright browser installation.
These are individual timing observations. The record names the compiled/source
faults that the migrated checks caught before the full gate passed.

## Seam migration ledger

The gate's tests should judge their claims on deterministic paths: no
browser, no socket, no relay, no wall-clock bar, no outside daemon, no
decoder. Each fragile mechanism, a seam, is judged in one contained place,
whose test claims only that the seam works, with the four verdicts
(passed, failed, could-not-judge, never-ran), as the `playback` step does.
The logic around a seam is claimed elsewhere, from explicit inputs.

The seams, each named by its letter in `docs/seams.tsv`:

| Seam | What varies | Seen fail as |
|---|---|---|
| B browser | Playwright's Chromium or WebKit, its scheduling and its layout | most of the browser step's 114 recorded failures |
| W leaving a page | WebKit reports the loads a navigation cancels as page errors | holyarrs H8's growing list of messages |
| M decode | the host's media stack and load | §"Media playback has one home" |
| Q QUIC | iroh/noq endpoints dialling on loopback | noq endpoint.rs:648 aborts the binary (C3) |
| R relay | a relay process, or a relay on the internet, svrngs's or n0's | relay retake races; n0 outages (the events scene at 119dd235, Sam's and Bo's home relay at n0 lost mid-scene) |
| P socket | a TCP/UDP listener or connection on the host | a prober's connection counted by a stub (C2) |
| C clock | a duration, rate or "within N s" judged on a loaded host | carried's 15 s bar, acts.rs's rate (C4) |
| D daemon | podman, Jellyfin, Redis, systemd | podman's socket refusing; Redis or the private systemd user manager absent |

A child process alone (X in the map) is not a seam: a spawned `svrngs` that
opens no socket is as repeatable as a function. A node started and never
dialled still binds a UDP endpoint and its API port, so it counts as Q and P.

### Where it stands

`docs/seams.tsv` is meant to have a row for every test outside the unit tests,
and for each unit test that crosses a seam. The inventory covers the standard
Rust integration targets in `svrngs-node` and `svrngs`; unit tests, integration
targets in other crates and the custom `xenia` harness still need classification.
Each row says its seams, whether it is `fragile`,
`deterministic` or `ignored` now, or `moved` (retired, its claim held
where `moves to` names), its claim with the line that asserts it,
where that claim moves, and the harness missing for the move. A unit that
moves a test changes its row in the same commit.

The cheap `reach` step calls `scripts/seams_check.py`: it refuses malformed
rows, duplicate names and a `now` outside those four words. It compares
source test names in all 60 standard Rust integration targets in these two
crates against their current exact-name rows. It reads `#[path]` imports,
inline modules, multiline attributes, and the named browser-engine, page and
scene macros that these targets use, including a scene's registered test body.
It also requires one current row per file
in the apps tier's `*.test.mjs` catalog. A new test in these targets or a new
app test file cannot silently enter the touched tier as deterministic.

On 2026-12-09, the scanner's 785 source names matched the compiled Linux
lists for these 60 targets, apart from five macOS tests (four install, one
UDP) and two Windows tests excluded from the Linux binaries. All seven have
current rows.
The comparison found zero unmapped compiled names and zero stale current
rows; four truly retired rows were marked `moved`. Names from the origins
helper appear in several targets, and browser or scene macros generate
compiled names. The custom `xenia` harness rejects `--list` as an unknown
world, so compiled-name equivalence has not been checked for it. This check
establishes row coverage, not whether each row's seam classification is
right. After current main was merged, 12 new test names brought the source
inventory to 797 and the changed held-port behavior removed one obsolete
row; the scanner again reports zero missing or stale rows. Compiled-name
equivalence on the merged tree still needs a new `cargo test -- --list` run.
The Node catalog lists 77 isolated-law files, 2
integration files and 54 app files. Both integration files and all 54 app
files have seam rows; 18 app files had none at the start of this audit. App
rows intentionally aggregate calls under names such as
`apps/house-rules/laws.test.mjs (19)`. File coverage does not prove every call's
classification: a file with one socket case is marked fragile as a whole
until that case moves to its own file.

On 2026-11-12, at 15607df4, the gate's Rust tests (unit tests and every
target check.sh runs, ignored ones apart): 1,019, of which 471 (46.2%) cross
no seam and 548 cross at least one: P 538, Q 516, R 241, B 193, C 97, D 22,
M 7. The target is 95%: at most about 51 fragile tests, each the contained
test of its seam. The Node tiers apart: every isolated law is
deterministic; `page integration` is 13 tests on Redis and WebKit, kept as
they are (§"Keep these integration checks"); the apps' tier has 161 calls,
45 of them crossing a seam.

Of the 548, by target: browser 113, door 60, pages 36, the node's own unit
tests 36, folders 32, carried 24, home 20, scenes 20, install 16, share 14,
record_api 13, join_by_link 12, and 152 in 34 smaller targets.

Recounted at c87af561 from the binaries (`cargo test --workspace --no-run`
and each `test = false` target's, every executable's `--list` less its
`--ignored`, the ceiling canary kept; each name keyed as this map keys it,
a unit test with no row taken as crossing no seam, as this map's rule
says, and no integration test left without a row): 954, of which 515
(54.0%) cross no seam and 439 at least one: P 431, Q 419, R 205, B 158,
C 79, D 10, M 7. By target: browser 92, folders 32, the node's unit tests
26, carried 24, pages 22, home 20, scenes 20, install 16, share 14,
record_api 13, join_by_link 12, and 148 in 34 smaller targets. R counts a
relay on 127.0.0.1 too: n0 is out of every CLI test (harness 8), not R.
The isolated Node laws, 234, all deterministic.

Recounted at aa90326d the same way, the `n0` target added
(svrn-docs rings/demo/runs/flakes/2026-11-13): 956, of which 516 (54.0%) cross no seam
and 440 at least one: P 432, Q 420, R 206, B 158, C 79, D 10, M 7; the
two new, n0's contained test and a deterministic one of ad25eab2's. The
scenes still cross R, a relay on 127.0.0.1, so the share does not move;
no gate test but `n0`'s depends on n0. The isolated Node laws, 234.

Recounted at 5cfa2609 the same way (svrn-docs rings/demo/runs/flakes/2026-11-13,
`recount-5cfa2609.out`), after harness 4: 956, of which 528 (55.2%) cross
no seam and 428 at least one: P 424, Q 408, R 206, B 158, C 79, D 10,
M 7. The 12: ring_sync's eight exchange tests, rail's three and
record_api's loopback refusal. What harness 4 frees beside these needs a
node with no endpoint (harness 3): blob's and the node's dialling unit
tests, and unit 6's whole nodes.

Recounted at 1c33d4ff, after harness 3 (`recount-1c33d4ff.out`): 957,
of which 602 (62.9%) cross no seam and 355 at least one: P 341, Q 320,
R 206, B 158, C 79, D 10, M 7. Units 4 and 6 moved 74 more onto the
wire. Left beyond the wire's reach: the CLI's and the scenes' (a raw
dial, a real listener, a relay), the browser and pages steps (B),
kept.rs's two that kill a member process.

After harness 3, kept.rs's restart moved to the wire once a node's
folders and store end with it (node.rs `Stop`): by the count
at 1c33d4ff, one test fewer crossing Q and P, 603 of 957 (63.0%)
crossing no seam, P 340, Q 319. Counted from the map, not from the
binaries (no test was added or removed in the gate's set).

Recounted at 630967b0 (`recount-630967b0.out`), after seam B's pass:
899, of which 617 (68.6%) cross no seam and 282 at least one: P 267,
Q 234, R 140, B 90, C 75, D 10, M 7. The browser step 92 to 43 fragile,
the pages step 22 to 3, home 20 to 13 (on the wire; what is left keeps
P: a lent service, a key's try, the port probe, the resolver's stub);
their claims to Node laws over the twin, the composed phone page and
cut-from-text edges, and to wire tests in tests/carried.rs and
surface.rs. The isolated Node laws, 309, all deterministic: with them,
926 of 1,208 (76.7%).

Recounted at 6c30c2aa (`recount-6c30c2aa.out`), the gate exit 0 in
1,686 s before unit 7 ran: 900, of which 618 (68.7%) cross no seam and
282 at least one: P 267, Q 234, R 140, B 90, C 75, D 10, M 7.

Recounted at 18cd2afb (`recount-18cd2afb.out`), after unit 7's pass:
900, of which 651 (72.3%) cross no seam and 249 at least one: P 237,
Q 209, R 133, B 90, C 71, D 10, M 7. join_by_link 12 to 2, share 14 to
11, new 7 to 2, meet 5 to 3, leave_page 6 to 4 (to `tests/verbs` on the
wire, a join's redeem by `Net::ask_once`); install 16 to 8 (install.sh
over a stubbed `curl` and a stand-in svrngs); record_api, removal and
the node's settled rounds held to a paused clock. Left in the CLI: each
verb that asks the svrngs running here (`ask_running`, a socket), a
page's host, a relay, a real svrngs installed.

Recounted at e09e8462 (`recount-e09e8462.out`), after the
seams-out-of-setup passes — the svrngs command's verbs through
`cli::Here`, a lend's service in process, relays scripted on the wire,
browser rows shrunk to their seam or split into laws — with the twelve
verbs tests on `cli::Here` mapped in the map first: 896, of which 720
(80.4%) cross no seam and 176 at least one: P 163, Q 149, R 101, B 73,
C 61, D 10, M 7. The touched tier this paid for ran every deterministic
test and named each fragile one could-not-judge: 377 s cold, 168-172 s
warm for a one-line change to node.rs.

The Node side, from 2026-11-13: the resolver's Redis suite keeps eleven,
each its seam's claim, since the Lua that Redis runs decides
(resolver/store.mjs `SCRIPT`) and a JS store that answered would be a
second decider; its whole-response bound moved to the unit tier on
node:test's mocked `setTimeout` (`resolver-contracts.test.mjs`). The apps'
servers' handlers are functions of their config, asked in the test's
process with svrngs's API a function: events' partial groups and
grapevine's asker and `heldBy`, no listener and no spawned server. The
pantry's, the vision bridge's and the whisper wrapper's too, every hop a
handler on `apps/pantry/in-process.mjs`, a socket's stand-in; P's own
claim for the pantry, its address across a restart, is
`apps/pantry/address.test.mjs`. The doc's four run its server's doc and
sync.js's pages in one process on node:test's mocked clock, the lid a
stopped server; P's own, the upgrade and ws.mjs's frames, is
`apps/doc/socket.test.mjs`. Events' page
says who sees whose answers on its handler (`apps/events/answers.test.mjs`);
its browser test keeps what only a browser does, a form pressed and the
Copy button's clipboard. Grapevine's §10 scene reads its page's
markup on its handler, a loop a turn of each person's pass
(`apps/grapevine/scene.test.mjs`); its browser test keeps its script's
send, reload and refusal. House rules' page runs its own index.js in
Node on a document of plain objects (`apps/house-rules/house-page.test.mjs`);
its browser test keeps its policy, module and one press per engine.
Movie Night's startup is B's own: a module held in flight.

### The contained test of each seam

| Seam | Contained place | What moves out of everything else |
|---|---|---|
| B | the browser step, one test per engine and page: the home page (Chromium, `the_home_page_says_what_it_is_for`), the group's page and joining by link (WebKit, `join_page`), a carried app's signer frame and cookie in both; and the `upgrade` step's journeys, the home page across a join and an update, each in both, since a Mac's home page opens in Safari (journey.rs `in_both_engines!`) | a page's words and decisions to Node laws over the composed page (`web/tests/pages/enter.test.mjs` composes the group's page, `web/tests/pages/twin.mjs` runs the home page's); node answers to handlers |
| W | none needed: a scene says whose pages each step leaves, and an error from one is not judged, whatever its words (`web/tests/leaving.mjs`, its law `leaving.test.mjs`) | holyarrs H8's list of messages, gone |
| M | the `playback` step, as it is | nothing left |
| Q | `door::a_range_is_served_206_and_416_through_the_door_sha_exact` (bytes cross the door), `accept::a_handler_reads_the_dialers_verified_key_and_no_header_names_another`, `folders::a_change_by_any_member_reaches_another_s_directory` | header rules, refusals and decisions to door.rs's pure functions and to `door::router` in-process; syncing claims to an in-memory transport |
| R | `default_relay::a_group_s_own_relay_meets_every_member_and_n0_s_is_never_held`, `relay_fallback::a_fresh_contribution_syncs_after_the_public_reach_is_cut`; and the internet in `internet::the_shipped_svrngs_is_met_at_svrngs_s_relay_by_a_second_computer` alone, check.sh's `internet` step: the shipped binary's Sam met at a home at `relay.svrnme.sh`, Bo joining by the link alone, could-not-judge when that relay does not answer iroh before any svrngs runs, or again after one failed | the internet out of every other test (the CLI's and the scenes': harness 8); tier choices to a pure step (tiers.rs), the shipped build's n0 emergency on one wire (`shipped::the_command_as_shipped_meets_at_n0_s_only_while_ours_does_not_answer`) |
| P | `play::stop_closes_it_and_nothing_listens_while_it_is_off`, and the home page's port probe run alone | ports to injected probes and in-memory upstreams |
| C | the ceiling canary, whose claim is its round's account, its processor time a reading against 0.1 s, a warning over it; `lend_origin::a_lend_s_computer_asleep_is_said_away_within_the_cap` | every other bar to an ordering claim over a fake clock or `now` passed in |
| D | the films scene (Jellyfin), give (podman), `page integration` (Redis) | holyarrs and night's other claims to handlers and fixtures; give's keeper to fakes of Podman |

### Harnesses missing, smallest production seam first

1. A `Dialer` a test can build, so `door::router`, `holders_router` and the
   members' routes are asked in-process: in-crate tests already can
   (iroh/tests.rs `dialer`); `tests/` cannot (iroh.rs `Dialer` is private
   on purpose). Frees most of door, oidc and ring_routes' refusals.
2. The door's upstream behind the socket it dials (door.rs `connected`): an
   in-memory stream for a test, so a lend's stub answers with no port.
   Landed: `Net::service`, a connection to a lend's service at a port,
   TCP on loopback in `IrohTransport` and one end of a pipe on a `Wire`
   (`Wire::listen`; on_wire.rs `serve` answers it with a stub); the HTTP
   door and the TCP door both dial through it. Paid for by `connected`'s
   two warn arms made one, so the count did not move. lend_origin's 7,
   session's 4, carried's 5 (its lent services) and the door's 4 (the
   forged identity, the refusals, the lists, the authorize path; origins.rs
   `answer_on`) on the wire; kept there, the WebSocket through two doors (Q) and the
   dial's cap on a slow and an asleep path (C's contained test).
3. A `Door` without a `Host`: `Folders::start` needs a bound endpoint
   (folder.rs `start`), so even an in-process door binds QUIC today.
   Landed as the Host's network half ("Harnesses 3 and 4: the
   design"): iroh.rs `Net`, its product impl `IrohTransport`;
   `Node::start_on`; the test impl node/tests_support.rs `OnWire` on a
   `Wire`, `Node::on_wire`, and common/on_wire.rs, which asks a node's
   API of its routes as a program on its computer would; `Wire::ask_as`
   asks a computer as a key on none (a phone's holder), as a test's
   splice dialled as one; `Wire::part` leaves one computer no path to
   another, as an address never seeded did; `Wire::asleep` makes one
   answer no dial, each ask waiting the dial's cap, as an address nothing
   answers at did; `Node::on_wire_listening` serves a node's API
   on a loopback listener and writes its `api` file, for a program outside
   the process.
4. An in-memory transport at `IrohTransport::fetch`/`send` and
   `ring_sync::To`, answered by the peer's `ring_routes::router`; and a holder
   at `Folders::fetch` for blobs. Landed at `fetch`: `iroh::Fetch`, its test
   impl `iroh::tests::InProcess` (bde74682, 34cad974); `send` and the
   holder go with harness 3, which a Host's transport needs. Frees folders, record_api's push and drain,
   removal's races, canaries' convergence.
5. Landed: `web/tests/pages/twin.mjs` runs the home page's own home.js in
   Node, every module loaded anew for each page (`pages/layout.mjs`),
   Preact drawing into a document of plain objects, each route answered
   from a recording in the shape its writer gives it; a law reads what was
   drawn, asked and done outside the page as data
   (`web/tests/pages/home.test.mjs`, twenty laws). No production seam.
6. A probe passed in at home.rs's `share::listening`, so no test scans ports.
7. `now` passed in where a bar is a timing: door.rs `unix_now`, carried's
   `spent`, the visit tests' end set from the real clock. The door's use
   and read counts landed without it: door.rs `now` is the runtime's clock,
   so a paused test clock holds them. Owed, sized, not paid: carried's
   budget (its four C rows) reads the wall clock (`unix_now`), which a
   paused clock does not move, and a line's stamp must follow its signer's
   join, so a test cannot stamp a burst in the past. The design: `Net::now`
   (the clock read at the network half, `IrohTransport` the system's, a
   `Wire` one a test sets), handed to `spent` by `Budgeted` and
   `line_spent`'s callers (rail.rs `append_act`, `carry`, origin.rs).
   About 7 product lines; lean_check non-JS stood at its cap, 21,317 of
   21,317, and no honest cut was found beside it.
9. The room's network and listener (room.rs's three rows): room/owner.rs
   `serve` reads the host's network (`crate::network::now`) and binds a
   listener on its LAN address (`listen`), so a test of what the room
   decides crosses both. The design: the read as `Net::network` and the
   bind-and-serve as one `Net` method taking the room's `Router`, a
   `Wire`'s answering a set network and serving the router in this
   process. About 8 product lines (two trait methods, their impls
   moving the existing calls); not paid, at the cap as above.
8. Landed: the CLI's spawned `svrngs` is `crates/svrngs/tests/common/as_main.rs`,
   the test binary run again as `main` but meeting at one relay on 127.0.0.1
   per binary, n0's relays only while it is silent, as home_group.rs `dee_s_computer` was alone:
   `Program` (share, join_by_link), address.rs, name.rs and install.rs's
   tarball, a script that is it. No production seam. The 25 tests that
   reached n0's relays and lookup reach 127.0.0.1 alone (a probe with
   `lsof` saw the shipped binary dial eight addresses on 443 and 80 in
   8 s, as_main's none); R stays in their rows, a relay process still.
   The scenes' too: each person's svrngs is scenes/people.rs `program`,
   the scenes' binary as `main` through as_main.rs `installed`'s script
   (a script, since a scene clears the environment, and give and
   HolyArrs's driver run the same one off the `PATH` or by its path); it
   meets at the scene's relay and the binary's, both on 127.0.0.1, the
   binary's the browser harness's relay behind its TLS front (scenes/main.rs
   `svrngs`), since a link carries its issuer's home relay first and a
   phone's page over TLS reaches a relay over TLS alone. No
   scene needed what only the real binary does (install, release paths,
   launchd), so none stays on it; `SCENES_BINARY` still pins the product
   for a rehearsal, and the xenia worlds run the product as built.
   `SCENES_REMOTE=<name> <command>…` runs one person's svrngs by that
   command, the program and its args after (people.rs `elsewhere`), as
   a recorded run puts that person on another computer; unset, nothing
   changes, and no gate sets it.
   The mixed scene's Bo runs v1.13.3 the same way, its own test binary as
   its `main` through as_main.rs `installed_from` (`Scene::runs`), made
   from the tag by scenes/last-release.sh into `target/last-release/`
   (once a computer: kept by the tag's commit and key in the user's cache) or
   named by `SCENES_LAST_RELEASE`; with neither, the scene is never-ran.
   It is `#[ignore]`d, so the scenes step lists it ignored and never runs
   it: a release runs it by name, as DESIGN §7's recorded run. The mixed
   record scene's Bo runs v1.17.1 the same way (`last-release.sh v1.17.1`;
   `SCENES_LAST_RELEASE` names v1.13.3's alone), ignored and run by name
   too.
   Sampled with `lsof` over the scenes step's whole process tree
   (svrn-docs rings/demo/runs/flakes/2026-11-13): every scene's svrngs opened 421 sockets
   to loopback and 13 to this host's LAN address (night's room), none
   outside, and no person's log names an n0 host, where every one did
   with the shipped binary.

### Harnesses 3 and 4: the design

One rule for both: a trait only where the network meets the node
(RUST_ARCH 7, a network client), owned beside the transport, with one
impl in the product and its test impl in a test file; no `cfg(test)`
fork or test-only branch in product code. A test impl decides nothing:
what a member answers is the answer of the router the node serves, so
every refusal a test watches is the production route's, and nothing
second stands beside a decider.

**Harness 4, a member asked in this process.** The boundary is the one
the round, a removal's tell and the live lane already share: a request
to the computer a `Contact` names, its answer read whole
(`IrohTransport::fetch`). It is `iroh::Fetch`, one method, in iroh.rs.
`ring_sync::To` is `(&dyn Fetch, &Contact)` and `RailApi::transport` an
`Arc<dyn Fetch>`; the node hands its one `IrohTransport` to both.
- Production impl: `IrohTransport`, its `fetch` unchanged (the
  connection kept, one retry on a fresh dial, `ANSWERED_WITHIN`).
- Test impl: `iroh::tests::InProcess`, each key's router asked by tower
  `oneshot` with the asker's `Dialer` inserted as `IrohAcceptor`
  inserts it; a key it serves nothing for is `Unsent::NoPath`.
- What it does not claim, and where that stays: the acceptor's admit
  decision and the verified key (`accept`'s tests), a request riding a
  kept QUIC connection (iroh/tests.rs
  `a_request_rides_a_stream_of_the_one_connection_kept_to_the_member`),
  a dial's cap (`a_computer_that_answers_no_dial_is_asleep_within_the_cap`),
  folders syncing (`folders::a_change_by_any_member_reaches_another_s_directory`).
- `IrohTransport::send`, a streamed answer (the door's and origin's),
  stays concrete: hyper's `Incoming` has no in-memory constructor, and
  none of the units below needs it.

**Harness 3, a Door without a Host.** The door's one tie to a socket is
`Door::folders`, whose `Arc<Host>` holds a bound `Endpoint` beside the
transport; an `iroh::Endpoint` exists only bound. So the seam is the
Host's network half, not the door: `Host::endpoint` and
`Host::transport` become one owned value behind a trait at the same
boundary, which `tiers.rs` (relays added and removed, the home relay and
address watched), invite.rs and join.rs (the key, a link's dial),
play.rs, a folder's Blobs dial (`Folders::fetch`, a QUIC `Connection`
handed to iroh-blobs) and `Fetch` all read. Its production impl is the
endpoint and transport as they are; its test impl answers members by
`InProcess` and a Blobs get from the holder's own store, so a door,
a folder and the record's routes run with no endpoint. Owner: node.rs,
where `Node::start_every` builds the Host. Not a second decider for the
same reason as harness 4. Landed: the trait has fourteen methods; the operator raised the cap +90 for it after the economizing pass (2026-11-13), and it took 85. A Blobs get on the wire is served by the holder's own provider and events over an in-memory pipe, so the folder's per-get decision runs as served.

**A link's issuer on the wire.** A join redeems on a connection dialled
for it alone on `Alpn::Redeem` (redeem.rs `call`), which took
`Net::dial`'s QUIC `Connection`, so no join ran on a `Wire`. The seam is
one more `Net` method, `ask_once`: a request asked of a key on an ALPN on
a fresh connection, the answer's head and body. Production impl:
`IrohTransport`, the dial and `on_stream` as `call` had them, uncapped;
test impl: `OnWire`, the issuer's acceptor decision and router for the
asker's key, as `send` is answered. Paid for by one `add_known_peer`
body where two stood (iroh.rs), so the count does not move. What it does
not claim: a fresh connection's dial (`Net::dial`, kept for the UDP
door's datagrams) and the acceptor's close (`accept`'s tests).

**The tiers on the wire.** The tiers' decider (tiers.rs `check`,
`check_now`) asks the network two things: whether a relay answers, and
whether this endpoint is registered at one. Both are `Net`'s:
`Net::answers` (tiers.rs `answers` in `IrohTransport`) and `Net::homes`,
the relays registered at, as URLs, since iroh's `RelayStatus` has no
public constructor. On a `Wire`, `Wire::relay` says what each relay does
(`Relaying`: Up, Pings, Cut, Down), a computer's homes are the relays it
holds that are Up, it is online (`Net::online`) once it has one, and
`Node::on_wire_relayed` starts a node at a build's relay. A computer
`Wire::relay_only` names has no direct address: a dial reaches it only
at one of its homes that the contact names. relay_tiers' decisions and
relay_fallback's public-only group run there on a paused clock.
What it does not claim: iroh's own choice among relays held and its
registration (the dial at a relay not held, and the relay that carried
an action, kept over real relays).

### Units, in order

Largest share and flake history first. Each lands per the verification
contract above: the deterministic test first, watched failing on a plant
named in its commit, every original assertion kept, the old copy retired
or shrunk to its seam claim in a commit of its own, this ledger and the
map changed with it.

| # | Unit | Tests | Moves to | Needs |
|---|---|---|---|---|
| 1 | browser step: claims the map finds covered by laws and handlers. 19 of 54 retired: an alias in two zones, a fragment's open and its words, a lend's script at a phone's page, a lost post (6 rows); and 15 on the home page (unit 5). Kept on the home page, unit 5's; 21 whose node answers are claimed only under `crates/*/tests` (door, carried, surface, lend_origin, guests, relay_fallback, a removed dialer's admission, the issuer's `/ask`: harnesses 1-4); 8 on a browser mechanism (a real alias landing, the wasm's streaming, a signer frame's cookie, a worker's update, a relay move, Cache across a restart, Web Locks across tabs, clipboard and request log). Then 4 more, the page halves to `pages/opens.test.mjs` (Play's line, copy and Stop; the apps' account; a reader's key; a native arrival's flow and welcome), the node halves already tests/home.rs's, play.rs's and install.rs's; kept, each for a node act no test outside the browser holds yet (a stop at `/reaching` refused `unasked`, a stopped visit dropped from `visiting`, surface.rs `to`) or the browser's own (a cold bookmark's redirects, a frame's or form's headers, a saved page across a restart, Web Locks, layout). Then carried's 4 (5 rows): a line past the budget rewound, the next computer after a stop, a reader's writes refused, Money and Events at their origin, to `carried.test.mjs` (lend.js and sign.js cut from text) and `pages/carried.test.mjs` (each app's index.js over its index.html), their node halves tests/carried.rs's; kept, the policy, a font, the signer frame and its cookie, a phone dialling on over a relay, and five whose node half no test outside the browser holds (`check` in `/v1/lends`, what a yes serves, a phone's `/shelf`, `/reaching` with `sends`, `/svrngs-reads` at a carried label); those five's node halves since on the wire in tests/carried.rs, and sends' 2 (4 rows) retired, the home page's send tick to `pages/sends.test.mjs`, and the policy-blanked card, its words drawn there too. Then a new version's yes on both pages and a phone's bring (3 rows), to `pages/runs.test.mjs` (the home page's POST /runs; the phone's `yes`, `through`, `running` and `carry`). Then 4 more on the wire and in laws: a Stop at `/reaching` holding from the app's next request, a visit listed on every computer and ended by its host's Stop (both pages), a carried app's one open (tests/surface.rs, tests/carried.rs, `pages/opens.test.mjs`). Then the lend worker's 4: a worker whose keys are lost, a film through it, a computer that did not answer as a dark window, a socket open again, to `lend-worker.test.mjs` (lend.js, open.js, store.js and hand.js cut from text); kept, a worker stopped by a real restart with a CryptoKey read from IndexedDB, the wasm's streaming, a real navigation and Back, frame-ancestors, DecompressionStream, and a lent link's `x-svrngs-label` and `x-svrngs-pages: none`, which door/tests.rs `a_service_is_told_the_page_of_each_group_its_asker_stands_in` and door/main.rs's forged-identity test now assert, so that test retired too, its computer's words `pages/links.test.mjs`'s. Then the home page's 10 (11 rows): a limit, signing in, a removal told, two of one name, whose computer did not answer by key, WiFi, the door's cells as an order, the screen, an older computer on both pages, an invitation's link, to `pages/home-acts.test.mjs`, removal.rs reading the ask by first key and `removed` in `/v1/groups`, synced_tests.rs the changer by first key; kept, the folder opened in a real tab (OPENERS not injectable) and lending what runs here (the real port probe, harness 6). Then the group's page's 9 and one engine of a tenth (12 rows): a removal, every removal and ask, a refusal apart, a computer named by its person, the door and index, a founder's line, the link's computer first, a link with no relay, two groups, the computer's line in WebKit, to `pages/group-page.test.mjs`, PAGE composed and its read run through `pages/phone-core.mjs`, a fake runtime in the wasm's place; kept, the dial of a standing key over a real relay, a lend's cold address and its alias landing, and the 3.3 s bar over a relay. Then join_page's device link (1 row) to verbs/join.rs and a law in `pages/enter.test.mjs`; its two route races (2 rows) claim the page's race alone, web/src/lib.rs `reach` dialling every route at once, with no pure piece to split (the race is iroh's dials), two tests since a link carries two relays at most | 54 Then, under the operator's rule of 2026-11-13 (a test asserting a seam asserts only it), acts' 2 (2 rows) retired: the group's page's "What acts as you" to `pages/phone-acts.test.mjs`, its pass hand.test.mjs's; a phone's page past the rate to door/tests.rs (`Using`'s TooFast, `read_too_fast` taking the lender). Then keep_going's 5, each shrunk to its seam, a browser's endpoint over a relay it learned or a saved page's Cache across a restart: the meets kept to enter.test.mjs, the readiness words to `unready.test.mjs` (store.js `unready` cut from text), the house's computers to relay_fallback.rs and folders.rs; a service worker's update and a saved page's join at home are seams whole. Then publication's restart test and its child retired: the controls to `pages/publication.test.mjs`, the restart and resolver calls home/publication.rs's. Then 9 rows found their seam whole, each claim a browser's mechanism with its decisions in laws already, so said as seams: gzip's DecompressionStream, the home page's policy and layout, two tabs' Web Locks, the signer's frame and cookie in both, and the navigations' real headers and redirects in both (a cold bookmark's refusal words to session_tests.rs). Then opens' 4 retired: a carried app's reads at its origin to tests/home.rs `opens` (its service in-process, harness 2), the rest to surface.rs, carried.rs, door's, session_tests.rs and the laws the map names; left, the ignored read of a real Immich, since removed, as nothing ran it: what it read of Immich is the run crates/svrngs-node/src/programs/immich.txt records, and the rest is held where docs/seams.tsv's row says. Then 10 more as seams: a cold address and an alias in both, their words to `pages/among.test.mjs` (the alias's How this reaches you out of it), the lend worker's restart, a lent page's navigation and Back, the clipboard, and the three over a real relay with a bar (whoever's awake, through another's computer, dialling on). Then the home page's bring retired: what /shelf writes to tests/home.rs `shelf`, its page shelf.test.mjs's, House rules in a browser apps/house-rules/page.test.mjs's. Then the folder's open shrunk to a link's tab by keyboard and mouse, its opener to tests/home.rs `folder` (a planted opener on PATH, X). | `pages/enter.test.mjs`, `proxied.test.mjs`, `pages/home.test.mjs` | none |
| 2 | door, oidc, session, accept: pure rows and in-process routers. Landed for the door: `tests/door`'s 60 tests are 7 contained ones (bytes both ways, what the service and a member receive, each refusal family, live answers cut, what is lent, the authorize path, a newcomer through the ring), the rest `moved` in the map, their rules pure rows over explicit inputs and a rail on a tempdir (`door/tests.rs`, `oidc/tests.rs` with the token route by oneshot, `node/tests.rs`, `lend/tests.rs`) | 68 | door.rs pure functions, `door::router` | harness 1, then 2, 3; the live cuts and the limit's window, 7 |
| 3 | n0 out of the gate. Landed: the CLI's 25 and the scenes' 20 (harness 8); the internet's one contained test is `tests/internet.rs`, check.sh's `internet` step, the shipped binary met at svrngs's relay by a second computer; `tests/shipped.rs` pins `reach(SHIPPED)` and n0's behind it with no socket | 45, 0 left | a relay on 127.0.0.1; n0 in its own step | harness 8 (landed) |
| 4 | the node's unit tests that dial (ring_routes, ring_sync, rail, iroh, blob); ring_routes' 7 landed, asked in-process; ring_sync's 8 landed, the exchange over harness 4 (`ring_sync/tests/in_process.rs`); rail's 3, `RailApi` over it; the node's 6 that start a node and blob's 2, each node on a `Wire` (harness 3, `Node::on_wire`), a visit asked of the node's own acceptor by `Wire::ask_as`, the write's two rounds still settled by a 200 ms quiet window (C); blob's third, a fetch riding the kept connection, Q's own and kept over QUIC. Then iroh's ten-second bound, `whole` on tokio's paused clock (iroh/tests.rs `an_answer_whose_body_never_ends_is_slow_at_ten_seconds`). Left: iroh's 6 and guest's 2, Q's own seam, a dial's cap and the not-admitted close among them | 36, 9 left | routers by oneshot with a `Dialer`; transport | harness 1, 4 (landed: `iroh::Fetch`, `iroh::tests::InProcess`) |
| 5 | pages and the browser step's home-page tests. 29 retired to `pages/home.test.mjs`: 15 of the browser step's 23 (its words, the ask, the door, removals, refusals, the folder, the terminal line, links, the address and its Copy, a pasted link, two Trips, an unreadable room and register, the slowest computer as an order) and 14 of the pages step's 36 (what was done said once; five answers said once a press; a lapsed session at Leave and at an ask; WiFi opened in one foot; a folder opened twice; a group made, a group joined, each said read until it is, and Play in two lists, its page-home-rooms module gone). `the_home_page_says_what_it_is_for` shrunk to B's contained test: loaded under its policy with no page error, June's first look, look.css. Left, 7 browser tests, each asserting a node act only `crates/*/tests` or a socket also hold: a lend's declaration gone (limit) or holding its secret (sign-in), a removed computer told, a link's issuer, the room served on this WiFi, a planted opener and a tab by keyboard and mouse, ports probed. Then 19 of the pages step's 22 to `pages/again.test.mjs`: 12 on the home page over the twin (a Stop and a refused Stop, a yes from another tab, a lend from what runs here, three changes, the secret kept, a bring in the index and beside its button, a group joined, a guest's Stop, the door judged again, ten screen ticks on a held clock), 7 on the phone's page composed as web/app.js composes it (a guest at their link, a 5 s visit and an ended one on a held clock, a bring in the index and beside its button, full now on coming back, a refused yes); their node halves each named in the map. Left, 3 pages tests, each the browser's: a line kept in IndexedDB across a real reopen, the computer's line under its policy with Chromium's clipboard, a read again through the wasm endpoint the page bound; the first and the last of these claim their seam alone (seams.tsv `seam`), their words and decisions the laws' | 59, 30 left, one of them B's contained test | Node laws over the composed home page | harness 5 (landed); harness 7 for the clock, 1-4 for node acts |
| 6 | folders, carried, record_api, removal, surface, group_not_mesh, kept, canaries, relay_*. Landed: record_api's loopback refusal, its `RailApi` over a `Fetch` that reaches nobody (harness 4); folders' 26 on one `Wire` (harness 3), Q's contained test kept there, then the five whose holder a test scripts, its key a `Wire::holder` answering on in-memory pipes (two keep C: a part's pause and the retry on the wall clock, the store importing off the runtime); carried's 27, a key's raw HTTP at a computer asked by `Wire::ask_as` (on_wire.rs `bridge_as`), four still P by their lent service's loopback port (harness 2) and Taste by hand on a real llama-server; record_api's 10 more, then its last 2 with no socket, the listener's guard over literal addresses (the trust floor's gate, its name kept) and the token beside the api file (the port bound to surface's api-file test); removal's 9, a computer one cannot reach said by `Wire::part`; surface's 7, a computer that answers no dial said by `Wire::asleep` (its 3 s bar since on tokio's paused clock), the `api` file and the port it names kept over QUIC, that test shrunk to them, `/v1/groups`' exact row on the wire; group_not_mesh's 4, a stranger's and another group's member's dial by `bridge_as`, an address never told by `Wire::part`; canaries' 2, their computers on the wire, each record API on a loopback listener its `api` file names (`Node::on_wire_listening`), since the canary is a Node process (P and C kept). home's 20, the home page asked of its routes as a browser asks it (on_wire.rs `Browser`): seven now deterministic; twelve keep P, by a lent service its door dials (harness 2), a key's or account's try at its service, the port probe and scan (harness 6), or the join resolver's stub (`publication.rs` `send` takes no send, a product change); the link before a home stays on QUIC and two relays, its claim the wait for iroh's home report. kept's restart, Ana's node dropped and started again over her data dir, once node.rs `Stop` ended a node's folders and shut their store with it. Left: kept's 2 others, a member process stopped by SIGTERM and `kill -9` (the store's durability across a real kill) and a path iroh drops after a restart on a new port (Q's own) | ~134, 106 done Then home's 3 whose P was a lent service, its stub answered in this process (`head_on`, harness 2): a limit, svrngs's own answers to a page, the home page answering only itself; deterministic. | in-memory transport and holder | harness 3, 4 |
| 7 | CLI: share, new, install, join_by_link, tcp, udp, meet, relay, remove, play, address. Landed: address's second bare command, its svrngs running here stood in for by the data dir's lock and its api and token files, so no node runs (X alone). Then join_by_link's 10 to `tests/verbs/join.rs`, `cli::join_group` and `cli::link_to` called on one `Wire` and the issuer asked by `Net::ask_once` ("A link's issuer on the wire"); kept, `join` asking the svrngs running here (a real process over a relay on 127.0.0.1) and an older build's 404 at a socket, each `ask_running`'s. Then new's 5 and share's 3 to `tests/verbs/new.rs` and `tests/verbs/share.rs` (groups made and linked, the bare command's address, a lend's audience), a port's probe handed to `share::lend_of`; kept, a page's host asked whether it serves every name (`checked_page`, a listener), and share's lends reached through a door, its runs and its prompts (a process, a socket). Then meet's 2 and leave_page's 2 to `tests/verbs/meet.rs` and `tests/verbs/leave.rs` (a keeper's `link --relay` and a member's fold; a leave and a handed-on keeper's cut reaching a computer that was off, its place on the wire closed); kept, a join with every relay down, a public relay lost, `link --relay` asked of a running svrngs, and the home pages in a browser. Then install's 8 to install.rs's `line`, install.sh over the page's files by a `curl` stub on PATH, svrngs a stand-in that starts no node (X alone): both sum refusals, the platform's, a relay's plist and unit, the profile's PATH line, Give's agent and unit, and `restart`, this build's svrngs asked it alone; kept, 8 whose claim is the real svrngs running: a founder's line and the line run twice (it joins, keeps, opens and redeems a session), a refused join's restart (svrngs's refusal and identity), a hand-started svrngs's lock, a native arrival's one Admit, another browser's refusal page and redeem, and `new` and `join` placing the folder (no install.sh). Then four bars of "within N s, rounds 60 s apart" on the wire held to tokio's paused clock (`start_paused`), which moves only when every task waits, so each is an order before any timed round: verbs/join.rs's newcomer, record_api's woken round, removal's three tellings, node/tests.rs's settled rounds. Then home_group's two home-page tests (4 rows) and the driver they ran Dee's svrngs by: the node's half to `tests/verbs/home.rs` (home.rs `found`, `link`, `asked` and `join` asked as the page asks them on one `Wire`; `svrngs new` as `serve` runs it), the page's to two laws in `pages/home.test.mjs`; home_group.rs keeps its one deterministic test. Then the command's asks of svrngs running here through `cli::Here` (cli.rs; the product's is the data dir's `PathBuf`, the HTTP ask; tests/verbs/main.rs `Running` answers by the node's routes in this process), `cli::answer` being `run` less its print: remove's 2 to `tests/verbs/remove.rs`, `NotRunning` by the product's `Here` over a data dir that wrote no API; join_by_link's 2 (a join while svrngs runs, an older build's 404 by a router with no route), meet's `link --relay` and share's `--folder` to `tests/verbs`, the lock held as svrngs running holds it; install's `open --print` to `tests/verbs/open.rs`, the refusal page and the open's redeem asked of the node's routes. Then `Here` probes a lend's port and asks its lender at the terminal (`listens`, `prompt`, the product's `share::listens` and stdin as they were): share's sign-in, own-accounts, 4533 and a group's programs file to `tests/verbs/share.rs`, svrngs running, nothing bound or typed. name's one on the wire, `cli::user_name` under `USER` as given. Then leave_page's last two (4 rows), its home pages in a browser: the node's half to `tests/verbs/leave.rs` (a leave asked as the page asks it, held as a leave on Sam's computer, at an old lend address and at a new link; a leave reaching the leaver's other computer off, on and off), the pages' to two laws in `pages/home.test.mjs`; leave_page.rs is gone. Then update's 5, the page's files read by a `Get` (update.rs `check_by`, `apply_at`; `fetch` the product's), no socket, its lines paid in update.rs itself. Left: each other row's pure part sits inside a function that does I/O (a lender told by `eprintln`, a readers' sign-in at the lent service, `checked_page`'s fetch, `start`'s `$HOME` places, `restart`'s service query, `relay::spawn`'s admission, Play's owner binding as it reads), so its split is a product change, each waiting on a cut: the count is at its cap (21,311 of most 21,317 at ccc13c6f) | ~95, 31 done | `src/*_tests.rs` over the parts that print and decide | harness 8 (landed), small splits per row |
| 8 | scenes and holyarrs; H8's list of WebKit's messages replaced by whose page each step leaves (`web/tests/leaving.mjs`). Not shrunk yet: a scene is one test whatever it asserts, so a shrink moves no count; where a scene's claim has a deterministic home it is the apps' tier already (pantry, doc, events, canon, give's fold), and the rest wait on a harness the map names (a removal's stream cut on an in-process node, a WebSocket through the door, an in-process two-node record, a Jellyfin answers fixture). Their svrngs meets at relays on 127.0.0.1, n0's relays only while those are silent (unit 3) | 20 | handlers and fixtures; one scene per daemon stays | none for W; the rest as the map says |
| 9 | give's keeper, check and machine; landed: tests/fake answers as podman, svrngs's command and the record API do, `Keeper` is driven a round at a time at a set `now` (keeper.rs), `check` runs in process; keep.rs retired | 20, 1 left: check.rs's podman test, the contained one | fakes of Podman and the clock | none |

### Owed

- Nothing: the citation of `tests/door/main.rs:56` owed here is gone from
  `docs/DESIGN.md` since d779b190, and `docs/PLAN.md` cites :59.
