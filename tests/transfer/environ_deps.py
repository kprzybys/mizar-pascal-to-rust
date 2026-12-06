#!/usr/bin/env python3
"""Prints, for every article of LISTFILE (one name per line, in order),
one line "article dep1 dep2 ..." where the deps are the articles of
LISTFILE named in its environ (every directive except vocabularies) and
listed before it.  Every article also depends on the first article of
the list (hidden: makeenv always loads it).
Usage: environ_deps.py LISTFILE MMLDIR"""
import re
import sys

lst = [l.strip() for l in open(sys.argv[1]) if l.strip()]
pos = {a: i for i, a in enumerate(lst)}
for i, a in enumerate(lst):
    text = open(f"{sys.argv[2]}/{a}.miz", encoding="latin-1").read()
    text = re.sub(r"::.*", "", text)
    m = re.search(r"\benviron\b(.*?)\bbegin\b", text, re.S | re.I)
    deps = set()
    for part in (m.group(1) if m else "").split(";"):
        words = re.findall(r"[A-Za-z0-9_]+", part)
        if not words or words[0].lower() == "vocabularies":
            continue
        for w in words[1:]:
            w = w.lower()
            if w in pos and pos[w] < i:
                deps.add(w)
            elif w in pos and w != a:
                print(f"environ_deps: {a} names later article {w}",
                      file=sys.stderr)
    if i > 0:
        deps.add(lst[0])
    print(a, *sorted(deps, key=pos.get))
