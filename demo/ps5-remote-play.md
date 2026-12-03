# PS5 Remote Play with fixed-port Play

[Chiaki-ng](https://streetpea.github.io/chiaki-ng/) streams from a PS5
through a svrngs group. A computer on the console's network runs a
[loopback adapter](../apps/ps5-remote-play/README.md). The client uses
four regular TCP/UDP lends at the ports Chiaki expects.

## Set up the lender

On the PS5, enable **Settings → System → Remote Play → Enable Remote Play**.
For remote wake, also enable **Stay Connected to the Internet** and
**Enable Turning On PS5 from Network** under **Settings → System →
Power Saving → Features Available in Rest Mode**. Pair Chiaki with the
console over the LAN before testing remotely.

On the lender, start the adapter from this checkout. Replace the example IP
with the console's LAN address:

```sh
python3 apps/ps5-remote-play/bridge.py home 192.168.1.50
```

Choose a group known to both computers and lend the four loopback ports.
Replace `Remote Play` with the chosen group name.

```sh
group='Remote Play'
svrngs share 19295 --tcp --program ps5 --name ps5-session --group "$group" --limit 1
svrngs share 19296 --udp --program ps5 --name ps5-stream --group "$group" --limit 1
svrngs share 19297 --udp --program ps5 --name ps5-probe --group "$group" --limit 1
svrngs share 19302 --udp --program ps5 --name ps5-wake --group "$group" --limit 1
```

Approve the adapter that svrngs shows. If it restarts, run `svrngs approve`
for each lend to approve the new process.

## Set up the client

Open the group in the native svrngs home page. Set **Local port (optional)**
and press **Play** on each lend: `9295` for `ps5-session`, `9296` for
`ps5-stream`, `9297` for `ps5-probe`, and `9302` for `ps5-wake`. Play saves
these ports across restarts.

Add a manual `127.0.0.1` console in Chiaki-ng and select the existing PS5
registration. With the lender awake and the PS5 in Rest Mode, use **Wake Up**
on this entry, then connect through it. A fully shut-down console needs local
power-on. In Steam Game Mode, use a Gamepad controller layout for Chiaki.

## Verify

Connect through the manual entry on a different network and check video,
audio, and controller input. With the picture moving, run
`svrngs unshare ps5-stream --group "$group"` from the lender. The picture
should stop. Re-run the `ps5-stream` share command and reconnect from the
same Chiaki entry.

For a console-free wiring check, run the
[socket rehearsal](../apps/ps5-remote-play/README.md#rehearse-without-a-console).
