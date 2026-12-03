# Megatron worker-loss rehearsal — December 2, 2026

**Passed on one Mac.** Four native svrngs 1.16.0 (`6b7697bd`) processes held
separate group identities and data directories. A paced FFmpeg 9.0.2 source
produced six two-second clips, each a different color, with a 440 Hz tone.
Node 24.22.3 ran the camera service, two workers and recorder.

Both workers finished a clip before the capture completed. The driver
paused west's second FFmpeg process just after the worker received clip 2,
then killed that worker and its child. The svrngs door answered
`502 (away)`. East completed clip 3 and retried clip 2; it handled the rest
as the camera published them. Every other clip was dispatched once.

The recorder published exactly one MP4, in 11.67 s from its start while
the paced source ran. FFmpeg decoded all 360 video frames. The six colors
appeared in order; video was exactly 12 s, with AAC audio and the supplied
WebVTT cue in a subtitle track. The MP4 was 133,553 bytes, SHA-256
`b4ebba837d1c15664b93e25bee7bf8b971320009904d237dca59243fec53b8b7`.
The timing includes live capture, so it does not measure compute speedup.

First take: retry worked, but concatenating independently timestamped
clips lengthened the video to 12.407 s. The passing take kept the source
timestamps and copied the audio across clip boundaries. The rehearsal
now checks duration and decoded color order as well as the dispatch log.

Run from the repository root with `svrngs`, `node`, `ffmpeg` and `ffprobe`
on PATH. The output directory must be new.

```sh
python3 demo/runs/megatron/2026-12-02/rehearse.py "$(mktemp -d)/run"
```

A physical camera, mixed operating systems, a mounted archive and
separate-machine throughput were not exercised in this rehearsal.
