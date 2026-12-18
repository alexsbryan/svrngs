#!/usr/bin/env bash
# The definition of done for svrngs (AGENTS.md). Each step reports passed,
# failed or never-ran, and the script exits 1 if any step failed or never ran:
# a step that never ran is owed, never counted as a pass.
set -u
cd "$(dirname "$0")/.."
# SVRNGS_ONE=<step>: this check.sh runs that one slow step, as
# scripts/schedule.py runs each (below); the run's notes, its cleaning and
# its board are the check.sh's that started it.
one=${SVRNGS_ONE:-}
# One check a checkout: two whole runs 28 s apart in one worktree emptied each other's scenes (2026-12-10; docs/CHECKS.md).
[ -n "$one" ] || { mkdir -p target && exec 9<>target/check.lock && python3 scripts/one_check.py take $$; } || exit 1
# One Node, .nvmrc's (scripts/tests/test_node.py). A shell whose node is
# another gets nvm's copy of it, where nvm has one, and is told: the check
# and the commit hook read the same from any shell, with nothing to set.
node --version 2>/dev/null | grep -q "^v$(cat .nvmrc)\\." || { bin=$(ls -d "${NVM_DIR:-$HOME/.nvm}"/versions/node/v"$(cat .nvmrc)".*/bin 2>/dev/null | tail -n 1); [ -z "$bin" ] || { PATH=$bin:$PATH; echo "note       node: $bin, as .nvmrc names, since this shell's is another"; }; }
git config core.hooksPath .githooks # every clone that runs this gets the hook
# The conformance canary holds about 250 files open at once (six tests, three
# nodes each, in one process), so under launchd's soft limit of 256
# (`launchctl limit maxfiles`) it fails by the launcher, not the code: raised
# here, said, so a run reads the same from any shell (sup-1-app-named).
soft=$(ulimit -n)
ulimit -Sn 10240 2>/dev/null || ulimit -Sn "$(ulimit -Hn)"
[ -n "$one" ] || echo "note       open files: $soft, raised to $(ulimit -n)"
# Awake while this runs, on a Mac: an idle Mac slept 3.16 h of a run on
# 2026-10-30 (`pmset -g log`), its steps going on only in the dark wakes, and
# `tests` said "passed (10396 s)" against a limit of 1535 s, since a step's
# limit is a `sleep`, which stops while the Mac sleeps, and its time is
# $SECONDS, which does not. Idle sleep only: a closed lid on battery still sleeps.
[ -n "$one" ] || ! command -v caffeinate >/dev/null || { caffeinate -i -w $$ & echo "note       kept awake while this runs (caffeinate, pid $!)"; }
failed=0
[ -n "$one" ] || unset SVRNGS_STEPS SVRNGS_TESTS SVRNGS_RUN  # set only by --touched, below, or --steps
# `--steps <names>`: those steps alone, a name a line, as a CI shard runs
# (scripts/ci/tier.sh); an argument, so the environment never shrinks a run.
[ "${1:-}" != --steps ] || export SVRNGS_STEPS=$2
# A whole run notes its verdict on its commit as it ends (scripts/verdicts.py
# `note`; DESIGN §7, "A computer updates only from a signed release"): HEAD
# as it begins, where no tracked or untracked file differs from HEAD.
[ -n "$one" ] || [ -n "${1:-}" ] || ! python3 scripts/verdicts.py clean || whole=$(git rev-parse HEAD)
# Each step's time limit, so a hung step fails in minutes, not when the
# loop's budget ends (capability-step-limit: `app laws` held 2h35m, its
# runner kept open by a page test's server). The limit is 5 times the step's
# slowest passing run in the capability queue's 14 gates (2026-10-23 to
# 2026-10-24; svrn-docs rings/demo/runs/step-limit/2026-10-24/README.md): those runs spread
# up to 2.7 times (scenes, 204 to 544 s) with the host's load, and 5 leaves
# room past the slowest seen while ending a hang in about 45 min at most. Every
# step not named passed in at most 59 s there (app laws), so has 300 s.
# `playback`, new on 2026-11-12, has no queue's gates behind it: with the
# night scene's playing in it, it took 225 s on the Mac that day
# (svrn-docs rings/demo/runs/flakes/2026-11-12/mac/night-playback-step.log), so 225.
# `upgrade`, new on 2026-11-27: 33 s warm and 99 s after a product change
# on the Mac, but cold it builds v1.13.3 (3 min 29 s that day) and this
# build in target/upgrade/ first, so 240.
# `group of 25`, new on 2026-11-30: on the Mac that day four of its tests
# passed in one run in 73 s and the admitter away took 33 s alone
# (svrn-docs rings/demo/runs/group-of-25/2026-11-30/README.md), about 106 s, so 120 until
# a gate's runs set it. A limit covers the step's build in a fresh checkout:
# 2026-12-01 on the Mac three ended at theirs still building (the release
# build, the stock relay, v1.15.0), so 240, 240 and 480 for those.
# `mixed releases`, new on 2026-12-04, builds v1.17.1 from cold as upgrade
# builds v1.13.3, then plays two scenes, so upgrade's 480 until a gate's
# runs set it.
# `linux host`, new on 2026-12-04: in the gate image on the Fedora box it
# passed in 48 s, and 88 s with svrngs-node built again; its `-p` builds
# after the workspace's tests were built took 98 s that day (svrngs 60 s,
# svrngs-node 25 s, give 9 s, carried 4 s), so 140.
# `podman forwarder`, new on 2026-12-04, is a guess until a gate's runs set
# it: svrngs-node's lib tests built after the workspace's, about 25 s as
# linux host's were, then busybox pulled the first time and two containers
# each waited on up to 10 s, about 60 s; twice that for a colder build, 120.
# `mac images`, new on 2026-12-05, is a guess as podman forwarder's is:
# the same build, then busybox pulled and its agent started, answering,
# stopped and removed, each waited on up to two minutes; 120.
# `mac upgrade`, new on 2026-12-05: v1.18.0's Keeper built from a cold
# target/last-release in 27 s on this Mac, and the test ran in 12 s, so
# the same build as mac images' and 120.
# `acceptance` builds the last release when nothing has, as upgrade does:
# in the touched tier on GitHub's runner (run 47625878483) it was still
# building v1.18.0 at 300 s, and took 254 s in the whole tier once upgrade
# had built it, so upgrade's 480 until a gate's runs set it.
# `clippy` on a cold build, in the gate image on GitHub's 4-core runner
# (2026-12-05, trial run 47566441068): 225 s in the touched tier, and still
# running at the 300 s the whole check gave it, so 240 until a runner's
# board sets it (docs/CHECKS.md, "Pull requests").
slowest() { case $1 in clippy) echo 240 ;; tests) echo 307 ;; upgrade | "mixed releases" | acceptance) echo 480 ;; "ceiling canary" | "joining in a browser") echo 240 ;; browser) echo 246 ;; scenes) echo 544 ;; "conformance canary") echo 178 ;; playback) echo 225 ;; "group of 25" | "podman forwarder" | "mac images" | "mac upgrade") echo 120 ;; "linux host") echo 140 ;; *) echo 60 ;; esac; }
# A step whose test could judge nothing of its claim, its seam silent
# before any of our code ran (the `internet` step: the relay not answering),
# writes why to target/could-not-judge/<step>.step, which `step` removes
# before the step runs, and the directory is emptied before the slow steps
# (below), its tests' lists with it: the step is said could-not-judge with it,
# never passed, and the gate does not fail on it. A test that never ran its claim, what it needs
# not here (a model: crates/svrngs-node/tests/common/model.rs), writes what
# was missing and how to get it to target/never-ran/<step>.step, removed with
# it: that step is said never-ran and the gate fails on it.
# Each step runs in a process group of its own (set -m), ended whole at its
# limit and when it ends, so no server or browser it started outlives it
# (Playwright's browsers close as their driver is told TERM); the loop's
# TERM, or a Ctrl-C, is passed on to the step running.
set -m
trap 'kill -TERM -${running:-} -${watch:-} -${sampler:-} 2>/dev/null; exit 1' INT TERM HUP
# Each verdict a row of target/scoreboard/runs.tsv, which git ignores, and
# each reading a row beside it: a test's `TIMING <test> <what> <s>s (line
# <bar>s)`, for a time it no longer asserts, as its helper keeps it in
# target/timings/<step>.txt (a passing Rust test's output is not shown),
# and the ceiling canary's CEILING line from the step's output. Its columns: the run's start (UTC), the
# commit, the host, the 1-minute load at the step's end, the name, the
# verdict or `reading`, the seconds, a reading's own line if it gives
# one, and a step's cost: the processor seconds (user and system) of what it
# ran, as this shell's `times` counts its waited children; its peak memory
# in MiB, the resident size of its process group summed; and its peak cores,
# the group's processor seconds over seconds across 10 s. The two peaks are
# from ps's reading of the group every 2 s (scoreboard.py `peaks`), so a
# briefer peak can go unseen. scripts/scoreboard.py reads it (docs/CHECKS.md,
# "The scoreboard").
export SVRNGS_RUN_BEGAN=${SVRNGS_RUN_BEGAN:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}
run_began=$SVRNGS_RUN_BEGAN
[ -n "$one" ] || rm -rf target/timings; mkdir -p target/scoreboard
# A step SVRNGS_STEPS leaves out is said so: the touched tier's (`--touched`,
# below; scripts/touched.py says why), or a CI shard's (scripts/ci/tier.sh).
planned() { [ -z "${SVRNGS_STEPS+x}" ] || printf '%s\n' "$SVRNGS_STEPS" | grep -qxF "$1"; }
# Past the cheap steps a step is declared, a line of the queue $queued for
# scripts/schedule.py, with `alone` (nothing of the gate beside it) and
# `after` (once another has ended), and runs in a check.sh of its own,
# SVRNGS_ONE, where it alone is reached and the checks after it run.
reached() { if [ -n "$one" ]; then [ "$1" = "$one" ]; else [ -z "${queued:-}" ] && planned "$1"; fi; }
alone() { [ -z "${queued:-}" ] || printf 'alone\t%s\n' "$1" >>"$queued"; }
after() { [ -z "${queued:-}" ] || printf 'after\t%s\t%s\n' "$1" "$2" >>"$queued"; }
step() {  # step <name> <command...>
  if [ -n "${queued:-}" ]; then
    if planned "$1"; then { printf 'step'; printf '\t%s' "$@"; echo; } >>"$queued"; else echo "not run    $1: SVRNGS_STEPS leaves it out (scripts/touched.py above, or a CI shard: scripts/ci/tier.sh)"; fi
    return
  fi
  reached "$1" || return
  local name=$1 began=$SECONDS verdict left limit=$((5 * $(slowest "$1"))) status watch mib cores unjudged="target/could-not-judge/$1.step" unran="target/never-ran/$1.step"; shift
  # A step's notes are its own run's alone. One an earlier run left (a bare
  # `cargo test` writes tests.step, unjudged.rs) said a step run by
  # SVRNGS_ONE could-not-judge where it passed (2026-12-03), and
  # the cheap steps run before the whole run empties the notes, below.
  rm -f "$unjudged" "$unran"
  # Only an unfiltered tests step covers every operation. Each run starts without receipts.
  local SVRNGS_CASES
  if [ "$name" = tests ] && [ -z "${SVRNGS_RUN:-}" ]; then
    SVRNGS_CASES=$(mktemp -d "$PWD/target/contract-cases.XXXXXXXX") || exit 1
    export SVRNGS_CASES
  fi
  git ls-files --others --exclude-standard >/tmp/svrngs-check.$$.untracked
  times >/tmp/svrngs-check.$$.cpu
  # Without fd 9, the lock, so it goes when this shell does, whatever a step leaves running (docs/CHECKS.md).
  SVRNGS_STEP=$name "$@" 9>&- >/tmp/svrngs-check.$$ 2>&1 & running=$!
  (sleep "$limit"; kill -TERM -$running) 2>/dev/null 9>&- & watch=$!
  (while kill -0 $running; do date +'at %s'; ps -axo pgid=,pid=,rss=,time= | awk -v g=$running '$1 == g { print $2, $3, $4 }'; sleep 2; done) >/tmp/svrngs-check.$$.ps 2>/dev/null 9>&- & sampler=$!
  wait $running; status=$?; { kill -TERM -$watch -$sampler; kill -TERM -$running && sleep 2; kill -KILL -$running; } 2>/dev/null
  times >>/tmp/svrngs-check.$$.cpu
  # A file git doesn't ignore, new in the checkout since the step began, fails it: a program a test starts runs in a
  # folder of its own (an empty `oom`, left by a container's conmon started in crates/svrngs, Fedora gate, 2026-12-05).
  left=$(git ls-files --others --exclude-standard | grep -vxFf /tmp/svrngs-check.$$.untracked)
  [ -z "$left" ] || { printf 'left in the checkout as it ran, by it or a step beside it (a program a test starts belongs in a folder of its own):\n%s\n' "$left" >>/tmp/svrngs-check.$$; status=1; }
  read -r mib cores < <(python3 scripts/scoreboard.py --peaks /tmp/svrngs-check.$$.ps)
  # A failed test docs/seams.tsv calls fragile is run again alone, once: passing there, the step is could-not-judge with
  # the test named, never passed; any other failure stands (scripts/again.py; docs/CHECKS.md, "A fragile test is run again alone").
  if [ $status != 0 ] && [ -z "$left" ] && ((SECONDS - began < limit)); then
    SVRNGS_STEP=$name timeout "$limit" python3 scripts/again.py "$name" /tmp/svrngs-check.$$ "$@" 9>&- >/tmp/svrngs-check.$$.again 2>&1 && status=0
    cat /tmp/svrngs-check.$$.again >>/tmp/svrngs-check.$$
  fi
  if [ -n "${SVRNGS_CASES:-}" ]; then
    python3 scripts/contract.py --cases "$SVRNGS_CASES" >>/tmp/svrngs-check.$$ 2>&1 || status=1
  fi
  if [ $status = 0 ] && [ -s "$unran" ]; then verdict=never-ran; echo "never-ran  $name ($((SECONDS - began)) s): $(cat "$unran")"; failed=1
  elif [ $status = 0 ] && [ -s "$unjudged" ]; then verdict=could-not-judge; echo "could-not-judge $name ($((SECONDS - began)) s): $(cat "$unjudged")"
  elif [ $status = 0 ]; then verdict=passed; echo "passed     $name ($((SECONDS - began)) s)"
  elif ((SECONDS - began >= limit)); then verdict=failed; echo "failed     $name: still running at its limit of $limit s, so it and all it started were ended; its last output:"; tail -n 20 /tmp/svrngs-check.$$ | sed 's/^/           /'; failed=1
  else verdict=failed; echo "failed     $name ($((SECONDS - began)) s)"; sed 's/^/           /' /tmp/svrngs-check.$$; failed=1; fi
  awk -v OFS='\t' -v run="$run_began" -v commit="$(git rev-parse --short HEAD)" -v host="$(hostname -s)" -v load="$(uptime | sed -E 's/.*averages?: ([0-9.]+).*/\1/')" -v name="$name" -v verdict="$verdict" -v took=$((SECONDS - began)) \
    -v cpu="$(awk 'function s(t) { split(t, m, "m"); return m[1] * 60 + m[2] } NR == 2 { b = s($1) + s($2) } NR == 4 { printf "%.1f", s($1) + s($2) - b }' /tmp/svrngs-check.$$.cpu)" \
    -v peak="${mib:-}" -v cores="${cores:-}" '
    BEGIN { print run, commit, host, load, name, verdict, took, "", cpu, peak, cores }
    FILENAME != ARGV[1] && /^TIMING / { s = $0; sub(/^TIMING /, "", s); sub(/ WARNING.*/, "", s); bar = ""
      if (match(s, / \(line [0-9.]+s\)$/)) { bar = substr(s, RSTART + 7, RLENGTH - 9); s = substr(s, 1, RSTART - 1) }
      if (match(s, / [0-9.]+s$/)) print run, commit, host, load, substr(s, 1, RSTART - 1), "reading", substr(s, RSTART + 1, RLENGTH - 2), bar }
    sub(/^CEILING idle round at 25 x 10,000: /, "") { print run, commit, host, load, "ceiling idle round", "reading", $0 + 0, "" }' /tmp/svrngs-check.$$ "target/timings/$name.txt" 2>/dev/null >/tmp/svrngs-check.$$.rows
  # Added in one write, as steps running at once each add theirs.
  cat /tmp/svrngs-check.$$.rows >>target/scoreboard/runs.tsv
}
step "principles pinned"  python3 scripts/principles_check.py
step "lean and RUST_ARCH" python3 scripts/lean_check.py
# What a page or a socket may do, held to its one home, scripts/trust_floor.txt
# (svrn-docs rings/current/WHAT_RUNS_AS_YOU.md §4; canon-floor).
step "trust floor"        python3 scripts/trust_check.py
# What a person types and reads of the command, each change since the last
# release on the record (docs/CHECKS.md, "The interface's record").
step "interface"          python3 scripts/interface_check.py
step "advisories"         python3 scripts/advisories.py
step "app nouns gate"   python3 scripts/vocab_check.py --self-test
step "app nouns"        python3 scripts/vocab_check.py
# Each ignored test run by what its reason says, or ignored for a reason
# its rule holds, and each crate and package built by a step
# (scripts/reach.py; docs/CHECKS.md, "What the gate reaches").
step "reach"            python3 scripts/reach.py
# Every JavaScript file but what is vendored or recorded, as .oxlintrc.json
# says, by oxlint as web/package.json pins it: a page that does not parse
# fails here in a second, not minutes on as a browser's timeout (keys-names:
# Money's page from bb8d4a3e to 7dfc59c6 declared `said` twice). Without it installed
# the step fails naming the install, never skipping.
step "lint" sh -c 'test -x web/node_modules/.bin/oxlint || { echo "oxlint is not installed here: npm ci --prefix web"; exit 1; }; web/node_modules/.bin/oxlint'
# The same files, as oxfmt lays them out (.oxfmtrc.json), so how a line looks
# is the formatter's and never a way to fit a budget (svrn-docs rings/ralph/next/js/CHARTER.md,
# "Why"): each file it would change is named. Not installed fails, as lint.
step "format" sh -c 'test -x web/node_modules/.bin/oxfmt || { echo "oxfmt is not installed here: npm ci --prefix web"; exit 1; }; web/node_modules/.bin/oxfmt --check "**/*.{js,mjs,cjs}"'
# Isolated Node contracts: no browser, native build or service. The catalog
# refuses an empty tier; *.integration.test.mjs has its own step below.
step "page laws" node web/tests/run.mjs unit
step "rustfmt"  cargo fmt --all --check
# No comment in a tracked Rust file is over 150 characters (AGENTS.md 3; docs/CHECKS.md, "Comments").
step "comments" cargo xtask comments
# Each file in .github/workflows parses as YAML: windows-probe.yml did not from 89e524d59, and GitHub failed every push to main.
step "workflows" cargo xtask workflows
# The app contract's Rust and JavaScript are what contract/svrngs.yaml makes now (docs/CHECKS.md, "The app contract").
step "contract" cargo xtask contract --check
# Each released app contract frozen; the number moved with the document; a break, by oasdiff and svrngs's own rule,
# said and taking the next major; each deprecation with its migration (docs/CHECKS.md, "The app contract's releases").
step "contract history" python3 scripts/contract.py
# The scripts' own laws (scripts/tests: advisories, the touched tier's plans,
# one Node: what the gate runs and every ask for it, .nvmrc's; the interface's record; the app contract's releases;
# the scoreboard; the slow steps' scheduler;
# what the gate reaches; a whole run's verdict on its commit; what a release
# leaves out of the tree it builds; a pull request's report; which canon areas close).
step "script laws" python3 -m unittest scripts.tests.test_advisories scripts.tests.test_touched scripts.tests.test_node scripts.tests.test_interface_check scripts.tests.test_contract scripts.tests.test_scoreboard scripts.tests.test_schedule scripts.tests.test_reach scripts.tests.test_verdicts scripts.tests.test_lean_check scripts.tests.test_pr_report scripts.tests.test_again scripts.tests.test_ci_tier scripts.tests.test_canon_close
# All of the above takes under a minute, but for lean_check's first run in a
# checkout: its cargo check of what the release builds into target/lean-check
# took 53 s cold on an M-series Mac under load, then 0.3 to 4.4 s (2026-12-05).
# A failure there is one the rest cannot
# change, so it ends the run; `--fast` stops here always (.githooks/pre-commit).
if [ "$failed" != 0 ] || [ "${1:-}" = --fast ]; then exit "$failed"; fi
# `--touched [base]`: only the steps below a change since `base` can reach,
# by scripts/touched.py, which says why each runs. Never the gate before a push.
if [ "${1:-}" = --touched ]; then plan=$(python3 scripts/touched.py "${@:2}") || exit 1; eval "$plan"; fi
# What a step could not judge, and the conformance canary's verdicts: kept
# from this check alone.
[ -n "$one" ] || { rm -rf target/could-not-judge target/never-ran target/conformance target/playback target/scenes/night_played-*; queued=/tmp/svrngs-check.$$.queue; : >"$queued"; }
# Actual Redis/Lua lifecycle and WebKit/CSS evidence, never replaced by fixtures.
step "page integration" ${SVRNGS_RUN:-} node web/tests/run.mjs integration
# Then the test targets `cargo test` skips (`test = false`), which
# --all-targets leaves out and a glob of names reaches.
step "clippy"   sh -c "cargo clippy --quiet --all-targets -- -D warnings && cargo clippy --quiet --workspace --test '*' -- -D warnings"
# The canaries, browser, joining and conformance targets are `test = false`
# (crates/svrngs-node/Cargo.toml, crates/svrngs/Cargo.toml), so each runs
# once, in its own step below, and not again here.
step "tests"    ${SVRNGS_RUN:-} cargo test --quiet --no-fail-fast ${SVRNGS_TESTS:-}
# The canaries (DESIGN §5), by name: the apps that keep the infra general.
step "canaries" cargo test --quiet --workspace --test canaries
# The ceiling's canary (DESIGN §5, "The canaries"; PLAN §4, "The ceiling";
# ceiling-4), the one scale number held here: at 25 x 10,000 an idle round's
# account exactly, in release, by name. Its processor time is a reading
# against 0.1 s, printed, WARNING when its median or cheapest is over.
step "ceiling canary" cargo test --release --quiet -p svrngs-node --test scale -- --ignored --exact an_idle_round_is_under_the_ceiling --nocapture
! reached "ceiling canary" || grep -h '^CEILING' /tmp/svrngs-check.$$ | sed 's/^/           /' | grep . || { echo "never-ran  ceiling canary: no CEILING reading, so no test of that name ran"; failed=1; }
# The group of 25 (svrn-docs rings/current/RING_OF_25.md §3; docs/CHECKS.md,
# "The group of 25"): 25 real nodes in one process over loopback, 5 of them
# asleep, in release beside the ceiling canary, whose build it shares; each
# workflow a test in scale.rs, by name. A join heard by every awake computer
# after its admitter's one round (W1), with C3, its exchanges one per awake
# computer but the admitter, and C4, an idle step of everyone moving no act;
# a join with its admitter away right after it, every awake round moving no
# act until the admitter is back, then heard by all after its round (W2);
# a woken computer listed by every awake one after its own round (W3); a lend
# read by every awake computer after one round, and its end (W4), with C1, a
# read's asks N - 1, and C2, its connections 2 an awake computer; a removed
# member answered by no awake computer after the remover's round (W5).
# Counts are asserted, never times or bytes: each test prints its RING
# reading, said here, passed or failed. Every round is one the test runs,
# each computer's own loop stopped, so C3 counts those, not the rounds a
# stored act wakes in the product (node.rs `on_write`). A home page on a
# real group of 25 (W6) is the browser step's (browser/group_of_25.rs).
step "group of 25" cargo test --release --quiet -p svrngs-node --test scale -- --ignored --exact --nocapture --test-threads=1 a_join_is_heard_by_every_awake_computer_after_its_admitter_s_round a_join_with_its_admitter_away_reaches_every_awake_computer_in_its_round_on_return a_woken_computer_is_listed_by_every_awake_one_after_its_round a_lend_and_its_end_are_read_by_every_awake_computer_after_one_round a_removed_member_is_answered_by_no_awake_computer_after_the_remover_s_round
! reached "group of 25" || { [ "$(grep -c 'RING {' /tmp/svrngs-check.$$)" = 5 ] && grep -ho 'RING {.*' /tmp/svrngs-check.$$ | cut -c1-400 | sed 's/^/           /'; } || { echo "never-ran  group of 25: not five RING readings, so not every test of its names ran"; failed=1; }
# The page (PLAN §4, U4): its crate is a workspace of its own, for wasm.
step "web rustfmt and clippy" scripts/build-web.sh --lint
# The other crates and the package that are workspaces of their own, which
# nothing else builds, each in a target of its own under target/: a target
# two checkouts share runs the first one's binaries. House rules' wrapper
# of canon-core, held to rustfmt and clippy for its wasm against canon at
# its pin (apps/house-rules/build.sh, its target/canon/); and Doc's bundle, built
# apart from its pins and held to the bytes vendored (apps/doc/bundle/build.sh).
step "canon's page" bash apps/house-rules/build.sh --check
step "doc bundle" sh apps/doc/bundle/build.sh --check
# The page in a browser, by name: it builds the page, runs a relay
# and a node on 127.0.0.1 and drives Playwright, each test in the engine
# its page stands for, a computer's page in Chromium and a phone's in
# WebKit as an iPhone, and in both only where they differ (harness.rs
# `in_chromium!`, `in_webkit!`, `in_both_engines!`); one browser of each
# for the step, each test a context of its own (harness.rs `browsers`).
# Without Playwright or its browsers it fails naming the install command;
# it never skips. A lent film here is its bytes through the lend's worker
# (main.rs `film_answered`); its playing is the `playback` step's, below.
step "browser" cargo test --quiet --workspace --test browser -- --skip playback::
# What only a real systemd judges, in the gate image, each case by name in a
# private user manager of its own (crates/svrngs-node/tests/keeper_gate.py):
# Keep it running's WebKit cases, kept by the node's own controller; and a
# unit's program renewed, and listeners in scopes of their own
# (uid_tests.rs).
step "keeper e2e" python3 -B crates/svrngs-node/tests/keeper_gate.py --test browser share_then_keep_it_running_in_webkit run_prefill_waits_for_confirmation_in_webkit --lib uid::tests::a_unit_s_program_is_named_granted_and_renewed_after_it_restarts uid::tests::a_listener_joining_with_reuseport_is_held_and_so_is_its_accept uid::tests::a_listener_that_stopped_listening_is_read_since_it_may_listen_again
# What the gate image gives each computer the acceptance suite starts, on
# one private user manager (keeper_gate.py `--image`; scripts/gate/README.md,
# "A computer in the gate"), each part held:
# - a program past its MemoryMax killed, said by the unit and journalctl --user;
# - a unit's rules the kernel's;
# - the stand-in kept, ending itself on SIGTERM;
# - the stand-in contained, from the shared store with no pull;
# - linger, by the gate's loginctl.
step "gate image" python3 -B crates/svrngs-node/tests/keeper_gate.py --image
# Keep and Give as a person meets them, on real computers: each scenario's
# computers a systemd user manager, D-Bus, cgroup and home of their own in
# the gate image, svrngs kept running in each as a login keeps it
# (crates/svrngs/tests/acceptance/main.rs; svrn-docs HOSTING_AND_GIVE_BOUNDARY,
# "The acceptance suite"). Off Linux could-not-judge; outside the image,
# never-ran. After upgrade, which builds old releases in the same
# target/last-release/, as this builds v1.18.0 there (its gate.sh says why).
after "acceptance" upgrade
step "acceptance" sh crates/svrngs/tests/acceptance/gate.sh
# What else only the gate image's Linux holds, each test by name: another
# account (a range in /etc/subuid, `unshare --map-auto`), a network
# namespace whose ::1 is off, curl and Node on PATH, and llama-server with
# its model (scripts/gate/Containerfile); and an archlinux container under
# podman, the last release's pacman packages updated to this build's
# (install.rs).
step "linux host" python3 -B crates/svrngs-node/tests/keeper_gate.py --by-name -p svrngs --test address another_account_s_program_at_svrngs_s_address_is_sent_none_of_the_token --test play curl_and_node_reach_a_lend_s_address_with_play_on another_account_s_program_is_refused_at_a_lend_s_address -p svrngs-node --lib api::tests::linux_holds_ipv6_s_loopback_while_it_is_off uid::tests::another_account_s_listener_is_approved_by_its_cookie --test carried a_carried_taste_sends --test door club::model::the_club_lends_a_real_model -p svrngs --test install an_arch_computer_on_the_last_release_s_packages_updates_to_this_one
# What only a Mac's Podman holds, by name: a new container behind gvproxy,
# the one forwarder a Mac's Podman puts in front of every published port, is
# held (uid_tests.rs). Its containers are busybox's, on a free port, removed
# as it ends. On Linux no gvproxy stands in front of a container, and on a
# Mac with no Podman machine running nothing does: each is could-not-judge,
# with why and the fix, and so is the touched tier's, which runs no fragile
# test (SVRNGS_RUN). A name that runs no test is never-ran.
step "podman forwarder" sh -c 'u=target/could-not-judge/$SVRNGS_STEP.step; mkdir -p target/could-not-judge target/never-ran; [ -z "${SVRNGS_RUN:-}" ] || { echo "seams.tsv calls its test fragile, and the touched tier runs none: the whole check runs it" >"$u"; exit 0; }; [ "$(uname)" = Darwin ] || { echo "Podman'\''s gvproxy forwarder is a Mac'\''s: a Mac with Podman'\''s machine running judges it" >"$u"; exit 0; }; [ "$(podman machine inspect --format "{{.State}}" 2>/dev/null)" = running ] || { echo "no Podman machine is running here, so no container is behind gvproxy: podman machine start" >"$u"; exit 0; }; out=$(cargo test --locked --quiet -p svrngs-node --lib -- --ignored --exact --nocapture uid::tests::a_new_container_behind_podman_s_forwarder_is_held 2>&1); s=$?; printf "%s\n" "$out"; printf "%s\n" "$out" | grep -q "^test result: ok. 1 passed" || echo "no test ran by its name: the name here must be uid_tests.rs'\''s" >"target/never-ran/$SVRNGS_STEP.step"; exit $s'
# A program of images on a Mac, kept by the controller's own executor
# (svrngs-keeper keep/launchd.rs): an agent that runs `podman run` attached, its
# container in Podman's machine, answering through gvproxy, stopped and
# removed through the plan (svrngs-node keep/launchd_tests.rs). Its agent has a label
# of its own and a scratch folder; its container is busybox's, removed as
# it ends. Could-not-judge on Linux, on a Mac with no Podman machine
# running, and in the touched tier, as podman forwarder's.
step "mac images" sh -c 'u=target/could-not-judge/$SVRNGS_STEP.step; mkdir -p target/could-not-judge target/never-ran; [ -z "${SVRNGS_RUN:-}" ] || { echo "seams.tsv calls its test fragile, and the touched tier runs none: the whole check runs it" >"$u"; exit 0; }; [ "$(uname)" = Darwin ] || { echo "launchd is a Mac'\''s: a Mac with Podman'\''s machine running judges it" >"$u"; exit 0; }; [ "$(podman machine inspect --format "{{.State}}" 2>/dev/null)" = running ] || { echo "no Podman machine is running here, so no program of images runs: podman machine start" >"$u"; exit 0; }; out=$(cargo test --locked --quiet -p svrngs-node --lib -- --ignored --exact --nocapture keep::launchd_tests::a_program_of_images_is_kept_by_its_agent_in_podman_s_machine 2>&1); s=$?; printf "%s\n" "$out"; printf "%s\n" "$out" | grep -q "^test result: ok. 1 passed" || echo "no test ran by its name: the name here must be keep/launchd_tests.rs'\''s" >"target/never-ran/$SVRNGS_STEP.step"; exit $s'
# What v1.18.0's Keeper, the last to keep programs on a Mac, left there,
# carried by this build (svrngs-node keep/launchd_tests.rs): that Keeper, built from
# its tag by last-release.sh, runs, stops and breaks a program each, as
# agents in the person's own launchd under names of the run's own; this
# build adopts them. v1.18.0, not `last`: every later release updates
# from what it left. Could-not-judge on Linux and in the touched tier.
step "mac upgrade" sh -c 'u=target/could-not-judge/$SVRNGS_STEP.step; mkdir -p target/could-not-judge target/never-ran; [ -z "${SVRNGS_RUN:-}" ] || { echo "seams.tsv calls its test fragile, and the touched tier runs none: the whole check runs it" >"$u"; exit 0; }; [ "$(uname)" = Darwin ] || { echo "launchd is a Mac'\''s: a Mac judges what v1.18.0'\''s Keeper left there" >"$u"; exit 0; }; KEEPER_TEST_PREVIOUS=$(crates/svrngs/tests/scenes/last-release.sh v1.18.0 keeper) || exit 1; export KEEPER_TEST_PREVIOUS; out=$(cargo test --locked --quiet -p svrngs-node --lib -- --ignored --exact --nocapture keep::launchd_tests::what_the_last_release_s_keeper_kept_on_a_mac_carries 2>&1); s=$?; printf "%s\n" "$out"; printf "%s\n" "$out" | grep -q "^test result: ok. 1 passed" || echo "no test ran by its name: the name here must be keep/launchd_tests.rs'\''s" >"target/never-ran/$SVRNGS_STEP.step"; exit $s'
# The pages' types (jsconfig.json, and the service workers' in
# jsconfig.workers.json, by scripts/types.mjs), checked against the wasm
# glue's declaration built here, target/web/site/wasm/: the browser step
# builds its own page per test process (harness.rs `site`), so read alone
# that directory was whatever an earlier build left (release 2: a glue of
# 10 November, with no `Group.older`). The page scripts/schedule.py built
# once for the gate, SVRNGS_TEST_SITE, when it is handed one, the same bytes
# the browser steps load (types.mjs `GLUE`). Not installed fails, as lint.
step "types" sh -c 'test -f web/node_modules/typescript/package.json || { echo "typescript is not installed here: npm ci --prefix web"; exit 1; }; { test -n "${SVRNGS_TEST_SITE:-}" || scripts/build-web.sh >/dev/null; } && node scripts/types.mjs'
# The rules of .oxlintrc.json that read those types, which `lint` skips
# without a word, over the same two programs (scripts/typed-lint.mjs): after
# `types`, for the same wasm declaration. Not installed fails, as lint.
after "typed lint" types
step "typed lint" node scripts/typed-lint.mjs
# A phone joining by the link `svrngs new --origin` prints (u4-5), in
# WebKit as an iPhone.
step "joining in a browser" cargo test --quiet --workspace --test join_page
# What the page queue made the pages do, each feature's test
# (crates/svrngs/tests/pages): read again, answered beside the button,
# refused by name, with no reload.
step "pages" cargo test --quiet --workspace --test pages
# The demo scenes, played (capability-scenes; crates/svrngs/tests/
# scenes): each scene end to end, every person this build's svrngs with
# a HOME of their own, met at relays on 127.0.0.1 and none off this host (the
# scenes' binary as `main`, people.rs `program`; the internet is the `internet` step's),
# played once, each person's browser the engine
# their device is (scenes/main.rs `scene!`); each
# scene's verdict on its own line, in the order they ended (libtest's
# line for `svrngs_here`, the ignored test each person's svrngs runs, is
# not a scene's). A scene whose
# third-party app is not installed here writes never-ran and why in its
# place, target/scenes/<scene>-<engine>/never-ran.txt (each place is
# emptied as its scene starts), and the gate fails on it. A scene's waits
# are hang guards and its times TIMING readings: it passes or fails on what
# happened, never on how long. No scene here waits on a film playing:
# night's TV playing, paused and sought from a phone is the playback step's (night.rs
# `night_played`; the operator, 2026-11-12, svrn-docs rings/demo/runs/flakes/2026-11-12).
# Two scenes at a time, the operator's choice (2026-10-23, "2 at a time")
# from what capability-scenes-found (f) measured on this host (12 cores,
# about 10 of load from elsewhere; samples past 3 load a core, each 5 s):
# 12 threads 162 s, peak 140, 29 of 32 samples past; 4, 201 s, peak 66, 28
# of 40; 2, 319 s, peak 44, 6 of 63; 1, 560 s, peak 21, none.
# A scene that never ran makes the step's own verdict never-ran, on its
# row and its commit's note, not only in the summary below (the trial at
# 9b6bc532: four scenes never ran, and the step's row said could-not-judge).
step "scenes" sh -c 'cargo test -p svrngs --test scenes -- --test-threads=2 --skip night_played::; s=$?; mkdir -p target/never-ran; cat target/scenes/*/never-ran.txt >"target/never-ran/$SVRNGS_STEP.step" 2>/dev/null; exit $s'
! reached scenes || awk '/^test .* \.\.\. / && $4 !~ /^ignored/ {split($2, n, "::"); k = n[1]; if (!(k in s)) o[++m] = k; e[k] = e[k] (e[k] ? ", " : "") n[3]; if (!(k in s) || $NF != "ok") s[k] = $NF == "ok" ? "passed" : "failed"} FILENAME ~ /never-ran/ {k = FILENAME; sub(/.*scenes\//, "", k); sub(/-[a-z]+\/never-ran.txt$/, "", k); if (!(k in s)) o[++m] = k; s[k] = "never-ran"; w[k] = ": " $0; x = 1} END {for (i = 1; i <= m; i++) printf "%-10s scene %s (%s)%s\n", s[o[i]], o[i], e[o[i]], w[o[i]]; exit x}' /tmp/svrngs-check.$$ $(ls target/scenes/*/never-ran.txt 2>/dev/null) || failed=1
# The conformance canary (DESIGN §5; u5-2): apps/web-conformance, lent by
# two computers, opened from a computer and from a phone, each app at an
# address of its own (DESIGN §7), in both engines; and, with accounts of its
# own, two people signed in through a lend's sign-in (mwp-4). Each route's
# verdict per way is printed, once for every engine and lender that agree.
# Its seeks back to back, the one route that plays, are the `playback`
# step's (conformance.rs `seeks_back_to_back`).
step "conformance canary" cargo test --quiet --workspace --test conformance -- --skip seeks_back_to_back::
! reached "conformance canary" || cat target/conformance/*.txt 2>/dev/null | cut -c1-10,25- | sort -u | sed 's/^/           /'
# The one place a browser is asked to decode media (svrn-docs rings/demo/runs/flakes/
# 2026-11-12): a lent film played, sought three times and played again
# once its worker stopped, in each engine (browser/playback.rs), the
# conformance canary's audio sought back to back (conformance.rs
# `seeks_back_to_back`), and movie night's TV playing Ana's film, paused
# and sought from her phone (night.rs `night_played`, a scene: its
# never-ran said here). Every other test asserts a film's bytes instead.
# Decoding is what varies with the host's load and media stack, so it is
# played here alone: a miss is a film that never played again within the hang
# guard, and how long each took a TIMING reading; WebKit's seeks back to
# back are a rate. Each part must run a test: a filter that matched none
# is never-ran.
alone playback
step "playback" sh -c 'cargo test --workspace --test browser playback:: && cargo test --workspace --test conformance seeks_back_to_back:: && cargo test -p svrngs --test scenes night_played::'
! reached playback || { [ "$(grep -cE '^test result: ok\. [1-9]' /tmp/svrngs-check.$$)" = 3 ] && ! cat target/scenes/night_played-*/never-ran.txt 2>/dev/null; } || grep -q '^test result: FAILED' /tmp/svrngs-check.$$ || { echo "never-ran  playback: a part ran no test (browser playback::, conformance seeks_back_to_back::, scenes night_played::), or the scene never ran, as above"; failed=1; }
# What the browser step could not judge (main.rs `could_not_judge`: a port
# this host holds, group_of_25.rs's): said apart, never a pass, each test's
# line in target/could-not-judge/browser.txt.
! reached browser || cat target/could-not-judge/*.txt 2>/dev/null | sed 's/^/could-not-judge /'
# WebKit's seeks back to back, a rate and not a gate (u5-11): this run's,
# beside the same seeks straight at the canary, then every run's here.
if reached playback && [ -s target/seeks-webkit.log ] && ls target/playback/seeks-*.tsv >/dev/null 2>&1; then
  echo "rate       WebKit seeks back to back (u5-11): way, lend; through the lend and straight at the canary, the ms the last took to play again and whether it played again"
  cut -f1,2,4,5,7,8 target/playback/seeks-*.tsv | sed 's/^/           /'
  awk -F'\t' -v cores="$(getconf _NPROCESSORS_ONLN)" '{n++; l+=$4=="none"||$4+250>5000; s+=$7=="none"||$7+250>5000; split($10, a, "averages?: "); hot+=a[2]+0>cores} END {printf "           of %d here since %s: %d missed 5 s through a lend, %d straight; %d ended at a load above %d cores\n", n, f, l, s, hot, cores} NR==1 {f=substr($9,1,20)}' target/seeks-webkit.log
elif reached playback; then echo "never-ran  WebKit's seeks back to back, a rate: nothing kept"; failed=1; fi
# The shipped svrngs met at svrngs's relay (tests/internet.rs; docs/CHECKS.md,
# seam R), the one test that meets a relay on the internet: every other
# svrngs a test runs meets at a relay on 127.0.0.1 (tests/common/as_main.rs),
# the scenes' too. Sam's computer, the shipped binary, makes a group met at
# the build's relay alone, and Bo's joins by its link. Whether the relay is
# up is no property of the code, so it is asked by iroh alone first: silent
# then, or silent again after a svrngs failed, the step is could-not-judge,
# with why (`step`, above); release.sh is where its silence fails. A
# failure with it answering is ours.
step "internet" cargo test -p svrngs --test internet
# First use on the candidate; the previous release's browser update with
# real group data and a friend still on it; and the V1.13.3 Keeper migration.
step "upgrade" sh crates/svrngs/tests/upgrade/gate.sh ${SVRNGS_RUN:+--touched}
# The mixed scenes (DESIGN §7, "A computer updates only from a signed
# release"): one group where computers run this build beside an earlier
# release, that release's own test binary as svrngs, made by
# last-release.sh once a computer: v1.13.3, the last with no app databases
# (mixed.rs), and v1.17.1, which reads a line's version (mixed_record.rs).
# A scene with no binary writes never-ran in its place,
# moved to the step's, as is a run where the two did not both pass, and the
# gate fails. After upgrade, which builds v1.13.3 in the same
# target/last-release/, and scenes, which reads every scene's place.
after "mixed releases" upgrade
after "mixed releases" scenes
step "mixed releases" sh -c 'for tag in v1.13.3 v1.17.1; do sh crates/svrngs/tests/scenes/last-release.sh $tag >/dev/null; done; log=target/mixed-releases.log; cargo test -p svrngs --test scenes -- --ignored --exact mixed::mixed::chromium mixed_record::mixed_record::chromium >$log 2>&1; s=$?; cat $log; mkdir -p target/never-ran; { cat target/scenes/mixed*-chromium/never-ran.txt; grep -q "^test result: ok. 2 passed" $log || echo "not both of its scenes ran: each must be at the name this step gives it"; } >"target/never-ran/$SVRNGS_STEP.step" 2>/dev/null; rm -f target/scenes/mixed*-chromium/never-ran.txt; exit $s'
step "app laws" ${SVRNGS_RUN:-} node web/tests/run.mjs apps
# A step's own check.sh leaves no scratch behind, its samples the largest.
[ -z "$one" ] || { rm -f /tmp/svrngs-check.$$ /tmp/svrngs-check.$$.*; exit "$failed"; }
# The slow steps, declared above, run at once as far as this computer has
# room for them, each step's cost its history on the board
# (scripts/schedule.py; docs/CHECKS.md, "The slow steps, at once").
python3 scripts/schedule.py "$queued" & running=$!
wait $running || failed=1
rm -f /tmp/svrngs-check.$$ /tmp/svrngs-check.$$.*; echo "note       took $SECONDS s in all"
# This run beside this host's earlier ones; a warning there fails nothing.
python3 scripts/scoreboard.py
# The verdict, on the commit a whole run began on (above).
[ -n "${1:-}" ] || python3 scripts/verdicts.py note "${whole:-}" "$run_began" "$failed"
exit $failed
