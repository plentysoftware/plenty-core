#!/usr/bin/env python3
"""Makes plenty-numbers' data (Plenty Core 0.35.4, T12: "Where's this number from?") from libphonenumber's.

  python3 tools/numbers_data.py <libphonenumber folder> <its release, e.g. 9.0.46> [out folder]

<libphonenumber folder> is an unpacked release of github.com/google/libphonenumber (Apache-2.0): it reads
resources/PhoneNumberMetadata.xml (every country's numbering: its calling code, prefixes, the patterns of each kind of
number and how numbers are written) and resources/geocoding/en/*.txt (the places of landline ranges, in English).
It writes, in [out folder] (crates/plenty-numbers/data by default):

  numbering.z   the numbering, one zlib stream of tab-separated lines (the crate's lib.rs says each line's parts)
  places.z      the places: an index line, then one zlib stream per calling code of "prefix|place" lines, sorted
  SOURCE        the release it came from, and each file's SHA-256

Country names come from Plenty Core's region table (vectors/region/kotlin.json), the same names every Plenty app
shows; the few regions that table doesn't have are named here (NAMES). Nothing is fetched: the folder is given.
The output is the same for the same input (zlib level 9, sorted lines), so a second run changes nothing.
"""

import hashlib
import json
import pathlib
import sys
import xml.etree.ElementTree as ET
import zlib

HERE = pathlib.Path(__file__).resolve().parent.parent

# libphonenumber regions Plenty Core's region table doesn't name
NAMES = {
    "AC": "Ascension Island",
    "TA": "Tristan da Cunha",
    "XK": "Kosovo",
    "001": "International",
}

# the kinds of number, in the order they're tried (libphonenumber's getNumberTypeHelper), each with its letter
KINDS = [
    ("premiumRate", "p"),
    ("tollFree", "t"),
    ("sharedCost", "s"),
    ("voip", "v"),
    ("personalNumber", "n"),
    ("pager", "a"),
    ("uan", "u"),
    ("voicemail", "w"),
    ("fixedLine", "f"),
    ("mobile", "m"),
]


def squeeze(text):
    """A pattern without the XML's line breaks and indents (patterns hold no spaces of their own)."""
    return "".join((text or "").split())


def clean(text):
    """A field for a tab-separated line: no tabs or line breaks."""
    return " ".join((text or "").split("\t")).replace("\n", " ").strip()


def numbering(xml, names):
    root = ET.parse(xml).getroot()
    lines = []
    for t in root.find("territories").findall("territory"):
        rid = t.get("id")
        name = names.get(rid) or NAMES.get(rid)
        if not name:
            sys.exit(f"{rid} has no name: add it to NAMES")
        general = t.find("generalDesc")
        lines.append("\t".join([
            "R",
            rid,
            t.get("countryCode"),
            "1" if t.get("mainCountryForCode") == "true" else "0",
            name,
            clean(t.get("nationalPrefix")),
            squeeze(t.get("nationalPrefixForParsing") or t.get("nationalPrefix")),
            clean(t.get("nationalPrefixTransformRule")),
            squeeze(t.get("internationalPrefix")),
            squeeze(t.get("leadingDigits")),
        ]))
        if general is not None and general.find("nationalNumberPattern") is not None:
            lines.append("T\tg\t" + squeeze(general.find("nationalNumberPattern").text))
        for tag, letter in KINDS:
            d = t.find(tag)
            if d is None or d.find("nationalNumberPattern") is None:
                continue
            lines.append(f"T\t{letter}\t" + squeeze(d.find("nationalNumberPattern").text))
        formats = t.find("availableFormats")
        for f in [] if formats is None else formats.findall("numberFormat"):
            leading = f.findall("leadingDigits")
            intl = f.find("intlFormat")
            lines.append("\t".join([
                "F",
                squeeze(f.get("pattern")),
                clean(f.find("format").text),
                # the last leadingDigits is the most exact (libphonenumber reads that one)
                squeeze(leading[-1].text) if leading else "",
                clean(f.get("nationalPrefixFormattingRule")),
                # "-" when the international way is the national one, "NA" when there's none
                "-" if intl is None else clean(intl.text),
            ]))
    return lines


def places(folder):
    out = {}
    for f in sorted(pathlib.Path(folder).glob("*.txt")):
        cc = f.stem
        rows = []
        for line in f.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "|" not in line:
                continue
            prefix, place = line.split("|", 1)
            if not prefix.startswith(cc) or not prefix.isdigit():
                sys.exit(f"{f.name}: {prefix} isn't under +{cc}")
            rows.append((prefix[len(cc):], clean(place)))
        rows.sort()
        out[cc] = "".join(f"{p}|{n}\n" for p, n in rows).encode()
    return out


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    src = pathlib.Path(sys.argv[1])
    release = sys.argv[2]
    dest = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else HERE / "crates/plenty-numbers/data"
    table = json.loads((HERE / "vectors/region/kotlin.json").read_text(encoding="utf-8"))["countries"]
    names = {k: v["name"] for k, v in table.items() if v.get("name")}
    meta = src / "resources/PhoneNumberMetadata.xml"
    text = ("\n".join(numbering(meta, names)) + "\n").encode()
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "numbering.z").write_bytes(zlib.compress(text, 9))
    blobs = places(src / "resources/geocoding/en")
    index, body, at = [], b"", 0
    for cc, raw in blobs.items():
        z = zlib.compress(raw, 9)
        index.append(f"{cc}:{at}:{len(z)}")
        body += z
        at += len(z)
    head = (" ".join(index) + "\n").encode()
    (dest / "places.z").write_bytes(head + body)
    sums = [f"{hashlib.sha256((dest / n).read_bytes()).hexdigest()}  {n}" for n in ("numbering.z", "places.z")]
    (dest / "SOURCE").write_text(
        f"libphonenumber {release} (github.com/google/libphonenumber, Apache-2.0):\n"
        "resources/PhoneNumberMetadata.xml and resources/geocoding/en, made by tools/numbers_data.py.\n"
        + "\n".join(sums) + "\n",
        encoding="utf-8",
    )
    print(f"numbering.z {len(zlib.compress(text, 9))} bytes, places.z {len(head) + len(body)} bytes, "
          f"{len(blobs)} calling codes with places")


if __name__ == "__main__":
    main()
