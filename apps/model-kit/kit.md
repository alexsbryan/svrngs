# The starter kit

Eight jobs a group can run on its own computers, one per section. Each
section names the model, what it's good and bad at, the computer it needs,
and how to host it. A person reads this, and so does a coding agent:
`describe.mjs` joins each section to what your group lends now, by the id at
its heading (or its **Listed as** line, when the server names itself).

The kit is a suggestion that works: change any part of it. Each job names
a model; its download commands pin the suggested files to revisions and
check their sha256, along with the program that runs them. The
sha256 only tells you that you got the file we meant; it is not a rule
about what you may run. Already have a GGUF of the model, in any size or
quantization that fits your computer? Skip line 1 and put its path in
line 2. A smaller file needs less memory and answers faster, a little less
well; a larger one the other way. Line 2 names the job (`--alias embed`,
say), so a program calls `<you>/embed` whatever file is behind it.

Every program here is open source and needs no Docker, Ollama or Python.
Sizes and hardware are from each model's card and file list, checked
2026-11-28. Memory figures marked *estimate* are arithmetic, not measured.
How fast each job runs on your computer is not known until you run it.

Each job also says **Open**. `page` means its shared root is a useful phone
page for that job; `address` means friends should see its program address
first. The latter includes jobs whose server has no browser page, and jobs
whose page asks for the wrong kind of work. In either case, the API path is
tested separately; a page loading does not prove a program request works.

## Host a job

1. Open a terminal and paste the job's download and setup commands for
   your computer.
   It downloads the program and the model files into `~/model-kit/<job>`,
   checks each file's sha256, and prints `OK` beside each file, or `FAILED`
   beside the one that didn't match. Nothing runs if one fails. Already
   have the model, or a program that runs it? Skip this line.
2. Paste the `svrngs run` line; if you skipped the download, put your own
   file's path where the command names the suggested one. It starts with `svrngs run <job>
   --port <port> --`: svrngs shows you what it will run and in which folder.
   Press Enter, and svrngs keeps it
   running, even after a restart. svrngs keeps it only if it answers on its
   port within 30 seconds; if not, it stops it and shows what it printed.
3. From svrngs's source folder, run
   `node apps/model-kit/check-local.mjs <job> http://127.0.0.1:<port>`
   with the job and the port you are going to lend. For `voice`, check the
   page on 8113; for `transcribe-any`, check the wrapper on 8110. It asks
   `/v1/models`, sends a real request of the job's **Kind**, and checks
   the browser root when **Open** says `page`. A swapped model id works
   if it is the only listed one; with several ids, give the intended id
   as a third argument. Fix a failed check before lending.
4. On your home page, press **Look for programs running on this
   computer**, then open the line for the job's port and lend it to your
   group. Use the job's name, such as `embed`, for **Its name:**.
5. For a job marked **Open: address**, open its row under **What you lend**
   and tick **For programs**. Check the shared address on a phone: it should
   give the friend the address and **Play**, rather than a misleading chat
   page. For **Open: page**, open it on a phone and make one real request.
   Run `node apps/model-kit/describe.mjs` from a group member's computer
   to test the program route for every listed job. It reports failed or
   asleep jobs separately from ones that answer their declared kind.

Your friends then reach the job as `<you>/<job>` through their own Pantry
(`apps/pantry/`). What they send it goes to your computer and nowhere else.

The lines below are for an Apple silicon Mac and for Linux on x86-64. On
Linux, line 1 uses `sha256sum` where a Mac uses `shasum -a 256`.

## embed

Find related material: it turns a piece of text into a list of numbers, so a
program can find the texts closest to it.

- **Kind:** embeddings
- **Open:** address
- **Model:** Qwen3-Embedding-0.6B, Q8_0, from Qwen's own GGUF. Apache-2.0.
- **Good at:** text in over 100 languages, code included, up to 32k tokens
  at once. Small and quick, and fine on a CPU.
- **Bad at:** it only ranks; it doesn't read or answer. Its card says
  retrieval is 1 to 5% worse when a query has no one-line task in front of
  it (`Instruct: <task>` then `Query: <text>`), so a program should add one.
- **Hardware:** any recent Mac or PC. The file is 639 MB.
- **Your own file:** any GGUF of Qwen3-Embedding-0.6B that `llama-server`
  reads will do in line 2's `-m`. Numbers from two different files don't
  compare with each other, so when the file changes, a program has to
  turn what it stored into numbers again.

| File | Size | sha256 |
|---|---|---|
| [`Qwen3-Embedding-0.6B-Q8_0.gguf`](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/370f27d7550e0def9b39c1f16d3fbaa13aa67728/Qwen3-Embedding-0.6B-Q8_0.gguf) | 639,150,592 | `06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439` |
| [llama.cpp b12835, Mac](https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz) | 16,932,348 | `57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7` |
| [llama.cpp b12835, Linux CPU](https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-x64.tar.gz) | 23,525,705 | `8837fe8133ed9da785b83d694ebec67cee71bb7ccbfb507440c70d5694b6eff1` |

Mac, line 1:

```
mkdir -p ~/model-kit/embed && cd ~/model-kit/embed && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz -o Qwen3-Embedding-0.6B-Q8_0.gguf https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/370f27d7550e0def9b39c1f16d3fbaa13aa67728/Qwen3-Embedding-0.6B-Q8_0.gguf && printf '%s  %s\n' 57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7 llama.tar.gz 06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439 Qwen3-Embedding-0.6B-Q8_0.gguf | shasum -a 256 -c && tar xzf llama.tar.gz
```

Linux, line 1:

```
mkdir -p ~/model-kit/embed && cd ~/model-kit/embed && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-x64.tar.gz -o Qwen3-Embedding-0.6B-Q8_0.gguf https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/370f27d7550e0def9b39c1f16d3fbaa13aa67728/Qwen3-Embedding-0.6B-Q8_0.gguf && printf '%s  %s\n' 8837fe8133ed9da785b83d694ebec67cee71bb7ccbfb507440c70d5694b6eff1 llama.tar.gz 06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439 Qwen3-Embedding-0.6B-Q8_0.gguf | sha256sum -c && tar xzf llama.tar.gz
```

Line 2, both:

```
svrngs run embed --port 8101 -- ~/model-kit/embed/llama-b12835/llama-server -m ~/model-kit/embed/Qwen3-Embedding-0.6B-Q8_0.gguf --alias embed --embedding --pooling last --host 127.0.0.1 --port 8101
```

Lend it as `embed`, then under **What you lend** tick **For programs** on its
row. The group sees Play and its address first, because this job returns
numbers to a program; llama-server's chat page can produce text, but it is
not an embedding test. The address still answers `GET /v1/models` and
`POST /v1/embeddings` with model `embed`. Test it through Pantry's
`describe.mjs`, which sends a real embedding request.

## transcribe

Transcribe audio, and say who spoke when.

- **Kind:** transcription
- **Open:** page
- **Listed as:** `parakeet-tdt-0.6b-v3.oss-align.q8_0`. nemo-speech names
  its model itself, so a program calls this job as
  `<person>/parakeet-tdt-0.6b-v3.oss-align.q8_0`. It also lists
  `diarization`, which `describe` shows as not in the kit: that is this
  same server's who-spoke-when, below.
- **Model:** NVIDIA Parakeet TDT 0.6B v3, q8_0, CC-BY-4.0: credit NVIDIA
  where you use it. Who spoke when comes from a second model, Sortformer
  (streaming, up to 4 speakers), also CC-BY-4.0. Both files are the ones
  NeMo-Speech.cpp's own model index pins, by the same revision and sha256.
- **Good at:** 25 European languages, English and Spanish among them, with
  punctuation, capitals and a time for each word. Long recordings.
- **Bad at:** any language outside those 25: host `transcribe-any` for
  those. It takes WAV files only. How well it gets names, paths, error codes
  and numbers is not yet measured.
- **Hardware:** any recent Mac or PC. The files are 861 MB together.
- **Runtime:** NVIDIA's NeMo-Speech.cpp v0.3.0, `nemo-speech serve`. It
  answers `/v1/models`, `/v1/audio/transcriptions` and
  `/v1/audio/diarizations` itself. A diarization request names no model, so
  a program sends it by path through Pantry:
  `/<person>/<lend>/v1/audio/diarizations`, and gets back
  `{"segments":[{"start","end","speaker"}]}`. A transcription answers
  `{"text"}`; with `response_format=verbose_json` and `diarization=true` it
  also gives each word its start, end and speaker.
- **Seen running** on an M2 Max: it answered its port 24 seconds after
  starting, under `svrngs run`'s 30, so a slower computer may need a
  second try. A 5-second clip took under a tenth of a second.
- **Your own file:** another GGUF of Parakeet TDT 0.6B v3 that nemo-speech
  reads will do in `--asr-model`, but nemo-speech lists it by that file's
  own model name, not the one above: programs call it by that name, and
  `describe` shows it as not in the kit.

| File | Size | sha256 |
|---|---|---|
| [`parakeet-tdt-0.6b-v3.q8_0.gguf`](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3/resolve/541d1f99c6b0c3cd0b11a95167540bb8edefd82b/parakeet-tdt-0.6b-v3.q8_0.gguf) | 713,975,456 | `e3880d0aaaaf2c308ea2c35016b2b895c423eb3fda924c1b463d1c19b7f4d32e` |
| [`diar_streaming_sortformer_4spk-v2.q8_0.gguf`](https://huggingface.co/nvidia/diar_streaming_sortformer_4spk-v2/resolve/5240a64075176943f677d30fa2171c780229f341/diar_streaming_sortformer_4spk-v2.q8_0.gguf) | 147,075,776 | `0679cfeb1ce356d0dea9470b31274f4bfc7eb927497d82005483770666da998a` |
| [NeMo-Speech.cpp v0.3.0, Mac Metal](https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v0.3.0/nemo-speech-0.3.0-macos-aarch64-metal.tar.gz) | 7,239,335 | `2b972ed8b5dba07492212acf8cb75cbf34ecb141198ffa1997febe84b7c4d9ed` |
| [NeMo-Speech.cpp v0.3.0, Linux CPU](https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v0.3.0/nemo-speech-0.3.0-linux-x86_64-cpu.tar.gz) | 9,605,101 | `255f12b722ab15b2a38a51cf125d56e3fa97058b528f7e895b39d6a473deb06e` |

Each program's sha256 is the one in the `.sha256` file its release
publishes beside it.

Mac, line 1:

```
mkdir -p ~/model-kit/transcribe && cd ~/model-kit/transcribe && curl -fL -o nemo.tar.gz https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v0.3.0/nemo-speech-0.3.0-macos-aarch64-metal.tar.gz -o parakeet-tdt-0.6b-v3.q8_0.gguf https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3/resolve/541d1f99c6b0c3cd0b11a95167540bb8edefd82b/parakeet-tdt-0.6b-v3.q8_0.gguf -o sortformer.gguf https://huggingface.co/nvidia/diar_streaming_sortformer_4spk-v2/resolve/5240a64075176943f677d30fa2171c780229f341/diar_streaming_sortformer_4spk-v2.q8_0.gguf && printf '%s  %s\n' 2b972ed8b5dba07492212acf8cb75cbf34ecb141198ffa1997febe84b7c4d9ed nemo.tar.gz e3880d0aaaaf2c308ea2c35016b2b895c423eb3fda924c1b463d1c19b7f4d32e parakeet-tdt-0.6b-v3.q8_0.gguf 0679cfeb1ce356d0dea9470b31274f4bfc7eb927497d82005483770666da998a sortformer.gguf | shasum -a 256 -c && mkdir -p nemo && tar xzf nemo.tar.gz -C nemo --strip-components 1
```

Linux, line 1:

```
mkdir -p ~/model-kit/transcribe && cd ~/model-kit/transcribe && curl -fL -o nemo.tar.gz https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v0.3.0/nemo-speech-0.3.0-linux-x86_64-cpu.tar.gz -o parakeet-tdt-0.6b-v3.q8_0.gguf https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3/resolve/541d1f99c6b0c3cd0b11a95167540bb8edefd82b/parakeet-tdt-0.6b-v3.q8_0.gguf -o sortformer.gguf https://huggingface.co/nvidia/diar_streaming_sortformer_4spk-v2/resolve/5240a64075176943f677d30fa2171c780229f341/diar_streaming_sortformer_4spk-v2.q8_0.gguf && printf '%s  %s\n' 255f12b722ab15b2a38a51cf125d56e3fa97058b528f7e895b39d6a473deb06e nemo.tar.gz e3880d0aaaaf2c308ea2c35016b2b895c423eb3fda924c1b463d1c19b7f4d32e parakeet-tdt-0.6b-v3.q8_0.gguf 0679cfeb1ce356d0dea9470b31274f4bfc7eb927497d82005483770666da998a sortformer.gguf | sha256sum -c && mkdir -p nemo && tar xzf nemo.tar.gz -C nemo --strip-components 1
```

Line 2, both:

```
svrngs run transcribe --port 8102 -- ~/model-kit/transcribe/nemo/bin/nemo-speech serve --asr-model ~/model-kit/transcribe/parakeet-tdt-0.6b-v3.q8_0.gguf --diar-model ~/model-kit/transcribe/sortformer.gguf --host 127.0.0.1 --port 8102
```

svrngs doesn't know nemo-speech by name yet, so on your home page fill in
**Its name:** `transcribe` and **Which program:** `nemo-speech`.

## transcribe-any

Transcribe audio in any language. Host it only if your group speaks a
language `transcribe` lacks.

- **Kind:** transcription
- **Open:** address
- **Model:** OpenAI Whisper large-v3-turbo, q5_0, as whisper.cpp ships it.
  MIT.
- **Good at:** about a hundred languages, which Parakeet's 25 don't cover.
- **Bad at:** it says nothing about who spoke. It is harder to host than
  `transcribe`: whisper.cpp publishes no Mac program, so a Mac needs
  Homebrew, and its server isn't OpenAI-shaped, so it runs behind Pantry's
  small wrapper, which needs svrngs's source and Node 24. That makes three
  lines, not two. How fast it is on your computer is not yet measured.
- **Hardware:** any recent Mac or PC, under 2 GB of memory. The file is
  574 MB.
- **Your own file:** any Whisper model in whisper.cpp's format will do in
  line 2's `-m`; the wrapper's `--model transcribe-any` keeps its name. A
  smaller Whisper is faster and makes more mistakes.

| File | Size | sha256 |
|---|---|---|
| [`ggml-large-v3-turbo-q5_0.bin`](https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin) | 574,041,195 | `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2` |

The program is Homebrew's `whisper.cpp` formula (1.9.6 on 2026-11-28),
not pinned by sha256 here; on Linux, build whisper.cpp from source.

Mac, line 1:

```
brew install whisper.cpp && mkdir -p ~/model-kit/transcribe-any && cd ~/model-kit/transcribe-any && curl -fL -o ggml-large-v3-turbo-q5_0.bin https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin && printf '%s  %s\n' 394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2 ggml-large-v3-turbo-q5_0.bin | shasum -a 256 -c
```

Lines 2 and 3, the first for whisper.cpp's server, the second for the
wrapper, run from svrngs's source folder:

```
svrngs run whisper-model --port 8106 -- whisper-server -m ~/model-kit/transcribe-any/ggml-large-v3-turbo-q5_0.bin --host 127.0.0.1 --port 8106
svrngs run transcribe-any --port 8110 -- node apps/pantry/examples/whisper/server.mjs --upstream http://127.0.0.1:8106 --port 8110 --model transcribe-any
```

Lend only the wrapper, on port 8110. Fill in **Its name:**
`transcribe-any` and **Which program:** `whisper-server`. Whether
Homebrew's formula puts `whisper-server` on your path is not yet checked.

## voice

Read text aloud.

- **Kind:** speech
- **Open:** page
- **Model:** Kokoro-82M, F32, with its voices file, converted to GGUF by
  ggml-org. Apache-2.0.
- **Good at:** clear English speech from a very small model, quickly.
- **Bad at:** only English text. Other languages need their sounds spelled
  out first (espeak-ng phonemes), which a program has to do itself. Rare
  names can sound different from the original Kokoro. The GGUF was made
  2026-11-18, ten days before this kit, so check it speaks on your computer
  before your group relies on it.
- **Hardware:** any recent Mac or PC. The files are 270 MB together.
- **Your own file:** any GGUF of Kokoro-82M that `llama-server` reads will
  do, with the projector file that holds its voices beside it in
  `--mmproj`.
- **Runtime:** llama.cpp's `llama-server`, the same program as `embed`,
  which answers `/v1/audio/speech` with a WAV file (24 kHz, mono), or raw
  PCM with `"response_format": "pcm"`; it refuses `mp3`. With no voice
  named, it speaks with the model's first voice, `af_heart`; `GET /props`
  lists the 54 names `voice` takes. On an M2 Max it answered 10 s after
  starting, and spoke 4.3 s of audio in 1.0 s, using 0.5 GB of memory.
- **Browser and program address:** llama-server's own page is a chat page;
  asking this speech model through it returns `_Map_base::at`. Run the small
  page below on 8113 and lend that port as `voice`. On a phone it gives a
  text box, playback and a WAV download. The same address answers
  `GET /v1/models` and `POST /v1/audio/speech` for programs. Use the id
  returned by `/v1/models` in a speech request; the page does this too, so
  a swapped model need not keep the `voice` alias. The model itself stays
  on 8103, on this computer alone.

| File | Size | sha256 |
|---|---|---|
| [`Kokoro-82M-F32.gguf`](https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/Kokoro-82M-F32.gguf) | 61,774,240 | `be19298184f1a2577eb20e4689f1e2b315cbf474c39e113f192991fef3c85c6e` |
| [`mmproj-Kokoro-82M-F16.gguf`](https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/mmproj-Kokoro-82M-F16.gguf) | 208,456,512 | `071d20f53b7c5d64b08a24bff5dfb77c2ea0df843a7c6c2356998a735ec6929d` |
| llama.cpp b12835 | | as in `embed` |

Mac, line 1:

```
mkdir -p ~/model-kit/voice && cd ~/model-kit/voice && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz -o Kokoro-82M-F32.gguf https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/Kokoro-82M-F32.gguf -o mmproj-Kokoro-82M-F16.gguf https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/mmproj-Kokoro-82M-F16.gguf && printf '%s  %s\n' 57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7 llama.tar.gz be19298184f1a2577eb20e4689f1e2b315cbf474c39e113f192991fef3c85c6e Kokoro-82M-F32.gguf 071d20f53b7c5d64b08a24bff5dfb77c2ea0df843a7c6c2356998a735ec6929d mmproj-Kokoro-82M-F16.gguf | shasum -a 256 -c && tar xzf llama.tar.gz
```

Linux, line 1:

```
mkdir -p ~/model-kit/voice && cd ~/model-kit/voice && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-x64.tar.gz -o Kokoro-82M-F32.gguf https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/Kokoro-82M-F32.gguf -o mmproj-Kokoro-82M-F16.gguf https://huggingface.co/ggml-org/Kokoro-82M-GGUF/resolve/ed4a98eab16351c7d803ff011e88267a5b036666/mmproj-Kokoro-82M-F16.gguf && printf '%s  %s\n' 8837fe8133ed9da785b83d694ebec67cee71bb7ccbfb507440c70d5694b6eff1 llama.tar.gz be19298184f1a2577eb20e4689f1e2b315cbf474c39e113f192991fef3c85c6e Kokoro-82M-F32.gguf 071d20f53b7c5d64b08a24bff5dfb77c2ea0df843a7c6c2356998a735ec6929d mmproj-Kokoro-82M-F16.gguf | sha256sum -c && tar xzf llama.tar.gz
```

Lines 2 and 3, from svrngs's source folder with Node 24 or later:

```
svrngs run voice-model --port 8103 -- ~/model-kit/voice/llama-b12835/llama-server -m ~/model-kit/voice/Kokoro-82M-F32.gguf --mmproj ~/model-kit/voice/mmproj-Kokoro-82M-F16.gguf --alias voice --host 127.0.0.1 --port 8103
svrngs run voice-page --port 8113 -- node apps/model-kit/voice-page/server.mjs --port 8113 --upstream http://127.0.0.1:8103
```

Then lend only the page, as **Its name:** `voice` and **Which program:**
`voice-page` on your home page, or at a terminal:

```
svrngs share 8113 --program voice-page --name voice --group <group>
```

If `voice` was already lent directly from 8103, add `--replace` to move the
same lend to 8113. The browser page and the model are two kept jobs; both
must answer for speech to work. The page deliberately exposes only the
model list and speech route, so a program sending a chat request gets a
clear 404 rather than the model's server error.

## fast

A fast general model: chat, writing, filling in fields, short reasoning,
and code. It also reads images, with a projector file this kit doesn't
download.

- **Kind:** chat
- **Open:** page
- **Model:** Qwen3.6-35B-A3B, UD-IQ4_XS, from Unsloth. Apache-2.0. 35B
  parameters, 3B of them at work for each word, so it answers quickly for
  its size.
- **Good at:** most everyday jobs, with a context of up to 262,144 tokens.
  Qwen reports 73.4 on SWE-bench Verified (their own figure).
- **Bad at:** it thinks at length by default; the serve line turns that off
  (`--reasoning off`), which is what makes it fast, and costs it on hard
  problems. At 17.7 GB it takes the longest to download of any job here
  but `coder`.
- **Hardware:** a Mac with 32 GB or more, or a 24 GB GPU (*estimate*:
  17.7 GB of weights plus room for the conversation).
- **Sampling:** the card's settings for thinking off: temperature 0.7,
  top-p 0.8, top-k 20, presence penalty 1.5.
- **Your own file:** any GGUF of Qwen3.6-35B-A3B that `llama-server`
  reads will do in line 2's `-m`, such as a larger quantization you
  already have. Line 2 as written, with Unsloth's 30 GB UD-Q6_K, on a Radeon 8060S
  under Linux (Vulkan): it answered 18 s after starting, wrote 55 tokens a
  second, and with `--reasoning off` answered with no thinking at all.

| File | Size | sha256 |
|---|---|---|
| [`Qwen3.6-35B-A3B-UD-IQ4_XS.gguf`](https://huggingface.co/unsloth/Qwen3.6-35B-A3B-GGUF/resolve/a483e9e6cbd595906af30beda3187c2663a1118c/Qwen3.6-35B-A3B-UD-IQ4_XS.gguf) | 17,730,509,792 | `649d7508507b84638732c4f52c24c8b15843c6dca2f3ff793ae07c14a67ebbb3` |
| llama.cpp b12835, Mac | | as in `embed` |
| [llama.cpp b12835, Linux Vulkan](https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-vulkan-x64.tar.gz) | 37,323,413 | `e4f9d201b20b3063e237ceade27d79a49d8644a2494947cd407cf114c807e320` |

Mac, line 1:

```
mkdir -p ~/model-kit/fast && cd ~/model-kit/fast && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz -o Qwen3.6-35B-A3B-UD-IQ4_XS.gguf https://huggingface.co/unsloth/Qwen3.6-35B-A3B-GGUF/resolve/a483e9e6cbd595906af30beda3187c2663a1118c/Qwen3.6-35B-A3B-UD-IQ4_XS.gguf && printf '%s  %s\n' 57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7 llama.tar.gz 649d7508507b84638732c4f52c24c8b15843c6dca2f3ff793ae07c14a67ebbb3 Qwen3.6-35B-A3B-UD-IQ4_XS.gguf | shasum -a 256 -c && tar xzf llama.tar.gz
```

Linux, line 1:

```
mkdir -p ~/model-kit/fast && cd ~/model-kit/fast && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-vulkan-x64.tar.gz -o Qwen3.6-35B-A3B-UD-IQ4_XS.gguf https://huggingface.co/unsloth/Qwen3.6-35B-A3B-GGUF/resolve/a483e9e6cbd595906af30beda3187c2663a1118c/Qwen3.6-35B-A3B-UD-IQ4_XS.gguf && printf '%s  %s\n' e4f9d201b20b3063e237ceade27d79a49d8644a2494947cd407cf114c807e320 llama.tar.gz 649d7508507b84638732c4f52c24c8b15843c6dca2f3ff793ae07c14a67ebbb3 Qwen3.6-35B-A3B-UD-IQ4_XS.gguf | sha256sum -c && tar xzf llama.tar.gz
```

Line 2, both:

```
svrngs run fast --port 8104 -- ~/model-kit/fast/llama-b12835/llama-server -m ~/model-kit/fast/Qwen3.6-35B-A3B-UD-IQ4_XS.gguf --alias fast --jinja --reasoning off -ngl 99 -c 32768 --temp 0.7 --top-p 0.8 --top-k 20 --min-p 0 --presence-penalty 1.5 --host 127.0.0.1 --port 8104
```

## coder

A code specialist that also reads images, such as a screenshot of a page.

- **Kind:** chat
- **Open:** page
- **Model:** Thinking Machines' Inkling-2-Mini, UD-Q4_K_M, from Unsloth's
  `Mainline_Support/` folder, the layout llama.cpp itself reads. Apache-2.0.
  26.2B parameters, 3.4B at work for each word, released 2026-11-20.
- **Good at:** code and terminal work. Its makers report 79.2% on SWE-bench
  Verified (bash only) and 71.6% on Terminal-Bench 2.1 in pi; nobody else
  has reproduced these yet.
- **Bad at:** its card says it is weaker on facts and more likely than
  larger models to state wrong ones with confidence; it can get stuck
  re-checking its own work while debugging, so cap its output and an
  agent's turns; and with tools it may delete or overwrite files without
  asking, so run it where that can't hurt. Quality drops outside English.
  Lowering its reasoning effort to the minimum doesn't turn reasoning off.
- **Hardware:** its card says a Mac with 32 GB or more, or 32 GB of GPU
  memory. The files are 17.2 GB together.
- **Sampling:** the card's, kept in line 2: temperature 1.0, no truncation.
- **Reasoning effort:** a request's `reasoning_effort` (`none`, `minimal`,
  `low`, `medium`, `high` or `max`) reaches the template as its thinking
  level; with none named it is 0.9. At `none` it still thinks, briefly,
  before it answers.
- **Tool calls** work as OpenAI-style clients send them: `llama-server`
  turns a tool call's arguments from a JSON string into an object before
  the template sees them.
- **Your own file:** any GGUF of Inkling-2-Mini that `llama-server` reads
  will do in line 2's `-m`; without `--mmproj` it doesn't read images.
- **Seen running** on an M2 Max with 64 GB, from a larger Inkling file
  (Q8_0) than this one: about 23 tokens (pieces of words) a second. The
  Hub lists one sha256 for this file and its twin at the repo's root. The
  file is renamed from `.gguf_file` to `.gguf` as it downloads, as the
  folder's README asks.

| File | Size | sha256 |
|---|---|---|
| [`Mainline_Support/Inkling-2-Mini-UD-Q4_K_M.gguf_file`](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Mainline_Support/Inkling-2-Mini-UD-Q4_K_M.gguf_file) | 16,610,544,608 | `78fcedcf93c5d1bfe83e225513b71392bb52259be0eaa5f8899c856a2e5834ae` |
| [`mmproj-F16.gguf`](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/mmproj-F16.gguf) | 639,348,160 | `3bff75ffeb2d6e0371ba7bd42e30d26a7d98aea681fa44b03b5a20891cfa2c5f` |
| llama.cpp b12835 | | as in `fast`; Inkling needs b12611 or later |

Mac, line 1:

```
mkdir -p ~/model-kit/coder && cd ~/model-kit/coder && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz -o Inkling-2-Mini-UD-Q4_K_M.gguf https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Mainline_Support/Inkling-2-Mini-UD-Q4_K_M.gguf_file -o mmproj-F16.gguf https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/mmproj-F16.gguf && printf '%s  %s\n' 57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7 llama.tar.gz 78fcedcf93c5d1bfe83e225513b71392bb52259be0eaa5f8899c856a2e5834ae Inkling-2-Mini-UD-Q4_K_M.gguf 3bff75ffeb2d6e0371ba7bd42e30d26a7d98aea681fa44b03b5a20891cfa2c5f mmproj-F16.gguf | shasum -a 256 -c && tar xzf llama.tar.gz
```

Linux, line 1:

```
mkdir -p ~/model-kit/coder && cd ~/model-kit/coder && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-vulkan-x64.tar.gz -o Inkling-2-Mini-UD-Q4_K_M.gguf https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Mainline_Support/Inkling-2-Mini-UD-Q4_K_M.gguf_file -o mmproj-F16.gguf https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/mmproj-F16.gguf && printf '%s  %s\n' e4f9d201b20b3063e237ceade27d79a49d8644a2494947cd407cf114c807e320 llama.tar.gz 78fcedcf93c5d1bfe83e225513b71392bb52259be0eaa5f8899c856a2e5834ae Inkling-2-Mini-UD-Q4_K_M.gguf 3bff75ffeb2d6e0371ba7bd42e30d26a7d98aea681fa44b03b5a20891cfa2c5f mmproj-F16.gguf | sha256sum -c && tar xzf llama.tar.gz
```

Line 2, both:

```
svrngs run coder --port 8105 -- ~/model-kit/coder/llama-b12835/llama-server -m ~/model-kit/coder/Inkling-2-Mini-UD-Q4_K_M.gguf --mmproj ~/model-kit/coder/mmproj-F16.gguf --alias coder --jinja -ngl 99 -c 32768 --temp 1.0 --top-p 1.0 --top-k 0 --min-p 0.0 --host 127.0.0.1 --port 8105
```

## images

Make an image from a description, or change one you give it.

- **Kind:** images
- **Open:** address
- **Listed as:** `sd-cpp-local`. sd-server always lists itself by that
  name, whatever it runs, so a program calls this job as
  `<person>/sd-cpp-local`.
- **Model:** Black Forest Labs' FLUX.2 Klein 4B, Q4_0, from the
  stable-diffusion.cpp author's GGUF, with a Qwen3-4B text encoder and the
  FLUX.2 VAE from the Klein repo. Apache-2.0, all three. (The 9B Klein is
  for non-commercial use only; don't swap it in for a group's work.)
- **Good at:** quick pictures in 4 steps, and edits from reference images.
- **Bad at:** its card says lettering in an image can come out wrong or
  warped, it may not match the prompt, and how you word a prompt matters a
  lot. It gives no facts. How fast it is on a Mac is not yet measured; the
  makers' "under a second" is on large NVIDIA cards.
- **Hardware:** about 13 GB of GPU memory, or a Mac with 16 GB or more
  (*estimate*). The files are 5.1 GB together.
- **Your own file:** any GGUF of FLUX.2 Klein 4B that sd-server reads will
  do in `--diffusion-model`, and any of Qwen3-4B in `--llm`; sd-server
  still lists itself as `sd-cpp-local`.
- **Runtime:** stable-diffusion.cpp `sd-server`, build master-1153-fb226da,
  which answers `/v1/images/generations` and `/v1/images/edits`.
- **Seen running** on Linux with an AMD Radeon 8060S, by the Vulkan build
  and line 2 as written: it reads the Klein repo's VAE, takes
  `--cfg-scale` and `--steps` at start, and made a 256×256 picture in
  4.5 seconds. The Mac build starts on macOS 27; it was made on 26.7.2,
  and whether it runs on an older macOS, and how fast it draws on a Mac,
  are not yet known.

| File | Size | sha256 |
|---|---|---|
| [`flux-2-klein-4b-Q4_0.gguf`](https://huggingface.co/leejet/FLUX.2-klein-4B-GGUF/resolve/3b1f5a9dc3abb32238b053aeb3d823c30afdacbd/flux-2-klein-4b-Q4_0.gguf) | 2,460,378,560 | `d1023499ef3f2f82ff7c50e6778495195c1b6cc34835741778868428111f9ff4` |
| [`Qwen3-4B-Q4_K_M.gguf`](https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/22c9fc8a8c7700b76a1789366280a6a5a1ad1120/Qwen3-4B-Q4_K_M.gguf) | 2,497,281,312 | `f6f851777709861056efcdad3af01da38b31223a3ba26e61a4f8bf3a2195813a` |
| [`vae/diffusion_pytorch_model.safetensors`](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B/resolve/e7b7dc27f91deacad38e78976d1f2b499d76a294/vae/diffusion_pytorch_model.safetensors) | 168,120,878 | `ca70d2202afe6415bdbcb8793ba8cd99fd159cfe6192381504d6c4d3036e0f04` |
| [sd.cpp master-1153-fb226da, Mac](https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1153-fb226da/sd-master-fb226da-bin-Darwin-macOS-26.7.2-arm64.zip) | 39,945,668 | `f76f33658a44484a14bb2cd10e7fc014e51f09c39db1c5f13b6ad90664991811` |
| [sd.cpp master-1153-fb226da, Linux Vulkan](https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1153-fb226da/sd-master-fb226da-bin-Linux-Ubuntu-26.04-x86_64-vulkan.zip) | 44,137,595 | `e4df07fa1aa5b5eec4f89bb7db1443734f98bcc1556ef12079fd5f78bc58a790` |

Mac, line 1:

```
mkdir -p ~/model-kit/images && cd ~/model-kit/images && curl -fL -o sd.zip https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1153-fb226da/sd-master-fb226da-bin-Darwin-macOS-26.7.2-arm64.zip -o flux-2-klein-4b-Q4_0.gguf https://huggingface.co/leejet/FLUX.2-klein-4B-GGUF/resolve/3b1f5a9dc3abb32238b053aeb3d823c30afdacbd/flux-2-klein-4b-Q4_0.gguf -o Qwen3-4B-Q4_K_M.gguf https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/22c9fc8a8c7700b76a1789366280a6a5a1ad1120/Qwen3-4B-Q4_K_M.gguf -o flux2-vae.safetensors https://huggingface.co/black-forest-labs/FLUX.2-klein-4B/resolve/e7b7dc27f91deacad38e78976d1f2b499d76a294/vae/diffusion_pytorch_model.safetensors && printf '%s  %s\n' f76f33658a44484a14bb2cd10e7fc014e51f09c39db1c5f13b6ad90664991811 sd.zip d1023499ef3f2f82ff7c50e6778495195c1b6cc34835741778868428111f9ff4 flux-2-klein-4b-Q4_0.gguf f6f851777709861056efcdad3af01da38b31223a3ba26e61a4f8bf3a2195813a Qwen3-4B-Q4_K_M.gguf ca70d2202afe6415bdbcb8793ba8cd99fd159cfe6192381504d6c4d3036e0f04 flux2-vae.safetensors | shasum -a 256 -c && unzip -oq sd.zip -d sd
```

Linux, line 1:

```
mkdir -p ~/model-kit/images && cd ~/model-kit/images && curl -fL -o sd.zip https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1153-fb226da/sd-master-fb226da-bin-Linux-Ubuntu-26.04-x86_64-vulkan.zip -o flux-2-klein-4b-Q4_0.gguf https://huggingface.co/leejet/FLUX.2-klein-4B-GGUF/resolve/3b1f5a9dc3abb32238b053aeb3d823c30afdacbd/flux-2-klein-4b-Q4_0.gguf -o Qwen3-4B-Q4_K_M.gguf https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/22c9fc8a8c7700b76a1789366280a6a5a1ad1120/Qwen3-4B-Q4_K_M.gguf -o flux2-vae.safetensors https://huggingface.co/black-forest-labs/FLUX.2-klein-4B/resolve/e7b7dc27f91deacad38e78976d1f2b499d76a294/vae/diffusion_pytorch_model.safetensors && printf '%s  %s\n' e4df07fa1aa5b5eec4f89bb7db1443734f98bcc1556ef12079fd5f78bc58a790 sd.zip d1023499ef3f2f82ff7c50e6778495195c1b6cc34835741778868428111f9ff4 flux-2-klein-4b-Q4_0.gguf f6f851777709861056efcdad3af01da38b31223a3ba26e61a4f8bf3a2195813a Qwen3-4B-Q4_K_M.gguf ca70d2202afe6415bdbcb8793ba8cd99fd159cfe6192381504d6c4d3036e0f04 flux2-vae.safetensors | sha256sum -c && unzip -oq sd.zip -d sd
```

Line 2, both:

```
svrngs run images --port 8107 -- ~/model-kit/images/sd/sd-server --diffusion-model ~/model-kit/images/flux-2-klein-4b-Q4_0.gguf --llm ~/model-kit/images/Qwen3-4B-Q4_K_M.gguf --vae ~/model-kit/images/flux2-vae.safetensors --cfg-scale 1.0 --steps 4 --listen-ip 127.0.0.1 --listen-port 8107
```

svrngs doesn't know sd-server by name yet, so on your home page fill in
**Its name:** `images` and **Which program:** `sd-server`.

## decide

Make a typed decision about a piece of text or an image: yes or no, one of
a list, or a score on a scale, each with its probability.

- **Kind:** decisions
- **Open:** address
- **Model:** Cloudflare's Clef-Flash, Q4_K_M, converted by ggml-org.
  Apache-2.0. 9B parameters, built on Qwen3.5-9B.
- **Good at:** sorting, routing and checking. It answers every question in
  one pass, with a probability for each allowed answer, and never writes
  free text, so there's nothing to parse. A `choice` can have up to 255
  options.
- **Bad at:** it writes nothing else: a server that runs it answers only
  decisions, so it runs in a process of its own. The probabilities aren't
  promised to be calibrated for your data. Its scores on Cloudflare's
  Decision Index are Cloudflare's own.
- **Hardware:** a Mac with 16 GB or a 12 GB GPU (*estimate*: 6.7 GB of
  weights plus room for the state). The file is 6.7 GB.
- **Your own file:** any GGUF of Clef-Flash that `llama-server` reads will
  do in line 2's `-m`; a larger quantization needs more memory and may
  move the probabilities a little.
- **Seen running** on Linux with an AMD Radeon 8060S, by the Vulkan build
  and line 2 as written: it answered 3 seconds after starting, its
  `/v1/models` lists `decisions` as what it gives, and a 176-token
  question with four choices came back in half a second through Pantry.
- **Runtime:** llama.cpp's `llama-server`, which answers `/v1/systemone`
  (`noul`, `choice`, `score`). The request names no model, so a program
  sends it by path through Pantry: `/<person>/decide/v1/systemone`.
  llama.cpp evaluates a Clef request in one batch, so line 2 sets the batch
  to 4096 tokens: a state and its questions must fit in that. A larger
  state needs a larger `-b` and `-ub`, and more memory.

| File | Size | sha256 |
|---|---|---|
| [`Clef-Flash-Q4_K_M.gguf`](https://huggingface.co/ggml-org/Clef-Flash-GGUF/resolve/c3d925454595d792d5333da8b35f3c09911f7568/Clef-Flash-Q4_K_M.gguf) | 6,732,781,824 | `eef2968c238a80d49d340430f22410ea3db9934ad1c6fdb233a503cbf9a9b54e` |
| llama.cpp b12835 | | as in `fast` |

Mac, line 1:

```
mkdir -p ~/model-kit/decide && cd ~/model-kit/decide && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-macos-arm64.tar.gz -o Clef-Flash-Q4_K_M.gguf https://huggingface.co/ggml-org/Clef-Flash-GGUF/resolve/c3d925454595d792d5333da8b35f3c09911f7568/Clef-Flash-Q4_K_M.gguf && printf '%s  %s\n' 57ea866a49c7e549d250955764b084cc93d19d46fef13ecd53aa389310a129c7 llama.tar.gz eef2968c238a80d49d340430f22410ea3db9934ad1c6fdb233a503cbf9a9b54e Clef-Flash-Q4_K_M.gguf | shasum -a 256 -c && tar xzf llama.tar.gz
```

Linux, line 1:

```
mkdir -p ~/model-kit/decide && cd ~/model-kit/decide && curl -fL -o llama.tar.gz https://github.com/ggml-org/llama.cpp/releases/download/b12835/llama-b12835-bin-ubuntu-vulkan-x64.tar.gz -o Clef-Flash-Q4_K_M.gguf https://huggingface.co/ggml-org/Clef-Flash-GGUF/resolve/c3d925454595d792d5333da8b35f3c09911f7568/Clef-Flash-Q4_K_M.gguf && printf '%s  %s\n' e4f9d201b20b3063e237ceade27d79a49d8644a2494947cd407cf114c807e320 llama.tar.gz eef2968c238a80d49d340430f22410ea3db9934ad1c6fdb233a503cbf9a9b54e Clef-Flash-Q4_K_M.gguf | sha256sum -c && tar xzf llama.tar.gz
```

Line 2, both:

```
svrngs run decide --port 8108 -- ~/model-kit/decide/llama-b12835/llama-server -m ~/model-kit/decide/Clef-Flash-Q4_K_M.gguf --alias decide -ngl 99 -c 8192 -b 4096 -ub 4096 --host 127.0.0.1 --port 8108
```

Lend it as **Its name:** `decide`: that name is the second part of the
path a program sends decisions to.
