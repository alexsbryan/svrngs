#!/usr/bin/env bash
# One tier of scripts/check.sh for a pull request, run in the gate image by
# scripts/ci/gate-run.sh: its exit and its scoreboard rows go to
# target/ci/<tier>/ for scripts/pr_report.py. BASE is where the change
# begins (the workflow's plan job), HEAD_SHA the commit judged.
# Usage: scripts/ci/tier.sh fast|touched|whole|ui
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
  whole)
    # Two tests at a time, not one a core: run 47676979967 read loads of 11
    # to 15 on the 4-core runner in browser, scenes and acceptance, and
    # there WebKit's lend workers and Give's controllers fell silent past
    # their 4 s rules, a different test each run. A step that names its own
    # --test-threads keeps it.
    export RUST_TEST_THREADS=2
    # The HolyArrs scene says never-ran without its images, which it never
    # pulls itself (apps/holyarrs/README.md); a fresh runner has none.
    sed -n "/^const images = {/,/^};/s/^  [a-z]*: '\(.*\)',$/\1/p" apps/holyarrs/check/services.mjs |
      xargs -rn1 podman pull -q
    scripts/check.sh; e=$? ;;
  ui)
    e=0
    for scale in house large; do
      SCALE=$scale node web/tests/ui-diff/compare.mjs "$BASE" "$HEAD_SHA" "target/ui-diff/$scale" || e=$?
    done ;;
  *) echo "no tier $tier" >&2; exit 2 ;;
esac
[ ! -f target/scoreboard/runs.tsv ] || cp target/scoreboard/runs.tsv "$out/runs.tsv"
echo "$e" >"$out/exit"
exit "$e"
