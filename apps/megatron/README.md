# Megatron

Record clips on one machine, render them on computers your group lends,
and put one MP4 in a folder you choose. The recorder uses group lends and
lets you pick which workers will receive the footage. Run the following
from a checkout outside your synced group folder. Use Node 24 or later and FFmpeg;
the workers need an FFmpeg build with `libx264`. Start with a test group.

## Capture

On the capture computer, make a new empty `clips` directory and run:

```sh
node apps/megatron/megatron.mjs camera 9081 clips
```

```sh
svrngs share 9081 --program megatron-camera --name workshop-camera --group Workshop
```

## Workers

On each worker, run the same operation, using a distinct lend name on each
computer. Keep the worker process running while you do this.

```sh
node apps/megatron/megatron.mjs worker 9082
```

```sh
svrngs share 9082 --program megatron-worker --name render-west --group Workshop
```

## Record

In another terminal on the capture computer, start producing six short
clips in real time:

```sh
ffmpeg -re -f lavfi -i "testsrc2=size=640x360:rate=30" -t 12 \
  -c:v libx264 -pix_fmt yuv420p -g 60 -sc_threshold 0 \
  -f hls -hls_time 2 -hls_list_size 0 -hls_flags temp_file \
  -hls_segment_filename 'clips/%d.ts' clips/capture.m3u8
```

For a physical camera, replace the test input with FFmpeg's capture options
for that device. Keep `temp_file` so the camera lend sees complete clips.
Use one continuous capture, with AAC if it includes sound.

As capture starts, on a computer in the group, name the camera and both
workers. Use a new output path in an existing directory. The archive can
be a mounted folder that supports hard links.

```sh
node apps/megatron/megatron.mjs record Workshop workshop-camera workshop.mp4 6 render-west render-east
```

To include an existing subtitle track, append `-- captions.vtt`. To compare
with a single worker, repeat on the same clips with only that worker and a
new output path. The log names the destination and result of each clip. To
rehearse failure, stop one worker after it prints `Rendering`; the
recorder retires it and retries its unfinished clip on a worker you named.
If all selected workers go away, the command fails without publishing an
MP4. The example uses software encoding and does not transcribe audio.

Run of show (svrn-docs `rings/demo/megatron.md`).
