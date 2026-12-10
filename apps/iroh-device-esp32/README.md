# A lamp on an ESP32, lent through svrngs

This is firmware for an ESP32-S3 with PSRAM. It runs iroh and serves a tiny
web page for a lamp: an LED you turn on and off. It homes on a relay, so a
computer running svrngs reaches it from anywhere by its ticket. It lets in
one key, that computer's. Your group opens the lamp from the chat link, and
the page says who asked.

Start here when you build your own device. Change the page and the pin; keep
the parts that let one key in and read each request whole.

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

## 3. Copy its ticket

The lamp joins WiFi, homes on its relay and prints three lines:

```
ticket: endpoint…
alpn: demo/lamp/0
lets in: nobody yet: build again with LET_IN=<the key svrngs share prints>
```

Once `lets in:` shows, press Ctrl-C. The lamp keeps running. To find the
ticket later, run `grep '^ticket: ' lamp.log`. The ticket stays the same
when you flash again, since the lamp keeps its key in its own storage.

## 4. Share it

On the computer that runs svrngs:

```
svrngs share <ticket> --alpn demo/lamp/0 --group <group>
```

svrngs prints the key the lamp must let in, and the port the lamp is lent
on.

## 5. Let in that key alone

Build and flash again, with the key svrngs printed:

```
LET_IN=<key> WIFI_CONFIG='MyNetwork:its-password' cargo build --release
espflash flash --monitor --non-interactive target/xtensa-esp32s3-espidf/release/iroh-device-esp32 | tee lamp.log
```

Check that it now says `lets in: one key, <key>`. Then:

```
svrngs check <port>
```

with the port svrngs printed. Your group can open the lamp now. `GET /`
shows the page, `GET /state` answers `{"on":false,"asked_by":"Bo"}`, and
`POST /state` turns the lamp on or off.

## Never do these

- Never build with `LET_IN=anyone` unless you mean it. Anyone who has the
  ticket could then turn your lamp on, without svrngs's door, and could send
  any name as the person asking.
- Never trust `x-svrngs-person` in a device that lets in more than one key.
  It is true only because svrngs's computer is the one key let in.
- Never erase the board's flash unless you want a new ticket. Erasing
  removes the lamp's key, and you would share it again from step 4.

## Make it yours

- The page and its routes are in `../iroh-device/src/lamp.rs`, in
  `answer`. The protocol name is `ALPN` there. Use a name of your own, and
  give it to `svrngs share --alpn`.
- Keep reading each request to its blank line before you answer, as `serve`
  does. A request can arrive in pieces, and a header such as
  `x-svrngs-person` can be in a later piece.
- `RELAY` names another relay at build time. It is `https://relay.svrnme.sh`
  unless you set it.
- iroh-forwarder's tests run that `lamp.rs` on a computer, behind the
  forwarder svrngs uses: `cargo test -p iroh-forwarder --test esp32_lamp`
  from the svrngs checkout.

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

The lamp checks every connection's key, and every connection is encrypted
from the computer to the lamp. It doesn't check the relay's certificate,
since its small crypto library can't. So the relay, or someone posing as
it, could stop the lamp's traffic, but couldn't read it or let anyone else
in.

## Where it comes from

This is adapted from n0's
[iroh-esp32-examples](https://github.com/n0-computer/iroh-esp32-examples),
`server-esp32-s3-psram` at commit
`55b143157bc7e62d331432260c29b28171006190`. It keeps their license, MIT or
Apache-2.0, in `LICENSE-MIT` and `LICENSE-APACHE`; svrngs's AGPL doesn't
apply here. Each file taken from it says so on its first line. What changed:
iroh 1.4.2, the version svrngs uses; the lamp's key kept in storage rather
than built in; the relay `relay.svrnme.sh` and no address lookup; and the
lamp's HTTP and its one key in place of their echo.
