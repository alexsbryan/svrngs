# A client asking 127.0.0.1:<port> ten times: which program answers, the holder (A) or the other account's (B).
import socket, sys
proto, port = sys.argv[1], int(sys.argv[2])
got = ""
for _ in range(10):
    c = socket.socket(socket.AF_INET, socket.SOCK_STREAM if proto == "tcp" else socket.SOCK_DGRAM)
    c.settimeout(2)
    try:
        if proto == "tcp":
            c.connect(("127.0.0.1", port)); got += c.recv(1).decode() or "-"
        else:
            c.sendto(b"?", ("127.0.0.1", port)); got += c.recvfrom(1)[0].decode()
    except OSError:
        got += "-"
    c.close()
print(f"  a client asking 127.0.0.1:{port} was answered by: {got}")
