import socket, sys, os, threading, time
# squat.py <proto> <port> : user B tries every bind, then a client asks 127.0.0.1:port who answers
proto, port = sys.argv[1], int(sys.argv[2])
kind = socket.SOCK_STREAM if proto == 'tcp' else socket.SOCK_DGRAM
held = []
def serve(s):
    try:
        if proto == 'tcp':
            s.listen(8)
            while True:
                c, _ = s.accept(); c.sendall(b'B'); c.close()
        else:
            while True:
                d, a = s.recvfrom(100); s.sendto(b'B', a)
    except Exception: pass
for fam, addr in [(socket.AF_INET, '127.0.0.1'), (socket.AF_INET, '0.0.0.0'), (socket.AF_INET6, '::'), (socket.AF_INET6, '::1')]:
    for opt in ['', 'ra', 'rp', 'ra+rp']:
        s = socket.socket(fam, kind)
        try:
            if 'ra' in opt: s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            if 'rp' in opt: s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
            if fam == socket.AF_INET6 and addr == '::': s.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 0)
            s.bind((addr, port))
            if proto == 'tcp': s.listen(8)
            held.append(s); threading.Thread(target=serve, args=(s,), daemon=True).start()
            print(f'  B uid={os.getuid()} bind {addr}:{port} [{opt or "plain"}]: BOUND')
        except OSError as e:
            print(f'  B uid={os.getuid()} bind {addr}:{port} [{opt or "plain"}]: refused ({e.strerror})'); s.close()
time.sleep(0.3)
got = []
for _ in range(6):
    c = socket.socket(socket.AF_INET, kind); c.settimeout(2)
    try:
        if proto == 'tcp': c.connect(('127.0.0.1', port)); got.append(c.recv(1).decode())
        else: c.sendto(b'?', ('127.0.0.1', port)); got.append(c.recvfrom(1)[0].decode())
    except Exception as e: got.append('none')
    c.close()
print('  a client asking 127.0.0.1 is answered by:', ''.join(got))
