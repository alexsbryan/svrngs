# One Mac, two svrngs nodes, three stand-in sockets

**Passed: socket wiring.** macOS, svrngs 1.15.0 from the `3833aa82`
checkout. Ran `cargo build -p svrngs` and
`python3 -B apps/ps5-remote-play/rehearse.py target/debug/svrngs`.

| Check | Observation |
| --- | --- |
| TCP session port | The home fixture waited for a half-close and replied through both adapters. |
| UDP stream port | The 1468-byte request came back with the stream fixture's tag. |
| UDP probe port | The 128-byte request came back with the probe fixture's tag. |
| Stop sharing | After unsharing `ps5-stream`, the previously working sender got no reply. |

Swapping the two UDP Play ports in the client launch made the stream check
fail; restoring the order passed. An instrumented rehearsal showed iroh
selecting `Ip(…)` after a relay dial, before the mock traffic. Both nodes
were on the same Mac, and no sustained bitrate was exercised.

**Never ran:** a real PS5, Chiaki-ng on a Steam Deck or Linux desktop, or
the visit across two internet connections. The [run-of-show](../../../ps5-remote-play.md)
is the next test.
