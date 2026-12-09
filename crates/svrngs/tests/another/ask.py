# Another account's program (play.rs `as_another`, which sets ARGS: a port and the Host to ask for, in pairs): asks
# 127.0.0.1 at each port for the lend's /v1/models, and says the status and body it got.
import getpass
import urllib.request as u

print("account", getpass.getuser(), flush=True)
direct = u.build_opener(u.ProxyHandler({}))
for port, host in zip(ARGS[::2], ARGS[1::2]):  # noqa: F821
    ask = u.Request(f"http://127.0.0.1:{port}/v1/models", headers={"Host": host, "Authorization": "Bearer none"})
    try:
        print(host, direct.open(ask, timeout=30).status, flush=True)
    except Exception as e:
        print(host, getattr(e, "code", e), ascii(e.read().decode()) if hasattr(e, "read") else "", flush=True)
print("done", flush=True)
