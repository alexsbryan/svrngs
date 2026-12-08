# SPDX-License-Identifier: AGPL-3.0-or-later
"""A device on the home network, lent through svrngs: forwards every request on 127.0.0.1 to it, and serves its
description beside it, linked from every answer (docs/guide/build.md, "Devices")."""

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import urllib.error
import urllib.request

DESCRIPTION = "/description.json"
LINK = f'<{DESCRIPTION}>; rel="service-desc"'
DROPPED = {"connection", "keep-alive", "transfer-encoding", "host", "content-length"}


def handler(device, description):
    class Forward(BaseHTTPRequestHandler):
        def answer(self, status, headers, body):
            self.send_response(status)
            for name, value in headers:
                if name.lower() not in DROPPED | {"link"}:
                    self.send_header(name, value)
            self.send_header("Link", LINK)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def forward(self):
            if self.command == "GET" and self.path == DESCRIPTION:
                return self.answer(200, [("Content-Type", "application/td+json")], description)
            size = int(self.headers.get("Content-Length") or 0)
            sent = urllib.request.Request(device + self.path, data=self.rfile.read(size) or None, method=self.command)
            for name, value in self.headers.items():
                if name.lower() not in DROPPED:
                    sent.add_header(name, value)
            try:
                with urllib.request.urlopen(sent, timeout=10) as got:
                    self.answer(got.status, got.getheaders(), got.read())
            except urllib.error.HTTPError as got:
                self.answer(got.code, got.headers.items(), got.read())
            except OSError as why:
                body = f'{{"title": "The device did not answer", "detail": "{why}"}}'.encode()
                self.answer(502, [("Content-Type", "application/problem+json")], body)

        do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = forward

    return Forward


def main():
    asked = argparse.ArgumentParser(description=__doc__)
    asked.add_argument("device", help="the device's address on your network, as http://192.168.1.40")
    asked.add_argument("port", type=int, help="the port on this computer to lend, as 8140")
    asked.add_argument("--description", default=Path(__file__).with_name("lamp.td.json"), type=Path)
    said = asked.parse_args()
    served = ThreadingHTTPServer(("127.0.0.1", said.port), handler(said.device.rstrip("/"), said.description.read_bytes()))
    print(f"{said.device} on 127.0.0.1:{said.port}, described at {DESCRIPTION}: svrngs share {said.port} --program <name>")
    served.serve_forever()


if __name__ == "__main__":
    main()
