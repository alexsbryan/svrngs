"""Run the live-capture/worker-loss rehearsal against the installed svrngs.

Pass a new directory for isolated homes, logs and the resulting MP4.
The worker-loss instrument uses POSIX process groups, so run this on Mac/Linux.
"""

import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess as sp
import sys
import time

ROOT = Path(__file__).resolve().parents[4]
APP = ROOT / "apps/megatron/megatron.mjs"
SVRNGS = shutil.which("svrngs")
FFMPEG = shutil.which("ffmpeg")
if not SVRNGS or not FFMPEG:
    raise SystemExit("Install svrngs and ffmpeg first.")

work = Path(sys.argv[1]).resolve()
work.mkdir()
clips = work / "clips"
clips.mkdir()
processes = []


def env_for(role):
    home = work / role
    home.mkdir(exist_ok=True)
    return {**os.environ, "HOME": str(home), "SVRNGS_DIR": str(home / ".svrngs")}


def start(label, command, env=None):
    log = work / f"{label}.log"
    with log.open("w") as out:
        process = sp.Popen(command, cwd=ROOT, env=env, stdout=out, stderr=sp.STDOUT,
                           stdin=sp.DEVNULL, start_new_session=True)
    processes.append(process)
    return process, log


def until(read, reason, seconds=35):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if value := read():
            return value
        time.sleep(0.1)
    raise RuntimeError(f"Timed out: {reason}; logs: {work}")


def svrngs(env, *args):
    return sp.check_output([SVRNGS, *args], env=env, text=True, stderr=sp.STDOUT, timeout=35)


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return str(sock.getsockname()[1])


try:
    recorder = env_for("recorder")
    _, log = start("recorder", [SVRNGS, "new", "Workshop", "--as", "Recorder"], recorder)
    invite = until(lambda: re.search(r"svrngs://join/\S+", log.read_text()), "group invite")[0]

    shim = work / "shim"
    shim.mkdir()
    wrapper = shim / "ffmpeg"
    wrapper.write_text("""#!/bin/sh
if test -e "$FIRST_RENDER"; then
    : > "$SECOND_RENDER"
    kill -STOP "$$"
fi
: > "$FIRST_RENDER"
exec "$REAL_FFMPEG" "$@"
""")
    wrapper.chmod(0o700)
    west_started = work / "west-second-render"
    west_process = None
    for name, role in (
        ("workshop-camera", "camera"), ("render-west", "worker"), ("render-east", "worker")
    ):
        env = env_for(name)
        svrngs(env, "join", invite, "--as", name, "--no-run")
        _, node_log = start(f"{name}-node", [SVRNGS], env)
        until(lambda: (Path(env["SVRNGS_DIR"]) / "api").exists(), node_log)
        listener = port()
        args = [role, listener, *([str(clips)] if role == "camera" else [])]
        if name == "render-west":
            env = {**env, "PATH": f"{shim}:{env['PATH']}", "REAL_FFMPEG": FFMPEG,
                   "FIRST_RENDER": str(work / "west-first-render"), "SECOND_RENDER": str(west_started)}
        process, service_log = start(name, ["node", APP, *args], env)
        if name == "render-west":
            west_process = process
        until(lambda: listener in service_log.read_text(), service_log)
        svrngs(env, "share", listener, "--program", f"megatron-{role}", "--name", name,
               "--group", "Workshop")

    group = json.loads(svrngs(recorder, "ask", "/v1/groups"))["groups"][0]["id"]
    route = f"/v1/lends?namespace={group}"
    until(lambda: len([row for row in json.loads(svrngs(recorder, "ask", route))["lent"]
                       if row["name"] in {"workshop-camera", "render-west", "render-east"}]) == 3,
          "all three group lends")

    captions = work / "captions.vtt"
    captions.write_text("WEBVTT\n\n00:00:00.000 --> 00:00:02.000\nMegatron rehearsal\n")
    output = work / "workshop.mp4"
    recording, record_log = start(
        "record", ["node", APP, "record", "Workshop", "workshop-camera", output, "6",
                   "render-west", "render-east", "--", captions], recorder
    )
    colors = ["red", "lime", "blue", "yellow", "magenta", "cyan"]
    sources = ";".join(f"color={color}:size=640x360:rate=30:d=2[c{i}]"
                       for i, color in enumerate(colors))
    video = sources + ";" + "".join(f"[c{i}]" for i in range(6)) + "concat=n=6:v=1:a=0"
    capture, _ = start("capture", [
        FFMPEG, "-hide_banner", "-loglevel", "error", "-re", "-f", "lavfi", "-i",
        video, "-f", "lavfi", "-i", "sine=frequency=440",
        "-t", "12", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "60", "-sc_threshold", "0",
        "-c:a", "aac", "-f", "hls", "-hls_time", "2", "-hls_list_size", "0",
        "-hls_flags", "temp_file", "-hls_segment_filename", clips / "%d.ts", clips / "capture.m3u8",
    ])
    until(west_started.exists, "west worker to begin its second render")
    assert capture.poll() is None and not (clips / "5.ts").exists()
    assert not output.exists()
    os.killpg(west_process.pid, signal.SIGKILL)
    assert recording.wait(timeout=60) == 0, record_log.read_text()
    assert capture.wait(timeout=5) == 0

    log = record_log.read_text()
    assert "Clip 0 done by render-west" in log and "Clip 1 done by render-east" in log, log
    assert "render-west dropped clip 2" in log and "Clip 2 done by render-east" in log, log
    assert sorted(re.findall(r"Clip (\d+) done by", log)) == list("012345"), log
    assert all(log.count(f"Clip {number} →") == (2 if number == 2 else 1)
               for number in range(6)), log
    assert list(work.glob("*.mp4")) == [output]
    assert not list(work.glob(".megatron-*"))
    data = json.loads(sp.check_output(
        ["ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", output],
        text=True,
    ))
    assert [stream["codec_type"] for stream in data["streams"]] == ["video", "audio", "subtitle"]
    assert data["streams"][0]["nb_read_frames"] == "360"
    assert abs(float(data["streams"][0]["duration"]) - 12) < 0.02
    assert abs(float(data["streams"][1]["duration"]) - 12) < 0.1
    sp.run([FFMPEG, "-v", "error", "-xerror", "-i", output, "-enc_time_base:v", "demux",
            "-f", "null", "-"], check=True)
    pixels = sp.check_output([
        FFMPEG, "-v", "error", "-i", output, "-vf", r"select=not(mod(n\,60)),scale=1:1,format=rgb24",
        "-an", "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1",
    ])
    assert tuple(channel > 128 for channel in pixels) == (
        True, False, False, False, True, False, False, False, True,
        True, True, False, True, False, True, False, True, True,
    ), list(pixels)
    print(log.strip())
    print("Decoded all 360 video frames in the expected color order, with audio and a subtitle track.")
    print(output)
except sp.CalledProcessError as error:
    raise SystemExit(error.stdout or str(error)) from error
finally:
    for process in reversed(processes):
        if process.poll() is not None:
            continue
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
