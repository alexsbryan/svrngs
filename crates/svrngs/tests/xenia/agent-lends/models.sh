#!/bin/sh
# The agent-lends world's models (5-session-plan.md §2, "Images and models"), started once and left up across runs:
# they keep no state. The GGUFs already on the Fedora box, nothing downloaded; llama.cpp b12835 from the model kit.
# The world (world.json `host_port`) finds each on its port, and says never-ran if one is not answering.
#
#   sh crates/svrngs/tests/xenia/agent-lends/models.sh     stop: kill $(cat /dev/shm/agent-lends-models/pids)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
llama=${LLAMA_SERVER:-$HOME/model-kit/embed/llama-b12835/llama-server}
models=${MODELS:-$HOME/dev/commonwealth-ai/sovereign/models}
small=${SMALL_GGUF:-$HOME/.cache/llama.cpp/Qwen_Qwen2.5-0.5B-Instruct-GGUF_qwen2.5-0.5b-instruct-q4_k_m.gguf}
voice=${VOICE:-$HOME/model-kit/voice}
logs=${AGENT_LENDS_MODEL_LOGS:-/dev/shm/agent-lends-models}
mkdir -p "$logs"

for file in "$llama" "$models/Qwen3.6-35B-A3B-MTP-UD-Q6_K.gguf" "$models/Qwen3-Embedding-0.6B-Q8_0.gguf" "$small" \
  "$voice/Kokoro-82M-F32.gguf" "$voice/mmproj-Kokoro-82M-F16.gguf"; do
  [ -e "$file" ] || { echo "never-ran: $file is not here" >&2; exit 2; }
done

# Each pid kept for the stop line; -c bounds the context, so the 35B model's cache fits beside the rest.
: >"$logs/pids"
up() {
  name=$1; shift
  nohup "$@" >"$logs/$name.log" 2>&1 &
  echo $! >>"$logs/pids"
  echo "$name: pid $!, log $logs/$name.log"
}
up qwen "$llama" -m "$models/Qwen3.6-35B-A3B-MTP-UD-Q6_K.gguf" -c 32768 --host 127.0.0.1 --port 8201
up qwen-embed "$llama" -m "$models/Qwen3-Embedding-0.6B-Q8_0.gguf" --embedding --host 127.0.0.1 --port 8202
up llm "$llama" -m "$small" -c 8192 --host 127.0.0.1 --port 8203
up kokoro "$llama" -m "$voice/Kokoro-82M-F32.gguf" --mmproj "$voice/mmproj-Kokoro-82M-F16.gguf" --alias voice --host 127.0.0.1 --port 8204
up voice-page node "$here/../../../../../apps/model-kit/voice-page/server.mjs" --port 8205 --upstream http://127.0.0.1:8204
