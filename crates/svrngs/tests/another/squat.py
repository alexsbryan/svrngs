# Another account's program (play.rs `as_another`, which sets ARGS: `tcp` or `udp` and a port, in pairs): tries each
# bind at each port, says which it got, and answers "B" for 12 s on any it holds.
import socket
import threading
import time


def serve(s, tcp):
    while True:
        try:
            if tcp:
                c, _ = s.accept()
                c.sendall(b"B")
                c.close()
            else:
                _, a = s.recvfrom(64)
                s.sendto(b"B", a)
        except OSError:
            pass


ADDRS = ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET, "0.0.0.0"), (socket.AF_INET6, "::1"), (socket.AF_INET6, "::"))
for proto, port in zip(ARGS[::2], ARGS[1::2]):  # noqa: F821
    tcp = proto == "tcp"
    for fam, addr in ADDRS:
        for opt in ("plain", "reuse"):
            s = socket.socket(fam, socket.SOCK_STREAM if tcp else socket.SOCK_DGRAM)
            try:
                if opt == "reuse":
                    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                s.bind((addr, int(port)))
                if tcp:
                    s.listen(16)
                threading.Thread(target=serve, args=(s, tcp), daemon=True).start()
                print(proto, port, addr, opt, "BOUND", flush=True)
            except OSError as e:
                print(proto, port, addr, opt, "refused", e.errno, flush=True)
print("tried", flush=True)
time.sleep(12)
print("done", flush=True)
