"""The stand-in's image, built byte for byte the same from the same inputs
(Containerfile, README.md "The stand-in"): one layer of busybox, its applets
and standin.sh, owned by root and dated the apt snapshot's day, so its
digest moves only when busybox or the stand-in does. No podman build: the
gate's build runs no container of its own.

    python3 standin-image.py <busybox> <standin.sh> <out: an OCI layout>
"""
import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
from pathlib import Path

# The apt snapshot's day (Containerfile), the time on every file and the image.
DAY = 1792454400  # 2026-10-20T00:00:00Z
CREATED = "2026-10-20T00:00:00Z"
ARCH = {"x86_64": "amd64", "aarch64": "arm64"}[os.uname().machine]


def entry(name, kind=tarfile.REGTYPE, mode=0o755, data=b"", link=""):
    info = tarfile.TarInfo(name)
    info.type, info.mode, info.mtime, info.linkname = kind, mode, DAY, link
    info.size = len(data)
    return info, io.BytesIO(data) if data else None


def layer(busybox, standin):
    applets = subprocess.run([busybox, "--list"], capture_output=True, text=True, check=True).stdout.split()
    entries = [entry("bin", tarfile.DIRTYPE), entry("bin/busybox", data=Path(busybox).read_bytes()),
               entry("data", tarfile.DIRTYPE, 0o777), entry("tmp", tarfile.DIRTYPE, 0o1777),
               entry("usr", tarfile.DIRTYPE), entry("usr/local", tarfile.DIRTYPE),
               entry("usr/local/bin", tarfile.DIRTYPE),
               entry("usr/local/bin/standin", data=Path(standin).read_bytes())]
    entries += [entry(f"bin/{a}", tarfile.SYMTYPE, 0o777, link="busybox") for a in sorted(set(applets)) if a != "busybox"]
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for info, data in sorted(entries, key=lambda e: e[0].name):
            tar.addfile(info, data)
    return out.getvalue()


def blob(out, data, media):
    digest = hashlib.sha256(data).hexdigest()
    (out / "blobs/sha256" / digest).write_bytes(data)
    return {"mediaType": media, "digest": f"sha256:{digest}", "size": len(data)}


def main(busybox, standin, out):
    out = Path(out)
    (out / "blobs/sha256").mkdir(parents=True)
    tar = layer(busybox, standin)
    config = json.dumps({
        "created": CREATED, "architecture": ARCH, "os": "linux",
        "config": {"Entrypoint": ["/usr/local/bin/standin"], "WorkingDir": "/data",
                   "Env": ["PATH=/usr/local/bin:/bin"], "StopSignal": "SIGTERM"},
        "rootfs": {"type": "layers", "diff_ids": [f"sha256:{hashlib.sha256(tar).hexdigest()}"]},
    }, sort_keys=True, separators=(",", ":")).encode()
    manifest = json.dumps({
        "schemaVersion": 2, "mediaType": "application/vnd.oci.image.manifest.v1+json",
        "config": blob(out, config, "application/vnd.oci.image.config.v1+json"),
        "layers": [blob(out, tar, "application/vnd.oci.image.layer.v1.tar")],
    }, sort_keys=True, separators=(",", ":")).encode()
    described = blob(out, manifest, "application/vnd.oci.image.manifest.v1+json")
    (out / "index.json").write_text(json.dumps({"schemaVersion": 2, "manifests": [described]}))
    (out / "oci-layout").write_text('{"imageLayoutVersion":"1.0.0"}')
    print(described["digest"])


if __name__ == "__main__":
    main(*sys.argv[1:])
