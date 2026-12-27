#!/usr/bin/env python3
"""tools/public_text.py on made-up folders: a real place in a test fails, a capital city passes, a picture is passed."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import public_text  # noqa: E402


def folder(files):
    d = tempfile.mkdtemp()
    for name, data in files.items():
        os.makedirs(os.path.dirname(os.path.join(d, name)), exist_ok=True)
        with open(os.path.join(d, name), "wb") as fh:
            fh.write(data)
    return d


class PublicText(unittest.TestCase):
    def test_a_real_place_in_a_test_fails(self):
        d = folder({"tests/places.json": b'{"places": [{"name": "Werribee"}]}\n',
                    "README.md": b"Weather for\nTownsville today\n"})
        found = public_text.problems(d)
        self.assertEqual(len(found), 2, found)
        self.assertTrue(any(f.startswith("README.md:2: names Townsville") for f in found), found)
        self.assertTrue(any("tests/places.json:1: names Werribee" in f for f in found), found)

    def test_a_capital_city_passes(self):
        d = folder({"tests/places.json": b'{"places": [{"name": "Hobart"}, {"name": "Canberra"}]}\n'})
        self.assertEqual(public_text.problems(d), [])

    def test_pictures_and_the_check_itself_are_passed(self):
        d = folder({"shot.png": b"\x89PNG\r\n\x1a\n\0\0Werribee",
                    "tools/public_text.py": b"PLACES = ('Werribee',)\n"})
        self.assertEqual(public_text.problems(d), [])


if __name__ == "__main__":
    unittest.main()
