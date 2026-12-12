# A lamp on any Linux computer, lent through svrngs

This is a small program that runs iroh and serves the same lamp as
[the ESP32 starter](../iroh-device-esp32/README.md): a page with a light
you turn on and off. On a Raspberry Pi it lights a real LED. On any other
Linux computer it prints the light's state. It homes on a relay, pairs once
with a computer that runs svrngs, and lets in that computer's key alone.

Start here when your device is a small Linux computer. The contract it
keeps is in [`../iroh-device`](../iroh-device/README.md).

## What you need

- A Linux computer: a Raspberry Pi with 64-bit Raspberry Pi OS, or any
  other, x86_64 or arm64.
- Rust from rustup, on the computer you build on.
- A computer that runs svrngs, in a group, and stays on. The lamp is lent
  from it, so friends reach the lamp only while it runs.

## 1. Build it

From a svrngs checkout, on the Linux computer itself:

```
cargo build --release -p iroh-device-linux
```

The program is `target/release/iroh-lamp`. To build a Pi's on another
Linux computer, install `cargo-zigbuild` and zig, then:

```
rustup target add aarch64-unknown-linux-gnu
cargo zigbuild --release -p iroh-device-linux --target aarch64-unknown-linux-gnu
```

and copy `target/aarch64-unknown-linux-gnu/release/iroh-lamp` to the Pi.

## 2. Light a real LED, on a Pi

Skip this to have the lamp print its state instead. Wire an LED with a
resistor from GPIO 17 to ground. Add this line to `/boot/firmware/config.txt`
and restart the Pi:

```
dtoverlay=gpio-led,gpio=17,label=lamp
```

The LED is then `/sys/class/leds/lamp`. Let your account set it:

```
echo none | sudo tee /sys/class/leds/lamp/trigger
sudo chown "$USER" /sys/class/leds/lamp/brightness
```

## 3. Run it and copy its share line

```
./iroh-lamp --led lamp
```

Leave out `--led lamp` without an LED. It prints two lines:

```
ticket: endpoint…
share: svrngs share endpoint… --alpn demo/lamp/0 --pair <code>
```

The lamp keeps its key and its code in `~/.local/state/iroh-lamp`
(`--data <dir>` to put them elsewhere), so both stay the same when it
restarts, until it pairs. Keep it running.

## 4. Pair it and share it

On the computer that runs svrngs, with svrngs running, run that line
without `share: `, and add your group:

```
svrngs share <ticket> --alpn demo/lamp/0 --pair <code> --program lamp --group <group>
```

The lamp prints `paired with:` and the key. From then on it lets in that
key alone. svrngs prints the port on 127.0.0.1 where this computer reaches
the lamp.

## 5. Check it

```
svrngs check <port>
```

with the port svrngs printed. Your group can open the lamp now.

## 6. Pair it again

To lend it from another computer, stop the lamp with Ctrl-C, then remove
the files that say whom it paired with:

```
rm -f ~/.local/state/iroh-lamp/paired ~/.local/state/iroh-lamp/code
```

Start it again. It prints a new `share:` line with a new code; run it on
the other computer as in step 4. Its key stays the same. Nothing over the
network can do this.

## Lend it from a computer that stays on

The lamp is reached through the computer that paired with it. When that
computer sleeps or is off, friends see the lamp as away. Pair it with a
computer that stays on, such as a home server, or the Pi itself if it runs
svrngs.

## Never do these

- Never post the `share:` line where others can read it before you run it.
  Until the lamp pairs, the code is what lets a computer in.
- Never let others read the lamp's data folder. Its key is the lamp.

## Make it yours

`--relay <url>` names another relay; it is `https://relay.svrnme.sh` unless
you set it. The page and its routes are in `../iroh-device/src/lamp.rs`.
Its tests run the lamp against svrngs's own endpoint: `cargo test -p
iroh-device -p iroh-device-linux` from the svrngs checkout.
