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

use lang::{subst_index_frm, Case, Expect, Spec, TypeExpr, F, T};
use mizar_kernel::builtin::{
    init_reverse_requirements, RQ_ANY, RQ_BELONGS_TO, RQ_ELEMENT, RQ_EQUALS_TO, RQ_REAL_ADD,
    RQ_REAL_DIFF, RQ_REAL_MULT, RQ_SET_MODE, RQ_ZERO_NUMBER,
};
use mizar_kernel::correl::*;
use mizar_kernel::enums::{prop_bit, ConstructorsKind, PropertyKind};
use mizar_kernel::lexicon::*;
use mizar_kernel::Kernel;
use std::collections::BTreeMap;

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

fn object() -> mizar_kernel::correl::Typ {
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
    preds: BTreeMap<String, usize>,
    funcs: BTreeMap<String, usize>,
    modes: Vec<String>,
    attrs: Vec<String>,
    /// declared properties of the symbols
    props: Vec<(String, String)>,
}

impl Names {
    fn of(s: &lang::Symbols) -> Names {
        Names {
            consts: s.consts.iter().cloned().collect(),
            preds: s.preds.clone(),
            funcs: s.funcs.clone(),
            modes: s.modes.iter().cloned().collect(),
            attrs: s.attrs.iter().cloned().collect(),
            props: Vec::new(),
        }
    }
    fn has_prop(&self, sym: &str) -> bool {
        self.props.iter().any(|(s, _)| s == sym)
    }
    fn nr(list: &[String], n: &str) -> i32 {
        list.iter().position(|x| x == n).unwrap() as i32 + 1
    }
    /// A mode of the standard environment declared by `hidden`: object, set.
    fn hidden_mode(m: &str) -> Option<i32> {
        match m {
            "object" => Some(1),
            "set" => Some(2),
            _ => None,
        }
    }
    /// The non-standard modes, in the order `declare` registers them.
    fn own_modes(list: &[String]) -> Vec<String> {
        list.iter()
            .filter(|m| Self::hidden_mode(m).is_none())
            .cloned()
            .collect()
    }
    fn mode_nr(&self, m: &str) -> i32 {
        if let Some(n) = Self::hidden_mode(m) {
            return n;
        }
        Self::nr(&Self::own_modes(&self.modes), m) + 2
    }
    fn nr_map(map: &BTreeMap<String, usize>, n: &str) -> i32 {
        map.keys().position(|x| x == n).unwrap() as i32 + 1
    }
    /// The number of a predicate: `=` is 1.
    fn pred_nr(&self, p: &str) -> i32 {
        Self::nr_map(&self.preds, p) + 1
    }
    fn func_nr(&self, f: &str) -> i32 {
        Self::nr_map(&self.funcs, f)
    }
    /// `depth` is the number of binders around the term: the bound variables
    /// are numbered from the outermost one.
    fn trm(&self, k: &Kernel, t: &T, depth: usize) -> Trm {
        match t {
            T::Var(n) => new_var_trm(IK_TRM_BOUND, *n as i32),
            T::Const(c) => new_var_trm(IK_TRM_CONSTANT, Self::nr(&self.consts, c)),
            T::Num(n) => new_var_trm(IK_TRM_NUMERAL, *n as i32),
            T::Choice(typ) => new_choice_trm(self.typ(k, &Some(typ.clone()), depth)),
            T::Fraenkel {
                typ, scope, compr, ..
            } => {
                // The bound variable of a Fraenkel term is numbered like a
                // universal quantifier at its place (the type is a list of
                // one).
                let t = self.typ(k, &Some(typ.clone()), depth);
                new_fraenkel_trm(
                    self.trm(k, scope, depth + 1),
                    self.frm(k, compr, depth + 1),
                    vec![t],
                )
            }
            T::App(f, a) => {
                let args = a.iter().map(|t| self.trm(k, t, depth)).collect();
                // A functor with a property or a requirement is a regular
                // functor, a scheme parameter has neither.
                let sort = if self.has_prop(f) || lang::is_arith_func(f) || lang::is_set_func(f) {
                    IK_TRM_FUNCTOR
                } else {
                    IK_TRM_SCH_FUNC
                };
                new_loc_func_trm(sort, self.func_nr(f), args)
            }
        }
    }
    /// The type of a bound variable or a constant: a mode with adjectives.
    /// An adjective is in both clusters: lower is what the type says, upper
    /// what the checker may use of it (they are equal without clusters).
    fn typ(&self, k: &Kernel, t: &Option<TypeExpr>, depth: usize) -> mizar_kernel::correl::Typ {
        let Some(t) = t else { return object() };
        let mode_nr = t.mode.as_ref().map_or(1, |m| self.mode_nr(m));
        let mut lower = AttrCollection::new();
        let mut upper = AttrCollection::new();
        for (a, neg) in &t.attrs {
            let nr = Self::nr(&self.attrs, a);
            // In a type's clusters a positive adjective is stored with neg=1
            // (analyzer AnalyzeAttributes).
            let n = !*neg as u8;
            lower.insert_attr(&k.tabs, nr, n, Vec::new());
            upper.insert_attr(&k.tabs, nr, n, Vec::new());
        }
        let args = t.mode_args.iter().map(|a| self.trm(k, a, depth)).collect();
        new_standard_typ(IK_TYP_MODE, lower, upper, mode_nr, args)
    }
    fn frm(&self, k: &Kernel, f: &F, depth: usize) -> Frm {
        match f {
            F::False => new_neg(new_verum()),
            F::Pred(p, a) => {
                let args = a.iter().map(|t| self.trm(k, t, depth)).collect();
                // As with functors: a predicate with a property or a
                // requirement is regular.
                let sort = if self.has_prop(p) || lang::is_arith_pred(p) || lang::is_set_pred(p) {
                    IK_FRM_PRED
                } else {
                    IK_FRM_SCH_PRED
                };
                new_pred_frm(sort, self.pred_nr(p), args, 0)
            }
            F::Is(a, att, neg) => {
                let f = new_pred_frm(
                    IK_FRM_ATTR,
                    Self::nr(&self.attrs, att),
                    vec![self.trm(k, a, depth)],
                    0,
                );
                if *neg {
                    new_neg(f)
                } else {
                    f
                }
            }
            F::Eq(a, b) => new_pred_frm(
                IK_FRM_PRED,
                1,
                vec![self.trm(k, a, depth), self.trm(k, b, depth)],
                0,
            ),
            F::Not(a) => new_neg(self.frm(k, a, depth)),
            F::And(a, b) => new_conj(self.frm(k, a, depth), self.frm(k, b, depth)),
            F::Or(a, b) => new_disj(self.frm(k, a, depth), self.frm(k, b, depth)),
            F::Imp(a, b) => new_impl(self.frm(k, a, depth), self.frm(k, b, depth)),
            F::Iff(a, b) => new_bicond(self.frm(k, a, depth), self.frm(k, b, depth)),
            F::All(t, a) => new_univ(self.typ(k, t, depth), self.frm(k, a, depth + 1)),
            F::Ex(t, a) => new_neg(new_univ(
                self.typ(k, t, depth),
                new_neg(self.frm(k, a, depth + 1)),
            )),
            F::Flex {
                conj,
                lower,
                upper,
                body,
            } => {
                // The expansion the kernel stores (NewExpansion in
                // ellipses.rs): for i being Nat holds
                //   not (L <= i & i <= R & not F)
                // for `& ... &`, and ... & F for `or ... or`; an `or ... or`
                // is the negation of the flex conjunction of the negations.
                let idx = depth as i32 + 1;
                // `0` is the zero functor in Mizar, and ExpandFlex needs it
                // as a functor (it writes the instance 0 with it).
                let lim = |t: &T| match t {
                    T::Num(0) => {
                        new_loc_func_trm(IK_TRM_FUNCTOR, k.tabs.rq(RQ_ZERO_NUMBER), vec![])
                    }
                    _ => self.trm(k, t, depth),
                };
                let lt = lim(lower);
                let rt = lim(upper);
                let i = || new_var_trm(IK_TRM_BOUND, idx);
                let leq = k.tabs.rq(RQ_LESS_OR_EQUAL);
                let g1 = new_pred_frm(IK_FRM_PRED, leq, vec![lt.clone(), i()], 0);
                let g2 = new_pred_frm(IK_FRM_PRED, leq, vec![i(), rt.clone()], 0);
                let b = self.frm(k, body, depth + 1);
                // The ends: the body with the index replaced by the limit.
                let end = |trm: &Trm| {
                    let mut f = cp_frm(&b);
                    within_frm(&mut f, &mut |t| {
                        if t.sort == IK_TRM_BOUND && t.var_nr() == idx {
                            *t = trm.clone();
                        }
                    });
                    f
                };
                let lf = end(&lt);
                let rf = end(&rt);
                let inner = if *conj { new_neg(b) } else { b };
                let scope = new_neg(new_conj(new_conj(g1, g2), inner));
                let expansion = new_univ(self.nat_typ(k), scope);
                if *conj {
                    new_flex_frm(lf, rf, expansion, lt, rt)
                } else {
                    new_neg(new_flex_frm(new_neg(lf), new_neg(rf), expansion, lt, rt))
                }
            }
        }
    }
    /// The type of the index of a flex formula: `set` with the adjective
    /// `natural` (NewNaturalCluster in ellipses.rs).
    fn nat_typ(&self, k: &Kernel) -> mizar_kernel::correl::Typ {
        let mut c = AttrCollection::new();
        c.insert_attr(&k.tabs, Self::nr(&self.attrs, "natural"), 1, Vec::new());
        new_standard_typ(
            IK_TYP_MODE,
            c.clone(),
            c,
            k.tabs.rq(RQ_SET_MODE),
            Vec::new(),
        )
    }
}

fn property(name: &str) -> PropertyKind {
    match name {
        "symmetry" => PropertyKind::Symmetry,
        "reflexivity" => PropertyKind::Reflexivity,
        "irreflexivity" => PropertyKind::Irreflexivity,
        "asymmetry" => PropertyKind::Asymmetry,
        "connectedness" => PropertyKind::Connectedness,
        "commutativity" => PropertyKind::Commutativity,
        "idempotence" => PropertyKind::Idempotence,
        "involutiveness" => PropertyKind::Involutiveness,
        "projectivity" => PropertyKind::Projectivity,
        p => panic!("unknown property {p}"),
    }
}

/// rqLessOrEqual (Ord in Requirement; not named in builtin.rs)
const RQ_LESS_OR_EQUAL: usize = 15;
/// rqPowerSet and rqInclusion, also not named in builtin.rs
const RQ_POWER_SET: usize = 8;
const RQ_INCLUSION: usize = 9;

/// The constructors of the modes, attributes, predicates and functors of a
/// case, with the declared properties.
fn declare(k: &mut Kernel, names: &Names, spec: &Spec) {
    for (i, name) in Names::own_modes(&names.modes).iter().enumerate() {
        let nr = i as i32 + 3;
        let mut m = Constr::new(ConstructorsKind::Mode, nr, b"INFER".to_vec());
        m.constr_typ = Some(object());
        if name == "Element" {
            // `Element of X` is the mode of the elements of X
            m.primaries = vec![object()];
            k.tabs.builtin[RQ_ELEMENT] = nr;
        }
        k.tabs.constr[ConstructorsKind::Mode.index()].push(m);
    }
    for (i, _) in names.attrs.iter().enumerate() {
        let mut a = Constr::new(ConstructorsKind::Attribute, i as i32 + 1, b"INFER".to_vec());
        a.primaries = vec![object()];
        a.constr_typ = Some(object());
        k.tabs.constr[ConstructorsKind::Attribute.index()].push(a);
    }
    let props = |sym: &str| {
        spec.props
            .iter()
            .filter(|(s, _)| s == sym)
            .fold(0, |bits, (_, p)| bits | prop_bit(property(p)))
    };
    for (i, (p, n)) in names.preds.iter().enumerate() {
        let mut c = Constr::new(ConstructorsKind::Predicate, i as i32 + 2, b"INFER".to_vec());
        c.primaries = vec![object(); *n];
        c.first_arg = 1;
        c.second_arg = if *n >= 2 { 2 } else { 0 };
        c.properties = props(p);
        k.tabs.constr[ConstructorsKind::Predicate.index()].push(c);
        match p.as_str() {
            "<=" => k.tabs.builtin[RQ_LESS_OR_EQUAL] = i as i32 + 2,
            "in" => k.tabs.builtin[RQ_BELONGS_TO] = i as i32 + 2,
            "c=" => k.tabs.builtin[RQ_INCLUSION] = i as i32 + 2,
            _ => {}
        }
    }
    for (i, (f, n)) in names.funcs.iter().enumerate() {
        let mut c = Constr::new(ConstructorsKind::Functor, i as i32 + 1, b"INFER".to_vec());
        c.primaries = vec![object(); *n];
        c.constr_typ = Some(object());
        c.first_arg = 1;
        c.second_arg = if *n >= 2 { 2 } else { 0 };
        c.properties = props(f);
        k.tabs.constr[ConstructorsKind::Functor.index()].push(c);
        let nr = i as i32 + 1;
        match f.as_str() {
            "+" => k.tabs.builtin[RQ_REAL_ADD] = nr,
            "*" => k.tabs.builtin[RQ_REAL_MULT] = nr,
            "-" => k.tabs.builtin[RQ_REAL_DIFF] = nr,
            "bool" => k.tabs.builtin[RQ_POWER_SET] = nr,
            _ => {}
        }
    }
    // ExpandFlex (prechecker) writes the instance 0 as the zero functor.
    let zero_nr = names.funcs.len() as i32 + 1;
    let mut z = Constr::new(ConstructorsKind::Functor, zero_nr, b"INFER".to_vec());
    z.constr_typ = Some(object());
    k.tabs.constr[ConstructorsKind::Functor.index()].push(z);
    k.tabs.builtin[RQ_ZERO_NUMBER] = zero_nr;
    // The requirements were registered after `hidden` built the reverse map.
    k.rev_req = init_reverse_requirements(&k.tabs.builtin);
}

/// The conditional clusters `cluster A -> B` over `object`: the antecedent
/// attribute implies the consequent one for every term.
fn register_clusters(k: &mut Kernel, names: &Names, spec: &Spec) {
    for (i, (a, b)) in spec.clusters.iter().enumerate() {
        // The subject is not an argument of the attribute: only the extra
        // arguments would be loci here, and `cluster A -> B` has none.
        let attr = |k: &Kernel, name: &str| {
            let mut c = AttrCollection::new();
            c.insert_attr(&k.tabs, Names::nr(&names.attrs, name), 1, Vec::new());
            c
        };
        let ante = attr(k, a);
        let cons = attr(k, b);
        let c = k.register_ccluster(
            i as i32 + 1,
            b"INFER",
            ante,
            cons,
            vec![object()],
            &object(),
        );
        k.conditional_cluster.insert(&k.tabs, c);
    }
}

/// The error numbers of the checker for `premises |- goal` (none: accepted).
fn check(spec: &Spec, c: &Case) -> Vec<i32> {
    let mut names = Names::of(&lang::all_symbols(spec));
    names.props = spec.props.clone();
    let mut k = hidden();
    declare(&mut k, &names, spec);
    register_clusters(&mut k, &names, spec);
    k.cur_sch_func_typ = vec![object(); names.funcs.len()];
    for i in 1..=names.consts.len() {
        k.fixed_var[i].typ = Some(object());
    }
    for (a, t) in &spec.consts {
        let i = Names::nr(&names.consts, a) as usize;
        let t = names.typ(&k, &Some(t.clone()), 0);
        k.fixed_var[i].typ = Some(t);
    }
    let mut inference = vec![new_neg(names.frm(&k, &c.goal, 0))];
    inference.extend(c.premises.iter().map(|p| names.frm(&k, p, 0)));
    k.inference_checker(&inference, names.consts.len() as i32, &mut |_, _| {}, false)
}

/// As `check`, for a case that is not part of a spec (the random ones).
fn check_bare(c: &Case) -> Vec<i32> {
    let mut names = Names::of(&c.symbols());
    names.props = Vec::new();
    let mut k = hidden();
    declare(&mut k, &names, &Spec::default());
    k.cur_sch_func_typ = vec![object(); names.funcs.len()];
    for i in 1..=names.consts.len() {
        k.fixed_var[i].typ = Some(object());
    }
    let mut inference = vec![new_neg(names.frm(&k, &c.goal, 0))];
    inference.extend(c.premises.iter().map(|p| names.frm(&k, p, 0)));
    k.inference_checker(&inference, names.consts.len() as i32, &mut |_, _| {}, false)
}

fn spec() -> Spec {
    lang::parse_file(include_str!("cases.txt"))
}

#[test]
fn cases_have_the_expected_verdict() {
    let spec = spec();
    let mut wrong = Vec::new();
    for c in &spec.cases {
        let errs = check(&spec, c);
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
    let spec = spec();
    let mut wrong = Vec::new();
    for c in &spec.cases {
        let m = oracle::countermodel(&spec, c, 3);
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

/// An arithmetic term: a variable, a constant, a numeral, or a sum or a
/// product of two. It is used only inside `=` and `<=`, where the oracle
/// compares exact integer values (an uninterpreted predicate applied to a
/// value outside the model's window would have no exact meaning).
fn random_arith_trm(r: &mut Rng, depth: usize, size: usize) -> T {
    if size == 0 {
        return match r.below(4) {
            0 if depth > 0 => T::Var(r.below(depth) + 1),
            1 => T::Const(["a", "b", "c"][r.below(3)].into()),
            2 => T::Num(r.below(4) as i64),
            _ => T::Const(["a", "b"][r.below(2)].into()),
        };
    }
    match r.below(4) {
        0 | 1 => random_arith_trm(r, depth, 0),
        2 => T::App(
            "+".into(),
            vec![
                random_arith_trm(r, depth, size - 1),
                random_arith_trm(r, depth, size - 1),
            ],
        ),
        _ => T::App(
            "*".into(),
            vec![
                random_arith_trm(r, depth, size - 1),
                random_arith_trm(r, depth, size - 1),
            ],
        ),
    }
}

fn random_frm(r: &mut Rng, depth: usize, size: usize) -> F {
    if size == 0 {
        let t = |r: &mut Rng| random_trm(r, depth, 1);
        let at = |r: &mut Rng| random_arith_trm(r, depth, 2);
        return match r.below(6) {
            0 => F::Pred("P".into(), vec![t(r)]),
            1 => F::Pred("Q".into(), vec![t(r)]),
            2 => F::Pred("R".into(), vec![t(r), t(r)]),
            3 => F::Eq(t(r), t(r)),
            4 => F::Eq(at(r), at(r)),
            _ => F::Pred("<=".into(), vec![at(r), at(r)]),
        };
    }
    let n = size - 1;
    match r.below(8) {
        0 | 1 => F::All(None, random_frm(r, depth + 1, n).into()),
        2 => F::Ex(None, random_frm(r, depth + 1, n).into()),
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

// --- random inferences that are nearly right ---------------------------
//
// A valid inference is built from a template (the templates use flexary
// formulas, attributes, functions, equality and quantifiers), then one place
// is changed: a sign, a limit, an argument, a variable. Most of the results
// are therefore plausible but false, which is what a unifier error needs.

fn num(n: i64) -> T {
    T::Num(n)
}
fn var(n: usize) -> T {
    T::Var(n)
}
fn plus(a: T, b: T) -> T {
    T::App("+".into(), vec![a, b])
}
fn leq(a: T, b: T) -> F {
    F::Pred("<=".into(), vec![a, b])
}
fn pred(name: &str, a: Vec<T>) -> F {
    F::Pred(name.into(), a)
}
fn flex(conj: bool, lower: T, upper: T, body: F) -> F {
    F::Flex {
        conj,
        lower,
        upper,
        body: body.into(),
    }
}

/// A limit: a number 0..5, the constant `n`, or `n + c`.
fn random_lim(r: &mut Rng) -> T {
    match r.below(4) {
        0 => num(r.below(6) as i64),
        1 => T::Const("n".into()),
        2 => plus(T::Const("n".into()), num(r.below(4) as i64)),
        _ => num(r.below(3) as i64),
    }
}

/// A body that uses the flex index, the innermost bound variable at `depth`.
fn random_body(r: &mut Rng, depth: usize) -> F {
    let i = || var(depth + 1);
    let c = r.below(3) as i64;
    match r.below(6) {
        0 => pred("P", vec![i()]),
        1 => pred("P", vec![plus(i(), num(c))]),
        2 => pred("P", vec![T::App("*".into(), vec![num(2), i()])]),
        3 => leq(i(), num(c)),
        4 => F::Eq(i(), num(c)),
        _ => F::Not(pred("P", vec![i()]).into()),
    }
}

/// A valid inference from a template.
fn random_valid(r: &mut Rng) -> Case {
    let (premises, goal) = match r.below(8) {
        // an instance of a bounded forall
        0 => {
            let (l, u, k) = (random_lim(r), random_lim(r), random_lim(r));
            let body = random_body(r, 0);
            let goal = subst_index_frm(&body, 0, &k);
            (
                vec![
                    flex(true, l.clone(), u.clone(), body),
                    leq(l.clone(), k.clone()),
                    leq(k.clone(), u.clone()),
                    leq(num(0), l),
                ],
                goal,
            )
        }
        // an introduction of a bounded exists
        1 => {
            let (l, u, k) = (random_lim(r), random_lim(r), random_lim(r));
            let body = random_body(r, 0);
            let inst = subst_index_frm(&body, 0, &k);
            (
                vec![
                    inst,
                    leq(l.clone(), k.clone()),
                    leq(k.clone(), u.clone()),
                    leq(num(0), l.clone()),
                ],
                flex(false, l, u, body),
            )
        }
        // flex12.miz: a flex with a compound index against `& a .. b : i <> 1`
        2 => {
            let (l, u) = (r.below(3) as i64, r.below(3) as i64);
            let g =
                |a: T, b: T| F::Not(F::And(leq(a, num(1)).into(), leq(num(1), b).into()).into());
            let th = F::All(
                None,
                F::All(
                    None,
                    F::Imp(
                        flex(true, var(1), var(2), F::Not(F::Eq(var(3), num(1)).into())).into(),
                        g(var(1), var(2)).into(),
                    )
                    .into(),
                )
                .into(),
            );
            let second = flex(
                true,
                num(l),
                num(u),
                F::Not(F::Eq(T::App("*".into(), vec![num(2), var(1)]), num(1)).into()),
            );
            (
                vec![th, second],
                g(
                    T::App("*".into(), vec![num(2), num(l)]),
                    T::App("*".into(), vec![num(2), num(u)]),
                ),
            )
        }
        // a universal instance
        3 => (
            vec![F::All(None, pred("P", vec![var(1)]).into())],
            pred("P", vec![T::Const("a".into())]),
        ),
        // equality and an attribute
        4 => {
            let a = T::Const("a".into());
            let b = T::Const("b".into());
            (
                vec![F::Eq(a.clone(), b.clone()), F::Is(a, "A".into(), false)],
                F::Is(b, "A".into(), false),
            )
        }
        // arithmetic: congruence of a sum, and transitivity of <=
        6 => {
            let (a, b, c) = (
                T::Const("a".into()),
                T::Const("b".into()),
                T::Const("c".into()),
            );
            (
                vec![F::Eq(a.clone(), b.clone())],
                F::Eq(plus(a, c.clone()), plus(b, c)),
            )
        }
        7 => {
            let (a, b, c) = (
                T::Const("a".into()),
                T::Const("b".into()),
                T::Const("c".into()),
            );
            (
                vec![leq(a.clone(), b.clone()), leq(b, c.clone())],
                leq(a, c),
            )
        }
        // a quantifier in a premise
        _ => (
            vec![
                F::All(
                    None,
                    F::Imp(
                        pred("P", vec![var(1)]).into(),
                        pred("Q", vec![var(1)]).into(),
                    )
                    .into(),
                ),
                pred("P", vec![T::Const("a".into())]),
            ],
            pred("Q", vec![T::Const("a".into())]),
        ),
    };
    Case {
        expect: Expect::Ok,
        pascal_accepts: false,
        name: String::new(),
        premises,
        goal,
    }
}

fn mutate_args(r: &mut Rng, args: &[T], depth: usize) -> Vec<T> {
    let mut v = args.to_vec();
    if !v.is_empty() {
        let i = r.below(v.len());
        v[i] = mutate_trm(r, &v[i], depth);
    }
    v
}

fn mutate_trm(r: &mut Rng, t: &T, depth: usize) -> T {
    match t {
        T::Num(n) => T::Num(*n + if r.below(2) == 0 { 1 } else { -1 }),
        T::Var(n) => match r.below(3) {
            0 if depth > 0 => var(r.below(depth) + 1),
            1 => plus(var(*n), num(1)),
            _ => var(*n),
        },
        T::Const(c) => T::Const(if c == "n" { "m" } else { "n" }.into()),
        T::App(f, a) => T::App(f.clone(), mutate_args(r, a, depth)),
        T::Choice(_) | T::Fraenkel { .. } => t.clone(),
    }
}

/// One local change of a formula.
fn mutate_here(r: &mut Rng, f: &F, depth: usize) -> F {
    match f {
        F::Not(a) => (**a).clone(),
        F::And(a, b) => F::Or(a.clone(), b.clone()),
        F::Or(a, b) => F::And(a.clone(), b.clone()),
        F::Imp(a, b) => F::Imp(b.clone(), a.clone()),
        F::Iff(a, b) => F::Imp(a.clone(), b.clone()),
        F::All(t, a) => F::Ex(t.clone(), a.clone()),
        F::Ex(t, a) => F::All(t.clone(), a.clone()),
        F::Pred(p, a) => F::Pred(p.clone(), mutate_args(r, a, depth)),
        F::Eq(a, b) => F::Eq(b.clone(), a.clone()),
        F::Is(t, a, n) => F::Is(t.clone(), a.clone(), !n),
        F::False => pred("P", vec![num(0)]),
        F::Flex {
            conj,
            lower,
            upper,
            body,
        } => match r.below(4) {
            0 => flex(!conj, lower.clone(), upper.clone(), (**body).clone()),
            1 => flex(
                *conj,
                plus(lower.clone(), num(1)),
                upper.clone(),
                (**body).clone(),
            ),
            2 => flex(
                *conj,
                lower.clone(),
                plus(upper.clone(), num(1)),
                (**body).clone(),
            ),
            _ => flex(
                *conj,
                lower.clone(),
                upper.clone(),
                mutate_here(r, body, depth + 1),
            ),
        },
    }
}

/// One place of a formula changed, or a subformula changed.
fn mutate_frm(r: &mut Rng, f: &F, depth: usize) -> F {
    if r.below(3) == 0 {
        return mutate_here(r, f, depth);
    }
    match f {
        F::Not(a) => F::Not(mutate_frm(r, a, depth).into()),
        F::And(a, b) => F::And(mutate_frm(r, a, depth).into(), b.clone()),
        F::Or(a, b) => F::Or(mutate_frm(r, a, depth).into(), b.clone()),
        F::Imp(a, b) => F::Imp(mutate_frm(r, a, depth).into(), b.clone()),
        F::Iff(a, b) => F::Iff(mutate_frm(r, a, depth).into(), b.clone()),
        F::All(t, a) => F::All(t.clone(), mutate_frm(r, a, depth + 1).into()),
        F::Ex(t, a) => F::Ex(t.clone(), mutate_frm(r, a, depth + 1).into()),
        F::Flex {
            conj,
            lower,
            upper,
            body,
        } => flex(
            *conj,
            lower.clone(),
            upper.clone(),
            mutate_frm(r, body, depth + 1),
        ),
        F::Pred(..) | F::Eq(..) | F::Is(..) | F::False => mutate_here(r, f, depth),
    }
}

/// A valid inference with one place changed.
fn random_nearly_right(r: &mut Rng) -> Case {
    let c = random_valid(r);
    match r.below(3) {
        0 => {
            let goal = mutate_frm(r, &c.goal, 0);
            Case { goal, ..c }
        }
        1 => {
            let mut premises = c.premises;
            if !premises.is_empty() {
                let i = r.below(premises.len());
                premises[i] = mutate_frm(r, &premises[i], 0);
            }
            Case { premises, ..c }
        }
        _ => {
            let premises = c.premises.iter().map(|p| mutate_frm(r, p, 0)).collect();
            Case { premises, ..c }
        }
    }
}

/// Nothing the checker accepts may have a countermodel. This does not need
/// the Pascal original, so it also sees errors that both versions share.
#[test]
fn accepted_random_inferences_have_no_countermodel() {
    let mut r = Rng(20_261_215);
    let (mut accepted, mut rejected, mut panicked) = (0, 0, 0);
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
            pascal_accepts: false,
            name: format!("random {i}"),
            premises,
            goal,
        };
        // An untyped random formula can reach an internal assertion of the
        // checker (unifier.rs, MizAssert 2596, which the Pascal original has
        // too). That is neither an acceptance nor a rejection: count it apart.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check_bare(&c)));
        let errs = match r {
            Ok(e) => e,
            Err(_) => {
                panicked += 1;
                continue;
            }
        };
        if !errs.is_empty() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        let m = oracle::countermodel(&Spec::default(), &c, 2);
        assert!(
            m.is_none(),
            "accepted, but false in a model of size {m:?}: {c:?}"
        );
    }
    println!("random inferences: {accepted} accepted, {rejected} rejected, {panicked} panicked");
    assert!(
        accepted > 200 && rejected > 200,
        "the generator is one-sided: {accepted} / {rejected}"
    );
}

/// The same check for the nearly-right random inferences. The length comes
/// from the environment for a long run:
/// `INFERENCE_RANDOM_CASES=100000 INFERENCE_ORACLE_CASES=2000 cargo test ...`;
/// the countermodel search runs on the first `INFERENCE_ORACLE_CASES`
/// accepted inferences, because it is much slower than the checker.
#[test]
fn nearly_right_random_inferences() {
    let count: usize = std::env::var("INFERENCE_RANDOM_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(600);
    let oracle_count: usize = std::env::var("INFERENCE_ORACLE_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40);
    let mut r = Rng(20_261_217);
    let (mut accepted, mut rejected, mut checked) = (0, 0, 0);
    for _ in 0..count {
        let c = random_nearly_right(&mut r);
        if !check_bare(&c).is_empty() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        if checked < oracle_count {
            checked += 1;
            let m = oracle::countermodel(&Spec::default(), &c, 3);
            assert!(
                m.is_none(),
                "accepted, but false in a model of size {m:?}: {c:?}"
            );
        }
    }
    println!(
        "nearly-right inferences: {accepted} accepted, {rejected} rejected, \
         {checked} countermodel searches of {count}"
    );
    if count >= 500 {
        assert!(
            accepted * 20 >= count,
            "fewer than 5% accepted: the run says little ({accepted} / {count})"
        );
    }
}

/// Writes the cases as a Mizar article to $INFERENCE_MIZ (see `pascal.sh`).
#[test]
#[ignore = "writes a file for pascal.sh"]
fn write_article() {
    let path = std::env::var("INFERENCE_MIZ").expect("set INFERENCE_MIZ");
    let spec = spec();
    std::fs::write(&path, lang::miz_article(&spec)).unwrap();
    let dict = std::path::Path::new(&path).parent().unwrap().join("dict");
    std::fs::create_dir_all(&dict).unwrap();
    std::fs::write(dict.join("infer.voc"), lang::miz_vocabulary(&spec)).unwrap();
}
