# The holder: binds 127.0.0.1:<port>, TCP or UDP, plain, with SO_REUSEADDR, or (Windows) SO_EXCLUSIVEADDRUSE; answers "A".
import socket, sys, time
proto, mode, port, secs = sys.argv[1], sys.argv[2], int(sys.argv[3]), float(sys.argv[4])
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM if proto == "tcp" else socket.SOCK_DGRAM)
if mode == "reuse":
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
if mode == "exclusive":
    s.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
s.bind(("127.0.0.1", port))
if proto == "tcp":
    s.listen(16)
s.settimeout(0.5)
end = time.time() + secs
while time.time() < end:
    try:
        if proto == "tcp":
            c, _ = s.accept(); c.sendall(b"A"); c.close()
        else:
            _, a = s.recvfrom(64); s.sendto(b"A", a)
    except OSError:
        pass
