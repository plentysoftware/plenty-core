#!/usr/bin/env python3
"""A row is spoken without its empty parts (Plenty Core 0.35.4): Settings' Fixed row read "Running, ." when it had no
value, because its words were put together as `title + ", " + value + ". " + line` whatever was empty.

This reads the screen-reader words (`accessible-label`) of every Settings row and set-up choice in the Slint pieces
(crates/plenty-ui/ui/pieces/settings.slint and foundations.slint), works each one out with every part empty or not,
and fails on a stray mark: words that start or end with a comma, full stop or colon, two marks together (", ."), or
two spaces. A row's name (title, name, label) is never empty; every other part may be. Only words made from a row's own parts (`r.title`, `c.value`) and the piece's words (`root.new-word`) are
read; anything else in an expression (a function, a number's sum) leaves that one out, and the test says how many it
read, so a change that hides them all can't pass quietly. Run by Check: python3 tools/test_slint_labels.py
"""

import itertools
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
PIECES = HERE / "crates/plenty-ui/ui/pieces"
FILES = ["settings.slint", "foundations.slint"]
# a row's yes-or-no parts; every other part is words
FLAGS = {"on", "danger", "opens", "has-icon", "own-colours", "new", "done", "heading"}
# a row's name: every row has one, so it's never empty here
NAMED = {"title", "name", "label", "question", "answer"}
# the words a part may hold when it isn't empty (no marks of their own)
WORDS = "Always on"
STRAY = re.compile(r"^[\s,.:;]|[,.:;]\s*$|[,.:;]\s*[,.:;]|\s\s")

TOKEN = re.compile(r'\s*(?:(?P<str>"(?:[^"\\]|\\.)*")|(?P<num>\d+)|(?P<name>[A-Za-z_][\w-]*(?:\.[A-Za-z_][\w-]*)*)'
                   r'|(?P<op>==|!=|&&|\|\||[()?:+!]))')


class Unread(Exception):
    """An expression this doesn't read (it's left out)."""


def tokens(text):
    out, at = [], 0
    while at < len(text):
        if text[at:].strip() == "":
            break
        m = TOKEN.match(text, at)
        if not m:
            raise Unread(text[at:])
        at = m.end()
        kind = m.lastgroup
        value = m.group(kind)
        out.append((kind, value))
    return out


class Reader:
    """A Slint expression of words: "…" + a.b, ==, !=, &&, ||, !, ?: and brackets."""

    def __init__(self, text, parts):
        self.t = tokens(text)
        self.i = 0
        self.parts = parts

    def peek(self):
        return self.t[self.i] if self.i < len(self.t) else (None, None)

    def take(self, value=None):
        kind, v = self.peek()
        if value is not None and v != value:
            raise Unread(f"wanted {value}, found {v}")
        self.i += 1
        return kind, v

    def read(self):
        v = self.either()
        if self.i != len(self.t):
            raise Unread("left over: " + " ".join(x for _, x in self.t[self.i:]))
        return v

    def either(self):
        c = self.any_of()
        if self.peek()[1] == "?":
            self.take("?")
            yes = self.either()
            self.take(":")
            no = self.either()
            return yes if c else no
        return c

    def any_of(self):
        v = self.all_of()
        while self.peek()[1] == "||":
            self.take()
            w = self.all_of()
            v = bool(v) or bool(w)
        return v

    def all_of(self):
        v = self.compare()
        while self.peek()[1] == "&&":
            self.take()
            w = self.compare()
            v = bool(v) and bool(w)
        return v

    def compare(self):
        v = self.sum()
        if self.peek()[1] in ("==", "!="):
            _, op = self.take()
            w = self.sum()
            return (v == w) if op == "==" else (v != w)
        return v

    def sum(self):
        v = self.one()
        while self.peek()[1] == "+":
            self.take()
            w = self.one()
            if isinstance(v, str) or isinstance(w, str):
                v = f"{v}{w}"
            else:
                v = v + w
        return v

    def one(self):
        kind, v = self.take()
        if v == "!":
            return not self.one()
        if v == "(":
            inner = self.either()
            self.take(")")
            return inner
        if kind == "str":
            return v[1:-1].replace('\\"', '"')
        if kind == "num":
            return int(v)
        if kind == "name":
            if v not in self.parts:
                raise Unread(v)
            return self.parts[v]
        raise Unread(v)


def labels(text):
    """Every `accessible-label: …;` expression in a piece file."""
    out = []
    for m in re.finditer(r"accessible-label:\s*", text):
        at, depth, quoted = m.end(), 0, False
        j = at
        while j < len(text):
            ch = text[j]
            if quoted:
                if ch == "\\":
                    j += 1
                elif ch == '"':
                    quoted = False
            elif ch == '"':
                quoted = True
            elif ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            elif ch == ";" and depth == 0:
                break
            j += 1
        out.append(text[at:j].strip())
    return out


def names(expr):
    return {v for k, v in tokens(expr) if k == "name"}


def problems(expr):
    """Each stray mark `expr` says, with the parts that made it; raises Unread for an expression it can't read."""
    parts = sorted(names(expr))
    if not parts or not all(re.fullmatch(r"(?:[a-z]\.[\w-]+|root\.[\w-]+)", p) for p in parts):
        raise Unread(expr)
    own = [p for p in parts if not p.startswith("root.") and p.split(".")[-1] not in NAMED]
    if parts == [p for p in parts if p.startswith("root.")]:
        raise Unread(expr)
    found = []
    for pick in itertools.product([False, True], repeat=len(own)):
        given = {p: (on if p.split(".")[-1] in FLAGS else (WORDS if on else "")) for p, on in zip(own, pick)}
        given.update({p: WORDS for p in parts if p.split(".")[-1] in NAMED and not p.startswith("root.")})
        given.update({p: "Word" for p in parts if p.startswith("root.")})
        said = Reader(expr, given).read()
        if not isinstance(said, str):
            raise Unread(expr)
        if said and STRAY.search(said):
            found.append(f"{said!r} from {given}")
    return found


def check(files=FILES):
    read, wrong = 0, []
    for name in files:
        for expr in labels((PIECES / name).read_text(encoding="utf-8")):
            try:
                found = problems(expr)
            except Unread:
                continue
            read += 1
            wrong += [f"{name}: {expr}\n    {f}" for f in found]
    return read, wrong


def test_the_check_catches_the_old_fixed_row():
    old = 'r.title + ", " + r.value + (r.line == "" ? "" : ". " + r.line)'
    assert any(f.startswith("'Always on, '") for f in problems(old)), problems(old)
    fixed = ('r.title + (r.value == "" ? "" : (r.title == "" ? "" : ", ") + r.value) + (r.line == "" ? "" : '
             '(r.title == "" && r.value == "" ? "" : ". ") + r.line)')
    assert problems(fixed) == []


def test_reading():
    assert Reader('a.b == "" ? "x" : "y" + a.b', {"a.b": "z"}).read() == "yz"
    assert Reader('!(a.b != "") || a.c', {"a.b": "", "a.c": False}).read() is True
    assert labels('accessible-label: s.line != "" ? s.name + ", " + s.line : s.name; x: 1;') == [
        's.line != "" ? s.name + ", " + s.line : s.name'
    ]
    for unread in ["round(a.b * 100)", 'root.title', '"Step " + (i + 1)']:
        try:
            problems(unread)
        except Unread:
            continue
        raise AssertionError(f"read {unread}")


def test_every_row_is_spoken_without_stray_marks():
    read, wrong = check()
    # settings.slint's rows (the status card, the address, the Fixed row, …) and the set-up choices
    assert read >= 6, f"only {read} rows' words were read"
    assert not wrong, "\n".join(wrong)


def main():
    tests = [v for k, v in sorted(globals().items()) if k.startswith("test_")]
    failed = 0
    for t in tests:
        try:
            t()
            print(f"ok    {t.__name__}")
        except AssertionError as e:
            failed += 1
            print(f"FAIL  {t.__name__}: {e}")
    read, _ = check()
    print(f"{read} rows' words read")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
