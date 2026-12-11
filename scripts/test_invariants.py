"""Exercise the invariant script against isolated, synthetic crate trees."""

import pathlib
import shutil
import subprocess
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).with_name("check_invariants.sh")


class InvariantChecks(unittest.TestCase):
    def run_check(self, files):
        with tempfile.TemporaryDirectory(prefix="pd-invariants-") as directory:
            root = pathlib.Path(directory)
            (root / "scripts").mkdir()
            shutil.copy2(SCRIPT, root / "scripts" / SCRIPT.name)
            for name, content in files.items():
                path = root / "crates" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content, encoding="utf-8")
            return subprocess.run(
                [shutil.which("bash"), str(root / "scripts" / SCRIPT.name)],
                cwd=root,
                capture_output=True,
                text=True,
                check=False,
            )

    def test_allows_filesystem_io_outside_core(self):
        result = self.run_check({"pd-scan/src/lib.rs": "use std::fs;\n"})
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_rejects_filesystem_io_in_nested_core_module(self):
        result = self.run_check({"pd-core/src/nested/file.rs": "use std::fs;\n"})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no-io-in-core", result.stdout)

    def test_rejects_delete_outside_undo(self):
        result = self.run_check({"pd-scan/src/lib.rs": "fn x() { std::fs::remove_file(p); }\n"})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no-delete-outside-undo", result.stdout)


if __name__ == "__main__":
    unittest.main()
