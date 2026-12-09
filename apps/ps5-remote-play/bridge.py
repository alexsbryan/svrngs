# SPDX-License-Identifier: AGPL-3.0-or-later
"""Loopback port adapters for a paired PS5."""

import argparse
import asyncio
from contextlib import ExitStack
from functools import partial
from ipaddress import IPv4Address, IPv4Network
import logging
import socket


LOOPBACK = "127.0.0.1"
WAKE_PORT = 9302
PORTS = (9295, 9296, 9297, WAKE_PORT)  # TCP session, UDP stream, probe, discovery/wake
HOME_PORTS = tuple(port + 10000 for port in PORTS)
PRIVATE = tuple(map(IPv4Network, ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")))
IDLE = 60  # seconds without packets in either direction
MAX_FLOWS = 8  # per UDP port; a reconnect can get a fresh socket
LOG = logging.getLogger("ps5-bridge")


async def copy(reader, writer):
    while chunk := await reader.read(65536):
        writer.write(chunk)
        await writer.drain()
    writer.write_eof()


async def tcp(target, reader, writer):
    try:
        upstream, out = await asyncio.wait_for(asyncio.open_connection(*target), 5)
        try:
            LOG.debug("TCP connected to %s:%d", *target)
            await asyncio.gather(copy(reader, out), copy(upstream, writer))
        finally:
            out.close()
    except (OSError, asyncio.TimeoutError) as err:
        LOG.debug("TCP to %s:%d ended: %s", *target, err)
    finally:
        writer.close()


class UdpBridge:
    def __init__(self, local, target):
        self.local, self.target = local, target
        self.loop = asyncio.get_running_loop()
        self.flows = {}  # local sender -> (connected socket, last activity)
        self.loop.add_reader(local, self.forward)
        self.sweep()

    def forget(self, peer):
        upstream, _ = self.flows.pop(peer)
        self.loop.remove_reader(upstream)
        upstream.close()
        LOG.debug("UDP flow closed: %s -> %s", peer, self.target)

    def sweep(self):
        for peer, (_, last) in list(self.flows.items()):
            if self.loop.time() - last >= IDLE:
                self.forget(peer)
        self.timer = self.loop.call_later(IDLE / 2, self.sweep)

    def close(self):
        self.timer.cancel()
        self.loop.remove_reader(self.local)
        for peer in list(self.flows):
            self.forget(peer)

    def forward(self):
        try:
            packet, peer = self.local.recvfrom(65535)
            if peer not in self.flows:
                if len(self.flows) >= MAX_FLOWS:
                    LOG.debug("UDP flow limit at %s; dropped packet from %s", self.target, peer)
                    return
                upstream = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                try:
                    upstream.setblocking(False)
                    upstream.connect(self.target)
                    self.loop.add_reader(upstream, self.reply, upstream, peer)
                except OSError:
                    upstream.close()
                    raise
                LOG.debug("UDP flow opened: %s -> %s", peer, self.target)
            else:
                upstream, _ = self.flows[peer]
            self.flows[peer] = upstream, self.loop.time()
            upstream.send(packet)
            if self.target[1] == WAKE_PORT and packet.startswith(b"WAKEUP "):
                LOG.debug("PS5 wake request forwarded to %s:%d", *self.target)
        except OSError as err:
            LOG.debug("UDP to %s dropped: %s", self.target, err)

    def reply(self, upstream, peer):
        try:
            packet = upstream.recv(65535)
            self.flows[peer] = upstream, self.loop.time()
            self.local.sendto(packet, peer)
        except OSError as err:
            LOG.debug("UDP from %s dropped: %s", self.target, err)


async def bridge(ports, targets):
    server = await asyncio.start_server(partial(tcp, targets[0]), LOOPBACK, ports[0], start_serving=False)
    async with server:
        with ExitStack() as cleanup:
            for port, target in zip(ports[1:], targets[1:]):
                local = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
                local.setblocking(False)
                local.bind((LOOPBACK, port))
                cleanup.callback(UdpBridge(local, target).close)
            await server.start_serving()
            for port, target in zip(ports, targets):
                protocol = "TCP" if port == ports[0] else "UDP"
                LOG.info("%s %s:%d -> %s:%d", protocol, LOOPBACK, port, *target)
            await server.serve_forever()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--debug", action="store_true")
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("home").add_argument("ps5", type=IPv4Address)
    modes.add_parser("client").add_argument(
        "ports", metavar="PLAY_PORT", nargs="+", type=int, help="session, stream, probe, and optional wake"
    )
    args = parser.parse_args()
    if args.mode == "home":
        if not any(args.ps5 in network for network in PRIVATE):
            parser.error("use the PS5's private IPv4 address on your home LAN")
        ports, targets = HOME_PORTS, [(str(args.ps5), port) for port in PORTS]
    else:
        count = len(args.ports)
        ports = PORTS[:count]
        if count not in (3, len(PORTS)) or len(set(args.ports)) != count or any(
            not 1 <= p <= 65535 or p in ports for p in args.ports
        ):
            parser.error("give the three or four distinct port numbers shown by svrngs Connect")
        targets = [(LOOPBACK, p) for p in args.ports]
    logging.basicConfig(level=logging.DEBUG if args.debug else logging.INFO, format="%(message)s")
    try:
        asyncio.run(bridge(ports, targets))
    except KeyboardInterrupt:
        pass
    except OSError as err:
        parser.exit(1, f"bridge could not start: {err}\n")


if __name__ == "__main__":
    main()
