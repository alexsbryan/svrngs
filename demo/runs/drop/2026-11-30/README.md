# Drop browser smoke — 2026-11-30

`NODE_DEBUG=drop node apps/drop/lend-smoke.mjs` exited 0 on macOS with
Node 24.22.3 and the checkout's svrngs 1.15.0. The smoke made a new group
in a temporary home, using the published group page and relay. All uploads
were synthetic. It closed the browsers and host and removed the test home.

| Check | Verdict |
| --- | --- |
| WebKit as iPhone 15 posts a PNG and note; desktop Chromium sees the named post without reloading and saves the PNG; WebKit saves a ZIP sent back | Passed; SHA-256 matched on both downloads |
| Chromium as Pixel 7 repeats the exchange | Passed; SHA-256 matched on both downloads |
| A fresh Chromium profile opens the copied board address and requests the copied file address | Passed; the board address sent it back to the group page, and the file address gave it neither an attachment nor the photo bytes |
| Closing during a partial upload, reopening a saved board, and running a second board with its own storage | Passed in `node --test apps/drop/server.test.mjs` |
| Physical phone picker, invite QR scan, and saving into the phone's Files app | Never ran |

The first real Chromium download with an HTML `download` attribute was
canceled without reaching Drop's HTTP server. With the same link as a
normal navigation and `Content-Disposition: attachment` from Drop's
server, both browser engines saved the named files.
