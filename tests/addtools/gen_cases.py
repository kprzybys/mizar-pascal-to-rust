#!/usr/bin/env python3
"""Case list of the addtools golden master (step R2.0 of docs/PORTING_HISTORY.md).

Writes one JSON case per line (JSONL) to stdout. A case:
  {"tool": T, "name": N, "effect": RULE,
   "files": {path: {"src": path-relative-to-REPO} | {"data": base64}},
   "modes": {path: octal-string},      # chmod after the files are written
   "steps": [STEP, ...]}
STEP is one of
  {"argv": [tool, arg, ...]}   run $BIN/tool; "$MIZFILES" and "$CASE" in an
                               argument are expanded when the step runs
  {"sh": "command"}            setup in the case directory (not recorded)
  {"unset": [VAR, ...]}        remove variables from the tools' environment
  {"setenv": {VAR: value}}     set variables ("$CASE" expanded)
RULE says when the case has a non-empty effect (summary.tsv):
  "changed:<file>"   the file differs at the end from its initial content
  "differs:<a>:<b>"  file a exists at the end and differs from file b
  "touched:<file>"   some step created or changed the file
  "rc1"              the last step exited with code 1
  "none"             not counted

Sets: fast = synthetic cases only (no input from work/; tracked expected
output in tests/addtools/expected/); full = fast + every chk_golden_err input
through the mizf chain + edtfile and prune on MML articles.
Usage: gen_cases.py fast|full  (run from anywhere; paths are relative to REPO)
Deterministic: no clock, fixed random seed.
"""
import base64
import json
import os
import random
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CASES = []
NAMES = set()


def data(b):
    if isinstance(b, str):
        b = b.encode('latin1')
    return {"data": base64.b64encode(b).decode('ascii')}


def case(tool, name, files, steps, effect="none", modes=None):
    key = (tool, name)
    assert key not in NAMES, key
    NAMES.add(key)
    c = {"tool": tool, "name": name, "effect": effect,
         "files": {k: (v if isinstance(v, dict) else data(v)) for k, v in files.items()},
         "steps": steps}
    if modes:
        c["modes"] = modes
    CASES.append(c)


def run(*argv):
    return {"argv": list(argv)}


def sh(cmd):
    return {"sh": cmd}


MSG = "$MIZFILES/mizar"

# ---------------------------------------------------------------- texts
ART = (
    "environ\n"
    " vocabularies XBOOLE_0;\n"
    "begin\n"
    "theorem Th1: for x being set holds x = x;\n"
    "theorem\n"
    "  for x,y being set st x = y holds y = x\n"
    "proof let x,y be set; assume x = y; hence thesis; end;\n"
    + "  " + "a" * 296 + " ;\n"
    "theorem Th3: {} c= {}\n"
    "  by XBOOLE_1:2;\n"
    "\n"
    "::$N last line\n"
)
ART_LINES = ART.count("\n")
FLAGGED = (
    "environ\n"
    "begin\n"
    "theorem Th1: for x being set holds x = x;\n"
    "::>     *4\n"
    "theorem Th2: {} = {};\n"
    "::>   *1,2\n"
    " ::> indented, not a flag\n"
    "x ::> inside a line\n"
    "::>\n"
    "::> 4: This inference is not accepted\n"
)


def errs(*triples):
    return "".join("%d %d %d\n" % t for t in triples)


def many_errors(n, lines, seed):
    r = random.Random(seed)
    return "".join("%d %d %d\n" % (r.randint(1, lines), r.randint(1, 60), r.randint(1, 900))
                   for _ in range(n))


def gen_errflag():
    T = "errflag"
    A = {"a.miz": ART}
    E = lambda name, err, **kw: case(T, name, dict(A, **{"a.err": err}), [run(T, "a")],
                                     effect=kw.get("effect", "changed:a.miz"))
    E("basic", errs((4, 10, 4), (6, 20, 1), (10, 5, 103)))
    E("unsorted_dups", errs((10, 5, 103), (4, 10, 4), (4, 10, 4), (6, 20, 1), (4, 2, 7), (4, 30, 9)))
    E("samepos", errs((4, 4, 1), (4, 4, 2), (4, 5, 3), (4, 6, 1000), (4, 1, 5), (4, 3, 6), (4, 50, 70),
                      (4, 51, 71), (4, 52, 9999)))
    E("widths", errs((4, 10, 1), (4, 12, 9), (4, 14, 10), (4, 17, 99), (4, 20, 100), (4, 24, 999),
                     (4, 28, 1000), (4, 33, 9999), (4, 38, 10000), (4, 44, 0), (4, 46, -5),
                     (6, 3, 123456)))
    E("line_range", errs((0, 5, 1), (-1, 5, 2), (ART_LINES, 1, 3), (ART_LINES + 1, 1, 4),
                         (99, 1, 5), (3, 200, 6), (8, 290, 7), (8, 301, 8)))
    E("empty_err", "", effect="none")
    E("ws_err", "  \n\n \t\n", effect="none")
    case(T, "missing_err", A, [run(T, "a")])
    case(T, "missing_miz", {"a.err": errs((1, 1, 1))}, [run(T, "a")])
    case(T, "flags_empty_err", {"a.miz": FLAGGED, "a.err": ""}, [run(T, "a")], "changed:a.miz")
    case(T, "flags_and_errs", {"a.miz": FLAGGED, "a.err": errs((3, 14, 4), (5, 7, 1), (6, 1, 2))},
         [run(T, "a")], "changed:a.miz")
    case(T, "flags_missing_err", {"a.miz": FLAGGED}, [run(T, "a")])
    lines100 = "".join("line %03d of a hundred lines\n" % i for i in range(1, 101))
    for n in (5000, 5001, 6000):
        case(T, "errs_%d" % n, {"a.miz": lines100, "a.err": many_errors(n, 100, n)}, [run(T, "a")],
             "changed:a.miz")
    # the 5001st error is the smallest position: overflow keeps the first 5000 read
    case(T, "errs_5001_first_small", {"a.miz": lines100,
                                       "a.err": many_errors(5000, 100, 7) + errs((1, 1, 1))},
         [run(T, "a")], "changed:a.miz")
    for name, err in [("mal_alpha", "4 10 4\n1 2 x\n6 1 1\n"),
                      ("mal_short_last", "4 10 4\n6 2\n"),
                      ("mal_short_mid", "6 2\n4 10 4\n7 1 1\n"),
                      ("mal_extra", "2 3 4 5\n4 10 7 junk\n"),
                      ("mal_huge", "99999999999 1 1\n4 10 4\n"),
                      ("mal_int32", "2147483647 1 1\n2147483648 1 2\n4 4294967300 3\n4 10 -2147483649\n"),
                      ("mal_signs", "+4 +10 +4\n-0 5 5\n"),
                      ("mal_hex", "$4 $A 7\n%110 &12 $1F\n"),
                      ("mal_float", "4 1.5 3\n"),
                      ("mal_tabs", "4\t10\t4\n\t6   2    1  \n"),
                      ("mal_one_per_line", "4\n10\n4\n6\n2\n1\n"),
                      ("crlf_err", "4 10 4\r\n6 20 1\r\n"),
                      ("ctrlz_mid_err", "4 10 4\n\x1a\n6 20 1\n"),
                      ("ctrlz_end_err", "4 10 4\n6 20 1\n\x1a"),
                      ("ctrlz_only_err", "\x1a\n"),
                      ("nonl_err", "4 10 4\n6 20 1"),
                      ("nul_err", "4 10 4\n\x00\n")]:
        E(name, err)
    for name, text in [("crlf_miz", ART.replace("\n", "\r\n")),
                       ("cr_miz", ART.replace("\n", "\r")),
                       ("ctrlz_miz", ART.replace("begin\n", "begin\x1a\n") + "\x1a"),
                       ("nonl_miz", ART.rstrip("\n")),
                       ("empty_miz", ""),
                       ("long_miz", "x" * 1000 + "\n" + "y" * 255 + "\n" + "z" * 256 + "\n"),
                       ("latin1_miz", "ab\xe9\xff\x01c\n" * 4),
                       ("nul_miz", "a\x00b\nline2\n")]:
        err = errs((1, 999, 4), (2, 255, 1), (3, 256, 2), (4, 1, 3), (12, 1, 6))
        case(T, name, {"a.miz": text, "a.err": err}, [run(T, "a")], "changed:a.miz")
    ER = errs((4, 10, 4))
    case(T, "ext_miz", dict(A, **{"a.err": ER}), [run(T, "a.miz")], "changed:a.miz")
    case(T, "ext_other", {"b.abs": ART, "b.err": ER}, [run(T, "b.abs")], "changed:b.abs")
    case(T, "ext_dot", dict(A, **{"a.err": ER}), [run(T, "a.")])
    case(T, "ext_double", {"a.b.miz": ART, "a.b.err": ER, "a.err": ER}, [run(T, "a.b.miz")],
         "changed:a.b.miz")
    case(T, "subdir", {"sub/a.miz": ART, "sub/a.err": ER}, [run(T, "sub/a")], "changed:sub/a.miz")
    case(T, "badname", {"a-b.miz": ART, "a-b.err": ER}, [run(T, "a-b")], "changed:a-b.miz")
    case(T, "noargs", A, [run(T)])
    case(T, "extra_args", dict(A, **{"a.err": ER}), [run(T, "a", "b", "-c")], "changed:a.miz")
    case(T, "dash_first", dict(A, **{"a.err": ER}), [run(T, "-x", "a")])
    case(T, "empty_arg", dict(A, **{"a.err": ER, ".miz": ART, ".err": ER}), [run(T, "")])
    case(T, "readonly_dir", dict(A, **{"a.err": ER}), [sh("chmod a-w ."), run(T, "a")])
    case(T, "readonly_dir_noerr", dict(A, **{"a.err": ""}), [sh("chmod a-w ."), run(T, "a")])
    case(T, "readonly_miz", dict(A, **{"a.err": ER}), [run(T, "a")], "changed:a.miz",
         modes={"a.miz": "444"})
    case(T, "unreadable_err", dict(A, **{"a.err": ER}), [run(T, "a")], modes={"a.err": "000"})
    case(T, "unreadable_miz", dict(A, **{"a.err": ER}), [run(T, "a")], modes={"a.miz": "000"})
    case(T, "existing_tmp", dict(A, **{"a.err": "", "a.$$$": "old\n"}), [run(T, "a")])
    case(T, "existing_tmp_err", dict(A, **{"a.err": ER, "a.$$$": "old\n"}), [run(T, "a")],
         "changed:a.miz")
    case(T, "mizf_twice", dict(A, **{"a.err": errs((4, 10, 4), (8, 100, 1), (10, 3, 2))}),
         [run(T, "a"), run("addfmsg", "a", MSG), run(T, "a"), run("addfmsg", "a", MSG)],
         "changed:a.miz")


MSG_FILES = {
    "noheader": "1\nIt is not true\n4\nnot accepted\n",
    "empty": "",
    "header_only": "Header\n#\n",
    "nonnum": "Header\n#\n\n# abc\nfirst\n# 4\nfour\n",
    "descending": "Header\n#\n\n# 9\nnine\n# 4\nfour\n# 1\none\n",
    "dupcodes": "Header\n#\n\n# 1\none\n# 1\none again\n# 4\nfour\n",
    "emptymsg": "Header\n#\n\n# 1\n# 4\nfour\n# 9\n",
    "multiline": "Header\n#\n\n# 1\nline one\nline two\n\n# 4\nfour a\nfour b\n# 9\nnine\n",
    "crlf": "Header\r\n#\r\n\r\n# 1\r\none\r\n# 4\r\nfour\r\n",
    "long": "Header\n#\n\n# 1\n" + "L" * 300 + "\n# 4\nfour\n",
    "nospace": "Header\n#\n\n#1\none\n#4\nfour\n",
    "trailing": "Header\n#\n\n# 1 extra\none\n# 4x\nfour\n# 9\n",
    "no_blank": "Header\n#\n# 1\none\n# 4\nfour\n# 9\nnine\n",
    "ctrlz": "Header\n#\n\n# 1\none\x1a\n# 4\nfour\n",
}


def gen_addfmsg():
    T = "addfmsg"
    A = {"a.miz": ART}
    C = lambda name, err, steps=None, files=None, effect="changed:a.miz", modes=None: case(
        T, name, dict(files if files is not None else A, **({"a.err": err} if err is not None else {})),
        steps or [run(T, "a", MSG)], effect, modes)
    C("basic", errs((4, 10, 4), (6, 20, 1), (10, 5, 103)))
    C("codes", errs((1, 1, 0), (1, 1, -1), (1, 1, 2), (1, 1, 3), (1, 1, 1), (1, 1, 9999), (1, 1, 10000),
                    (1, 1, 1998), (1, 1, 1999), (1, 1, 2000), (1, 1, 1001), (1, 1, 700), (1, 1, 801)))
    C("all_msg_codes", "".join("1 1 %d\n" % c for c in range(1, 2001, 3)))
    for k, text in MSG_FILES.items():
        C("msg_" + k, errs((1, 1, 1), (1, 1, 2), (1, 1, 4), (1, 1, 9), (1, 1, 12)),
          [run(T, "a", "x")], dict(A, **{"x.msg": text}))
    lines100 = "".join("line %03d\n" % i for i in range(1, 101))
    C("errs_3000", many_errors(2999, 100, 3) + errs((1, 1, 1500)), files={"a.miz": lines100})
    C("errs_3001", many_errors(3000, 100, 3) + errs((1, 1, 1500)), files={"a.miz": lines100})
    C("errs_6000", many_errors(6000, 100, 6), files={"a.miz": lines100})
    C("missing_err", None, effect="none")
    C("empty_err", "", effect="none")
    C("ws_err", " \n\n", effect="none")
    C("missing_msg", errs((1, 1, 1)), [run(T, "a", "nosuch")])
    C("missing_msg_dir", errs((1, 1, 1)), [run(T, "a", "nodir/mizar")])
    C("mizfiles_unset", errs((1, 1, 1)), [{"unset": ["MIZFILES"]}, run(T, "a", MSG)])
    C("missing_miz", errs((1, 1, 1)), files={})
    C("readonly_miz", errs((1, 1, 1)), effect="none", modes={"a.miz": "444"})
    C("readonly_dir", errs((1, 1, 1)), [sh("chmod a-w ."), run(T, "a", MSG)])
    C("unreadable_msg", errs((1, 1, 1)), [run(T, "a", "x")],
      dict(A, **{"x.msg": MSG_FILES["multiline"]}), modes={"x.msg": "000"})
    C("ext_miz", errs((1, 1, 1)), [run(T, "a.miz", MSG)])
    C("ext_other", errs((1, 1, 1)), [run(T, "a.txt", MSG)], {"a.txt": ART}, "changed:a.txt")
    C("msg_with_ext", errs((1, 1, 1)), [run(T, "a", "x.msg")],
      dict(A, **{"x.msg": MSG_FILES["multiline"], "x.msg.msg": MSG_FILES["dupcodes"]}))
    C("badname", errs((1, 1, 1)), [run(T, "a-b", MSG)], {"a-b.miz": ART, "a-b.err": errs((1, 1, 1))},
      "none")
    C("noargs", None, [run(T)], effect="none")
    C("one_arg", errs((1, 1, 1)), [run(T, "a")], effect="none")
    C("three_args", errs((1, 1, 1)), [run(T, "a", MSG, "x")], effect="none")
    C("dash_first", errs((1, 1, 1)), [run(T, "-x", "a")], effect="none")
    C("dash_msg", errs((1, 1, 1)), [run(T, "a", "-q")], dict(A, **{"-q.msg": MSG_FILES["multiline"]}))
    C("empty_arg", errs((1, 1, 1)), [run(T, "", MSG)], dict(A, **{".miz": ART, ".err": errs((1, 1, 4))}),
      "changed:.miz")
    C("nonl_miz", errs((1, 1, 1)), files={"a.miz": "no newline at end"})
    C("ctrlz_miz", errs((1, 1, 1)), files={"a.miz": "text\n\x1a"})
    C("crlf_miz", errs((1, 1, 1)), files={"a.miz": "a\r\nb\r\n"})
    C("empty_miz", errs((1, 1, 1)), files={"a.miz": ""})
    C("mal_err", "1 1 4\n1 2 x\n")
    C("mal_short", "1 1\n")
    C("crlf_err", "1 1 4\r\n2 2 1\r\n")
    C("ctrlz_err", "1 1 4\n\x1a\n2 2 1\n")
    C("dup_codes", errs((1, 1, 4), (2, 2, 4), (3, 3, 4)))
    C("flagged_article", errs((1, 1, 4)), files={"a.miz": FLAGGED})


def gen_remflags():
    T = "remflags"
    R = lambda name, text, steps=None, effect="changed:a.miz", files=None, modes=None: case(
        T, name, files or {"a.miz": text}, steps or [run(T, "a.miz")], effect, modes)
    R("basic", FLAGGED)
    R("none", ART, effect="none")
    R("only_flags", "::>\n::> x\n::>*4\n")
    R("long", "x" * 1000 + "\n::> " + "y" * 400 + "\n" + "z" * 300 + "\n")
    R("crlf", FLAGGED.replace("\n", "\r\n"))
    R("cr", FLAGGED.replace("\n", "\r"))
    R("ctrlz", FLAGGED + "\x1aafter\n::> after ctrlz\n")
    R("nonl", FLAGGED + "::> last without newline")
    R("nonl_text", FLAGGED + "last without newline")
    R("empty", "", effect="none")
    R("trailing_ws", "a  \n::>  \n\tb\t\n")
    R("noext", FLAGGED, [run(T, "a")], effect="none")
    R("ext_other", None, [run(T, "b.abs")], "changed:b.abs", {"b.abs": FLAGGED})
    R("missing", None, [run(T, "a.miz")], "none", {"x": ""})
    R("noargs", FLAGGED, [run(T)], "none")
    R("badname", None, [run(T, "a-b.miz")], "none", {"a-b.miz": FLAGGED})
    R("dash_first", FLAGGED, [run(T, "-x", "a.miz")])
    R("two_args", FLAGGED, [run(T, "a.miz", "b.miz")])
    R("empty_arg", FLAGGED, [run(T, "")], "none")
    R("readonly_dir", FLAGGED, [sh("chmod a-w ."), run(T, "a.miz")], "none")
    R("readonly_dir_noflags", ART, [sh("chmod a-w ."), run(T, "a.miz")], "none")
    R("readonly_miz", FLAGGED, modes={"a.miz": "444"})
    R("unreadable", FLAGGED, effect="none", modes={"a.miz": "000"})
    R("existing_tmp", ART, effect="none", files={"a.miz": ART, "a.$$$": "old\n"})
    R("subdir", None, [run(T, "sub/a.miz")], "changed:sub/a.miz", {"sub/a.miz": FLAGGED})


def gen_chkerr():
    T = "chkerr"
    K = lambda name, files, argv=("a",), modes=None, steps=None: case(
        T, name, files, steps or [run(T, *argv)], "rc1", modes)
    K("noargs", {"a.err": "1 1 1\n"}, ())
    K("missing", {})
    K("empty", {"a.err": ""})
    K("ws", {"a.err": " \n\t\n\n"})
    K("ctrlz", {"a.err": "\x1a"})
    K("ctrlz_then_text", {"a.err": "\x1a\n1 1 1\n"})
    K("cr_only", {"a.err": "\r\n\r"})
    K("content", {"a.err": "1 1 1\n"})
    K("garbage", {"a.err": "not numbers\n"})
    K("nonl", {"a.err": "x"})
    K("ext_miz", {"a.err": "1 1 1\n"}, ("a.miz",))
    K("ext_err", {"a.err": "1 1 1\n"}, ("a.err",))
    K("ext_other", {"a.err": "", "a.xyz.err": "1 1 1\n"}, ("a.xyz",))
    K("dash_only", {"a.err": "1 1 1\n"}, ("-x",))
    K("dash_only_dot_err", {".err": "1 1 1\n"}, ("-x",))
    K("dash_first", {"a.err": "1 1 1\n"}, ("-x", "a"))
    K("two_args", {"a.err": "", "b.err": "1 1 1\n"}, ("a", "b"))
    K("badname", {"a-b.err": "1 1 1\n"}, ("a-b",))
    K("empty_arg", {".err": "1 1 1\n"}, ("",))
    K("subdir", {"sub/a.err": "1 1 1\n"}, ("sub/a",))
    K("unreadable", {"a.err": "1 1 1\n"}, modes={"a.err": "000"})
    K("err_is_dir", {"a.err/x": ""})
    K("readonly_dir", {"a.err": "1 1 1\n"}, steps=[sh("chmod a-w ."), run(T, "a")])


PRUNE_TEXT = (
    "environ\n"
    " vocabularies XBOOLE_0; :: a comment\n"
    "\n"
    "\n"
    "begin   \n"
    ":: a whole-line comment\n"
    "theorem Th1: \"a::b\" = x;  ::$N comment with spaces   \n"
    "\n"
    "theorem Th2: x = x by ::  comment\n"
    "  Th1;\t\n"
    + "q" * 300 + "    \n"
    "end;\n"
)
PRUNE_OPTS = [
    ("none", ["A"]), ("l", ["A", "-l"]), ("c", ["A", "-c"]), ("lc", ["A", "-lc"]), ("cl", ["A", "-cl"]),
    ("L", ["A", "-L"]), ("x", ["A", "-x"]), ("dash", ["A", "-"]), ("nodash_l", ["A", "l"]),
    ("nodash_lc", ["A", "lc"]), ("third_c", ["A", "foo", "-c"]), ("third_l", ["A", "foo", "-l"]),
    ("third_none", ["A", "foo", "bar"]), ("c_then_l", ["A", "-c", "-l"]), ("opt_first", ["-c", "A"]),
    ("opt_first_third", ["-l", "A", "-c"]), ("empty_opt", ["A", ""]), ("empty_opt_third", ["A", "", "-c"]),
    ("xlcx", ["A", "-xlcx"]),
]


def prune_case(name, files, argv, art="a", modes=None, steps=None):
    argv = [art if x == "A" else x for x in argv]
    case("prune", name, files, (steps or []) + [run("prune", *argv)],
         "differs:%s.$-$:%s.miz" % (art, art), modes)


def gen_prune():
    for k, argv in PRUNE_OPTS:
        prune_case("main_" + k, {"a.miz": PRUNE_TEXT}, argv)
    inputs = {
        "clean": "begin\ntheorem x = x;\n",
        "wsline": "begin\n   \ntheorem x = x;\n",
        "wsline_last": "begin\ntheorem x = x;\n  ",
        "comment_ws": "begin\n  :: only a comment\nend;\n",
        "empty": "",
        "nonl": "begin\ntheorem x = x;  ",
        "crlf": PRUNE_TEXT.replace("\n", "\r\n").replace("   \r\n", "\r\n").replace("    \r\n", "\r\n"),
        "ctrlz": "begin  \n\x1a\nend;\n",
        "tabs": "a\t\nb \t \n",
        "trailing_blank": "a\nb\n\n\n",
        "leading_blank": "\n\na\n",
        "only_blank": "\n\n\n",
        "long": "w" * 1000 + "   \n" + "v" * 256 + "\n",
        "nul": "a\x00 \nb\n",
    }
    for iname, text in inputs.items():
        for k, argv in PRUNE_OPTS[:4]:
            prune_case("%s_%s" % (iname, k), {"a.miz": text}, argv)
    prune_case("missing", {}, ["A"])
    prune_case("noargs", {"a.miz": PRUNE_TEXT}, [])
    prune_case("badname", {"a-b.miz": PRUNE_TEXT}, ["a-b"], art="a-b")
    prune_case("ext_miz", {"a.miz": PRUNE_TEXT}, ["a.miz", "-c"])
    prune_case("ext_other", {"b.abs": PRUNE_TEXT}, ["b.abs", "-c"], art="b")
    prune_case("subdir", {"sub/a.miz": PRUNE_TEXT}, ["sub/a", "-c"], art="sub/a")
    prune_case("empty_arg", {".miz": PRUNE_TEXT}, [""])
    prune_case("existing_target", {"a.miz": PRUNE_TEXT, "a.$-$": "old\n"}, ["A", "-c"])
    prune_case("readonly_dir", {"a.miz": PRUNE_TEXT}, ["A", "-c"], steps=[sh("chmod a-w .")])
    prune_case("unreadable", {"a.miz": PRUNE_TEXT}, ["A", "-c"], modes={"a.miz": "000"})


EDT_ART = (
    "environ\n"                                                        # 1
    " vocabularies XBOOLE_0, SUBSET_1;\n"                              # 2
    "begin\n"                                                          # 3
    "theorem Th1: for x being set holds x = x;\n"                      # 4
    "theorem Th2: for x,y being set st x = y holds y = x by Th1;\n"    # 5
    "  " + "m" * 76 + "\n"                                             # 6 (78 chars)
    "theorem Th3: {} c= {} by XBOOLE_1:2, Th1, Th2;   \n"              # 7 (trailing spaces)
    "\n"                                                               # 8
    "proof\n"                                                          # 9
    "  thus thesis by Th1;\n"                                          # 10
    "end;\n"                                                           # 11
    + "  " + "z" * 290 + " ;\n"                                        # 12 (294 chars)
    "theorem Th4: x = x\n"                                             # 13
    "proof   \n"                                                       # 14
    "end;\n"                                                           # 15
)
EDT_VARIANTS = {
    "g_only": "g 4 9\n",
    "basic": "g 4 9\ni INSERTED\ns 4 13\nl a whole new line\nd 5 52 5 59\ng 7 3\ni X\n",
    "G": "G 2\ni at line three\nG 3\ni at line six\n",
    "D": "g 2 1\nD 2\ni after two deleted lines\n",
    "L": "g 3 1\nL 3\ni after L\nL 1\n",
    "buffers": "b 5 1 5 12 one\nd 7 26 7 35 two\ng 9 1\nx one\nx two\nx nosuch\ng 11 1\nx one\n",
    "buf_multiline": "b 2 2 4 8 blk\ng 10 3\nx blk\n",
    "d_buf_spaces": "d 5 52 5 59    buf\ng 10 18\nx buf\n",
    "d_eol": "d 4 40 4 41\ng 5 1\n",
    "long_insert": "g 4 9\ni " + "I" * 100 + "\ng 6 50\ni " + "J" * 40 + "\n",
    "near80": "g 6 78\ni xyz\ng 7 1\ni " + "k" * 77 + "\ng 7 10\ni !\n",
    "l_long": "g 2 1\nl " + "L" * 120 + "\n",
    "empty": "",
    "ws": "  \n\n\t\n",
    "bug_back": "g 5 1\ng 3 1\ni never\n",
    "bug_col": "g 3 4\ns 3 2\n",
    "bug_eof": "g 999 1\n",
    "bug_G0": "G 0\n",
    "bug_Gneg": "G -1\n",
    "bug_L0": "L 0\n",
    "bug_D0": "D 0\n",
    "bug_unknown": "g 3 1\nz 1 1\ni never\n",
    "bug_nonnum": "g x y\n",
    "bug_missing_num": "g 3 1\ns 4",
    "bug_d_order": "d 5 10 4 1\n",
    "bug_d_eof": "d 14 1 99 1\n",
    "crlf": "g 4 9\r\ni CRLF\r\ns 4 13\r\n",
    "ctrlz": "g 4 9\ni Z\n\x1a\ng 5 1\ni after\n",
    "i_spaces": "g 4 1\ni   three spaces\ni\ng 5 1\nl\n",
    "col0": "g 3 0\n",
    "s_to_end": "g 2 3\ns 15 5\n",
    "insert_past_eol": "g 3 40\ni past the end\n",
    "x_before_b": "x later\nb 4 1 4 8 later\ng 6 1\nx later\n",
    "b_twice": "b 4 1 4 8 dup\nb 5 1 5 8 dup\ng 9 1\nx dup\n",
    "b_same_line": "b 4 3 4 3 e\ng 4 10\nx e\n",
    "trailing_ws_lines": "g 7 1\ni A\ng 14 1\ni B\n",
    "long_line_edit": "g 12 280\ni <ins>\ns 12 290\n",
    "cmd_spaces": "g   4   9  \ni x\n",
    "mixed_case": "G 1\ng 3 1\nD 1\ni after\n",
}
EDT_OPTS = [
    ("none", ["A"]), ("c", ["A", "-c"]), ("79", ["A", "-79"]), ("c_79", ["A", "-c", "-79"]),
    ("79_c", ["A", "-79", "-c"]), ("c_first", ["-c", "A"]), ("79_first", ["-79", "A", "-c"]),
    ("x", ["A", "-x"]), ("c_c", ["A", "-c", "-c"]), ("third_79", ["A", "foo", "-79"]),
]
EDT_CORE = {"basic", "long_insert", "near80", "l_long", "empty", "ws", "buffers", "bug_back", "L"}


def edt_case(name, files, argv, art="a", steps=None, modes=None):
    argv = [art if x == "A" else x for x in argv]
    case("edtfile", name, files, (steps or []) + [run("edtfile", *argv)],
         "differs:%s.$-$:%s.miz" % (art, art), modes)


def gen_edtfile():
    for v, edt in EDT_VARIANTS.items():
        opts = EDT_OPTS if v in EDT_CORE else EDT_OPTS[:3]
        for k, argv in opts:
            edt_case("%s_%s" % (v, k), {"a.miz": EDT_ART, "a.edt": edt}, argv)
    arts = {
        "crlf": EDT_ART.replace("\n", "\r\n"),
        "nonl": EDT_ART.rstrip("\n"),
        "ctrlz": EDT_ART.replace("begin\n", "begin\x1a\n"),
        "empty": "",
    }
    for an, text in arts.items():
        for v in ("basic", "s_to_end", "empty"):
            edt_case("art_%s_%s" % (an, v), {"a.miz": text, "a.edt": EDT_VARIANTS[v]}, ["A"])
    edt_case("missing_edt", {"a.miz": EDT_ART}, ["A"])
    edt_case("missing_miz", {"a.edt": "g 1 1\n"}, ["A"])
    edt_case("noargs", {"a.miz": EDT_ART, "a.edt": "g 1 1\n"}, [])
    edt_case("badname", {"a-b.miz": EDT_ART, "a-b.edt": "g 1 1\n"}, ["a-b"], art="a-b")
    edt_case("ext_miz", {"a.miz": EDT_ART, "a.edt": EDT_VARIANTS["basic"]}, ["a.miz"])
    edt_case("ext_other", {"b.abs": EDT_ART, "b.edt": EDT_VARIANTS["basic"]}, ["b.abs"], art="b")
    edt_case("subdir", {"sub/a.miz": EDT_ART, "sub/a.edt": EDT_VARIANTS["basic"]}, ["sub/a"],
             art="sub/a")
    edt_case("empty_arg", {".miz": EDT_ART, ".edt": EDT_VARIANTS["basic"]}, [""])
    edt_case("existing_target", {"a.miz": EDT_ART, "a.edt": "", "a.$-$": "old\n", "a.ptr": "old\n"},
             ["A", "-c"])
    edt_case("readonly_dir", {"a.miz": EDT_ART, "a.edt": EDT_VARIANTS["basic"]}, ["A"],
             steps=[sh("chmod a-w .")])
    edt_case("unreadable_edt", {"a.miz": EDT_ART, "a.edt": "g 1 1\n"}, ["A"], modes={"a.edt": "000"})
    edt_case("mizfiles_unset", {"a.miz": EDT_ART, "a.edt": "g 1 1\n"}, ["A"],
             steps=[{"unset": ["MIZFILES"]}])
    edt_case("mizfiles_noini", {"a.miz": EDT_ART, "a.edt": "g 1 1\n", "mf/x": ""}, ["A"],
             steps=[{"setenv": {"MIZFILES": "$CASE/mf"}}])
    edt_case("mizfiles_badver", {"a.miz": EDT_ART, "a.edt": "g 1 1\n",
                                 "mf/mml.ini": "[Mizar verifier]\nMizarReleaseNbr=8\nMizarVersionNbr=1\n"
                                               "MizarVariantNbr=15\n"}, ["A"],
             steps=[{"setenv": {"MIZFILES": "$CASE/mf"}}])
    edt_case("mizfiles_noslash", {"a.miz": EDT_ART, "a.edt": "g 1 1\n",
                                  "mf/mml.ini": "MizarReleaseNbr=8\nMizarVersionNbr=2\n"}, ["A"],
             steps=[{"setenv": {"MIZFILES": "$CASE/mf/"}}])


# ---------------------------------------------------------------- full set
def mml_articles():
    """About 20 MML articles of chk_inputs spread over the size range, plus a
    few with whitespace-only lines (prune) - fixed by name for stability."""
    d = os.path.join(REPO, "work", "chk_inputs")
    names = sorted(f[:-4] for f in os.listdir(d) if f.endswith(".miz")
                   and not f.startswith(("mut_", "prg_")))
    sized = sorted(names, key=lambda n: (-os.path.getsize(os.path.join(d, n + ".miz")), n))
    pick = sized[69::70][:20]
    return pick


def gen_edt_text(lines, seed, kind):
    """A valid-looking .edt over the article (positions move forward)."""
    r = random.Random(seed)
    out = []
    cur = (1, 1)
    n = len(lines)
    bufs = []
    steps = 0
    while steps < 60:
        steps += 1
        line = r.randint(cur[0], min(n, cur[0] + max(1, n // 40)))
        if line >= n:
            break
        ln = len(lines[line - 1])
        lo = cur[1] if line == cur[0] else 1
        if lo > ln + 1:
            line += 1
            if line >= n:
                break
            ln = len(lines[line - 1])
            lo = 1
        col = r.randint(lo, ln + 1)
        if kind == "delete":
            op = r.choice("ddddsg")
        elif kind == "insert":
            op = r.choice("giiill")
        else:
            op = r.choice("gsdibxGDl")
        if op in "gs":
            out.append("%s %d %d" % (op, line, col))
            cur = (line, col)
        elif op == "i":
            out.append("i" + r.choice([" by Th1", " " + "w" * r.randint(1, 90), "", ";", " then"]))
        elif op == "l":
            out.append("l" + r.choice(["", ":: added", " " + "v" * r.randint(60, 100)]))
        elif op in "db":
            l2 = r.randint(line, min(n - 1, line + 2))
            ln2 = len(lines[l2 - 1])
            c2lo = col if l2 == line else 1
            if c2lo > max(ln2, 1):
                continue
            c2 = r.randint(c2lo, max(ln2, c2lo))
            name = "b%d" % r.randint(1, 3)
            if op == "d":
                tail = (" " + name) if r.random() < 0.3 else ""
                out.append("d %d %d %d %d%s" % (line, col, l2, c2, tail))
            else:
                out.append("b %d %d %d %d %s" % (line, col, l2, c2, name))
            bufs.append(name)
            cur = (l2, c2 + 1)
        elif op == "x":
            out.append("x " + (r.choice(bufs) if bufs else "none"))
        elif op in "GD":
            k = r.randint(1, 3)
            if cur[0] + k >= n:
                continue
            out.append("%s %d" % (op, k))
            cur = (cur[0] + k, 1)
    return "\n".join(out) + "\n"


def gen_full():
    d = "work/chk_inputs"
    errd = "work/chk_golden_err_files"
    names = [l.split("\t")[0] for l in open(os.path.join(REPO, errd, "counts.tsv"))]
    for n in names:
        case("mizf", n, {n + ".miz": {"src": "%s/%s.miz" % (d, n)},
                         n + ".err": {"src": "%s/%s.err" % (errd, n)}},
             [run("errflag", n), run("addfmsg", n, MSG), run("errflag", n), run("addfmsg", n, MSG),
              run("remflags", n + ".miz")], "touched:%s.miz" % n)
    arts = mml_articles()
    # prune: the sample + the first 5 (by name) articles with whitespace-only lines
    wsarts = []
    for n in sorted(os.listdir(os.path.join(REPO, d))):
        if n.endswith(".miz") and not n.startswith(("mut_", "prg_")):
            with open(os.path.join(REPO, d, n), "rb") as f:
                if any(l.strip(b" \n") == b"" and l.strip(b"\n") != b"" for l in f):
                    wsarts.append(n[:-4])
        if len(wsarts) == 5:
            break
    for n in arts + [w for w in wsarts if w not in arts]:
        for k, argv in PRUNE_OPTS[:4]:
            case("prune", "mml_%s_%s" % (n, k), {n + ".miz": {"src": "%s/%s.miz" % (d, n)}},
                 [run("prune", *[n if x == "A" else x for x in argv])],
                 "differs:%s.$-$:%s.miz" % (n, n))
    for i, n in enumerate(arts):
        with open(os.path.join(REPO, d, n + ".miz"), "rb") as f:
            lines = f.read().decode("latin1").split("\n")
        for kind in ("mixed", "delete", "insert"):
            edt = gen_edt_text(lines, 1000 * i + len(kind), kind)
            for k, argv in EDT_OPTS[:7]:
                case("edtfile", "mml_%s_%s_%s" % (n, kind, k),
                     {n + ".miz": {"src": "%s/%s.miz" % (d, n)}, n + ".edt": edt},
                     [run("edtfile", *[n if x == "A" else x for x in argv])],
                     "differs:%s.$-$:%s.miz" % (n, n))


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "fast"
    gen_errflag()
    gen_addfmsg()
    gen_remflags()
    gen_chkerr()
    gen_prune()
    gen_edtfile()
    if which == "full":
        gen_full()
    elif which != "fast":
        sys.exit("usage: gen_cases.py fast|full")
    out = sys.stdout
    for c in CASES:
        out.write(json.dumps(c, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
