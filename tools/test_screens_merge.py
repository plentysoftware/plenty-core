#!/usr/bin/env python3
"""tools/screens-merge.py's own tests, on made-up shard folders (no emulator): python3 tools/test_screens_merge.py"""
import importlib.util
import os
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("merge", os.path.join(os.path.dirname(__file__), "screens-merge.py"))
merge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(merge)

REPORT = "# Screens check: org.plentysoftware.sample\n\n## Problems\n\n{problems}\n\n## normal\n\n- `001.png` {walk}\n"


def shard(root, k, rows, walked, problems=(), code="0"):
    d = os.path.join(root, f"shard-{k}")
    os.makedirs(d)
    with open(os.path.join(d, "report.md"), "w") as fh:
        fh.write(REPORT.format(problems="\n".join(f"- {p}" for p in problems) or "None.", walk=f"shard {k} walk"))
    with open(os.path.join(d, "rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in rows))
    with open(os.path.join(d, "walked-rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in walked))
    if code is not None:
        with open(os.path.join(d, "exit.txt"), "w") as fh:
            fh.write(code + "\n")


ROWS = ["Plenty Connect", "Backups", "Accessibility", "About"]


class Merge(unittest.TestCase):
    def test_two_shards_cover_settings(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"])
            shard(t, 2, ROWS, ["Backups", "About"])
            text, failed = merge.merge(t, 2)
            self.assertFalse(failed)
            self.assertIn("## Problems\n\nNone.", text)
            self.assertIn("- Backups: shard 2", text)
            self.assertIn("shard 1 walk", text)
            self.assertIn("shard 2 walk", text)

    def test_a_row_no_shard_walked_fails(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"])
            shard(t, 2, ROWS + ["Help"], ["Backups", "About"])
            text, failed = merge.merge(t, 2)
            self.assertTrue(failed)
            self.assertIn("Settings › Help: walked by no shard", text)

    def test_a_shard_that_did_not_finish_fails(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"])
            shard(t, 2, ROWS, ["Backups", "About"], code=None)
            text, failed = merge.merge(t, 2)
            self.assertTrue(failed)
            self.assertIn("shard 2 of 2 didn't finish", text)

    def test_a_missing_shard_fails(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ROWS)
            _, failed = merge.merge(t, 2)
            self.assertTrue(failed)

    def test_problems_kept_with_their_shard(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"], ["normal: Settings › Accessibility: no words"], "1")
            shard(t, 2, ROWS, ["Backups", "About"])
            text, failed = merge.merge(t, 2)
            self.assertTrue(failed)
            self.assertIn("- normal: Settings › Accessibility: no words (shard 1)", text)

    def test_one_shard_passes_through(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ROWS)
            text, failed = merge.merge(t, 1)
            self.assertFalse(failed)
            self.assertIn("walked by 1 shard:", text)


if __name__ == "__main__":
    unittest.main()
