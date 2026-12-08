### Make your service explain itself

A program that opens your lend, an agent among them, has to learn how your
service is used. Tell it: describe your service, serve the description,
link it from `/`, and check.

**Describe it** in one of the two formats svrngs reads: OpenAPI 3.1 (3.2
if it streams Server-Sent Events) for any HTTP service, or a W3C Thing
Description 1.1 for a device. Most web frameworks write OpenAPI for you on
a setting, and any service can serve a file you write by hand. A
description needs:

- a title, and what the service does in a line (OpenAPI's `info.summary`;
  a Thing Description's `title` and `description`);
- an id and a summary on every operation (`operationId` and `summary`);
- a schema for each request and answer body;
- no address of your computer. Leave `servers` out, or write a path such as
  `/api`: people reach your service at its lend's address, not yours.

Examples help whoever reads it. An MCP server needs none of this: the
protocol describes its tools.

**Serve it and link it.** Put the links on your answer to `GET /`, as a
header:

```
Link: </openapi.json>; rel="service-desc", </docs>; rel="service-doc", </health>; rel="status"
```

`service-desc` is the description, `service-doc` is docs for people, and
`status` says whether your service is up. A static site that can't set a
header puts the same links in its page:
`<link rel="service-desc" href="/openapi.json">`. Each link is a path on
your service: `/openapi.json` works, and `http://127.0.0.1:8000/openapi.json`,
another address, or a link with `anchor` is dropped. Links on any answer to
`/` count, a 404 or a redirect included.

When you lend it, svrngs reads these links once and lists them with your
lend in `/v1/lends`, as `links`, with when it read them, so a program finds
them in the list it starts from, without asking your service. svrngs never
keeps or serves the description itself. Share it again after you change the links.

Two habits help a program use your service well. When you refuse a
request, say what would work: answer with a Problem Details body (RFC 9457)
that names the right path or method, not a bare 404. And where a write can
be previewed, offer a preview, as a plotter's `GET /paper.svg` shows the
page before and after a drawing.

**Check it:**

```
svrngs check 8000
```

It asks your service what a lend's door would, and says for each line
whether it passed, failed, couldn't be judged, or never ran, with the fix:

| Line | What it asks |
|---|---|
| answers at / | `GET /` answers |
| linked | its links are paths on your service; with none, whether a description sits where frameworks put one |
| parses | the description is OpenAPI 3 or a Thing Description, with what it needs above |
| true | each GET the description gives answers with the status, type and schema it says |
| service-doc, status | each answers |

It lists each GET before sending it, fills a value only from an `example`
in your description, and never sends a write: test writes on a copy of your
service, with a tool such as Schemathesis. It exits 0 when nothing failed,
1 when something did, 3 when it couldn't judge (nothing answered), and 4
when your service links no description. A description is your service's
own words. Your lend's terms, what it keeps back and who may open it, still
decide what reaches your service.

### Devices

A lend reaches only a program on your own computer, so a device joins
through a small bridge on a computer running svrngs:

| Device | Joins through |
|---|---|
| speaks HTTP on your home network | a forwarder, a few lines: [`apps/forwarder/`](../../apps/forwarder/) |
| USB, serial or Bluetooth | a small HTTP bridge |
| MQTT or CoAP | a raw lend (`--tcp` or `--udp`) for a group you trust, or an HTTP bridge |
| Matter or Zigbee | its controller, such as Home Assistant |

The bridge, or the device if it speaks HTTP, serves the description and the
link; svrngs serves neither. A Thing Description fits on a device as a file.

Long work, a plot, a print or a slow job, takes one shape, so a program
learns it once. Starting it answers `201 Created` with a `Location` where
its state is. `GET` there reads `pending`, `running`, `completed` or
`failed`, `DELETE` there cancels it, and an error is a Problem Details
body. Describe those paths like any other. Nothing here stops a machine in
an emergency: keep its own stop, its time limits and its hardware switch.

