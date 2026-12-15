#!/usr/bin/env python3
"""Label / accessibility mutants for the parser-based tools (absedt, chklab,
inacc, refrem, renthlab, dellink, unhereby): step R3.0 of docs/PORTING_HISTORY.md.

Usage: gen_mutants.py SRC OUT
  SRC  work/rev_inputs (the truncated tr_<b> articles of tests/review/gen_mutants.py,
       with their environment)
  OUT  directory for the mutants: lb_<b>.miz plus the environment files of
       tr_<b> under the new name (the edits do not touch the environ)

The tools only parse, so a mutant has to be syntactically valid only. Per
tr_<b> one mutant lb_<b> (fixed seed per base):
  strip   private references removed from up to 4 `by` lists (the whole
          ` by ...` when nothing is left): their labels become unreferenced
          (chklab 601, inacc 610/611)
  rename  up to 4 label definitions (those after `such that` first) renamed
          to Zr<k>: unreferenced labels, unreferenced `consider` (inacc 612/613)
  addlab  a new label Zl<k> on up to 4 unlabeled one-line statements (601)
Prints one line per mutant: name, base, edits (line numbers).
"""
import os
import random
import re
import shutil
import sys

BYLINE = re.compile(r"^(\s*)(then |hence |thus )?([A-Z][A-Za-z0-9_']*: ?)?(.+?) by ([A-Za-z0-9_' :,]+);\s*$")
LABDEF = re.compile(r"(?<![A-Za-z0-9_'])([A-Z][A-Za-z0-9_']*):(?!\s*(def\b|\d))")
PRIVREF = re.compile(r"^[A-Z][A-Za-z0-9_']*$")
MAXSITES = 4


def mutate(text, seed):
    lines = text.split("\n")
    begin = next(i for i, l in enumerate(lines) if re.match(r"^begin\b", l))
    rnd = random.Random(seed)
    edits, used = [], set()
    # strip
    cand = []
    for i in range(begin + 1, len(lines)):
        m = BYLINE.match(lines[i])
        if m and any(PRIVREF.match(r.strip()) for r in m.group(5).split(",")):
            cand.append(i)
    for i in sorted(rnd.sample(cand, min(MAXSITES, len(cand)))):
        m = BYLINE.match(lines[i])
        keep = [r.strip() for r in m.group(5).split(",") if not PRIVREF.match(r.strip())]
        head = lines[i][:m.start(5) - 4]
        lines[i] = head + (" by " + ", ".join(keep) if keep else "") + ";"
        used.add(i)
        edits.append("strip@%d" % (i + 1))
    # rename: label definitions outside `by` lists and comments
    cand = []
    for i in range(begin + 1, len(lines)):
        if i in used:
            continue
        code = lines[i].split("::")[0]
        cut = code.find(" by ")
        part = code if cut < 0 else code[:cut]
        for m in LABDEF.finditer(part):
            pri = 0 if "such that" in lines[i - 1] + part else 1
            cand.append((pri, i, m.start(1), m.group(1)))
    cand.sort()
    pick = [c for c in cand if c[0] == 0][:2]
    rest = [c for c in cand if c not in pick]
    pick += rnd.sample(rest, min(MAXSITES - len(pick), len(rest)))
    k = 0
    for pri, i, col, lab in sorted(pick, key=lambda c: (c[1], -c[2])):
        k += 1
        lines[i] = lines[i][:col] + "Zr%d" % k + lines[i][col + len(lab):]
        used.add(i)
        edits.append("rename@%d" % (i + 1))
    # addlab
    cand = []
    for i in range(begin + 1, len(lines)):
        if i in used:
            continue
        m = BYLINE.match(lines[i])
        if m and not m.group(3) and m.group(2) in (None, "then ") and lines[i - 1].rstrip().endswith(";"):
            cand.append(i)
    k = 0
    for i in sorted(rnd.sample(cand, min(MAXSITES, len(cand)))):
        k += 1
        m = BYLINE.match(lines[i])
        lines[i] = lines[i][:m.start(4)] + "Zl%d: " % k + lines[i][m.start(4):]
        edits.append("addlab@%d" % (i + 1))
    return "\n".join(lines), edits


def main():
    src, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    bases = sorted(f[3:-4] for f in os.listdir(src) if f.startswith("tr_") and f.endswith(".miz"))
    for b in bases:
        with open(os.path.join(src, "tr_%s.miz" % b), encoding="latin-1") as fh:
            text = fh.read()
        new, edits = mutate(text, "lb_" + b)
        n = "lb_" + b
        with open(os.path.join(out, n + ".miz"), "w", encoding="latin-1") as fh:
            fh.write(new)
        for f in os.listdir(src):
            pre = "tr_%s." % b
            if f.startswith(pre) and "." not in f[len(pre):] and not f.endswith(".miz"):
                shutil.copyfile(os.path.join(src, f), os.path.join(out, n + f[len(pre) - 1:]))
        print("%s\t%s\t%s" % (n, b, " ".join(edits)))


if __name__ == "__main__":
    main()
