#!/usr/bin/env python3
"""tools/restore_check.py's pure parts (Plenty Core 0.34.7), on made-up `content query` output: rows read, each sent
record found by its spec's match (the same words, a number's last 9 digits, a time within a second), counted once
or twice, a lost flag caught, and the template's spec (Talk's) taken as right while broken ones are refused."""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import restore_check as rc  # noqa: E402

SPEC = json.loads((pathlib.Path(__file__).resolve().parent.parent / "templates/app/tools/restore.json").read_text())
STORES = {s["name"]: s for s in SPEC["stores"]}
DAY = 1797757200000
SENT = {
    "contacts": [
        {"id": "c1", "data": {"name": {"display": "Mo Restoreby"}, "starred": True}},
        {"id": "c2", "data": {"name": {"display": "Kit Restoreby"}, "starred": False}},
    ],
    "calls": [
        {"id": "k1", "data": {"number": "0400700201", "start": DAY, "duration": 75}},
        {"id": "k2", "data": {"number": "0400700202", "start": DAY + 3_600_000, "duration": 0}},
    ],
    "messages": [
        {"id": "t1", "data": {"body": "Restore check: are you home?, said Mo"}},
        {"id": "t2", "data": {"body": "Restore check: back at six"}},
    ],
}


def expect(got, want, what):
    if got != want:
        raise SystemExit(f"{what}: got {got!r}, wanted {want!r}")
    print(f"right: {what}")


def main():
    rows = rc.parse_rows(
        "Row: 0 display_name=Mo Restoreby, starred=1\n"
        "Row: 1 display_name=Kit Restoreby, starred=0\n"
        "some other line\n"
    )
    expect(rows, [{"display_name": "Mo Restoreby", "starred": "1"}, {"display_name": "Kit Restoreby", "starred": "0"}],
           "content query's rows")
    texts = rc.parse_rows("Row: 0 address=0400700201, body=Restore check: are you home?, said Mo, type=1\n")
    expect(texts[0]["body"], "Restore check: are you home?, said Mo", "a comma inside the words stays in them")
    expect(rc.parse_rows("No result found.\n"), [], "no rows")

    expect(rc.field({"name": {"display": "Mo"}}, "name.display"), "Mo", "a dotted field")
    expect(rc.field({"name": {}}, "name.display"), None, "a missing field")

    expect(rc.same("number", "+61400700201", "0400700201"), True, "a number with the country's code")
    expect(rc.same("number", "0400700209", "0400700201"), False, "another number")
    expect(rc.same("number", "", ""), False, "no number matches nothing")
    expect(rc.same("time", str(DAY + 999), DAY), True, "a time within a second")
    expect(rc.same("time", str(DAY + 1000), DAY), False, "a time a second away")
    expect(rc.same("time", "NULL", DAY), False, "no time")
    expect(rc.same("equal", "1", True), True, "true as 1")

    contacts = rc.count(STORES["contacts"], SENT, rows)
    expect(contacts, [("Mo Restoreby", 1, []), ("Kit Restoreby", 1, [])], "each contact once, pins kept")
    lost = rc.count(STORES["contacts"], SENT, rc.parse_rows(
        "Row: 0 display_name=Mo Restoreby, starred=0\nRow: 1 display_name=Kit Restoreby, starred=0\n"))
    expect(lost[0][2], ["starred ['0'], sent 1"], "a lost pin")
    twice = rc.count(STORES["contacts"], SENT, rows + rows[:1])
    expect([n for _, n, _ in twice], [2, 1], "a contact in twice")

    log = rc.parse_rows(
        f"Row: 0 number=+61400700201, date={DAY + 400}, duration=75, type=1\n"
        f"Row: 1 number=0400700202, date={DAY + 3_600_000}, duration=0, type=3\n"
        f"Row: 2 number=0400700202, date={DAY + 7_200_000}, duration=0, type=3\n"
    )
    expect([n for _, n, _ in rc.count(STORES["calls"], SENT, log)], [1, 1], "calls by number and time")
    expect(rc.count(STORES["calls"], SENT, log)[0][0], f"0400700201@{DAY}", "a call's label")
    expect([n for _, n, _ in rc.count(STORES["texts"], SENT, texts)], [1, 0], "texts by their words")
    expect(rc.count(STORES["texts"], {}, texts), [], "nothing sent of a kind")

    expect(rc.check_spec(SPEC), [], "the template's spec (Talk's)")
    broken = json.loads(json.dumps(SPEC))
    broken["stores"][1]["match"][0]["how"] = "roughly"
    broken["stores"][0]["flags"][0]["column"] = "pinned"
    broken["roles"] = []
    del broken["stores"][2]["uri"]
    wrong = rc.check_spec(broken)
    for part in ("'roughly'", "flag pinned", "roles is empty", "texts has no uri"):
        if not any(part in w for w in wrong):
            raise SystemExit(f"check_spec didn't refuse {part}: {wrong}")
    print("right: a broken spec refused")
    try:
        rc.same("roughly", "a", "a")
    except ValueError:
        print("right: an unknown match stops")
    else:
        raise SystemExit("an unknown match was taken")
    # a store the app keeps to itself, sealed: counted from the line it writes to the phone's log (Core 0.35.5)
    talk = {"name": "contacts in Talk", "kind": "log", "sent": "contacts",
            "line": r"restore: contacts (?P<n>\d+) in Talk, (?P<pinned>\d+) pinned", "counts": {"pinned": "starred"}}
    expect(rc.check_spec({**SPEC, "stores": [talk]}), [], "a log store's spec")
    logged = ("01-02 10:15:00.000 I plenty: restore: contacts 1 in Talk, 0 pinned\n"
              "01-02 10:15:04.000 I plenty: restore: contacts 2 in Talk, 1 pinned\n")
    expect(rc.log_count(talk, SENT, logged), [("contacts in Talk (2 sent)", 1, [])], "the last line, every count right")
    expect(rc.log_count(talk, SENT, logged.splitlines()[0]),
           [("contacts in Talk (2 sent)", 0, ["n 1, sent 2", "pinned 0, sent 1"])], "a short count fails")
    expect(rc.log_count(talk, SENT, "01-02 10:15:00.000 I plenty: restore: contacts 2 in Talk, 0 pinned"),
           [("contacts in Talk (2 sent)", 0, ["pinned 0, sent 1"])], "a lost pin fails")
    missing = rc.log_count(talk, SENT, "01-02 10:15:00.000 I plenty: joined\n")
    expect([n for _, n, _ in missing], [0], "no line fails")
    expect("no line in the phone's log" in missing[0][2][0], True, "and says so")
    expect([n for _, n, _ in rc.log_count(talk, SENT, "restore: contacts 4 in Talk, 1 pinned")], [2], "more is twice")
    expect(rc.log_count(talk, {}, logged), [], "nothing sent of a kind")
    wrong = rc.check_spec({**SPEC, "stores": [{**talk, "line": "restore: contacts (\\d+)"},
                                              {"name": "x", "kind": "files", "sent": "x"}]})
    for part in ("no (?P<n>...) group", "no (?P<pinned>...) group", "kind 'files'"):
        if not any(part in w for w in wrong):
            raise SystemExit(f"check_spec didn't refuse {part}: {wrong}")
    print("right: a broken log store refused")
    print("restore_check.py's pure parts: right")


if __name__ == "__main__":
    main()
