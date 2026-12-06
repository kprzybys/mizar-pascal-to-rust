#!/usr/bin/env python3
"""Compares two run_chktest.sh outputs (BASE vs NEW) record by record.

A record is one line of <article>.chk: position, kind, index -> verdict.
Differences are classified:
  fail->ok   NEW accepts what BASE rejected: possible SOUNDNESS regression
  ok->fail   NEW rejects what BASE accepted: completeness regression
  codes      both reject, with different error codes
  missing    record present in only one run
Verdicts consisting only of resource-limit codes (1 trivial error,
8/9 lattice overflow) are marked 'limit' in the details.
A chktest timeout (exit 124, see REFRUN in run_chktest.sh) is reported as a
performance regression; that article's records then show as missing.
Also reports self-check records (NONIDEMP, STATELEAK), articles whose .err
or chktest exit code differ, and articles missing from either run.
Exit status: 0 if identical, 1 otherwise.
Usage: compare_chk.py BASE NEW [--details N]
"""
import collections
import os
import sys

LIMIT_CODES = {"1", "8", "9"}
SELF_CHECKS = {"NONIDEMP", "STATELEAK"}


def load_chk(path):
    """{(pos, kind, index, occurrence): verdict} for one .chk file."""
    records, seen = {}, collections.Counter()
    with open(path, encoding="latin-1") as f:
        for line in f:
            pos, kind, idx, verdict = line.split()
            key = (pos, kind, idx)
            seen[key] += 1
            records[key + (seen[key],)] = verdict
    return records


def load_results(run):
    res = {}
    with open(os.path.join(run, "results.tsv")) as f:
        for line in f:
            art, me, ce, errs, _ = line.rstrip("\n").split("\t")
            res[art] = (me, ce, errs)
    return res


def classify(vb, vn):
    if vb is None or vn is None:
        return "missing"
    if vb != "ok" and vn == "ok":
        return "fail->ok"
    if vb == "ok" and vn != "ok":
        return "ok->fail"
    return "codes"


def is_limit(v):
    return v not in (None, "ok") and set(v.split(",")) <= LIMIT_CODES


def read(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except FileNotFoundError:
        return None


def main():
    args = sys.argv[1:]
    ndetails = 20
    if "--details" in args:
        i = args.index("--details")
        ndetails = int(args[i + 1])
        del args[i:i + 2]
    base, new = args
    rb, rn = load_results(base), load_results(new)
    problems = 0

    for art in sorted(set(rb) ^ set(rn)):
        print(f"ARTICLE ONLY IN {'BASE' if art in rb else 'NEW'}: {art}")
        problems += 1
    common = sorted(set(rb) & set(rn))

    totals = collections.Counter()
    by_kind = collections.Counter()
    details = []
    self_checks = []
    for art in common:
        if rn[art][1] == "124" and rb[art][1] != "124":
            print(f"TIMEOUT (performance regression) {art}")
            problems += 1
        elif rb[art][:2] != rn[art][:2]:
            print(f"EXIT CODES DIFFER {art}: base={rb[art][:2]} new={rn[art][:2]}")
            problems += 1
        kb, kn = os.path.join(base, "keep"), os.path.join(new, "keep")
        if read(os.path.join(kb, art + ".err")) != read(os.path.join(kn, art + ".err")):
            print(f"ERR FILES DIFFER {art}")
            problems += 1
        cb_path, cn_path = os.path.join(kb, art + ".chk"), os.path.join(kn, art + ".chk")
        cb = load_chk(cb_path) if os.path.exists(cb_path) else {}
        cn = load_chk(cn_path) if os.path.exists(cn_path) else {}
        totals["records"] += len(cb)
        for k, v in cn.items():
            if k[1] in SELF_CHECKS:
                self_checks.append((art, k, v))
        for k in cb.keys() | cn.keys():
            vb, vn = cb.get(k), cn.get(k)
            if vb == vn:
                continue
            c = classify(vb, vn)
            totals[c] += 1
            by_kind[(k[1], c)] += 1
            details.append((c, art, k, vb, vn))

    for art, k, v in self_checks:
        print(f"SELF-CHECK {k[1]} {art} {k[0]} {v}")
        problems += 1

    print(f"articles={len(common)} base_records={totals['records']}")
    for c in ("fail->ok", "ok->fail", "codes", "missing"):
        print(f"  {c:9} {totals[c]}")
    if by_kind:
        print("by mutation kind:")
        for (kind, c), n in sorted(by_kind.items()):
            print(f"  {kind:5} {c:9} {n}")
    order = {"fail->ok": 0, "ok->fail": 1, "codes": 2, "missing": 3}
    details.sort(key=lambda d: order[d[0]])
    for c, art, k, vb, vn in details[:ndetails]:
        lim = " (limit)" if is_limit(vb) or is_limit(vn) else ""
        print(f"  {c} {art} {k[0]} {k[1]} {k[2]}: {vb} -> {vn}{lim}")

    problems += len(details)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
