// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the part of kernel/polynom.pas that the equalizer reaches:
//! monomials and polynomials with rational complex coefficients, their
//! arithmetic, orderings, InsertValue, GaussElimination and
//! LinearEquationReduce. The Groebner basis code (SPolynomial,
//! Reduction, ReduceBasis, ExtendToGroebnerBasis..., RecodeVariables) is
//! not reached by the verifier and is not ported.
//!
//! Polynomials are values (a vector of monomials); the Pascal objects are
//! never shared. A polynomial is a sorted collection (CompareMonomials,
//! no duplicates) whose items are changed in place without re-sorting by
//! some operations, as in Pascal: searches then read the stale order
//! with MSortedCollection.Search's algorithm (sorted_search).

use crate::correl::sorted_search;
use mizar_numbers::*;

/// NatFunc of a monomial: (variable, power) sorted by variable
pub type PowerProduct = Vec<(i32, i32)>;

/// MonomialObj
#[derive(Clone, Debug)]
pub struct Monomial {
    /// nCoefficient
    pub coef: RComplex,
    /// nPowerProduct
    pub pp: PowerProduct,
}

impl Monomial {
    /// MonomialObj.Init
    pub fn new(coef: RComplex) -> Monomial {
        Monomial {
            coef,
            pp: Vec::new(),
        }
    }

    /// MonomialObj.InitMonomial
    pub fn new_var(coef: RComplex, var: i32) -> Monomial {
        Monomial {
            coef,
            pp: vec![(var, 1)],
        }
    }

    /// MonomialObj.IsNumeric
    pub fn is_numeric(&self) -> bool {
        self.pp.is_empty()
    }

    /// MonomialObj.IsUniVariant
    pub fn is_uni_variant(&self) -> bool {
        self.pp.len() == 1
    }

    /// MonomialObj.IsVariable
    pub fn is_variable(&self) -> i32 {
        if self.is_uni_variant() && self.pp[0].1 == 1 && compare_complex(&self.coef, &c_one()) == 0
        {
            self.pp[0].0
        } else {
            0
        }
    }
}

/// NatFunc.Add: the powers of `b` added to `a`
pub fn pp_add(a: &mut PowerProduct, b: &PowerProduct) {
    let mut l = 0;
    for &(x, y) in b {
        while l < a.len() && a[l].0 < x {
            l += 1;
        }
        if l < a.len() && a[l].0 == x {
            if a[l].1 > i32::MAX - y {
                panic!("RunError 215: NatFunc.Add overflow");
            }
            a[l].1 += y;
        } else {
            a.insert(l, (x, y));
        }
    }
}

/// NatFunc.CountAll
fn pp_count_all(a: &PowerProduct) -> i32 {
    a.iter().map(|p| p.1).sum()
}

/// NatFunc.HasInDom
fn pp_has_in_dom(a: &PowerProduct, x: i32) -> bool {
    a.iter().any(|p| p.0 == x)
}

/// CompareNatFunc
fn compare_nat_func(a: &PowerProduct, b: &PowerProduct) -> i32 {
    let c = compare_int(a.len() as i32, b.len() as i32);
    if c != 0 {
        return c;
    }
    for (p, q) in a.iter().zip(b) {
        let c = compare_int(p.0, q.0);
        if c != 0 {
            return c;
        }
        let c = compare_int(p.1, q.1);
        if c != 0 {
            return c;
        }
    }
    0
}

/// LexCompareMonomials (= CompareMonomials): a longer power product with
/// the same prefix is smaller, so the numeric monomial is the greatest
pub fn compare_monomials(m1: &Monomial, m2: &Monomial) -> i32 {
    let (a, b) = (&m1.pp, &m2.pp);
    for i in 0..a.len() {
        let c = if i < b.len() {
            compare_int(a[i].0, b[i].0)
        } else {
            -1
        };
        if c != 0 {
            return c;
        }
        let c = -compare_int(a[i].1, b[i].1);
        if c != 0 {
            return c;
        }
    }
    -compare_int(a.len() as i32, b.len() as i32)
}

/// StdCompareMonomials
fn std_compare_monomials(m1: &Monomial, m2: &Monomial) -> i32 {
    let c = compare_int(pp_count_all(&m1.pp), pp_count_all(&m2.pp));
    if c == 0 {
        compare_nat_func(&m1.pp, &m2.pp)
    } else {
        c
    }
}

/// PolynomialObj
#[derive(Clone, Debug, Default)]
pub struct Polynomial {
    /// Items
    pub items: Vec<Monomial>,
}

/// StdComparePolynomials
pub fn std_compare_polynomials(p1: &Polynomial, p2: &Polynomial) -> i32 {
    let c = compare_int(p1.items.len() as i32, p2.items.len() as i32);
    if c != 0 {
        return c;
    }
    for (m1, m2) in p1.items.iter().zip(&p2.items) {
        let c = std_compare_monomials(m1, m2);
        if c != 0 {
            return c;
        }
        let c = compare_complex(&m1.coef, &m2.coef);
        if c != 0 {
            return c;
        }
    }
    0
}

/// ComparePolynomials
pub fn compare_polynomials(p1: &Polynomial, p2: &Polynomial) -> i32 {
    if p2.items.is_empty() {
        return 1;
    }
    if p1.items.is_empty() {
        return -1;
    }
    let mut i = 0;
    loop {
        let c = compare_monomials(&p1.items[i], &p2.items[i]);
        if c != 0 {
            return c;
        }
        let c = compare_complex(&p1.items[i].coef, &p2.items[i].coef);
        if c != 0 {
            return c;
        }
        i += 1;
        if i == p1.items.len() || i == p2.items.len() {
            break;
        }
    }
    compare_int(p1.items.len() as i32, p2.items.len() as i32)
}

/// MSortedCollection.Insert (Duplicates false): `p` is dropped when an
/// equal one is found
pub fn sorted_insert<T>(items: &mut Vec<T>, p: T, cmp: impl Fn(&T, &T) -> i32) {
    let (found, i) = sorted_search(items, |a| cmp(a, &p));
    if !found {
        items.insert(i, p);
    }
}

impl Polynomial {
    /// PolynomialObj.Init
    pub fn new() -> Polynomial {
        Polynomial { items: Vec::new() }
    }

    /// PolynomialObj.InitWithNumeric
    pub fn with_numeric(v: RComplex) -> Polynomial {
        let mut p = Polynomial::new();
        p.insert(Monomial::new(v));
        p
    }

    /// PolynomialObj.InitWithMonomial
    pub fn with_monomial(coef: RComplex, var: i32) -> Polynomial {
        let mut p = Polynomial::new();
        p.insert(Monomial::new_var(coef, var));
        p
    }

    /// PolynomialObj.Insert: an equal power product adds the coefficients
    /// (a zero sum removes the monomial, unless it is the only one, which
    /// then becomes the numeric 0); a zero monomial is dropped unless the
    /// polynomial is empty, and a zero first monomial is replaced
    pub fn insert(&mut self, m: Monomial) {
        let (found, i) = sorted_search(&self.items, |a| compare_monomials(a, &m));
        if found {
            let v = complex_add(&m.coef, &self.items[i].coef);
            if is_eq_with_int(&v, 0) {
                if self.items.len() > 1 {
                    self.items.remove(i);
                    return;
                }
                if !self.items[i].pp.is_empty() {
                    self.items[i].pp.clear();
                }
            }
            self.items[i].coef = v;
        } else {
            if is_eq_with_int(&m.coef, 0) && !self.items.is_empty() {
                return;
            }
            if !self.items.is_empty() && is_eq_with_int(&self.items[0].coef, 0) {
                self.items.remove(0);
            }
            // AtInsert(lInd) with the index found before the deletion
            assert!(i <= self.items.len(), "MCollection.AtInsert: coIndexError");
            self.items.insert(i, m);
        }
    }

    /// PolynomialObj.IsNumeric
    pub fn is_numeric(&self) -> bool {
        self.items.len() == 1 && self.items[0].pp.is_empty()
    }

    /// PolynomialObj.IsNumericEqualWith
    pub fn is_numeric_equal_with(&self, n: &RComplex) -> bool {
        self.is_numeric() && compare_complex(&self.items[0].coef, n) == 0
    }

    /// PolynomialObj.GetNumeric (None: aNumber unchanged)
    pub fn get_numeric(&self) -> Option<RComplex> {
        if !self.items.is_empty() && self.items[0].pp.is_empty() {
            Some(self.items[0].coef.clone())
        } else {
            None
        }
    }

    /// PolynomialObj.IsUniVariantVariable
    pub fn is_uni_variant_variable(&self) -> i32 {
        if self.items.len() == 1 && self.items[0].is_uni_variant() && self.items[0].pp[0].1 == 1 {
            self.items[0].pp[0].0
        } else {
            0
        }
    }

    /// PolynomialObj.IsVariable
    pub fn is_variable(&self) -> i32 {
        if self.items.len() == 1 {
            self.items[0].is_variable()
        } else {
            0
        }
    }

    /// PolynomialObj.HasTheVariable
    pub fn has_the_variable(&self, var: i32) -> bool {
        self.items.iter().any(|m| pp_has_in_dom(&m.pp, var))
    }

    /// PolynomialObj.InsertValue: the variable `var` replaced by `value`
    pub fn insert_value(&mut self, var: i32, value: &Polynomial) {
        let mut l_pol = std::mem::take(&mut self.items);
        while !l_pol.is_empty() {
            if pp_has_in_dom(&l_pol[0].pp, var) {
                if !value.is_numeric_equal_with(&c_zero()) {
                    let k = l_pol[0].pp.iter().position(|p| p.0 == var).unwrap();
                    let power = l_pol[0].pp[k].1;
                    l_pol[0].pp.remove(k);
                    let l_polynomial = nth_power(value, power);
                    let m_polynomial = m_mult_polynomial(&l_pol[0], &l_polynomial);
                    // AppendTo
                    for m in m_polynomial.items {
                        self.insert(m);
                    }
                }
                l_pol.remove(0);
            } else {
                let m = l_pol.remove(0);
                self.insert(m);
            }
        }
        if self.items.is_empty() {
            self.insert(Monomial::new(c_zero()));
        }
    }
}

/// AddPolynomials
pub fn add_polynomials(p1: &Polynomial, p2: &Polynomial) -> Polynomial {
    merge_polynomials(p1, p2, false)
}

/// DiffPolynomials
pub fn diff_polynomials(p1: &Polynomial, p2: &Polynomial) -> Polynomial {
    merge_polynomials(p1, p2, true)
}

/// AddPolynomials (diff false), DiffPolynomials (diff true)
fn merge_polynomials(p1: &Polynomial, p2: &Polynomial, diff: bool) -> Polynomial {
    let mut res = Polynomial::new();
    let (mut i, mut j) = (0, 0);
    let neg = |m: &Monomial| {
        let mut m = m.clone();
        if diff {
            m.coef = complex_neg(&m.coef);
        }
        m
    };
    while i < p1.items.len() && j < p2.items.len() {
        match compare_monomials(&p1.items[i], &p2.items[j]) {
            -1 => {
                res.insert(p1.items[i].clone());
                i += 1;
            }
            0 => {
                let v = if diff {
                    complex_sub(&p1.items[i].coef, &p2.items[j].coef)
                } else {
                    complex_add(&p1.items[i].coef, &p2.items[j].coef)
                };
                if !is_eq_with_int(&v, 0) {
                    let mut m = p1.items[i].clone();
                    m.coef = v;
                    res.insert(m);
                }
                i += 1;
                j += 1;
            }
            _ => {
                res.insert(neg(&p2.items[j]));
                j += 1;
            }
        }
    }
    while i < p1.items.len() {
        res.insert(p1.items[i].clone());
        i += 1;
    }
    while j < p2.items.len() {
        res.insert(neg(&p2.items[j]));
        j += 1;
    }
    if res.items.is_empty() {
        res = Polynomial::with_numeric(c_zero());
    }
    res
}

/// MultPolynomials
pub fn mult_polynomials(p1: &Polynomial, p2: &Polynomial) -> Polynomial {
    if p1.is_numeric_equal_with(&c_zero()) || p2.is_numeric_equal_with(&c_zero()) {
        return Polynomial::with_numeric(c_zero());
    }
    let mut res = Polynomial::new();
    for m1 in &p1.items {
        for m2 in &p2.items {
            let mut m = Monomial::new(complex_mult(&m1.coef, &m2.coef));
            m.pp = m1.pp.clone();
            pp_add(&mut m.pp, &m2.pp);
            res.insert(m);
        }
    }
    res
}

/// NthPower
pub fn nth_power(p: &Polynomial, n: i32) -> Polynomial {
    if n == 0 {
        return Polynomial::with_numeric(c_one());
    }
    let mut res = p.clone();
    for _ in 2..=n {
        res = mult_polynomials(&res, p);
    }
    res
}

/// NMultPolynomial
pub fn n_mult_polynomial(n: &RComplex, p: &Polynomial) -> Polynomial {
    if is_eq_with_int(n, 0) {
        return Polynomial::with_numeric(n.clone());
    }
    let mut res = p.clone();
    if is_eq_with_int(n, 1) {
        return res;
    }
    for m in &mut res.items {
        m.coef = complex_mult(n, &m.coef);
    }
    res
}

/// MMultPolynomial (the power products are changed in place, without
/// re-sorting)
pub fn m_mult_polynomial(mon: &Monomial, p: &Polynomial) -> Polynomial {
    if is_eq_with_int(&mon.coef, 0) {
        return Polynomial::with_numeric(c_zero());
    }
    if mon.is_numeric() {
        return n_mult_polynomial(&mon.coef, p);
    }
    let mut res = p.clone();
    for (j, m) in res.items.iter_mut().enumerate() {
        m.coef = complex_mult(&mon.coef, &p.items[j].coef);
        pp_add(&mut m.pp, &mon.pp);
    }
    res
}

/// GaussElimination(aEqs, aContr): `eqs` is sorted by
/// ComparePolynomials. Some(44) for a contradiction (eqs is then left
/// partly consumed, as in Pascal; the caller drops it)
pub fn gauss_elimination(eqs: &mut Vec<Polynomial>) -> Option<i32> {
    // normalize polynomials (in place, not re-sorted)
    for i in 0..eqs.len() {
        if !is_eq_with_int(&eqs[i].items[0].coef, 1) {
            let l_eq = n_mult_polynomial(&complex_inv(&eqs[i].items[0].coef), &eqs[i]);
            eqs[i] = l_eq;
        }
    }
    if eqs.len() <= 1 {
        return None;
    }
    let mut l_equations: Vec<Polynomial> = Vec::new();
    while !eqs.is_empty() {
        let l_eq = eqs.remove(0);
        let l_var = l_eq.items[0].pp[0].0;
        while !eqs.is_empty() {
            if l_var != eqs[0].items[0].pp[0].0 {
                break;
            }
            let n_eq = diff_polynomials(&l_eq, &eqs[0]);
            eqs.remove(0);
            if n_eq.is_numeric() {
                if !n_eq.is_numeric_equal_with(&c_zero()) {
                    return Some(44);
                }
            } else if is_eq_with_int(&n_eq.items[0].coef, 1) {
                sorted_insert(eqs, n_eq, compare_polynomials);
            } else {
                let t_eq = n_mult_polynomial(&complex_inv(&n_eq.items[0].coef), &n_eq);
                sorted_insert(eqs, t_eq, compare_polynomials);
            }
        }
        sorted_insert(&mut l_equations, l_eq, compare_polynomials);
    }
    for i in 1..l_equations.len() {
        let l_eq = l_equations[i].clone();
        let l_var = l_eq.items[0].pp[0].0;
        for j in 0..i {
            let ej = &l_equations[j];
            let mut v = 0;
            while v < ej.items.len() && !ej.items[v].pp.is_empty() && l_var > ej.items[v].pp[0].0 {
                v += 1;
            }
            if v < ej.items.len() && !ej.items[v].pp.is_empty() && l_var == ej.items[v].pp[0].0 {
                let t_eq = if is_eq_with_int(&ej.items[v].coef, 1) {
                    diff_polynomials(ej, &l_eq)
                } else {
                    let n_eq = n_mult_polynomial(&ej.items[v].coef, &l_eq);
                    diff_polynomials(ej, &n_eq)
                };
                l_equations[j] = t_eq;
            }
        }
    }
    *eqs = l_equations;
    None
}

/// LinearEquationReduce
pub fn linear_equation_reduce(mut eq: Polynomial, equations: &[Polynomial]) -> Polynomial {
    for e in equations {
        if e.items[0].pp[0].0 == eq.items[0].pp[0].0 {
            let t_eq = if is_eq_with_int(&eq.items[0].coef, 1) {
                diff_polynomials(&eq, e)
            } else {
                let n_eq = n_mult_polynomial(&eq.items[0].coef, e);
                diff_polynomials(&eq, &n_eq)
            };
            eq = t_eq;
            if eq.is_numeric() {
                break;
            }
        }
    }
    eq
}
