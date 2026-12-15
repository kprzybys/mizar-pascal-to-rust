// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The call format of tests/numbers/numdrv.dpr: one call per line,
//! `OP arg ...`, answered by one line. Integers are strings, a Rational is
//! two tokens (Num Den), an RComplex four (Re.Num Re.Den Im.Num Im.Den),
//! booleans are true/false. Shared by the numdrv binary and the tests, so
//! that the Rust port can be checked against the Pascal golden output.

use crate::*;

struct Args<'a> {
    op: &'a str,
    tokens: std::slice::Iter<'a, &'a str>,
}

impl<'a> Args<'a> {
    fn s(&mut self) -> Result<String, String> {
        self.tokens
            .next()
            .map(|t| t.to_string())
            .ok_or_else(|| format!("missing argument for {}", self.op))
    }

    fn i(&mut self) -> Result<i32, String> {
        let t = self.s()?;
        t.parse().map_err(|_| format!("not an integer: {}", t))
    }

    fn r(&mut self) -> Result<Rational, String> {
        Ok(Rational {
            num: self.s()?,
            den: self.s()?,
        })
    }

    fn c(&mut self) -> Result<RComplex, String> {
        Ok(RComplex {
            re: self.r()?,
            im: self.r()?,
        })
    }
}

fn b(v: bool) -> String {
    if v { "true" } else { "false" }.to_string()
}

fn rs(r: &Rational) -> String {
    format!("{} {}", r.num, r.den)
}

fn cs(z: &RComplex) -> String {
    format!("{} {}", rs(&z.re), rs(&z.im))
}

/// Answers one call line; Ok(None) for a blank line.
pub fn call(line: &str) -> Result<Option<String>, String> {
    let tokens: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
    let Some((&op, rest)) = tokens.split_first() else {
        return Ok(None);
    };
    let mut a = Args {
        op,
        tokens: rest.iter(),
    };
    let out = match op {
        "Add" => add(&a.s()?, &a.s()?),
        "Sub" => sub(&a.s()?, &a.s()?),
        "Mul" => mul(&a.s()?, &a.s()?),
        "Diva" => diva(&a.s()?, &a.s()?),
        "_Div" => div_pos(&a.s()?, &a.s()?),
        "_Mod" => mod_pos(&a.s()?, &a.s()?),
        "GCD" => gcd(&a.s()?, &a.s()?),
        "LCM" => lcm(&a.s()?, &a.s()?),
        "Abs" => abs(&a.s()?),
        "IsPrime" => b(is_prime(&a.s()?)),
        "Divides" => b(divides(&a.s()?, &a.s()?)),
        "RationalReduce" => {
            let mut r = a.r()?;
            rational_reduce(&mut r);
            rs(&r)
        }
        "RationalAdd" => rs(&rational_add(&a.r()?, &a.r()?)),
        "RationalSub" => rs(&rational_sub(&a.r()?, &a.r()?)),
        "RationalNeg" => rs(&rational_neg(&a.r()?)),
        "RationalMult" => rs(&rational_mult(&a.r()?, &a.r()?)),
        "RationalInv" => rs(&rational_inv(&a.r()?)),
        "RationalDiv" => rs(&rational_div(&a.r()?, &a.r()?)),
        "RationalEq" => b(rational_eq(&a.r()?, &a.r()?)),
        "RationalLE" => b(rational_le(&a.r()?, &a.r()?)),
        "RationalGT" => b(rational_gt(&a.r()?, &a.r()?)),
        "IsIntegerNumber" => b(is_integer_number(&a.c()?)),
        "IsNaturalNumber" => b(is_natural_number(&a.c()?)),
        "IsPrimeNumber" => b(is_prime_number(&a.c()?)),
        "AreEqComplex" => b(are_eq_complex(&a.c()?, &a.c()?)),
        "IsEqWithInt" => b(is_eq_with_int(&a.c()?, a.i()?)),
        "IsRationalLE" => b(is_rational_le(&a.c()?, &a.c()?)),
        "IsRationalGT" => b(is_rational_gt(&a.c()?, &a.c()?)),
        "IntToComplex" => cs(&int_to_complex(a.i()?)),
        "ComplexAdd" => cs(&complex_add(&a.c()?, &a.c()?)),
        "ComplexSub" => cs(&complex_sub(&a.c()?, &a.c()?)),
        "ComplexNeg" => cs(&complex_neg(&a.c()?)),
        "ComplexMult" => cs(&complex_mult(&a.c()?, &a.c()?)),
        "ComplexInv" => cs(&complex_inv(&a.c()?)),
        "ComplexDiv" => cs(&complex_div(&a.c()?, &a.c()?)),
        "ComplexNorm" => rs(&complex_norm(&a.c()?)),
        "CompareInt" => compare_int(a.i()?, a.i()?).to_string(),
        "CompareIntStr" => compare_int_str(&a.s()?, &a.s()?).to_string(),
        "CompareComplex" => compare_complex(&a.c()?, &a.c()?).to_string(),
        _ => return Err(format!("unknown operation {}", op)),
    };
    if a.tokens.next().is_some() {
        return Err(format!("too many arguments for {}", op));
    }
    Ok(Some(out))
}
