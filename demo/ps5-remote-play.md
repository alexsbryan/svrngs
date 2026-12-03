# Clair Obscur — play the PS5 at home from a friend's house

The scene: Alex opens *Clair Obscur: Expedition 33* on a Steam Deck at a
friend's house, loads his home PS5's save, and lands a dodge or parry. The
PS5 runs the game; [Chiaki-ng](https://streetpea.github.io/chiaki-ng/) shows
it and sends controller input back. A Mac or Linux computer on the PS5's
LAN runs svrngs. Its peer on the Deck (or a Linux desktop) opens three
raw lends. Neither home's router needs a forwarding rule.

**Status:** the [socket rehearsal](runs/ps5-remote-play/2026-11-30-rehearsal/README.md)
passed on one Mac. The console, two-network path and game feel are **never-ran**.

## Before leaving home

1. On the PS5, enable **Settings → System → Remote Play → Enable Remote
   Play**. Install Chiaki-ng on the Deck in Desktop Mode from Discover, or
   on Linux from [Flathub](https://flathub.org/apps/io.github.streetpea.Chiaki4deck).
   Use the **same client profile** for the rehearsal and the trip. Follow
   [Chiaki's local registration steps](https://streetpea.github.io/chiaki-ng/setup/configuration/#registering-your-playstation)
   against the actual console and play directly over the LAN first. Confirm
   picture, audio and input in the same fight you'll use remotely. Start at
   **720p/60, H.264, 8 Mbps**, with hardware decoding where available; keep
   the profile fixed when comparing runs.
2. Put the PS5 and home computer on Ethernet if possible. Note the PS5's
   private IPv4 address and keep both awake for the first run. Open svrngs
   on both computers. At home create a private group `ps5-demo` and join
   the client via its native link; for your own Deck, use
   `svrngs link ps5-demo --device`. Keep the group to the devices you mean
   to use for the demo.
3. On the home computer, in this checkout, run the bridge in one terminal
   (substitute the PS5's address):

   ```sh
   python3 apps/ps5-remote-play/bridge.py home 192.168.1.50
   ```

   In another terminal, with the bridge still running:

   ```sh
   svrngs share 19295 --tcp --program ps5 --name ps5-session --group ps5-demo --limit 1
   svrngs share 19296 --udp --program ps5 --name ps5-stream --group ps5-demo --limit 1
   svrngs share 19297 --udp --program ps5 --name ps5-probe --group ps5-demo --limit 1
   ```

   Approve the bridge svrngs shows. A restarted bridge needs approval again.
4. Open **svrngs** on the Deck and find the three lends in `ps5-demo`. On
   each row fill in **Local port (optional)** and press **Play**:
   `ps5-session` **9295**, `ps5-stream` **9296**, and `ps5-probe` **9297**.
   If Play is already on at a different port, press **Stop** first. Check
   that each row shows its requested `127.0.0.1` address.

   Add a **manual** console in Chiaki-ng at `127.0.0.1` (no port) and select
   the existing PS5 registration. Play through this entry on the LAN
   first, then reboot the Deck and confirm the saved entry works from
   Game Mode. Connect the Deck to a phone hotspot for a quick off-LAN
   check before the visit. Avoid Chiaki's **Remote Connection via PSN**
   entry for these runs: it would use a different transport.

## At the friend's house

1. With the PS5 awake and the Deck on the friend's Wi-Fi, open the manual
   `127.0.0.1` console, load the save, and record 15 minutes of play: one
   fight with timing-sensitive inputs and a stretch of exploration. Pass
   means zero disconnects, no freeze that interrupts an action, and Alex
   could dodge/parry on purpose. Record audio issues, dropped frames, and
   RTT/loss if Chiaki exposes them. RTT isn't controller-to-screen latency;
   time that separately from a high-frame-rate shot of the button and the
   screen if we need a number.
2. Label the path with evidence. For the demo, start the native client node
   with `RUST_LOG=iroh::_events::path::selected=debug,play=info` and keep its
   log. Match the home peer's short key in the path events and note whether
   `network_path` was a direct IP or a relay during the recorded play, and
   any switch. If logs are unavailable, corroborate a direct path via
   sustained encrypted UDP to the home peer while streaming (not just
   STUN, a successful dial or a few probes). Unknown path is
   **could-not-judge** for the P2P claim. The public relay caps sustained
   traffic at about 1 Mbps per sender after its 8 MiB burst; expect trouble
   there at the demo bitrate. A relayed run is separate evidence, not a
   direct-path pass.
3. With the stream still playing, on the home computer run
   `svrngs unshare ps5-stream`. The picture should stop updating and a
   fresh attempt should fail to stream until the owner lends it again.
   Record the cut, then unshare `ps5-session` and `ps5-probe`, Stop the
   Plays on the client, and exit the home bridge. On a borrowed computer,
   remove the saved Chiaki registration and the computer's group access.

Keep a recording and a short result under `demo/runs/ps5-remote-play/`:
both devices, svrngs and Chiaki versions, network and stream settings,
start time, direct/relay/unknown evidence, time to first picture, freezes,
disconnects and whether the cutoff worked. Keep registration codes and
addresses out of shared recordings. A hotspot run is a useful preflight;
the friend's house is the scene.
