#!/usr/bin/env python3
"""Cases of the R6.0 goldens (work/rest_plan.md; interface:
tests/r6tools/INTERFACE.md), JSONL for tests/review/runner.py.

Usage: gen_cases.py SET   (SET: golden = art+opts+edge+lib, fast, or one of
art opts edge lib)

Inputs: R6_INPUTS (default REPO/work/r6_inputs, made by
tests/r6tools/prepare_inputs.sh):
  <art>.miz .dct .prf .evl   every MML article of /harness/env_inputs/art
  articles.txt              their names
  lib_cases.txt             "art has_the has_sch has_dcl" for each article
                            (the MIZFILES/prel/<l>/<art>.{the,sch,dcl} files)
  sgl_*.sgl                 constructor lists for constr -f (a real .sgl of
                            /harness/pt_inputs plus synthetic ones)

The tools: constr, replthls, lisppars, msplit, commextr, mglue, createvd.
Every case runs in its own directory (tests/review/runner.py), src "r6".
"""
import json
import os
import sys

REPO = os.environ.get("REPO", os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
INP = os.environ.get("R6_INPUTS", os.path.join(REPO, "work/r6_inputs"))
NONE = "NONE_ARTICLE"
KEEP_ERR = [".err"]
BAD_INI = "[Mizar verifier]\nMizarReleaseNbr=1\nMizarVersionNbr=0\nMizarVariantNbr=0\n"
GOOD_INI = "[Mizar verifier]\nMizarReleaseNbr=8\nMizarVersionNbr=2\nMizarVariantNbr=1\n"
out = []


def case(set_, tool, name, art, steps, keep=None, extra=None):
    c = {"set": set_, "tool": tool, "name": name, "art": art, "src": "r6", "steps": steps}
    if keep is not None:
        c["keep"] = keep
    if extra:
        c["extra"] = extra
    out.append(c)


def A(*argv):
    return {"argv": list(argv)}


def SH(cmd):
    return {"sh": cmd}


def W(files):
    return {"write": files}


def UN(v):
    return {"unset": [v]}


def ENV(k, v):
    return {"setenv": {k: v}}


def articles():
    return open(os.path.join(INP, "articles.txt")).read().split()


def lib_cases():
    res = []
    p = os.path.join(INP, "lib_cases.txt")
    for l in open(p):
        f = l.split()
        if len(f) == 4:
            res.append((f[0], f[1] == "1", f[2] == "1", f[3] == "1"))
    return res


# ---------------------------------------------------------------- documents
DOC_REPLACE = "replace\nFUNCT_1:13\nTARSKI:2\nABIAN:2\n;\n"
DOC_ADD = "add\nFUNCT_1:13\nTARSKI:2\nABIAN:2\n;\n"
DOC_NOMATCH = "replace\nZZZ_1:1\n;\n"
DOC_LOWER = "replace\nfunct_1:13\n;\n"
DOC_BADNUM = "replace\nFUNCT_1:x\n;\n"
DOC_BADART = "replace\nFUNCT_1:13\nNOTANARTICLE_9:1\n;\n"
DOC_MULTI = "replace\nFUNCT_1:13\nTARSKI:2\n;\nFUNCT_2:52\nXBOOLE_0:def 3\nABIAN:2\n;\n"
DOC_SPACES = "replace\n FUNCT_1:13 \nTARSKI : 2\n;\n"
DOC_UNKNOWNOPT = "foo\nFUNCT_1:13\n;\n"

# --------------------------------------------------------------------- art
def art(s="art", only=None):
    """One case per article and per tool: the tools alone and the clrenv
    chain msplit -> commextr -> createvd -> mglue."""
    for a in only or articles():
        case(s, "msplit", "msplit_" + a, a, [A("msplit", "-q", a)], keep=KEEP_ERR)
        case(s, "createvd", "createvd_" + a, a, [A("createvd", a)], keep=KEEP_ERR)
        case(s, "lisppars", "lisppars_" + a, a, [A("lisppars", "-q", a)], keep=KEEP_ERR)
        case(s, "replthls", "replthls_" + a, a,
             [W({"replthls.doc": DOC_REPLACE}), A("replthls", "-q", a)],
             keep=None if s == "fast" else KEEP_ERR)
        case(s, "chain", "chain_" + a, a,
             [A("msplit", "-q", a), A("commextr", a), A("createvd", a), A("mglue", a)], keep=KEEP_ERR)


# -------------------------------------------------------------------- opts
SMALL = ["tarski", "partfun4", "abian"]
BIG = "number11"


def opts(s="opts", only=None):
    for a in only or SMALL + [BIG]:
        loud = a in SMALL
        # msplit: options, placements, extension, extra arguments
        case(s, "msplit", "plain_" + a, a, [A("msplit", a)])
        case(s, "msplit", "l_" + a, a, [A("msplit", "-l", a)])
        case(s, "msplit", "ql_" + a, a, [A("msplit", "-q", "-l", a)])
        case(s, "msplit", "after_" + a, a, [A("msplit", a, "-l")])
        case(s, "msplit", "ext_" + a, a, [A("msplit", a + ".miz")])
        case(s, "msplit", "z_" + a, a, [A("msplit", "-z", a)])
        case(s, "msplit", "zq_" + a, a, [A("msplit", "-zq", a)])
        case(s, "msplit", "qz_" + a, a, [A("msplit", "-qz", a)])
        case(s, "msplit", "extra_" + a, a, [A("msplit", a, "junk", "more")])
        # lisppars: option matrix
        if loud:
            case(s, "lisppars", "plain_" + a, a, [A("lisppars", a)])
        for o in (("-q", "-l", "-s", "-p", "-a", "-c", "-u", "-x") if loud else ("-q",)):
            case(s, "lisppars", "opt" + o.lstrip("-") + "_" + a, a, [A("lisppars", o, a)])
        case(s, "lisppars", "zq_" + a, a, [A("lisppars", "-zq", a)])
        case(s, "lisppars", "qz_" + a, a, [A("lisppars", "-qz", a)])
        case(s, "lisppars", "after_" + a, a, [A("lisppars", a, "-q")])
        case(s, "lisppars", "ext_" + a, a, [A("lisppars", "-q", a + ".miz")])
        case(s, "lisppars", "env2_" + a, a, [A("lisppars", "-q", a, a)])
        case(s, "lisppars", "env2miss_" + a, a, [A("lisppars", "-q", a, "other")])
        case(s, "lisppars", "subdir_" + a, a,
             [SH("mkdir sub && cp %s.* sub/" % a), A("lisppars", "-q", "sub/" + a)])
        # replthls
        if loud:
            case(s, "replthls", "plain_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", a)])
        for o in ("-q", "-l", "-s", "-p", "-a", "-c", "-u", "-x"):
            case(s, "replthls", "opt" + o.lstrip("-") + "_" + a, a,
                 [W({"replthls.doc": DOC_REPLACE}), A("replthls", o, a)])
        case(s, "replthls", "zq_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", "-zq", a)])
        case(s, "replthls", "after_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", a, "-q")])
        case(s, "replthls", "ext_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", "-q", a + ".miz")])
        case(s, "replthls", "env2_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", "-q", a, a)])
        case(s, "replthls", "env2miss_" + a, a, [W({"replthls.doc": DOC_REPLACE}), A("replthls", "-q", a, "other")])
        # createvd (no GetOptions: options are just skipped as non-file arguments)
        case(s, "createvd", "plain_" + a, a, [A("createvd", a)])
        case(s, "createvd", "ext_" + a, a, [A("createvd", a + ".evl")])
        case(s, "createvd", "env2_" + a, a, [A("createvd", a, a)])
        case(s, "createvd", "env2miss_" + a, a, [A("createvd", a, "other")])
        case(s, "createvd", "opt_" + a, a, [A("createvd", "-q", a)])
        case(s, "createvd", "cmm_" + a, a, [W({a + ".cmm": ":: one\n:: two\n"}), A("createvd", a)])
        # commextr and mglue: after msplit, options are skipped by GetMizFileName
        case(s, "commextr", "plain_" + a, a, [A("msplit", "-q", a), A("commextr", a)])
        case(s, "commextr", "opt_" + a, a, [A("msplit", "-q", a), A("commextr", "-q", a)])
        case(s, "commextr", "ext_" + a, a, [A("msplit", "-q", a), A("commextr", a + ".evd")])
        case(s, "mglue", "plain_" + a, a, [A("msplit", "-q", a), A("mglue", a)])
        case(s, "mglue", "opt_" + a, a, [A("msplit", "-q", a), A("mglue", "-q", a)])
        case(s, "mglue", "ext_" + a, a, [A("msplit", "-q", a), A("mglue", a + ".evd")])


# -------------------------------------------------------------------- edge
def mizbad(s, tool, a, q=(), pre=None):
    """Mutations of the article text (tools that read it)."""
    for n, cmd in [
        ("emptymiz", ": > %s.miz" % a),
        ("garbmiz", "echo garbage > %s.miz" % a),
        ("noenviron", "printf 'begin\\n' > %s.miz" % a),
        ("nobegin", "printf 'environ vocabularies TARSKI;\\n' > %s.miz" % a),
        ("blankmiz", "printf '\\n' > %s.miz" % a),
        ("longline", "{ printf '{ '; head -c 400 /dev/zero | tr '\\0' x; printf ' }\\n'; cat %s.miz; } > t && mv t %s.miz" % (a, a)),
        ("crlfmiz", "sed 's/$/\\r/' %s.miz > t && mv t %s.miz" % (a, a)),
        ("ctrlzmiz", "printf '\\032' >> %s.miz" % a),
    ]:
        case(s, tool, n, a, ([pre] if pre else []) + [SH(cmd), A(tool, *q, a)])


def common(s, tool, a, q=(), mizdir=True):
    """Argument and environment errors common to all the tools."""
    case(s, tool, "noarg", NONE, [A(tool)])
    case(s, tool, "onlyopt", NONE, [A(tool, "-q")])
    case(s, tool, "emptyarg", NONE, [A(tool, "")])
    case(s, tool, "badname", NONE, [A(tool, "a-b")])
    case(s, tool, "dotname", NONE, [A(tool, "a.b")])
    case(s, tool, "missing", NONE, [A(tool, *q, "nosuch")])
    case(s, tool, "nomizfiles", a, [UN("MIZFILES"), A(tool, *q, a)])
    case(s, tool, "badmizfiles", a, [ENV("MIZFILES", "$CASE/nowhere"), A(tool, *q, a)])
    case(s, tool, "badmmlini", a, [W({"mf/mml.ini": BAD_INI}), ENV("MIZFILES", "$CASE/mf"), A(tool, *q, a)])
    case(s, tool, "garbmmlini", a, [W({"mf/mml.ini": "garbage\n"}), ENV("MIZFILES", "$CASE/mf"), A(tool, *q, a)])
    case(s, tool, "readonly", a, [SH("chmod 555 ."), A(tool, *q, a)])
    if mizdir:
        case(s, tool, "mizdir", NONE, [SH("mkdir x.miz"), A(tool, *q, "x")])


def edge(s="edge"):
    a = "partfun4"
    common(s, "msplit", a)
    case(s, "msplit", "no_mizar_dct", a,
         [W({"mf/mml.ini": GOOD_INI}), ENV("MIZFILES", "$CASE/mf"), A("msplit", a)])
    case(s, "msplit", "garb_mizar_dct", a,
         [W({"mf/mml.ini": GOOD_INI}), SH("mkdir -p mf && cp \"$MIZFILES/mizar.dct\" mf/ && echo garbage > mf/mizar.dct"),
          ENV("MIZFILES", "$CASE/mf"), A("msplit", a)])
    case(s, "msplit", "mizar_dct_dir", a,
         [W({"mf/mml.ini": GOOD_INI}), SH("mkdir -p mf/mizar.dct"), ENV("MIZFILES", "$CASE/mf"), A("msplit", a)])
    mizbad(s, "msplit", a, ("-q",))

    common(s, "lisppars", a)
    case(s, "lisppars", "no_dct", a, [SH("rm %s.dct" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "garb_dct", a, [SH("echo garbage > %s.dct" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "empty_dct", a, [SH(": > %s.dct" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "no_prf", a, [SH("rm %s.prf" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "garb_prf", a, [SH("echo garbage > %s.prf" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "empty_prf", a, [SH(": > %s.prf" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "errdir", a, [SH("mkdir %s.err" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "lspdir", a, [SH("mkdir %s.lsp" % a), A("lisppars", "-q", a)])
    case(s, "lisppars", "idxdir", a, [SH("mkdir %s.idx" % a), A("lisppars", "-q", a)])
    mizbad(s, "lisppars", a, ("-q",))
    case(s, "lisppars", "stopfirst", a, [SH("echo garbage > %s.miz" % a), A("lisppars", "-s", a)])
    case(s, "lisppars", "upper", a, [A("lisppars", "-q", "PARTFUN4")])

    common(s, "replthls", a)
    for n, doc in [("doc_add", DOC_ADD), ("doc_nomatch", DOC_NOMATCH), ("doc_lower", DOC_LOWER),
                   ("doc_badnum", DOC_BADNUM), ("doc_badart", DOC_BADART), ("doc_multi", DOC_MULTI),
                   ("doc_spaces", DOC_SPACES), ("doc_unknownopt", DOC_UNKNOWNOPT)]:
        case(s, "replthls", n, a, [W({"replthls.doc": doc}), A("replthls", "-q", a)])
    case(s, "replthls", "nodoc", a, [A("replthls", "-q", a)])
    case(s, "replthls", "docdir", a, [SH("mkdir replthls.doc"), A("replthls", "-q", a)])
    case(s, "replthls", "no_dct", a, [W({"replthls.doc": DOC_REPLACE}), SH("rm %s.dct" % a), A("replthls", "-q", a)])
    case(s, "replthls", "no_prf", a, [W({"replthls.doc": DOC_REPLACE}), SH("rm %s.prf" % a), A("replthls", "-q", a)])
    case(s, "replthls", "garb_dct", a, [W({"replthls.doc": DOC_REPLACE}), SH("echo garbage > %s.dct" % a), A("replthls", "-q", a)])
    case(s, "replthls", "evl_readonly", a,
         [W({"replthls.doc": DOC_REPLACE}), SH("chmod 444 %s.evl" % a), A("replthls", "-q", a)])
    case(s, "replthls", "errdir", a, [W({"replthls.doc": DOC_REPLACE}), SH("mkdir %s.err" % a), A("replthls", "-q", a)])
    mizbad(s, "replthls", a, ("-q",), pre=W({"replthls.doc": DOC_REPLACE}))

    common(s, "createvd", a, mizdir=False)
    case(s, "createvd", "no_evl", a, [SH("rm %s.evl" % a), A("createvd", a)])
    case(s, "createvd", "empty_evl", a, [SH(": > %s.evl" % a), A("createvd", a)])
    case(s, "createvd", "garb_evl", a, [SH("echo garbage > %s.evl" % a), A("createvd", a)])
    case(s, "createvd", "evldir", a, [SH("rm %s.evl; mkdir %s.evl" % (a, a)), A("createvd", a)])
    case(s, "createvd", "cmm", a, [W({a + ".cmm": ":: one\n:: two\n"}), A("createvd", a)])
    case(s, "createvd", "cmm_empty", a, [SH(": > %s.cmm" % a), A("createvd", a)])
    case(s, "createvd", "cmm_garb", a, [SH("echo no comment > %s.cmm" % a), A("createvd", a)])
    case(s, "createvd", "cmm_dir", a, [SH("mkdir %s.cmm" % a), A("createvd", a)])
    case(s, "createvd", "evd_readonly", a, [SH(": > %s.evd; chmod 444 %s.evd" % (a, a)), A("createvd", a)])
    case(s, "createvd", "evd_dir", a, [SH("mkdir %s.evd" % a), A("createvd", a)])

    common(s, "commextr", a, mizdir=False)
    case(s, "commextr", "no_evd", a, [A("commextr", a)])
    case(s, "commextr", "empty_evd", a, [SH(": > %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "garb_evd", a, [SH("echo garbage > %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "evddir", a, [SH("mkdir %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "evd_ctrlz", a, [A("msplit", "-q", a), SH("printf 'ABC\\032' >> %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "evd_colons", a,
         [A("msplit", "-q", a), SH("printf ':: hello\\n::world\\n' >> %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "evd_nonl", a,
         [A("msplit", "-q", a), SH("printf 'tail no newline' >> %s.evd" % a), A("commextr", a)])
    case(s, "commextr", "cmmdir", a, [A("msplit", "-q", a), SH("mkdir %s.cmm" % a), A("commextr", a)])

    common(s, "mglue", a, mizdir=False)
    case(s, "mglue", "no_evd", a, [A("mglue", a)])
    case(s, "mglue", "no_tpr", a, [A("msplit", "-q", a), SH("rm %s.tpr" % a), A("mglue", a)])
    case(s, "mglue", "empty_evd", a, [A("msplit", "-q", a), SH(": > %s.evd" % a), A("mglue", a)])
    case(s, "mglue", "empty_tpr", a, [A("msplit", "-q", a), SH(": > %s.tpr" % a), A("mglue", a)])
    case(s, "mglue", "ctrlz_evd", a, [A("msplit", "-q", a), SH("printf 'ABC\\032DEF' > %s.evd" % a), A("mglue", a)])
    case(s, "mglue", "ctrlz_tpr", a, [A("msplit", "-q", a), SH("printf 'ABC\\032DEF' > %s.tpr" % a), A("mglue", a)])
    case(s, "mglue", "evddir", a, [SH("mkdir %s.evd" % a), A("mglue", a)])
    case(s, "mglue", "tprdir", a, [A("msplit", "-q", a), SH("rm %s.tpr; mkdir %s.tpr" % (a, a)), A("mglue", a)])
    case(s, "mglue", "miz_readonly", a, [A("msplit", "-q", a), SH("chmod 444 %s.miz" % a), A("mglue", a)])
    case(s, "mglue", "mizdir", a, [A("msplit", "-q", a), SH("rm %s.miz; mkdir %s.miz" % (a, a)), A("mglue", a)])


# --------------------------------------------------------------------- lib
PREF = ["tarski", "abian", "partfun4", "xboole_0", "funcop_1", "struct_0",
        "abcmiz_0", "orders_2", "card_1", "subset", "arytm_3", "ordinal1"]


def lib_selection(n_dcl=4, n_sch=3, n_plain=3):
    allc = lib_cases()

    def order(x):
        return (PREF.index(x[0]) if x[0] in PREF else len(PREF), x[0])

    chosen = []

    def take(pred, n):
        for x in sorted(allc, key=order):
            if len([y for y in chosen if pred(y)]) >= n:
                break
            if pred(x) and x not in chosen:
                chosen.append(x)

    take(lambda x: x[3], n_dcl)
    take(lambda x: x[2], n_sch)
    take(lambda x: x[1], n_plain)
    return chosen


def lib(s="lib", only=None):
    sel = only or lib_selection()
    for (a, th, sch, dcl) in sel:
        refs = [("th", 1), ("th", 2), ("def", 1)]
        if sch:
            refs.append(("sch", 1))
        if dcl:
            refs += [("exreg", 1), ("funcreg", 1), ("condreg", 1)]
        for kind, n in refs:
            case(s, "constr", "%s_%s%d" % (a, kind, n), NONE, [A("constr", "%s:%s %d" % (a, kind, n))])
        case(s, "constr", a + "_all", NONE, [A("constr", a)])
        case(s, "constr", a + "_th0", NONE, [A("constr", a + ":th 0")])
        case(s, "constr", a + "_def0", NONE, [A("constr", a + ":def 0")])
        if sch:
            case(s, "constr", a + "_sch0", NONE, [A("constr", a + ":sch 0")])
        if dcl:
            case(s, "constr", a + "_exreg0", NONE, [A("constr", a + ":exreg 0")])
        case(s, "constr", a + "_colnum", NONE, [A("constr", a + ":2")])
        case(s, "constr", a + "_upper", NONE, [A("constr", a.upper() + ":th 1")])
        case(s, "constr", a + "_toobig", NONE, [A("constr", a + ":th 999999")])
        case(s, "constr", a + "_f_three", NONE,
             [A("constr", "-f", "sgl_three", a + ":th 1")], extra=["sgl_three.sgl"])
        case(s, "constr", a + "_f_hidden", NONE,
             [A("constr", "-f", "sgl_hidden_tarski", a + ":th 1")], extra=["sgl_hidden_tarski.sgl"])
        case(s, "constr", a + "_f_real", NONE,
             [A("constr", "-f", "sgl_ae_bciideal", a + ":th 1")], extra=["sgl_ae_bciideal.sgl"])
        case(s, "constr", a + "_f_empty", NONE,
             [A("constr", "-f", "sgl_empty", a + ":def 1")], extra=["sgl_empty.sgl"])
        case(s, "constr", a + "_f_short", NONE,
             [A("constr", "-f", "sgl_short", a + ":th 1")], extra=["sgl_short.sgl"])
        case(s, "constr", a + "_f_garbage", NONE,
             [A("constr", "-f", "sgl_garbage", a + ":th 1")], extra=["sgl_garbage.sgl"])
        case(s, "constr", a + "_f_neg", NONE,
             [A("constr", "-f", "sgl_neg", a + ":th 1")], extra=["sgl_neg.sgl"])
        case(s, "constr", a + "_f_attached", NONE,
             [A("constr", "-fsgl_three", a + ":th 1")], extra=["sgl_three.sgl"])
        case(s, "constr", a + "_f_nosgl", NONE, [A("constr", "-f", "nosuch", a + ":th 1")])
        case(s, "constr", a + "_f_only", NONE, [A("constr", "-f")])
        case(s, "constr", a + "_prel_garb", NONE,
             [SH("mkdir prel && echo garbage > prel/%s.the" % a), A("constr", a + ":th 1")])
        case(s, "constr", a + "_prel_ok", NONE,
             [SH("mkdir prel && cp \"$MIZFILES/prel/%s/%s.the\" prel/" % (a[0], a)), A("constr", a + ":th 1")])
    absent = [x[0] for x in lib_cases() if not x[1]]
    if absent:
        case(s, "constr", "absent_" + absent[0], NONE, [A("constr", absent[0])])


def lib_edge(s="lib"):
    """constr argument errors (no article needed)."""
    for n, argv in [
        ("noarg", ["constr"]),
        ("emptyarg", ["constr", ""]),
        ("opt", ["constr", "-q"]),
        ("badkind", ["constr", "tarski:bad 1"]),
        ("badnum", ["constr", "tarski:th x"]),
        ("negnum", ["constr", "tarski:th -1"]),
        ("spaces", ["constr", "tarski : th 2"]),
        ("extra", ["constr", "tarski", "extra"]),
        ("onlycolon", ["constr", ":"]),
        ("emptyart", ["constr", ":th 1"]),
        ("nosuch", ["constr", "nosuch"]),
        ("nosuch_sch", ["constr", "nosuch:sch 1"]),
        ("nosuch_exreg", ["constr", "nosuch:exreg 1"]),
        ("miz_ext", ["constr", "tarski.miz:th 2"]),
        ("dotdot", ["constr", "../tarski:th 2"]),
    ]:
        case(s, "constr", n, NONE, [A(*argv)])
    case(s, "constr", "nomizfiles", NONE, [UN("MIZFILES"), A("constr", "tarski:th 2")])
    case(s, "constr", "badmizfiles", NONE, [ENV("MIZFILES", "$CASE/nowhere"), A("constr", "tarski:th 2")])
    case(s, "constr", "badmmlini", NONE, [W({"mf/mml.ini": BAD_INI}), ENV("MIZFILES", "$CASE/mf"), A("constr", "tarski:th 2")])
    case(s, "constr", "readonly", NONE, [SH("chmod 555 ."), A("constr", "tarski:th 2")])
    case(s, "constr", "errdir", NONE, [SH("mkdir '$err.err'"), A("constr", "tarski:th 2")])


# -------------------------------------------------------------------- fast
def fast():
    global out
    keep = []
    out = []
    art("fast", ["tarski", "partfun4", "abian"])
    keep += out
    out = []
    opts("fast", ["tarski"])
    keep += out
    out = []
    edge("fast")
    keep += [c for c in out if c["name"] in (
        "noarg", "onlyopt", "emptyarg", "badname", "missing", "badmmlini",
        "readonly", "nodoc", "doc_add", "doc_multi", "no_evd", "no_tpr",
        "garb_evd", "ctrlz_evd", "empty_evl", "garbmiz", "emptymiz", "no_dct",
        "no_prf", "longline", "stopfirst", "evl_readonly", "miz_readonly")]
    out = []
    lib("fast", lib_selection(2, 1, 1))
    keep += out
    out = []
    lib_edge("fast")
    keep += [c for c in out if c["name"] in ("noarg", "badkind", "negnum", "emptyart", "nosuch", "readonly")]
    out = keep


SETS = {"art": art, "opts": opts, "edge": edge, "lib": lib, "fast": fast}
if __name__ == "__main__":
    s = sys.argv[1]
    if s == "golden":
        for f in (art, opts, edge, lib, lib_edge):
            f()
    else:
        SETS[s]()
    names = set()
    for c in out:
        k = (c["tool"], c["name"])
        assert k not in names, k
        names.add(k)
        print(json.dumps(c))
