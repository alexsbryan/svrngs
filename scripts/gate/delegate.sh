#!/bin/sh
# The gate image's entrypoint (Containerfile), run as the container's root:
# gives `gate` the container's cgroup, then runs the command as `gate`.
# Podman inside (give's tests and scenes) makes a cgroup for each of its
# containers, and `pod pause` freezes them by it; the container's cgroup is
# its root's, so without this every pause failed, "cannot pause the
# container without a cgroup" (apps/give/tests/check.rs, 2026-11-15, now
# apps/svrngs-keeper/tests/runtime.rs). Its
# processes move to a leaf first: cgroup v2 hands a cgroup's controllers to
# its children only while it holds no process itself. Where the cgroup
# can't be written (a run without README.md's flags), it says so and goes
# on, and give's tests fail naming the pause. A pid gone before its move
# (this shell's own `cat`) is let go.
cg=/sys/fs/cgroup
if mkdir "$cg/init" 2>/dev/null; then
  for p in $(cat "$cg/cgroup.procs"); do echo "$p" 2>/dev/null >"$cg/init/cgroup.procs"; done
  sed 's/[^ ]*/+&/g' "$cg/cgroup.controllers" >"$cg/cgroup.subtree_control"
  chown -R gate:gate "$cg"
else echo "note       the gate's cgroup can't be written, so podman in it pauses nothing" >&2; fi
# journald, as a computer's own, so each private user manager's entries,
# its units' results among them, read back by `journalctl --user` as on a
# computer (keeper_gate.py `user_manager`; Keeper's "why it stopped",
# apps/svrngs-keeper/src/systemd.rs `results`). Written to /var/log/journal
# from its start: with no systemd-journal-flush.service to move it there it
# kept to /run, never split by user, and `journalctl --user` read "No
# journal files were opened due to insufficient permissions" (the gate
# image, 2026-12-04). It goes on without one, said: the journal's readers
# then fail naming it.
mkdir -p /run/systemd/journal && : >/run/systemd/journal/flushed
/usr/lib/systemd/systemd-journald </dev/null >/dev/null 2>&1 &
for _ in $(seq 50); do [ -S /run/systemd/journal/socket ] && break; sleep 0.1; done
[ -S /run/systemd/journal/socket ] || echo "note       journald did not start, so no journal is kept here" >&2
exec env HOME=/home/gate USER=gate setpriv --reuid=gate --regid=gate --init-groups "$@"
