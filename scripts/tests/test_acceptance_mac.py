"""The `acceptance mac` step's check after its run (crates/svrngs/tests/
acceptance/mac.sh `left`): an agent of the suite's labels still in the
account's launchd fails the step. Each case is `launchctl print gui/<uid>`
as it prints, fabricated, so no agent is loaded and no launchd is read."""
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
MAC = ROOT / "crates/svrngs/tests/acceptance/mac.sh"
SHOWN = """gui/501 = {
\ttype = login
\tservices = {
\t\t     785      - \tcom.example.agent
\t\t       0      - \tsvrngs-node-login
{}\t}

\tdisabled services = {
\t\t"com.example.agent" => enabled
{}\t}
}
"""


def left(services="", disabled=""):
    shown = SHOWN.replace("{}", services, 1).replace("{}", disabled, 1)
    return subprocess.run(["sh", str(MAC), "left"], input=shown, capture_output=True, text=True)


class Left(unittest.TestCase):
    def test_a_launchd_with_none_of_the_suite_s_labels_passes(self):
        out = left()
        self.assertEqual((out.returncode, out.stdout), (0, ""))

    def test_a_label_left_loaded_fails_and_is_named_with_its_fix(self):
        label = "svrngs-acceptance.4242.k_run_14.ana.svrngs-node-login"
        out = left(services=f"\t\t    9911      - \t{label}\n")
        self.assertEqual(out.returncode, 1)
        self.assertIn(f"  {label}\n", out.stdout)
        self.assertIn("launchctl bootout gui/", out.stdout)

    def test_a_label_left_only_as_an_override_fails_too(self):
        out = left(disabled='\t\t"svrngs-acceptance.4242.k_run_14.ana.svrngs-keeper-notes" => disabled\n')
        self.assertEqual(out.returncode, 1)
        self.assertIn("  svrngs-acceptance.4242.k_run_14.ana.svrngs-keeper-notes\n", out.stdout)


if __name__ == "__main__":
    unittest.main()
