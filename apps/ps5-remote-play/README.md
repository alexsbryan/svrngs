# PS5 Remote Play through svrngs

**Shape:** a foreground loopback bridge on the home computer, used by a
paired Chiaki-ng client and a private svrngs group. Start with the
[run-of-show](../../demo/ps5-remote-play.md). The bridge needs Python 3.10
or newer on macOS or Linux, with no third-party modules.

## Run it

`bridge.py home <PS5 private IPv4>` exposes only the three sockets below on
127.0.0.1. Leave it in the foreground. `--debug` before `home` shows
connections, flow openings and forwarding errors without packet contents.
On the Deck, set each lend's **Local port (optional)** to the Chiaki port
below and press **Play**. The port is restored by svrngs at startup.

| Traffic | Chiaki and PS5 port | Home bridge port | svrngs lend |
| --- | --- | --- | --- |
| Session and control | TCP 9295 | 19295 | `ps5-session` |
| Media and input | UDP 9296 | 19296 | `ps5-stream` |
| Network probe | UDP 9297 | 19297 | `ps5-probe` |

## How it's made

The existing [raw-port Play](../../docs/guide/games.md#join-a-friends-game)
carries TCP streams and UDP datagrams, with group access checked on the
lender. Play on the Deck opens the lends at Chiaki's fixed ports. The home
bridge forwards to the console's private LAN address. TCP preserves
half-close; UDP preserves packet
boundaries and uses a separate upstream socket for each local sender. In
Chiaki source, the port literals are in
[`session.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/session.c#L29),
[`streamconnection.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/streamconnection.c#L31),
and [`senkusha.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/senkusha.c#L29).
Pair locally and leave the console awake: discovery, registration and
wake packets are outside the three-port adapter.

## Rehearse without a console

With a local svrngs build, from the repository root:

```sh
cargo build -p svrngs
python3 -B apps/ps5-remote-play/rehearse.py target/debug/svrngs
```

This uses two temporary svrngs homes, a temporary loopback relay and
three stand-in sockets. svrngs may still contact its default relay to
find the other node. The rehearsal checks all three channels through fixed
Play ports and the home bridge, including a TCP half-close, 1468-byte UDP
requests, and the stream going dark after `unshare`. It needs both sets of
local ports in the table and TCP 37900 free. This checks wiring, not Remote
Play compatibility or sustained video throughput.
