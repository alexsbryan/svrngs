"""The slow steps' scheduler (scripts/schedule.py): its one decision, which
of a queue start now, from each step's cost, what is free and what runs, and
the order and builds it starts from. Pure: it runs nothing."""
import os
import sys
import unittest
from unittest import mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import schedule  # noqa: E402
from schedule import SETTLE, builds, decide, handed, order  # noqa: E402

COSTS = {"tests": (4.0, 3000), "scenes": (3.0, 6000), "browser": (2.0, 2000), "internet": (0.5, 300)}
OLD = SETTLE + 1  # running long enough that the reading has seen it
WHOLE = (64.0, 256000)  # a computer whose whole holds nothing back in a test not about it


def started(said):
    return [name for name, starts, _ in said if starts]


class Decide(unittest.TestCase):
    def test_with_nothing_running_the_first_starts_at_any_load(self):
        said = decide(["tests", "scenes"], {}, COSTS, (0.0, 0), WHOLE)
        self.assertEqual(said[0], ("tests", True, "nothing of the gate is running, so it starts at any load"))
        self.assertEqual(started(said), ["tests"])

    def test_what_fits_starts_in_order_and_a_smaller_one_fills_past_a_bigger(self):
        said = decide(["tests", "scenes", "internet"], {"browser": OLD}, COSTS, (5.0, 20000), WHOLE)
        self.assertEqual(started(said), ["tests", "internet"])
        self.assertEqual(said[1], ("scenes", False, "needs 3.0 cores and 6000 MiB; 1.0 and 17000 free"))

    def test_memory_holds_a_step_as_cores_do(self):
        said = decide(["scenes"], {"browser": OLD}, COSTS, (10.0, 5000), WHOLE)
        self.assertEqual(said, [("scenes", False, "needs 3.0 cores and 6000 MiB; 10.0 and 5000 free")])

    def test_a_step_just_started_counts_at_its_cost_until_the_reading_can_see_it(self):
        self.assertEqual(started(decide(["browser"], {"tests": 1}, COSTS, (5.0, 20000), WHOLE)), [])
        self.assertEqual(started(decide(["browser"], {"tests": OLD}, COSTS, (5.0, 20000), WHOLE)), ["browser"])

    # 2026-12-03: `tests` and `scenes` each burst far past their average, so
    # a reading taken in one's lull is no room for the other.
    def test_a_running_step_s_peak_is_held_for_its_whole_run_whatever_its_lull(self):
        said = decide(["scenes"], {"tests": 300}, COSTS, (11.0, 60000), (6.0, 64000))
        self.assertEqual(said, [("scenes", False, "needs 3.0 cores and 6000 MiB; 2.0 and 60000 free")])
        said = decide(["scenes"], {"tests": 300}, COSTS, (11.0, 60000), (12.0, 8000))
        self.assertEqual(said, [("scenes", False, "needs 3.0 cores and 6000 MiB; 8.0 and 5000 free")])
        self.assertEqual(started(decide(["scenes"], {"tests": 300}, COSTS, (11.0, 60000), (12.0, 64000))), ["scenes"])

    def test_a_step_with_no_history_runs_alone_and_holds_the_queue_behind_it(self):
        said = decide(["new", "internet"], {"tests": OLD}, COSTS, (12.0, 60000), WHOLE)
        self.assertEqual(said, [("new", False, "no history on this host, so it runs alone once tests end, and nothing starts meanwhile")])
        said = decide(["new", "internet"], {}, COSTS, (12.0, 60000), WHOLE)
        self.assertEqual(said[0], ("new", True, "nothing of the gate is running, so it starts at any load (no history on this host: alone)"))
        self.assertEqual(said[1:], [("internet", False, "new runs alone, and nothing starts meanwhile")])

    def test_a_step_declared_alone_has_nothing_beside_it(self):
        said = decide(["playback", "internet"], {"browser": OLD}, {**COSTS, "playback": (1.0, 900)}, (12.0, 60000), WHOLE, alone={"playback"})
        self.assertEqual(started(said), [])
        said = decide(["internet"], {"playback": OLD}, {**COSTS, "playback": (1.0, 900)}, (12.0, 60000), WHOLE, alone={"playback"})
        self.assertEqual(said, [("internet", False, "playback runs alone, and nothing starts meanwhile")])

    def test_a_step_after_another_waits_while_that_one_is_queued_or_running(self):
        after = {"typed lint": ["types"]}
        costs = {**COSTS, "types": (1.0, 500), "typed lint": (1.0, 500)}
        said = decide(["typed lint", "types"], {}, costs, (12.0, 60000), WHOLE, after=after)
        self.assertEqual(said[0], ("typed lint", False, "waits for types to end"))
        self.assertEqual(started(said), ["types"])
        self.assertEqual(started(decide(["typed lint"], {"types": OLD}, costs, (12.0, 60000), WHOLE, after=after)), [])
        self.assertEqual(started(decide(["typed lint"], {}, costs, (12.0, 60000), WHOLE, after=after)), ["typed lint"])


class Order(unittest.TestCase):
    def test_those_alone_first_as_declared_then_the_longest_first(self):
        seconds = {"tests": 500, "scenes": 600, "internet": 6, "playback": 200}
        costs = {**COSTS, "playback": (1.0, 900)}
        got = order(["internet", "new", "tests", "playback", "scenes"], costs, seconds, alone={"playback"})
        self.assertEqual(got, ["new", "playback", "scenes", "tests", "internet"])


class Builds(unittest.TestCase):
    def test_each_cargo_test_a_step_runs_built_once_and_the_page_once_into_its_one_directory(self):
        steps = [
            ["cargo", "test", "--quiet", "-p", "svrngs", "--test", "scenes", "--", "--test-threads=2"],
            ["sh", "-c", "cargo test -p svrngs --test scenes && cargo test --release -p svrngs-node --test scale x::"],
            ["python3", "scripts/touched.py", "--run", "cargo", "test", "--quiet", "-p", "svrngs", "--test", "scenes"],
            ["scripts/build-web.sh", "--lint"],
            ["sh", "-c", "scripts/build-web.sh >/dev/null && node scripts/types.mjs"],
        ]
        self.assertEqual(builds(steps, "target/web/gate-1"), [
            ["scripts/build-web.sh", "--out", "target/web/gate-1"],
            ["cargo", "test", "--no-run", "--quiet", "-p", "svrngs", "--test", "scenes"],
            ["cargo", "test", "--no-run", "--quiet", "--release", "-p", "svrngs-node", "--test", "scale", "x::"],
        ])
        self.assertEqual(builds([["scripts/build-web.sh", "--lint"]], "target/web/gate-1"), [])

    # Without SVRNGS_TEST_SITE each test process builds the page itself
    # (harness.rs `site`), nine builds a gate.
    def test_each_step_is_handed_the_page_built_once_and_none_when_it_was_not(self):
        with mock.patch.dict(os.environ, clear=True):
            self.assertEqual(handed("browser", "target/web/gate-1"),
                             {"SVRNGS_ONE": "browser", "SVRNGS_TEST_SITE": "target/web/gate-1"})
            self.assertEqual(handed("browser", None), {"SVRNGS_ONE": "browser"})


class Reading(unittest.TestCase):
    def test_this_computer_s_cores_and_memory_read(self):
        idle, every = schedule.ticks()
        self.assertGreater(every, 0)
        self.assertLessEqual(idle, every)
        available, total = schedule.memory_mib()
        self.assertGreater(available, 0)
        self.assertLessEqual(available, total)


if __name__ == "__main__":
    unittest.main()
