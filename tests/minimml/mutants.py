#!/usr/bin/env python3
"""Makes damaged copies of articles, to test that wrong proofs are rejected.

Usage: mutants.py MMLDIR ARTICLELIST OUTDIR
Writes OUTDIR/<kind><n>_<article>.miz, each with one change after `begin`:
  a  the whole justification of one step removed   (by A1,B2;  ->  ;)
  b  one reference removed from a list             (by A1,B2;  ->  by A1;)
  c  one theorem number changed                    (XBOOLE_1:7 ->  XBOOLE_1:8)
  d  one relation changed                          (c= -> =, <= -> <, in -> c=)
  e  one semicolon removed (a syntax error)
  f  one label used that does not exist
Deterministic: the choices depend only on the article and the kind.
"""
import os
import random
import re
import sys

KINDS = [
    ("a", re.compile(r"\bby [A-Z][^;\n]*;"), lambda m, r: ";"),
    ("b", re.compile(r"\bby [A-Z][^;,\n]*,[^;\n]*;"), None),
    ("c", re.compile(r"\b[A-Z][A-Z_0-9]+:(\d+)\b"), None),
    ("d", re.compile(r"(?<= )(c=|<=|in)(?= )"), lambda m, r: {"c=": "=", "<=": "<", "in": "c="}[m.group()]),
    ("e", re.compile(r";"), lambda m, r: ""),
    ("f", re.compile(r"\bby [A-Z]\w*(?=[;,])"), lambda m, r: "by Nolabel99"),
]


def change(kind, fn, m, rnd):
    if fn:
        return fn(m, rnd)
    if kind == "b":
        refs = m.group()[3:-1].split(",")
        del refs[rnd.randrange(len(refs))]
        return "by " + ",".join(refs) + ";"
    n = int(m.group(1))
    return m.group()[: m.start(1) - m.start()] + str(n + 1 if n == 1 or rnd.random() < 0.5 else n - 1)


def main():
    mml, lst, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    count = 0
    for a in open(lst).read().split():
        with open(os.path.join(mml, a + ".miz"), encoding="latin-1", newline="") as fh:
            text = fh.read()
        start = re.search(r"^\s*begin\b", text, re.M).end()
        for kind, rx, fn in KINDS:
            # not in comments
            places = [m for m in rx.finditer(text, start)
                      if "::" not in text[text.rfind("\n", 0, m.start()) + 1 : m.start()]]
            rnd = random.Random("%s-%s" % (kind, a))
            for n, m in enumerate(rnd.sample(places, min(2, len(places)))):
                new = text[: m.start()] + change(kind, fn, m, rnd) + text[m.end():]
                with open(os.path.join(out, "%s%d_%s.miz" % (kind, n, a)), "w", encoding="latin-1", newline="") as fh:
                    fh.write(new)
                count += 1
    print(count)


if __name__ == "__main__":
    main()
