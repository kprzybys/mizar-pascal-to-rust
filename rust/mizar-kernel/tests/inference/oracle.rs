// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! An oracle that shares no code with the checker: it looks for a
//! countermodel (premises true, goal false) among the models with 1 to 3
//! elements. A countermodel proves that the inference is not valid. Finding
//! none proves nothing, but makes a wrongly accepted inference unlikely.
//!
//! Modes and attributes are arbitrary subsets of the domain; a constant of a
//! type is an element of it. The declared properties of predicates and
//! functors are conditions on the model.

use crate::lang::{is_arith_func, is_arith_pred, Case, Spec, Symbols, TypeExpr, F, T};
use crate::Rng;
use std::collections::BTreeMap;

/// Above this number of models of one size, a sample is taken.
const MAX_MODELS: u64 = 40_000;

struct Model<'a> {
    n: usize,
    /// The integer denoted by each element: `index - offset`. Arithmetic is
    /// exact on these values; a result outside the window is clamped to it.
    values: Vec<i64>,
    /// The value of element 0 (the window is `-offset ..= n-1-offset`).
    offset: i64,
    consts: BTreeMap<&'a str, usize>,
    /// Tables indexed by the arguments read as a number in base n
    preds: BTreeMap<&'a str, Vec<usize>>,
    funcs: BTreeMap<&'a str, Vec<usize>>,
    /// 0/1 for each element
    modes: BTreeMap<&'a str, Vec<usize>>,
    attrs: BTreeMap<&'a str, Vec<usize>>,
    /// Membership: `ext[i][j]` is `j in i`. Every element is a set, as in
    /// Mizar; the models are restricted to extensional, well-founded ones.
    ext: Vec<Vec<bool>>,
}

impl Model<'_> {
    /// The index of the element with the value `v` (there is one for a value
    /// of the window; another value is taken modulo the window).
    fn index_of(&self, v: i64) -> usize {
        (v + self.offset).rem_euclid(self.n as i64) as usize
    }
    fn row(&self, args: &[T], env: &[usize]) -> usize {
        args.iter()
            .fold(0, |r, t| r * self.n + self.index_of(self.trm(t, env)))
    }
    fn trm(&self, t: &T, env: &[usize]) -> i64 {
        match t {
            T::Var(i) => self.values[env[i - 1]],
            T::Const(c) => self.values[self.consts[c.as_str()]],
            T::Num(n) => *n,
            T::App(f, a) if is_arith_func(f) => {
                let (x, y) = (self.trm(&a[0], env), self.trm(&a[1], env));
                // Exact, never clamped: a clamped result would make different
                // numbers equal and could hide or invent a countermodel.
                match f.as_str() {
                    "+" => x.saturating_add(y),
                    "*" => x.saturating_mul(y),
                    _ => x.saturating_sub(y),
                }
            }
            T::App(f, a) => self.values[self.funcs[f.as_str()][self.row(a, env)]],
            // `the T` is some element of T; a model where T is empty is not
            // a model of the case (see `inhabited`).
            T::Choice(t) => {
                self.values[(0..self.n)
                    .find(|v| self.in_typ(&Some(t.clone()), *v, env))
                    .unwrap_or(0)]
            }
            // A Fraenkel term denotes the set in `set_mask`; where an
            // element is needed (a predicate argument), it is an element
            // with that extension, if the model has one.
            T::Fraenkel { .. } => {
                let mask = self.set_mask(t, env);
                self.values[(0..self.n)
                    .find(|&i| self.element_mask(i) == mask)
                    .unwrap_or(0)]
            }
        }
    }
    /// The extension of element `i` as a bitmask.
    fn element_mask(&self, i: usize) -> u64 {
        (0..self.n).fold(0, |m, j| m | ((self.ext[i][j] as u64) << j))
    }
    /// The extension of the set denoted by the term: a Fraenkel term is the
    /// set of the scope of the elements of its type that satisfy its
    /// comprehension; any other term denotes the set of the element.
    fn set_mask(&self, t: &T, env: &[usize]) -> u64 {
        let T::Fraenkel {
            typ, scope, compr, ..
        } = t
        else {
            return self.element_mask(self.index_of(self.trm(t, env)));
        };
        let mut mask = 0;
        let mut env2 = env.to_vec();
        for v in 0..self.n {
            if !self.in_typ(&Some(typ.clone()), v, env) {
                continue;
            }
            env2.push(v);
            if self.frm(compr, &mut env2) {
                let x = self.index_of(self.trm(scope, &env2));
                mask |= 1 << x;
            }
            env2.pop();
        }
        mask
    }
    /// Whether the type has an element.
    fn inhabited(&self, t: &TypeExpr) -> bool {
        (0..self.n).any(|v| self.in_typ(&Some(t.clone()), v, &[]))
    }
    fn has(&self, a: &str, v: usize) -> bool {
        self.attrs[a][v] == 1
    }
    /// Whether `v` is in the type: the mode and the adjectives.
    fn in_typ(&self, t: &Option<TypeExpr>, v: usize, env: &[usize]) -> bool {
        let Some(t) = t else { return true };
        if let Some(m) = &t.mode {
            if m == "Element" {
                // the elements of the mode's argument
                let s = self.index_of(self.trm(&t.mode_args[0], env));
                if !self.ext[s][v] {
                    return false;
                }
            } else if m != "object" && self.modes[m.as_str()][v] != 1 {
                // object is the whole domain; every other mode (set too) is
                // an arbitrary subset of it
                return false;
            }
        }
        t.attrs.iter().all(|(a, neg)| self.has(a, v) != *neg)
    }
    /// The extension of the set denoted by `t`.
    fn set_of(&self, t: &T, env: &[usize]) -> &[bool] {
        &self.ext[self.index_of(self.trm(t, env))]
    }
    /// Extensionality (distinct elements have distinct extensions) and
    /// well-foundedness (no cycle of membership).
    fn ext_ok(&self) -> bool {
        let distinct =
            (0..self.n).all(|i| (0..self.n).all(|j| i == j || self.ext[i] != self.ext[j]));
        // remove elements without members among the remaining ones
        let mut left: Vec<usize> = (0..self.n).collect();
        loop {
            let Some(&k) = left
                .iter()
                .find(|&&i| left.iter().all(|&j| !self.ext[i][j]))
            else {
                return distinct && left.is_empty();
            };
            left.retain(|&i| i != k);
            if left.is_empty() {
                return distinct;
            }
        }
    }
    fn frm(&self, f: &F, env: &mut Vec<usize>) -> bool {
        match f {
            F::False => false,
            F::Pred(p, a) if is_arith_pred(p) => match p.as_str() {
                "<=" => self.trm(&a[0], env) <= self.trm(&a[1], env),
                p => panic!("unknown arithmetic predicate {p}"),
            },
            F::Pred(p, a) if p == "in" => {
                let x = self.index_of(self.trm(&a[0], env));
                if matches!(a[1], T::Fraenkel { .. }) {
                    return self.set_mask(&a[1], env) & (1 << x) != 0;
                }
                let y = self.index_of(self.trm(&a[1], env));
                // Mizar types the second argument of `in` as a set
                self.modes["set"][y] == 1 && self.ext[y][x]
            }
            F::Pred(p, a) if p == "c=" => {
                let x = self.set_of(&a[0], env).to_vec();
                let y = self.set_of(&a[1], env).to_vec();
                let (i, j) = (
                    self.index_of(self.trm(&a[0], env)),
                    self.index_of(self.trm(&a[1], env)),
                );
                self.modes["set"][i] == 1
                    && self.modes["set"][j] == 1
                    && (0..self.n).all(|i| !x[i] || y[i])
            }
            F::Pred(p, a) => self.preds[p.as_str()][self.row(a, env)] == 1,
            F::Is(t, a, neg) => self.has(a, self.index_of(self.trm(t, env))) != *neg,
            // `=` on sets is extensional; the elements have distinct
            // extensions, so the two readings agree except for a Fraenkel
            // term, which is a set that need not be an element.
            F::Eq(a, b) => {
                if matches!(a, T::Fraenkel { .. }) || matches!(b, T::Fraenkel { .. }) {
                    self.set_mask(a, env) == self.set_mask(b, env)
                } else {
                    self.trm(a, env) == self.trm(b, env)
                }
            }
            F::Not(a) => !self.frm(a, env),
            F::And(a, b) => self.frm(a, env) && self.frm(b, env),
            F::Or(a, b) => self.frm(a, env) || self.frm(b, env),
            F::Imp(a, b) => !self.frm(a, env) || self.frm(b, env),
            F::Iff(a, b) => self.frm(a, env) == self.frm(b, env),
            F::All(t, a) => {
                let vs: Vec<usize> = (0..self.n).filter(|v| self.in_typ(t, *v, env)).collect();
                vs.into_iter().all(|v| self.with(a, env, v))
            }
            F::Ex(t, a) => {
                let vs: Vec<usize> = (0..self.n).filter(|v| self.in_typ(t, *v, env)).collect();
                vs.into_iter().any(|v| self.with(a, env, v))
            }
            // `L & ... & R : F` is `for i being Nat st L <= i <= R holds F(i)`;
            // `or ... or` is the same with `ex`. The index is the innermost
            // binder, so it is the last element of the environment. The
            // window of the model holds every integer between L and R.
            F::Flex {
                conj,
                lower,
                upper,
                body,
            } => {
                // The index is a natural element of the model: its value is
                // in the window and at least 0.
                let l = self.trm(lower, env).max(0);
                let u = self.trm(upper, env).min(self.values[self.n - 1]);
                let mut i = l;
                while i <= u {
                    env.push(self.index_of(i));
                    let v = self.frm(body, env);
                    env.pop();
                    if *conj && !v {
                        return false;
                    }
                    if !*conj && v {
                        return true;
                    }
                    i += 1;
                }
                *conj
            }
        }
    }
    fn with(&self, f: &F, env: &mut Vec<usize>, v: usize) -> bool {
        env.push(v);
        let r = self.frm(f, env);
        env.pop();
        r
    }

    /// The property `p` of the unary or binary symbol `sym` holds.
    fn has_prop(&self, sym: &str, p: &str) -> bool {
        let n = self.n;
        if let Some(t) = self.preds.get(sym) {
            let r = |x: usize, y: usize| t[x * n + y] == 1;
            return match p {
                "symmetry" => (0..n).all(|x| (0..n).all(|y| r(x, y) == r(y, x))),
                "reflexivity" => (0..n).all(|x| r(x, x)),
                "irreflexivity" => (0..n).all(|x| !r(x, x)),
                "asymmetry" => (0..n).all(|x| (0..n).all(|y| !r(x, y) || !r(y, x))),
                "connectedness" => (0..n).all(|x| (0..n).all(|y| r(x, y) || r(y, x))),
                p => panic!("unknown predicate property {p}"),
            };
        }
        let t = &self.funcs[sym];
        let f = |x: usize| t[x];
        match p {
            "commutativity" => (0..n).all(|x| (0..n).all(|y| t[x * n + y] == t[y * n + x])),
            "idempotence" => (0..n).all(|x| t[x * n + x] == x),
            "involutiveness" => (0..n).all(|x| f(f(x)) == x),
            "projectivity" => (0..n).all(|x| f(f(x)) == f(x)),
            p => panic!("unknown functor property {p}"),
        }
    }
}

/// The model whose table cells are given by `cell(number of values)`.
fn model<'a>(
    s: &'a Symbols,
    n: usize,
    offset: i64,
    with_sets: bool,
    mut cell: impl FnMut(usize) -> usize,
) -> Model<'a> {
    let mut table = |arity: usize, vals: usize| {
        (0..n.pow(arity as u32))
            .map(|_| cell(vals))
            .collect::<Vec<_>>()
    };
    Model {
        n,
        values: (0..n).map(|i| i as i64 - offset).collect(),
        offset,
        consts: s
            .consts
            .iter()
            .map(|c| (c.as_str(), table(0, n)[0]))
            .collect(),
        preds: s
            .preds
            .iter()
            .map(|(p, a)| (p.as_str(), table(*a, 2)))
            .collect(),
        funcs: s
            .funcs
            .iter()
            .map(|(f, a)| (f.as_str(), table(*a, n)))
            .collect(),
        modes: s.modes.iter().map(|m| (m.as_str(), table(1, 2))).collect(),
        attrs: s.attrs.iter().map(|a| (a.as_str(), table(1, 2))).collect(),
        ext: if with_sets {
            (0..n)
                .map(|_| (0..n).map(|_| cell(2) == 1).collect())
                .collect()
        } else {
            // A fixed extensional, well-founded membership: i = { 0..i-1 }.
            // Cases without set symbols do not look at it.
            (0..n).map(|i| (0..n).map(|j| j < i).collect()).collect()
        },
    }
}

/// The symbols of a case and the types of its constants.
fn symbols(c: &Case, spec: &Spec) -> Symbols {
    let mut s = c.symbols();
    for (name, typ) in &spec.consts {
        if s.consts.contains(name) {
            if let Some(m) = &typ.mode {
                s.modes.insert(m.clone());
            }
            for (a, _) in &typ.attrs {
                s.attrs.insert(a.clone());
            }
        }
    }
    for (a, b) in &spec.clusters {
        s.attrs.insert(a.clone());
        s.attrs.insert(b.clone());
    }
    // The arithmetic and set-theoretic symbols are interpreted, not tables
    // of the model, as are the standard modes.
    s.preds
        .retain(|p, _| !is_arith_pred(p) && !crate::lang::is_set_pred(p));
    s.funcs
        .retain(|f, _| !is_arith_func(f) && !crate::lang::is_set_func(f));
    s.modes
        .retain(|m| !matches!(m.as_str(), "object" | "Element"));
    s
}

fn max_numeral_trm(t: &T) -> i64 {
    match t {
        T::Num(n) => *n,
        T::App(_, a) => a.iter().map(max_numeral_trm).max().unwrap_or(0),
        T::Fraenkel { scope, .. } => max_numeral_trm(scope),
        _ => 0,
    }
}

fn max_numeral_frm(f: &F) -> i64 {
    match f {
        F::False => 0,
        F::Pred(_, a) => a.iter().map(max_numeral_trm).max().unwrap_or(0),
        F::Eq(a, b) => max_numeral_trm(a).max(max_numeral_trm(b)),
        F::Is(t, _, _) => max_numeral_trm(t),
        F::Not(a) => max_numeral_frm(a),
        F::All(_, a) | F::Ex(_, a) => max_numeral_frm(a),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            max_numeral_frm(a).max(max_numeral_frm(b))
        }
        F::Flex {
            lower, upper, body, ..
        } => max_numeral_trm(lower)
            .max(max_numeral_trm(upper))
            .max(max_numeral_frm(body)),
    }
}

fn max_numeral(c: &Case) -> i64 {
    c.premises
        .iter()
        .chain([&c.goal])
        .map(max_numeral_frm)
        .max()
        .unwrap_or(0)
}

fn has_arithmetic_trm(t: &T) -> bool {
    match t {
        T::App(f, a) => is_arith_func(f) || a.iter().any(has_arithmetic_trm),
        T::Fraenkel { scope, compr, .. } => has_arithmetic_trm(scope) || has_arithmetic_frm(compr),
        _ => false,
    }
}

fn has_arithmetic_frm(f: &F) -> bool {
    match f {
        F::False => false,
        F::Pred(p, a) => is_arith_pred(p) || a.iter().any(has_arithmetic_trm),
        F::Eq(a, b) => has_arithmetic_trm(a) || has_arithmetic_trm(b),
        F::Is(t, _, _) => has_arithmetic_trm(t),
        F::Not(a) => has_arithmetic_frm(a),
        F::All(_, a) | F::Ex(_, a) => has_arithmetic_frm(a),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            has_arithmetic_frm(a) || has_arithmetic_frm(b)
        }
        // The guards compare the index with the limits.
        F::Flex { .. } => true,
    }
}

/// The types under a `the` in a term.
fn choice_typs_trm(t: &T, out: &mut Vec<TypeExpr>) {
    match t {
        T::Var(_) | T::Const(_) | T::Num(_) => {}
        T::Choice(typ) => out.push(typ.clone()),
        T::Fraenkel {
            typ, scope, compr, ..
        } => {
            typ.mode_args.iter().for_each(|t| choice_typs_trm(t, out));
            choice_typs_trm(scope, out);
            choice_typs_frm(compr, out);
        }
        T::App(_, a) => a.iter().for_each(|t| choice_typs_trm(t, out)),
    }
}

/// The types under a `the` in a formula.
fn choice_typs_frm(f: &F, out: &mut Vec<TypeExpr>) {
    match f {
        F::False => {}
        F::Pred(_, a) => a.iter().for_each(|t| choice_typs_trm(t, out)),
        F::Eq(a, b) => {
            choice_typs_trm(a, out);
            choice_typs_trm(b, out);
        }
        F::Is(t, _, _) => choice_typs_trm(t, out),
        F::Not(a) => choice_typs_frm(a, out),
        F::All(_, a) | F::Ex(_, a) => choice_typs_frm(a, out),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            choice_typs_frm(a, out);
            choice_typs_frm(b, out);
        }
        F::Flex {
            lower, upper, body, ..
        } => {
            choice_typs_trm(lower, out);
            choice_typs_trm(upper, out);
            choice_typs_frm(body, out);
        }
    }
}

fn has_arithmetic(c: &Case) -> bool {
    c.premises.iter().chain([&c.goal]).any(has_arithmetic_frm)
}

/// An explicit quantifier somewhere in the formula.
fn has_quantifier_frm(f: &F) -> bool {
    match f {
        F::All(..) | F::Ex(..) => true,
        F::Not(a) => has_quantifier_frm(a),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            has_quantifier_frm(a) || has_quantifier_frm(b)
        }
        F::Flex { body, .. } => has_quantifier_frm(body),
        _ => false,
    }
}

/// An upper bound of |value| of the term when every variable and constant
/// has a value in the window `-k ..= k`.
fn term_bound(t: &T, k: i64) -> i64 {
    match t {
        T::Var(_) | T::Const(_) => k,
        T::Num(n) => n.abs(),
        T::App(f, a) if is_arith_func(f) => {
            let (b1, b2) = (term_bound(&a[0], k), term_bound(&a[1], k));
            match f.as_str() {
                "+" | "-" => b1.saturating_add(b2),
                _ => b1.saturating_mul(b2),
            }
        }
        // A table functor returns an element of the window; its arguments
        // are still evaluated.
        T::App(_, a) => a.iter().map(|t| term_bound(t, k)).fold(k, i64::max),
        T::Choice(t) => t
            .mode_args
            .iter()
            .map(|t| term_bound(t, k))
            .fold(k, i64::max),
        T::Fraenkel { scope, compr, .. } => term_bound(scope, k).max(frm_bound(compr, k)),
    }
}

/// The largest bound of the terms of a formula.
fn frm_bound(f: &F, k: i64) -> i64 {
    let tb = |t: &T| term_bound(t, k);
    match f {
        F::False => 0,
        F::Pred(_, a) => a.iter().map(tb).max().unwrap_or(0),
        F::Eq(a, b) => tb(a).max(tb(b)),
        F::Is(t, _, _) => tb(t),
        F::Not(a) => frm_bound(a, k),
        F::All(_, a) | F::Ex(_, a) => frm_bound(a, k),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            frm_bound(a, k).max(frm_bound(b, k))
        }
        F::Flex {
            lower, upper, body, ..
        } => tb(lower).max(tb(upper)).max(frm_bound(body, k)),
    }
}

/// The oracle's domain is a finite window of integers. A quantifier ranges
/// over the window only, so `ex x st x = t` can be false there although `t`
/// denotes (its value may be outside the window): the search could then
/// "refute" a valid inference. When a term of a quantified formula can leave
/// the window, the search is not trusted (None, not a countermodel).
fn search_is_reliable(c: &Case, k: i64) -> bool {
    !c.premises
        .iter()
        .chain([&c.goal])
        .any(|f| has_quantifier_frm(f) && frm_bound(f, k) > k)
}

/// Forces the registered conditional clusters to hold in a sampled model
/// (antecedent implies consequent). Without this a chain of clusters is
/// satisfied by so few random models that the sample never meets one.
fn satisfy_clusters(m: &mut Model, clusters: &[(String, String)]) {
    loop {
        let mut changed = false;
        for (a, b) in clusters {
            let Some(ante) = m.attrs.get(a.as_str()).cloned() else {
                continue;
            };
            let Some(cons) = m.attrs.get_mut(b.as_str()) else {
                continue;
            };
            for v in 0..m.n {
                if ante[v] == 1 && cons[v] == 0 {
                    cons[v] = 1;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Whether a type is set-theoretic (`Element of`, or a term in it is).
fn typ_uses_sets(t: &Option<TypeExpr>) -> bool {
    t.as_ref().is_some_and(|t| {
        t.mode.as_deref() == Some("Element") || t.mode_args.iter().any(trm_uses_sets)
    })
}

fn trm_uses_sets(t: &T) -> bool {
    match t {
        T::Choice(t) => typ_uses_sets(&Some(t.clone())),
        // A Fraenkel term is a set.
        T::Fraenkel { .. } => true,
        T::App(_, a) => a.iter().any(trm_uses_sets),
        _ => false,
    }
}

fn frm_uses_sets(f: &F) -> bool {
    match f {
        F::Pred(p, a) => crate::lang::is_set_pred(p) || a.iter().any(trm_uses_sets),
        F::Eq(a, b) => trm_uses_sets(a) || trm_uses_sets(b),
        F::Is(t, _, _) => trm_uses_sets(t),
        F::Not(a) => frm_uses_sets(a),
        F::All(t, a) | F::Ex(t, a) => typ_uses_sets(t) || frm_uses_sets(a),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            frm_uses_sets(a) || frm_uses_sets(b)
        }
        F::Flex {
            lower, upper, body, ..
        } => trm_uses_sets(lower) || trm_uses_sets(upper) || frm_uses_sets(body),
        F::False => false,
    }
}

fn uses_sets(c: &Case) -> bool {
    c.premises.iter().chain([&c.goal]).any(frm_uses_sets)
}

/// The size of a countermodel, if one was found.
pub fn countermodel(spec: &Spec, c: &Case, max_size: usize) -> Option<usize> {
    let with_sets = uses_sets(c);
    let s = symbols(c, spec);
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    // With arithmetic the elements are the integers of a window big enough
    // for every numeral: at most 20 on each side.
    let numeric = has_arithmetic(c) || max_numeral(c) > 0;
    let k = (max_numeral(c) * max_numeral(c) + max_numeral(c)).clamp(3, 20);
    if numeric && !search_is_reliable(c, k) {
        return None;
    }
    let offset = if numeric { k } else { 0 };
    let sizes: Vec<usize> = if numeric {
        vec![(2 * k + 1) as usize]
    } else {
        (1..=max_size).collect()
    };
    let refutes = |m: &Model| {
        let mut env = Vec::new();
        // The constants are in their declared types.
        let consts_ok = spec.consts.iter().all(|(name, typ)| {
            !s.consts.contains(name)
                || m.consts
                    .get(name.as_str())
                    .is_some_and(|v| m.in_typ(&Some(typ.clone()), *v, &[]))
        });
        // The declared properties of the symbols hold.
        // Only the properties of the symbols of the model are conditions.
        let props_ok = spec.props.iter().all(|(sym, p)| {
            (!s.preds.contains_key(sym) && !s.funcs.contains_key(sym)) || m.has_prop(sym, p)
        });
        // The registered conditional clusters: the antecedent attribute
        // implies the consequent one.
        let clusters_ok = spec
            .clusters
            .iter()
            .all(|(a, b)| (0..m.n).all(|v| !m.has(a, v) || m.has(b, v)));
        // `the T` needs a T that is not empty.
        let mut choice_typs = Vec::new();
        c.premises
            .iter()
            .chain([&c.goal])
            .for_each(|f| choice_typs_frm(f, &mut choice_typs));
        let choices_ok = choice_typs.iter().all(|t| m.inhabited(t));
        consts_ok
            && choices_ok
            && props_ok
            && clusters_ok
            && m.ext_ok()
            && c.premises.iter().all(|p| m.frm(p, &mut env))
            && !m.frm(&c.goal, &mut env)
    };
    sizes.into_iter().find(|&n| {
        let mut count = 1u64;
        model(&s, n, offset, with_sets, |vals| {
            count = count.saturating_mul(vals as u64);
            0
        });
        if count > MAX_MODELS {
            return (0..MAX_MODELS).any(|_| {
                let mut m = model(&s, n, offset, with_sets, |vals| rng.below(vals));
                satisfy_clusters(&mut m, &spec.clusters);
                refutes(&m)
            });
        }
        (0..count).any(|i| {
            let mut rest = i;
            let mut m = model(&s, n, offset, with_sets, |vals| {
                let v = rest % vals as u64;
                rest /= vals as u64;
                v as usize
            });
            satisfy_clusters(&mut m, &spec.clusters);
            refutes(&m)
        })
    })
}
