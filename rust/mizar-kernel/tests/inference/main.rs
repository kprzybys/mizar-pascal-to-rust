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

use lang::{Case, Expect, Spec, TypeExpr, F, T};
use mizar_kernel::builtin::{
    init_reverse_requirements, RQ_ANY, RQ_BELONGS_TO, RQ_ELEMENT, RQ_EQUALS_TO, RQ_REAL_ADD,
    RQ_REAL_DIFF, RQ_REAL_MULT, RQ_SET_MODE,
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
    fn trm(&self, k: &Kernel, t: &T) -> Trm {
        match t {
            T::Var(n) => new_var_trm(IK_TRM_BOUND, *n as i32),
            T::Const(c) => new_var_trm(IK_TRM_CONSTANT, Self::nr(&self.consts, c)),
            T::Num(n) => new_var_trm(IK_TRM_NUMERAL, *n as i32),
            T::Choice(typ) => new_choice_trm(self.typ(k, &Some(typ.clone()))),
            T::Fraenkel {
                typ, scope, compr, ..
            } => {
                // The bound variable of a Fraenkel term is numbered like a
                // universal quantifier at its place (the type is a list of
                // one).
                let t = self.typ(k, &Some(typ.clone()));
                new_fraenkel_trm(self.trm(k, scope), self.frm(k, compr), vec![t])
            }
            T::App(f, a) => {
                let args = a.iter().map(|t| self.trm(k, t)).collect();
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
    fn typ(&self, k: &Kernel, t: &Option<TypeExpr>) -> mizar_kernel::correl::Typ {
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
        let args = t.mode_args.iter().map(|a| self.trm(k, a)).collect();
        new_standard_typ(IK_TYP_MODE, lower, upper, mode_nr, args)
    }
    fn frm(&self, k: &Kernel, f: &F) -> Frm {
        match f {
            F::False => new_neg(new_verum()),
            F::Pred(p, a) => {
                let args = a.iter().map(|t| self.trm(k, t)).collect();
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
                    vec![self.trm(k, a)],
                    0,
                );
                if *neg {
                    new_neg(f)
                } else {
                    f
                }
            }
            F::Eq(a, b) => new_pred_frm(IK_FRM_PRED, 1, vec![self.trm(k, a), self.trm(k, b)], 0),
            F::Not(a) => new_neg(self.frm(k, a)),
            F::And(a, b) => new_conj(self.frm(k, a), self.frm(k, b)),
            F::Or(a, b) => new_disj(self.frm(k, a), self.frm(k, b)),
            F::Imp(a, b) => new_impl(self.frm(k, a), self.frm(k, b)),
            F::Iff(a, b) => new_bicond(self.frm(k, a), self.frm(k, b)),
            F::All(t, a) => new_univ(self.typ(k, t), self.frm(k, a)),
            F::Ex(t, a) => new_neg(new_univ(self.typ(k, t), new_neg(self.frm(k, a)))),
        }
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
        let t = names.typ(&k, &Some(t.clone()));
        k.fixed_var[i].typ = Some(t);
    }
    let mut inference = vec![new_neg(names.frm(&k, &c.goal))];
    inference.extend(c.premises.iter().map(|p| names.frm(&k, p)));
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
    let mut inference = vec![new_neg(names.frm(&k, &c.goal))];
    inference.extend(c.premises.iter().map(|p| names.frm(&k, p)));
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
        if !check_bare(&c).is_empty() {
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
    let spec = spec();
    std::fs::write(&path, lang::miz_article(&spec)).unwrap();
    let dict = std::path::Path::new(&path).parent().unwrap().join("dict");
    std::fs::create_dir_all(&dict).unwrap();
    std::fs::write(dict.join("infer.voc"), lang::miz_vocabulary(&spec)).unwrap();
}
