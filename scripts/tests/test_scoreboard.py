"""The scoreboard (scripts/scoreboard.py), read over a runs.tsv written
here: each run's rows as check.sh's `step` writes them, the last run judged
against the same host's earlier ones. It runs no git."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

BOARD = Path(__file__).resolve().parent.parent / "scoreboard.py"


def row(run, name, seconds, host="mac", verdict="passed", line="", cost=None):
    return "\t".join([run, "54108201", host, "3.10", name, verdict, str(seconds), line, *(cost or [])])


class Board(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.runs = Path(self.dir.name) / "runs.tsv"

    def tearDown(self):
        self.dir.cleanup()

    def board(self, rows, *args):
        self.runs.write_text("".join(r + "\n" for r in rows))
        said = subprocess.run([sys.executable, str(BOARD), *args, str(self.runs)], capture_output=True, text=True)
        self.assertEqual(said.returncode, 0, said.stderr)
        return said.stdout

    def earlier(self, name, seconds, host="mac"):  # one passing run a time, in order
        return [row(f"2026-11-{day:02}T00:00:00Z", name, s, host) for day, s in enumerate(seconds, 1)]

    def test_percentiles_are_by_name_on_this_host(self):
        rows = self.earlier("lint", [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) + self.earlier("tests", [100] * 5)
        said = self.board(rows + [row("now", "lint", 5), row("now", "tests", 100)])
        self.assertIn("board      lint 5 s: p50 5 s, p95 10 s, n 10; load 3.10\n", said)
        self.assertIn("board      tests 100 s: p50 100 s, p95 100 s, n 5; load 3.10\n", said)
        self.assertNotIn("WARNING", said)

    def test_under_five_earlier_rows_there_is_no_history_and_no_warning(self):
        said = self.board(self.earlier("lint", [1, 1, 1, 1]) + [row("now", "lint", 60)])
        self.assertEqual(said, "board      lint 60 s: no history (n 4); load 3.10\n")

    def test_past_p95_warns_and_still_exits_0(self):
        said = self.board(self.earlier("lint", [1, 1, 1, 1, 2]) + [row("now", "lint", 3)])
        self.assertEqual(said, "board      lint 3 s: p50 1 s, p95 2 s, n 5  WARNING past p95; load 3.10\n")

    def test_a_reading_past_its_own_line_warns(self):
        said = self.board([row("now", "acts a read", 4.5, verdict="reading", line="3")])
        self.assertEqual(said, "board      acts a read 4.5 s: no history (n 0)  WARNING past its line of 3 s; load 3.10\n")

    def test_a_reading_is_said_only_when_it_warns_and_every_step_always(self):
        rows = self.earlier("carried", [0, 0, 0, 0, 1]) + [row("now", "lint", 1)]
        said = self.board(rows + [row("now", "carried", 0, verdict="reading"), row("now", "acts a read", 2.5, verdict="reading", line="3")])
        self.assertEqual(said, "board      lint 1 s: no history (n 0); load 3.10\n")
        said = self.board(rows + [row("now", "carried", 2, verdict="reading")])
        self.assertIn("board      carried 2 s: p50 0 s, p95 1 s, n 5  WARNING past p95; load 3.10\n", said)

    def test_another_host_and_a_failed_run_are_not_counted(self):
        rows = self.earlier("lint", [1] * 5, host="fedora") + [row("old", "lint", 1, verdict="failed")]
        said = self.board(rows + [row("now", "lint", 9)])
        self.assertEqual(said, "board      lint 9 s: no history (n 0); load 3.10\n")

    def test_all_gives_every_name_over_every_run(self):
        reading = row("now", "carried", 0, verdict="reading")
        said = self.board(self.earlier("lint", [1, 3]) + [row("now", "lint", 2), reading], "--all")
        self.assertEqual(said, "board      carried: p50 0 s, p95 0 s, n 1 on mac\nboard      lint: p50 2 s, p95 3 s, n 3 on mac\n")

    def test_a_step_s_cost_is_said_and_a_row_without_one_still_reads(self):
        rows = self.earlier("tests", [100] * 4) + [row("now", "tests", 90, cost=["412.5", "2048"])]
        said = self.board(rows + [row("now", "lint", 1)])
        self.assertEqual(said, "board      tests 90 s: no history (n 4); load 3.10; cpu 412.5 s, peak 2048 MiB\n"
                               "board      lint 1 s: no history (n 0); load 3.10\n")

    def test_a_step_s_cost_is_its_p95_over_rows_that_ran_whole_on_this_host(self):
        sys.path.insert(0, str(BOARD.parent))
        import scoreboard
        rows = [row("a", "tests", 100, cost=["400", "2000"]), row("b", "tests", 50, verdict="could-not-judge", cost=["300", "1000"]),
                row("c", "tests", 10, verdict="failed", cost=["900", "9000"]), row("d", "tests", 100, host="fedora", cost=["1", "1"]),
                row("e", "lint", 1)]
        self.runs.write_text("".join(r + "\n" for r in rows))
        self.assertEqual(scoreboard.costs(scoreboard.read(self.runs), "mac"), ({"tests": (6.0, 2000.0)}, {"tests": 100.0, "lint": 1.0}))


if __name__ == "__main__":
    unittest.main()
