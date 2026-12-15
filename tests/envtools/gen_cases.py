#!/usr/bin/env python3
"""Cases of the envtools goldens (step R4.0 of docs/PORTING_HISTORY.md; interface:
tests/envtools/INTERFACE.md), JSONL for tests/review/runner.py.

Usage: gen_cases.py SET   (SET: golden = mml+opts+edge+vocab+vopts, fast, or
one of them). Inputs: ENV_INPUTS (default REPO/work/env_inputs, made by
tests/envtools/prepare_inputs.sh): art/ (src "env"), voc/ (src "voc").
  mml    every article of art/ (MML + mu_* mutants): envget, irrvoc -q,
         irrths -q (then with -a on a copy of the .evl as .$ev), tokenizer
  opts   a few articles: the tools without -q (progress lines), options,
         argument forms (extension, second name, -a placements)
  edge   no arguments, only options, an empty argument, a bad name, missing
         or garbage input files, MIZFILES unset or wrong, a read-only
         directory
  vocab  every MML vocabulary: listvoc NAME, checkvoc NAME (its .voc made
         from mml.vct), findvoc <its first symbol>; listvoc -a
  vopts  findvoc patterns x options, the vct argument, listvoc -f/@file/
         several names, checkvoc lookups and edge vocabularies, malformed
         vocabulary lists
"""
import json
import os
import sys

REPO = os.environ.get("REPO", os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
INP = os.environ.get("ENV_INPUTS", os.path.join(REPO, "work/env_inputs"))
KEEP_ART = [".err", ".irv", ".$ev", ".evl"]
KEEP_VOC = [".err"]
SMALL = ["partfun4", "pardepap", "xboole_1", "collsp"]
out = []


def case(set_, tool, name, art, src, steps, keep=None, extra=None):
    c = {"set": set_, "tool": tool, "name": name, "art": art, "src": src, "steps": steps,
         "keep": keep or (KEEP_ART if src == "env" else KEEP_VOC)}
    if extra:
        c["extra"] = extra
    out.append(c)


def A(*argv):
    return {"argv": list(argv)}


def SH(cmd):
    return {"sh": cmd}


def arts():
    d = os.path.join(INP, "art")
    return sorted(f[:-4] for f in os.listdir(d) if f.endswith(".miz"))


def mml(s="mml", only=None):
    for a in only or arts():
        case(s, "envget", a, a, "env", [SH("rm -f %s.evl" % a), A("envget", a)])
        case(s, "irrvoc", a, a, "env", [A("irrvoc", "-q", a)])
        case(s, "irrths", a, a, "env", [A("irrths", "-q", a), SH("cp %s.evl %s.\\$ev" % (a, a)), A("irrths", "-q", a, "-a")])
        case(s, "tokenizer", a, a, "env", [A("tokenizer", a)])


def opts(s="opts", only=None):
    for a in only or SMALL + ["mu_all_partfun4", "mu_vth_partfun4"]:
        case(s, "envget", "plain_" + a, a, "env", [A("envget", a)])
        case(s, "envget", "ext_" + a, a, "env", [A("envget", a + ".miz")])
        case(s, "envget", "q_" + a, a, "env", [A("envget", "-q", a)])
        case(s, "irrvoc", "plain_" + a, a, "env", [A("irrvoc", a)])
        case(s, "irrvoc", "ext_" + a, a, "env", [A("irrvoc", "-q", a + ".miz")])
        case(s, "irrvoc", "after_" + a, a, "env", [A("irrvoc", a, "-q")])
        case(s, "irrvoc", "sl_" + a, a, "env", [A("irrvoc", "-s", "-l", a)])
        case(s, "irrths", "plain_" + a, a, "env", [A("irrths", a)])
        case(s, "irrths", "a2_" + a, a, "env", [SH("cp %s.evl %s.\\$ev" % (a, a)), A("irrths", a, "-a")])
        case(s, "irrths", "a1_" + a, a, "env", [SH("cp %s.evl %s.\\$ev" % (a, a)), A("irrths", "-a", a)])
        case(s, "irrths", "a3_" + a, a, "env", [SH("cp %s.evl %s.\\$ev" % (a, a)), A("irrths", "-q", "-s", a, "-a")])
        case(s, "irrths", "ext_" + a, a, "env", [A("irrths", "-q", a + ".miz")])
        case(s, "irrths", "twice_" + a, a, "env", [A("irrths", "-q", a), A("irrths", "-q", a, "-a")])
        case(s, "tokenizer", "l_" + a, a, "env", [A("tokenizer", "-l", a)])
        case(s, "tokenizer", "ext_" + a, a, "env", [A("tokenizer", a + ".miz")])
        case(s, "tokenizer", "q_" + a, a, "env", [A("tokenizer", "-q", a)])
    # a second name: the environment of another file
    a = "partfun4"
    for t in ("envget", "irrvoc", "irrths", "tokenizer"):
        q = [] if t == "envget" else ["-q"]
        case(s, t, "env2", a, "env", [SH("for e in dct prf vcl evl; do cp %s.$e other.$e; done" % a)] + [A(t, *q, a, "other")])
        case(s, t, "env2_missing", a, "env", [A(t, *q, a, "other")])
        case(s, t, "subdir", a, "env", [SH("mkdir sub && mv %s.* sub/" % a), A(t, *q, "sub/" + a)])
        case(s, t, "irrel_twice", "mu_all_" + a, "env", [A(t, *q, "mu_all_" + a), A(t, *q, "mu_all_" + a)])


def edge(s="edge"):
    a = "partfun4"
    for t in ("envget", "irrvoc", "irrths", "tokenizer"):
        q = [] if t == "envget" else ["-q"]
        case(s, t, "noarg", "none", "env", [A(t)])
        case(s, t, "onlyopt", "none", "env", [A(t, "-q")])
        case(s, t, "emptyarg", "none", "env", [A(t, "")])
        case(s, t, "emptyarg2", a, "env", [A(t, a, "")])
        case(s, t, "badname", "none", "env", [A(t, "a-b")])
        case(s, t, "nomiz", "none", "env", [A(t, *q, "nosuch")])
        for e in ("dct", "prf", "vcl", "evl"):
            case(s, t, "no" + e, a, "env", [SH("rm %s.%s" % (a, e)), A(t, *q, a)])
            case(s, t, "garb" + e, a, "env", [SH("echo garbage > %s.%s" % (a, e)), A(t, *q, a)])
            case(s, t, "empty" + e, a, "env", [SH(": > %s.%s" % (a, e)), A(t, *q, a)])
        case(s, t, "nomizfiles", a, "env", [{"unset": ["MIZFILES"]}, A(t, *q, a)])
        case(s, t, "badmizfiles", a, "env", [{"setenv": {"MIZFILES": "$CASE/nowhere"}}, A(t, *q, a)])
        case(s, t, "readonly", a, "env", [SH("chmod 555 ."), A(t, *q, a)])
        case(s, t, "roerr", a, "env", [SH(": > %s.err; chmod 444 %s.err" % (a, a)), A(t, *q, a)])
        case(s, t, "dirmiz", "none", "env", [SH("mkdir x.miz"), A(t, *q, "x")])
        case(s, t, "emptymiz", a, "env", [SH(": > %s.miz" % a), A(t, *q, a)])
        case(s, t, "noenviron", a, "env", [SH("printf 'begin\\n' > %s.miz" % a), A(t, *q, a)])
        case(s, t, "nobegin", a, "env", [SH("printf 'environ vocabularies TARSKI;\\n' > %s.miz" % a), A(t, *q, a)])
        case(s, t, "baddirective", a, "env", [SH("printf 'environ vocabularies TARSKI,;\\n theorems NOSUCH, TARSKI;\\nnotations x y;\\nbegin\\nreserve x for set;\\n' > %s.miz" % a), A(t, *q, a)])
    case(s, "irrths", "noev", a, "env", [A("irrths", "-q", a, "-a")])
    case(s, "irrths", "garbev", a, "env", [SH("echo garbage > %s.\\$ev" % a), A("irrths", "-q", a, "-a")])
    case(s, "irrths", "nodctths", a, "env", [SH("printf 'environ theorems TARSKI, XBOOLE_0;\\nbegin\\nreserve x for set;\\n' > %s.miz" % a), A("irrths", "-q", a)])
    for t in ("findvoc", "listvoc", "checkvoc"):
        case(s, t, "noarg", "none", "voc", [A(t)])
        case(s, t, "emptyarg", "none", "voc", [A(t, "")])
        case(s, t, "nomizfiles", "tarski", "voc", [{"unset": ["MIZFILES"]}, A(t, "tarski")])
        case(s, t, "badmizfiles", "tarski", "voc", [{"setenv": {"MIZFILES": "$CASE/nowhere"}}, A(t, "tarski")])
        case(s, t, "novct", "tarski", "voc", [SH("mkdir mf && cp $MIZFILES/mml.ini mf/"), {"setenv": {"MIZFILES": "$CASE/mf"}}, A(t, "tarski")])
    case(s, "checkvoc", "nodct", "tarski", "voc", [SH("mkdir mf && cp $MIZFILES/mml.ini $MIZFILES/mml.vct mf/"), {"setenv": {"MIZFILES": "$CASE/mf"}}, A("checkvoc", "tarski")])


def vocab(s="vocab", only=None):
    vs = only or open(os.path.join(INP, "voc", "vocs.txt")).read().split()
    for v in vs:
        case(s, "listvoc", v, "none", "voc", [A("listvoc", v)])
        case(s, "checkvoc", v, v, "voc", [A("checkvoc", v)])
        first = open(os.path.join(INP, "voc", v + ".voc"), "rb").read().split(b"\n")[0]
        rep = first[1:].split(b" ")[0].decode("latin-1")
        case(s, "findvoc", v, "none", "voc", [A("findvoc", rep)])
    if not only:
        case(s, "listvoc", "all", "none", "voc", [A("listvoc", "-a")])


PATTERNS = ["Mizar", "\\b", "\\l", "\\g", "\\\\", "+", "|", "ABS", "x\\", "set", "is", "-", "a\\b", "\\x41", "<", "^", "'", ""]
FOPTS = ["", "-i", "-w", "-s", "-iw", "-is", "-ws", "-iws", "-G", "-K", "-L", "-M", "-O", "-R", "-U", "-V", "-OR",
         "-iO", "-wV", "-x", "-", "-A", "-isGKLMORUV"]


def vopts(s="vopts"):
    n = 0
    for p in PATTERNS:
        for o in FOPTS:
            argv = ["findvoc"] + ([o] if o else []) + [p]
            case(s, "findvoc", "m%03d" % n, "none", "voc", [A(*argv)])
            n += 1
    for name, argv, ex in [
        ("onlyopt", ["-i"], []),
        ("optonly2", ["-iw", "-q"], []),
        ("vct", ["Mfoo", "SMALL.VCT"], ["SMALL.VCT"]),
        ("vctnoext", ["foo", "SMALL"], ["SMALL.VCT"]),
        ("vctlower", ["foo", "small"], ["SMALL.VCT"]),
        ("vctopt", ["-M", "foo", "SMALL.VCT"], ["SMALL.VCT"]),
        ("vctmissing", ["foo", "nosuch.vct"], []),
        ("vctlowname", ["low", "LOWER.VCT"], ["LOWER.VCT"]),
        ("vctlowname2", ["-i", "M", "LOWER.VCT"], ["LOWER.VCT"]),
        ("vctdup", ["a", "DUP.VCT"], ["DUP.VCT"]),
        ("vctshort", ["a", "SHORT.VCT"], ["SHORT.VCT"]),
        ("vctbadnum", ["a", "BADNUM.VCT"], ["BADNUM.VCT"]),
        ("vctgarb", ["a", "GARB.VCT"], ["GARB.VCT"]),
        ("vcttrail", ["a", "TRAIL.VCT"], ["TRAIL.VCT"]),
        ("vctcrlf", ["+", "CRLF.VCT"], ["CRLF.VCT"]),
        ("vctempty", ["a", "EMPTY.VCT"], ["EMPTY.VCT"]),
        ("vctnocnt", ["a", "NOCNT.VCT"], ["NOCNT.VCT"]),
        ("extra", ["a", "SMALL.VCT", "more", "args"], ["SMALL.VCT"]),
        ("vctdir", ["a", "d.vct"], []),
    ]:
        steps = [A("findvoc", *argv)]
        if name == "vctdir":
            steps = [SH("mkdir d.vct")] + steps
        case(s, "findvoc", name, "none", "voc", steps, extra=ex)
    for name, argv, ex in [
        ("several", ["xboole_0", "TARSKI", "nosuch", "tarski", "Xboole_0"], []),
        ("one_upper", ["XBOOLE_0"], []),
        ("at", ["@names.lst"], ["names.lst"]),
        ("at_empty", ["@empty.lst"], ["empty.lst"]),
        ("at_missing", ["@nosuch.lst"], []),
        ("at_more", ["@names.lst", "tarski"], ["names.lst"]),
        ("f_small", ["-fsmall"], ["SMALL.VCT"]),
        ("f_small_names", ["-fSmall.vct", "a", "b", "C"], ["SMALL.VCT"]),
        ("f_small_at", ["-fsmall", "@names.lst"], ["SMALL.VCT", "names.lst"]),
        ("f_dots", ["-fsmall.x.vct", "a"], ["SMALL.VCT"]),
        ("f_missing", ["-fnosuch", "a"], []),
        ("f_empty", ["-f", "a"], []),
        ("f_sub", ["-fsub/small", "a"], []),
        ("f_lower", ["-flower"], ["LOWER.VCT"]),
        ("f_dup", ["-fdup"], ["DUP.VCT"]),
        ("f_short", ["-fshort"], ["SHORT.VCT"]),
        ("f_badnum", ["-fbadnum", "a"], ["BADNUM.VCT"]),
        ("f_garb", ["-fgarb"], ["GARB.VCT"]),
        ("f_trail", ["-ftrail"], ["TRAIL.VCT"]),
        ("f_crlf", ["-fcrlf"], ["CRLF.VCT"]),
        ("f_empty_vct", ["-fempty"], ["EMPTY.VCT"]),
        ("f_nocnt", ["-fnocnt"], ["NOCNT.VCT"]),
        ("a_more", ["-a", "tarski"], []),
        ("a_suffix", ["-all"], []),
        ("opt_other", ["-q", "tarski"], []),
        ("emptyname2", ["tarski", ""], []),
    ]:
        steps = [A("listvoc", *argv)]
        if name == "f_sub":
            steps = [SH("mkdir SUB && cp $MIZFILES/mml.vct SUB/SMALL.VCT")] + steps
        case(s, "listvoc", name, "none", "voc", steps, extra=ex)
    for name, art, argv, pre in [
        ("bad", "x_bad", ["x_bad"], []),
        ("bad_ext", "x_bad", ["x_bad.voc"], []),
        ("empty", "x_empty", ["x_empty"], []),
        ("blank", "x_blank", ["x_blank"], []),
        ("crlf", "x_crlf", ["x_crlf"], []),
        ("mmlsyms", "x_mml", ["x_mml"], []),
        ("noext", "x_noext", ["x_noext"], []),
        ("noext_plus", "x_noext", ["x_noext.txt"], []),
        ("missing", "none", ["nosuch"], []),
        ("missing_ext", "none", ["nosuch.txt"], []),
        ("dict", "x_dict", ["x_dict"], [SH("mkdir dict && mv x_dict.voc dict/")]),
        ("dict_noext", "x_dict", ["x_dict"], [SH("mkdir dict && mv x_dict.voc dict/x_dict")]),
        ("both", "x_dict", ["x_dict"], [SH("mkdir dict && cp x_mml.voc dict/x_dict.voc")]),
        ("vct", "x_mml", ["x_mml", "SMALL.VCT"], []),
        ("vct_noext", "x_mml", ["x_mml", "SMALL"], []),
        ("vct_missing", "x_mml", ["x_mml", "nosuch.vct"], []),
        ("vct_lower", "x_mml", ["x_mml", "LOWER.VCT"], []),
        ("vct_garb", "x_mml", ["x_mml", "GARB.VCT"], []),
        ("q_first", "x_mml", ["-q", "x_mml"], []),
        ("q_after", "x_mml", ["x_mml", "-q"], []),
        ("badname", "none", ["a-b"], []),
        ("subdir", "x_mml", ["sub/x_mml"], [SH("mkdir sub && cp x_mml.voc sub/")]),
        ("dir", "none", ["d"], [SH("mkdir d.voc")]),
        ("upper", "x_mml", ["X_MML"], []),
        ("onlyopt", "none", ["-q"], []),
    ]:
        ex = ["SMALL.VCT", "LOWER.VCT", "GARB.VCT"] + (["x_mml.voc"] if name == "both" else [])
        case(s, "checkvoc", name, art, "voc", pre + [A("checkvoc", *argv)], extra=ex)


def fast():
    mml("fast", ["partfun4", "mu_all_partfun4", "mu_vth_partfun4", "mu_sch_partfun4", "mu_ths_pardepap"])
    opts("fast", ["pardepap"])
    global out
    keep = out
    out = []
    edge("fast")
    keep += [c for c in out if c["name"] in ("noarg", "emptyarg", "nomiz", "noevl", "noprf", "garbvcl", "badname", "noev")]
    out = []
    vocab("fast", ["tarski", "xboole_0", "algstr_0"])
    vopts("fast")
    keep += [c for i, c in enumerate(out) if c["tool"] != "findvoc" or i % 17 == 0 or not c["name"].startswith("m")]
    out = keep


SETS = {"mml": mml, "opts": opts, "edge": edge, "vocab": vocab, "vopts": vopts, "fast": fast}
if __name__ == "__main__":
    s = sys.argv[1]
    if s == "golden":
        for f in (mml, opts, edge, vocab, vopts):
            f()
    else:
        SETS[s]()
    names = set()
    for c in out:
        k = (c["tool"], c["name"])
        assert k not in names, k
        names.add(k)
        print(json.dumps(c))
