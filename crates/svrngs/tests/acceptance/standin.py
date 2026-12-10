#!/usr/bin/env python3
"""A program a person keeps running, for the acceptance suite
(crates/svrngs/tests/acceptance): it answers HTTP on 127.0.0.1 at the port
its first argument names, every path with one line that names it and the
words it was given, until it is stopped. Its other words say how it goes
wrong, as a person's programs do:

  --exit <code>       exit with <code> at once, answering nothing
  --exit-if <file>    exit 1 at once while <file> is there, else answer
  --udp [<port>...]   answer UDP instead, as a game's server does, on its
                      port and each named after: each datagram sent back
                      after the port it came to and a colon
"""
import http.server
import os
import selectors
import socket
import sys

port, rest = int(sys.argv[1]), sys.argv[2:]
if rest[:1] == ["--exit"]:
    print(f"standin: exiting {rest[1]} at once", flush=True)
    sys.exit(int(rest[1]))
if rest[:1] == ["--exit-if"] and os.path.exists(rest[1]):
    print(f"standin: {rest[1]} is there, so exiting 1", flush=True)
    sys.exit(1)
if rest[:1] == ["--udp"]:
    heard = selectors.DefaultSelector()
    for each in [port, *map(int, rest[1:])]:
        server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        server.bind(("127.0.0.1", each))
        heard.register(server, selectors.EVENT_READ, each)
    print(f"standin: answering UDP on {sys.argv[1:]}", flush=True)
    while True:
        for key, _ in heard.select():
            said, back = key.fileobj.recvfrom(65535)
            key.fileobj.sendto(f"{key.data}:".encode() + said, back)


class Answer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        said = f"standin answers on {port}: {sys.argv[1:]}\n".encode()
        self.send_response(200)
        self.send_header("content-type", "text/plain")
        self.send_header("content-length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)

    def log_message(self, *args):
        pass


server = http.server.HTTPServer(("127.0.0.1", port), Answer)
print(f"standin: answering on {port}", flush=True)
server.serve_forever()
