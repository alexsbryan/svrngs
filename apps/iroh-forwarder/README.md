# A device that runs iroh, lent

A device that runs iroh, a lamp on an ESP32 or a fan, joins your group
through a computer that runs svrngs. `iroh-forwarder` sits on that computer:
it dials the device by its ticket and takes requests on 127.0.0.1, so you
share it like any port. Your group opens the device's page from the chat
link, phones included, and svrngs's door still decides who gets in and tells
the device who is asking. The device needs to let in one key, this
forwarder's. For an ESP32, start from
[iroh-device-esp32](../iroh-device-esp32/README.md).

## Run it

You need the device's ticket (most print one on serial) and the ALPN it
serves HTTP on, such as `demo/lamp/0`. From a svrngs checkout:

```
cargo run --release -p iroh-forwarder -- <ticket> demo/lamp/0 8140
```

It prints a key. Set the device to let in that key alone, then:

```
svrngs check 8140
svrngs share 8140 --program lamp --group <group>
```

The forwarder keeps its key in `iroh-forwarder.key` in the folder you run it
from (`--key <file>` to put it elsewhere), so the device keeps letting it in
after a restart. It meets the device at `relay.svrnme.sh`; `--relay <url>`
names another. A device homed on another relay is reached all the same.

## What a friend sees

A device that answers gets each request as svrngs sends it, with
`x-svrngs-person` and the other headers in
[the guide](../../docs/guide/build.md). Since the device lets in only this
forwarder, it can trust those headers.

A device that doesn't answer gets the asker a 502 with a Problem Details
body (RFC 9457) that says what happened, never a blank page:

- it refused the forwarder's key: the body names the key to let in;
- it never answered within 10 seconds: it may be off or away from its
  network.

## How it's made

Each connection to the port becomes one bi-stream to the device, its bytes
passed through untouched (`src/lib.rs`). The forwarder offers no protocol of
its own, so nothing can dial in to it. Its test (`tests/forward.rs`) runs a
device and the forwarder in one process: one request round-trips with its
person, and a device that lets in another key comes back as a 502 with
words.
`tests/esp32_lamp.rs` runs the device contract's lamp
(`../iroh-device/src/lamp.rs`), as the ESP32 starter runs it, behind it
the same way.
