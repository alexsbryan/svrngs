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

Not yet run.
