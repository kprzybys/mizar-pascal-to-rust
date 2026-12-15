// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Tests of the checker on bare formulas: no article, no library, no files.
//!
//! Every line of `cases.txt` is judged twice: by the checker and by an
//! independent search for a countermodel (`oracle.rs`). The same cases can be
//! written as a Mizar article and given to the Pascal verifier: see `pascal.sh`.

mod lang;
mod oracle;

use lang::{Case, Expect, F, T};
use mizar_kernel::builtin::{init_reverse_requirements, RQ_ANY, RQ_EQUALS_TO, RQ_SET_MODE};
use mizar_kernel::correl::*;
use mizar_kernel::enums::{prop_bit, ConstructorsKind, PropertyKind};
use mizar_kernel::lexicon::*;
use mizar_kernel::Kernel;

/// xorshift64*: the same numbers on every run and every machine.
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) % n as u64) as usize
    }
}

fn object() -> Typ {
    new_standard_typ(
        IK_TYP_MODE,
        AttrCollection::new(),
        AttrCollection::new(),
        1,
        Vec::new(),
    )
}

/// What every article gets from HIDDEN: `object`, `set` and `=`.
fn hidden() -> Kernel {
    let mut k = Kernel::new();
    k.stop_on_error = false;
    k.tabs.constr = init_constructors();
    for nr in 1..=2 {
        let mut m = Constr::new(ConstructorsKind::Mode, nr, b"HIDDEN".to_vec());
        m.constr_typ = Some(object());
        k.tabs.constr[ConstructorsKind::Mode.index()].push(m);
    }
    k.tabs.builtin[RQ_ANY] = 1;
    k.tabs.builtin[RQ_SET_MODE] = 2;
    let mut eq = Constr::new(ConstructorsKind::Predicate, 1, b"HIDDEN".to_vec());
    eq.primaries = vec![object(), object()];
    eq.properties = prop_bit(PropertyKind::Reflexivity) | prop_bit(PropertyKind::Symmetry);
    eq.first_arg = 1;
    eq.second_arg = 2;
    k.tabs.constr[ConstructorsKind::Predicate.index()].push(eq);
    k.tabs.builtin[RQ_EQUALS_TO] = 1;
    k.rev_req = init_reverse_requirements(&k.tabs.builtin);
    k.non_zero_typ = Some(object());
    k
}

struct Names {
    consts: Vec<String>,
    preds: Vec<String>,
    funcs: Vec<String>,
}

impl Names {
    fn nr(list: &[String], n: &str) -> i32 {
        list.iter().position(|x| x == n).unwrap() as i32 + 1
    }
    fn trm(&self, t: &T) -> Trm {
        match t {
            T::Var(n) => new_var_trm(IK_TRM_BOUND, *n as i32),
            T::Const(c) => new_var_trm(IK_TRM_CONSTANT, Self::nr(&self.consts, c)),
            T::App(f, a) => {
                let args = a.iter().map(|t| self.trm(t)).collect();
                new_loc_func_trm(IK_TRM_SCH_FUNC, Self::nr(&self.funcs, f), args)
            }
        }
    }
    fn frm(&self, f: &F) -> Frm {
        match f {
            F::False => new_neg(new_verum()),
            F::Pred(p, a) => {
                let args = a.iter().map(|t| self.trm(t)).collect();
                new_pred_frm(IK_FRM_SCH_PRED, Self::nr(&self.preds, p), args, 0)
            }
            F::Eq(a, b) => new_pred_frm(IK_FRM_PRED, 1, vec![self.trm(a), self.trm(b)], 0),
            F::Not(a) => new_neg(self.frm(a)),
            F::And(a, b) => new_conj(self.frm(a), self.frm(b)),
            F::Or(a, b) => new_disj(self.frm(a), self.frm(b)),
            F::Imp(a, b) => new_impl(self.frm(a), self.frm(b)),
            F::Iff(a, b) => new_bicond(self.frm(a), self.frm(b)),
            F::All(a) => new_univ(object(), self.frm(a)),
            F::Ex(a) => new_neg(new_univ(object(), new_neg(self.frm(a)))),
        }
    }
}

/// The error numbers of the checker for `premises |- goal` (none: accepted).
fn check(c: &Case) -> Vec<i32> {
    let s = c.symbols();
    let names = Names {
        consts: s.consts.into_iter().collect(),
        preds: s.preds.into_keys().collect(),
        funcs: s.funcs.into_keys().collect(),
    };
    let mut k = hidden();
    k.cur_sch_func_typ = vec![object(); names.funcs.len()];
    for i in 1..=names.consts.len() {
        k.fixed_var[i].typ = Some(object());
    }
    let mut inference = vec![new_neg(names.frm(&c.goal))];
    inference.extend(c.premises.iter().map(|p| names.frm(p)));
    k.inference_checker(&inference, names.consts.len() as i32, &mut |_, _| {}, false)
}

fn cases() -> Vec<Case> {
    lang::parse_file(include_str!("cases.txt"))
}

#[test]
fn cases_have_the_expected_verdict() {
    let mut wrong = Vec::new();
    for c in cases() {
        let errs = check(&c);
        // Error 4 comes once for each disjunct that is not refuted.
        let accepted = errs.is_empty();
        if accepted != (c.expect == Expect::Ok) || errs.iter().any(|&e| e != 4) {
            wrong.push(format!("{}: {:?}, errors {errs:?}", c.name, c.expect));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn expectations_agree_with_the_countermodel_search() {
    let mut wrong = Vec::new();
    for c in cases() {
        let m = oracle::countermodel(&c, 3);
        if m.is_some() != (c.expect == Expect::Fail) {
            wrong.push(format!(
                "{}: {:?}, countermodel of size {m:?}",
                c.name, c.expect
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn random_trm(r: &mut Rng, depth: usize, size: usize) -> T {
    match r.below(if size > 0 { 5 } else { 4 }) {
        0 | 1 if depth > 0 => T::Var(r.below(depth) + 1),
        4 => T::App("f".into(), vec![random_trm(r, depth, size - 1)]),
        n => T::Const(["a", "b"][n % 2].into()),
    }
}

fn random_frm(r: &mut Rng, depth: usize, size: usize) -> F {
    if size == 0 {
        let t = |r: &mut Rng| random_trm(r, depth, 1);
        return match r.below(4) {
            0 => F::Pred("P".into(), vec![t(r)]),
            1 => F::Pred("Q".into(), vec![t(r)]),
            2 => F::Pred("R".into(), vec![t(r), t(r)]),
            _ => F::Eq(t(r), t(r)),
        };
    }
    let n = size - 1;
    match r.below(8) {
        0 | 1 => F::All(random_frm(r, depth + 1, n).into()),
        2 => F::Ex(random_frm(r, depth + 1, n).into()),
        3 => F::Not(random_frm(r, depth, n).into()),
        4 => F::And(
            random_frm(r, depth, n).into(),
            random_frm(r, depth, n).into(),
        ),
        5 => F::Or(
            random_frm(r, depth, n).into(),
            random_frm(r, depth, n).into(),
        ),
        6 => F::Imp(
            random_frm(r, depth, n).into(),
            random_frm(r, depth, n).into(),
        ),
        _ => F::Iff(
            random_frm(r, depth, 0).into(),
            random_frm(r, depth, 0).into(),
        ),
    }
}

/// Nothing the checker accepts may have a countermodel. This does not need
/// the Pascal original, so it also sees errors that both versions share.
#[test]
fn accepted_random_inferences_have_no_countermodel() {
    let mut r = Rng(20_261_215);
    let (mut accepted, mut rejected) = (0, 0);
    for i in 0..4000 {
        let premises = (0..1 + r.below(3)).map(|_| {
            let size = r.below(4);
            random_frm(&mut r, 0, size)
        });
        let premises = premises.collect();
        let size = r.below(3);
        let goal = random_frm(&mut r, 0, size);
        let c = Case {
            expect: Expect::Ok,
            name: format!("random {i}"),
            premises,
            goal,
        };
        if !check(&c).is_empty() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        let m = oracle::countermodel(&c, 2);
        assert!(
            m.is_none(),
            "accepted, but false in a model of size {m:?}: {c:?}"
        );
    }
    println!("random inferences: {accepted} accepted, {rejected} rejected");
    assert!(
        accepted > 200 && rejected > 200,
        "the generator is one-sided: {accepted} / {rejected}"
    );
}

/// Writes the cases as a Mizar article to $INFERENCE_MIZ (see `pascal.sh`).
#[test]
#[ignore = "writes a file for pascal.sh"]
fn write_article() {
    let path = std::env::var("INFERENCE_MIZ").expect("set INFERENCE_MIZ");
    std::fs::write(path, lang::miz_article(&cases())).unwrap();
}
