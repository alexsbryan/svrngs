# Windows x64 socket ownership spike ([#6](https://github.com/alexsbryan/svrngs/issues/6))

Windows runtime: **never ran** as of 2026-11-29. The standalone probe was
cross-compiled and linked as a Windows x64 executable (Clang 23.1.3,
Windows SDK 10.0.26100, warnings as errors). On Fedora, x86_64 QEMU and
`/dev/kvm` are available to the lab user. Both the user and read-only system
libvirt guest lists were empty. A Windows x64 guest or PC is still needed.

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
