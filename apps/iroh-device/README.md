# The device side of svrngs's device contract

`src/lamp.rs` is what a device that runs iroh does to be lent through
svrngs. The lamp is its example. The starters build on it:
[the ESP32's](../iroh-device-esp32/README.md) and
[any Linux computer's, a Raspberry Pi's included](../iroh-device-linux/README.md).

## The contract

- The device serves HTTP/1.1 on an ALPN of its own, one bi-stream per
  request. It reads each request's head to its blank line, and then the
  body its `content-length` names. A head can arrive in pieces.
- Until it pairs, it lets any key connect, and answers only the pairing
  ask. Anything else gets 403 and the words "This lamp isn't paired yet."
- The pairing ask is `POST /svrngs-pair`, with the one-time code as a
  plain-text body. `svrngs share <ticket> --alpn <alpn> --pair <code>`
  sends it from the computer's own key.
  - The right code: `200`, and the device lets in the asker's key alone
    from then on. The code is spent.
  - A wrong code: `403` with words. The code stands.
  - Any guess sooner than 3 seconds after the last one, from any key:
    `429` with `retry-after`. 80 bits of code at one guess every 3
    seconds can't be guessed.
  - The paired key asking again: `200`, so a lost answer can be asked
    again.
- Once paired, it closes a connection from any other key at once, with a
  reason in words that says how a person at the device pairs it again. It
  never unpairs over the network.
- Since only svrngs's computer gets in, the device can trust the
  `x-svrngs-*` headers it is sent, such as `x-svrngs-person`.

`LetIn` holds this in its type: a lamp boots `Unpaired` with a code or
paired with `One` key. There is no way to let anyone in.
`tests/contract.rs` runs it against svrngs's own endpoint, built as a node
builds it.
