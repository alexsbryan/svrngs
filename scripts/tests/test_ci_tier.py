"""The computer shard waits for its real app images before the scenes start."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path


TIER = Path(__file__).resolve().parents[1] / "ci/tier.sh"


class ComputerImages(unittest.TestCase):
    def run_tier(self, bad_image="", empty_catalog=False):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "scripts/ci").mkdir(parents=True)
            (root / "apps/holyarrs/check").mkdir(parents=True)
            (root / "bin").mkdir()
            shutil.copy(TIER, root / "scripts/ci/tier.sh")
            catalog = "const images = {\n};\n" if empty_catalog else (
                "const images = {\n  first: 'first',\n  second: 'second',\n  third: 'third',\n};\n"
            )
            (root / "apps/holyarrs/check/services.mjs").write_text(catalog)
            check = root / "scripts/check.sh"
            check.write_text(
                "#!/bin/sh\nprintf '%s\\n' \"$2\" >\"$STEP_LIST\"\n"
                "[ \"$CHECK_ANSWERS\" = 1 ] || [ -f \"$IMAGES_READY\" ] || "
                "{ echo 'scenes started before their images'; exit 7; }\n"
            )
            check.chmod(0o755)
            podman = root / "bin/podman"
            podman.write_text(
                "#!/bin/sh\nsleep 0.1\nprintf '%s\\n' \"$3\" >>\"$IMAGES_SEEN\"\n"
                "[ \"$3\" != \"$BAD_IMAGE\" ] || exit 9\n"
                "[ \"$(wc -l <\"$IMAGES_SEEN\")\" -ne 3 ] || touch \"$IMAGES_READY\"\n"
            )
            podman.chmod(0o755)
            cargo = root / "bin/cargo"
            cargo.write_text("#!/bin/sh\nexit 0\n")
            cargo.chmod(0o755)
            env = dict(
                os.environ,
                PATH=f"{root / 'bin'}:{os.environ['PATH']}",
                BAD_IMAGE=bad_image,
                CHECK_ANSWERS="1" if bad_image or empty_catalog else "0",
                IMAGES_READY=str(root / "images-ready"),
                IMAGES_SEEN=str(root / "images-seen"),
                STEP_LIST=str(root / "steps"),
            )
            result = subprocess.run(
                ["bash", "scripts/ci/tier.sh", "whole-computers"],
                cwd=root,
                env=env,
                text=True,
                capture_output=True,
                timeout=15,
            )
            steps = (root / "steps").read_text() if (root / "steps").exists() else ""
            pulls = (root / "target/ci/whole-computers/pulls.log").read_text()
            return result, steps, pulls

    def test_scenes_wait_until_all_images_are_pulled(self):
        result, steps, pulls = self.run_tier()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("scenes\n", steps)
        self.assertIn("mixed releases\n", steps)
        self.assertIn("pulled     HolyArrs's images, exit 0", pulls)

    def test_a_failed_pull_fails_the_tier_even_if_the_check_answers(self):
        result, steps, pulls = self.run_tier("second")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("scenes\n", steps)
        self.assertIn("HolyArrs's images, exit ", pulls)
        self.assertNotIn("HolyArrs's images, exit 0", pulls)

    def test_an_unreadable_image_catalog_fails_the_tier(self):
        result, steps, pulls = self.run_tier(empty_catalog=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("scenes\n", steps)
        self.assertIn("services.mjs named none", pulls)


if __name__ == "__main__":
    unittest.main()
