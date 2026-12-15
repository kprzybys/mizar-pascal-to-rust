#!/usr/bin/env python3
"""Case list of the review-tool goldens (relprem, chkrprem, relinfer, reliters,
trivdemo): step R1.0 of docs/PORTING_HISTORY.md; interface tests/review/INTERFACE.md.

Usage: gen_cases.py SET > cases.jsonl
  opts     the option matrix (CONFIGS) on OPTS_ARTS (10 small inputs)
  mutants  -q on every mutant of work/rev_inputs (mutants.tsv) not in OPTS_ARTS,
           and on the chk_inputs parser/analyzer mutants CHK_MUTANTS
  edge     start-up edge cases (no argument, bad names, missing files,
           MIZFILES unset/empty, read-only directory, ...) on EDGE_ART
  sample   -q on the 150 articles of tests/harness/chk_sample_checker.txt
           (minus tests/review/sample_excluded.txt)
  golden   opts + mutants + edge + sample (work/rev_golden_opts)
  full     -q on tests/review/rev_full_list.txt (work/rev_golden_full)
  fast     the tracked quick subset (tests/review/expected): FAST_CONFIGS on
           FAST_ARTS, FAST_MUTANTS with -q, the edge cases
Case format: see tests/review/runner.py.
"""
import json
import os
import sys

TOOLS = ["relprem", "chkrprem", "relinfer", "reliters", "trivdemo"]
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
D = os.path.join(REPO, "tests/review")

# name -> argv after the tool name; "ART" is replaced by the article name
CONFIGS = {
    "none": ["ART"],
    "q": ["-q", "ART"],
    "s": ["-s", "ART"],
    "l": ["-l", "ART"],
    "p": ["-p", "ART"],
    "a": ["-a", "ART"],
    "c": ["-c", "ART"],
    "qs": ["-qs", "ART"],
    "ql": ["-ql", "ART"],
    "qp": ["-qp", "ART"],
    "qa": ["-qa", "ART"],
    "qc": ["-qc", "ART"],
    "pac": ["-pac", "ART"],
    "q_s_l": ["-q", "-s", "-l", "ART"],
    "qu": ["-qu", "ART"],
    "qx": ["-qx", "ART"],
    "qz": ["-qz", "ART"],          # unknown letter after q
    "zq": ["-zq", "ART"],          # unknown letter first: GetOptions breaks, q not read
    "after": ["ART", "-q"],        # option after the name
    "ext": ["-q", "ART.miz"],      # explicit extension
    "env2": ["-q", "ART", "ART"],  # second name = environment name
}
FAST_CONFIGS = ["none", "q", "s", "p", "qa", "c", "zq", "env2"]

# 10 small inputs for the option matrix: redundancy mutants (non-empty .err
# for every tool), clean truncated articles, a parser-error and an
# analyzer-error mutant, one small MML article
OPTS_ARTS = [("rev", "rv_axioms"), ("rev", "rv_complsp1"), ("rev", "rv_domain_1"), ("rev", "rv_normsp_0"),
             ("rev", "rv_xboole_1"), ("rev", "tr_relset_1"), ("rev", "tr_lukasi_1"),
             ("rev", "pe_domain_1"), ("rev", "ae_xboole_1"), ("chk", "sheffer2")]
FAST_ARTS = [("rev", "rv_axioms"), ("rev", "pe_domain_1")]
FAST_MUTANTS = ["rv_complsp1", "rv_normsp_0", "rv_xboole_1", "rv_relat_2", "ae_complsp1", "pe_procal_1",
                "tr_complsp1"]
# parser (mut_*) and program (prg_*) mutants of the chk_golden_err inputs:
# whole MML articles with errors, small bases
CHK_MUTANTS = ["mut_009_lattices", "mut_011_pre_topc", "mut_032_robbins5", "mut_056_struct_0",
               "mut_065_tarski", "mut_070_real_1", "mut_071_sysrel", "mut_176_procal_1",
               "prg_010_tsep_2", "prg_022_supinf_1"]
EDGE_ART = "xboole_0"   # from work/chk_inputs; relinfer reports on it
ENV_EXTS = ["dct", "frm", "prf", "atr", "cho", "dfs", "dfe", "dfx", "ecl", "eid", "eno", "epr", "erd", "ere",
            "sgl", "vcl", "eth", "esh"]


def case(st, tool, name, src, art, argv, setup=()):
    steps = list(setup) + [{"argv": [tool] + [a.replace("ART", art) for a in argv]}]
    return {"set": st, "tool": tool, "name": name, "art": art, "src": src, "steps": steps}


def opts(arts, configs):
    for src, art in arts:
        for cfg in configs:
            for t in TOOLS:
                yield case("opts", t, "%s.%s" % (art, cfg), src, art, CONFIGS[cfg])


def read_list(p):
    if not os.path.exists(p):
        return []
    return [l.split()[0] for l in open(p) if l.strip() and not l.startswith("#")]


def mutants():
    inp = os.environ.get("REV_INPUTS", os.path.join(REPO, "work/rev_inputs"))
    skip = {a for s, a in OPTS_ARTS}
    for a in read_list(os.path.join(inp, "mutants.tsv")):
        if a in skip:
            continue
        for t in TOOLS:
            yield case("mutants", t, a + ".q", "rev", a, ["-q", "ART"])
    for a in CHK_MUTANTS:
        for t in TOOLS:
            yield case("mutants", t, a + ".q", "chk", a, ["-q", "ART"])


def edge():
    a = EDGE_ART
    for t in TOOLS:
        def E(n, argv, setup=()):
            return case("edge", t, "edge." + n, "chk", a, argv, setup)
        yield E("noarg", [])
        yield E("onlyopt", ["-q"])
        yield E("badname", ["-q", "a-b"])
        yield E("badname_dot", ["-q", "x.y.z"])
        yield E("missing_art", ["-q", "nosuch"])
        yield E("upper", ["-q", a.upper()])
        yield E("empty_miz", ["-q", "ART"], [{"sh": ": > %s.miz" % a}])
        yield E("mizfiles_unset", ["-q", "ART"], [{"unset": ["MIZFILES"]}])
        yield E("mizfiles_empty", ["-q", "ART"], [{"setenv": {"MIZFILES": ""}}])
        yield E("mizfiles_bad", ["-q", "ART"], [{"setenv": {"MIZFILES": "$CASE/nosuchdir"}}])
        yield E("readonly_dir", ["-q", "ART"], [{"sh": "chmod 555 ."}])
        yield E("stale_err", ["-q", "ART"], [{"sh": "printf '1 1 4\\n' > %s.err" % a}])
        yield E("errdir", ["-q", "ART"], [{"sh": "mkdir %s.err" % a}])
        yield E("subdir", ["-q", "sub/ART"], [{"sh": "mkdir sub && mv %s.* sub/" % a}])
        yield E("env_other", ["-q", "ART", "envx"],
                [{"sh": "for f in %s.*; do [ \"$f\" = %s.miz ] || mv \"$f\" envx.${f##*.}; done" % (a, a)}])
        yield E("noenv", ["-q", "ART"], [{"sh": "for f in %s.*; do [ \"$f\" = %s.miz ] || rm \"$f\"; done"
                                           % (a, a)}])
        for e in ENV_EXTS:
            yield E("no_" + e, ["-q", "ART"], [{"sh": "rm -f %s.%s" % (a, e)}])


def sample():
    excl = set(read_list(os.path.join(D, "sample_excluded.txt")))
    for a in read_list(os.path.join(REPO, "tests/harness/chk_sample_checker.txt")):
        if a in excl:
            continue
        for t in TOOLS:
            yield case("sample", t, a + ".q", "chk", a, ["-q", "ART"])


def full():
    for a in read_list(os.path.join(D, "rev_full_list.txt")):
        for t in TOOLS:
            yield case("full", t, a + ".q", "chk", a, ["-q", "ART"])


def fast():
    yield from opts(FAST_ARTS, FAST_CONFIGS)
    for a in FAST_MUTANTS:
        for t in TOOLS:
            yield case("mutants", t, a + ".q", "rev", a, ["-q", "ART"])
    yield from edge()


def main():
    s = sys.argv[1]
    gens = {"opts": lambda: opts(OPTS_ARTS, CONFIGS), "mutants": mutants, "edge": edge,
            "sample": sample, "full": full, "fast": fast,
            "golden": lambda: (x for g in (opts(OPTS_ARTS, CONFIGS), mutants(), edge(), sample()) for x in g)}
    for c in gens[s]():
        print(json.dumps(c))


if __name__ == "__main__":
    main()
