"""Check which inputs may take the time of a restored build."""

import os
import tempfile
import unittest
from pathlib import Path

from migrations import prepare


class MigrationInputs(unittest.TestCase):
    def test_restore_only_an_identical_directory(self):
        for change in ("same", "edit", "add", "remove", "rename", "subdirectory", "symlink", "bad record"):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as root:
                directory = Path(root) / "migrations"
                directory.mkdir()
                record = Path(root) / "target" / "migration-inputs.json"
                first = directory / "first.sql"
                second = directory / "second.sql"
                first.write_text("one")
                second.write_text("two")
                prepare(directory, record)
                if change == "edit":
                    first.write_text("new")
                elif change == "add":
                    (directory / "third.sql").write_text("three")
                elif change == "remove":
                    first.unlink()
                elif change == "rename":
                    first.rename(directory / "third.sql")
                elif change == "subdirectory":
                    (directory / "other").mkdir()
                elif change == "symlink":
                    first.unlink()
                    first.symlink_to(second)
                elif change == "bad record":
                    record.write_text("incomplete")
                os.utime(record, (100, 100))
                paths = [directory, *directory.iterdir()]
                for path in paths:
                    os.utime(path, (200, 200), follow_symlinks=False)
                prepare(directory, record)
                for path in paths:
                    self.assertEqual(path.lstat().st_mtime, 100 if change == "same" else 200)


if __name__ == "__main__":
    unittest.main()
