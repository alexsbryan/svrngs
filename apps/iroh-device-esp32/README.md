# A lamp on an ESP32, lent through svrngs

This is firmware for an ESP32-S3 with PSRAM. It runs iroh and serves a tiny
web page for a lamp: an LED you turn on and off. It homes on a relay, so a
computer running svrngs reaches it from anywhere by its ticket. It pairs
once with that computer and lets in its key alone. Your group opens the lamp from the chat link, and
the page says who asked.

Start here when you build your own device. Change the page and the pin;
keep the pairing, the one key, and reading each request whole.

## What you need

- An ESP32-S3 board with PSRAM and 8 MB of flash or more, such as an
  ESP32-S3-DevKitC-1 N16R8. The firmware is about 4.2 MB, too big for a
  board with 4 MB. This build expects octal PSRAM. For a board with
  quad PSRAM, such as an N8R2, delete the line `CONFIG_SPIRAM_MODE_OCT=y` in
  `sdkconfig.defaults`.
- An LED with a resistor, from GPIO 2 to ground. To use another pin, set
  `LED_GPIO` when you build. The DevKitC-1's own RGB LED needs a driver this
  firmware doesn't have.
- A USB cable to the board's USB port, and a 2.4 GHz WiFi network.
- Rust (from rustup), git and Python 3. On Linux, also the udev headers
  (`systemd-devel` on Fedora, `libudev-dev` on Debian).
- A computer that runs svrngs, in a group.

## 1. Install the toolchain, once

```
cargo install espup espflash ldproxy --locked
espup install --targets esp32s3
. ~/export-esp.sh
```

Run `. ~/export-esp.sh` again in each new terminal before you build.

## 2. Build it and flash it

From this folder, with your network's name and password:

```
WIFI_CONFIG='MyNetwork:its-password' cargo build --release
espflash flash --monitor --non-interactive target/xtensa-esp32s3-espidf/release/iroh-device-esp32 | tee lamp.log
```

The first build downloads ESP-IDF and takes several minutes. If more than
one board is plugged in, add `--port` with the board's port to the second
command.

## 3. Copy its share line

The lamp joins WiFi, homes on its relay and prints two lines:

```
ticket: endpoint…
share: svrngs share endpoint… --alpn demo/lamp/0 --pair <code>
```

Once `share:` shows, press Ctrl-C. The lamp keeps running. To find the line
later, run `grep '^share: ' lamp.log`. The code works once. The lamp keeps
it, and its own key, in its storage, so both stay the same when you flash
it again until it pairs.

## 4. Pair it and share it

On the computer that runs svrngs, with svrngs running, run that line
without `share: `, and add your group:

```
svrngs share <ticket> --alpn demo/lamp/0 --pair <code> --program lamp --group <group>
```

svrngs gives the lamp the code, and the lamp lets in that computer's key
from then on, and no other. svrngs prints the port on 127.0.0.1 where this
computer reaches the lamp. The lamp's log says `paired with` and the key.

## 5. Check it

```
svrngs check <port>
```

with the port svrngs printed. Your group can open the lamp now. `GET /`
shows the page, `GET /state` answers `{"on":false,"asked_by":"Bo"}`, and
`POST /state` turns the lamp on or off.

## 6. Pair it again

To lend the lamp from another computer, hold the board's BOOT button for 5
seconds while it runs. It forgets the key it paired with, restarts, and
prints a new `share:` line. Nothing over the network can do this. Press
BOOT only once the lamp is running: held while it powers on, BOOT starts
the board's loader instead.

## Never do these

- Never post the `share:` line where others can read it before you run it.
  Until the lamp pairs, the code is what lets a computer in.
- Never trust `x-svrngs-person` in a device that lets in more than one key.
  The lamp can trust it because svrngs's computer is the one key it lets in.
- Never erase the board's flash unless you want a new ticket. Erasing
  removes the lamp's own key, and you would pair it again from step 3.

## Make it yours

- The page and its routes are in `../iroh-device/src/lamp.rs`, in
  `answer`. The protocol name is `ALPN` there. Use a name of your own, and
  give it to `svrngs share --alpn`.
- Keep reading each request to its blank line before you answer, as `serve`
  does. A request can arrive in pieces, and a header such as
  `x-svrngs-person` can be in a later piece.
- `RELAY` names another relay at build time. It is `https://relay.svrnme.sh`
  unless you set it. Its certificate must be ECDSA.
- `../iroh-device` holds the contract every device keeps: pairing, one
  key, each request read whole. Its tests run it against svrngs's own
  endpoint: `cargo test -p iroh-device` from the svrngs checkout.
- svrngs's tests run the lamp (`../iroh-device/src/lamp.rs`) on a computer,
  behind svrngs's own pipe to a device: `cargo test -p svrngs-node --test
  esp32_lamp` from the svrngs checkout.

## Other boards

n0's examples have a folder per board. The ESP32-C5 and ESP32-C61 with PSRAM
are RISC-V. Their target is in Rust itself, so they can build on stock
nightly Rust with `rust-src`, without espup. n0's folders still name the esp
toolchain, which also works. Take that folder's `.cargo/config.toml`,
`rust-toolchain.toml` and `sdkconfig.defaults` in place of these, and keep
`src/`. The C5 and C61 need the newer ESP-IDF and esp-idf-svc their folders
name. A board without
PSRAM, such as a plain ESP32-C6, has no room for the relay. It is reached
only from its own network.

## What it trusts

The lamp checks the key of every computer that connects, and every
connection is encrypted from that computer to the lamp. It checks its
relay's certificate as a browser does, against the same roots, once its
clock is set. It checks ECDSA certificates, the kind Let's Encrypt gives
by default and `relay.svrnme.sh` serves. A relay with an RSA certificate is
refused, and the lamp says so on serial.

## Where it comes from

This is adapted from n0's
[iroh-esp32-examples](https://github.com/n0-computer/iroh-esp32-examples),
`server-esp32-s3-psram` at commit
`55b143157bc7e62d331432260c29b28171006190`. It keeps their license, MIT or
Apache-2.0, in `LICENSE-MIT` and `LICENSE-APACHE`; svrngs's AGPL doesn't
apply here. Each file taken from it says so on its first line. What changed:
iroh 1.4.2, the version svrngs uses; the relay's certificate checked, where
theirs went unchecked; the lamp's key kept in storage rather
than built in; the relay `relay.svrnme.sh` and no address lookup; and the
lamp's HTTP, pairing and one key in place of their echo.
