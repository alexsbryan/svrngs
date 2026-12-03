# Windows Task Scheduler restart probe ([#6](https://github.com/alexsbryan/svrngs/issues/6))

Keeper keeps a program running by the computer's own service manager:
systemd's `Restart=` on Linux, launchd's `KeepAlive` on a Mac. On Windows
the per-user one, without admin, is Task Scheduler. Whether it starts a
task's program again once it ends decides how Keeper on Windows is built.

`probe.ps1` registers five tasks under the runner's account (S4U, since
the runner has no interactive session) and watches them for five minutes,
each start a line in its log:

| Case | Program | Asks |
| --- | --- | --- |
| `exit0` | exits 0 after 20 s, restart-on-failure 5 x 1 min | does an exit 0 come back? |
| `exit1` | exits 1 after 20 s, the same | does a failing exit come back? |
| `killed` | runs on, killed at 30 s, the same | does a killed program come back? |
| `repeat` | exits 1 after 20 s, a trigger repeating each minute, one at a time | the fallback's latency |
| `control` | exits 1 after 20 s, nothing set | must start once, or no count is read |

It also says each program's parent, and the default `ExecutionTimeLimit`
(a task past it is stopped).

Run by hand:

    gh workflow run windows-probe.yml --ref windows -f probe=task-restart

Its output is the `windows-task-restart` artifact. The runner is Windows
Server under an admin account: a standard user on desktop Windows is
separate evidence.

## Result

Run [46549446667](https://github.com/alexsbryan/svrngs/actions/runs/46549446667),
2026-12-01, Windows Server 2025 Datacenter 10.0.26100. Output in
`2026-12-01-runner/` (`said.txt`, each case's log, `events.txt`).

| Case | Starts in 5 min | Read |
| --- | --- | --- |
| `control` | 1 | the count is read |
| `exit0` | 1 | not started again |
| `exit1` | 1 | not started again |
| `killed` | 1 (last result 0xFFFFFFFF) | not started again |
| `repeat` | 5, at 60 s apart | started again within a minute of an exit |

Task Scheduler's log has 9 starts (event 100) and 9 ends (102) in all, and no
restart: restart-on-failure does not start a program again once it ends,
whether it exits 0, exits 1 or is killed.

So for Keeper on Windows:

- A kept program comes back by a trigger repeating each minute with
  `MultipleInstances IgnoreNew`, beside its sign-in trigger: within a minute,
  where systemd and launchd restart at once.
- `ExecutionTimeLimit` defaults to 72 hours, past which the task is stopped:
  Keeper sets it to none.
- Every task's program is a child of the one Task Scheduler service
  (`svchost.exe -k netsvcs -p -s Schedule`), so a kept job is told by the
  task's own running process and its descendants, not by its parent.

Still owed: the same under a standard user's sign-in task on desktop Windows.
