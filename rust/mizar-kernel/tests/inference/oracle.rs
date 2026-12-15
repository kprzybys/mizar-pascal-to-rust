// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! An oracle that shares no code with the checker: it looks for a
//! countermodel (premises true, goal false) among the models with 1 to 3
//! elements. A countermodel proves that the inference is not valid. Finding
//! none proves nothing, but makes a wrongly accepted inference unlikely.

use crate::lang::{Case, Symbols, F, T};
use crate::Rng;
use std::collections::BTreeMap;

/// Above this number of models of one size, a sample is taken.
const MAX_MODELS: u64 = 40_000;

struct Model<'a> {
    n: usize,
    consts: BTreeMap<&'a str, usize>,
    /// Tables indexed by the arguments read as a number in base n
    preds: BTreeMap<&'a str, Vec<usize>>,
    funcs: BTreeMap<&'a str, Vec<usize>>,
}

impl Model<'_> {
    fn row(&self, args: &[T], env: &[usize]) -> usize {
        args.iter().fold(0, |r, t| r * self.n + self.trm(t, env))
    }
    fn trm(&self, t: &T, env: &[usize]) -> usize {
        match t {
            T::Var(i) => env[i - 1],
            T::Const(c) => self.consts[c.as_str()],
            T::App(f, a) => self.funcs[f.as_str()][self.row(a, env)],
        }
    }
    fn frm(&self, f: &F, env: &mut Vec<usize>) -> bool {
        match f {
            F::False => false,
            F::Pred(p, a) => self.preds[p.as_str()][self.row(a, env)] == 1,
            F::Eq(a, b) => self.trm(a, env) == self.trm(b, env),
            F::Not(a) => !self.frm(a, env),
            F::And(a, b) => self.frm(a, env) && self.frm(b, env),
            F::Or(a, b) => self.frm(a, env) || self.frm(b, env),
            F::Imp(a, b) => !self.frm(a, env) || self.frm(b, env),
            F::Iff(a, b) => self.frm(a, env) == self.frm(b, env),
            F::All(a) => (0..self.n).all(|v| self.with(a, env, v)),
            F::Ex(a) => (0..self.n).any(|v| self.with(a, env, v)),
        }
    }
    fn with(&self, f: &F, env: &mut Vec<usize>, v: usize) -> bool {
        env.push(v);
        let r = self.frm(f, env);
        env.pop();
        r
    }
}

/// The model whose table cells are given by `cell(number of values)`.
fn model<'a>(s: &'a Symbols, n: usize, mut cell: impl FnMut(usize) -> usize) -> Model<'a> {
    let mut table = |arity: usize, vals: usize| {
        (0..n.pow(arity as u32))
            .map(|_| cell(vals))
            .collect::<Vec<_>>()
    };
    Model {
        n,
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
    }
}

/// The size of a countermodel, if one was found.
pub fn countermodel(c: &Case, max_size: usize) -> Option<usize> {
    let s = c.symbols();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let refutes = |m: &Model| {
        let mut env = Vec::new();
        c.premises.iter().all(|p| m.frm(p, &mut env)) && !m.frm(&c.goal, &mut env)
    };
    (1..=max_size).find(|&n| {
        let mut count = 1u64;
        model(&s, n, |vals| {
            count = count.saturating_mul(vals as u64);
            0
        });
        if count > MAX_MODELS {
            return (0..MAX_MODELS).any(|_| refutes(&model(&s, n, |vals| rng.below(vals))));
        }
        (0..count).any(|i| {
            let mut rest = i;
            refutes(&model(&s, n, |vals| {
                let v = rest % vals as u64;
                rest /= vals as u64;
                v as usize
            }))
        })
    })
}
