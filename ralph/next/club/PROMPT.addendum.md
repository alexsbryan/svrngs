<!-- section: club after=intro -->
Read this queue's CHARTER.md and STATE.md, then svrn-docs
`rings/current/LENDING_CLUB_BUILD.md` whole and the proof it serves
(`LENDING_CLUB_FIRST_PROOF.md`), before any work. For a door row, also read
the part of `rings/current/lending-club-diligence/TRUSTED_KEY.md` that
quotes the spike for it. The operator decided the design. Keep marching
through the assigned unit; another step boundary is not a new approval
gate. A cap decision is the operator's, under CHARTER's envelope, not a
reason for a workaround.

**No check.sh before the very end** (the operator's rule for queues,
2026-11-18: "let's just save that for the very end").
- Before REVIEW-audit-club, run no `scripts/check.sh` in any form.
- Close each unit on its row's own focused checks.
- The commit hook's `check.sh --fast` is the only check.sh a unit meets.

**Every check is watched failing first.** A row names its plant. Make the
planted break, run the row's check, see it fail for that reason, remove the
plant, see it pass, and name the plant in the commit. A plant the row names
that cannot be made to fail is a finding: say so, don't drop it.

**A move is its own commit.** club-forward-move changes no behaviour, and
every door test passes unchanged across it.

**Public text says what a change does.** svrngs is public. A commit, a
comment or a doc here says what the code does and why, never what it leaves
open. A finding that belongs in private goes in the row's result, for the
seat to file in svrn-docs `rings/current/lending-club-diligence/`; svrn-docs
is read here, never written.

**Where things run on this computer:**
- Builds, tests and commits go in the toolbox:
  `toolbox run -c sovereign-vulkan bash -c "cd ~/dev/svrngs-club && …"`,
  and commits with `git commit -F <file>`.
- Thread-heavy suites (svrngs-node's door and ring tests, `-p svrngs`'s
  `verbs` and `scenes`) run with `TOKIO_WORKER_THREADS=4`: each node in a
  test starts runtimes sized to this computer's 32 cores.
- This checkout is a git worktree whose `.git` points into
  `/home/alexbryan/dev/svrngs/.git`. In the gate's `podman run`, add
  `-v /home/alexbryan/dev/svrngs/.git:/home/alexbryan/dev/svrngs/.git`, or
  git in the container finds no repository (the audit only).
- From the toolbox, Podman and browsers are on the host: reach the gate
  container through `flatpak-spawn --host`, under
  `ralph-result await <time> -- …`, exactly as `scripts/gate/README.md`
  gives it, under `flock /tmp/svrngs-gate.lock`.
- Eudoxia's row works in `~/dev/eudoxia` on branch `club-vouch`
  (CHARTER, "Eudoxia"). `git fetch origin` there first.

**The real model run** (club-model) uses Qwen2.5-0.5B-Instruct Q4_K_M at
`/tmp/keeper-demo/qwen2.5-0.5b.gguf` on this host, under llama-server.
Don't search for it anywhere else. If the file or llama-server is missing,
the run is never-ran, said so with what was missing; nothing is downloaded.

**Never touch the operator's real svrngs groups or lends.** svrngs runs for
a check only as a scratch node: `SVRNGS_DIR` and `HOME` in a scratch
folder. A scratch node's folder is not left under `/tmp` across sessions.

**Decisions:**
- **Don't stop for a judgment you can make from the row, the design and
  the principles.** Decide it, and say so in the commit.
- **`needs-human` is only for a hard wall:** CHARTER's envelope, a
  trust-floor or CSP change, an approval this file doesn't give, a push, or
  something that would touch the operator's own machine state. Park with
  the evidence, and the loop goes on with other rows.
- **A row runs an economizing pass of its own files before raising past
  1.5× its counted estimate.** If it is still over, it lands what the
  design needs, inside the envelope, and its `Size:` paragraph gives the
  per-file counts and why. The design is never trimmed to fit a number.
- **Words a person reads** (a refusal, a status line, the home row) follow
  svrn-docs VOICE.md: what stopped, a short why, and the fix. American
  spelling.

**svrn-docs on this computer** is read at `~/dev/svrn-docs-club`, a
checkout at the design's commit: `~/dev/svrn-docs-club/rings/current/…`
wherever a file here says svrn-docs `rings/current/…`. `~/dev/svrn-docs`
holds another line of work; don't read the design from it.
