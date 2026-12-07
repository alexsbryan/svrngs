# Bo's query service (5-session-plan.md §2, "The homemade services"): one table of a city CSV, read-only, behind
# POST /query. Written as a person writes one for friends: one usage line, plain errors, no schema endpoint.
#
#   PORT=8080 TABLE=street_trees CSV=/data/trees.csv python query.py
import json
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import duckdb

TABLE = os.environ["TABLE"]
SECONDS = 5  # each query's time (PEN_AND_INK_DEMO.md, rule 5)
MOST_ROWS = 5000  # rows one answer carries (rule 5)
USAGE = f'POST /query with JSON {{"sql": "..."}}. Table: {TABLE}.\n'

# Loaded once into a file, then opened read-only with no file access: a query reads the table and nothing else.
DB = f"/tmp/{TABLE}.duckdb"
if not os.path.exists(DB):
    with duckdb.connect(DB) as made:
        made.execute(f"CREATE TABLE {TABLE} AS SELECT * FROM read_csv_auto('{os.environ['CSV']}', header = true)")
READ = duckdb.connect(DB, read_only=True, config={"enable_external_access": False})


def run(sql):
    """The query's columns and at most MOST_ROWS rows, or why not; interrupted past SECONDS."""
    cursor = READ.cursor()
    timer = threading.Timer(SECONDS, cursor.interrupt)
    timer.start()
    try:
        cursor.execute(sql)
        columns = [d[0] for d in cursor.description or []]
        rows = cursor.fetchmany(MOST_ROWS + 1)
    finally:
        timer.cancel()
    truncated = len(rows) > MOST_ROWS
    rows = rows[:MOST_ROWS]
    return {"columns": columns, "rows": [list(r) for r in rows], "row_count": len(rows), "truncated": truncated}


class Handler(BaseHTTPRequestHandler):
    def say(self, status, body, kind="text/plain; charset=utf-8"):
        data = body.encode() if isinstance(body, str) else json.dumps(body, default=str).encode()
        self.send_response(status)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/":
            return self.say(200, USAGE)
        self.say(404, "not found\n")

    def do_POST(self):
        if self.path != "/query":
            return self.say(404, "not found\n")
        size = int(self.headers.get("content-length") or 0)
        try:
            asked = json.loads(self.rfile.read(size) or b"null")
        except ValueError:
            return self.say(400, "body is not JSON\n")
        if not isinstance(asked, dict) or not isinstance(asked.get("sql"), str) or not asked["sql"].strip():
            return self.say(400, 'missing "sql"\n')
        try:
            answer = run(asked["sql"])
        except duckdb.InterruptException:
            return self.say(400, f"query took longer than {SECONDS} seconds\n")
        except duckdb.Error as e:
            return self.say(400, f"{str(e).splitlines()[0]}\n")
        self.say(200, answer, "application/json")

    def log_message(self, form, *args):
        print(f"{self.address_string()} {form % args}", flush=True)


ThreadingHTTPServer(("0.0.0.0", int(os.environ["PORT"])), Handler).serve_forever()
