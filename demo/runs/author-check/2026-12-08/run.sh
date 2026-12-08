#!/bin/sh
# One author run: MODEL is flash or sonnet, N its number. Fedora; the svrngs build in $HOME/dev/svrngs/target.
set -u
MODEL=$1 N=$2
SRC=/dev/shm/author
D=/dev/shm/author/runs/$MODEL-$N
rm -rf "$D"; mkdir -p "$D/work" "$D/bin" "$D/orig"
cp $SRC/plotter.mjs $SRC/GUIDE.md "$D/work/"; cp $SRC/plotter.mjs "$D/orig/"
ln -s $HOME/dev/svrngs/target/debug/svrngs "$D/bin/svrngs"
export PATH="$D/bin:$PATH"
cd "$D/work"
(PORT=18451 LOG=/dev/null node "$D/orig/plotter.mjs" > "$D/orig.log" 2>&1 &) 
(PORT=18450 LOG=/dev/null node --watch-path="$D/work" plotter.mjs > "$D/server.log" 2>&1 &)
sleep 2
svrngs check 18450 > "$D/check-before.txt" 2>&1; echo "exit $?" >> "$D/check-before.txt"
start=$(date +%s)
if [ "$MODEL" = sonnet ]; then
  timeout 1500 claude -p --model claude-sonnet-5-5 --max-turns 60 --output-format stream-json --verbose \
    --allowedTools "Read,Edit,Write,Bash(svrngs check:*),Bash(curl:*)" -- \
    "$(cat $SRC/TASK.txt)" > "$D/transcript.jsonl" 2> "$D/agent.err"
else
  mkdir -p "$D/xdg"; cat > "$D/xdg/opencode.json" <<J
{"\$schema":"https://opencode.ai/config.json","model":"deepinfra/deepseek-ai/DeepSeek-V4-Flash",
 "permission":{"edit":"allow","webfetch":"deny","bash":{"*":"deny","svrngs check *":"allow","curl *":"allow"}}}
J
  mkdir -p "$D/xdg/opencode"; cp "$D/xdg/opencode.json" "$D/xdg/opencode/opencode.json"
  DEEPINFRA_API_KEY=$(bash -ic 'echo $DEEPINFRA_KEY' 2>/dev/null) XDG_CONFIG_HOME="$D/xdg" \
    timeout 1500 $HOME/.opencode/bin/opencode run --variant max --format json "$(cat $SRC/TASK.txt)" > "$D/transcript.jsonl" 2> "$D/agent.err"
fi
echo "agent exit $? after $(( $(date +%s) - start ))s" > "$D/result.txt"
sleep 2
svrngs check 18450 > "$D/check-after.txt" 2>&1; echo "exit $?" >> "$D/check-after.txt"
node $SRC/probe.mjs 18451 18450 > "$D/probe.txt" 2>&1
grep -c 'svrngs check' "$D/transcript.jsonl" >> "$D/result.txt"
pkill -f "node --watch-path=$D/work"; pkill -f "$D/orig/plotter.mjs"
tail -1 "$D/check-after.txt" >> "$D/result.txt"; tail -1 "$D/probe.txt" >> "$D/result.txt"
diff -u "$D/orig/plotter.mjs" "$D/work/plotter.mjs" > "$D/plotter.diff"
cat "$D/result.txt"
