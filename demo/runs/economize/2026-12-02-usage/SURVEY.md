# Shared HTTP usage: economizing pass

The baseline lean check was 31,286 non-JavaScript and 9,187 JavaScript
product lines, both at their caps. With this implementation the check reads
31,477 and 9,211: +191 and +24. Core remains 3,537 at its cap.

Inventory before adding code: `door::Using` already counts people using a
lend now; `door::Carriage` already counts streamed response body bytes at
debug; `GET /lent` already supplies each owner row; `rusqlite = 0.41.0` was
already in the lock and node test dependencies. None kept request totals or
request body bytes. The implementation reuses those three paths and moves
the existing SQLite dependency to the product. It adds no model or Jellyfin
adapter, HTTP endpoint, group record entry, or metrics server.

The local SQLite writer needs a separate thread: putting disk writes in
the live `Using` task would make admission wait for storage. A write error
makes the snapshot unreadable; a missing row means zero since the ledger's
creation. Both body meters follow the stream rather than `Content-Length`.
An attempted five-line cut of `Received::add` was rejected by clippy: field
capture would drop the meter before streaming. It was restored. The first
full gate then found that `MapFrame` loses the body's exact size hint,
changing a programmatic fixed-length upload to chunked framing. The door
now retains the exact length; folding the ledger's read and snapshot kept
that correction under the approved ceiling. No further cut was found
without losing kept counts, byte accuracy, or the explicit failure state.

The operator approved up to +192 non-JavaScript and +24 JavaScript on
2026-12-02. The caps use +191 and +24, lowered to where the pass landed.
The demo still needs a real model and Jellyfin run from
another computer; the focused door test uses a 64 MiB programmatic upload
and a ranged download as an independent byte judge.
