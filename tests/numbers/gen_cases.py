#!/usr/bin/env python3
"""Generates the call list for numdrv (characterization of base/numbers.pas).

Deterministic: the same seed always gives the same cases.txt.
Usage: gen_cases.py [SEED] > cases.txt

Inputs stay inside the domain the Pascal code handles: non-empty strings of
digits with an optional leading '-'.  _Div and _Mod get non-negative
arguments only (numbers.pas: "All _XXX functions presuppose that arguments
are positive").  Complex numbers use at most 19-digit parts (their
division is slow).  Some integers are deliberately non-canonical (leading zeros,
"-0", "-007"), because Add, Sub, Mul, ... normalize them in checkzero.
Denominators are positive, as everywhere in Mizar.  IsPrime gets small
values only: its trial division is slow.
"""
import random
import sys

SEED = int(sys.argv[1]) if len(sys.argv) > 1 else 20261204
rnd = random.Random(SEED)
PER_OP = 400

SPECIAL = ["0", "1", "2", "9", "10", "99", "100", "101", "255", "256",
           "999999999", "1000000000", "2147483647", "2147483648",
           "4294967295", "4294967296", "9223372036854775807",
           "9223372036854775808", "18446744073709551616",
           "9" * 40, "1" + "0" * 40, "1" + "0" * 39 + "1"]


def digits(n):
    """A canonical non-negative integer with n digits."""
    if n == 1:
        return str(rnd.randint(0, 9))
    return str(rnd.randint(1, 9)) + "".join(str(rnd.randint(0, 9)) for _ in range(n - 1))


def nat(big=True):
    r = rnd.random()
    if r < 0.15:
        return rnd.choice(SPECIAL)
    if r < 0.45:
        return str(rnd.randint(0, 30))
    if r < 0.75 or not big:
        return digits(rnd.randint(1, 19))
    if r < 0.97:
        return digits(rnd.randint(20, 80))
    return digits(rnd.randint(250, 320))


def noncanonical(s):
    """Same value written with leading zeros (or "-0" for zero)."""
    neg = s.startswith("-")
    body = s.lstrip("-")
    body = "0" * rnd.randint(1, 3) + body
    if body.strip("0") == "" and rnd.random() < 0.5:
        return "-0"
    return ("-" if neg else "") + body


def integer(allow_noncanonical=True, big=True):
    s = nat(big)
    if s != "0" and rnd.random() < 0.5:
        s = "-" + s
    if allow_noncanonical and rnd.random() < 0.05:
        s = noncanonical(s)
    return s


def positive(big=True):
    s = nat(big)
    return "1" if s == "0" else s


def rational(big=True):
    """Num Den; mostly small, sometimes unreduced or large."""
    if rnd.random() < 0.6:
        num = str(rnd.randint(-30, 30))
        den = str(rnd.randint(1, 30))
    else:
        num, den = integer(False, big), positive(big)
    return [num, den]


def reduced_rational():
    """Up to 19 digits: complex division of huge numbers is very slow."""
    from math import gcd
    n, d = (int(x) for x in rational(big=False))
    g = gcd(n, d) or 1
    return [str(n // g), str(d // g)]


def complex_():
    if rnd.random() < 0.3:
        return reduced_rational() + ["0", "1"]
    return reduced_rational() + reduced_rational()


def longint():
    r = rnd.random()
    if r < 0.1:
        return str(rnd.choice([0, 1, -1, 2147483647, -2147483648]))
    if r < 0.6:
        return str(rnd.randint(-30, 30))
    return str(rnd.randint(-2**31, 2**31 - 1))


def same_or_other(gen):
    """A pair whose two halves are equal now and then."""
    a = gen()
    return (a, a) if rnd.random() < 0.1 else (a, gen())


OPS = {
    "Add": lambda: [integer(), integer()],
    "Sub": lambda: [integer(), integer()],
    "Mul": lambda: [integer(), integer()],
    "Diva": lambda: [integer(), integer()],
    "_Div": lambda: [nat(), nat()],
    "_Mod": lambda: [nat(), nat()],
    "GCD": lambda: [integer(), integer()],
    "LCM": lambda: [integer(), integer()],
    "Abs": lambda: [integer()],
    "IsPrime": lambda: [str(rnd.choice([rnd.randint(-5, 200), rnd.randint(0, 10**6)]))],
    "Divides": lambda: [integer(), integer()],
    "RationalReduce": lambda: rational(),
    "RationalAdd": lambda: rational() + rational(),
    "RationalSub": lambda: rational() + rational(),
    "RationalNeg": lambda: rational(),
    "RationalMult": lambda: rational() + rational(),
    "RationalInv": lambda: rational(),
    "RationalDiv": lambda: rational() + rational(),
    "RationalEq": lambda: [x for p in same_or_other(reduced_rational) for x in p],
    "RationalLE": lambda: [x for p in same_or_other(rational) for x in p],
    "RationalGT": lambda: [x for p in same_or_other(rational) for x in p],
    "IsIntegerNumber": lambda: complex_(),
    "IsNaturalNumber": lambda: complex_(),
    "IsPrimeNumber": lambda: [str(rnd.randint(-5, 5000)), "1", "0", "1"]
                             if rnd.random() < 0.7 else complex_(),
    "AreEqComplex": lambda: [x for p in same_or_other(complex_) for x in p],
    "IsEqWithInt": lambda: ([str(rnd.randint(-30, 30)), "1", "0", "1"]
                            if rnd.random() < 0.5 else complex_()) + [longint()],
    "IsRationalLE": lambda: [x for p in same_or_other(complex_) for x in p],
    "IsRationalGT": lambda: [x for p in same_or_other(complex_) for x in p],
    "IntToComplex": lambda: [longint()],
    "ComplexAdd": lambda: complex_() + complex_(),
    "ComplexSub": lambda: complex_() + complex_(),
    "ComplexNeg": lambda: complex_(),
    "ComplexMult": lambda: complex_() + complex_(),
    "ComplexInv": lambda: complex_(),
    "ComplexDiv": lambda: complex_() + complex_(),
    "ComplexNorm": lambda: complex_(),
    "CompareInt": lambda: list(same_or_other(longint)),
    "CompareIntStr": lambda: list(same_or_other(lambda: integer(False))),
    "CompareComplex": lambda: [x for p in same_or_other(complex_) for x in p],
}

# Fixed edge cases first, then random ones.
EDGE = [
    "Add 0 0", "Add -0 0", "Add 007 -7", "Sub 5 5", "Sub -5 -5", "Mul -0 5",
    "Mul -1 0", "Diva 7 0", "Diva -7 2", "Diva 0 -3", "_Div 0 5", "_Div 5 0",
    "_Div 0 0", "_Mod 5 0", "_Mod 0 5", "_Mod 10 10", "_Div 1000000 1000",
    "_Div 1000001 1000", "GCD 0 0", "GCD 0 -5", "GCD 1 0", "LCM 0 0",
    "LCM 0 5", "LCM -4 6", "Divides 0 0", "Divides 0 5", "Divides 5 0",
    "IsPrime 0", "IsPrime 1", "IsPrime 2", "IsPrime -7", "IsPrime 1000003",
    "RationalInv 0 1", "RationalDiv 1 2 0 1", "RationalReduce 0 5",
    "ComplexDiv 1 1 0 1 0 1 0 1", "ComplexInv 0 1 0 1",
    "IsEqWithInt -2147483648 1 0 1 -2147483648", "IntToComplex -2147483648",
    "CompareIntStr 0 -0", "CompareIntStr 007 7",
]


def main():
    for line in EDGE:
        print(line)
    for op, gen in OPS.items():
        for _ in range(PER_OP):
            print(op, " ".join(gen()))


main()
