#!/usr/bin/env bash
# Runs a command in the gate image as scripts/gate/README.md does, with the
# checkout at /work, after the image's own setup (its CMD's first lines).
# Its caches too: podman inside (give's tests and scenes) keeps its
# storage in one, as overlay cannot sit on the container's own overlay
# (the trial at 9b6bc532: "'overlay' is not supported over overlayfs",
# so give's check.rs and four scenes never ran). Its hostname is the
# runner's kind, not podman's random one, so scoreboard.py and
# schedule.py read every earlier run on such a runner as this host's.
# svrngs/ is the user cache last-release.sh keeps each old release's
# build in, by its tag's commit and the tests' key, which check.yml keeps
# between runs.
# Usage: scripts/ci/gate-run.sh <image> <command...>
set -o pipefail
image=$1; shift
# Folders of the runner's user, not named volumes: keep-id maps that user
# to `gate`, as it does the checkout, where a fresh named volume came up
# unwritable to gate ("mkdir /home/gate/.local/share/containers/storage:
# permission denied", run 47577770679).
cache=$HOME/.cache/svrngs-gate
# sccache, where check.yml set it up: its build is static (musl), so the
# runner's copy runs in the container, with GitHub's cache its store.
wrap=()
[ -z "${SCCACHE_PATH:-}" ] || wrap=(-v "$SCCACHE_PATH:/usr/local/bin/sccache:ro" -e RUSTC_WRAPPER=/usr/local/bin/sccache
  -e SCCACHE_GHA_ENABLED=true -e ACTIONS_CACHE_SERVICE_V2 -e ACTIONS_RESULTS_URL -e ACTIONS_RUNTIME_TOKEN
  -e SCCACHE_LOG=warn -e SCCACHE_ERROR_LOG=/work/target/sccache.log)
mkdir -p "$cache/cargo-registry" "$cache/cargo-git" "$cache/npm" "$cache/containers" "$cache/svrngs"
# podman starts in the cache, not the checkout: its conmon writes `oom` in its
# folder when a unit in the container is killed for memory, as gate image's
# test of MemoryMax does, and check.sh fails a step that leaves a file in
# the checkout (run 47733532613's gate image).
work=$PWD
cd "$cache" || exit 1
exec podman run --rm --init --user 0:0 --userns=keep-id:uid=1000,gid=1000 \
  --security-opt label=disable --shm-size=2g --pids-limit=-1 \
  --security-opt unmask=ALL --security-opt seccomp=unconfined \
  --device /dev/net/tun \
  --sysctl net.ipv4.ip_local_port_range="49152 65535" \
  --hostname "github-$(nproc)-core" \
  -v "$cache/cargo-registry:/home/gate/.cargo/registry" \
  -v "$cache/cargo-git:/home/gate/.cargo/git" \
  -v "$cache/npm:/home/gate/.npm" \
  -v "$cache/containers:/home/gate/.local/share/containers" \
  -v "$cache/svrngs:/home/gate/.cache/svrngs" \
  -e BASE -e HEAD_SHA -e SVRNGS_RUN_BEGAN "${wrap[@]}" \
  -v "$work:/work" "$image" bash -c "npm ci --prefix web --no-audit --no-fund >/dev/null || echo 'note       npm ci --prefix web failed'; git submodule update --init && cargo fetch -q --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml || echo 'note       the cr-sqlite source or its crates did not fetch'; $*"
