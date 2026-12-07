#!/usr/bin/env python3
"""Compares two addtools result trees (run_cases.sh output).

Usage: compare.py EXPECTED ACTUAL
Every file is compared byte for byte, except that in `log` files the code
addresses of FPC run-time error reports ("$" + 16 hex digits) are replaced by
$ADDR on both sides (they are specific to a binary), and in a log with a
"**** ... ****" message box the box padding and the byte counts are masked
(they depend on the length of paths). cases.jsonl and work
directories are ignored. Prints one line per differing case, then a count per
tool; exit status 1 if anything differs.
"""
import os
import re
import sys

ADDR = re.compile(rb"\$[0-9A-F]{16}")
PAD = re.compile(rb" +\*\*\*\*$", re.M)


def files(root):
    res = set()
    for r, dirs, fs in os.walk(root):
        dirs[:] = [d for d in dirs if not d.startswith(".work")]
        for f in fs:
            rel = os.path.relpath(os.path.join(r, f), root)
            if rel != "cases.jsonl":
                res.add(rel)
    return res


def read(root, rel):
    with open(os.path.join(root, rel), "rb") as fh:
        b = fh.read()
    if os.path.basename(rel) == "log":
        b = ADDR.sub(b"$ADDR", b)
        if PAD.search(b):
            # DrawMessage pads its box to the longest line, so a message box
            # that has a line with a path (the program directory, the case
            # directory) depends on that path's length; the box text itself
            # is still compared
            b = PAD.sub(b" ****", b)
            b = re.sub(rb"^(-- std(?:out|err)) \(\d+ bytes\)$", rb"\1 (N bytes)", b, flags=re.M)
    return b


def main():
    exp, act = sys.argv[1:3]
    fe, fa = files(exp), files(act)
    bad = {}
    for rel in sorted(fe | fa):
        parts = rel.split(os.sep)
        key = "/".join(parts[:2]) if len(parts) > 2 else rel
        if rel not in fe:
            why = "only in actual"
        elif rel not in fa:
            why = "only in expected"
        elif read(exp, rel) != read(act, rel):
            why = "differs"
        else:
            continue
        bad.setdefault(key, []).append("%s (%s)" % ("/".join(parts[2:]) or rel, why))
    per = {}
    for key, what in sorted(bad.items()):
        print("DIFF %s: %s" % (key, ", ".join(what[:4]) + (" ..." if len(what) > 4 else "")))
        per[key.split("/")[0]] = per.get(key.split("/")[0], 0) + 1
    for t, n in sorted(per.items()):
        print("%-9s %d differing" % (t, n))
    print("compared %d files: %d cases/files differ" % (len(fe | fa), len(bad)))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
