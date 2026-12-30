#!/usr/bin/env python3
"""tools/app-lint.py's own tests, on made-up app folders: python3 tools/test_app_lint.py"""
import importlib.util
import os
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("lint", os.path.join(os.path.dirname(__file__), "app-lint.py"))
lint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint)


def make(top, files):
    for path, text in files.items():
        full = os.path.join(top, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as fh:
            fh.write(text)


class AppLint(unittest.TestCase):
    def test_an_app_with_only_cores_gear_passes(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {
                "crates/app/ui/app.slint": 'TopBar { actions: [{ id: "settings" }]; }\nImage { source: @image-url("icons/sun.svg"); }',
                "crates/app/ui/icons/sun.svg": "<svg/>",
                "plenty-core/crates/plenty-ui/ui/icons/gear.svg": "<svg/>",
                "android/app/src/main/res/values/settings.xml": "<resources/>",
            })
            self.assertEqual(lint.findings(t), [])

    def test_its_own_settings_icon_fails(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"crates/app/ui/icons/cam_settings.svg": "<svg/>"})
            found = lint.findings(t)
            self.assertEqual(len(found), 1)
            self.assertIn("cam_settings.svg: the app's own Settings icon", found[0])

    def test_a_gear_or_cog_picture_fails(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"crates/app/ui/icons/gear.png": "", "android/app/src/main/res/drawable/ic_cog.xml": "<vector/>"})
            self.assertEqual(len(lint.findings(t)), 2)

    def test_a_slint_file_loading_one_fails(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"crates/app/ui/app.slint": 'Image { source: @image-url("../../art/settings-icon.svg"); }'})
            found = lint.findings(t)
            self.assertEqual(len(found), 1)
            self.assertIn("loads its own Settings icon", found[0])

    def test_words_that_only_contain_the_letters_pass(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"crates/app/ui/icons/cogwheel_art.svg": "<svg/>", "crates/app/ui/icons/recognise.svg": "<svg/>"})
            self.assertEqual(lint.findings(t), [])

    def test_a_long_status_fails_and_a_short_one_passes(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"docs/STATUS.md": "line\n" * 40, "docs/HISTORY.md": "old\n" * 500})
            self.assertEqual(lint.findings(t), [])
            make(t, {"docs/STATUS.md": "line\n" * 41})
            found = lint.findings(t)
            self.assertEqual(len(found), 1)
            self.assertIn("docs/STATUS.md: 41 lines, over 40", found[0])

    def test_build_output_and_core_are_not_looked_at(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"target/x/settings.svg": "", "plenty-core/samples/settings.svg": "", "android/build/gear.png": ""})
            self.assertEqual(lint.findings(t), [])

    def test_screenshots_in_docs_are_not_looked_at(self):
        with tempfile.TemporaryDirectory() as t:
            make(t, {"docs/screenshots/settings.png": "", "docs/settings-page.svg": ""})
            self.assertEqual(lint.findings(t), [])


if __name__ == "__main__":
    unittest.main()
