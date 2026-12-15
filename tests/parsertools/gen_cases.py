#!/usr/bin/env python3
"""Case list of the parser-tool goldens (absedt, chklab, inacc, refrem,
renthlab, dellink, unhereby): step R3.0 of docs/PORTING_HISTORY.md; interface
tests/parsertools/INTERFACE.md. Runner: tests/review/runner.py (src "pt" =
work/pt_inputs of tests/parsertools/prepare_inputs.sh, "chk" = work/chk_inputs).

Usage: gen_cases.py SET > cases.jsonl
  opts     the option matrix (CONFIGS) on OPTS_ARTS
  mutants  every input of work/pt_inputs (mutants.tsv) with no option;
           refrem with the relprem (.rpe) and the chkrprem (.cpe) .err as
           <art>.$er; renthlab without and with an auxlabs.doc
  edge     start-up edge cases on EDGE_ART (and the refrem .$er cases)
  sample   no option on the 150 articles of tests/harness/chk_sample_checker.txt
           (refrem: not run, it needs a .$er)
  golden   opts + mutants + edge + sample (work/pt_golden)
  fast     the tracked quick subset (tests/parsertools/expected)
Every case records the sha256 of <art>.miz after the run ("arthash").
"""
import json
import os
import sys

TOOLS = ["absedt", "chklab", "inacc", "refrem", "renthlab", "dellink", "unhereby"]
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

CONFIGS = {
    "none": ["ART"],
    "q": ["-q", "ART"],
    "s": ["-s", "ART"],
    "l": ["-l", "ART"],
    "x": ["-x", "ART"],
    "qs": ["-qs", "ART"],
    "pac": ["-pac", "ART"],
    "zq": ["-zq", "ART"],
    "after": ["ART", "-q"],
    "ext": ["ART.miz"],
    "env2": ["ART", "ART"],
}
FAST_CONFIGS = ["none", "q", "s", "zq", "env2"]
OPTS_ARTS = [("pt", "lb_xboole_1"), ("pt", "rv_complsp1"), ("pt", "pe_domain_1"), ("pt", "ae_xboole_1"),
             ("pt", "tr_relat_2"), ("pt", "lb_projpl_1"), ("chk", "sheffer2")]
FAST_ARTS = [("pt", "lb_xboole_1"), ("pt", "pe_domain_1")]
FAST_MUTANTS = ["lb_complsp1", "lb_relat_2", "rv_normsp_0", "tr_projpl_1", "ae_complsp1", "pe_procal_1",
                "lb_metric_2"]
EDGE_ART = "xboole_0"
AUX = {"sh": "printf '7\\n' > auxlabs.doc"}


def er(art, ext):
    return {"sh": "cp %s.%s '%s.$er'" % (art, ext, art)}


def case(st, tool, name, src, art, argv, setup=()):
    steps = list(setup) + [{"argv": [tool] + [a.replace("ART", art) for a in argv]}]
    return {"set": st, "tool": tool, "name": name, "art": art, "src": src, "steps": steps, "arthash": True}


def variants(st, t, src, art, cfg, argv):
    """The cases of one tool, input and configuration."""
    n = "%s.%s" % (art, cfg)
    if t == "refrem":
        if src == "pt":
            yield case(st, t, n + ".rpe", src, art, argv, [er(art, "rpe")])
            yield case(st, t, n + ".cpe", src, art, argv, [er(art, "cpe")])
    elif t == "renthlab":
        yield case(st, t, n, src, art, argv)
        yield case(st, t, n + ".aux", src, art, argv, [AUX])
    else:
        yield case(st, t, n, src, art, argv)


def opts(arts, configs):
    for src, art in arts:
        for cfg in configs:
            for t in TOOLS:
                yield from variants("opts", t, src, art, cfg, CONFIGS[cfg])


def read_list(p):
    if not os.path.exists(p):
        return []
    return [l.split()[0] for l in open(p) if l.strip() and not l.startswith("#")]


def mutants(only=None):
    inp = os.environ.get("PT_INPUTS", os.path.join(REPO, "work/pt_inputs"))
    skip = {a for s, a in OPTS_ARTS}
    arts = only if only is not None else [a for a in read_list(os.path.join(inp, "mutants.tsv")) if a not in skip]
    for a in arts:
        for t in TOOLS:
            yield from variants("mutants", t, "pt", a, "none", ["ART"])


def edge():
    a = EDGE_ART
    for t in TOOLS:
        def E(n, argv, setup=()):
            if t == "refrem" and not any("$er" in s.get("sh", "") for s in setup):
                setup = [er_chk()] + list(setup)
            return case("edge", t, "edge." + n, "chk", a, argv, setup)

        def er_chk():
            return {"sh": "printf '1 1 602\\n' > '%s.$er'" % a}
        yield case("edge", t, "edge.noarg", "chk", a, [])
        yield case("edge", t, "edge.onlyopt", "chk", a, ["-q"])
        yield E("badname", ["-q", "a-b"])
        yield E("missing_art", ["-q", "nosuch"])
        yield E("upper", ["-q", a.upper()])
        yield E("empty_miz", ["-q", "ART"], [{"sh": ": > %s.miz" % a}])
        yield E("mizfiles_unset", ["-q", "ART"], [{"unset": ["MIZFILES"]}])
        yield E("readonly_dir", ["-q", "ART"], [{"sh": "chmod 555 ."}])
        yield E("stale_err", ["-q", "ART"], [{"sh": "printf '1 1 4\\n' > %s.err" % a}])
        yield E("stale_edt", ["-q", "ART"], [{"sh": "printf 'd1 1 1 2\\n' > %s.edt" % a}])
        yield E("errdir", ["-q", "ART"], [{"sh": "mkdir %s.err" % a}])
        yield E("subdir", ["-q", "sub/ART"], [{"sh": "mkdir sub && mv %s.* sub/" % a}])
        yield E("env_other", ["-q", "ART", "envx"],
                [{"sh": "for f in %s.*; do case $f in *.miz|*.\\$er) ;; *) mv \"$f\" envx.${f##*.};; esac; done"
                  % a}])
        yield E("no_dct", ["-q", "ART"], [{"sh": "rm -f %s.dct" % a}])
        yield E("no_prf", ["-q", "ART"], [{"sh": "rm -f %s.prf" % a}])
        if t == "renthlab":
            yield E("aux_bad", ["-q", "ART"], [{"sh": "printf 'xyz\\n' > auxlabs.doc"}])
            yield E("aux_dir", ["-q", "ART"], [{"sh": "mkdir auxlabs.doc"}])
        if t == "refrem":
            yield E("er_missing", ["-q", "ART"], [{"sh": "true"}, {"sh": "rm -f '%s.$er'" % a}])
            yield E("er_empty", ["-q", "ART"], [{"sh": ": > '%s.$er'" % a}])
            yield E("er_wrongcode", ["-q", "ART"], [{"sh": "printf '20 30 603\\n' > '%s.$er'" % a}])
            yield E("er_garbage", ["-q", "ART"], [{"sh": "printf 'x y z\\n' > '%s.$er'" % a}])
    # refrem on mutants: wrong codes at by positions, unused errors
    for art in ("rv_complsp1", "lb_xboole_1"):
        yield case("edge", "refrem", "edge.%s.swap" % art, "pt", art, ["-q", "ART"],
                   [{"sh": "sed 's/ 602$/ 6XX/;s/ 603$/ 602/;s/ 6XX$/ 603/' %s.rpe > '%s.$er'" % (art, art)}])
        yield case("edge", "refrem", "edge.%s.extra" % art, "pt", art, ["-q", "ART"],
                   [{"sh": "{ cat %s.rpe; printf '99999 1 602\\n'; } > '%s.$er'" % (art, art)}])


def sample():
    excl = set(read_list(os.path.join(REPO, "tests/review/sample_excluded.txt")))
    for a in read_list(os.path.join(REPO, "tests/harness/chk_sample_checker.txt")):
        if a in excl:
            continue
        for t in TOOLS:
            yield from variants("sample", t, "chk", a, "none", ["ART"])


def fast():
    yield from opts(FAST_ARTS, FAST_CONFIGS)
    yield from mutants(FAST_MUTANTS)
    yield from edge()


def main():
    s = sys.argv[1]
    gens = {"opts": lambda: opts(OPTS_ARTS, CONFIGS), "mutants": mutants, "edge": edge,
            "sample": sample, "fast": fast,
            "golden": lambda: (x for g in (opts(OPTS_ARTS, CONFIGS), mutants(), edge(), sample()) for x in g)}
    for c in gens[s]():
        print(json.dumps(c))


if __name__ == "__main__":
    main()
