#!/usr/bin/env python3
"""Redundancy / error mutants for the review tools (relprem, chkrprem, relinfer,
reliters, trivdemo): step R1.0 of docs/PORTING_HISTORY.md.

Usage: gen_mutants.py SRC OUT [N]
  SRC  directory with the prepared MML articles (<a>.miz, e.g. work/chk_inputs)
  OUT  directory for the mutant articles (<name>.miz only; their environment is
       made afterwards by makeenv, see tests/review/prepare_inputs.sh)
  N    number of base articles (default 30)
Also needs MIZFILES (mml.lar) and the verifier times work/verifier_golden/results.tsv
(VTIMES, default <repo>/work/verifier_golden/results.tsv) to pick small articles.

Deterministic (no randomness beyond a fixed seed per article).  Every base
article is first truncated: the environ and the body up to the first top-level
item (a column-0 theorem/definition/registration/notation/reserve/scheme/begin
line) after TRUNC body lines, so the tools run in seconds.  Per base <b>:
  tr_<b>   the truncated article, unchanged (clean input)
  rv_<b>   redundancy mutant: an extra library reference appended to `by`
           lists or added to a step without justification (-> 602), `then` /
           `hence` added to steps that do not need the previous one (-> 603),
           a one-step `by` wrapped in `proof thus thesis by ...; end;` (-> 607)
  pe_<b>   (every 3rd base) parser error: the `;` of one statement removed
  ae_<b>   (every 3rd base, other ones) analyzer error: a statement with an
           undeclared identifier inserted, and one reference replaced by an
           unknown private label
Prints one line per mutant: name, base, list of edits (line numbers of the
mutant file).
"""
import os
import random
import re
import sys

TRUNC = 160          # body lines kept at least (then cut at the next top-level item)
MAXSITES = 4         # sites per operation and mutant
TOPLEVEL = re.compile(r"^(theorem|definition|registration|registrations|notation|reserve|scheme|begin)\b")
LIBREF = re.compile(r"\b([A-Z][A-Z0-9_]*):(def )?(\d+)\b")
# a one-line statement with a `by` justification; group 1 indentation, 2 the
# linking keyword, 3 the label, 4 the formula, 5 the references
BYLINE = re.compile(r"^(\s*)(then |hence |thus )?([A-Z][A-Za-z0-9_']*: ?)?(.+?) by ([A-Za-z0-9_' :,]+);\s*$")
# one step of an iterative equality on a line of its own: indentation, term,
# references, final `;`
ITERSTEP = re.compile(r"^(\s*)\.= ?(.+?)( by [A-Za-z0-9_' :,]+)?(;)?\s*$")
# a one-line statement with no justification
PLAIN = re.compile(r"^(\s*)(then |hence |thus )?([A-Z][A-Za-z0-9_']*: ?)?([^;]+);\s*$")
BADWORDS = re.compile(r"\b(consider|take|set|reconsider|per|cases|case|suppose|assume|let|given|"
                      r"defpred|deffunc|such|that|proof|now|end|from|being|ex|for|holds|st|"
                      r"hereby|thesis|scheme|provided|func|pred|mode|attr|cluster|coherence|"
                      r"existence|uniqueness|correctness|compatibility|consistency|reducibility|"
                      r"projectivity|involutiveness|idempotence|commutativity|symmetry|"
                      r"asymmetry|reflexivity|irreflexivity|connectedness|sethood|equals|means|"
                      r"is|are|redefine|synonym|antonym|of|definition|theorem|registration)\b")
def bad_formula(f):
    return bool(BADWORDS.search(f)) or ".=" in f or " by " in f or f.lstrip().startswith(("&", "or"))


NOLINK_PREV = re.compile(r"^\s*(end|let|set|deffunc|defpred|per|case|suppose|take|reconsider|"
                         r"given|now|hereby|proof|definition|theorem|reserve|registration|begin)\b")


def stmt_start(lines, i):
    """Line i starts a new statement: the previous non-blank line ends with ';'."""
    j = i - 1
    while j >= 0 and not lines[j].strip():
        j -= 1
    return j >= 0 and lines[j].rstrip().endswith(";"), j


def plain_prev(lines, j):
    """Line j is a whole one-line plain proposition (linkable by `then`)."""
    ok, _ = stmt_start(lines, j)
    if not ok:
        return False
    m = BYLINE.match(lines[j]) or PLAIN.match(lines[j])
    return bool(m) and not bad_formula(m.group(4)) and not NOLINK_PREV.match(lines[j])


def in_proof(lines, i):
    """Crude: line i is indented, or a label at column 0 (labels inside proofs)."""
    l = lines[i]
    return l.startswith(" ") or re.match(r"^[A-Z][A-Za-z0-9_']*:", l) is not None


def truncate(text):
    lines = text.split("\n")
    try:
        b = next(i for i, l in enumerate(lines) if re.match(r"^begin\b", l))
    except StopIteration:
        return None
    for i in range(b + TRUNC, len(lines)):
        if TOPLEVEL.match(lines[i]):
            return "\n".join(lines[:i]).rstrip() + "\n", b
    return text, b


def libref_pool(text, body_from):
    # only references to articles of the `theorems` directive (comments may
    # mention others)
    m = re.search(r"\btheorems\b([^;]*);", text[:body_from])
    arts = set(m.group(1).replace(",", " ").split()) if m else set()
    refs = []
    seen = set()
    for m in LIBREF.finditer(text[body_from:]):
        r = m.group(0)
        if r not in seen and m.group(1) in arts:
            seen.add(r)
            refs.append(r)
    return refs


def mutate_redundant(lines, begin, rnd, pool):
    used = set()
    edits = []

    def free(i):
        return not ({i - 1, i, i + 1} & used)

    cand_by, cand_plain = [], []
    for i in range(begin + 1, len(lines)):
        ok, _ = stmt_start(lines, i)
        if not ok or not in_proof(lines, i):
            continue
        m = BYLINE.match(lines[i])
        if m and not bad_formula(m.group(4)):
            cand_by.append(i)
            continue
        m = PLAIN.match(lines[i])
        if m and not bad_formula(m.group(4)) and " by " not in lines[i]:
            cand_plain.append(i)
    rnd.shuffle(cand_by)
    rnd.shuffle(cand_plain)
    new = {}
    # (a) extra library reference
    n = 0
    for i in cand_by + cand_plain:
        if n >= MAXSITES or not free(i) or not pool:
            continue
        l = lines[i]
        m = BYLINE.match(l)
        have = m.group(5) if m else ""
        extra = [r for r in pool if r not in have]
        if not extra:
            continue
        r = extra[rnd.randrange(len(extra))]
        # the extra reference goes on a line of its own (lines over 80
        # characters are a scanner error)
        ind = " " * (len(l) - len(l.lstrip()) + 4)
        if m:
            new[i] = l.rstrip()[:-1].rstrip() + ",\n" + ind + r + ";"
        else:
            new[i] = l.rstrip()[:-1].rstrip() + "\n" + ind + "by " + r + ";"
        used.add(i)
        edits.append(("extra", i))
        n += 1
    # (b) superfluous then / hence
    n = 0
    for i in cand_by + cand_plain:
        if n >= MAXSITES or not free(i):
            continue
        l = lines[i]
        m = BYLINE.match(l) or PLAIN.match(l)
        if m.group(2):
            continue
        _, j = stmt_start(lines, i)
        if not plain_prev(lines, j) or not in_proof(lines, j) or (j - 1) in used or j in used:
            continue
        ind, lab, rest = m.group(1), m.group(3) or "", l[m.end(3) if m.group(3) else m.end(1):]
        if rest.startswith("thus "):
            continue
        new[i] = ind + "then " + lab + rest
        used.add(i)
        edits.append(("then", i))
        n += 1
    n = 0
    for i in cand_by:
        if n >= MAXSITES or not free(i):
            continue
        m = BYLINE.match(lines[i])
        if m.group(2) != "thus ":
            continue
        _, j = stmt_start(lines, i)
        if not plain_prev(lines, j) or not in_proof(lines, j) or j in used:
            continue
        new[i] = lines[i].replace("thus ", "hence ", 1)
        used.add(i)
        edits.append(("hence", i))
        n += 1
    # (c) one-step `by` wrapped in a proof
    n = 0
    for i in cand_by:
        if n >= MAXSITES or not free(i):
            continue
        m = BYLINE.match(lines[i])
        if m.group(2) in ("then ", "hence "):
            continue
        k = i + 1
        while k < len(lines) and not lines[k].strip():
            k += 1
        if k < len(lines) and lines[k].lstrip().startswith(".="):
            continue
        ind = m.group(1) or "  "
        head = lines[i][:m.start(5)].rstrip()
        assert head.endswith(" by")
        head = head[:-3]
        new[i] = (head + "\n" + ind + "proof\n" + ind + "  thus thesis by " + m.group(5).strip()
                  + ";\n" + ind + "end;")
        used.add(i)
        edits.append(("wrap", i))
        n += 1
    # (d) a repeated term in an iterative equality: `.= T by R` followed by
    # `.= T` (the merged step is accepted -> 746)
    n = 0
    for i in range(begin + 1, len(lines)):
        if n >= MAXSITES or not free(i):
            continue
        m = ITERSTEP.match(lines[i])
        if not m or ".=" in m.group(2) or " by " in m.group(2):
            continue
        k = i + 1
        while k < len(lines) and not lines[k].strip():
            k += 1
        last = bool(m.group(4))
        if not last and not (k < len(lines) and lines[k].lstrip().startswith(".=")):
            continue
        if rnd.random() < 0.5:
            continue
        ind = m.group(1)
        head = lines[i].rstrip()
        if last:
            head = head[:-1].rstrip()
        new[i] = head + "\n" + ind + ".= " + m.group(2).strip() + (";" if last else "")
        used.add(i)
        edits.append(("iter", i))
        n += 1
    return new, edits


def mutate_parse_error(lines, begin, rnd):
    cand = [i for i in range(begin + 1, len(lines)) if BYLINE.match(lines[i]) and in_proof(lines, i)]
    if not cand:
        return {}, []
    i = cand[rnd.randrange(len(cand))]
    return {i: lines[i].rstrip()[:-1]}, [("nosemicolon", i)]


def mutate_analyzer_error(lines, begin, rnd):
    cand = []
    for i in range(begin + 1, len(lines)):
        ok, _ = stmt_start(lines, i)
        m = BYLINE.match(lines[i])
        if ok and m and in_proof(lines, i) and not m.group(2) and lines[i].startswith(" "):
            cand.append(i)
    if len(cand) < 2:
        return {}, []
    a, b = sorted(rnd.sample(cand, 2))
    new, edits = {}, []
    ind = BYLINE.match(lines[a]).group(1)
    new[a] = ind + "qqzz1 = qqzz1;\n" + lines[a]
    edits.append(("undeclared", a))
    m = BYLINE.match(lines[b])
    refs = [r.strip() for r in m.group(5).split(",")]
    refs[0] = "Zq99"
    new[b] = lines[b][:m.start(5)] + ", ".join(refs) + ";"
    edits.append(("unknownlabel", b))
    return new, edits


def apply(lines, new):
    out = []
    shift = 0
    pos = {}
    for i, l in enumerate(lines):
        pos[i] = len(out) + 1
        out.extend((new.get(i, l)).split("\n"))
    return "\n".join(out), pos


def main():
    src, out = sys.argv[1:3]
    nbase = int(sys.argv[3]) if len(sys.argv) > 3 else 30
    repo = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    vt = os.environ.get("VTIMES", os.path.join(repo, "work/verifier_golden/results.tsv"))
    mml = [l.strip().lower() for l in open(os.path.join(os.environ["MIZFILES"], "mml.lar")) if l.strip()]
    times = {}
    for l in open(vt):
        f = l.split("\t")
        times[f[0]] = float(f[4])
    # small articles with enough `by` steps, smallest verifier time first
    bases = []
    for a in sorted((a for a in mml if a in times), key=lambda a: (times[a], a)):
        if times[a] < 0.2:
            continue
        p = os.path.join(src, a + ".miz")
        if not os.path.exists(p):
            continue
        text = open(p, encoding="latin-1").read()
        t = truncate(text)
        if not t:
            continue
        tt, b = t
        lines = tt.split("\n")
        nby = sum(1 for l in lines[b:] if BYLINE.match(l))
        if nby < 25 or len(lines) - b > 600:
            continue
        bases.append(a)
        if len(bases) >= nbase:
            break
    os.makedirs(out, exist_ok=True)
    for k, a in enumerate(bases):
        text = open(os.path.join(src, a + ".miz"), encoding="latin-1").read()
        tt, b = truncate(text)
        lines = tt.split("\n")
        rnd = random.Random("rev-" + a)
        pool = libref_pool(text, text.index("\nbegin"))
        muts = [("tr", {}, [])]
        muts.append(("rv",) + mutate_redundant(lines, b, rnd, pool))
        if k % 3 == 0:
            muts.append(("pe",) + mutate_parse_error(lines, b, rnd))
        elif k % 3 == 1:
            muts.append(("ae",) + mutate_analyzer_error(lines, b, rnd))
        for kind, new, edits in muts:
            if kind != "tr" and not edits:
                continue
            name = "%s_%s" % (kind, a)
            body, pos = apply(lines, new)
            with open(os.path.join(out, name + ".miz"), "w", encoding="latin-1") as fh:
                fh.write(body)
            print("%s\t%s\t%s" % (name, a, " ".join("%s@%d" % (e, pos[i]) for e, i in edits)))


if __name__ == "__main__":
    main()
