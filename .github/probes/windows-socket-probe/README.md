# Windows x64 socket ownership spike ([#6](https://github.com/alexsbryan/svrngs/issues/6))

Windows runtime: **ran** on 2026-11-30, on a GitHub `windows-2025` runner
(Windows Server 2025 Datacenter 10.0.26100, MSVC 19.52.37029), workflow
`.github/workflows/windows-probe.yml`, run
[46350910096](https://github.com/alexsbryan/svrngs/actions/runs/46350910096).
Its output is in `2026-11-30-runner/`. Server is not desktop Windows: the
same reads on a Windows 11 PC are still owed.

## Run 2026-11-30: what the output shows

| Observation | Result (`2026-11-30-runner/`) |
| --- | --- |
| Controls | default run exited 0 three times, unelevated as standard user `probe-a`; `--missing-canary` saw its live row, then exited 1 (`exits.txt`) |
| Owning PID from another account | visible: `probe-b` reads `probe-a`'s and LOCAL SERVICE's rows, TCP and UDP, v4 and v6, `OWNER_PID` and `OWNER_MODULE` alike (`hold-*-by-probe-b.txt`) |
| Process from another account | `OpenProcess` refused, error 5: no start time, no SID. Toolhelp still gives image and parent. Same account reads start, image and `same-sid` (`hold-a-1-by-probe-a.txt`) |
| UDP create timestamp | nonzero and stable, but **not per socket**: two live UDP sockets share one stamp (`distinct-live=0` in every run), and a holder's v4 and v6 UDP rows share it too. It cannot tell a rebound socket from the first |
| TCP while bound, not listening | no row in either table |
| Server row before `accept` | already `ESTABLISHED` (state 5) on the exact tuple, owned by the listener's PID; unchanged after `accept` (one process: a different accepting process is unproven) |
| Competing binds, one account | only `SO_REUSEADDR` on both succeeds (TCP binds **and** listens; UDP binds). Plain or exclusive first refuses (10048); reuse after plain or exclusive gets 10013. The UDP pair shows as two rows; 16/16 datagrams reached the first socket |
| One table read, warmed | TCP p50 31-44 us for 55-57 rows (v4); UDP p50 12-14 us for 9-15 rows; max under 200 us. The runner's tables are small |

For `uid.rs` this means: same-account ownership is provable (PID, then
`GetProcessTimes` and token SID); another account's program is a visible PID
and a refusal, labelled as another account and never proof; the process birth
time, not the UDP stamp, is the identity; two `SO_REUSEADDR` rows on one port
are ambiguous and hold the lend closed.

## Native build, the same run's `cargo` job

Rust 1.95.0, Visual Studio 18.12.1 (`2026-11-30-runner/cargo/`). `cargo check
--workspace --all-targets` and `cargo build --release -p svrngs` fail on two
things only: `svrngs-db/build.rs:51` refuses the target (cr-sqlite's partial
link and symbol localization are ELF and Mach-O), and `svrngs-keeper`'s Unix
file metadata in `given.rs` and `kept.rs`. `cargo build --release -p iroh -p
rustls-platform-verifier` passes natively. The same blockers show cross-checked
from Linux with `cargo xwin`.

## Run on Windows x64

Build from this directory in an x64 Developer PowerShell with MSVC and the
Windows SDK, then run from a **standard local user** PowerShell. Or copy the
already-built `svrngs-socket-probe.exe` into the guest; it needs neither Cargo
nor a working svrngs build.

```powershell
cl.exe /nologo /std:c17 /W4 /WX /MT /O2 .\probe.c /Fe:svrngs-socket-probe.exe iphlpapi.lib ws2_32.lib advapi32.lib
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber, OSArchitecture
foreach ($i in 1..3) {
    .\svrngs-socket-probe.exe | Tee-Object -FilePath "probe-$i.txt"
    "run $i exit: $LASTEXITCODE"
}
.\svrngs-socket-probe.exe --missing-canary | Tee-Object -FilePath missing-canary.txt
"negative control exit: $LASTEXITCODE"
```

Expect `pointer-bits=64 elevated=0`. The default run should exit 0 after
finding its known sockets and reading its own process start and SID. The
negative control must first see its live UDP row, then exit 1 with
`failed udp-canary: intentionally removed` after closing the socket. Exit 2
means the probe could not judge. A 0 exit only covers the asserted controls;
record any `could-not-judge` observation and read the measurements separately.

In another shell, run `svrngs-socket-probe.exe hold`. It prints one
`inspect` command per address family and keeps the sockets open for three
minutes. Run both printed commands with the probe from the observing account.
Repeat with the holder running as a **different local user**, then inspect a
disposable service under a **separate service account**. For a TCP-only
service bound to loopback use `inspect 4 <pid> <tcp-port> -` (or `6` for IPv6).
Record the fixture's actual account separately. A visible PID, a readable
process creation time, and a readable token are three distinct observations;
access denied does not identify the account. Toolhelp image and parent are
observations, not substitutes for SID or process birth time.

## What to decide from the output

- Compare `OWNER_PID` (`module=0`) and `OWNER_MODULE` (`module=1`) on both
  families. Read the server's matched tuple while merely bound, listening,
  before `accept`, and after `accept`. A zero or absent timestamp does not
  establish a durable identity; neither does one pair of distinct timestamps.
- Record whether competing UDP binds appear as multiple rows and which socket
  actually gets the datagram. The matrix uses ephemeral, exact loopback binds
  under one account; cross-account, wildcard, and dual-stack delivery are
  separate evidence. A one-process TCP tuple run also does not establish
  attribution when a distinct process takes a connection.
- The reported p50/p95/max are for **one** warmed table read (500 samples,
  with the row count shown). They are a lower bound for the cost of checking
  both families before and after forwarding each datagram. Measure with a
  representative table size before treating the result as a throughput bound.

## Independent build check at `fbd03504`

From the Mac with Rust 1.95.0 and `cargo-xwin` 0.23.0, these target
`x86_64-pc-windows-msvc` using the locked dependencies:

| Command (add `--target x86_64-pc-windows-msvc`) | Result |
| --- | --- |
| `cargo xwin check --locked --offline --workspace --all-targets --keep-going` | Failed: `svrngs-db` rejects the target. Keeper independently hits Unix-only metadata and file modes in `given.rs` and `kept.rs`. |
| `cargo xwin build --locked --offline --release -p svrngs` | Failed: `svrngs-db` rejects the target before linking. |
| `cargo xwin build --locked --offline --release -p iroh -p rustls-platform-verifier` | Passed: pinned iroh 1.4.2 and rustls-platform-verifier 0.7.0 cross-compile as libraries. Native linking and Windows certificate-store behavior remain unproven. |

On the guest, run the issue's `cargo check --locked --workspace --all-targets
--target x86_64-pc-windows-msvc` and `cargo build --locked --release -p svrngs
--target x86_64-pc-windows-msvc` independently of the probe. Keep the Windows
build number, `rustc -Vv`, MSVC version, and failures with the run.
