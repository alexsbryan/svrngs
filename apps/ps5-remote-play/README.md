# PS5 Remote Play through svrngs

**Shape:** a foreground loopback bridge on the home computer, used by a
paired Chiaki-ng client and a private svrngs group. Start with the
run-of-show (svrn-docs `rings/demo/ps5-remote-play.md`). The bridge needs Python 3.10
or newer on macOS or Linux, with no third-party modules.

## Run it

`bridge.py home <PS5 private IPv4>` exposes only the four sockets below on
127.0.0.1. Leave it in the foreground. `--debug` before `home` shows
connections, flow openings and forwarding errors without packet contents.
Lend `ps5-session` with your group, then the other three with it, so the
Deck connects once:

```sh
svrngs share 19295 --tcp --program ps5 --name ps5-session --group <group> --limit 1
svrngs share 19296 --udp --program ps5 --name ps5-stream --with ps5-session
svrngs share 19297 --udp --program ps5 --name ps5-probe --with ps5-session
svrngs share 19302 --udp --program ps5 --name ps5-wake --with ps5-session
```

On the Deck, type 9295 in **Local port (optional)** on `ps5-session` and
press **Connect**: the other three open at 9296, 9297 and 9302, spaced as
the home ports are. The ports are restored by svrngs at startup.

| Traffic | Chiaki and PS5 port | Home bridge port | svrngs lend |
| --- | --- | --- | --- |
| Session and control | TCP 9295 | 19295 | `ps5-session` |
| Media and input | UDP 9296 | 19296 | `ps5-stream` |
| Network probe | UDP 9297 | 19297 | `ps5-probe` |
| Discovery and wake | UDP 9302 | 19302 | `ps5-wake` |

## How it's made

The existing [raw-port Connect](../../docs/guide/games.md#join-a-friends-game)
carries TCP streams and UDP datagrams, with group access checked on the
lender. Connect on the Deck opens the lends at Chiaki's fixed ports. The home
bridge forwards to the console's private LAN address. TCP preserves
half-close; UDP preserves packet
boundaries and uses a separate upstream socket for each local sender. In
Chiaki source, the port literals are in
[`session.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/session.c#L29),
[`streamconnection.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/streamconnection.c#L31),
and [`senkusha.c`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/senkusha.c#L29).
[`chiaki_discovery_wakeup`](https://github.com/streetpea/chiaki-ng/blob/43728af2e639fecb8a7af1cd68c29820a40de973/lib/src/discovery.c#L436)
sends to the selected console's address on UDP 9302 for PS5. The `ps5-wake`
lend carries that packet for the registered manual `127.0.0.1` entry,
without logging its registration credential. Pair on the LAN first. To
wake remotely, leave the PS5 in Rest Mode with **Stay Connected to the
Internet** and **Enable Turning On PS5 from Network** both on.

## Rehearse without a console

With a local svrngs build, from the repository root:

```sh
cargo build -p svrngs
python3 -B apps/ps5-remote-play/rehearse.py target/debug/svrngs
```

This uses two temporary svrngs homes, a temporary loopback relay and
four stand-in sockets. svrngs may still contact its default relay to
find the other node. The rehearsal checks all four channels through fixed
Connect ports and the home bridge, including a TCP half-close, 1468-byte UDP
requests, and the stream going dark after `unshare`. It needs the Chiaki
ports, TCP 37900, and ports 20295, 20296, 20297 and 20302 free. This checks
wiring; the Rest Mode wake and gameplay need the console.
