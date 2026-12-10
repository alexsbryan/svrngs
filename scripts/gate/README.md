# The gate on a Linux computer

`scripts/check.sh` is the definition of done (AGENTS.md). The Containerfile
here is what it needs on a Linux computer that has none of it: Rust and cargo-deny, Node,
Playwright's Chromium and WebKit, the wasm tools, Jellyfin, Redis,
podman, and llama.cpp's llama-server with Qwen2.5-0.5B-Instruct Q4_K_M for
the tests that run a real model, every one pinned, by its version and its
sha256, in a rootless podman image. The model is open code only, the ggml
family: no Docker, no Ollama. Its command runs `npm ci --prefix web`,
then fetches cr-sqlite's source and crates as README.md's "Work on svrngs"
says, then runs `scripts/check.sh`, in the checkout at `/work`; its output
and exit are check.sh's. The checkout is a clone of its own, not a
worktree: a worktree's git, its submodule's among it, lives outside
`/work`, where neither the fetch nor svrngs-db's build, which reads the
submodule's commit, can reach it.

`scene borrow`, `door borrow::chat` and `door club::model` find
llama-server on `PATH` and the model where `SVRNGS_CLUB_MODEL` names it
(crates/svrngs-node/tests/common/model.rs), as the image sets both. Outside
it, set the same two, or the tests say never-ran with what is missing, and
the check fails on it.

`keeper e2e` starts a private systemd user manager and D-Bus for each case
inside the container, with a scratch home and a delegated cgroup, every
controller the container's cgroup has (delegate.sh) handed on to it, as
logind's `user@.service` is: so a unit's `CPUQuota=` and `MemoryMax=` are
the kernel's `cpu.max` and `memory.max`. Its two WebKit cases use the built
keeper beside the test binary. Three node cases restart a test unit and
check the kernel's fresh listener and cgroup IDs, and run listeners in
scopes of their own. `apps/svrngs-keeper/tests/host.sh` keeps a program on
that systemd and reads its rules back from systemd and the kernel.

## A computer in the gate

Each private user manager is a computer as the acceptance suite starts it
(keeper_gate.py `user_manager`): its own home, runtime folder and D-Bus,
its manager in `<home>.slice/user@1000.service/init.scope` as logind's
`user@.service` places it, every controller handed on, and its stderr a
journal stream, as `user@.service`'s is. What the image gives each one:

- **journald.** The entrypoint starts it (delegate.sh), writing to
  `/var/log/journal`, so a manager's entries, each unit's result among
  them, read back by `journalctl --user` as on a computer: Keeper's "why
  it stopped" (apps/svrngs-keeper/src/systemd.rs `results`). Every
  computer in the gate is the one account, so they share one user journal;
  `_SYSTEMD_SLICE` says whose an entry is, and a query by unit name alone,
  as Keeper's is, reads every computer's unit of that name.
- **Its rules held by the kernel.** cpu, io, memory and pids are handed on,
  so `CPUWeight=`, `CPUQuota=`, `IOWeight=`, `MemoryMax=` and
  `OOMScoreAdjust=` are the kernel's, and a program past its `MemoryMax=`
  is killed, its unit's `Result=oom-kill`.
- **The stand-in** (standin.sh), `standin` on PATH: Give's stand-in card's
  program, told what to be. It answers HTTP from its folder (`--dir`, `.`)
  on `--port` (8080), writes `started`, what it was started with, served
  at `/started`, adds a line to `starts` at each start, and ends itself
  with 0 on SIGTERM, writing `saved` first with `--save`. Told so, it
  crashes on its first starts (`--crash-first N`), exits with a code
  (`--exit`), listens late or never, holds memory (`--eat MB`), ignores
  SIGTERM (`--ignore-term`), or ends with 1 on SIGUSR1. Its head comment
  lists every option.
- **Its podman's storage.** `CONTAINERS_STORAGE_CONF` names
  `/usr/lib/svrngs-gate/storage.conf`: its images under its own home,
  beside one read-only store built into the image, which holds the
  stand-in as an image, `localhost/svrngs-standin` (its folder `/data`),
  so no case pulls. Its reference, digest and all, is in
  `/usr/lib/svrngs-gate/standin.ref`, for a card to pin. Its pods start:
  catatonit is there, the pause program podman builds a pod's infra
  image from.
- **Linger.** The gate has no logind, so `/usr/local/bin/loginctl` stands
  in: `show-user`, `enable-linger` and `disable-linger` for `gate`, its
  linger the file `$HOME/.svrngs-gate/linger`, and refused, as a distro's
  polkit may, where `$HOME/.svrngs-gate/linger-refused` is.

`gate image` in check.sh (keeper_gate.py `--image`) holds each of these
on one such computer.

`linux host` runs the rest by name: a program as another account, a uid
of `gate`'s range in /etc/subuid (`unshare --map-auto`, by `newuidmap`, as
podman takes it); svrngs with ::1 off, in a network namespace of the
test's own; curl and Node at a lend's address; and llama-server, the
model's embeddings carried for Taste and the club's bars on it.

From a svrngs checkout:

    podman build -t svrngs-gate -f scripts/gate/Containerfile scripts/gate
    w=$PWD; cd "${TMPDIR:-/tmp}" && podman run --rm --init --user 0:0 --userns=keep-id:uid=1000,gid=1000 \
      --security-opt label=disable --shm-size=2g --pids-limit=-1 \
      --security-opt unmask=ALL --security-opt seccomp=unconfined \
      --device /dev/net/tun \
      --hostname "gate-$(hostname -s)-$(nproc)-core" \
      --sysctl net.ipv4.ip_local_port_range="49152 65535" \
      -v "$w:/work" \
      -v svrngs-gate-cargo-registry:/home/gate/.cargo/registry \
      -v svrngs-gate-cargo-git:/home/gate/.cargo/git \
      -v svrngs-gate-npm:/home/gate/.npm \
      -v svrngs-gate-containers:/home/gate/.local/share/containers svrngs-gate

The build takes about 10 minutes, once. podman starts outside the
checkout: its conmon writes `oom` in its own folder when a unit in the
container is killed for memory, as `gate image` tests, and check.sh fails a
step that leaves a file in the checkout. Each flag is for a reason:

- `--user 0:0` enters as the image's root, which its entrypoint needs
  for the one step below (delegate.sh) before it runs everything as
  `gate`. The image says so itself (`USER root`), but podman 6.2.1's
  `keep-id` enters as the kept user in its place: the entrypoint then
  ended at once, "setpriv: initgroups failed: Operation not permitted",
  exit 127 (Fedora 45, 2026-12-01).
- `keep-id` maps you onto the image's user, `gate`, uid 1000, so the
  checkout's `target/` and `web/node_modules/` stay yours and no test runs
  as root: one that makes a file unreadable and expects it unread would
  pass as root for the wrong reason. `label=disable` lets the container
  read the checkout without relabelling it for SELinux.
- The hostname stays the same for later gate runs on this computer with
  the same core count. Without it podman gives each run a new container id,
  so `schedule.py` sees no earlier cost rows and runs every slow step alone.
- Eudoxia comes from its public repository at the rev the crates'
  Cargo.toml pin, fetched once into the cargo-git volume.
- Chromium wants more shared memory than podman's 64 MB, and a test run
  more threads than its 2,048 pids.
- A network of the container's own (podman's pasta), its ephemeral
  ports the Mac's, 49152-65535, not Linux's 32768-60999. Linux's sit
  inside what `share::listening` probes, 1024-49151 (the home page's
  "Already running here"), so one test's probe reached another's stub
  server on 127.0.0.1: a connection that sent nothing failed the
  publication test 5 runs of 5 beside a prober, and added an empty
  request to opens.rs's count; and they hold the room's 40000-48999
  (crates/svrngs-node/src/room.rs `port_of`). The host's own network
  shares the host's ports, where a Jellyfin of the host's on 8096 holds
  the browser tests' (svrn-docs rings/demo/runs/flakes/2026-11-12). Pasta once failed
  the grapevine scene 5 runs of 5: Sam's fresh dial to the restarted Jo
  went to Jo's old address. Since give-redial (bd344e4d) it passes there
  (svrn-docs rings/demo/runs/redial/2026-10-27/README.md; every scenes run of
  svrn-docs rings/demo/runs/flakes/2026-11-12).
- Podman runs inside, rootless as `gate`, for give's tests and the give
  and holyarrs scenes (Containerfile). `unmask=ALL`: the kernel lets a
  container mount its own `/proc` only where no part of the outer one is
  masked ("mount `proc` to `proc`: Operation not permitted");
  `seccomp=unconfined`: podman's filter refuses the inner `sethostname`
  ("sethostname: Operation not permitted"); `/dev/net/tun` for the inner
  containers' network (slirp4netns). The image enters as root only to give
  `gate` the container's cgroup, for `pod pause` (delegate.sh). Each still
  holds no more than your own user: the container is rootless.
- The four volumes are the caches every run shares, the containers one
  podman's storage, so each image is pulled once; `podman volume rm` them
  to start clean. `target/` stays the checkout's own: cargo judges a
  build fresh by mtime, so a target shared by two checkouts could keep one
  older than its sources. Give each run a checkout of its own, or move one
  on with `git fetch` and `git checkout`.

## Its verdict on the commit

A whole run on a commit with no tracked file changed notes its verdict on
that commit, in the clone at `/work`: a line under `refs/notes/checks`
with the system, the host, its start, its exit and each step it did not
pass (`scripts/verdicts.py`). `scripts/release.sh build` builds a commit
only with a whole check from macOS and from Linux that exited 0 in its
notes, so a release's commit is checked here as on a Mac, and the note
goes to the Mac's checkout, a ref of this clone's own:

    git fetch <this clone> refs/notes/checks:refs/notes/checks-<its name>

`<this clone>` is a path or an ssh address (`host:path/to/clone`), and
`<its name>` the computer's, such as `fedora`. The Mac's own note is
`refs/notes/checks`; build reads every `refs/notes/checks*`, and
`python3 scripts/verdicts.py judge <commit>` says what it reads there.

## Why a container

Playwright's WebKit is built for Ubuntu. On Fedora it does not start
("Host system is missing dependencies to run browsers"), and the libraries
it asks for need `sudo` and Ubuntu's names. The image is Ubuntu 24.04, its
apt archive fixed to one day's snapshot, so the gate needs nothing on the
host but podman, and installs nothing there.
