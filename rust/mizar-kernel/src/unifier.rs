// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/unifier.pas: Unification, the last stage of the
//! check of a disjunct, after Equate and PreUnification: the universal
//! formulas of PosBas are refuted by instantiating their quantified
//! variables (free variables) with classes of equal terms (Verify, one
//! formula; Unifiable, a pair, by one resolution step), and so are the
//! Fraenkel memberships. The CH_REPORT, CHSTAT and MDEBUG blocks are not
//! ported; SwitchOffUnifier (the option -u) is `Kernel::switch_off_unifier`.
//!
//! The data of InitUnifier (checker.rs) are `UniTables` (`Kernel::uni`).
//! The InstCollection constructors are the methods of `Uni`, which holds
//! the read-only state (the constructor tables, the equalizer's state,
//! `UniTables`, FreeVarType) and the mutable one (FreeVarUnifs, UnifBase,
//! BoundVarNbr, LatOvfl); the standardization (PositivelyStandarized,
//! RemoveExtQuantifier, NormalizeAsFalse) is done before, by `Kernel`
//! methods. See PORTING_NOTES.md, "Checker: the unifier".

use crate::builtin::{RQ_BELONGS_TO, RQ_ELEMENT, RQ_EQUALS_TO, RQ_POSITIVE, RQ_REAL_ADD};
use crate::correl::*;
use crate::enums::{ConstructorsKind, PropertyKind};
use crate::equalizer::{
    adjust_trm_list, get_attr, switch_args, visit_trm, EqState, ValRec, MAX_TRM_NBR,
};
use crate::lexicon::*;
use crate::prechecker::{ul_insert, Eval, LatStatus, PreInst};
use crate::Kernel;
use mizar_numbers::{
    are_eq_complex, divides, is_eq_with_int, is_integer_number, is_rational_gt, is_rational_le,
};
use std::collections::HashMap;

const RQ_EMPTY: usize = 5;
const RQ_POWER_SET: usize = 8;
const RQ_INCLUSION: usize = 9;
const RQ_LESS_OR_EQUAL: usize = 15;
const RQ_NEGATIVE: usize = 28;
const RQ_DIVIDES: usize = 37;

/// ComplexTrmExprKind (expTrmFunctor, expTrmAggreg, expTrmSelector,
/// expTrmPrivFunc, expTrmSchFunc, expTrmChoice, expTrmFraenkel): the
/// indices of EqList; EXP_KINDS is TrmKindArr
const EXP_FUNCTOR: usize = 0;
const EXP_AGGREG: usize = 1;
const EXP_SELECTOR: usize = 2;
const EXP_PRIV_FUNC: usize = 3;
const EXP_SCH_FUNC: usize = 4;
const EXP_CHOICE: usize = 5;
const EXP_FRAENKEL: usize = 6;
pub const EXP_KINDS: [u8; 7] = [
    IK_TRM_FUNCTOR,
    IK_TRM_AGGREG,
    IK_TRM_SELECTOR,
    IK_TRM_PRIV_FUNC,
    IK_TRM_SCH_FUNC,
    IK_TRM_CHOICE,
    IK_TRM_FRAENKEL,
];

/// The globals InitUnifier sets (unifier.pas's interface), indexed by
/// the class number 1..EqClassNbr. Pascal's arrays [1..MaxTrmNbr] keep
/// the values of earlier checks where InitUnifier does not set them;
/// here they are None (a panic if read: every class 1..EqClassNbr has a
/// root after RenumEqClasses).
#[derive(Debug, Default)]
pub struct UniTables {
    /// ETrm[1..EqClassNbr]: EqConst terms with VarNr = TrmInfo = k
    pub e_trm: Vec<Trm>,
    /// EqClassVal
    pub eq_class_val: Vec<Option<ValRec>>,
    /// EqClassType (moved out of TrmS\[k].XTypClass)
    pub eq_class_type: Vec<Option<Vec<Typ>>>,
    /// EqClassSuperCluster: the slot k of TrmS whose SuperCluster it is
    pub eq_class_sc: Vec<Option<usize>>,
    /// DConstEqClass: the class of each inference constant (a NatFunc)
    pub d_const_eq_class: Eval,
    /// EqList\[ComplexTrmExprKind]\[0..EqClassNbr]: the members of the
    /// classes (indices into EqState::occs), in the order of the class
    /// lists
    pub eq_list: [Vec<Vec<usize>>; 7],
}

/// NatFunc.Assign(x, y) of a consistent NatFunc: inserted unless present
/// (an assignment of another value would refute the NatFunc: Count 0,
/// nConsistent false; a panic here)
pub fn nat_func_assign(e: &mut Eval, x: i32, y: i32) {
    let i = e.partition_point(|&(a, _)| a < x);
    if i < e.len() && e[i].0 == x {
        assert!(e[i].1 == y, "NatFunc.Assign: refuted (another value)");
        return;
    }
    e.insert(i, (x, y));
}

fn nat_func_value(e: &Eval, x: i32) -> Option<i32> {
    let i = e.partition_point(|&(a, _)| a < x);
    (i < e.len() && e[i].0 == x).then(|| e[i].1)
}

/// LastArg (MizAssert 2513)
fn last_arg(l: &[Trm]) -> &Trm {
    l.last().expect("MizAssert 2513")
}

/// CopyTermList1: a copy without the last element
fn copy_term_list1(l: &[Trm]) -> TrmList {
    l[..l.len().saturating_sub(1)].to_vec()
}

/// GetBinArgs (MizAssert 2581, 2582): the first two adjusted arguments
fn get_bin_args<'f>(tabs: &Tables, f: &'f Frm) -> (&'f Trm, &'f Trm) {
    let (_, a) = tabs.adjust_frm(f);
    assert!(!a.is_empty(), "MizAssert 2581");
    assert!(a.len() >= 2, "MizAssert 2582");
    (&a[0], &a[1])
}

/// The parts of a Fraenkel term
fn fraenkel_parts(t: &Trm) -> (&Vec<Typ>, &Trm, &Frm) {
    match &t.kind {
        TrmKind::Fraenkel {
            lambda_args,
            scope,
            compr,
            ..
        } => (lambda_args, scope, compr),
        _ => panic!("not a Fraenkel term (sort {})", t.sort),
    }
}

fn choice_typ(t: &Trm) -> &Typ {
    match &t.kind {
        TrmKind::Choice { typ } => typ,
        _ => panic!("not a choice term (sort {})", t.sort),
    }
}

fn qual_parts(f: &Frm) -> (&Trm, &Typ) {
    match &f.kind {
        FrmKind::Qual { trm, typ } => (trm, typ),
        _ => panic!("not a qualifying formula (sort {})", f.sort),
    }
}

fn univ_parts(f: &Frm) -> (&Typ, &Frm) {
    match &f.kind {
        FrmKind::Univ { typ, scope, .. } => (typ, scope),
        _ => panic!("not a universal formula (sort {})", f.sort),
    }
}

fn conjuncts(f: &Frm) -> &Vec<Frm> {
    match &f.kind {
        FrmKind::Conj { conjuncts } => conjuncts,
        _ => panic!("not a conjunction (sort {})", f.sort),
    }
}

fn flex_parts(f: &Frm) -> (&Frm, &Frm) {
    match &f.kind {
        FrmKind::Flex {
            left_orig,
            right_orig,
            ..
        } => (left_orig, right_orig),
        _ => panic!("not a flex-conjunction (sort {})", f.sort),
    }
}

/// The expansion `for i st L <= i & i <= R holds F` of a flex-conjunction
/// (stored as for i holds not (L <= i & i <= R & not F)): L, R and the
/// conjuncts of `not F`
fn flex_expansion_parts(f: &Frm) -> Option<(&Trm, &Trm, &[Frm])> {
    let FrmKind::Flex { expansion, .. } = &f.kind else {
        return None;
    };
    let FrmKind::Univ { scope, .. } = &expansion.kind else {
        return None;
    };
    if scope.sort != IK_FRM_NEG || scope.neg_arg().sort != IK_FRM_CONJ {
        return None;
    }
    let c = conjuncts(scope.neg_arg());
    if c.len() < 3 || c[0].sort != IK_FRM_PRED || c[1].sort != IK_FRM_PRED {
        return None;
    }
    Some((c[0].pred().1.first()?, c[1].pred().1.get(1)?, &c[2..]))
}

fn has_bound(t: &Trm, nr: i32) -> bool {
    let mut found = false;
    visit_trm(t, &mut |x| {
        found |= x.sort == IK_TRM_BOUND && x.var_nr() == nr
    });
    found
}

/// Whether `t` has a binder of its own (its variables are numbered from
/// the depth of the place where it stands)
fn has_binder(t: &Trm) -> bool {
    match &t.kind {
        TrmKind::Fraenkel { .. } | TrmKind::Choice { .. } => true,
        TrmKind::Func { args, .. } | TrmKind::PrivFunc { args, .. } => args.iter().any(has_binder),
        _ => false,
    }
}

/// `t` with its one occurrence of the bound variable `nr` replaced by
/// `by`, when `t` is the variable plus something without it (the variable
/// alone, `a + i`, `i + a`, `(i + a) + b`...); None for any other term
fn shifted(tabs: &Tables, t: &Trm, nr: i32, by: &Trm) -> Option<Trm> {
    match t.sort {
        IK_TRM_BOUND => (t.var_nr() == nr).then(|| by.clone()),
        IK_TRM_FUNCTOR => {
            let add = tabs.rq(RQ_REAL_ADD);
            let (n, a) = tabs.adjust_trm(t);
            if add == 0 || n != add || a.len() != 2 {
                return None;
            }
            let args = t.func().1;
            let with: Vec<usize> = (0..args.len())
                .filter(|&k| has_bound(&args[k], nr))
                .collect();
            let &[k] = &with[..] else {
                return None;
            };
            if k + 2 < args.len() {
                return None;
            }
            let new = shifted(tabs, &args[k], nr, by)?;
            let mut r = t.clone();
            let TrmKind::Func { args, .. } = &mut r.kind else {
                return None;
            };
            args[k] = new;
            Some(r)
        }
        _ => None,
    }
}

/// ReplacePlaceHolderByConjunctNumber: the body of an expansion for the
/// value `by` of its bound variable `nr`
fn flex_instance(f: &Frm, nr: i32, by: &Trm) -> Frm {
    let mut f = f.clone();
    within_frm(&mut f, &mut |t| {
        if t.sort == IK_TRM_BOUND {
            if t.var_nr() == nr {
                *t = by.clone();
            } else if t.var_nr() > nr {
                *t.var_nr_mut() -= 1;
            }
        }
    });
    f
}

/// The bound variables of two expansions being unified: the variable of
/// the first (with free variables) is `v1` in [l1, r1], that of the
/// second `v2` in [l2, r2]
struct FlexVars {
    v1: i32,
    v2: i32,
    l1: Trm,
    r1: Trm,
    l2: Trm,
    r2: Trm,
}

/// The arguments of a predicate formula with the arguments at fFirstArg
/// and fSecondArg of its constructor switched, adjusted
/// (AdjustTrmList(ikFrmPred, PredNr, SwitchArgs(..)))
fn switched_adjusted(tabs: &Tables, f: &Frm) -> TrmList {
    let (nr, args) = f.pred();
    let c = tabs.at(ConstructorsKind::Predicate, nr);
    let l = switch_args(c.first_arg, c.second_arg, args);
    adjust_trm_list(tabs, ConstructorsKind::Predicate, nr, &l).to_vec()
}

fn symmetric(tabs: &Tables, f: &Frm) -> bool {
    tabs.at(ConstructorsKind::Predicate, f.pred().0)
        .has_property(PropertyKind::Symmetry)
}

// ---------------------------------------------------------------------
// Similarity of basic formulas (CollectComplementaryLiterals)

/// AttrAreSimilar
fn attr_are_similar(a: &Attr, b: &Attr) -> bool {
    a.nr == b.nr && a.neg == b.neg
}

/// ClustersAreSimilar
fn clusters_are_similar(c1: &AttrCollection, c2: &AttrCollection) -> bool {
    c1.items.len() == c2.items.len()
        && c1
            .items
            .iter()
            .zip(&c2.items)
            .all(|(a, b)| attr_are_similar(a, b))
}

/// TypsAreSimilar
fn typs_are_similar(tabs: &Tables, f: &Typ, a: &Typ) -> bool {
    if f.sort != a.sort || !clusters_are_similar(&f.lower, &a.lower) {
        return false;
    }
    if f.mod_nr == a.mod_nr {
        return true;
    }
    match f.sort {
        IK_TYP_MODE => f.mod_nr == tabs.adjust_typ(a).0,
        IK_TYP_STRUCT => false,
        s => panic!("RunTimeError 2902: TypsAreSimilar of sort {s}"),
    }
}

/// FrmsAreSimilar
fn frms_are_similar(tabs: &Tables, f: &Frm, a: &Frm) -> bool {
    if f.sort != a.sort {
        return false;
    }
    match f.sort {
        IK_FRM_VERUM | IK_FRM_THESIS => true,
        IK_FRM_NEG => frms_are_similar(tabs, f.neg_arg(), a.neg_arg()),
        IK_FRM_QUAL => typs_are_similar(tabs, qual_parts(f).1, qual_parts(a).1),
        IK_FRM_CONJ => {
            let (c1, c2) = (conjuncts(f), conjuncts(a));
            c1.len() == c2.len() && c1.iter().zip(c2).all(|(x, y)| frms_are_similar(tabs, x, y))
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => f.pred().0 == a.pred().0,
        IK_FRM_ATTR => tabs.adjust_attr_frm(a).0 == tabs.adjust_attr_frm(f).0,
        IK_FRM_PRED => tabs.adjust_frm(a).0 == tabs.adjust_frm(f).0,
        IK_FRM_UNIV | IK_FRM_FLEX_CONJ => false,
        s => panic!("RunTimeError 3903: FrmsAreSimilar of sort {s}"),
    }
}

/// A ComplimentaryLiterals item: the clauses, the atoms, the
/// substitutions (nil: an overflow)
struct ComplLit {
    clause1: usize,
    clause2: usize,
    atom1: usize,
    atom2: usize,
    insts: Option<PreInst>,
}

/// The InstCollection constructors (UNI*, Unify*, COMP*) with the state
/// they read and change
struct Uni<'a> {
    tabs: &'a Tables,
    eq: &'a EqState,
    ut: &'a UniTables,
    /// FreeVarType
    free_var_type: &'a [Typ],
    /// FreeVarUnifs: (IntKey = VarNr * MaxTrmNbr + class, Coll), sorted
    /// by the key as long as the insertion places are right
    free_var_unifs: Vec<(i32, PreInst)>,
    unif_base: i32,
    bound_var_nbr: i32,
    lat_ovfl: bool,
    /// The assignments BoundVar[BoundVarNbr]:=Quantified of UNIFrm (in
    /// order), done on the kernel's BoundVar when the unifier is left
    bound_var_writes: Vec<(usize, Typ)>,
    /// The variables of the expansions around the expressions
    flex_vars: Vec<FlexVars>,
    /// The number of calls of UNITrm outside expansions
    uni_trm_calls: u32,
    /// The results of UNITrm kept after `UNI_TRM_MEMO_AFTER` calls: the
    /// key is the terms with UnifBase, BoundVarNbr and LatOvfl, the value
    /// the result and LatOvfl after the call
    uni_trm_memo: HashMap<Vec<u8>, (PreInst, bool), KeyHash>,
    key_buf: Vec<u8>,
}
/// UNITrm compares a term with every member of a class, and so do the
/// calls for the arguments: the number of calls grows with the power of
/// the depth of the term, while only few of them are different (51
/// million calls of 104 kinds in tests/pascal_errors/flex28.miz). After
/// this number of calls in one unification the results are remembered.
/// Steps of the MML reach it (35 million calls after it in descip_1), so
/// the key is cheap to write and to hash.
const UNI_TRM_MEMO_AFTER: u32 = 100_000;

/// The hash of the keys of `uni_trm_memo`: multiply and rotate over
/// words of 8 bytes (the keys are compared whole, so a weak hash costs
/// only time)
#[derive(Default, Clone, Copy)]
struct KeyHash(u64);

impl std::hash::BuildHasher for KeyHash {
    type Hasher = KeyHash;
    fn build_hasher(&self) -> KeyHash {
        KeyHash(0)
    }
}

impl std::hash::Hasher for KeyHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        let (words, rest) = b.as_chunks::<8>();
        for w in words {
            let w = u64::from_le_bytes(*w);
            self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        for &x in rest {
            self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

/// The term written for the key of `uni_trm_memo`: different terms give
/// different bytes (every part has its tag, and lists their length).
/// The rare terms with types or formulas inside go as their Debug text.
fn key_trm(t: &Trm, key: &mut Vec<u8>) {
    key.push(t.sort);
    key.extend_from_slice(&t.patt_nr.to_le_bytes());
    match &t.kind {
        TrmKind::Var { nr } => {
            key.push(0);
            key.extend_from_slice(&nr.to_le_bytes());
        }
        TrmKind::Func { nr, args } => {
            key.push(1);
            key.extend_from_slice(&nr.to_le_bytes());
            key.extend_from_slice(&(args.len() as u32).to_le_bytes());
            for a in args {
                key_trm(a, key);
            }
        }
        TrmKind::PrivFunc { nr, args, exp } => {
            key.push(2);
            key.extend_from_slice(&nr.to_le_bytes());
            key.extend_from_slice(&(args.len() as u32).to_le_bytes());
            for a in args {
                key_trm(a, key);
            }
            key_trm(exp, key);
        }
        TrmKind::Uniq => key.push(3),
        TrmKind::EqConst(c) => {
            key.push(4);
            key.extend_from_slice(&c.var_nr.get().to_le_bytes());
            key.extend_from_slice(&c.trm_info.get().to_le_bytes());
        }
        TrmKind::Fraenkel { .. } | TrmKind::Qua { .. } | TrmKind::Choice { .. } => {
            let d = format!("{:?}", t.kind);
            key.push(5);
            key.extend_from_slice(&(d.len() as u32).to_le_bytes());
            key.extend_from_slice(d.as_bytes());
        }
    }
}

impl<'a> Uni<'a> {
    fn new(k: &'a Kernel) -> Uni<'a> {
        Uni {
            tabs: &k.tabs,
            eq: &k.eq,
            ut: &k.uni,
            free_var_type: &k.pre.free_var_type,
            free_var_unifs: Vec::new(),
            unif_base: 0,
            bound_var_nbr: k.bound_var_nbr,
            lat_ovfl: k.pre.lat_ovfl,
            bound_var_writes: Vec::new(),
            flex_vars: Vec::new(),
            uni_trm_calls: 0,
            uni_trm_memo: HashMap::default(),
            key_buf: Vec::new(),
        }
    }

    fn ecn(&self) -> usize {
        self.eq.eq_class_nbr as usize
    }

    /// EqClassVal[k]
    fn val(&self, k: usize) -> &'a ValRec {
        self.ut.eq_class_val[k]
            .as_ref()
            .expect("EqClassVal: not set by InitUnifier")
    }

    /// EqClassType[k]
    fn types(&self, k: usize) -> &'a [Typ] {
        self.ut.eq_class_type[k]
            .as_ref()
            .expect("EqClassType: not set by InitUnifier")
    }

    /// EqClassSuperCluster[k]
    fn sc(&self, k: usize) -> &'a AttrCollection {
        let eq: &'a EqState = self.eq;
        eq.sc(self.ut.eq_class_sc[k].expect("EqClassSuperCluster: not set by InitUnifier"))
    }

    /// ETrm[k]
    fn e_trm(&self, k: usize) -> &'a Trm {
        &self.ut.e_trm[k]
    }

    /// EqList[e][k]: the member terms
    fn eq_list(&self, e: usize, k: usize) -> impl Iterator<Item = &'a Trm> + 'a {
        let eq: &'a EqState = self.eq;
        self.ut.eq_list[e][k].iter().map(move |&o| &eq.occs[o].trm)
    }

    /// GetAttr(gBuiltIn[r], nil) of EqClassSuperCluster[k]: its fNeg
    fn sc_attr_neg(&self, k: usize, r: usize) -> Option<u8> {
        get_attr(self.tabs, self.sc(k), self.tabs.rq(r), &[]).map(|a| a.neg)
    }

    // -----------------------------------------------------------------
    // The equality of terms by the classes

    /// EqTLClasss
    fn eq_tl_classs(&self, l1: &[Trm], l2: &[Trm]) -> bool {
        for (a, b) in l1.iter().zip(l2) {
            if !self.eq_trms_class(a, b) {
                return false;
            }
        }
        l1.len() == l2.len()
    }

    /// EqClassRadices
    fn eq_class_radices(&self, t1: &Typ, t2: &Typ) -> bool {
        if t1.sort != t2.sort {
            return false;
        }
        match t1.sort {
            IK_TYP_MODE => {
                let (n1, a1) = self.tabs.adjust_typ(t1);
                let (n2, a2) = self.tabs.adjust_typ(t2);
                n1 == n2 && self.eq_tl_classs(a1, a2)
            }
            IK_TYP_STRUCT => t1.mod_nr == t2.mod_nr && self.eq_tl_classs(&t1.args, &t2.args),
            _ => false,
        }
    }

    /// EqClassAttrs
    fn eq_class_attrs(&self, a1: &Attr, a2: &Attr) -> bool {
        let (n1, l1) = self.tabs.adjust_attr(a1);
        let (n2, l2) = self.tabs.adjust_attr(a2);
        n1 == n2 && a1.neg == a2.neg && self.eq_tl_classs(l1, l2)
    }

    /// EqClassTyps
    fn eq_class_typs(&self, t1: &Typ, t2: &Typ) -> bool {
        equal_clusters(t1, t2, |a, b| self.eq_class_attrs(a, b)) && self.eq_class_radices(t1, t2)
    }

    /// EqFrmsClass
    fn eq_frms_class(&self, f1: &Frm, f2: &Frm) -> bool {
        if f1.sort != f2.sort {
            return false;
        }
        let tabs = self.tabs;
        match f1.sort {
            IK_FRM_NEG => self.eq_frms_class(f1.neg_arg(), f2.neg_arg()),
            IK_FRM_CONJ => {
                let (c1, c2) = (conjuncts(f1), conjuncts(f2));
                c1.len() == c2.len() && c1.iter().zip(c2).all(|(a, b)| self.eq_frms_class(a, b))
            }
            IK_FRM_PRED => {
                let (n1, a1) = tabs.adjust_frm(f1);
                let (n2, a2) = tabs.adjust_frm(f2);
                if n1 != n2 {
                    return false;
                }
                if self.eq_tl_classs(a1, a2) {
                    return true;
                }
                if symmetric(tabs, f1) {
                    self.eq_tl_classs(&switched_adjusted(tabs, f1), a2)
                } else if symmetric(tabs, f2) {
                    self.eq_tl_classs(a1, &switched_adjusted(tabs, f2))
                } else {
                    false
                }
            }
            IK_FRM_UNIV => {
                let (q1, s1) = univ_parts(f1);
                let (q2, s2) = univ_parts(f2);
                self.eq_class_typs(q1, q2) && self.eq_frms_class(s1, s2)
            }
            IK_FRM_QUAL => {
                let (t1, y1) = qual_parts(f1);
                let (t2, y2) = qual_parts(f2);
                self.eq_trms_class(t1, t2) && self.eq_class_typs(y1, y2)
            }
            IK_FRM_ATTR => {
                let (n1, a1) = tabs.adjust_attr_frm(f1);
                let (n2, a2) = tabs.adjust_attr_frm(f2);
                n1 == n2 && self.eq_tl_classs(a1, a2)
            }
            IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
                f1.pred().0 == f2.pred().0 && self.eq_tl_classs(f1.pred().1, f2.pred().1)
            }
            IK_FRM_VERUM => true,
            _ => false,
        }
    }

    /// The loop of EqClassNr over EqList[e] for a term with the classes
    /// `lta` of its arguments (Aggreg, SchFunc, Selector): the first
    /// member with the functor and these argument classes
    fn find_class_by_args(&self, e: usize, nr: i32, lta: &[i32]) -> i32 {
        for j in 1..=self.ecn() {
            'item: for it in self.eq_list(e, j) {
                let (inr, iargs) = it.func();
                if inr != nr {
                    continue;
                }
                for (i, a) in iargs.iter().enumerate() {
                    if a.var_nr() != *lta.get(i).expect("EqClassNr: LTA read past the arguments") {
                        continue 'item;
                    }
                }
                return j as i32;
            }
        }
        0
    }

    /// EqClassNr: the class of a term (0: none)
    fn eq_class_nr(&self, t: &Trm) -> i32 {
        match t.sort {
            IK_TRM_EQ_CONST => t.var_nr(),
            IK_TRM_NUMERAL => {
                for i in 1..=self.ecn() {
                    let v = self.val(i);
                    if v.determined && is_eq_with_int(&v.numeric_value, t.var_nr()) {
                        return i as i32;
                    }
                }
                0
            }
            IK_TRM_INF_CONST => nat_func_value(&self.ut.d_const_eq_class, t.var_nr()).unwrap_or(0),
            IK_TRM_FUNCTOR | IK_TRM_AGGREG | IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC
            | IK_TRM_SELECTOR => {
                let (nr, args) = t.func();
                let mut lta = Vec::with_capacity(args.len());
                for a in args {
                    let n = self.eq_class_nr(a);
                    if n == 0 {
                        return 0;
                    }
                    lta.push(n);
                }
                match t.sort {
                    IK_TRM_FUNCTOR => {
                        for j in 1..=self.ecn() {
                            'item: for it in self.eq_list(EXP_FUNCTOR, j) {
                                let (inr, iargs) = it.func();
                                let (mut i, l): (usize, &[Trm]);
                                if nr != inr {
                                    let (n1, args1) = self.tabs.adjust_trm(t);
                                    let (n2, args2) = self.tabs.adjust_trm(it);
                                    if n1 != n2 {
                                        continue;
                                    }
                                    i = args.len() - args1.len();
                                    l = args2;
                                } else {
                                    i = 0;
                                    l = iargs;
                                }
                                for a in l {
                                    if a.var_nr()
                                        != *lta
                                            .get(i)
                                            .expect("EqClassNr: LTA read past the arguments")
                                    {
                                        continue 'item;
                                    }
                                    i += 1;
                                }
                                return j as i32;
                            }
                        }
                        0
                    }
                    IK_TRM_AGGREG => self.find_class_by_args(EXP_AGGREG, nr, &lta),
                    IK_TRM_SCH_FUNC => self.find_class_by_args(EXP_SCH_FUNC, nr, &lta),
                    IK_TRM_SELECTOR => self.find_class_by_args(EXP_SELECTOR, nr, &lta),
                    // PASCAL-ERROR 3 (PASCAL_ERRORS.md): ikTrmPrivFunc. In
                    // Pascal a mismatch jumps into the loop of the SchFunc
                    // case (`goto 3` instead of `goto 5`)
                    _ => self.find_class_by_args(EXP_PRIV_FUNC, nr, &lta),
                }
            }
            IK_TRM_FRAENKEL => self.find_class_eq(EXP_FRAENKEL, t),
            IK_TRM_CHOICE => self.find_class_eq(EXP_CHOICE, t),
            IK_TRM_BOUND | IK_TRM_LOCUS => 0,
            s => panic!("RunTimeError 2033: EqClassNr of sort {s}"),
        }
    }

    /// The Fraenkel and Choice cases of EqClassNr
    fn find_class_eq(&self, e: usize, t: &Trm) -> i32 {
        for j in 1..=self.ecn() {
            for it in self.eq_list(e, j) {
                if self.eq_trms_class(t, it) {
                    return j as i32;
                }
            }
        }
        0
    }

    /// EqTrmsClass
    fn eq_trms_class(&self, t1: &Trm, t2: &Trm) -> bool {
        if t2.sort == t1.sort {
            match t2.sort {
                IK_TRM_BOUND | IK_TRM_EQ_CONST => t1.var_nr() == t2.var_nr(),
                IK_TRM_FUNCTOR => {
                    let (n1, a1) = self.tabs.adjust_trm(t1);
                    let (n2, a2) = self.tabs.adjust_trm(t2);
                    n1 == n2 && self.eq_tl_classs(a1, a2)
                }
                IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_AGGREG | IK_TRM_SELECTOR => {
                    t1.func().0 == t2.func().0 && self.eq_tl_classs(t1.func().1, t2.func().1)
                }
                IK_TRM_FRAENKEL => {
                    let (l1, s1, c1) = fraenkel_parts(t1);
                    let (l2, s2, c2) = fraenkel_parts(t2);
                    if l1.len() != l2.len() {
                        return false;
                    }
                    for (a, b) in l1.iter().zip(l2) {
                        if !self.eq_class_typs(a, b) {
                            return false;
                        }
                    }
                    self.eq_trms_class(s1, s2) && self.eq_frms_class(c1, c2)
                }
                IK_TRM_CHOICE => self.eq_class_typs(choice_typ(t1), choice_typ(t2)),
                _ => false,
            }
        } else if t2.sort == IK_TRM_EQ_CONST {
            self.eq_class_nr(t1) == t2.var_nr()
        } else {
            false
        }
    }

    // -----------------------------------------------------------------
    // The UNI* constructors: the substitutions of the free variables
    // that make two expressions equal (by the classes)

    /// UNITrmList
    fn uni_trm_list(&mut self, l1: &[Trm], l2: &[Trm]) -> PreInst {
        if l1.is_empty() {
            return if l2.is_empty() {
                PreInst::init_top()
            } else {
                PreInst::init_bottom()
            };
        }
        let mut res = self.uni_trm(&l1[0], l2.first().expect("UNITrmList: nil dereference"));
        if res.overflow {
            return res;
        }
        let mut k = 1;
        while k < l1.len() && k < l2.len() {
            let l = self.uni_trm(&l1[k], &l2[k]);
            if l.overflow {
                res.done_count0();
                res.overflow = true;
                return res;
            }
            res.join_with(l, &mut self.lat_ovfl);
            if res.count() == 0 {
                return res;
            }
            k += 1;
        }
        if l1.len() != l2.len() {
            res.done_count0();
        }
        res
    }

    /// UNIRadices
    fn uni_radices(&mut self, t1: &Typ, t2: &Typ) -> PreInst {
        if t1.sort != t2.sort {
            return PreInst::init_bottom();
        }
        let tabs = self.tabs;
        let ((n1, a1), (n2, a2)) = match t1.sort {
            IK_TYP_MODE => (tabs.adjust_typ(t1), tabs.adjust_typ(t2)),
            IK_TYP_STRUCT => ((t1.mod_nr, &t1.args[..]), (t2.mod_nr, &t2.args[..])),
            s => panic!("RunTimeError 2029: UNIRadices of sort {s}"),
        };
        if n1 == n2 {
            self.uni_trm_list(a1, a2)
        } else {
            PreInst::init_bottom()
        }
    }

    /// UNIAttr (`same_neg`) and UNIAttr1 (the negations differ)
    fn uni_attr(&mut self, a1: &Attr, a2: &Attr, same_neg: bool) -> PreInst {
        let (n1, l1) = self.tabs.adjust_attr(a1);
        let (n2, l2) = self.tabs.adjust_attr(a2);
        if n1 == n2 && (a1.neg == a2.neg) == same_neg {
            self.uni_trm_list(l1, l2)
        } else {
            PreInst::init_bottom()
        }
    }

    /// UNIInclClusters
    fn uni_incl_clusters(
        &mut self,
        c1: &AttrCollection,
        c2: &AttrCollection,
        arg_ord: bool,
    ) -> PreInst {
        let res = PreInst::init_bottom();
        let tabs = self.tabs;
        let mut l = PreInst::init_top();
        let mut j = 0;
        for a in &c1.items {
            let nr = tabs.adjusted_attr_nr(a);
            while j < c2.items.len() && tabs.adjusted_attr_nr(&c2.items[j]) < nr {
                j += 1;
            }
            if j == c2.items.len() {
                return res;
            }
            let mut l1 = PreInst::init_bottom();
            let mut k = j;
            loop {
                let l2 = if arg_ord {
                    self.uni_attr(a, &c2.items[k], true)
                } else {
                    self.uni_attr(&c2.items[k], a, true)
                };
                l1.union_with(l2, &mut self.lat_ovfl);
                k += 1;
                if k >= c2.items.len() || tabs.adjusted_attr_nr(&c2.items[k]) > nr {
                    break;
                }
            }
            l.join_with(l1, &mut self.lat_ovfl);
            if l.count() == 0 {
                return res;
            }
        }
        let mut res = res;
        res.union_with(l, &mut self.lat_ovfl);
        res
    }

    /// UNIEqClassTyps
    fn uni_eq_class_typs(&mut self, eq_nr: usize, t: &Typ) -> PreInst {
        let mut res = PreInst::init_bottom();
        for x in self.types(eq_nr) {
            let l = self.uni_radices(t, x);
            res.union_with(l, &mut self.lat_ovfl);
        }
        let sc = self.sc(eq_nr);
        let l = self.uni_incl_clusters(&t.lower, sc, true);
        res.join_with(l, &mut self.lat_ovfl);
        res
    }

    /// UNIFunc
    fn uni_func(&mut self, t1: &Trm, t2: &Trm) -> PreInst {
        if t2.sort != IK_TRM_FUNCTOR {
            return PreInst::init_bottom();
        }
        if t2.func().0 == t1.func().0 {
            self.uni_trm_list(t1.func().1, t2.func().1)
        } else {
            let (n1, a1) = self.tabs.adjust_trm(t1);
            let (n2, a2) = self.tabs.adjust_trm(t2);
            if n1 == n2 {
                self.uni_trm_list(a1, a2)
            } else {
                PreInst::init_bottom()
            }
        }
    }

    /// UNIFrm
    fn uni_frm(&mut self, f1: &Frm, f2: &Frm) -> PreInst {
        let mut res = PreInst::init_bottom();
        if f1.sort != f2.sort {
            return res;
        }
        let tabs = self.tabs;
        match f1.sort {
            IK_FRM_VERUM => res = PreInst::init_top(),
            IK_FRM_NEG => res = self.uni_frm(f1.neg_arg(), f2.neg_arg()),
            IK_FRM_CONJ => {
                let (c1, c2) = (conjuncts(f1), conjuncts(f2));
                if c1.len() == c2.len() {
                    res = PreInst::init_top();
                    for (a, b) in c1.iter().zip(c2) {
                        let l = self.uni_frm(a, b);
                        res.join_with(l, &mut self.lat_ovfl);
                        if res.count() == 0 {
                            return res;
                        }
                    }
                }
            }
            IK_FRM_PRED => {
                let (n1, a1) = tabs.adjust_frm(f1);
                let (n2, a2) = tabs.adjust_frm(f2);
                if n1 == n2 {
                    res = self.uni_trm_list(a1, a2);
                    if symmetric(tabs, f1) {
                        let l1 = switched_adjusted(tabs, f1);
                        let l = self.uni_trm_list(&l1, a2);
                        res.union_with(l, &mut self.lat_ovfl);
                    } else if symmetric(tabs, f2) {
                        let l1 = switched_adjusted(tabs, f2);
                        let l = self.uni_trm_list(a1, &l1);
                        res.union_with(l, &mut self.lat_ovfl);
                    }
                }
            }
            IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
                if f1.pred().0 == f2.pred().0 {
                    res = self.uni_trm_list(f1.pred().1, f2.pred().1);
                }
            }
            IK_FRM_ATTR => {
                let (n1, a1) = tabs.adjust_attr_frm(f1);
                let (n2, a2) = tabs.adjust_attr_frm(f2);
                if n1 == n2 {
                    res = self.uni_trm_list(a1, a2);
                }
            }
            IK_FRM_UNIV => {
                let (q1, s1) = univ_parts(f1);
                let (q2, s2) = univ_parts(f2);
                res = self.uni_typ(q1, q2);
                if res.count() != 0 {
                    self.bound_var_nbr += 1;
                    self.bound_var_writes
                        .push((self.bound_var_nbr as usize, q2.clone()));
                    let l = self.uni_frm(s1, s2);
                    res.join_with(l, &mut self.lat_ovfl);
                    self.bound_var_nbr -= 1;
                }
            }
            IK_FRM_QUAL => {
                let (t1, y1) = qual_parts(f1);
                let (t2, y2) = qual_parts(f2);
                res = self.uni_trm(t1, t2);
                if res.count() != 0 {
                    let l = self.uni_typ(y1, y2);
                    res.join_with(l, &mut self.lat_ovfl);
                }
            }
            IK_FRM_FLEX_CONJ => {
                let (l1, r1) = flex_parts(f1);
                let (l2, r2) = flex_parts(f2);
                res = self.uni_frm(l1, l2);
                if res.count() != 0 {
                    let l = self.uni_frm(r1, r2);
                    res.join_with(l, &mut self.lat_ovfl);
                }
                // PASCAL-ERROR 5 (PASCAL_ERRORS.md): Pascal compares only
                // the first and the last formula
                if res.count() != 0 {
                    let l = self.uni_flex_expansion(f1, f2);
                    res.join_with(l, &mut self.lat_ovfl);
                }
            }
            s => panic!("RunTimeError 2034: UNIFrm of sort {s}"),
        }
        res
    }

    /// The substitutions that make the expansions of two flex-conjunctions
    /// equivalent (PASCAL-ERROR 5): `F1(i) for i = L1..R1` and
    /// `F2(j) for j = L2..R2`. See `uni_shifted` for the variables.
    fn uni_flex_expansion(&mut self, f1: &Frm, f2: &Frm) -> PreInst {
        let (Some((l1, r1, b1)), Some((l2, r2, b2))) =
            (flex_expansion_parts(f1), flex_expansion_parts(f2))
        else {
            return PreInst::init_bottom();
        };
        if b1.len() != b2.len() {
            return PreInst::init_bottom();
        }
        self.bound_var_nbr += 1;
        let v1 = self.bound_var_nbr;
        let v2 = v1 - self.unif_base;
        let mut res = PreInst::init_top();
        if !b1.iter().any(|f| self.compares_bound(f, v1)) {
            // Nothing below ties the two variables together
            res = self.uni_trm(l1, l2);
            let l = self.uni_trm(r1, r2);
            res.join_with(l, &mut self.lat_ovfl);
        }
        self.flex_vars.push(FlexVars {
            v1,
            v2,
            l1: l1.clone(),
            r1: r1.clone(),
            l2: l2.clone(),
            r2: r2.clone(),
        });
        for (a, b) in b1.iter().zip(b2) {
            if res.count() == 0 {
                break;
            }
            let l = self.uni_frm(a, b);
            res.join_with(l, &mut self.lat_ovfl);
        }
        self.flex_vars.pop();
        self.bound_var_nbr -= 1;
        if res.count() == 0 {
            res = self.uni_flex_instances((l1, r1, b1, v1), (l2, r2, b2, v2));
        }
        res
    }

    /// The same for expansions with numbers as limits, one instance after
    /// the other, so that what is known about the classes of the instances
    /// is used (ExpandFlex makes these instances too, also at most 101)
    fn uni_flex_instances(
        &mut self,
        (l1, r1, b1, v1): (&Trm, &Trm, &[Frm], i32),
        (l2, r2, b2, v2): (&Trm, &Trm, &[Frm], i32),
    ) -> PreInst {
        let none = PreInst::init_bottom();
        let (Some(l1), Some(r1), Some(l2), Some(r2)) = (
            self.natural_value(l1),
            self.natural_value(r1),
            self.natural_value(l2),
            self.natural_value(r2),
        ) else {
            return none;
        };
        let n = r1 - l1;
        if !(0..=100).contains(&n) || r2 - l2 != n {
            return none;
        }
        let mut res = PreInst::init_top();
        for k in 0..=n {
            // without a class of the number nothing is known about it
            let (Some(c1), Some(c2)) = (self.class_of_number(l1 + k), self.class_of_number(l2 + k))
            else {
                return none;
            };
            let (t1, t2) = (self.e_trm(c1), self.e_trm(c2));
            for (a, b) in b1.iter().zip(b2) {
                let (a, b) = (flex_instance(a, v1, t1), flex_instance(b, v2, t2));
                let l = self.uni_frm(&a, &b);
                res.join_with(l, &mut self.lat_ovfl);
                if res.count() == 0 {
                    return res;
                }
            }
        }
        res
    }

    /// The value of a term whose class is that of a natural number
    fn natural_value(&self, t: &Trm) -> Option<i32> {
        if t.sort != IK_TRM_EQ_CONST {
            return None;
        }
        let v = self.val(t.var_nr() as usize);
        if !v.determined || !is_integer_number(&v.numeric_value) {
            return None;
        }
        let n: i32 = v.numeric_value.re.num.parse().ok()?;
        (0..i32::MAX - 200).contains(&n).then_some(n)
    }

    fn class_of_number(&self, n: i32) -> Option<usize> {
        (1..=self.ecn()).find(|&k| {
            let v = self.val(k);
            v.determined && is_eq_with_int(&v.numeric_value, n)
        })
    }

    /// Whether UNIFrm of `f` certainly compares an occurrence of the bound
    /// variable `nr` (not only one in a superfluous argument, which is
    /// skipped); false when in doubt
    fn compares_bound(&self, f: &Frm, nr: i32) -> bool {
        match f.sort {
            IK_FRM_NEG => self.compares_bound(f.neg_arg(), nr),
            IK_FRM_CONJ => conjuncts(f).iter().any(|c| self.compares_bound(c, nr)),
            IK_FRM_UNIV => self.compares_bound(univ_parts(f).1, nr),
            IK_FRM_PRED => self.trms_compare_bound(self.tabs.adjust_frm(f).1, nr),
            IK_FRM_ATTR => self.trms_compare_bound(self.tabs.adjust_attr_frm(f).1, nr),
            IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => self.trms_compare_bound(f.pred().1, nr),
            IK_FRM_QUAL => self.trms_compare_bound(std::slice::from_ref(qual_parts(f).0), nr),
            _ => false,
        }
    }

    fn trms_compare_bound(&self, l: &[Trm], nr: i32) -> bool {
        l.iter().any(|t| match t.sort {
            IK_TRM_BOUND => t.var_nr() == nr,
            IK_TRM_FUNCTOR => self.trms_compare_bound(self.tabs.adjust_trm(t).1, nr),
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR => {
                self.trms_compare_bound(t.func().1, nr)
            }
            _ => false,
        })
    }

    /// UNITrm of terms inside expansions, at least one of them with the
    /// variable of an expansion: by their structure only (such a term has
    /// no class), or by `uni_shifted`
    fn uni_trm_in_expansion(&mut self, t1: &Trm, t2: &Trm) -> PreInst {
        let mut res = PreInst::init_bottom();
        for k in (0..self.flex_vars.len()).rev() {
            let l = self.uni_shifted(k, t1, t2);
            res.union_with(l, &mut self.lat_ovfl);
        }
        if t1.sort != t2.sort {
            return res;
        }
        let l = match t1.sort {
            IK_TRM_FUNCTOR => self.uni_func(t1, t2),
            IK_TRM_AGGREG | IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR
                if t1.func().0 == t2.func().0 =>
            {
                self.uni_trm_list(t1.func().1, t2.func().1)
            }
            IK_TRM_FRAENKEL => self.uni_fraenkel_trm(t1, t2),
            IK_TRM_CHOICE => self.uni_typ(choice_typ(t1), choice_typ(t2)),
            // a variable of an expansion: only by `uni_shifted`
            _ => return res,
        };
        res.union_with(l, &mut self.lat_ovfl);
        res
    }

    /// The terms `i + a` and `j + b` of two expansions, i = L1..R1 and
    /// j = L2..R2, are equal for the corresponding i and j (the first for
    /// the first, and so on) when L1 + a = L2 + b and R1 + a = R2 + b;
    /// then the intervals have the same length too.
    fn uni_shifted(&mut self, k: usize, t1: &Trm, t2: &Trm) -> PreInst {
        let x = &self.flex_vars[k];
        // the limits are put at the place of the variable: bound variables
        // of their own would need other numbers at another depth
        if self.bound_var_nbr != x.v1 && [&x.l1, &x.r1, &x.l2, &x.r2].into_iter().any(has_binder) {
            return PreInst::init_bottom();
        }
        let tabs = self.tabs;
        let (Some(a1), Some(b1), Some(a2), Some(b2)) = (
            shifted(tabs, t1, x.v1, &x.l1),
            shifted(tabs, t1, x.v1, &x.r1),
            shifted(tabs, t2, x.v2, &x.l2),
            shifted(tabs, t2, x.v2, &x.r2),
        ) else {
            return PreInst::init_bottom();
        };
        // the limits may contain the variable of an outer expansion, so all
        // of `flex_vars` stays in force
        let mut res = self.uni_trm(&a1, &a2);
        if res.count() != 0 {
            let l = self.uni_trm(&b1, &b2);
            res.join_with(l, &mut self.lat_ovfl);
        }
        res
    }

    /// UniEqClassAndFreeVar(fEq, fVarNr): the substitutions of the free
    /// variable by the class (its type unified with the class's types and
    /// attributes), cached in FreeVarUnifs (Status Generator)
    fn uni_eq_class_and_free_var(&mut self, eq: i32, var_nr: i32) -> PreInst {
        let key = var_nr * MAX_TRM_NBR + eq;
        let (found, place) = sorted_search(&self.free_var_unifs, |(k, _)| compare_int(*k, key));
        if found {
            return self.free_var_unifs[place].1.clone();
        }
        let ft: &'a Typ = &self.free_var_type[(var_nr - 1) as usize];
        let mut res = self.uni_eq_class_typs(eq as usize, ft);
        if res.count() != 0 {
            if res.is_top() {
                res = PreInst::init_single(vec![(var_nr - 1, eq)]);
            } else {
                for e in res.items.iter_mut() {
                    nat_func_assign(e, var_nr - 1, eq);
                }
            }
        }
        res.status = LatStatus::Generator;
        // AtInsert at the place found before the recursive calls
        assert!(
            place <= self.free_var_unifs.len(),
            "FreeVarUnifs.AtInsert: index error"
        );
        self.free_var_unifs.insert(place, (key, res.clone()));
        res
    }

    /// UNIFraenkelTrm
    fn uni_fraenkel_trm(&mut self, t1: &Trm, t2: &Trm) -> PreInst {
        assert!(t2.sort == IK_TRM_FRAENKEL, "MizAssert 2599");
        let (la1, s1, c1) = fraenkel_parts(t1);
        let (la2, s2, c2) = fraenkel_parts(t2);
        let mut res = PreInst::init_bottom();
        if la1.len() == la2.len() {
            let saved = self.bound_var_nbr;
            res = PreInst::init_top();
            for (a, b) in la1.iter().zip(la2) {
                self.bound_var_nbr += 1;
                let l = self.uni_typ(a, b);
                res.join_with(l, &mut self.lat_ovfl);
            }
            if res.count() != 0 {
                let l = self.uni_trm(s1, s2);
                res.join_with(l, &mut self.lat_ovfl);
            }
            if res.count() != 0 {
                let l = self.uni_frm(c1, c2);
                res.join_with(l, &mut self.lat_ovfl);
            }
            self.bound_var_nbr = saved;
        }
        res
    }

    /// The loops of UNITrm over the members of the class of `t2` of the
    /// kind `e` with the functor of `t1`
    fn uni_func_members(&mut self, res: &mut PreInst, e: usize, t1: &Trm, t2: &Trm) {
        let cls = self.eq_class_nr(t2) as usize;
        let (nr, args) = t1.func();
        for it in self.eq_list(e, cls) {
            if it.func().0 == nr {
                let l = self.uni_trm_list(args, it.func().1);
                res.union_with(l, &mut self.lat_ovfl);
            }
        }
    }

    /// UNITrm(FTrm1, FTrm2): FTrm1 with free variables, FTrm2 a term of
    /// the classes
    fn uni_trm(&mut self, t1: &Trm, t2: &Trm) -> PreInst {
        if !self.flex_vars.is_empty() {
            if self
                .flex_vars
                .iter()
                .any(|x| has_bound(t1, x.v1) || has_bound(t2, x.v2))
            {
                return self.uni_trm_in_expansion(t1, t2);
            }
            // The members of the classes have their own numbering of bound
            // variables: the variables of the expansions are hidden
            let saved = std::mem::take(&mut self.flex_vars);
            let res = self.uni_trm(t1, t2);
            self.flex_vars = saved;
            return res;
        }
        if self.uni_trm_calls < UNI_TRM_MEMO_AFTER {
            self.uni_trm_calls += 1;
            return self.uni_trm_classes(t1, t2);
        }
        // The result depends on the terms and on these three values only:
        // the classes do not change during a unification and FreeVarUnifs
        // is a cache. A call that writes BoundVar is not remembered.
        // A term without arguments is compared at once
        if matches!(
            t1.kind,
            TrmKind::Var { .. } | TrmKind::EqConst(_) | TrmKind::Uniq
        ) {
            return self.uni_trm_classes(t1, t2);
        }
        let mut key = std::mem::take(&mut self.key_buf);
        key.clear();
        key.extend_from_slice(&self.unif_base.to_le_bytes());
        key.extend_from_slice(&self.bound_var_nbr.to_le_bytes());
        key.push(self.lat_ovfl as u8);
        key_trm(t1, &mut key);
        key_trm(t2, &mut key);
        if let Some((res, ovfl)) = self.uni_trm_memo.get(&key) {
            self.lat_ovfl = *ovfl;
            let res = res.clone();
            self.key_buf = key;
            return res;
        }
        let writes = self.bound_var_writes.len();
        let res = self.uni_trm_classes(t1, t2);
        if self.bound_var_writes.len() == writes {
            self.uni_trm_memo.insert(key, (res.clone(), self.lat_ovfl));
        }
        res
    }

    /// UNITrm outside expansions
    fn uni_trm_classes(&mut self, t1: &Trm, t2: &Trm) -> PreInst {
        let mut res = PreInst::init_bottom();
        match t1.sort {
            IK_TRM_FREE_VAR => {
                let l_eq = self.eq_class_nr(t2);
                if l_eq > 0 {
                    res = self.uni_eq_class_and_free_var(l_eq, t1.var_nr());
                }
            }
            IK_TRM_BOUND => {
                if t2.sort == IK_TRM_BOUND && t1.var_nr() - self.unif_base == t2.var_nr() {
                    res = PreInst::init_top();
                }
            }
            IK_TRM_AGGREG | IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR => {
                if t2.sort == t1.sort && t2.func().0 == t1.func().0 {
                    res = self.uni_trm_list(t1.func().1, t2.func().1);
                }
                let e = match t1.sort {
                    IK_TRM_AGGREG => EXP_AGGREG,
                    IK_TRM_SCH_FUNC => EXP_SCH_FUNC,
                    IK_TRM_PRIV_FUNC => EXP_PRIV_FUNC,
                    _ => EXP_SELECTOR,
                };
                self.uni_func_members(&mut res, e, t1, t2);
            }
            IK_TRM_FUNCTOR => {
                res = self.uni_func(t1, t2);
                let cls = self.eq_class_nr(t2) as usize;
                for it in self.eq_list(EXP_FUNCTOR, cls) {
                    let l = self.uni_func(t1, it);
                    res.union_with(l, &mut self.lat_ovfl);
                }
            }
            IK_TRM_FRAENKEL => {
                if t2.sort == IK_TRM_FRAENKEL {
                    res = self.uni_fraenkel_trm(t1, t2);
                }
                let cls = self.eq_class_nr(t2) as usize;
                for it in self.eq_list(EXP_FRAENKEL, cls) {
                    let saved = self.unif_base;
                    self.unif_base = self.bound_var_nbr;
                    let l = self.uni_fraenkel_trm(t1, it);
                    res.union_with(l, &mut self.lat_ovfl);
                    self.unif_base = saved;
                }
            }
            IK_TRM_CHOICE => {
                if t2.sort == IK_TRM_CHOICE {
                    res = self.uni_typ(choice_typ(t1), choice_typ(t2));
                }
                let cls = self.eq_class_nr(t2) as usize;
                for it in self.eq_list(EXP_CHOICE, cls) {
                    let l = self.uni_typ(choice_typ(t1), choice_typ(it));
                    res.union_with(l, &mut self.lat_ovfl);
                }
            }
            IK_TRM_EQ_CONST => {
                if t1.var_nr() == self.eq_class_nr(t2) {
                    res = PreInst::init_top();
                }
            }
            IK_TRM_NUMERAL | IK_TRM_CONSTANT | IK_TRM_INF_CONST => {
                if self.eq_class_nr(t1) == self.eq_class_nr(t2) {
                    res = PreInst::init_top();
                }
            }
            s => panic!("RunTimeError 2035: UNITrm of sort {s}"),
        }
        res
    }

    /// UNITyp
    fn uni_typ(&mut self, t1: &Typ, t2: &Typ) -> PreInst {
        let mut res = PreInst::init_bottom();
        if t1.sort == t2.sort {
            let mut l = self.uni_incl_clusters(&t1.lower, &t2.upper, true);
            if l.count() != 0 {
                let l1 = self.uni_incl_clusters(&t2.lower, &t1.upper, false);
                l.join_with(l1, &mut self.lat_ovfl);
                if l.count() != 0 {
                    let l1 = self.uni_radices(t1, t2);
                    l.join_with(l1, &mut self.lat_ovfl);
                    res.union_with(l, &mut self.lat_ovfl);
                }
            }
        }
        res
    }

    /// UniAttrFrm(fFrm, fSign): the attributes of the subject's class
    /// with the attribute's number and the sign
    fn uni_attr_frm(&mut self, f: &Frm, sign: bool) -> PreInst {
        let mut res = PreInst::init_bottom();
        let (nr, args) = f.pred();
        let left = last_arg(args);
        assert!(left.sort == IK_TRM_EQ_CONST, "MizAssert 2551");
        let attr_args = copy_term_list1(args);
        let sc = self.sc(left.var_nr() as usize);
        for a in &sc.items {
            if a.nr == nr && a.neg == sign as u8 {
                let l = self.uni_trm_list(&attr_args, &a.args);
                res.union_with(l, &mut self.lat_ovfl);
            }
        }
        res
    }

    /// UnifyReflexive(fFrm) (on Self): the substitutions making the two
    /// arguments of the reflexive or irreflexive predicate one class
    fn unify_reflexive(&mut self, res: &mut PreInst, f: &Frm) {
        let (nr, args) = f.pred();
        let c = self.tabs.at(ConstructorsKind::Predicate, nr);
        let (left, right) = crate::checker::get_args2(c.first_arg, c.second_arg, args);
        for k in 1..=self.ecn() {
            let mut l = self.uni_trm(&left, self.e_trm(k));
            if l.count() != 0 {
                let l1 = self.uni_trm(&right, self.e_trm(k));
                l.join_with(l1, &mut self.lat_ovfl);
                res.union_with(l, &mut self.lat_ovfl);
            }
        }
    }

    // -----------------------------------------------------------------
    // The Unify* constructors (CollectComplementaryLiterals): both
    // expressions with free variables, unified through the classes

    /// UnifyTrmsWithConsts
    fn unify_trms_with_consts(&mut self, left: &Trm, right: &Trm) -> PreInst {
        let mut res = PreInst::init_bottom();
        for k in 1..=self.ecn() {
            let mut l = self.uni_trm(left, self.e_trm(k));
            if l.overflow {
                return res;
            }
            if l.count() != 0 {
                let l1 = self.uni_trm(right, self.e_trm(k));
                if l1.overflow {
                    res.done_count0();
                    res.overflow = true;
                    return res;
                }
                l.join_with(l1, &mut self.lat_ovfl);
                if l.overflow {
                    res.done_count0();
                    res.overflow = true;
                    return res;
                }
                res.union_with(l, &mut self.lat_ovfl);
                if res.overflow {
                    return res;
                }
            }
        }
        res
    }

    /// UnifyTrmList
    fn unify_trm_list(&mut self, l1: &[Trm], l2: &[Trm]) -> PreInst {
        if l1.is_empty() || l2.is_empty() {
            return if l1.is_empty() && l2.is_empty() {
                PreInst::init_top()
            } else {
                PreInst::init_bottom()
            };
        }
        let mut coll: Vec<PreInst> = Vec::new();
        for (a, b) in l1.iter().zip(l2) {
            let l = self.unify_trms_with_consts(a, b);
            if l.overflow {
                let mut r = PreInst::init_bottom();
                r.overflow = true;
                return r;
            }
            if l.count() == 0 {
                return PreInst::init_bottom();
            }
            if !l.is_top() {
                ul_insert(&mut coll, l);
            }
        }
        let mut res = PreInst::join_inst_list(coll, &mut self.lat_ovfl);
        if l1.len() != l2.len() {
            res.done_count0();
        }
        res
    }

    /// UnifyAttrs
    fn unify_attrs(&mut self, a1: &Attr, a2: &Attr) -> PreInst {
        let (n1, l1) = self.tabs.adjust_attr(a1);
        let (n2, l2) = self.tabs.adjust_attr(a2);
        if n1 == n2 && a1.neg == a2.neg {
            self.unify_trm_list(l1, l2)
        } else {
            PreInst::init_bottom()
        }
    }

    /// UnifyInclClusters
    fn unify_incl_clusters(&mut self, c1: &AttrCollection, c2: &AttrCollection) -> PreInst {
        if c2.items.len() > c1.items.len() {
            return PreInst::init_bottom();
        }
        if c1.items.is_empty() {
            return PreInst::init_top();
        }
        let tabs = self.tabs;
        let mut j = 0;
        let nr = tabs.adjusted_attr_nr(&c1.items[0]);
        while j < c2.items.len() && tabs.adjusted_attr_nr(&c2.items[j]) < nr {
            j += 1;
        }
        if j == c2.items.len() {
            return PreInst::init_bottom();
        }
        let mut res = self.unify_attrs(&c1.items[0], &c2.items[j]);
        if res.count() == 0 {
            return res;
        }
        for a in &c1.items[1..] {
            let nr = tabs.adjusted_attr_nr(a);
            while j < c2.items.len() && tabs.adjusted_attr_nr(&c2.items[j]) < nr {
                j += 1;
            }
            if j == c2.items.len() {
                return res;
            }
            let l = self.unify_attrs(a, &c2.items[j]);
            res.join_with(l, &mut self.lat_ovfl);
            if res.count() == 0 {
                return res;
            }
        }
        res
    }

    /// UnifyTypsWithConsts (when the radices differ, the substitutions of
    /// the clusters are kept)
    fn unify_typs_with_consts(&mut self, t1: &Typ, t2: &Typ) -> PreInst {
        let mut res = PreInst::init_bottom();
        if t1.sort != t2.sort {
            return res;
        }
        let mut l = self.unify_incl_clusters(&t1.lower, &t2.upper);
        if l.count() != 0 {
            let l1 = self.unify_incl_clusters(&t2.lower, &t1.upper);
            l.join_with(l1, &mut self.lat_ovfl);
            if l.count() != 0 {
                let tabs = self.tabs;
                let ((n1, a1), (n2, a2)) = match t1.sort {
                    IK_TYP_MODE => (tabs.adjust_typ(t1), tabs.adjust_typ(t2)),
                    IK_TYP_STRUCT => ((t1.mod_nr, &t1.args[..]), (t2.mod_nr, &t2.args[..])),
                    s => panic!("RunTimeError 2629: UnifyTypsWithConsts of sort {s}"),
                };
                if n1 == n2 {
                    let l2 = self.unify_trm_list(a1, a2);
                    l.join_with(l2, &mut self.lat_ovfl);
                }
            }
            res.union_with(l, &mut self.lat_ovfl);
        }
        res
    }

    /// UnifyBasicFrm
    fn unify_basic_frm(&mut self, f1: &Frm, f2: &Frm) -> PreInst {
        let mut res = PreInst::init_bottom();
        if f1.sort != f2.sort {
            return res;
        }
        let tabs = self.tabs;
        match f1.sort {
            IK_FRM_PRED => {
                let (n1, a1) = tabs.adjust_frm(f1);
                let (n2, a2) = tabs.adjust_frm(f2);
                if n1 == n2 {
                    res = self.unify_trm_list(a1, a2);
                }
            }
            IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
                if f1.pred().0 == f2.pred().0 {
                    res = self.unify_trm_list(f1.pred().1, f2.pred().1);
                }
            }
            IK_FRM_ATTR => {
                let (n1, a1) = tabs.adjust_attr_frm(f1);
                let (n2, a2) = tabs.adjust_attr_frm(f2);
                if n1 == n2 {
                    res = self.unify_trm_list(a1, a2);
                }
            }
            IK_FRM_UNIV => {}
            IK_FRM_QUAL => {
                let (t1, y1) = qual_parts(f1);
                let (t2, y2) = qual_parts(f2);
                res = self.unify_trms_with_consts(t1, t2);
                if res.count() != 0 {
                    let l = self.unify_typs_with_consts(y1, y2);
                    res.join_with(l, &mut self.lat_ovfl);
                }
            }
            s => panic!("RunTimeError 2734: UnifyBasicFrm of sort {s}"),
        }
        res
    }

    // -----------------------------------------------------------------
    // COMPInstAsTrue/False: the substitutions under which a basic
    // formula (with free variables) is false/true by the equalizer's
    // state (the classes, PosBas, NegBas)

    /// The rqLessOrEqual and rqDivides loops of COMPInstAsTrue/False:
    /// for each class k (with `pk(k)`) unifying `left`, the classes i
    /// with `pki(k, i)` unifying `right`
    fn comp_pairs(
        &mut self,
        res: &mut PreInst,
        left: &Trm,
        right: &Trm,
        pk: &dyn Fn(&Self, usize) -> bool,
        pki: &dyn Fn(&Self, usize, usize) -> bool,
    ) {
        for k in 1..=self.ecn() {
            if !pk(self, k) {
                continue;
            }
            let mut l = self.uni_trm(left, self.e_trm(k));
            if l.count() != 0 {
                let mut l1 = PreInst::init_bottom();
                for i in 1..=self.ecn() {
                    if pki(self, k, i) {
                        let l2 = self.uni_trm(right, self.e_trm(i));
                        l1.union_with(l2, &mut self.lat_ovfl);
                    }
                }
                l.join_with(l1, &mut self.lat_ovfl);
                res.union_with(l, &mut self.lat_ovfl);
            }
        }
    }

    /// The loop over NegBas or PosBas of UNIFrm(FFrm, ..)
    fn uni_frm_all(&mut self, res: &mut PreInst, f: &Frm, bas: &[Frm]) {
        for b in bas {
            let l = self.uni_frm(f, b);
            res.union_with(l, &mut self.lat_ovfl);
        }
    }

    /// The type Element of ETrm[k] (the type lTyp of COMPInstAsFalse)
    fn element_of(&self, k: usize) -> Typ {
        new_standard_typ(
            IK_TYP_MODE,
            AttrCollection::new(),
            AttrCollection::new(),
            self.tabs.rq(RQ_ELEMENT),
            vec![self.e_trm(k).clone()],
        )
    }

    /// The classes with a type of the radix of `typ`
    fn classes_with_radix(&self, typ: &Typ) -> Vec<bool> {
        (0..=self.ecn())
            .map(|i| i >= 1 && self.types(i).iter().any(|t| self.tabs.eq_radices(t, typ)))
            .collect()
    }

    /// The final loop of COMPInstAsTrue (label 1): the cached
    /// substitutions of free variables beyond FreeVarType are dropped
    /// (moved to ExGenerators)
    fn drop_ex_generators(&mut self) {
        let n = self.free_var_type.len() as i32;
        for k in (0..self.free_var_unifs.len()).rev() {
            if self.free_var_unifs[k].0 / MAX_TRM_NBR > n {
                self.free_var_unifs.remove(k);
            }
        }
    }

    /// COMPInstAsTrue(FFrm)
    fn comp_inst_as_true(&mut self, f: &Frm) -> PreInst {
        assert!(
            f.sort != IK_FRM_NEG && f.sort != IK_FRM_CONJ && f.sort != IK_FRM_VERUM,
            "MizAssert 2358"
        );
        let mut res = PreInst::init_bottom();
        let tabs = self.tabs;
        let eq: &'a EqState = self.eq;
        let rq = |r: usize| tabs.rq(r);
        match f.sort {
            IK_FRM_PRED => {
                let (l_pred, _) = tabs.adjust_frm(f);
                if tabs
                    .at(ConstructorsKind::Predicate, f.pred().0)
                    .has_property(PropertyKind::Irreflexivity)
                {
                    self.unify_reflexive(&mut res, f);
                }
                if l_pred == rq(RQ_BELONGS_TO) {
                    let (left, right) = get_bin_args(tabs, f);
                    for k in 1..=self.ecn() {
                        if self.sc_attr_neg(k, RQ_EMPTY) == Some(1) {
                            let l = self.uni_trm(right, self.e_trm(k));
                            res.union_with(l, &mut self.lat_ovfl);
                        }
                    }
                    for nb in &eq.neg_bas {
                        if nb.sort != IK_FRM_QUAL {
                            continue;
                        }
                        let (q_trm, q_typ) = qual_parts(nb);
                        if q_typ.sort != IK_TYP_MODE {
                            continue;
                        }
                        let (l_mode, a) = tabs.adjust_typ(q_typ);
                        if l_mode == rq(RQ_ELEMENT) {
                            let mut l = self.uni_trm(left, q_trm);
                            if l.count() != 0 {
                                let l1 =
                                    self.uni_trm(right, a.first().expect("nil dereference (A^)"));
                                l.join_with(l1, &mut self.lat_ovfl);
                                res.union_with(l, &mut self.lat_ovfl);
                            }
                        }
                    }
                } else if l_pred == rq(RQ_INCLUSION) && rq(RQ_POWER_SET) > 0 {
                    let (left, right) = get_bin_args(tabs, f);
                    for nb in &eq.neg_bas {
                        if nb.sort != IK_FRM_QUAL {
                            continue;
                        }
                        let (q_trm, q_typ) = qual_parts(nb);
                        if q_typ.sort != IK_TYP_MODE {
                            continue;
                        }
                        let (l_mode, a) = tabs.adjust_typ(q_typ);
                        if l_mode == rq(RQ_ELEMENT) {
                            let mut l = self.uni_trm(left, q_trm);
                            if l.count() != 0 {
                                let a0 = a.first().expect("nil dereference (A^)");
                                if right.sort == IK_TRM_EQ_CONST {
                                    let t = new_func_trm(rq(RQ_POWER_SET), vec![right.clone()]);
                                    if self.eq_class_nr(&t) == a0.var_nr() {
                                        res.union_with(l, &mut self.lat_ovfl);
                                    }
                                } else {
                                    let t = new_func_trm(
                                        rq(RQ_POWER_SET),
                                        vec![copy_term(
                                            right,
                                            &mut CopyCtx::plain(self.bound_var_nbr),
                                        )],
                                    );
                                    let l1 = self.uni_trm(&t, a0);
                                    l.join_with(l1, &mut self.lat_ovfl);
                                    res.union_with(l, &mut self.lat_ovfl);
                                }
                            }
                        }
                    }
                } else if l_pred == rq(RQ_LESS_OR_EQUAL) {
                    let (left, right) = get_bin_args(tabs, f);
                    self.comp_pairs(
                        &mut res,
                        left,
                        right,
                        &|u, k| u.val(k).determined,
                        &|u, k, i| {
                            u.val(i).determined
                                && is_rational_gt(&u.val(k).numeric_value, &u.val(i).numeric_value)
                        },
                    );
                    self.comp_pairs(&mut res, left, right, &|_, _| true, &|u, k, i| {
                        let l_pos = u.sc_attr_neg(k, RQ_POSITIVE);
                        let l_neg = u.sc_attr_neg(k, RQ_NEGATIVE);
                        let r_pos = u.sc_attr_neg(i, RQ_POSITIVE);
                        let r_neg = u.sc_attr_neg(i, RQ_NEGATIVE);
                        let mut eq_occ = false;
                        if l_pos == Some(1) && r_pos == Some(0) {
                            eq_occ = true;
                        }
                        if r_neg == Some(1) && l_neg == Some(0) {
                            eq_occ = true;
                        }
                        eq_occ
                    });
                } else if l_pred == rq(RQ_DIVIDES) {
                    let (left, right) = get_bin_args(tabs, f);
                    self.comp_pairs(
                        &mut res,
                        left,
                        right,
                        &|u, k| u.val(k).determined && is_integer_number(&u.val(k).numeric_value),
                        &|u, k, i| {
                            let (vk, vi) = (u.val(k), u.val(i));
                            vi.determined
                                && is_integer_number(&vi.numeric_value)
                                && !divides(&vk.numeric_value.re.num, &vi.numeric_value.re.num)
                        },
                    );
                } else if l_pred == rq(RQ_EQUALS_TO) {
                    let (left, right) = get_bin_args(tabs, f);
                    self.comp_pairs(
                        &mut res,
                        left,
                        right,
                        &|u, k| u.val(k).determined,
                        &|u, k, i| {
                            if i != k && u.val(i).determined {
                                assert!(
                                    !are_eq_complex(
                                        &u.val(k).numeric_value,
                                        &u.val(i).numeric_value
                                    ),
                                    "MizAssert 2596"
                                );
                                true
                            } else {
                                false
                            }
                        },
                    );
                }
            }
            IK_FRM_ATTR => {
                res = self.uni_attr_frm(f, false);
                self.drop_ex_generators();
                return res;
            }
            IK_FRM_QUAL => {
                let (f_trm, f_typ) = qual_parts(f);
                for nb in &eq.neg_bas {
                    if nb.sort != IK_FRM_QUAL {
                        continue;
                    }
                    let (q_trm, q_typ) = qual_parts(nb);
                    let mut l = self.uni_trm(f_trm, q_trm);
                    if l.count() == 0 {
                        continue;
                    }
                    let mut l1 = PreInst::init_bottom();
                    match q_typ.sort {
                        IK_TYP_MODE => {
                            if f_typ.sort == IK_TYP_MODE {
                                let mut t1 = f_typ.clone();
                                let (mod_nr1, _) = tabs.adjust_typ(q_typ);
                                assert!(mod_nr1 != 1, "MizAssert 2600");
                                while t1.sort == IK_TYP_MODE && t1.mod_nr >= mod_nr1 {
                                    let l2 = self.uni_radices(&t1, q_typ);
                                    l1.union_with(l2, &mut self.lat_ovfl);
                                    t1 = tabs
                                        .widening(&t1, self.bound_var_nbr)
                                        .expect("COMPInstAsTrue: Widening is nil");
                                }
                            }
                        }
                        IK_TYP_STRUCT => {
                            if let Some(t1) = tabs.widening_of_ref(q_typ, f_typ, self.bound_var_nbr)
                            {
                                l1 = self.uni_radices(&t1, q_typ);
                            }
                        }
                        s => panic!("RunTimeError 2031: COMPInstAsTrue of a type of sort {s}"),
                    }
                    l.join_with(l1, &mut self.lat_ovfl);
                    res.union_with(l, &mut self.lat_ovfl);
                }
                for k in 1..=self.ecn() {
                    let mut l = self.uni_trm(f_trm, self.e_trm(k));
                    if l.count() != 0 {
                        let mut l1 = PreInst::init_bottom();
                        let sc = self.sc(k);
                        for x in &f_typ.upper.items {
                            for v in &sc.items {
                                let ll = self.uni_attr(x, v, false);
                                l1.union_with(ll, &mut self.lat_ovfl);
                            }
                        }
                        l.join_with(l1, &mut self.lat_ovfl);
                        res.union_with(l, &mut self.lat_ovfl);
                    }
                }
                self.drop_ex_generators();
                return res;
            }
            _ => {}
        }
        self.uni_frm_all(&mut res, f, &eq.neg_bas);
        self.drop_ex_generators();
        res
    }

    /// COMPInstAsFalse(FFrm)
    fn comp_inst_as_false(&mut self, f: &Frm) -> PreInst {
        assert!(
            f.sort != IK_FRM_NEG && f.sort != IK_FRM_CONJ && f.sort != IK_FRM_VERUM,
            "MizAssert 2359"
        );
        let mut res = PreInst::init_bottom();
        let tabs = self.tabs;
        let eq: &'a EqState = self.eq;
        let rq = |r: usize| tabs.rq(r);
        match f.sort {
            IK_FRM_PRED => {
                let (l_pred, _) = tabs.adjust_frm(f);
                if tabs
                    .at(ConstructorsKind::Predicate, f.pred().0)
                    .has_property(PropertyKind::Reflexivity)
                {
                    self.unify_reflexive(&mut res, f);
                }
                if l_pred == rq(RQ_BELONGS_TO) && rq(RQ_ELEMENT) > 0 {
                    let (left, right) = get_bin_args(tabs, f);
                    for k in 1..=self.ecn() {
                        if self.sc_attr_neg(k, RQ_EMPTY) != Some(0) {
                            continue;
                        }
                        let mut l = self.uni_trm(right, self.e_trm(k));
                        if l.count() != 0 {
                            let mut l1 = PreInst::init_bottom();
                            let with_radix = self.classes_with_radix(&self.element_of(k));
                            for i in 1..=self.ecn() {
                                if with_radix[i] {
                                    let l2 = self.uni_trm(left, self.e_trm(i));
                                    l1.union_with(l2, &mut self.lat_ovfl);
                                }
                            }
                            l.join_with(l1, &mut self.lat_ovfl);
                            res.union_with(l, &mut self.lat_ovfl);
                        }
                    }
                    // goto 55
                    self.uni_frm_all(&mut res, f, &eq.pos_bas);
                } else if l_pred == rq(RQ_INCLUSION) && rq(RQ_ELEMENT) > 0 && rq(RQ_POWER_SET) > 0 {
                    let (left, right) = get_bin_args(tabs, f);
                    for k in 1..=self.ecn() {
                        let mut l = self.uni_trm(right, self.e_trm(k));
                        if l.count() != 0 {
                            let mut l1 = PreInst::init_bottom();
                            let t = new_func_trm(rq(RQ_POWER_SET), vec![self.e_trm(k).clone()]);
                            let l_eq_nr = self.eq_class_nr(&t);
                            if l_eq_nr != 0 {
                                let with_radix =
                                    self.classes_with_radix(&self.element_of(l_eq_nr as usize));
                                for i in 1..=self.ecn() {
                                    if with_radix[i] {
                                        let l2 = self.uni_trm(left, self.e_trm(i));
                                        l1.union_with(l2, &mut self.lat_ovfl);
                                    }
                                }
                            }
                            l.join_with(l1, &mut self.lat_ovfl);
                            res.union_with(l, &mut self.lat_ovfl);
                        }
                    }
                } else if l_pred == rq(RQ_LESS_OR_EQUAL) {
                    let (left, right) = get_bin_args(tabs, f);
                    self.uni_frm_all(&mut res, f, &eq.pos_bas);
                    self.comp_pairs(
                        &mut res,
                        left,
                        right,
                        &|u, k| u.val(k).determined,
                        &|u, k, i| {
                            u.val(i).determined
                                && is_rational_le(&u.val(k).numeric_value, &u.val(i).numeric_value)
                        },
                    );
                    self.comp_pairs(&mut res, left, right, &|_, _| true, &|u, k, i| {
                        let l_pos = u.sc_attr_neg(k, RQ_POSITIVE);
                        let r_neg = u.sc_attr_neg(i, RQ_NEGATIVE);
                        l_pos == Some(0) && r_neg == Some(0)
                    });
                } else if l_pred == rq(RQ_DIVIDES) {
                    let (left, right) = get_bin_args(tabs, f);
                    self.uni_frm_all(&mut res, f, &eq.pos_bas);
                    self.comp_pairs(
                        &mut res,
                        left,
                        right,
                        &|u, k| u.val(k).determined && is_integer_number(&u.val(k).numeric_value),
                        &|u, k, i| {
                            let (vk, vi) = (u.val(k), u.val(i));
                            vi.determined
                                && is_integer_number(&vi.numeric_value)
                                && divides(&vk.numeric_value.re.num, &vi.numeric_value.re.num)
                        },
                    );
                } else if l_pred != rq(RQ_EQUALS_TO) {
                    self.uni_frm_all(&mut res, f, &eq.pos_bas);
                }
            }
            IK_FRM_ATTR => res = self.uni_attr_frm(f, true),
            IK_FRM_QUAL => {
                let (f_trm, f_typ) = qual_parts(f);
                for k in 1..=self.ecn() {
                    let mut l = self.uni_trm(f_trm, self.e_trm(k));
                    if l.count() != 0 {
                        let l1 = self.uni_eq_class_typs(k, f_typ);
                        l.join_with(l1, &mut self.lat_ovfl);
                        res.union_with(l, &mut self.lat_ovfl);
                    }
                }
            }
            _ => self.uni_frm_all(&mut res, f, &eq.pos_bas),
        }
        res
    }

    /// COMPInstAsFalse for Y = 1 (a true atom), COMPInstAsTrue for Y = 0
    fn comp_inst(&mut self, f: &Frm, y: i32) -> PreInst {
        if y == 1 {
            self.comp_inst_as_false(f)
        } else {
            self.comp_inst_as_true(f)
        }
    }
}

/// CollectComplementaryLiterals: the pairs of atoms of two clauses with
/// similar formulas and opposite values, with their unifying
/// substitutions (neither empty nor Top); stops at an overflow
fn collect_complementary_literals(u: &mut Uni, all: &PreInst, basic: &[Frm]) -> Vec<ComplLit> {
    let mut res = Vec::new();
    let n = all.count();
    for i1 in 0..n {
        for i2 in i1 + 1..n {
            let (c1, c2) = (&all.items[i1], &all.items[i2]);
            for (j1, &(x1, y1)) in c1.iter().enumerate() {
                for (j2, &(x2, y2)) in c2.iter().enumerate() {
                    let (f1, f2) = (&basic[x1 as usize], &basic[x2 as usize]);
                    if frms_are_similar(u.tabs, f1, f2) && y1 != y2 {
                        let insts = u.unify_basic_frm(f1, f2);
                        if insts.overflow {
                            res.push(ComplLit {
                                clause1: i1,
                                clause2: i2,
                                atom1: j1,
                                atom2: j2,
                                insts: None,
                            });
                            return res;
                        }
                        if insts.count() != 0 && !insts.is_top() {
                            res.push(ComplLit {
                                clause1: i1,
                                clause2: i2,
                                atom1: j1,
                                atom2: j2,
                                insts: Some(insts),
                            });
                        }
                    }
                }
            }
        }
    }
    res
}

/// ResolventVerify: one of the complementary pairs gives, with the
/// other atoms of the two clauses refuted, a common substitution
fn resolvent_verify(u: &mut Uni, all: &PreInst, lits: Vec<ComplLit>, basic: &[Frm]) -> bool {
    let mut l_contr = false;
    for lit in lits {
        let Some(insts) = lit.insts else {
            continue;
        };
        let mut coll: Vec<PreInst> = Vec::new();
        ul_insert(&mut coll, insts);
        let mut failed = false;
        'clauses: for (clause, atom) in [(lit.clause1, lit.atom1), (lit.clause2, lit.atom2)] {
            for (j, &(x, y)) in all.items[clause].iter().enumerate() {
                if j == atom {
                    continue;
                }
                let l = u.comp_inst(&basic[x as usize], y);
                if l.overflow || l.count() == 0 {
                    failed = true;
                    break 'clauses;
                }
                if !l.is_top() {
                    ul_insert(&mut coll, l);
                }
            }
        }
        if !failed {
            let r = PreInst::join_inst_list(coll, &mut u.lat_ovfl);
            l_contr = r.count() != 0;
        }
        // 2:
        if l_contr {
            return true;
        }
    }
    false
}

impl Kernel {
    /// StandarizeType
    fn standarize_type(&self, t: &Typ) -> Typ {
        let bvn = self.bound_var_nbr;
        let args: TrmList = t
            .args
            .iter()
            .map(|a| copy_term(a, &mut CopyCtx::plain(bvn)))
            .collect();
        let lower = inst_cluster(&t.lower, &args, bvn);
        let upper = inst_cluster(&t.upper, &args, bvn);
        new_typ(t.sort, lower, upper, t.mod_nr, args)
    }

    /// StandarizeTermList (CopyTerm of each)
    fn standarize_term_list(&self, l: &[Trm]) -> TrmList {
        let bvn = self.bound_var_nbr;
        l.iter()
            .map(|a| copy_term(a, &mut CopyCtx::plain(bvn)))
            .collect()
    }

    /// ChReconQualFrm(aSubject, aAttrNr, aSign, aArgs): the attribute
    /// formula as a qualification by the subject's type with the
    /// attribute added (`not verum` when it contradicts the type)
    fn ch_recon_qual_frm(&self, subject: Trm, attr_nr: i32, sign: bool, args: TrmList) -> Frm {
        let mut typ = self.copy_trm_type(&subject);
        let mut clu = typ.lower.clone();
        clu.insert_attr(&self.tabs, attr_nr, sign as u8, args);
        if !clu.consistent {
            return new_neg(new_verum());
        }
        typ.lower = clu;
        typ.upper = typ.lower.clone();
        new_qual_frm(subject, typ)
    }

    /// The attribute case of Positively/NegativelyStandarized: Some(the
    /// qualification) when the subject is not an EqConst
    fn standarize_attr(&self, f: &Frm) -> Option<Frm> {
        let (nr, args) = f.pred();
        let t = copy_term(last_arg(args), &mut CopyCtx::plain(self.bound_var_nbr));
        if t.sort != IK_TRM_EQ_CONST {
            Some(self.ch_recon_qual_frm(t, nr, true, copy_term_list1(args)))
        } else {
            None
        }
    }

    /// PositivelyStandarized: a copy with the attribute formulas of
    /// subjects other than EqConsts as qualifications
    fn positively_standarized(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_CONJ => new_conj_frm_obj(
                conjuncts(f)
                    .iter()
                    .map(|c| self.positively_standarized(c))
                    .collect(),
            ),
            IK_FRM_UNIV => {
                let (q, scope) = univ_parts(f);
                self.bound_var_nbr += 1;
                let lq = self.standarize_type(q);
                self.bound_var[self.bound_var_nbr as usize] = Some(lq.clone());
                let s = self.positively_standarized(scope);
                self.bound_var_nbr -= 1;
                new_frm_univ(lq, s)
            }
            IK_FRM_QUAL => {
                let (t, y) = qual_parts(f);
                let t = copy_term(t, &mut CopyCtx::plain(self.bound_var_nbr));
                new_frm_qual(t, self.standarize_type(y))
            }
            IK_FRM_ATTR => match self.standarize_attr(f) {
                Some(r) => self.positively_standarized(&r),
                None => cp_frm(f),
            },
            IK_FRM_SCH_PRED | IK_FRM_PRED => {
                let (nr, args) = f.pred();
                new_pred_frm(f.sort, nr, self.standarize_term_list(args), 0)
            }
            IK_FRM_PRIV_PRED => {
                let (nr, args) = f.pred();
                new_loc_pred_frm(
                    nr,
                    self.standarize_term_list(args),
                    copy_exp_frm(f.pred_exp_ref()),
                )
            }
            IK_FRM_NEG => new_neg_dis(self.negatively_standarized(f.neg_arg())),
            IK_FRM_FLEX_CONJ => cp_frm(f),
            IK_FRM_VERUM => new_verum(),
            s => panic!("RunTimeError 2043: PositivelyStandarized of sort {s}"),
        }
    }

    /// NegativelyStandarized
    fn negatively_standarized(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_CONJ => new_conj_frm_obj(
                conjuncts(f)
                    .iter()
                    .map(|c| self.negatively_standarized(c))
                    .collect(),
            ),
            IK_FRM_UNIV => cp_frm(f),
            IK_FRM_QUAL => {
                let (t, y) = qual_parts(f);
                let t = copy_term(t, &mut CopyCtx::plain(self.bound_var_nbr));
                new_frm_qual(t, self.standarize_type(y))
            }
            IK_FRM_ATTR => match self.standarize_attr(f) {
                Some(r) => self.negatively_standarized(&r),
                None => cp_frm(f),
            },
            IK_FRM_SCH_PRED | IK_FRM_PRED => {
                let (nr, args) = f.pred();
                new_pred_frm(f.sort, nr, self.standarize_term_list(args), 0)
            }
            IK_FRM_PRIV_PRED => {
                let (nr, args) = f.pred();
                new_loc_pred_frm(
                    nr,
                    self.standarize_term_list(args),
                    copy_exp_frm(f.pred_exp_ref()),
                )
            }
            IK_FRM_NEG => new_neg_dis(self.positively_standarized(f.neg_arg())),
            IK_FRM_FLEX_CONJ => cp_frm(f),
            IK_FRM_VERUM => new_verum(),
            s => panic!("RunTimeError 2043: NegativelyStandarized of sort {s}"),
        }
    }

    /// The initialization of Unifiable and Verify: FreeVarType,
    /// UnifBase (in `Uni`), FreeVarUnifs (in `Uni`), the free versions of
    /// the procedure variables, BoundVarNbr; FreeBasic and gBasicPtr
    fn init_free_vars(&mut self) {
        self.pre.free_var_type = Vec::new();
        self.pre.free_vars = true;
        self.bound_var_nbr = 0;
    }

    /// The BoundVar assignments of UNIFrm (see Uni::bound_var_writes)
    fn apply_bound_var_writes(&mut self, writes: Vec<(usize, Typ)>) {
        for (i, t) in writes {
            self.bound_var[i] = Some(t);
        }
    }

    /// CreateClauses: the clauses (the normal form as false) of the
    /// standardized universal formulas, their quantified variables free
    fn create_clauses(&mut self, univ: &[Frm]) -> PreInst {
        let mut all = PreInst::init_bottom();
        for f in univ {
            let mut l = self.positively_standarized(f);
            self.bound_var_nbr = 0;
            // (gFreeVarsBase, gFreeVarsNbr: read only by a commented out
            // part)
            self.remove_ext_quantifier(&mut l);
            self.bound_var_nbr = 0;
            let nf = self.normalize_as_false(&l);
            let mut ovfl = self.pre.lat_ovfl;
            all.union_with(nf, &mut ovfl);
            self.pre.lat_ovfl = ovfl;
        }
        all
    }

    /// Unifiable(aUniv): one resolution step between two clauses of the
    /// universal formulas (2 to 4 clauses, exactly one complementary
    /// pair) refutes them
    fn unifiable(&mut self, univ: &[Frm]) -> bool {
        self.init_free_vars();
        self.pre.free_basic = Vec::new();
        let all = self.create_clauses(univ);
        let mut res = false;
        if (2..=4).contains(&all.count()) {
            let basic = std::mem::take(&mut self.pre.free_basic);
            let mut u = Uni::new(self);
            let lits = collect_complementary_literals(&mut u, &all, &basic);
            // (lInstNbr is counted and not used)
            if !u.lat_ovfl && lits.len() == 1 {
                res = resolvent_verify(&mut u, &all, lits, &basic);
            }
            let (lo, writes) = (u.lat_ovfl, std::mem::take(&mut u.bound_var_writes));
            self.pre.lat_ovfl = lo;
            self.apply_bound_var_writes(writes);
        }
        self.pre.free_basic = Vec::new();
        self.pre.free_var_type = Vec::new();
        res
    }

    /// Verify(fFrm): a clause of the formula's normal form as false is
    /// refuted by a substitution of its free variables
    fn verify(&mut self, f: &Frm) -> bool {
        let mut l = self.positively_standarized(f);
        self.init_free_vars();
        self.remove_ext_quantifier(&mut l);
        self.bound_var_nbr = 0;
        self.pre.free_basic = Vec::new();
        let nf = self.normalize_as_false(&l);
        let basic = std::mem::take(&mut self.pre.free_basic);
        let mut u = Uni::new(self);
        let mut verified = false;
        for i in 0..nf.count() {
            if nf.is_top() {
                // Items = nil
                verified = true;
                break;
            }
            let mut coll: Vec<PreInst> = Vec::new();
            let mut failed = false;
            for &(x, y) in &nf.items[i] {
                let l = u.comp_inst(&basic[x as usize], y);
                if l.count() == 0 {
                    failed = true;
                    break;
                }
                if !l.is_top() {
                    ul_insert(&mut coll, l);
                }
            }
            if !failed {
                let r = PreInst::join_inst_list(coll, &mut u.lat_ovfl);
                if r.count() != 0 {
                    verified = true;
                    break;
                }
            }
            // 2:
            if u.lat_ovfl {
                break;
            }
        }
        let (lo, writes) = (u.lat_ovfl, std::mem::take(&mut u.bound_var_writes));
        self.pre.lat_ovfl = lo;
        self.apply_bound_var_writes(writes);
        self.pre.free_var_type = Vec::new();
        verified
    }

    /// FraenkelFrm(fTrm, fOpFr): "fTrm is in the Fraenkel term" as
    /// for x1,...,xn holds not (fTrm = scope & compr)
    fn fraenkel_frm(&self, t: &Trm, op: &Trm) -> Frm {
        let (lambda_args, scope, compr) = fraenkel_parts(op);
        let bvn = self.bound_var_nbr;
        let l_trm = copy_term(t, &mut CopyCtx::plain(bvn));
        let mut f = new_eq_frm(
            &self.tabs,
            l_trm,
            copy_term(scope, &mut CopyCtx::plain(bvn)),
        );
        f = new_neg(new_conj(f, cp_frm(compr)));
        for a in lambda_args.iter().rev() {
            f = new_univ(a.clone(), f);
        }
        f
    }

    /// The Fraenkel memberships of PosBas (negated) or NegBas: Verify of
    /// the distributed FraenkelFrm; true when one is refuted
    fn verify_fraenkel_memberships(&mut self, pos: bool) -> bool {
        let rq_belongs = self.tabs.rq(RQ_BELONGS_TO);
        let n = if pos {
            self.eq.pos_bas.len()
        } else {
            self.eq.neg_bas.len()
        };
        for ii in 0..n {
            let f = if pos {
                &self.eq.pos_bas[ii]
            } else {
                &self.eq.neg_bas[ii]
            };
            if f.sort != IK_FRM_PRED {
                continue;
            }
            let (l_pred, l_args) = self.tabs.adjust_frm(f);
            if l_pred != rq_belongs {
                continue;
            }
            let first = l_args[0].clone();
            let cls = l_args
                .get(1)
                .expect("nil dereference (lTrmList^.NextTrm)")
                .var_nr() as usize;
            let members: Vec<Trm> = self.uni.eq_list[EXP_FRAENKEL][cls]
                .iter()
                .map(|&o| self.eq.occs[o].trm.clone())
                .collect();
            for m in &members {
                if m.sort != IK_TRM_FRAENKEL {
                    continue;
                }
                let l_frm1 = self.fraenkel_frm(&first, m);
                self.bound_var_nbr = 0;
                let l_frm = if pos {
                    let d = self.distribute_quantifiers(&l_frm1);
                    new_neg_dis(d)
                } else {
                    self.distribute_quantifiers(&l_frm1)
                };
                if self.verify(&l_frm) {
                    return true;
                }
            }
        }
        false
    }

    /// Unification: Verify of each universal formula of PosBas (Contr
    /// 45), Unifiable of each pair (47), Verify of the Fraenkel
    /// memberships of PosBas (48) and NegBas (49); LatOvfl is restored
    /// unless a contradiction is found
    pub fn unification(&mut self) {
        self.bound_var_nbr = 0;
        let univ: Vec<Frm> = self
            .eq
            .pos_bas
            .iter()
            .filter(|f| f.sort == IK_FRM_UNIV)
            .cloned()
            .collect();
        let mut l_lat_ovfl = self.pre.lat_ovfl;
        self.pre.lat_ovfl = false;
        for f in &univ {
            if self.verify(f) {
                self.set_contr(45);
                return;
            }
            if self.pre.lat_ovfl {
                break;
            }
        }
        l_lat_ovfl = self.pre.lat_ovfl || l_lat_ovfl;
        self.pre.lat_ovfl = false;
        if !self.switch_off_unifier {
            for ii in 0..univ.len() {
                for jj in ii..univ.len() {
                    let mut pair = vec![univ[ii].clone()];
                    if jj != ii {
                        pair.push(univ[jj].clone());
                    }
                    if self.unifiable(&pair) {
                        self.set_contr(47);
                        return;
                    }
                    l_lat_ovfl = self.pre.lat_ovfl || l_lat_ovfl;
                    self.pre.lat_ovfl = false;
                }
            }
        }
        if self.verify_fraenkel_memberships(true) {
            self.set_contr(48);
            return;
        }
        l_lat_ovfl = self.pre.lat_ovfl || l_lat_ovfl;
        self.pre.lat_ovfl = false;
        if self.verify_fraenkel_memberships(false) {
            self.set_contr(49);
            return;
        }
        self.pre.lat_ovfl = l_lat_ovfl;
    }
}

/// UnivFrmObj.Init(ikFrmUniv, ..) (no check of incorrect parts)
fn new_frm_univ(typ: Typ, scope: Frm) -> Frm {
    Frm {
        sort: IK_FRM_UNIV,
        patt_nr: 0,
        kind: FrmKind::Univ {
            var_id: 0,
            typ: Box::new(typ),
            scope: Box::new(scope),
        },
    }
}

/// QualFrmObj.Init (no check of incorrect parts)
fn new_frm_qual(trm: Trm, typ: Typ) -> Frm {
    Frm {
        sort: IK_FRM_QUAL,
        patt_nr: 0,
        kind: FrmKind::Qual {
            trm: Box::new(trm),
            typ: Box::new(typ),
        },
    }
}
