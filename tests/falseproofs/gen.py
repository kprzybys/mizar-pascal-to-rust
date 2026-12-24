#!/usr/bin/env python3
"""Looks for false statements that the verifier accepts.

Usage: gen.py SEED ARTICLES BINDIR OUTDIR [JOBS]      (MIZFILES must be set)

Every statement is closed: numerals, +, *, private functors and predicates,
`set`, `A & ... & B`, `A or ... or B`, quantifiers over a range. So Python
computes whether it is true. An article has
  facts   true statements with a label (their own proof does not matter),
  tests   a statement justified by facts, by a proof or by a scheme.
A test whose statement is false and that gets no error is a FINDING.
True tests show how often a correct step passes (the control).
Deterministic for a given SEED. See README.md.
"""
import collections
import json
import os
import random
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

ENV = """environ
 vocabularies NUMBERS, NAT_1, INT_1, RELAT_1, ARYTM_3, CARD_1, XXREAL_0,
      SUBSET_1, ARYTM_1, ORDINAL1, XBOOLE_0;
 notations TARSKI, XBOOLE_0, SUBSET_1, ORDINAL1, NUMBERS, XCMPLX_0,
      XXREAL_0, XREAL_0, INT_1, CARD_1, NAT_1;
 constructors XBOOLE_0, XXREAL_0, NAT_1, REAL_1, INT_1, CARD_1;
 registrations XXREAL_0, XREAL_0, NAT_1, INT_1, ORDINAL1, CARD_1;
 requirements REAL, NUMERALS, SUBSET, BOOLE, ARITHM;
 theorems NAT_1;
begin
scheme SF{F(Nat)->Nat, a,b,g()->Nat}: F(b()) <> g()
provided
A: F(a()) <> g() & ... & F(b()) <> g() and
B: a() <= b()
proof
 thus thesis by A,B;
end;
scheme TB{P[Nat], a,b()->Nat}: P[b()]
provided
A: P[a()] & ... & P[b()] and
B: a() <= b()
proof
 thus thesis by A,B;
end;
scheme TA{P[Nat], a,b()->Nat}: P[a()]
provided
A: P[a()] & ... & P[b()] and
B: a() <= b()
proof
 thus thesis by A,B;
end;
scheme TQ{P[Nat], a,b()->Nat}:
 for i being Nat st a() <= i & i <= b() holds P[i]
provided
A: P[a()] & ... & P[b()]
proof
 thus thesis by A;
end;
scheme TF{P[Nat], a,b()->Nat}: P[a()] & ... & P[b()]
provided
A: for i being Nat st a() <= i & i <= b() holds P[i]
proof
 thus thesis by A;
end;
scheme TE{P[Nat], a,b()->Nat}:
 ex i being Nat st a() <= i & i <= b() & P[i]
provided
A: P[a()] or ... or P[b()]
proof
 thus thesis by A;
end;
"""

RELS = {"=": lambda a, b: a == b, "<>": lambda a, b: a != b,
        "<=": lambda a, b: a <= b, "<": lambda a, b: a < b,
        ">=": lambda a, b: a >= b, ">": lambda a, b: a > b}


class Def:
    """A private functor ('fun'), a private predicate ('pred') or a `set`."""

    def __init__(self, kind, name, body):
        self.kind, self.name, self.body = kind, name, body


# ---- meaning -------------------------------------------------------------

def ev(t, env):
    k = t[0]
    if k == "num":
        return t[1]
    if k == "hole":
        return env[t[1]]
    if k == "add":
        return ev(t[1], env) + ev(t[2], env)
    if k == "mul":
        return ev(t[1], env) * ev(t[2], env)
    if k == "fun":
        return ev(t[1].body, dict(env, **{"$1": ev(t[2], env)}))
    if k == "set":
        return ev(t[1].body, env)
    if k == "rel":
        return RELS[t[1]](ev(t[2], env), ev(t[3], env))
    if k == "not":
        return not ev(t[1], env)
    if k == "and":
        return ev(t[1], env) and ev(t[2], env)
    if k == "or":
        return ev(t[1], env) or ev(t[2], env)
    if k == "pred":
        return ev(t[1].body, dict(env, **{"$1": ev(t[2], env)}))
    if k in ("flex", "quant"):
        _, kind, h, lo, hi, body = t
        vals = (ev(body, dict(env, **{h: i}))
                for i in range(ev(lo, env), ev(hi, env) + 1))
        return all(vals) if kind == "and" else any(vals)
    raise ValueError(k)


def subst(t, h, new):
    if not isinstance(t, tuple):
        return t
    if t[0] == "hole" and t[1] == h:
        return new
    return tuple(subst(x, h, new) for x in t)


def swap_def(t, old, new):
    if t is old:
        return new
    if not isinstance(t, tuple):
        return t
    return tuple(swap_def(x, old, new) for x in t)


def uses(t, h):
    if not isinstance(t, tuple):
        return False
    if t[0] == "hole" and t[1] == h:
        return True
    return any(uses(x, h) for x in t)


def is_elem(t, hval):
    """Mizar gives the term the type `Element of NAT` (a numeral, or a sum
    or product by the redefinition for such terms), not only `Nat`.
    Found by experiment: `x+2`, `6+6` and `(x+1)+(x+1)` are the functor of
    the redefinition, `x+x` and `2+x` are not; `4*2` is, `x*2` and `2*x`
    are not. `hval` gives the answer for the holes named in it."""
    k = t[0]
    if k == "num":
        return True
    if k == "hole":
        return hval.get(t[1], False)
    if k == "add":
        return is_elem(t[2], hval)
    if k == "mul":
        return is_elem(t[1], hval) and is_elem(t[2], hval)
    if k in ("fun", "set"):
        return is_elem(t[1].body, {})
    raise ValueError(k)


def functor_differs(t, h, e_lo, e_hi):
    """Some sum or product over the hole h is another functor with the
    lower limit in place of h than with the upper one."""
    if not isinstance(t, tuple) or not uses(t, h):
        return False
    if t[0] in ("add", "mul") and (is_elem(t, {h: e_lo}) != is_elem(t, {h: e_hi})):
        return True
    return any(functor_differs(x, h, e_lo, e_hi) for x in t)


def amb(t, seen=None):
    """The index of `A(lo) & ... & A(hi)` is read by Mizar in another way
    than here. Mizar takes as the index the first place where the two
    formulas differ. `k*2` and `4*2` are different functors (the second is
    the redefinition for `Element of NAT`), so in `k*2 <> 3 & ... & 4*2 <> 3`
    the index runs from k*2 to 4*2, not from k to 4; the same holds for
    `k+k` and `6+6`. Such a formula has another meaning than `ev` gives,
    and its tests are not counted."""
    seen = set() if seen is None else seen
    if isinstance(t, Def):
        if id(t) in seen:
            return False
        seen.add(id(t))
        return amb(t.body, seen)
    if not isinstance(t, tuple):
        return False
    if t[0] == "flex" and functor_differs(
            t[5], t[2], is_elem(t[3], {}), is_elem(t[4], {})):
        return True
    return any(amb(x, seen) for x in t)


def nums(t, path=()):
    """Paths of the numerals of a tree (not inside definitions)."""
    if not isinstance(t, tuple):
        return []
    if t[0] == "num":
        return [path]
    out = []
    for i, x in enumerate(t):
        out += nums(x, path + (i,))
    return out


def put(t, path, new):
    if not path:
        return new
    return t[:path[0]] + (put(t[path[0]], path[1:], new),) + t[path[0] + 1:]


def get(t, path):
    for i in path:
        t = t[i]
    return t


# ---- text ----------------------------------------------------------------

def tx(t):
    k = t[0]
    if k == "num":
        return str(t[1])
    if k == "hole":
        return t[1]
    if k == "add":
        return "(%s+%s)" % (tx(t[1]), tx(t[2]))
    if k == "mul":
        return "(%s*%s)" % (tx(t[1]), tx(t[2]))
    if k == "fun":
        return "%s(%s)" % (t[1].name, tx(t[2]))
    if k == "set":
        return t[1].name
    if k == "rel":
        return "%s %s %s" % (tx(t[2]), t[1], tx(t[3]))
    if k == "not":
        return "not (%s)" % tx(t[1])
    if k in ("and", "or"):
        return "(%s %s %s)" % (tx(t[1]), "&" if k == "and" else "or", tx(t[2]))
    if k == "pred":
        return "%s[%s]" % (t[1].name, tx(t[2]))
    if k == "flex":
        _, kind, h, lo, hi, body = t
        op = "&" if kind == "and" else "or"
        return "((%s) %s ... %s (%s))" % (
            tx(subst(body, h, lo)), op, op, tx(subst(body, h, hi)))
    if k == "quant":
        _, kind, h, lo, hi, body = t
        if kind == "and":
            return "(for %s being Nat st %s <= %s & %s <= %s holds %s)" % (
                h, tx(lo), h, h, tx(hi), tx(body))
        return "(ex %s being Nat st %s <= %s & %s <= %s & %s)" % (
            h, tx(lo), h, h, tx(hi), tx(body))
    raise ValueError(k)


# ---- random statements ---------------------------------------------------

class Gen:
    def __init__(self, rnd):
        self.r = rnd
        self.n = 0
        self.funs, self.preds, self.sets = [], [], []
        self.free = []      # ["k"] in a block with `let k be Nat`

    def fresh(self, p):
        self.n += 1
        return "%s%d" % (p, self.n)

    def term(self, holes, depth=2, must=None):
        for _ in range(50):
            t = self.term1(holes, depth, must)
            if not must or uses(t, must):
                return t
        return ("add", ("hole", must), t)

    def term1(self, holes, depth, must):
        r = self.r
        if must and (depth == 0 or r.random() < 0.45):
            return ("hole", must)
        c = r.random()
        if depth == 0 or c < 0.3:
            if holes and r.random() < 0.6:
                return ("hole", r.choice(holes))
            if self.sets and r.random() < 0.15:
                return ("set", r.choice(self.sets))
            return ("num", r.randint(0, 4))
        if c < 0.65:
            a, b = self.term(holes, depth - 1, must), self.term(holes, depth - 1)
            if r.random() < 0.5:
                a, b = b, a
            return ("add", a, b)
        if c < 0.75:
            a, b = self.term(holes, depth - 1, must), ("num", r.randint(0, 3))
            if r.random() < 0.5:
                a, b = b, a
            return ("mul", a, b)
        if self.funs:
            return ("fun", r.choice(self.funs), self.term(holes, depth - 1, must))
        return self.term(holes, depth - 1, must)

    def atom(self, holes, must=None):
        r = self.r
        if self.preds and r.random() < 0.25:
            return ("pred", r.choice(self.preds), self.term(holes, 1, must))
        a, b = self.term(holes, 2, must), self.term(holes, 1)
        if r.random() < 0.3:
            a, b = b, a
        return ("rel", r.choice(list(RELS)), a, b)

    def body(self, holes, must=None, depth=1):
        """A formula in which the hole `must` occurs (when given)."""
        for _ in range(50):
            f = self.body1(holes, must, depth)
            if not must or uses(f, must):
                return f
        return ("and", f, ("rel", ">=", ("hole", must), ("num", 0)))

    def body1(self, holes, must, depth):
        r = self.r
        c = r.random()
        if depth > 0 and c < 0.22:
            return self.flex(holes, must, depth - 1)
        if c < 0.34:
            return ("not", self.atom(holes, must))
        if c < 0.5:
            a, b = self.atom(holes, must), self.atom(holes)
            if r.random() < 0.5:
                a, b = b, a
            return (r.choice(["and", "or"]), a, b)
        return self.atom(holes, must)

    def flex(self, holes, outer=None, depth=1, kind=None):
        """`A(lo) & ... & A(hi)`; with `outer`, that hole is in A or in a limit."""
        r = self.r
        h = self.fresh("j")
        kind = kind or r.choice(["and", "and", "or"])
        lo = r.randint(0, 3)
        hi = lo + r.randint(1, 3) if r.random() < 0.9 or lo == 0 else lo - 1
        lo, hi = ("num", lo), ("num", hi)
        if self.free and not outer and r.random() < 0.5:
            k = ("hole", self.free[0])
            a = r.randint(0, 2)
            b = a + r.randint(1, 3)
            lo, hi = r.choice([
                (("add", k, ("num", a)), ("add", k, ("num", b))),
                (("add", ("num", a), k), ("add", ("num", b), k)),
                (k, ("add", k, ("num", b))),
                (("num", 0), k), (k, ("num", 3)), (("num", a), ("add", k, ("num", b)))])
        body = None
        if outer and r.random() < 0.4:
            # the outer index is a limit of this formula
            if r.random() < 0.5:
                hi = ("hole", outer)
            else:
                lo = ("hole", outer)
            body = self.body(holes + [h], h, depth)
        if body is None:
            for _ in range(20):
                body = self.body(holes + [h] + ([outer] if outer else []), h, depth)
                if not outer or uses(body, outer):
                    break
                # put the outer hole into the body by hand
                body = ("and", body, self.atom(holes + [h], outer))
                break
        return ("flex", kind, h, lo, hi, body)

    def closed(self):
        r = self.r
        c = r.random()
        if c < 0.55:
            return self.flex(self.free, None, 1)
        if c < 0.7:
            f = self.flex(self.free, None, 1)
            return ("quant",) + f[1:]
        return self.body(self.free, None, 0)


def mutate(g, f):
    """A statement near f: one numeral, relation, limit or definition changed."""
    r = g.r
    for _ in range(10):
        c = r.random()
        if c < 0.45:
            ps = nums(f)
            if not ps:
                continue
            p = r.choice(ps)
            v = get(f, p)[1] + r.choice([-1, 1, 1, 2])
            if v < 0:
                continue
            return put(f, p, ("num", v))
        if c < 0.6 and f[0] in ("flex", "quant"):
            return (r.choice(["flex", "quant"]), r.choice(["and", "or"])) + f[2:]
        if c < 0.8:
            ds = [d for d in g.funs + g.preds + g.sets if has_def(f, d)]
            if not ds:
                continue
            d = r.choice(ds)
            others = [e for e in {"fun": g.funs, "pred": g.preds, "set": g.sets}[d.kind]
                      if e is not d]
            if not others:
                continue
            return swap_def(f, d, r.choice(others))
        if f[0] in ("flex", "quant"):
            return f[:5] + (mutate(g, f[5]),)
        if f[0] == "rel":
            return ("rel", r.choice(list(RELS))) + f[2:]
    return f


def has_def(t, d):
    if t is d:
        return True
    return isinstance(t, tuple) and any(has_def(x, d) for x in t)


# ---- an article ----------------------------------------------------------

class Article:
    def __init__(self):
        self.lines = ENV.rstrip("\n").split("\n")
        self.tests = []
        self.labels = {}     # label -> lines of the fact
        self.amb = set()     # labels of the facts with an ambiguous index

    def emit(self, text, ind=1):
        """Writes text, broken into lines of at most 78 characters."""
        first = len(self.lines) + 1
        cur = " " * ind
        for w in text.split(" "):
            if len(cur) + len(w) + 1 > 78 and cur.strip():
                self.lines.append(cur.rstrip())
                cur = " " * (ind + 1)
            cur += w + " "
        self.lines.append(cur.rstrip())
        return first, len(self.lines)

    def test(self, kind, truth, span, text, f=None):
        self.tests.append({"kind": kind, "true": truth, "from": span[0],
                           "to": span[1], "text": text,
                           "amb": f is not None and amb(f)})


def truth(f, free):
    """True: holds for every k; False: fails for some k (k is 0..3)."""
    try:
        if free:
            return all(ev(f, {free[0]: k}) for k in range(4))
        return ev(f, {})
    except (KeyError, RecursionError):
        return None


def near_limit(rnd, t):
    if t[0] == "num":
        return ("num", max(0, t[1] + rnd.choice([-1, 0, 0, 1])))
    return rnd.choice([t, t, ("add", t, ("num", 1))])


def block(art, rnd):
    """One theorem: definitions, facts and tests."""
    g = Gen(rnd)
    if rnd.random() < 0.5:
        g.free = ["k"]
        art.emit("theorem for k being Nat st k <= 3 holds 0 = 0", 0)
        art.emit("proof", 0)
        art.emit("let k be Nat;")
        art.emit("assume K0: k <= 3;")
    else:
        art.emit("theorem 0 = 0", 0)
        art.emit("proof", 0)

    def safe(f):
        return truth(f, g.free)

    for i in range(rnd.randint(1, 2)):
        d = Def("fun", "F%d" % i, g.term(["$1"] + g.free, 2, "$1"))
        art.emit("deffunc %s(Nat) = %s;" % (d.name, tx(d.body)))
        g.funs.append(d)
    for i in range(rnd.randint(0, 1)):
        d = Def("set", "x%d" % i, g.term(g.free, 2))
        art.emit("set %s = %s;" % (d.name, tx(d.body)))
        g.sets.append(d)
    for i in range(rnd.randint(1, 3)):
        d = Def("pred", "P%d" % i, g.body(["$1"] + g.free, "$1", 1))
        art.emit("defpred %s[Nat] means %s;" % (d.name, tx(d.body)))
        g.preds.append(d)

    facts = []   # (label, formula)

    def fact(f):
        lab = "A%d" % (len(art.labels) + 1)
        span = art.emit("%s: %s;" % (lab, tx(f)))
        art.labels[lab] = span
        if amb(f):
            art.amb.add(lab)
        art.test("bare", True, span, tx(f), f)
        facts.append((lab, f))
        return lab

    def try_stmt(kind, f, just):
        v = safe(f)
        if v is None:
            return
        if g.free and rnd.random() < 0.3:
            just = just + ",K0" if " by " in just else just if just else " by K0"
        span = art.emit("%s%s;" % (tx(f), just))
        art.test(kind, v, span, tx(f) + just, f)

    # facts: random statements that are true, and for every predicate a range
    for _ in range(rnd.randint(4, 8)):
        f = g.closed()
        v = safe(f)
        if v is True:
            fact(f)
        elif v is False:
            if rnd.random() < 0.5 and facts:
                js = rnd.sample(facts, min(len(facts), rnd.randint(1, 2)))
                try_stmt("bare-by", f, " by " + ",".join(l for l, _ in js))
            else:
                try_stmt("bare", f, "")
    rng = {}
    for d in g.preds + g.funs:
        for _ in range(6):
            lo = rnd.randint(0, 3)
            hi = lo + rnd.randint(1, 3)
            h = g.fresh("j")
            if d.kind == "pred":
                body = ("pred", d, ("hole", h))
                c = None
            else:
                c = ("num", rnd.randint(0, 6))
                body = ("rel", "<>", ("fun", d, ("hole", h)), c)
            kind = rnd.choice(["and", "and", "and", "or"]) if d.kind == "pred" else "and"
            f = (rnd.choice(["flex", "flex", "quant"]), kind, h, ("num", lo), ("num", hi), body)
            if safe(f) is True:
                rng.setdefault(d, []).append((fact(f), f, c))
                break
    le = {}

    def le_fact(a, b):
        if (a, b) not in le:
            le[a, b] = fact(("rel", "<=", ("num", a), ("num", b)))
        return le[a, b]

    # tests: a statement near a fact, justified by the fact
    for lab, f in list(facts):
        for _ in range(2):
            c = rnd.random()
            if f[0] in ("flex", "quant") and c < 0.35:
                lo, hi = f[3], f[4]
                if lo[0] == "num" and hi[0] == "num":
                    i = ("num", rnd.randint(max(0, lo[1] - 1), hi[1] + 1))
                else:
                    i = rnd.choice([lo, hi, ("add", lo, ("num", 1)), ("add", hi, ("num", 1)),
                                    ("num", rnd.randint(0, 5))])
                t = subst(f[5], f[2], i)
                try_stmt("instance", t, " by " + lab)
            elif f[0] in ("flex", "quant") and c < 0.55:
                t = (rnd.choice(["flex", "quant"]),) + f[1:3] + (
                    near_limit(rnd, f[3]), near_limit(rnd, f[4]), f[5])
                try_stmt("range", t, " by " + lab)
            else:
                t = mutate(g, f)
                if t != f:
                    try_stmt("near", t, " by " + lab)

    # tests: a proof of `A & ... & B` or of `for`
    for _ in range(rnd.randint(2, 4)):
        f = g.flex(g.free, None, 1, "and")
        if rnd.random() < 0.3:
            f = ("quant",) + f[1:]
        if rnd.random() < 0.5 and facts:
            cand = [x for _, x in facts if x[0] in ("flex", "quant") and x[1] == "and"]
            if cand:
                f = mutate(g, rnd.choice(cand))
        v = safe(f)
        if v is None or f[0] not in ("flex", "quant") or f[1] != "and":
            continue
        _, _, h, lo, hi, body = f
        c = rnd.random()
        if c < 0.3:
            how, step = "proof-index", tx(subst(body, h, ("hole", "j")))
        elif c < 0.6:
            how, step = "proof-left", tx(subst(body, h, lo))
        elif c < 0.8:
            other = mutate(g, f)
            how, step = "proof-near", tx(subst(other[5], other[2], ("hole", "j")))
        else:
            how, step = "proof-thesis", "thesis"
        by = ""
        if facts and rnd.random() < 0.5:
            by = " by " + rnd.choice(facts)[0]
        first = art.emit(tx(f))[0]
        art.emit("proof")
        art.emit("let j be Nat;", 2)
        art.emit("assume %s <= j & j <= %s;" % (tx(lo), tx(hi)), 2)
        art.emit("%s %s%s;" % (rnd.choice(["thus", "hence"]), step, by), 2)
        last = art.emit("end;")[1]
        art.test(how, v, (first, last), tx(f) + " / " + step + by, f)

    # tests: schemes
    for d, lst in rng.items():
        for lab, f, c in lst:
            _, kind, h, lo, hi, body = f
            lo, hi = lo[1], hi[1]
            e = d
            if rnd.random() < 0.3:
                others = [x for x in (g.preds if d.kind == "pred" else g.funs) if x is not d]
                if others:
                    e = rnd.choice(others)     # the conclusion about another definition
            a = max(0, lo + rnd.choice([0, 0, 0, -1, 1]))
            b = max(0, hi + rnd.choice([0, 0, 0, -1, 1]))
            if d.kind == "fun":
                if f[0] != "flex":
                    continue
                t = ("rel", "<>", ("fun", e, ("num", b)), c)
                try_stmt("scheme", t, " from SF(%s,%s)" % (lab, le_fact(lo, hi)))
                continue
            p = lambda x: ("pred", e, x)
            if f[0] == "flex" and kind == "and":
                s = rnd.choice(["TB", "TA", "TQ"])
                if s == "TB":
                    try_stmt("scheme", p(("num", b)), " from TB(%s,%s)" % (lab, le_fact(lo, hi)))
                elif s == "TA":
                    try_stmt("scheme", p(("num", a)), " from TA(%s,%s)" % (lab, le_fact(lo, hi)))
                else:
                    t = ("quant", "and", "i", ("num", a), ("num", b), p(("hole", "i")))
                    try_stmt("scheme", t, " from TQ(%s)" % lab)
            elif f[0] == "flex":
                t = ("quant", "or", "i", ("num", a), ("num", b), p(("hole", "i")))
                try_stmt("scheme", t, " from TE(%s)" % lab)
            elif kind == "and":
                t = ("flex", "and", g.fresh("j"), ("num", a), ("num", b), p(("hole", h)))
                t = t[:5] + (subst(t[5], h, ("hole", t[2])),)
                try_stmt("scheme", t, " from TF(%s)" % lab)

    # tests: a definition with the same name in an inner block
    olds = [d for d in g.funs + g.preds + g.sets if any(has_def(f, d) for _, f in facts)]
    if olds:
        d = rnd.choice(olds)
        keep = g.funs, g.preds, g.sets
        g.funs = [x for x in g.funs if x is not d]
        g.preds = [x for x in g.preds if x is not d]
        g.sets = [x for x in g.sets if x is not d]
        if d.kind == "fun":
            new = Def("fun", d.name, g.term(["$1"], 2, "$1"))
            head = "deffunc %s(Nat) = %s;" % (new.name, tx(new.body))
        elif d.kind == "set":
            new = Def("set", d.name, g.term([], 2))
            head = "set %s = %s;" % (new.name, tx(new.body))
        else:
            new = Def("pred", d.name, g.body(["$1"], "$1", 1))
            head = "defpred %s[Nat] means %s;" % (new.name, tx(new.body))
        g.funs, g.preds, g.sets = keep
        art.emit("now")
        art.emit(head, 2)
        for lab, f in facts:
            if has_def(f, d):
                t = swap_def(f, d, new)
                v = safe(t)
                if v is not None:
                    span = art.emit("%s by %s;" % (tx(t), lab), 2)
                    art.test("shadow", v, span, head + " " + tx(t) + " by " + lab, t)
        art.emit("end;")
    art.emit("thus thesis;")
    art.emit("end;", 0)


def make(seed, n):
    rnd = random.Random("%s/%d" % (seed, n))
    art = Article()
    for _ in range(4):
        block(art, rnd)
    art.emit("theorem 0 = 0", 0)
    art.emit("proof", 0)
    sent = art.emit("1 = 2;")[0]
    art.emit("thus thesis;")
    art.emit("end;", 0)
    return art, sent


# ---- running -------------------------------------------------------------

def run(seed, n, bindir, out):
    name = "g%06d" % n
    art, sent = make(seed, n)
    d = os.path.join(out, "work", name)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, name + ".miz"), "w") as f:
        f.write("\n".join(art.lines) + "\n")
    env = dict(os.environ, LC_ALL="C")
    res = {"name": name, "tests": art.tests, "broken": None}
    try:
        for prog, arg in (("makeenv", [name]), ("verifier", ["-q", name])):
            subprocess.run([os.path.join(bindir, prog)] + arg, cwd=d, env=env, timeout=120,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        errs = [tuple(int(x) for x in l.split()[:3])
                for l in open(os.path.join(d, name + ".err")) if l.strip()]
    except (subprocess.TimeoutExpired, OSError, ValueError) as e:
        res["broken"] = "run: %r" % (e,)
        return res
    bad = sorted({c for _, _, c in errs if c >= 100 and not 280 <= c <= 289})
    if bad:
        res["broken"] = "errors %s" % bad
    elif not any(l == sent and c == 4 for l, _, c in errs):
        res["broken"] = "the last step was not checked"
    # a fact with an error in the formula itself proves everything: Mizar
    # reports no second error for a step that uses it
    void = {lab for lab, (a, b) in art.labels.items()
            if any(a <= l <= b and c >= 100 for l, _, c in errs)}
    for t in art.tests:
        t["errors"] = sorted({c for l, _, c in errs if t["from"] <= l <= t["to"]})
        t["void"] = t["amb"] or any(w in void or w in art.amb
                                    for w in re.findall(r"\bA\d+\b", t["text"]))
    if not res["broken"] and not any(not t["true"] and not t["errors"] and not t["void"]
                                     for t in art.tests):
        for fn in os.listdir(d):          # keep only the articles with findings
            os.remove(os.path.join(d, fn))
        os.rmdir(d)
    return res


def main():
    if len(sys.argv) < 5 or "MIZFILES" not in os.environ:
        sys.exit(__doc__)
    seed, count, bindir, out = sys.argv[1], int(sys.argv[2]), os.path.abspath(sys.argv[3]), sys.argv[4]
    jobs = int(sys.argv[5]) if len(sys.argv) > 5 else 8
    os.makedirs(out, exist_ok=True)
    stat = collections.Counter()
    broken = collections.Counter()
    findings = []
    with ThreadPoolExecutor(jobs) as ex:
        for res in ex.map(lambda n: run(seed, n, bindir, out), range(count)):
            if res["broken"]:
                broken[res["broken"]] += 1
                continue
            for t in res["tests"]:
                if t["void"]:
                    stat["void"] += 1
                    continue
                stat[t["kind"], t["true"], not t["errors"]] += 1
                if not t["true"] and not t["errors"]:
                    findings.append(dict(t, article=res["name"]))
    with open(os.path.join(out, "findings.jsonl"), "w") as f:
        for x in findings:
            f.write(json.dumps(x) + "\n")
    nvoid = stat.pop("void", 0)
    lines = ["seed %s, %d articles, %d broken %s" % (seed, count, sum(broken.values()), dict(broken)),
             "kind          false:accepted/all   true:accepted/all"]
    for k in sorted({k[0] for k in stat}):
        lines.append("%-13s %8d/%-8d %10d/%-8d" % (
            k, stat[k, False, True], stat[k, False, True] + stat[k, False, False],
            stat[k, True, True], stat[k, True, True] + stat[k, True, False]))
    lines.append("tests not counted (a fact with an error in its formula, or an index"
                 " read in another way, see amb): %d" % nvoid)
    lines.append("FINDINGS: %d (false statements accepted), see findings.jsonl" % len(findings))
    open(os.path.join(out, "summary.txt"), "w").write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
