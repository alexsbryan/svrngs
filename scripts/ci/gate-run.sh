#!/usr/bin/env bash
# Runs a command in the gate image as scripts/gate/README.md does, with the
# checkout at /work, after the image's own setup (its CMD's first lines).
# Its volumes too: podman inside (give's tests and scenes) keeps its
# storage on one, as overlay cannot sit on the container's own overlay
# (the trial at 9b6bc532: "'overlay' is not supported over overlayfs",
# so give's check.rs and four scenes never ran). Its hostname is the
# runner's kind, not podman's random one, so scoreboard.py and
# schedule.py read every earlier run on such a runner as this host's.
# Usage: scripts/ci/gate-run.sh <image> <command...>
set -o pipefail
image=$1; shift
exec podman run --rm --init --user 0:0 --userns=keep-id:uid=1000,gid=1000 \
  --security-opt label=disable --shm-size=2g --pids-limit=-1 \
  --security-opt unmask=ALL --security-opt seccomp=unconfined \
  --device /dev/net/tun \
  --sysctl net.ipv4.ip_local_port_range="49152 65535" \
  --hostname "github-$(nproc)-core" \
  -v svrngs-gate-cargo-registry:/home/gate/.cargo/registry \
  -v svrngs-gate-cargo-git:/home/gate/.cargo/git \
  -v svrngs-gate-npm:/home/gate/.npm \
  -v svrngs-gate-containers:/home/gate/.local/share/containers \
  -e BASE -e HEAD_SHA \
  -v "$PWD:/work" "$image" bash -c "npm ci --prefix web --no-audit --no-fund >/dev/null || echo 'note       npm ci --prefix web failed'; git submodule update --init && cargo fetch -q --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml || echo 'note       the cr-sqlite source or its crates did not fetch'; $*"
