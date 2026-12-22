#!/usr/bin/env python3
"""Every advisory a deny.toml ignores says why and until when (Plenty Core 0.34.2, plan 5.2).

  python3 tools/deny_dates.py deny.toml [more deny.toml ...]

Each entry under [advisories] ignore must be a table with the advisory's `id` and a `reason` that ends with
"(review by YYYY-MM-DD)". It fails (exit 1, a line for each) on a bare id, a reason without its date, or a date that
has passed: the ignore is looked at again then, and either goes or gets a new date with a new reason.
"""
import datetime
import re
import sys
import tomllib

REVIEW = re.compile(r"\(review by (\d{4}-\d{2}-\d{2})\)\s*$")


def problems(path, today):
    with open(path, "rb") as f:
        ignores = tomllib.load(f).get("advisories", {}).get("ignore", [])
    out = []
    for entry in ignores:
        if not isinstance(entry, dict) or "id" not in entry:
            out.append(f"{path}: {entry!r}: an ignore is {{ id = \"RUSTSEC-…\", reason = \"… (review by YYYY-MM-DD)\" }}")
            continue
        found = REVIEW.search(entry.get("reason", ""))
        if not found:
            out.append(f"{path}: {entry['id']}: the reason must end with (review by YYYY-MM-DD)")
            continue
        try:
            when = datetime.date.fromisoformat(found.group(1))
        except ValueError:
            out.append(f"{path}: {entry['id']}: {found.group(1)} isn't a date")
            continue
        if when < today:
            out.append(f"{path}: {entry['id']}: its review date {when} has passed; look at it again")
    return out


def main(argv):
    today = datetime.date.today()
    wrong = [p for path in argv for p in problems(path, today)]
    for w in wrong:
        print(w)
    if not wrong:
        print(f"Every ignored advisory in {', '.join(argv)} has a reason and a review date to come.")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
