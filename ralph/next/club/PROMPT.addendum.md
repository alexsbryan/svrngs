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

**Where things run on this computer** (the operator's Mac, shared with
other sessions):
- Focused runs take no lock: one `cargo test -p … --test X <filter>`, one
  `node --test <file>`. Build with `CARGO_BUILD_JOBS=4`.
- `scripts/check.sh`, and any browser or scene suite, runs only under
  `lockf -k /tmp/svrngs-gate.lock …` (the audit:
  `ralph-result await <time> -- lockf -k /tmp/svrngs-gate.lock bash
  scripts/check.sh`). Two at once have locked this Mac.
- Commit with `git commit -F <file>`.
- Scratch stays under `target/`, never `/tmp`.
- Eudoxia's row works in `~/dev/eudoxia` on branch `club-vouch`
  (CHARTER, "Eudoxia"). `git fetch origin` there first.

**The real model run** (club-model) uses Qwen2.5-0.5B-Instruct Q4_K_M at
`~/models/qwen2.5-0.5b.gguf` on this host, under `llama-server`
(`/opt/homebrew/bin`). Don't search for it anywhere else. If the file or
llama-server is missing, the run is never-ran, said so with what was
missing; nothing is downloaded.

**Never touch the operator's real svrngs groups or lends.** svrngs runs for
a check only as a scratch node: `SVRNGS_DIR` and `HOME` in a scratch
folder under `target/`.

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

**svrn-docs on this computer** is `~/dev/svrn-docs`, at or past the
design's commit. It holds another session's uncommitted work: read it,
change nothing in it.
