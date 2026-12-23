#!/usr/bin/env python3
"""tools/apk_check.py on made-up aapt2 output: a listed permission passes, an unlisted one and a missing backup flag
fail, `${applicationId}` stands for the package, and a line without its reason fails."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import apk_check as ac  # noqa: E402

LIST = """# made up
android.permission.INTERNET  talking to Plenty Connect
${applicationId}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION  androidx's own
"""
DUMP = """package: org.plentysoftware.example.debug
permission: org.plentysoftware.example.debug.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION
uses-permission: name='android.permission.INTERNET'
uses-permission: name='org.plentysoftware.example.debug.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'
"""
OFF = """N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
    E: application (line=40)
      A: http://schemas.android.com/apk/res/android:allowBackup(0x01010280)=false
      A: http://schemas.android.com/apk/res/android:fullBackupContent(0x010104eb)=false
      A: http://schemas.android.com/apk/res/android:dataExtractionRules(0x0101063e)=@0x7f150002
"""
PKG = "org.plentysoftware.example.debug"


def main():
    allowed, wrong = ac.read_list(LIST)
    assert not wrong, wrong
    assert not ac.problems(allowed, PKG, DUMP, OFF, "a.apk"), ac.problems(allowed, PKG, DUMP, OFF, "a.apk")
    more = DUMP + "uses-permission: name='android.permission.RECEIVE_BOOT_COMPLETED'\n"
    got = ac.problems(allowed, PKG, more, OFF, "a.apk")
    assert len(got) == 1 and "RECEIVE_BOOT_COMPLETED" in got[0], got
    on = OFF.replace("allowBackup(0x01010280)=false", "allowBackup(0x01010280)=true")
    got = ac.problems(allowed, PKG, DUMP, on, "a.apk")
    assert len(got) == 1 and "allowBackup" in got[0], got
    got = ac.problems(allowed, PKG, DUMP, OFF.replace("dataExtractionRules", "something"), "a.apk")
    assert len(got) == 1 and "dataExtractionRules" in got[0], got
    old_style = OFF.replace("=false", "=(type 0x12)0x0")
    assert not ac.problems(allowed, PKG, DUMP, old_style, "a.apk")
    _, wrong = ac.read_list("android.permission.CAMERA\n")
    assert len(wrong) == 1 and "say why" in wrong[0], wrong
    print("apk_check.py passes a listed APK and refuses each made-up fault.")


if __name__ == "__main__":
    main()
