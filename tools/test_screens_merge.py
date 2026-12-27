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


def shard(root, k, rows, walked, problems=(), code="0", seen=(), deep=()):
    d = os.path.join(root, f"shard-{k}")
    os.makedirs(d)
    with open(os.path.join(d, "report.md"), "w") as fh:
        fh.write(REPORT.format(problems="\n".join(f"- {p}" for p in problems) or "None.", walk=f"shard {k} walk"))
    with open(os.path.join(d, "rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in rows))
    with open(os.path.join(d, "top-walked-rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in walked))
    with open(os.path.join(d, "seen-rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in seen))
    with open(os.path.join(d, "walked-rows.txt"), "w") as fh:
        fh.write("".join(f"{r}\n" for r in deep))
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

    def test_a_deep_row_seen_and_not_walked_fails(self):
        with tempfile.TemporaryDirectory() as t:
            deep = "normal: Settings › Privacy and security › Close open locked notes"
            size = "normal: Settings › Accessibility › Text size"
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"], seen=[size], deep=[size])
            shard(t, 2, ROWS, ["Backups", "About"], seen=[deep, "normal: Settings › About › Version"],
                  deep=["normal: Settings › About › Version"])
            text, failed = merge.merge(t, 2)
            self.assertTrue(failed)
            self.assertIn(f"- {deep}: seen, never walked", text)
            self.assertIn("- normal: Settings › About: 1 seen, 1 walked, 0 left", text)

    def test_a_row_left_for_a_stated_reason_passes(self):
        with tempfile.TemporaryDirectory() as t:
            left = "normal: Settings › Backups › Delete every backup (left: the skip list)"
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"])
            shard(t, 2, ROWS, ["Backups", "About"], seen=[left, "normal: Settings › Backups › Back up now"],
                  deep=["normal: Settings › Backups › Back up now"])
            text, failed = merge.merge(t, 2)
            self.assertFalse(failed, text)
            self.assertIn("- normal: Settings › Backups: 2 seen, 1 walked, 1 left", text)

    def test_a_deep_row_walked_by_another_shard_passes(self):
        with tempfile.TemporaryDirectory() as t:
            row = "normal: Settings › Help › Tips"
            shard(t, 1, ROWS, ["Plenty Connect", "Accessibility"], seen=[row])
            shard(t, 2, ROWS, ["Backups", "About"], deep=[row])
            _, failed = merge.merge(t, 2)
            self.assertFalse(failed)

    def test_a_problem_already_listed_is_not_listed_twice(self):
        with tempfile.TemporaryDirectory() as t:
            row = "normal: Settings › Help › Tips"
            shard(t, 1, ROWS, ROWS, [f"{row}: seen, never walked"], "1", seen=[row])
            text, failed = merge.merge(t, 1)
            self.assertTrue(failed)
            self.assertEqual(text.count(f"{row}: seen, never walked"), 1, text)

    def test_one_shard_passes_through(self):
        with tempfile.TemporaryDirectory() as t:
            shard(t, 1, ROWS, ROWS)
            text, failed = merge.merge(t, 1)
            self.assertFalse(failed)
            self.assertIn("walked by 1 shard:", text)



def selftest_json(root, k, problems=(), recovered=0, walked=(), read_only=()):
    d = os.path.join(root, f"shard-{k}")
    merge.screens_selftest.write(d, list(problems), recovered, list(walked), set(read_only))


PLANTED = [f"normal: Settings › {p} (picture 3)" for p in merge.screens_selftest.PLANTED]
CUT = [f"normal: Settings › Sample checks › Cut-off rows self-test › Cut-off row {i}"
       for i in range(1, merge.screens_selftest.CUT_OFF_ROWS + 1)]
AFTER = "normal: Settings › Recovery self-test › Self-test: the row after"
READ_ONLY = ["normal: Notes pieces › Tent (ticked)", "normal: Notes pieces › Torch"]


class SelfTestInShards(unittest.TestCase):
    """The self-test split into shards (Plenty Core 0.34.5): every planted problem found by one shard or another."""

    def three(self, t, drop=None, extra=None, recovered=(1, 1, 0)):
        problems = [p for p in PLANTED if p != drop]
        for k in (1, 2, 3):
            shard(t, k, ROWS, ROWS[k - 1::3], problems[k - 1::3], "0")
        selftest_json(t, 1, problems[0::3] + ([extra] if extra else []), recovered[0], CUT[:8])
        selftest_json(t, 2, problems[1::3], recovered[1], CUT[8:] + [AFTER], READ_ONLY)
        selftest_json(t, 3, problems[2::3], recovered[2])

    def test_the_planted_problems_found_between_the_shards_pass(self):
        with tempfile.TemporaryDirectory() as t:
            self.three(t)
            text, failed = merge.merge(t, 3, selftest=True)
            self.assertFalse(failed, text)
            self.assertIn("SELFTEST: passed", text)
            self.assertIn(f"({len(PLANTED)} of the {len(PLANTED)} planted)", text)

    def test_a_planted_problem_no_shard_found_fails(self):
        for drop in PLANTED:
            with tempfile.TemporaryDirectory() as t:
                self.three(t, drop=drop)
                text, failed = merge.merge(t, 3, selftest=True)
                self.assertTrue(failed, drop)
                self.assertIn("wasn't listed", text)

    def test_a_problem_that_was_not_planted_fails(self):
        with tempfile.TemporaryDirectory() as t:
            self.three(t, extra="normal: Settings › About: no words")
            text, failed = merge.merge(t, 3, selftest=True)
            self.assertTrue(failed)
            self.assertIn("a problem that wasn't planted: normal: Settings › About: no words", text)

    def test_too_few_recoveries_fail(self):
        with tempfile.TemporaryDirectory() as t:
            self.three(t, recovered=(1, 0, 0))
            _, failed = merge.merge(t, 3, selftest=True)
            self.assertTrue(failed)

    def test_a_shard_without_its_findings_fails(self):
        with tempfile.TemporaryDirectory() as t:
            self.three(t)
            os.remove(os.path.join(t, "shard-3", merge.screens_selftest.FILE))
            text, failed = merge.merge(t, 3, selftest=True)
            self.assertTrue(failed)
            self.assertIn("no selftest.json from shard-3", text)

    def test_without_the_flag_the_join_is_as_before(self):
        with tempfile.TemporaryDirectory() as t:
            self.three(t, drop=PLANTED[0])
            text, failed = merge.merge(t, 3)
            self.assertFalse(failed, text)
            self.assertNotIn("SELFTEST", text)


class SelfTestInFiveShards(unittest.TestCase):
    """The self-test in five shards (Plenty Core 0.35.0, screens.yml's selftest-shards): the same planted problems and
    the same judge, wherever each shard's share of them falls."""

    def five(self, t, drop=None, missing=None):
        problems = [p for p in PLANTED if p != drop]
        for k in range(1, 6):
            shard(t, k, ROWS, ROWS[k - 1::5], problems[k - 1::5], "0")
            got = problems[k - 1::5]
            # the two rows that leave the app fall in shards 2 and 4; the cut-off page and Recovery's row after in 5
            selftest_json(t, k, got, 1 if k in (2, 4) else 0, CUT + [AFTER] if k == 5 else (),
                          READ_ONLY if k == 3 else ())
        if missing:
            os.remove(os.path.join(t, f"shard-{missing}", merge.screens_selftest.FILE))

    def test_every_planted_problem_between_five_shards_passes(self):
        with tempfile.TemporaryDirectory() as t:
            self.five(t)
            text, failed = merge.merge(t, 5, selftest=True)
            self.assertFalse(failed, text)
            self.assertIn(f"({len(PLANTED)} of the {len(PLANTED)} planted)", text)

    def test_a_planted_problem_none_of_five_found_fails(self):
        for drop in PLANTED:
            with tempfile.TemporaryDirectory() as t:
                self.five(t, drop=drop)
                text, failed = merge.merge(t, 5, selftest=True)
                self.assertTrue(failed, drop)

    def test_the_fifth_shard_unfinished_fails(self):
        with tempfile.TemporaryDirectory() as t:
            self.five(t, missing=5)
            text, failed = merge.merge(t, 5, selftest=True)
            self.assertTrue(failed)
            self.assertIn("no selftest.json from shard-5", text)


if __name__ == "__main__":
    unittest.main()
