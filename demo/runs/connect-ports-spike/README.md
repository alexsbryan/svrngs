# Connect's ports: a spike, 2026-12-08

Four questions asked before giving a lent page a port of its own for
programs. Output is in `2026-12-08/`.

| Question | What ran | Result |
| --- | --- | --- |
| Can a program look up `<label>.localhost`? | Python, Node, Go, curl on a `windows-2025` runner ([run 48119970763](https://github.com/alexsbryan/svrngs/actions/runs/48119970763), `windows-2025.txt`); the same on macOS 27.2.1 and Fedora 45 by hand | Windows: only curl. Python, Node, Go and PowerShell find no such host. macOS and Fedora (systemd's `myhostname`): all do. Fedora with a public name server (`podman --dns 1.1.1.1`): Go and glibc do not |
| Can another account take a loopback port one account holds? | `hold.py` as one account, `squat.py` as a second, `ask.py` asking ten times | Linux (`linux-fedora45.txt`, the second a subuid by `podman --user`): TCP refused on 127.0.0.1, 0.0.0.0 and dual `::`, whatever either sets; UDP refused unless the holder set `SO_REUSEADDR`, and then every datagram went to the second account. Windows (`windows-2025.txt`, two standard users by scheduled tasks): refused when the holder set nothing or `SO_EXCLUSIVEADDRUSE`; **bound** when the holder set `SO_REUSEADDR`, TCP and UDP. A wildcard bind succeeded in every case there and took none of ten asks |
| Does a page lend work at a port? | A draft listener in `play.rs` (not kept), llama-server lent between two nodes by `crates/svrngs/tests/play.rs` | curl, Python, Node `fetch` and a static Go binary answered 200 at `http://127.0.0.1:41275/`; a streamed chat's first chunk came after 0.36 s. Refused 403: `Host: attacker.example`, `Host: localhost`, an `Origin`, a `Sec-Fetch-Site` alone, another account's curl (`unshare --map-auto`) |
| Can a browser use it? | `browsers.mjs`: Chromium and Firefox here, WebKit in the gate image; 14 ways each (`browsers.txt`) | None read an answer or opened a socket: 32 got 403, 6 were stopped by the browser, 4 sockets were refused. A name that points here (`127.0.0.1.nip.io`) sent neither `Origin` nor `Sec-Fetch-Site`: its `Host` was the one thing refused |

Not run: a second account on macOS; desktop Windows; Safari before 16.4.
In the Windows TCP case with nothing set, the second account's task
started late and its binds were not recorded.

The Windows half is `.github/workflows/connect-ports-spike.yml` on branch
`spike/connect-ports` (`337786c16`). `squat-linux.py` is the Linux form of
`squat.py`, which also tries `::1` and `SO_REUSEPORT`.
