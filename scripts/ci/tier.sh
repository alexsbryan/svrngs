#!/usr/bin/env bash
# One tier of scripts/check.sh for a pull request, run in the gate image by
# scripts/ci/gate-run.sh: its exit and its scoreboard rows go to
# target/ci/<tier>/ for scripts/pr_report.py. BASE is where the change
# begins (the workflow's plan job), HEAD_SHA the commit judged.
# Usage: scripts/ci/tier.sh fast|touched|whole-<shard>|ui, or `shards`
# The whole check runs as three jobs at once, each on its own runner, as one
# took 98 min (run 47687846233). Each runs the steps its list names; `rest`
# runs every other, so a new or renamed step is never left out (check.sh
# --steps). check.yml runs each `shards` names; its report joins their rows
# as the whole tier.
browsers='browser
playback
joining in a browser
pages
conformance canary
app laws
page integration
keeper e2e'
computers='scenes
upgrade
mixed releases
acceptance
linux host
gate image
internet'
# One image, each try with an end and a line of its own: run 50739966724 sat
# 90 min on a pull that said nothing. All three usually take under 2 min.
pull_image() {
  local limit=${PULL_LIMIT:-600} try from s
  for try in 1 2; do
    from=$SECONDS
    echo "pulling    $1, try $try of 2, at most $limit s"
    timeout -k 10 "$limit" podman pull -q "$1"; s=$?
    [ "$s" != 0 ] || { echo "pulled     $1 ($((SECONDS - from)) s)"; return 0; }
    [ "$s" != 124 ] && [ "$s" != 137 ] || s="$s, stopped at its limit"
    echo "not pulled $1, try $try of 2: exit $s ($((SECONDS - from)) s)"
  done
  return 1
}
if [ "$1" = shards ]; then printf '%s\n' browsers computers rest; exit 0; fi
tier=$1 out=target/ci/$1
mkdir -p "$out"
case $tier in
  fast)
    scripts/check.sh --fast; e=$?
    # The budget on both trees, each counted by its own lean_check.py, for
    # the report's change in each count.
    python3 scripts/lean_check.py >"$out/lean-head.txt" 2>&1
    if git worktree add -q --detach /tmp/base "$BASE" && git -C /tmp/base submodule update -q --init; then
      python3 /tmp/base/scripts/lean_check.py >"$out/lean-base.txt" 2>&1
    else echo "the base tree $BASE could not be checked out" >"$out/lean-base.missing"; fi ;;
  touched) scripts/check.sh --touched "$BASE"; e=$? ;;
  whole-*)
    shard=${tier#whole-}
    case $shard in
      browsers) steps=$browsers ;;
      computers) steps=$computers ;;
      rest) steps=$(sed -n 's/^step "\([^"]*\)".*/\1/p' scripts/check.sh | grep -vxF "$browsers
$computers") ;;
      *) echo "no shard $shard" >&2; exit 2 ;;
    esac
    # Two tests at a time, not one a core: run 47676979967 read loads of 11
    # to 15 on the 4-core runner in browser, scenes and acceptance, and
    # there WebKit's lend workers and Give's controllers fell silent past
    # their 4 s rules, a different test each run. A step that names its own
    # --test-threads keeps it.
    export RUST_TEST_THREADS=2
    # HolyArrs never pulls its images itself. Build the scenes while they pull,
    # then await every image before scheduling any scene (run 48452100219:
    # scenes started first, and qBittorrent arrived 16 min later).
    : >"$out/pulls.log"
    pull_status=0
    if [ "$shard" = computers ]; then
      images=$(sed -n "/^const images = {/,/^};/s/^  [a-z]*: '\(.*\)',$/\1/p" apps/holyarrs/check/services.mjs)
      if [ -z "$images" ]; then
        echo "never-ran  HolyArrs's images: services.mjs named none for the CI pull" | tee "$out/pulls.log"
        pull_status=1
      else
        {
          set -o pipefail
          {
            status=0
            for image in $images; do pull_image "$image" || status=1; done
            echo "pulled     HolyArrs's images, exit $status ($SECONDS s in)"
            exit "$status"
          } 2>&1 | tee "$out/pulls.log"
        } &
        pull=$!
        cargo test --locked --quiet --no-run -p svrngs --test scenes >"$out/scenes-build.log" 2>&1 ||
          echo "note       scenes prebuild did not finish; check.sh judges it (see $out/scenes-build.log)"
        wait "$pull"; pull_status=$?
      fi
    fi
    scripts/check.sh --steps "$steps"; e=$?
    [ "$pull_status" = 0 ] || e=1 ;;
  ui)
    e=0
    for scale in house large; do
      SCALE=$scale node web/tests/ui-diff/compare.mjs "$BASE" "$HEAD_SHA" "target/ui-diff/$scale" || e=$?
    done ;;
  *) echo "no tier $tier" >&2; exit 2 ;;
esac
# What the compile cache gave: its hits are crates no job here compiled.
# Its errors, each kind once with its count: run 47731187195 wrote none.
[ -z "${RUSTC_WRAPPER:-}" ] || { "$RUSTC_WRAPPER" --show-stats; sed 's/^\[[^]]*\] *//' target/sccache.log 2>/dev/null | sort | uniq -c | sort -rn | head -15; }
for board in runs flaked; do [ ! -f "target/scoreboard/$board.tsv" ] || cp "target/scoreboard/$board.tsv" "$out/$board.tsv"; done
echo "$e" >"$out/exit"
exit "$e"
