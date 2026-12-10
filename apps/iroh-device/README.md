# The device side of svrngs's device contract

`src/lamp.rs` is what a device that runs iroh does to be lent through
svrngs: it serves HTTP on an ALPN of its own, lets in one key, and reads
each request whole. The lamp is its example. The starters build on it:
[the ESP32's](../iroh-device-esp32/README.md).
