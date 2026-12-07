#!/bin/sh
# The agent-lends world's inputs, made once on the box that runs it (demo/agent-lends/README.md): every image pulled by
# its digest, the city's data fetched and pinned by sha256, DuckDB and the MCP server installed beside the data.
# Nothing here runs during a session; the world never pulls (`--pull=never`).
#
#   AGENT_LENDS_DATA=$HOME/.cache/agent-lends sh crates/svrngs/tests/xenia/agent-lends/prepare.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data=${AGENT_LENDS_DATA:?name the data folder: AGENT_LENDS_DATA=\$HOME/.cache/agent-lends}
mkdir -p "$data"
cd "$data"

python=docker.io/library/python:3.13.3-slim@sha256:56a11364ffe0fee3bd60af6d6d5209eba8a99c2c16dc4c7c5861dc06261503cc
node=docker.io/library/node:24.22.1@sha256:d862bb5d082c5ae0210ac07e8c0344cb8cf7bef6d78e9b8c50c179da923108ea
wheel=duckdb-2.0.1-cp312-abi3-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl
wheel_sha=39ffeb136abed770a496e5592a464f18a07b1543e7ddb1ff6453215e179f1647
everything=@modelcontextprotocol/server-everything@2.4.1

echo "1. images, by digest (world.json and the notebook card)"
{
  python3 -c 'import json, sys; print("\n".join(sorted({l["image"] for l in json.load(open(sys.argv[1]))["lends"] if "image" in l})))' "$here/world.json"
  sed -n 's/^ *image: *//p' "$here/../../../../../demo/xenia/permaculture/cards/notebook/compose.yaml"
} | sort -u | while read -r image; do podman pull -q "$image" >/dev/null && echo "   $image"; done

echo "2. data, each fetched once"
fetch() {
  if [ -s "$1" ]; then echo "   $1 is here"; return; fi
  curl -fL --retry 3 -o "$1.part" "$2" && mv "$1.part" "$1" && echo "   $1 fetched"
}
fetch trees.csv 'https://data.sf.gov/api/views/tkzw-k3nq/rows.csv?accessType=DOWNLOAD'
fetch permits.csv 'https://data.sf.gov/resource/i98e-djp9.csv?$limit=20000&$order=:id'
fetch films.csv 'https://data.sf.gov/api/views/yitu-d5am/rows.csv?accessType=DOWNLOAD'
fetch 311.csv 'https://data.sf.gov/resource/vw6y-z8j6.csv?$limit=20000&$order=:id'
fetch knots.zim 'https://download.kiwix.org/zim/wikipedia/wikipedia_en_knots_maxi_2026-10.zim'
fetch "$wheel" "https://files.pythonhosted.org/packages/0d/3e/da0560077b09e964a42c9e4ec735610aaf24e8f010aa46d33c3ef62760e1/$wheel"
echo "$wheel_sha  $wheel" | sha256sum -c -

echo "3. Bo's city database for Datasette: film locations and a 311 sample"
if [ ! -s city.db ]; then
  python3 - <<'PY'
import csv, sqlite3
db = sqlite3.connect("city.db.part")
for table, path in [("film_locations", "films.csv"), ("cases_311", "311.csv")]:
    with open(path, newline="") as f:
        rows = csv.reader(f)
        head = next(rows)
        db.execute(f"CREATE TABLE {table} ({', '.join(f'[{c}]' for c in head)})")
        db.executemany(f"INSERT INTO {table} VALUES ({', '.join('?' * len(head))})", rows)
db.commit()
db.close()
PY
  mv city.db.part city.db
fi

echo "4. DuckDB for Bo's query service, and the MCP server for Cy's tools, installed beside the data"
[ -d pylib ] || podman run --rm --pull=never -v "$data:/data:z" "$python" pip install -q --no-index --target /data/pylib "/data/$wheel"
[ -d mcp ] || podman run --rm --pull=never -v "$data:/data:z" "$node" npm install -q --prefix /data/mcp "$everything"

echo "5. pinned: the first fetch writes data.sha256 beside this file, to commit; every later one is held to it"
sums="trees.csv permits.csv films.csv 311.csv knots.zim $wheel mcp/package-lock.json"
if [ -f "$here/data.sha256" ]; then
  sha256sum -c "$here/data.sha256"
else
  # shellcheck disable=SC2086
  sha256sum $sums > "$here/data.sha256"
  echo "   wrote $here/data.sha256: commit it, so every run is held to these bytes"
fi
