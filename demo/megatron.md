# Megatron: record one thing with three kinds of hardware

One group, three contributions: a camera or capture box publishes closed video
clips; two computers lend the same render operation; the recorder writes to
the archive folder its operator chooses. Use [the example app](../apps/megatron/README.md)
for all three roles. The nodes meet and authorize requests through unmodified
svrngs. The example owns scheduling and which files become the finished video.

1. Start a capture and ask for the first six two-second clips. Show the two
   named workers taking different clips before the capture finishes.
2. Stop one worker after it reports receiving a clip and before it returns it.
   Check that the capture keeps publishing and that the surviving worker handles
   the unfinished clip. A clip that already returned must not be sent again.
3. Open the one finished MP4 at the archive path. Verify clip count, order,
   and full decodability; when a WebVTT track is supplied, verify that it
   survived muxing. Neither a partial output nor a second recording counts.
4. Where the workers are separate physical machines, run the same clips with
   each worker separately and with both healthy. Compare elapsed time for the
   render and archive step with identical footage and pre-captured inputs.
   Record the hosts and network. A one-host rehearsal cannot establish speedup.

A rehearsal can use synthetic test video, four separate native node
processes (recorder, camera, two workers), and a fresh local output folder.
That judges group reach, live clip handoff, retry and file publication.
It leaves physical capture, NAS behavior, mixed-OS operation, speech
recognition, and separate-machine throughput unjudged.

[Native-node rehearsal, December 2](runs/megatron/2026-12-02/README.md).
