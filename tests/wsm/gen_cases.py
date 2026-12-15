#!/usr/bin/env python3
"""Case list of the XML-processor goldens (wsmparser, msmprocessor,
esmprocessor): step R5.0 of docs/PORTING_HISTORY.md; interface tests/wsm/INTERFACE.md.
Runner: tests/review/runner.py (src "parse" = work/parse_inputs: the MML
articles and the mut_* parse_golden error mutants of tests/parser/run_mml.sh).

Usage: gen_cases.py SET > cases.jsonl
  chain    every MML article of work/parse_inputs: one case "chain" per
           article: makeenv, verifier -p, wsmparser, msmprocessor,
           esmprocessor (all with -q)
  mutants  the same chain on the mut_* mutants (syntax errors: wsmparser
           prints the .wsm after them; MSM errors)
  opts     the option matrix (CONFIGS) per tool on OPTS_ARTS (setup by the
           chain's first steps)
  edge     start-up and file edge cases per tool on EDGE_ART
  golden   chain + mutants + opts + edge (work/wsm_golden)
  fast     the tracked quick subset (tests/wsm/expected): opts on
           FAST_ARTS with FAST_CONFIGS, FAST_CHAIN, edge
Every case records the sha256 of <art>.miz after the run ("arthash").
"""
import json
import os
import sys

TOOLS = ["wsmparser", "msmprocessor", "esmprocessor"]
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
KEEP_FULL = [".err"]
KEEP_FAST = [".err", ".wsm", ".msm"]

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
# small MML articles, mutants with parser errors (070, 065) and with MSM
# errors (269: wsmparser fails too; 192: only the MSM pass fails)
OPTS_ARTS = ["xboole_0", "struct_0", "mut_070_real_1", "mut_065_tarski", "mut_269_normsp_0", "mut_192_autgroup"]
FAST_ARTS = ["xboole_0", "mut_070_real_1", "mut_192_autgroup"]
FAST_CHAIN = ["tarski", "xboole_0", "boole", "struct_0", "mut_065_tarski", "mut_179_tarski", "mut_201_boole",
              "mut_056_struct_0", "mut_269_normsp_0"]
EDGE_ART = "xboole_0"


def tool_step(t, argv):
    return {"argv": [t] + argv}


def setup_for(t, art):
    """The steps that give tool t its inputs: makeenv, verifier -p (.frx,
    .wsx), and for esmprocessor msmprocessor (.msm)."""
    s = [tool_step("makeenv", [art]), tool_step("verifier", ["-q", "-p", art])]
    if t == "esmprocessor":
        s.append(tool_step("msmprocessor", ["-q", art]))
    return s


def case(st, tool, name, art, steps, keep):
    return {"set": st, "tool": tool, "name": name, "art": art, "src": "parse", "steps": steps, "arthash": True,
            "keep": keep}


def chain_case(st, art, keep):
    steps = [tool_step("makeenv", [art]), tool_step("verifier", ["-q", "-p", art])]
    steps += [tool_step(t, ["-q", art]) for t in TOOLS]
    return case(st, "chain", art, art, steps, keep)


def arts(mut):
    d = os.environ.get("PARSE_INPUTS", os.path.join(REPO, "work/parse_inputs"))
    if not os.path.isdir(d):
        return []
    return sorted(f[:-4] for f in os.listdir(d) if f.endswith(".miz") and f.startswith("mut_") == mut)


def chain():
    for a in arts(False):
        yield chain_case("chain", a, KEEP_FULL)


def mutants():
    for a in arts(True):
        yield chain_case("mutants", a, KEEP_FULL)


def opts(arts_, configs, keep):
    for a in arts_:
        for cfg in configs:
            for t in TOOLS:
                argv = [x.replace("ART", a) for x in CONFIGS[cfg]]
                yield case("opts", t, "%s.%s" % (a, cfg), a, setup_for(t, a) + [tool_step(t, argv)], keep)


def edge(keep):
    a = EDGE_ART

    def sh(c):
        return {"sh": c.replace("ART", a)}

    for t in TOOLS:
        base = setup_for(t, a)

        def E(n, argv, setup=(), prep=True):
            steps = (base if prep else []) + list(setup) + [tool_step(t, [x.replace("ART", a) for x in argv])]
            return case("edge", t, "edge." + n, a, steps, keep)

        yield E("noarg", [], prep=False)
        yield E("onlyopt", ["-q"], prep=False)
        yield E("emptyarg", [""], prep=False)
        yield E("emptyarg2", ["ART", ""])
        yield E("badname", ["-q", "a-b"])
        yield E("missing_art", ["-q", "nosuch"])
        yield E("upper", ["-q", a.upper()])
        yield E("mizfiles_unset", ["-q", "ART"], [{"unset": ["MIZFILES"]}])
        yield E("readonly_dir", ["-q", "ART"], [sh("chmod 555 .")])
        yield E("stale_err", ["-q", "ART"], [sh("printf '1 1 4\\n' > ART.err")])
        yield E("errdir", ["-q", "ART"], [sh("rm -f ART.err; mkdir ART.err")])
        yield E("subdir", ["-q", "sub/ART"], [sh("mkdir sub && mv ART.* sub/")])
        yield E("env_other", ["-q", "ART", "envx"],
                [sh("for f in ART.*; do case $f in *.miz|*.wsx|*.msm) ;; *) mv \"$f\" envx.${f##*.};; esac; done")])
        yield E("env_other_wsx", ["-q", "ART", "envx"],
                [sh("for f in ART.*; do case $f in *.miz|*.msm) ;; *) cp \"$f\" envx.${f##*.};; esac; done")])
        yield E("no_miz", ["-q", "ART"], [sh("rm -f ART.miz")])
        if t == "wsmparser":
            yield E("empty_miz", ["-q", "ART"], [sh(": > ART.miz")])
            yield E("no_dct", ["-q", "ART"], [sh("rm -f ART.dct")])
            yield E("no_frm", ["-q", "ART"], [sh("rm -f ART.frm")])
            yield E("no_prf", ["-q", "ART"], [sh("rm -f ART.prf")])
            yield E("wsx_dir", ["-q", "ART"], [sh("rm -f ART.wsx; mkdir ART.wsx")])
            yield E("wsm_dir", ["-q", "ART"], [sh("mkdir ART.wsm")])
            yield E("idx_dir", ["-q", "ART"], [sh("rm -f ART.idx; mkdir ART.idx")])
            yield E("stale_wsm", ["-q", "ART"], [sh("printf 'old\\n' > ART.wsm")])
            yield E("syntax_s", ["-s", "ART"], [sh("printf 'environ begin x y z;\\n' > ART.miz")])
            yield E("syntax", ["ART"], [sh("printf 'environ begin x y z;\\nthen;\\n' > ART.miz")])
        else:
            yield E("no_wsx", ["-q", "ART"], [sh("rm -f ART.wsx")])
            yield E("no_frx", ["-q", "ART"], [sh("rm -f ART.frx")])
            yield E("empty_frx", ["-q", "ART"], [sh(": > ART.frx")])
            yield E("garbage_frx", ["-q", "ART"], [sh("printf 'xyz\\n' > ART.frx")])
            yield E("frm_as_frx", ["-q", "ART"], [sh("cp ART.frm ART.frx")])
            yield E("empty_wsx", ["-q", "ART"], [sh(": > ART.wsx")])
            yield E("trunc_wsx", ["-q", "ART"], [sh("head -c 3000 ART.wsx > t && mv t ART.wsx")])
            yield E("garbage_wsx", ["-q", "ART"], [sh("printf 'xyz\\n' > ART.wsx")])
            yield E("msx_wsx", ["-q", "ART"], [sh("cp ART.msx ART.wsx")])
            yield E("msx_dir", ["-q", "ART"], [sh("rm -f ART.msx; mkdir ART.msx")])
            yield E("msm_dir", ["-q", "ART"], [sh("rm -f ART.msm; mkdir ART.msm")])
            yield E("no_idx", ["-q", "ART"], [sh("rm -f ART.idx")])
            yield E("no_dct", ["-q", "ART"], [sh("rm -f ART.dct")])
            yield E("plain", ["ART"])
            yield E("s", ["-s", "ART"])
            if t == "esmprocessor":
                yield E("no_msm", ["-q", "ART"], [sh("rm -f ART.msm")])
                yield E("empty_msm", ["-q", "ART"], [sh(": > ART.msm")])
    # a stop on the first MSM error (-s) and a plain run with MSM errors
    for t in ("msmprocessor", "esmprocessor"):
        for m in ("mut_269_normsp_0", "mut_192_autgroup", "mut_281_ali2"):
            yield case("edge", t, "edge.%s.s" % m, m, setup_for(t, m) + [tool_step(t, ["-s", m])], keep)


def fast():
    yield from opts(FAST_ARTS, FAST_CONFIGS, KEEP_FAST)
    for a in FAST_CHAIN:
        yield chain_case("fast", a, KEEP_FAST)
    yield from edge(KEEP_FAST)


def main():
    s = sys.argv[1]
    gens = {"chain": chain, "mutants": mutants, "opts": lambda: opts(OPTS_ARTS, CONFIGS, KEEP_FULL),
            "edge": lambda: edge(KEEP_FULL), "fast": fast,
            "golden": lambda: (x for g in (chain(), mutants(), opts(OPTS_ARTS, CONFIGS, KEEP_FULL),
                                           edge(KEEP_FULL)) for x in g)}
    for c in gens[s]():
        print(json.dumps(c))


if __name__ == "__main__":
    main()
