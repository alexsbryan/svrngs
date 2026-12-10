# SPDX-License-Identifier: AGPL-3.0-or-later
"""One-machine wiring rehearsal: four stand-in sockets, two real svrngs nodes."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import socket
import socketserver
import subprocess
import sys
import tempfile
from threading import Thread
import time

from bridge import PORTS, HOME_PORTS, LOOPBACK


class Control(socketserver.StreamRequestHandler):
    def handle(self):
        data = self.rfile.read()  # reply only after the client half-closes
        if data:
            self.wfile.write(b"control:" + data)


class Datagram(socketserver.BaseRequestHandler):
    def handle(self):
        data, sock = self.request
        sock.sendto(str(self.server.server_address[1]).encode() + b":" + data, self.client_address)


def wait_for(observe, what):
    until = time.monotonic() + 15
    while time.monotonic() < until:
        if got := observe():
            return got
        time.sleep(0.1)
    raise RuntimeError(f"timed out waiting for {what}")


def probe(sock, port, want):
    sock.settimeout(0.6)
    for _ in range(5):
        sock.sendto(want, (LOOPBACK, port))
        try:
            got, source = sock.recvfrom(65535)
        except TimeoutError:
            continue
        assert source == (LOOPBACK, port), source
        return got
    return None


def rehearse(binary):
    group = "ps5-rehearsal"
    names = ("ps5-session", "ps5-stream", "ps5-probe", "ps5-wake")
    # Run beside the actual home bridge, which may already hold HOME_PORTS.
    home_ports = tuple(port + 1000 for port in HOME_PORTS)
    here = Path(__file__).resolve().parent
    python = [sys.executable, "-B"]
    with ExitStack() as cleanup:
        def start(args, env=None):
            process = subprocess.Popen(args, env=env, cwd=here, stdin=subprocess.DEVNULL)
            def stop():
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(3)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
            cleanup.callback(stop)
            return process

        def run(env, *args):
            result = subprocess.run([binary, *args], env=env, timeout=25, capture_output=True, text=True)
            if result.returncode:
                raise RuntimeError(f"svrngs {args[0]} exited {result.returncode}: {result.stderr}")
            return result.stdout

        def listen(process, port):
            def connected():
                if process.poll() is not None:
                    raise RuntimeError(f"bridge exited {process.returncode} before listening on {port}")
                try:
                    with socket.create_connection((LOOPBACK, port), timeout=0.3):
                        return True
                except OSError:
                    return False
            wait_for(connected, f"bridge TCP listener on {port}")

        root = Path(cleanup.enter_context(tempfile.TemporaryDirectory(prefix="ps5-rehearsal-")))
        def isolated(name):
            path = root / name
            path.mkdir()
            # A free port, never 7876, where this host's own svrngs may be.
            fresh = here.parents[1] / "web/tests/fresh.mjs"
            subprocess.run(["node", fresh, path / "data"], check=True)
            return dict(os.environ, HOME=str(path), SVRNGS_DIR=str(path / "data"))

        home, client = isolated("home"), isolated("client")
        start([binary, "relay", "--at", "127.0.0.1:37900", "--open"], home)
        for env in home, client:
            start([binary], env)
            wait_for((Path(env["SVRNGS_DIR"]) / "api").exists, "svrngs API")
        made = run(home, "new", group, "--as", "Home", "--relay", "http://127.0.0.1:37900")
        link = re.search(r"svrngs://join/\S+", made)
        assert link, "missing native group link"
        run(client, "join", link[0], "--as", "Client")

        targets = []
        fixtures = [(socketserver.ThreadingTCPServer, Control)]
        fixtures.extend((socketserver.UDPServer, Datagram) for _ in PORTS[1:])
        for cls, handler in fixtures:
            server = cleanup.enter_context(cls((LOOPBACK, 0), handler))
            Thread(target=server.serve_forever, daemon=True).start()
            cleanup.callback(server.shutdown)
            targets.append(server.server_address)
        outbound = start(python + ["-c", f"import asyncio; from bridge import bridge; asyncio.run(bridge({home_ports!r}, {targets!r}))"])
        listen(outbound, home_ports[0])
        # One set: the session decides who and how many; the rest go with it, so the friend connects once.
        for port, raw, name in zip(home_ports, ("--tcp", "--udp", "--udp", "--udp"), names):
            terms = ["--group", group, "--limit", "1"] if name == names[0] else ["--with", names[0]]
            run(home, "share", str(port), raw, "--name", name, "--program", "ps5", *terms)

        def ask(route, msg=None):
            return json.loads(run(client, "ask", route, *([json.dumps(msg)] if msg else [])))

        namespace = ask("/v1/groups")["groups"][0]["id"]
        def offers():
            rows = {l["name"]: l for l in ask(f"/v1/lends?namespace={namespace}")["lent"]}
            return rows if all(n in rows for n in names) else None

        lent = wait_for(offers, "all four lends")
        # Connect once, at Chiaki's session port: the set's spacing carries the other three to Chiaki's own.
        ask("/v1/play", {"on": {"key": lent[names[0]]["key"], "name": names[0], "local_port": PORTS[0]}})

        def ready():
            rows = {r["name"]: r for r in ask("/v1/play")}
            return all(
                name in rows and rows[name]["open"]["is"] == "at" and rows[name]["at"] == f"{LOOPBACK}:{port}"
                for name, port in zip(names, PORTS)
            )

        wait_for(ready, "all four fixed Connect ports")
        with socket.create_connection((LOOPBACK, PORTS[0]), timeout=4) as sock:
            sock.sendall(b"session")
            sock.shutdown(socket.SHUT_WR)
            with sock.makefile("rb") as stream:
                assert stream.read() == b"control:session", "TCP session did not cross both bridges"
        print("passed TCP session with half-close", flush=True)
        media = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        network = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        wake = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        for i, size, sock in [(1, 1468, media), (2, 128, network), (3, 128, wake)]:
            data = os.urandom(size)
            expected = str(targets[i][1]).encode() + b":" + data
            assert probe(sock, PORTS[i], data) == expected, f"UDP port {PORTS[i]} answered incorrectly"
            print(f"passed UDP {PORTS[i]} with {size}-byte requests", flush=True)
        run(home, "unshare", names[1])
        time.sleep(2)
        assert probe(media, PORTS[1], b"after unshare") is None, "stream still answered after unshare"
        print("passed: the stream lend stopped carrying packets after unshare", flush=True)


if __name__ == "__main__":
    rehearse(Path(sys.argv[1]).resolve())
