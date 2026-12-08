# Another account's program: tries each bind on <port> while the holder has it, answers "B" on any it gets, and
# writes what happened to <out>.
import socket, sys, threading, time, getpass
proto, port, secs, out = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), sys.argv[4]
kind = socket.SOCK_STREAM if proto == "tcp" else socket.SOCK_DGRAM
log = open(out, "a")
def say(line):
    log.write(line + "\n"); log.flush()
def serve(s):
    s.settimeout(0.5)
    end = time.time() + secs
    while time.time() < end:
        try:
            if proto == "tcp":
                c, _ = s.accept(); c.sendall(b"B"); c.close()
            else:
                _, a = s.recvfrom(64); s.sendto(b"B", a)
        except OSError:
            pass
say(f"squatter account: {getpass.getuser()}")
held = []
for fam, addr in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET, "0.0.0.0"), (socket.AF_INET6, "::")):
    for opt in ("plain", "reuse"):
        s = socket.socket(fam, kind)
        try:
            if opt == "reuse":
                s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            if fam == socket.AF_INET6:
                s.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 0)
            s.bind((addr, port))
            if proto == "tcp":
                s.listen(16)
            held.append(s)
            threading.Thread(target=serve, args=(s,), daemon=True).start()
            say(f"  bind {addr} [{opt}]: BOUND")
        except OSError as e:
            say(f"  bind {addr} [{opt}]: refused ({e.errno} {e.strerror})")
            s.close()
time.sleep(secs)
