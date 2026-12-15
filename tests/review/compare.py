#!/usr/bin/env python3
"""Compares two review-tool result trees (tests/review/run_cases.sh output).

Usage: compare.py EXPECTED ACTUAL
Every file is compared byte for byte (log, files.txt, files/*, summary.tsv),
except that in `log` files the code addresses of FPC run-time error reports
("$" + 16 hex digits) become $ADDR and elapsed times become T on both sides, and in a log with a
"**** ... ****" message box the box padding and the byte counts are masked
(they depend on the length of paths). cases.jsonl, times.tsv and work
directories are ignored. A case whose run timed out on either side (rc
"timeout" in summary.tsv) is not compared: it is listed as TIMEOUT (the plan's
rule: timeouts are listed and excluded). Prints one line per differing case,
then a count per tool; exit status 1 if anything differs.
"""
import os
import re
import sys

ADDR = re.compile(rb"\$[0-9A-F]{16}")
PAD = re.compile(rb" +\*\*\*\*$", re.M)
# elapsed times printed by the programs: "Checker  [ 120]   0:01", "Time of mizaring: 0:01"
TIME = re.compile(rb"^((?:Time of mizaring:|\w+ +\[ *\d+\]) +)\d+:\d\d\r?$", re.M)
IGNORE = {"cases.jsonl", "times.tsv"}


def files(root):
    res = set()
    for r, dirs, fs in os.walk(root):
        dirs[:] = [d for d in dirs if not d.startswith(".work")]
        for f in fs:
            rel = os.path.relpath(os.path.join(r, f), root)
            if rel not in IGNORE and not rel.endswith(".log"):
                res.add(rel)
    return res


def summary(root):
    res = {}
    p = os.path.join(root, "summary.tsv")
    if os.path.exists(p):
        for l in open(p):
            f = l.rstrip("\n").split("\t")
            res[(f[1], f[2])] = l
    return res


def read(root, rel):
    with open(os.path.join(root, rel), "rb") as fh:
        b = fh.read()
    if os.path.basename(rel) == "log":
        b = ADDR.sub(b"$ADDR", b)
        b = TIME.sub(rb"\1T", b)
        if PAD.search(b):
            b = PAD.sub(b" ****", b)
            b = re.sub(rb"^(-- std(?:out|err)) \(\d+ bytes\)$", rb"\1 (N bytes)", b, flags=re.M)
    return b


def main():
    exp, act = sys.argv[1:3]
    se, sa = summary(exp), summary(act)
    timeouts = {k for k, l in list(se.items()) + list(sa.items()) if "timeout" in l.split("\t")[3]}
    fe, fa = files(exp), files(act)
    bad = {}
    for rel in sorted(fe | fa):
        parts = rel.split(os.sep)
        if len(parts) > 2 and (parts[0], parts[1]) in timeouts:
            continue
        key = "/".join(parts[:2]) if len(parts) > 2 else rel
        if rel == "summary.tsv":
            a = [l for k, l in sorted(se.items()) if k not in timeouts]
            b = [l for k, l in sorted(sa.items()) if k not in timeouts]
            if a == b:
                continue
            why = "differs"
        elif rel not in fe:
            why = "only in actual"
        elif rel not in fa:
            why = "only in expected"
        elif read(exp, rel) != read(act, rel):
            why = "differs"
        else:
            continue
        bad.setdefault(key, []).append("%s (%s)" % ("/".join(parts[2:]) or rel, why))
    for k in sorted(timeouts):
        print("TIMEOUT %s/%s (expected: %s, actual: %s)" % (
            k[0], k[1], se[k].split("\t")[3] if k in se else "-", sa[k].split("\t")[3] if k in sa else "-"))
    per = {}
    for key, what in sorted(bad.items()):
        print("DIFF %s: %s" % (key, ", ".join(what[:4]) + (" ..." if len(what) > 4 else "")))
        per[key.split("/")[0]] = per.get(key.split("/")[0], 0) + 1
    for t, n in sorted(per.items()):
        print("%-9s %d differing" % (t, n))
    print("compared %d files: %d cases/files differ, %d timeouts excluded" % (len(fe | fa), len(bad), len(timeouts)))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
