# A device on your network, lent

A device that speaks HTTP on your home network, a lamp, a plug or a printer,
joins your group through a computer that runs svrngs. `forwarder.py` sits on
that computer: it takes requests on 127.0.0.1, passes each to the device,
and serves the device's description beside it, linked from every answer, so
a program that opens the lend learns how to use it. It needs Python 3.10 or
newer and nothing else.

## Run it

Write what your device answers in `lamp.td.json`'s place, a W3C Thing
Description, using the paths the device itself serves. The one here is an
example: a lamp that answers `GET /state` and takes `POST /state`.

```
python3 forwarder.py http://192.168.1.40 8140 --description lamp.td.json
svrngs check 8140
svrngs share 8140 --program lamp --group <group>
```

`svrngs check` asks it what a lend's door would and says what to fix. Your
group then opens the lamp at its lend's address; svrngs never reaches the
device itself, only the forwarder on this computer.

## How it's made

Each answer gets `Link: </description.json>; rel="service-desc"`, the
link [Make your service explain itself](../../docs/guide/build.md#make-your-service-explain-itself)
asks for. A device that doesn't answer gets a Problem Details body (RFC
9457) with status 502. For a device on USB, serial or Bluetooth, write a
small HTTP server in this one's place, as
[`apps/ps5-remote-play/bridge.py`](../ps5-remote-play/bridge.py) carries a
console's ports.
