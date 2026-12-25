// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/equalizer.pas: Equate (the classes of equal terms of a
//! disjunct of the prechecker's normal form, with their types, attributes
//! and numeric and polynomial values), DispEquations and
//! DispEqClassInTrms. The CH_REPORT, MDEBUG, MINI_PROFILER and
//! DEBUGSUPERCLUSTERS blocks are not ported; ProcessPolynomialValues and
//! AddPolynomialValues are not called.
//!
//! The representation (see PORTING_NOTES.md, "Checker: the equalizer"):
//! - TrmS\[k].Term is a shared EqConst term (TrmKind::EqConst): its VarNr
//!   and TrmInfo change in place (UnionTrms, RenumEqClasses) for every
//!   holder, as the Pascal pointer does;
//! - the members of the classes (the occurrence terms) live in the arena
//!   `occs`, with their TrmInfo and the link to the next member: TrmS\[k].
//!   EqClass is the head of a linked list, as in Pascal (the lists are
//!   concatenated by UnionTrms while other code walks them);
//! - FuncTrmList, FrOper and ChoiceTerm hold arena indices.

use crate::builtin::{RQ_ANY, RQ_BELONGS_TO, RQ_ELEMENT, RQ_EQUALS_TO, RQ_IMAGINARY_UNIT, RQ_NONE};
use crate::builtin::{RQ_POSITIVE, RQ_REAL_ADD, RQ_REAL_DIFF};
use crate::builtin::{
    RQ_REAL_DIV, RQ_REAL_INV, RQ_REAL_MULT, RQ_REAL_NEG, RQ_ZERO, RQ_ZERO_NUMBER,
};
use crate::correl::*;
use crate::enums::{ConstructorsKind, PropertyKind};
use crate::identify::rel_assign;
use crate::lexicon::*;
use crate::polynom::*;
use crate::prechecker::{
    basic_frm_nr, compare_with, has_in_dom, join_atom, value, weaker_than, Eval,
};
use crate::Kernel;
use mizar_numbers::*;
use mizar_parser::mobjects::NatSet;
use std::rc::Rc;

const RQ_EMPTY: usize = 5;
const RQ_EMPTY_SET: usize = 6;
const RQ_POWER_SET: usize = 8;
const RQ_INCLUSION: usize = 9;
const RQ_LESS_OR_EQUAL: usize = 15;
const RQ_SUCC: usize = 16;
const RQ_UNION: usize = 17;
const RQ_INTERSECTION: usize = 18;
const RQ_SUBTRACTION: usize = 19;
const RQ_SYMMETRIC_DIFFERENCE: usize = 20;
const RQ_NEGATIVE_: usize = 28;
const RQ_COMPLEX: usize = 31;
const RQ_DIV: usize = 35;
const RQ_MOD: usize = 36;
const RQ_DIVIDES: usize = 37;
const RQ_LCM: usize = 38;
const RQ_GCD: usize = 39;
const RQ_PRIME: usize = 40;

/// MaxTrmNbr
pub const MAX_TRM_NBR: i32 = 4000;

/// TrmKindArr[FuncTrmExprKind]: the kinds of FuncTrmList (expTrmFunctor,
/// expTrmAggreg, expTrmSelector, expTrmPrivFunc, expTrmSchFunc)
const K_FUNCTOR: usize = 0;
const K_AGGREG: usize = 1;
const K_SELECTOR: usize = 2;
const K_PRIV_FUNC: usize = 3;
const K_SCH_FUNC: usize = 4;
const TRM_KIND_ARR: [u8; 5] = [
    IK_TRM_FUNCTOR,
    IK_TRM_AGGREG,
    IK_TRM_SELECTOR,
    IK_TRM_PRIV_FUNC,
    IK_TRM_SCH_FUNC,
];

/// ValRec
#[derive(Clone, Debug)]
pub struct ValRec {
    pub determined: bool,
    pub numeric_value: RComplex,
}

impl ValRec {
    fn undetermined() -> ValRec {
        ValRec {
            determined: false,
            numeric_value: c_zero(),
        }
    }

    fn of(v: RComplex) -> ValRec {
        ValRec {
            determined: true,
            numeric_value: v,
        }
    }
}

/// TrmS\[k]
#[derive(Debug)]
pub struct TrmSlot {
    /// Term (an EqConst)
    pub term: Trm,
    pub num_value: ValRec,
    /// PolynomialValues (sorted by StdComparePolynomials)
    pub polynomial_values: Vec<Polynomial>,
    /// EqClass: the first member (None: nil)
    pub eq_class: Option<usize>,
    pub x_typ_class: Vec<Typ>,
    /// SuperCluster (None: nil, after UnionTrms)
    pub super_cluster: Option<AttrCollection>,
}

/// An occurrence term (a member of an EqClass list)
#[derive(Debug)]
pub struct Occ {
    /// fTrm^.TrmInfo
    pub trm_info: i32,
    pub trm: Trm,
    /// The next member of the list (NextTrm)
    pub next: Option<usize>,
}

/// ChConstrObj: IntKey and fTerms (unsorted: Init(0))
#[derive(Debug)]
pub struct ConItem {
    pub key: i32,
    pub terms: Vec<usize>,
}

/// MSortedList of occurrence terms with CompRdTrms (FrOper, ChoiceTerm):
/// the items in insertion order, `index` sorted
#[derive(Debug, Default)]
pub struct SortedOccs {
    pub items: Vec<usize>,
    pub index: Vec<usize>,
}

/// ANInstCollection: Top, or (Status Regular) the disjunction of the
/// substitutions; Bottom is Regular and empty
#[derive(Clone, Debug)]
pub struct ANInst {
    pub top: bool,
    pub items: Vec<Eval>,
}

impl ANInst {
    fn top() -> ANInst {
        ANInst {
            top: true,
            items: Vec::new(),
        }
    }

    fn bottom() -> ANInst {
        ANInst {
            top: false,
            items: Vec::new(),
        }
    }

    /// Count (1 for Top)
    fn count(&self) -> usize {
        if self.top {
            1
        } else {
            self.items.len()
        }
    }

    /// ANInstCollection.InsertAndAbsorb
    fn insert_and_absorb(&mut self, e: Eval) {
        let mut i = 0;
        while i < self.items.len() {
            match compare_with(&self.items[i], &e) {
                0 => i += 1,
                -1 => {
                    // ItIsWeaker
                    self.items[i] = e;
                    let ei = i;
                    i += 1;
                    while i < self.items.len() {
                        if weaker_than(&self.items[i], &self.items[ei]) {
                            self.items.remove(i);
                        } else {
                            i += 1;
                        }
                    }
                    return;
                }
                _ => return,
            }
        }
        self.items.push(e);
    }

    /// ANInstCollection.UnionWith
    fn union_with(&mut self, other: ANInst) {
        if self.top {
            return;
        }
        if other.count() == 0 {
            return;
        }
        if other.top {
            *self = ANInst::top();
            return;
        }
        for e in other.items {
            self.insert_and_absorb(e);
        }
        self.top = false;
    }

    /// ANInstCollection.JoinWith
    fn join_with(&mut self, other: ANInst) {
        if other.top {
            return;
        }
        if self.top {
            *self = ANInst {
                top: false,
                items: other.items,
            };
            return;
        }
        if other.count() == 0 {
            *self = ANInst::bottom();
            return;
        }
        if self.count() == 0 {
            return;
        }
        let mut t = Vec::new();
        for a in &self.items {
            for b in &other.items {
                if let Some(j) = join_atom(a, b) {
                    t.push(j);
                }
            }
        }
        self.items = t;
        self.top = false;
    }
}

/// The equalizer's globals (equalizer.pas: TrmS, TrmNbr, TrmOvfl, Contr,
/// EqClassNbr, NegBas, PosBas and the implementation's variables)
#[derive(Debug, Default)]
pub struct EqState {
    /// TrmS[1..TrmNbr] (index 0 unused)
    pub trm_s: Vec<TrmSlot>,
    pub trm_nbr: i32,
    pub trm_ovfl: bool,
    pub contr: i32,
    pub eq_class_nbr: i32,
    pub neg_bas: Vec<Frm>,
    pub pos_bas: Vec<Frm>,
    /// The occurrence terms
    pub occs: Vec<Occ>,
    /// DTrm (MList: AtInsert sets, filling with nil)
    pub d_trm: Vec<Option<Trm>>,
    /// FuncTrmList\[FuncTrmExprKind] (TIntKeyCollection: sorted by key)
    pub func_trm_list: [Vec<ConItem>; 5],
    pub fr_oper: SortedOccs,
    pub choice_term: SortedOccs,
    pub clash: bool,
    /// AllowedCCluster, AllowedFCluster (ANClusterObj: nInd, nCluster).
    /// Not in Pascal: nCluster None stands for the whole consequent of the
    /// cluster (no attribute left out), which is then not copied.
    pub allowed_ccluster: Vec<(usize, Option<Rc<AttrCollection>>)>,
    pub allowed_fcluster: Vec<(usize, Option<Rc<AttrCollection>>)>,
    /// Not in Pascal: the positions in `allowed_fcluster` sorted by the head
    /// (sort, adjusted number) of the cluster term, for the clusters whose
    /// term is a functor, selector or aggregate; a class can only match such
    /// a cluster when one of its terms has that head
    pub fcluster_by_head: Vec<((u8, i32), usize)>,
    /// Not in Pascal: the positions in `allowed_fcluster` of the other
    /// clusters (term a numeral or a locus), tried for every class
    pub fcluster_unkeyed: Vec<usize>,
    /// Not in Pascal: the positions in `allowed_ccluster` sorted by the
    /// radix (sort, adjusted number) of the cluster type; a class can only
    /// match a cluster when one of its types has that radix
    pub ccluster_by_radix: Vec<((u8, i32), usize)>,
    /// Not in Pascal: for each item of `allowed_ccluster`, the attributes
    /// (adjusted number, negation) of the lower cluster of its type and of
    /// its antecedent, sorted: each must be in the super cluster of a
    /// class the cluster matches
    pub ccluster_needs: Vec<Vec<(i32, u8)>>,
    /// gDependencies
    pub dependencies: Vec<Option<NatSet>>,
    /// ANEqStack
    pub an_eq_stack: NatSet,
    /// gANInstantiation: a unit global, never reset (for Top
    /// instantiations it keeps the last one set, possibly of an earlier
    /// Equate, as the dangling Pascal pointer does)
    pub an_instantiation: Option<Eval>,
}

/// Not in Pascal: the head (sort, adjusted number) of a functor, selector or
/// aggregate term, as InstantiateTerm compares them
fn head_key(tabs: &Tables, t: &Trm) -> Option<(u8, i32)> {
    match t.sort {
        IK_TRM_FUNCTOR => Some((t.sort, tabs.adjust_trm(t).0)),
        IK_TRM_SELECTOR | IK_TRM_AGGREG => Some((t.sort, t.func().0)),
        _ => None,
    }
}

fn cell(t: &Trm) -> &EqConstCell {
    match &t.kind {
        TrmKind::EqConst(c) => c,
        _ => panic!("TrmS[k].Term is not an EqConst"),
    }
}

// ---------------------------------------------------------------------
// The equality of the equalizer: terms with a TrmInfo are equal when the
// TrmInfos are

/// EqTrmLists
fn e_trm_lists(tabs: &Tables, l1: &[Trm], l2: &[Trm]) -> bool {
    for (a, b) in l1.iter().zip(l2) {
        if !e_trms(tabs, a, b) {
            return false;
        }
    }
    l1.len() == l2.len()
}

/// EqButLast (MizAssert 2000: both lists non-empty)
fn e_but_last(tabs: &Tables, l1: &[Trm], l2: &[Trm]) -> bool {
    assert!(!l1.is_empty() && !l2.is_empty(), "MizAssert 2000");
    let mut i = 0;
    while i + 1 < l1.len() && i + 1 < l2.len() {
        if !e_trms(tabs, &l1[i], &l2[i]) {
            return false;
        }
        i += 1;
    }
    l1.len() == l2.len()
}

/// EqAttrs
fn e_attrs(tabs: &Tables, a1: &Attr, a2: &Attr) -> bool {
    let (n1, l1) = tabs.adjust_attr(a1);
    let (n2, l2) = tabs.adjust_attr(a2);
    n1 == n2 && a1.neg == a2.neg && e_trm_lists(tabs, l1, l2)
}

/// EqTyps
fn e_typs(tabs: &Tables, t1: &Typ, t2: &Typ) -> bool {
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TYP_MODE => {
            let (n1, a1) = tabs.adjust_typ(t1);
            let (n2, a2) = tabs.adjust_typ(t2);
            n1 == n2
                && equal_clusters(t1, t2, |a, b| e_attrs(tabs, a, b))
                && e_trm_lists(tabs, a1, a2)
        }
        IK_TYP_STRUCT => {
            t1.mod_nr == t2.mod_nr
                && equal_clusters(t1, t2, |a, b| e_attrs(tabs, a, b))
                && e_trm_lists(tabs, &t1.args, &t2.args)
        }
        s => panic!("RunTimeError 2020: EqTyps of sort {s}"),
    }
}

/// SwitchArgs (and SwapArguments): a copy of the list with the
/// arguments at the positions fFirst and fSecond exchanged
pub(crate) fn switch_args(first: i32, second: i32, l: &[Trm]) -> TrmList {
    assert!(l.len() >= 2, "MizAssert 2345");
    let mut r = l.to_vec();
    let (f, s) = (first as usize, second as usize);
    assert!(
        f >= 1 && f <= r.len() && s >= 1 && s <= r.len(),
        "SwitchArgs: argument out of range"
    );
    r.swap(f - 1, s - 1);
    r
}

/// AdjustTrmList(ikFrmPred/ikTrmFunctor, nr, list): the arguments
/// without the superfluous ones
pub(crate) fn adjust_trm_list<'a>(
    tabs: &Tables,
    kind: ConstructorsKind,
    nr: i32,
    l: &'a [Trm],
) -> &'a [Trm] {
    let n = tabs.at(kind, nr).superfluous as usize;
    &l[n.min(l.len())..]
}

/// EqFrms
fn e_frms(tabs: &Tables, f1: &Frm, f2: &Frm) -> bool {
    if f1.sort != f2.sort {
        return false;
    }
    match (&f1.kind, &f2.kind, f1.sort) {
        (_, _, IK_FRM_NEG) => e_frms(tabs, f1.neg_arg(), f2.neg_arg()),
        (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }, IK_FRM_QUAL) => {
            e_trms(tabs, t1, t2) && e_typs(tabs, y1, y2)
        }
        (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }, IK_FRM_CONJ) => {
            c1.len() == c2.len() && c1.iter().zip(c2).all(|(a, b)| e_frms(tabs, a, b))
        }
        (_, _, IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED) => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            n1 == n2 && e_trm_lists(tabs, a1, a2)
        }
        (_, _, IK_FRM_ATTR) => {
            let (n1, a1) = tabs.adjust_attr_frm(f1);
            let (n2, a2) = tabs.adjust_attr_frm(f2);
            n1 == n2 && e_trm_lists(tabs, a1, a2)
        }
        (_, _, IK_FRM_PRED) => {
            let (n1, a1) = tabs.adjust_frm(f1);
            let (n2, a2) = tabs.adjust_frm(f2);
            if n1 != n2 {
                return false;
            }
            if e_trm_lists(tabs, a1, a2) {
                return true;
            }
            let (p1, args1) = f1.pred();
            let (p2, args2) = f2.pred();
            let c1 = tabs.at(ConstructorsKind::Predicate, p1);
            if c1.has_property(PropertyKind::Symmetry) {
                let l = switch_args(c1.first_arg, c1.second_arg, args1);
                let l1 = adjust_trm_list(tabs, ConstructorsKind::Predicate, p1, &l);
                e_trm_lists(tabs, l1, a2)
            } else {
                let c2 = tabs.at(ConstructorsKind::Predicate, p2);
                if c2.has_property(PropertyKind::Symmetry) {
                    let l = switch_args(c2.first_arg, c2.second_arg, args2);
                    let l1 = adjust_trm_list(tabs, ConstructorsKind::Predicate, p2, &l);
                    e_trm_lists(tabs, a1, l1)
                } else {
                    false
                }
            }
        }
        (
            FrmKind::Univ {
                typ: y1, scope: s1, ..
            },
            FrmKind::Univ {
                typ: y2, scope: s2, ..
            },
            IK_FRM_UNIV,
        ) => e_typs(tabs, y1, y2) && e_frms(tabs, s1, s2),
        (_, _, IK_FRM_VERUM | IK_FRM_THESIS | IK_ERROR) => true,
        (_, _, s) => panic!("RunTimeError 2021: EqFrms of sort {s}"),
    }
}

/// EqTrms: the TrmInfo of the first term decides when it is not 0 (only
/// EqConst terms carry one here: occurrence terms never come first)
fn e_trms(tabs: &Tables, t1: &Trm, t2: &Trm) -> bool {
    let i1 = trm_info(t1);
    if i1 != 0 {
        return i1 == trm_info(t2);
    }
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_NUMERAL => {
            t1.var_nr() == t2.var_nr()
        }
        IK_TRM_FUNCTOR => {
            let (n1, a1) = tabs.adjust_trm(t1);
            let (n2, a2) = tabs.adjust_trm(t2);
            n1 == n2 && e_trm_lists(tabs, a1, a2)
        }
        IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_AGGREG | IK_TRM_SELECTOR => {
            let (n1, a1) = t1.func();
            let (n2, a2) = t2.func();
            n1 == n2 && e_trm_lists(tabs, a1, a2)
        }
        IK_TRM_FRAENKEL => {
            let (
                TrmKind::Fraenkel {
                    lambda_args: l1,
                    scope: s1,
                    compr: c1,
                    ..
                },
                TrmKind::Fraenkel {
                    lambda_args: l2,
                    scope: s2,
                    compr: c2,
                    ..
                },
            ) = (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            if l1.len() != l2.len() {
                return false;
            }
            for (a, b) in l1.iter().zip(l2) {
                if !e_typs(tabs, a, b) {
                    return false;
                }
            }
            e_trms(tabs, s1, s2) && e_frms(tabs, c1, c2)
        }
        IK_TRM_CHOICE => {
            let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) = (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            e_typs(tabs, y1, y2)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2022: EqTrms of sort {s}"),
    }
}

/// MAttrCollection.GetAttr(nr, args): the attribute equal to (nr, args)
/// by CompAbsAttr
pub(crate) fn get_attr<'a>(
    tabs: &Tables,
    c: &'a AttrCollection,
    nr: i32,
    args: &[Trm],
) -> Option<&'a Attr> {
    if c.items.is_empty() {
        return None;
    }
    let (nr, args) = tabs.adjust_attr_parts(nr, args);
    let (found, i) = c.search_adjusted(tabs, nr, args);
    if found {
        Some(&c.items[i])
    } else {
        None
    }
}

/// IntRel.AssignPair through AddEquality: the pair ordered, nothing for
/// equal numbers
fn add_equality(r: &mut Vec<(i32, i32)>, l: i32, rr: i32) {
    if l == rr {
        return;
    }
    if l > rr {
        rel_assign(r, rr, l);
    } else {
        rel_assign(r, l, rr);
    }
}

// The arithmetic of ValRec

/// RatAdd
fn rat_add(a: &ValRec, b: &ValRec) -> ValRec {
    if a.determined && b.determined {
        ValRec::of(complex_add(&a.numeric_value, &b.numeric_value))
    } else {
        ValRec::undetermined()
    }
}

/// RatSub
fn rat_sub(a: &ValRec, b: &ValRec) -> ValRec {
    if a.determined && b.determined {
        ValRec::of(complex_sub(&a.numeric_value, &b.numeric_value))
    } else {
        ValRec::undetermined()
    }
}

/// RatSucc
fn rat_succ(a: &ValRec) -> ValRec {
    if a.determined && is_natural_number(&a.numeric_value) {
        rat_add(a, &ValRec::of(c_one()))
    } else {
        ValRec::undetermined()
    }
}

/// RatOpp
fn rat_opp(a: &ValRec) -> ValRec {
    if a.determined {
        ValRec::of(complex_neg(&a.numeric_value))
    } else {
        ValRec::undetermined()
    }
}

/// RatMult
fn rat_mult(a: &ValRec, b: &ValRec) -> ValRec {
    if a.determined && b.determined {
        ValRec::of(complex_mult(&a.numeric_value, &b.numeric_value))
    } else {
        ValRec::undetermined()
    }
}

/// RatInv
fn rat_inv(a: &ValRec) -> ValRec {
    if a.determined && !is_eq_with_int(&a.numeric_value, 0) {
        ValRec::of(complex_inv(&a.numeric_value))
    } else {
        ValRec::undetermined()
    }
}

fn both_integers(a: &ValRec, b: &ValRec) -> bool {
    a.determined
        && is_integer_number(&a.numeric_value)
        && b.determined
        && is_integer_number(&b.numeric_value)
}

/// IntDiv
fn int_div(a: &ValRec, b: &ValRec) -> ValRec {
    if !both_integers(a, b) {
        return ValRec::undetermined();
    }
    let mut v = ValRec::of(c_one());
    let (x, y) = (&a.numeric_value.re.num, &b.numeric_value.re.num);
    if is_eq_with_int(&b.numeric_value, 0) {
        v.numeric_value.re.num = "0".to_string();
    } else if compare_int_str(&mul(x, y), "0") >= 0 {
        v.numeric_value.re.num = diva(x, y);
    } else {
        let d = diva(x, y);
        if *x == mul(&d, y) {
            v.numeric_value.re.num = d;
        } else {
            v.numeric_value.re.num = sub(&d, "1");
        }
    }
    v
}

/// IntMod
fn int_mod(a: &ValRec, b: &ValRec) -> ValRec {
    if !both_integers(a, b) {
        return ValRec::undetermined();
    }
    let mut v = ValRec::of(c_one());
    if is_eq_with_int(&b.numeric_value, 0) {
        v.numeric_value.re.num = "0".to_string();
        v
    } else {
        let v = int_div(a, b);
        let v = rat_mult(&v, b);
        rat_sub(a, &v)
    }
}

/// IntGCD
fn int_gcd(a: &ValRec, b: &ValRec) -> ValRec {
    if !both_integers(a, b) {
        return ValRec::undetermined();
    }
    let mut v = ValRec::of(c_one());
    v.numeric_value.re.num = gcd(&a.numeric_value.re.num, &b.numeric_value.re.num);
    v
}

/// IntLCM
fn int_lcm(a: &ValRec, b: &ValRec) -> ValRec {
    if !both_integers(a, b) {
        return ValRec::undetermined();
    }
    let mut v = ValRec::of(c_one());
    v.numeric_value.re.num = lcm(&a.numeric_value.re.num, &b.numeric_value.re.num);
    v
}

// ---------------------------------------------------------------------
// Read-only walks with WithinTerm's order and limits (CheckBound,
// CheckForDConsts, CheckForClass)

pub(crate) fn visit_trm(t: &Trm, p: &mut dyn FnMut(&Trm)) {
    match t.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_IT => p(t),
        IK_TRM_NUMERAL | IK_ERROR => {}
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            visit_list(t.func().1, p)
        }
        IK_TRM_PRIV_FUNC => {
            let TrmKind::PrivFunc { args, exp, .. } = &t.kind else {
                unreachable!()
            };
            visit_list(args, p);
            visit_trm(exp, p);
        }
        IK_TRM_FRAENKEL => {
            let TrmKind::Fraenkel {
                lambda_args,
                scope,
                compr,
                ..
            } = &t.kind
            else {
                unreachable!()
            };
            for a in lambda_args {
                visit_typ(a, p);
            }
            visit_trm(scope, p);
            visit_frm(compr, p);
        }
        IK_TRM_CHOICE => {
            let TrmKind::Choice { typ } = &t.kind else {
                unreachable!()
            };
            visit_typ(typ, p);
        }
        s => panic!("RunTimeError 2053: WithinTrm of sort {s}"),
    }
}

fn visit_list(l: &[Trm], p: &mut dyn FnMut(&Trm)) {
    for t in l.iter().take(crate::limits::MAX_ELEM_NBR) {
        visit_trm(t, p);
    }
    assert!(l.len() < crate::limits::MAX_ELEM_NBR, "RunTimeError 2018");
}

fn visit_attrs(c: &AttrCollection, p: &mut dyn FnMut(&Trm)) {
    for a in &c.items {
        visit_list(&a.args, p);
    }
}

fn visit_typ(t: &Typ, p: &mut dyn FnMut(&Trm)) {
    visit_attrs(&t.lower, p);
    visit_attrs(&t.upper, p);
    if t.sort == IK_TYP_MODE || t.sort == IK_TYP_STRUCT {
        visit_list(&t.args, p);
    }
}

fn visit_frm(f: &Frm, p: &mut dyn FnMut(&Trm)) {
    match &f.kind {
        FrmKind::Qual { trm, typ } => {
            visit_trm(trm, p);
            visit_typ(typ, p);
        }
        FrmKind::Univ { typ, scope, .. } => {
            visit_typ(typ, p);
            visit_frm(scope, p);
        }
        FrmKind::Conj { conjuncts } => {
            for c in conjuncts {
                visit_frm(c, p);
            }
        }
        FrmKind::Bin { left, right } => {
            visit_frm(left, p);
            visit_frm(right, p);
        }
        FrmKind::Neg { arg } => visit_frm(arg, p),
        FrmKind::Pred { args, .. } => visit_list(args, p),
        FrmKind::LocPred { args, exp, .. } => {
            visit_list(args, p);
            visit_frm(exp, p);
        }
        FrmKind::Uniq => {}
        FrmKind::Flex {
            left_orig,
            right_orig,
            left_trm,
            right_trm,
            expansion,
        } => {
            visit_frm(left_orig, p);
            visit_frm(right_orig, p);
            visit_frm(expansion, p);
            visit_trm(left_trm, p);
            visit_trm(right_trm, p);
        }
    }
}

/// ThereAreBound after WithinTerm(fTrm, CheckBound)
fn there_are_bound(t: &Trm, bound_var_nbr: i32) -> bool {
    let mut found = false;
    visit_trm(t, &mut |x| {
        if x.sort == IK_TRM_BOUND && x.var_nr() <= bound_var_nbr {
            found = true;
        }
    });
    found
}

impl SortedOccs {
    /// MSortedList.Search (CompRdTrms): the item index, or Count
    fn search(&self, tabs: &Tables, occs: &[Occ], key: &Trm) -> (bool, usize) {
        let (found, i) = sorted_search(&self.index, |&k| {
            comp_rd_trms(tabs, &occs[self.items[k]].trm, key)
        });
        if found {
            (true, self.index[i])
        } else {
            (false, self.items.len())
        }
    }

    /// MSortedList.Insert
    fn insert(&mut self, tabs: &Tables, occs: &[Occ], occ: usize) {
        let key = &occs[occ].trm;
        let (found, i) = sorted_search(&self.index, |&k| {
            comp_rd_trms(tabs, &occs[self.items[k]].trm, key)
        });
        if !found {
            self.items.push(occ);
            self.index.insert(i, self.items.len() - 1);
        }
    }
}

/// The lists XXX works on, identified so that an insertion into
/// FuncTrmList does not change which list is meant (the Pascal code
/// holds the ChConstrObj)
#[derive(Clone, Copy)]
enum XList {
    Con(usize, i32),
    FrOper,
    Choice,
}

impl EqState {
    /// TrmS[k].Term^.TrmInfo
    fn root(&self, k: i32) -> usize {
        trm_info(&self.trm_s[k as usize].term) as usize
    }

    pub(crate) fn sc(&self, k: usize) -> &AttrCollection {
        self.trm_s[k]
            .super_cluster
            .as_ref()
            .expect("nil SuperCluster")
    }

    fn sc_mut(&mut self, k: usize) -> &mut AttrCollection {
        self.trm_s[k]
            .super_cluster
            .as_mut()
            .expect("nil SuperCluster")
    }

    /// TIntKeyCollection.Search
    fn con_search(&self, kind: usize, key: i32) -> Result<usize, usize> {
        self.func_trm_list[kind].binary_search_by_key(&key, |c| c.key)
    }

    /// The ChConstrObj with the key (it exists)
    fn con_terms(&self, kind: usize, key: i32) -> &Vec<usize> {
        let i = self.con_search(kind, key).expect("ConstrItem not found");
        &self.func_trm_list[kind][i].terms
    }

    /// ConCollection.AllocTerm
    fn alloc_term(&mut self, kind: usize, occ: usize) {
        let t = &self.occs[occ].trm;
        let key = match t.sort {
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_FREE_VAR
            | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL | IK_TRM_EQ_CONST => t.var_nr(),
            IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR
            | IK_TRM_SELECTOR => t.func().0,
            _ => return,
        };
        match self.con_search(kind, key) {
            Ok(i) => self.func_trm_list[kind][i].terms.push(occ),
            Err(i) => self.func_trm_list[kind].insert(
                i,
                ConItem {
                    key,
                    terms: vec![occ],
                },
            ),
        }
    }

    /// ConCollection.FindTerm
    fn find_term(&self, tabs: &Tables, kind: usize, t: &Trm) -> Option<usize> {
        let i = self.con_search(kind, t.func().0).ok()?;
        self.func_trm_list[kind][i]
            .terms
            .iter()
            .copied()
            .find(|&o| e_trms(tabs, t, &self.occs[o].trm))
    }

    fn push_occ(&mut self, trm_info: i32, trm: Trm) -> usize {
        self.occs.push(Occ {
            trm_info,
            trm,
            next: None,
        });
        self.occs.len() - 1
    }

    /// EqClass:=NewTrmList(occ, EqClass) of TrmS[k]
    fn prepend(&mut self, k: usize, occ: usize) {
        self.occs[occ].next = self.trm_s[k].eq_class;
        self.trm_s[k].eq_class = Some(occ);
    }

    fn xlist_len(&self, l: XList) -> usize {
        match l {
            XList::Con(kind, key) => self.con_terms(kind, key).len(),
            XList::FrOper => self.fr_oper.items.len(),
            XList::Choice => self.choice_term.items.len(),
        }
    }

    fn xlist_item(&self, l: XList, i: usize) -> usize {
        match l {
            XList::Con(kind, key) => self.con_terms(kind, key)[i],
            XList::FrOper => self.fr_oper.items[i],
            XList::Choice => self.choice_term.items[i],
        }
    }

    /// IsItEmptySet(TrmS[k].EqClass)
    fn is_it_empty_set(&self, tabs: &Tables, k: usize) -> bool {
        let mut l = self.trm_s[k].eq_class;
        while let Some(o) = l {
            let t = &self.occs[o].trm;
            if t.sort == IK_TRM_FUNCTOR && t.func().0 == tabs.rq(RQ_EMPTY_SET) {
                return true;
            }
            l = self.occs[o].next;
        }
        false
    }

    /// IsComplexNumber(TrmS[k].SuperCluster)
    fn is_complex_number(&self, tabs: &Tables, k: usize) -> bool {
        matches!(get_attr(tabs, self.sc(k), tabs.rq(RQ_COMPLEX), &[]), Some(a) if a.neg == 1)
    }

    /// TrmS[k].SuperCluster^.GetAttr(gBuiltIn[r], nil)^.fNeg
    pub(crate) fn attr_neg(&self, tabs: &Tables, k: usize, r: usize) -> Option<u8> {
        get_attr(tabs, self.sc(k), tabs.rq(r), &[]).map(|a| a.neg)
    }

    fn num(&self, k: i32) -> &ValRec {
        &self.trm_s[k as usize].num_value
    }
}

impl Kernel {
    pub(crate) fn set_contr(&mut self, i: i32) {
        self.eq.contr = i;
    }

    /// YEqClass: a new class with the member `t`; the slot
    fn y_eq_class(&mut self, t: Trm) -> usize {
        let eq = &mut self.eq;
        if eq.trm_nbr == MAX_TRM_NBR {
            eq.trm_ovfl = true;
        } else {
            eq.trm_nbr += 1;
        }
        let k = eq.trm_nbr as usize;
        let occ = eq.push_occ(k as i32, t);
        eq.eq_class_nbr += 1;
        let slot = TrmSlot {
            term: new_eq_const(eq.eq_class_nbr, k as i32),
            num_value: ValRec::undetermined(),
            polynomial_values: Vec::new(),
            eq_class: Some(occ),
            x_typ_class: vec![new_standard_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                self.tabs.rq(RQ_ANY),
                Vec::new(),
            )],
            super_cluster: Some(AttrCollection::new()),
        };
        if k < eq.trm_s.len() {
            // a TrmOvfl: the slot MaxTrmNbr is overwritten
            eq.trm_s[k] = slot;
        } else {
            eq.trm_s.push(slot);
        }
        occ
    }

    /// InsertType(fTyp, aTrmNr) (the type is consumed)
    fn insert_type(&mut self, mut f: Typ, k: usize) {
        loop {
            let n = self.eq.trm_s[k].x_typ_class.len();
            for z in 0..n {
                let tabs = &self.tabs;
                let x = &self.eq.trm_s[k].x_typ_class[z];
                if x.sort == f.sort && x.mod_nr == f.mod_nr && e_trm_lists(tabs, &x.args, &f.args) {
                    let eq = &mut self.eq;
                    if f.upper.is_subset_of(eq.sc(k), |a, b| e_attrs(tabs, a, b)) {
                        return;
                    }
                    let sc = eq.sc_mut(k);
                    for a in f.upper.items {
                        sc.insert(tabs, a);
                    }
                    if !sc.consistent {
                        self.set_contr(1);
                    }
                    return;
                }
            }
            self.y_type(&mut f);
            {
                let tabs = &self.tabs;
                let sc = self.eq.sc_mut(k);
                for a in f.upper.items.clone() {
                    sc.insert(tabs, a);
                }
                if !sc.consistent {
                    self.set_contr(2);
                }
            }
            f.lower.items.clear();
            f.upper.items.clear();
            self.eq.trm_s[k].x_typ_class.push(f.clone());
            if f.sort != IK_TYP_MODE || f.mod_nr == 1 {
                break;
            }
            f = self
                .tabs
                .widening(&f, self.bound_var_nbr)
                .expect("Widening: nil");
        }
        let mut l_count = self.eq.trm_s[k].x_typ_class.len();
        if f.sort == IK_TYP_STRUCT {
            loop {
                let prefixes = self
                    .tabs
                    .at(ConstructorsKind::StructMode, f.mod_nr)
                    .structure
                    .as_ref()
                    .expect("not a structure")
                    .prefixes
                    .clone();
                for p in &prefixes {
                    let mut l = inst_typ(p, &f.args, self.bound_var_nbr);
                    self.y_type(&mut l);
                    l.lower.items.clear();
                    l.upper.items.clear();
                    let tabs = &self.tabs;
                    let found = self.eq.trm_s[k].x_typ_class.iter().any(|x| {
                        x.sort == l.sort
                            && x.mod_nr == l.mod_nr
                            && e_trm_lists(tabs, &x.args, &l.args)
                    });
                    if !found {
                        self.eq.trm_s[k].x_typ_class.push(l);
                    }
                }
                if l_count >= self.eq.trm_s[k].x_typ_class.len() {
                    break;
                }
                f = self.eq.trm_s[k].x_typ_class[l_count].clone();
                l_count += 1;
            }
        }
    }

    /// YTermList
    fn y_term_list(&mut self, l: &mut [Trm]) {
        for t in l.iter_mut() {
            self.y_term(t);
        }
    }

    /// YType (YCluster of both clusters: the attributes are changed in
    /// place, the collections are not re-sorted)
    fn y_type(&mut self, t: &mut Typ) {
        for a in t.lower.items.iter_mut() {
            self.y_term_list(&mut a.args);
        }
        for a in t.upper.items.iter_mut() {
            self.y_term_list(&mut a.args);
        }
        self.y_term_list(&mut t.args);
    }

    /// YFormula
    fn y_formula(&mut self, f: &mut Frm) {
        let sort = f.sort;
        match (&mut f.kind, sort) {
            (FrmKind::Neg { arg }, IK_FRM_NEG) => self.y_formula(arg),
            (FrmKind::Conj { conjuncts }, IK_FRM_CONJ) => {
                for c in conjuncts.iter_mut() {
                    self.y_formula(c);
                }
            }
            (FrmKind::Univ { typ, scope, .. }, IK_FRM_UNIV) => {
                self.bound_var_nbr += 1;
                self.y_type(typ);
                self.y_formula(scope);
                self.bound_var_nbr -= 1;
            }
            (
                FrmKind::Pred { args, .. } | FrmKind::LocPred { args, .. },
                IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_ATTR | IK_FRM_PRED,
            ) => self.y_term_list(args),
            (FrmKind::Qual { trm, typ }, IK_FRM_QUAL) => {
                self.y_type(typ);
                self.y_term(trm);
            }
            (
                FrmKind::Flex {
                    left_orig,
                    right_orig,
                    expansion,
                    ..
                },
                IK_FRM_FLEX_CONJ,
            ) => {
                self.y_formula(left_orig);
                self.y_formula(right_orig);
                // PASCAL-ERROR 5 (PASCAL_ERRORS.md): in Pascal the line for
                // the expansion is commented out. Its ground terms are
                // terms of the original formulas, so no class is added.
                self.y_formula(expansion);
            }
            (_, IK_FRM_VERUM | IK_ERROR) => {}
            (_, s) => panic!("RunTimeError 2023: YFormula of sort {s}"),
        }
    }

    /// YArgList
    fn y_arg_list(&mut self, l: &mut [Trm]) -> bool {
        self.y_term_list(l);
        l.iter().all(|t| trm_info(t) != 0)
    }

    fn func_args_mut(t: &mut Trm) -> &mut TrmList {
        match &mut t.kind {
            TrmKind::Func { args, .. } | TrmKind::PrivFunc { args, .. } => args,
            _ => panic!("FuncArgs of a non-functor term"),
        }
    }

    /// The end of YTerm for a new class: AType:=CopyTrmType(fTrm),
    /// YType, InsertType, fTrm:=TrmS[..].Term
    fn y_term_tail(&mut self, t: &mut Trm, occ: usize) {
        let k = self.eq.occs[occ].trm_info as usize;
        let ot = self.eq.occs[occ].trm.clone();
        let mut a = self.copy_trm_type(&ot);
        self.y_type(&mut a);
        self.insert_type(a, k);
        *t = self.eq.trm_s[k].term.clone();
    }

    /// YTerm: the term replaced by the EqConst of its class (a new one if
    /// needed); bound variables, terms with bound variables and terms
    /// with such arguments are left
    pub fn y_term(&mut self, t: &mut Trm) {
        match t.sort {
            IK_TRM_BOUND | IK_TRM_EQ_CONST => {}
            IK_TRM_INF_CONST => {
                let nr = t.var_nr();
                if let Some(Some(d)) = self.eq.d_trm.get(nr as usize) {
                    *t = d.clone();
                    return;
                }
                let occ = self.y_eq_class(t.clone());
                let k = self.eq.occs[occ].trm_info as usize;
                // DTrm.AtInsert(VarNr, ..)
                let n = nr as usize;
                if self.eq.d_trm.len() <= n {
                    self.eq.d_trm.resize(n + 1, None);
                }
                self.eq.d_trm[n] = Some(self.eq.trm_s[k].term.clone());
                let cd = self.tabs.infer_const(nr);
                if cd.determined {
                    self.eq.trm_s[k].num_value = ValRec::of(cd.numeric_value.clone());
                }
                let mut a = copy_exp_typ(&self.tabs.infer_const(nr).typ);
                self.y_type(&mut a);
                self.insert_type(a, k);
                *t = self.eq.trm_s[k].term.clone();
            }
            IK_TRM_FUNCTOR => {
                let org = t.clone();
                if !self.y_arg_list(Self::func_args_mut(t)) {
                    return;
                }
                let l_arg_list1 = t.func().1.clone();
                let mut e_free = true;
                visit_trm(&org, &mut |x| {
                    if x.sort == IK_TRM_EQ_CONST {
                        e_free = false;
                    }
                });
                let a_type = if e_free {
                    self.round_up_trm_type(&org)
                } else {
                    self.copy_trm_type(&org)
                };
                let (l_func, l_arg_list) = {
                    let (n, a) = self.tabs.adjust_trm(t);
                    (n, a.to_vec())
                };
                if let Ok(i) = self.eq.con_search(K_FUNCTOR, l_func) {
                    let tabs = &self.tabs;
                    let eq = &self.eq;
                    for &o in &eq.func_trm_list[K_FUNCTOR][i].terms {
                        if e_trm_lists(tabs, &l_arg_list, eq.occs[o].trm.func().1) {
                            *t = eq.trm_s[eq.occs[o].trm_info as usize].term.clone();
                            return;
                        }
                    }
                }
                let ft = new_func_trm(l_func, l_arg_list.clone());
                let occ = self.y_eq_class(ft);
                let k = self.eq.occs[occ].trm_info as usize;
                self.eq.alloc_term(K_FUNCTOR, occ);
                let mut a_type = a_type;
                self.y_type(&mut a_type);
                self.insert_type(a_type, k);
                let mut comm: Option<usize> = None;
                let adj = self.tabs.adjusted_func_nr(&self.eq.occs[occ].trm);
                if self.rev_req[adj as usize] == RQ_ZERO_NUMBER {
                    self.eq.trm_s[k].num_value = ValRec::of(c_zero());
                }
                let org_nr = org.func().0;
                let c = self.tabs.at(ConstructorsKind::Functor, org_nr);
                if c.has_property(PropertyKind::Commutativity) {
                    let l_comm_trm =
                        new_func_trm(org_nr, switch_args(c.first_arg, c.second_arg, &l_arg_list1));
                    let (l_func1, l_arg_list2) = self.tabs.adjust_trm(&l_comm_trm);
                    let l_comm_trm1 = new_func_trm(l_func1, l_arg_list2.to_vec());
                    // PASCAL-ERROR 11 (PASCAL_ERRORS.md): Pascal gives it the
                    // current TrmNbr, which InsertType may have raised, so
                    // that the term gets into the class of another term
                    let o2 = self.eq.push_occ(k as i32, l_comm_trm1);
                    // TrmS[..].EqClass^.NextTrm:=NewTrmList(lCommTrm1,nil)
                    let head = self.eq.trm_s[k].eq_class.expect("nil EqClass");
                    self.eq.occs[head].next = Some(o2);
                    comm = Some(o2);
                }
                if let Some(o2) = comm {
                    self.eq.alloc_term(K_FUNCTOR, o2);
                }
                *t = self.eq.trm_s[k].term.clone();
            }
            IK_TRM_SCH_FUNC => {
                if !self.y_arg_list(Self::func_args_mut(t)) {
                    return;
                }
                let occ = self.y_eq_class(t.clone());
                self.y_term_tail(t, occ);
            }
            IK_TRM_PRIV_FUNC => {
                if !self.y_arg_list(Self::func_args_mut(t)) {
                    return;
                }
                let occ = self.y_eq_class(t.clone());
                self.eq.alloc_term(K_PRIV_FUNC, occ);
                self.y_term_tail(t, occ);
            }
            IK_TRM_AGGREG => {
                if !self.y_arg_list(Self::func_args_mut(t)) {
                    return;
                }
                let nr = t.func().0;
                if let Ok(i) = self.eq.con_search(K_AGGREG, nr) {
                    let tabs = &self.tabs;
                    let eq = &self.eq;
                    for &o in &eq.func_trm_list[K_AGGREG][i].terms {
                        if e_trm_lists(tabs, t.func().1, eq.occs[o].trm.func().1) {
                            *t = eq.trm_s[eq.occs[o].trm_info as usize].term.clone();
                            return;
                        }
                    }
                }
                let occ = self.y_eq_class(t.clone());
                self.eq.alloc_term(K_AGGREG, occ);
                self.y_term_tail(t, occ);
            }
            IK_TRM_SELECTOR => {
                if !self.y_arg_list(Self::func_args_mut(t)) {
                    return;
                }
                if let Some(o) = self.eq.find_term(&self.tabs, K_SELECTOR, t) {
                    *t = self.eq.trm_s[self.eq.occs[o].trm_info as usize]
                        .term
                        .clone();
                    return;
                }
                let occ = self.y_eq_class(t.clone());
                self.eq.alloc_term(K_SELECTOR, occ);
                self.y_term_tail(t, occ);
            }
            IK_TRM_FRAENKEL => {
                let l_bvn = self.bound_var_nbr;
                {
                    let TrmKind::Fraenkel {
                        lambda_args,
                        scope,
                        compr,
                        ..
                    } = &mut t.kind
                    else {
                        unreachable!()
                    };
                    for a in lambda_args.iter_mut() {
                        self.bound_var_nbr += 1;
                        self.y_type(a);
                    }
                    self.y_term(scope);
                    self.y_formula(compr);
                }
                self.bound_var_nbr = l_bvn;
                let b = there_are_bound(t, self.bound_var_nbr);
                // MizAssert(2027, ThereAreBound): closed Fraenkel terms
                // were replaced by inferred constants; the rest of the
                // Pascal case is not reached
                assert!(b, "MizAssert 2027");
            }
            IK_TRM_CHOICE => {
                {
                    let TrmKind::Choice { typ } = &mut t.kind else {
                        unreachable!()
                    };
                    self.y_type(typ);
                }
                if there_are_bound(t, self.bound_var_nbr) {
                    return;
                }
                let (found, ii) = self.eq.choice_term.search(&self.tabs, &self.eq.occs, t);
                if found {
                    let o = self.eq.choice_term.items[ii];
                    *t = self.eq.trm_s[self.eq.occs[o].trm_info as usize]
                        .term
                        .clone();
                    return;
                }
                let occ = self.y_eq_class(t.clone());
                let eq = &mut self.eq;
                eq.choice_term.insert(&self.tabs, &eq.occs, occ);
                self.y_term_tail(t, occ);
            }
            s => panic!("RunTimeError 2024: YTerm of sort {s}"),
        }
    }

    /// YYTerm(fTrm, fi): the term (consumed) joins the class of the slot
    /// `fi`, or `fi` becomes the slot of the class it is already in
    fn y_y_term(&mut self, mut t: Trm, fi: &mut i32) {
        let mut l_func = 0;
        let mut l_arg_list: TrmList = Vec::new();
        let mut comm: Option<(i32, TrmList)> = None;
        match t.sort {
            IK_TRM_NUMERAL => {
                let v = t.var_nr();
                for ii in 1..=self.eq.trm_nbr as usize {
                    let s = &self.eq.trm_s[ii];
                    if s.eq_class.is_some()
                        && s.num_value.determined
                        && is_eq_with_int(&s.num_value.numeric_value, v)
                    {
                        *fi = trm_info(&s.term);
                        return;
                    }
                }
            }
            IK_TRM_FUNCTOR => {
                self.y_term_list(Self::func_args_mut(&mut t));
                let nr = t.func().0;
                let c = self.tabs.at(ConstructorsKind::Functor, nr);
                if c.has_property(PropertyKind::Commutativity) {
                    let l_comm_trm =
                        new_func_trm(nr, switch_args(c.first_arg, c.second_arg, t.func().1));
                    let (n1, a1) = self.tabs.adjust_trm(&l_comm_trm);
                    comm = Some((n1, a1.to_vec()));
                }
                let (n, a) = self.tabs.adjust_trm(&t);
                l_func = n;
                l_arg_list = a.to_vec();
                if let Ok(i) = self.eq.con_search(K_FUNCTOR, l_func) {
                    let tabs = &self.tabs;
                    let eq = &self.eq;
                    for &o in &eq.func_trm_list[K_FUNCTOR][i].terms {
                        let args = eq.occs[o].trm.func().1;
                        if e_trm_lists(tabs, &l_arg_list, args) {
                            *fi = eq.occs[o].trm_info;
                            return;
                        }
                        if let Some((_, a1)) = &comm {
                            if e_trm_lists(tabs, a1, args) {
                                *fi = eq.occs[o].trm_info;
                                return;
                            }
                        }
                    }
                }
            }
            IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR => {
                self.y_term_list(Self::func_args_mut(&mut t));
                let kind = match t.sort {
                    IK_TRM_SCH_FUNC => K_SCH_FUNC,
                    IK_TRM_PRIV_FUNC => K_PRIV_FUNC,
                    _ => K_SELECTOR,
                };
                if let Some(o) = self.eq.find_term(&self.tabs, kind, &t) {
                    *fi = self.eq.occs[o].trm_info;
                    return;
                }
            }
            IK_TRM_AGGREG => {
                self.y_term_list(Self::func_args_mut(&mut t));
                let nr = t.func().0;
                if let Ok(i) = self.eq.con_search(K_AGGREG, nr) {
                    let base = self
                        .tabs
                        .at(ConstructorsKind::Aggregate, nr)
                        .aggregate
                        .as_ref()
                        .expect("not an aggregate")
                        .aggreg_base as usize;
                    let tabs = &self.tabs;
                    let eq = &self.eq;
                    for &o in &eq.func_trm_list[K_AGGREG][i].terms {
                        let (a1, a2) = (t.func().1, eq.occs[o].trm.func().1);
                        assert!(
                            a1.len() >= base && a2.len() >= base,
                            "YYTerm: nil dereference"
                        );
                        if e_trm_lists(tabs, &a1[base..], &a2[base..]) {
                            *fi = eq.occs[o].trm_info;
                            return;
                        }
                    }
                }
            }
            IK_TRM_FRAENKEL => {
                let n;
                {
                    let TrmKind::Fraenkel {
                        lambda_args,
                        scope,
                        compr,
                        ..
                    } = &mut t.kind
                    else {
                        unreachable!()
                    };
                    n = lambda_args.len() as i32;
                    for a in lambda_args.iter_mut() {
                        self.bound_var_nbr += 1;
                        self.y_type(a);
                    }
                    self.y_term(scope);
                    self.y_formula(compr);
                }
                self.bound_var_nbr -= n;
                if there_are_bound(&t, self.bound_var_nbr) {
                    return;
                }
                let bvn = self.bound_var_nbr;
                within_trm(&mut t, &mut |x| ch_change_bound(x, bvn));
                let (found, ii) = self.eq.fr_oper.search(&self.tabs, &self.eq.occs, &t);
                if found {
                    *fi = self.eq.occs[self.eq.fr_oper.items[ii]].trm_info;
                    return;
                }
            }
            IK_TRM_CHOICE => {
                {
                    let TrmKind::Choice { typ } = &mut t.kind else {
                        unreachable!()
                    };
                    self.y_type(typ);
                }
                let (found, ii) = self.eq.choice_term.search(&self.tabs, &self.eq.occs, &t);
                if found {
                    *fi = self.eq.occs[self.eq.choice_term.items[ii]].trm_info;
                    return;
                }
            }
            IK_TRM_INF_CONST | IK_TRM_CONSTANT => return,
            s => panic!("RunTimeError 2026: YYTerm of sort {s}"),
        }
        let r = self.eq.root(*fi);
        match t.sort {
            IK_TRM_NUMERAL => {
                let v = t.var_nr();
                let nv = &mut self.eq.trm_s[r].num_value;
                if !nv.determined {
                    *nv = ValRec::of(int_to_complex(v));
                } else if !is_eq_with_int(&nv.numeric_value, v) {
                    self.set_contr(3);
                }
            }
            IK_TRM_FUNCTOR => {
                let i_nr = self.tabs.adjusted_func_nr(&t) as usize;
                if self.rev_req[i_nr] == RQ_IMAGINARY_UNIT {
                    self.eq.trm_s[r].num_value = ValRec::of(c_im_unit());
                }
                if self.rev_req[i_nr] == RQ_ZERO_NUMBER {
                    self.eq.trm_s[r].num_value = ValRec::of(c_zero());
                }
                let o = self.eq.push_occ(*fi, new_func_trm(l_func, l_arg_list));
                self.eq.alloc_term(K_FUNCTOR, o);
                if let Some((n1, a1)) = comm {
                    let o2 = self.eq.push_occ(*fi, new_func_trm(n1, a1));
                    self.eq.prepend(r, o2);
                    self.eq.alloc_term(K_FUNCTOR, o2);
                }
                self.eq.prepend(r, o);
            }
            sort => {
                let o = self.eq.push_occ(*fi, t);
                self.eq.prepend(r, o);
                match sort {
                    IK_TRM_SCH_FUNC => self.eq.alloc_term(K_SCH_FUNC, o),
                    IK_TRM_PRIV_FUNC => self.eq.alloc_term(K_PRIV_FUNC, o),
                    IK_TRM_SELECTOR => self.eq.alloc_term(K_SELECTOR, o),
                    IK_TRM_AGGREG => self.eq.alloc_term(K_AGGREG, o),
                    IK_TRM_FRAENKEL => {
                        let eq = &mut self.eq;
                        eq.fr_oper.insert(&self.tabs, &eq.occs, o);
                    }
                    IK_TRM_CHOICE => {
                        let eq = &mut self.eq;
                        eq.choice_term.insert(&self.tabs, &eq.occs, o);
                    }
                    _ => {}
                }
            }
        }
    }

    // -----------------------------------------------------------------
    // Polynomial values

    /// SubstituteVariable(aVar, aTerm, aSubst)
    fn substitute_variable(&mut self, a_var: i32, a_term: &Polynomial, subst: &mut NatSet) -> bool {
        if a_term.has_the_variable(a_var) {
            return false;
        }
        let mut res = false;
        let l_var = self.eq.root(a_var);
        for t in 1..=self.eq.trm_nbr as usize {
            if t == l_var || self.eq.trm_s[t].eq_class.is_none() {
                continue;
            }
            let mut l_pv = Vec::new();
            let mut i = 0;
            while i < self.eq.trm_s[t].polynomial_values.len() {
                if self.eq.trm_s[t].polynomial_values[i].has_the_variable(a_var) {
                    let s = &mut self.eq.trm_s[t];
                    s.polynomial_values[i].insert_value(a_var, a_term);
                    if s.polynomial_values[i].is_numeric() {
                        if !s.num_value.determined {
                            subst.insert_elem(t as i32);
                            s.num_value.determined = true;
                            if let Some(v) = s.polynomial_values[i].get_numeric() {
                                s.num_value.numeric_value = v;
                            }
                        } else if !s.polynomial_values[i]
                            .is_numeric_equal_with(&s.num_value.numeric_value)
                        {
                            self.set_contr(4);
                        }
                    }
                    l_pv.push(self.eq.trm_s[t].polynomial_values.remove(i));
                    res = true;
                } else {
                    i += 1;
                }
            }
            for p in l_pv {
                sorted_insert(
                    &mut self.eq.trm_s[t].polynomial_values,
                    p,
                    std_compare_polynomials,
                );
            }
        }
        res
    }

    /// SubstitutePendingVars
    fn substitute_pending_vars(&mut self, pending: &mut NatSet) {
        while pending.count() > 0 {
            let k = self.eq.root(pending.items[0]);
            pending.at_delete(0);
            assert!(self.eq.trm_s[k].eq_class.is_some(), "MizAssert 3453");
            if self.eq.trm_s[k].polynomial_values.len() == 1 {
                let p = self.eq.trm_s[k].polynomial_values[0].clone();
                self.substitute_variable(k as i32, &p, pending);
            }
        }
        loop {
            for t in 1..=self.eq.trm_nbr as usize {
                let s = &self.eq.trm_s[t];
                if s.eq_class.is_some() && s.num_value.determined && s.polynomial_values.len() == 1
                {
                    pending.insert_elem(t as i32);
                }
            }
            let mut l_subst = false;
            while pending.count() > 0 {
                let k = self.eq.root(pending.items[0]);
                pending.at_delete(0);
                assert!(self.eq.trm_s[k].eq_class.is_some(), "MizAssert 3453");
                if self.eq.trm_s[k].polynomial_values.len() == 1 {
                    let p = self.eq.trm_s[k].polynomial_values[0].clone();
                    if self.substitute_variable(k as i32, &p, pending) {
                        l_subst = true;
                    }
                }
            }
            if !l_subst {
                break;
            }
        }
    }

    /// UnionTrms(fEqNr1, fEqNr2): the classes of the two slots merged
    /// into the one with the smaller number
    pub fn union_trms(&mut self, n1: i32, n2: i32) {
        let mut a = self.eq.root(n1);
        let mut b = self.eq.root(n2);
        if a == b {
            return;
        }
        if a < b {
            std::mem::swap(&mut a, &mut b);
        }
        self.eq.clash = true;
        if self.eq.trm_s[a].num_value.determined {
            if self.eq.trm_s[b].num_value.determined {
                if !are_eq_complex(
                    &self.eq.trm_s[a].num_value.numeric_value,
                    &self.eq.trm_s[b].num_value.numeric_value,
                ) {
                    self.set_contr(5);
                    return;
                }
            } else {
                self.eq.trm_s[b].num_value = self.eq.trm_s[a].num_value.clone();
            }
        }
        // the members of the class `a` relabelled
        let mut l = self.eq.trm_s[a].eq_class;
        while let Some(o) = l {
            let ti = self.eq.occs[o].trm_info as usize;
            cell(&self.eq.trm_s[ti].term).trm_info.set(b as i32);
            l = self.eq.occs[o].next;
        }
        let mut last = self.eq.trm_s[b].eq_class.expect("LastElem(nil)");
        while let Some(n) = self.eq.occs[last].next {
            last = n;
        }
        self.eq.occs[last].next = self.eq.trm_s[a].eq_class.take();
        {
            let tabs = &self.tabs;
            let eq = &mut self.eq;
            let mut lc = AttrCollection::new();
            for x in eq.sc(b).items.clone() {
                lc.insert(tabs, x);
            }
            for x in eq.sc(a).items.clone() {
                lc.insert(tabs, x);
            }
            eq.trm_s[b].super_cluster = Some(lc);
        }
        if !self.eq.sc(b).consistent {
            self.set_contr(6);
        }
        self.eq.trm_s[a].super_cluster = None;
        let types = std::mem::take(&mut self.eq.trm_s[a].x_typ_class);
        for ty in types {
            self.insert_type(ty, b);
        }
        let pv = std::mem::take(&mut self.eq.trm_s[a].polynomial_values);
        for p in pv {
            sorted_insert(
                &mut self.eq.trm_s[b].polynomial_values,
                p,
                std_compare_polynomials,
            );
        }
        if self.eq.trm_s[b].polynomial_values.len() == 2 {
            let mut pending = NatSet::default();
            let pvs = &mut self.eq.trm_s[b].polynomial_values;
            let i = pvs[0].is_variable();
            let j = pvs[1].is_variable();
            let var = if i > 0 {
                if j > 0 && i < j {
                    pvs.remove(1);
                    Some(j)
                } else {
                    pvs.remove(0);
                    Some(i)
                }
            } else if j > 0 {
                pvs.remove(1);
                Some(j)
            } else {
                None
            };
            if let Some(v) = var {
                let p = self.eq.trm_s[b].polynomial_values[0].clone();
                self.substitute_variable(v, &p, &mut pending);
            }
            self.substitute_pending_vars(&mut pending);
        }
    }

    /// ProcessLinearEquations(aEquals, aPolynomials): aPolynomials is not
    /// used by Equate and is dropped
    fn process_linear_equations(&mut self, equals: &mut Vec<(i32, i32)>) {
        if equals.is_empty() {
            return;
        }
        let mut l_polynomials: Vec<Polynomial> = Vec::new();
        for &(x, y) in equals.iter() {
            let (rx, ry) = (self.eq.root(x), self.eq.root(y));
            if !self.eq.trm_s[rx].polynomial_values.is_empty()
                && !self.eq.trm_s[ry].polynomial_values.is_empty()
            {
                let p = diff_polynomials(
                    &self.eq.trm_s[rx].polynomial_values[0],
                    &self.eq.trm_s[ry].polynomial_values[0],
                );
                if p.is_numeric() {
                    if !p.is_numeric_equal_with(&c_zero()) {
                        self.set_contr(7);
                        return;
                    }
                } else {
                    sorted_insert(&mut l_polynomials, p, compare_polynomials);
                }
            }
        }
        if l_polynomials.is_empty() {
            return;
        }
        // lVariables: MSortedList of monomials (CompareMonomials)
        let mut var_items: Vec<Monomial> = Vec::new();
        let mut var_index: Vec<usize> = Vec::new();
        let var_search =
            |items: &Vec<Monomial>, index: &Vec<usize>, m: &Monomial| -> (bool, usize) {
                let (found, i) = sorted_search(index, |&k| compare_monomials(&items[k], m));
                if found {
                    (true, index[i])
                } else {
                    (false, items.len())
                }
            };
        let mut l_equations: Vec<Polynomial> = Vec::new();
        for p in &l_polynomials {
            let mut l_eq = Polynomial::new();
            for m in &p.items {
                if m.is_numeric() {
                    l_eq.insert(Monomial::new(m.coef.clone()));
                } else {
                    let mut lm = Monomial::new(c_one());
                    lm.pp = m.pp.clone();
                    let (found, l) = var_search(&var_items, &var_index, &lm);
                    if !found {
                        let (_, i) =
                            sorted_search(&var_index, |&k| compare_monomials(&var_items[k], &lm));
                        var_items.push(lm);
                        var_index.insert(i, var_items.len() - 1);
                    }
                    l_eq.insert(Monomial::new_var(m.coef.clone(), l as i32));
                }
            }
            sorted_insert(&mut l_equations, l_eq, compare_polynomials);
        }
        if let Some(c) = gauss_elimination(&mut l_equations) {
            self.set_contr(c);
        }
        if self.eq.contr > 0 {
            return;
        }
        let mut a_polynomials: Vec<Polynomial> = Vec::new();
        for e in &l_equations {
            let mut lp = Polynomial::new();
            for m in &e.items {
                if m.is_numeric() {
                    lp.insert(Monomial::new(m.coef.clone()));
                } else {
                    let l_var = m.pp[0].0;
                    let mut lm = var_items[l_var as usize].clone();
                    lm.coef = m.coef.clone();
                    lp.insert(lm);
                }
            }
            a_polynomials.push(lp);
        }
        drop(a_polynomials);
        let trm_nbr = self.eq.trm_nbr as usize;
        for t1 in 1..=trm_nbr {
            if self.eq.trm_s[t1].eq_class.is_none()
                || self.eq.trm_s[t1].polynomial_values.is_empty()
            {
                continue;
            }
            for t2 in t1 + 1..=trm_nbr {
                if self.eq.trm_s[t2].eq_class.is_none()
                    || self.eq.trm_s[t2].polynomial_values.is_empty()
                    || equals.binary_search(&(t1 as i32, t2 as i32)).is_ok()
                    || equals.binary_search(&(t2 as i32, t1 as i32)).is_ok()
                {
                    continue;
                }
                'next_t2: for i1 in 0..self.eq.trm_s[t1].polynomial_values.len() {
                    for i2 in 0..self.eq.trm_s[t2].polynomial_values.len() {
                        let p = diff_polynomials(
                            &self.eq.trm_s[t1].polynomial_values[i1],
                            &self.eq.trm_s[t2].polynomial_values[i2],
                        );
                        let mut l_eq = Polynomial::new();
                        let mut missing = false;
                        for m in &p.items {
                            if m.is_numeric() {
                                l_eq.insert(Monomial::new(m.coef.clone()));
                            } else {
                                let mut lm = Monomial::new(c_one());
                                lm.pp = m.pp.clone();
                                let (found, l) = var_search(&var_items, &var_index, &lm);
                                if !found {
                                    missing = true;
                                    break;
                                }
                                l_eq.insert(Monomial::new_var(m.coef.clone(), l as i32));
                            }
                        }
                        if missing {
                            continue;
                        }
                        if l_eq.is_numeric() {
                            if l_eq.is_numeric_equal_with(&c_zero()) {
                                add_equality(equals, t1 as i32, t2 as i32);
                                break 'next_t2;
                            }
                            continue;
                        }
                        let l_eq = linear_equation_reduce(l_eq, &l_equations);
                        if l_eq.is_numeric() && l_eq.is_numeric_equal_with(&c_zero()) {
                            add_equality(equals, t1 as i32, t2 as i32);
                            break 'next_t2;
                        }
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------
    // The attributes of the classes from the clusters (RoundUpSuperCluster)

    /// CheckForDConsts: an inferred constant without a class
    fn check_for_d_consts(&self, a: &Attr) -> bool {
        if a.args.is_empty() {
            return false;
        }
        let mut found = false;
        visit_list(&a.args, &mut |t| {
            if !found && t.sort == IK_TRM_INF_CONST {
                let nr = t.var_nr();
                if nr > self.eq.d_trm.len() as i32 - 1 || self.eq.d_trm[nr as usize].is_none() {
                    found = true;
                }
            }
        });
        found
    }

    /// AllowedAttributeInCluster
    fn allowed_attribute_in_cluster(&self, c: &AttrCollection) -> AttrCollection {
        if !c.consistent {
            return self.allowed_attribute_in_cluster_slow(c);
        }
        // `c` is sorted (CompAbsAttr) without duplicates, so inserting its
        // kept attributes one by one only appends them: filter in order.
        let mut r = AttrCollection::new();
        r.items = c
            .items
            .iter()
            .filter(|a| !self.check_for_d_consts(a))
            .cloned()
            .collect();
        #[cfg(feature = "verify-fast-paths")]
        {
            let slow = self.allowed_attribute_in_cluster_slow(c);
            assert!(
                slow.consistent == r.consistent
                    && slow.items.len() == r.items.len()
                    && slow
                        .items
                        .iter()
                        .zip(&r.items)
                        .all(
                            |(x, y)| crate::correl::attr_equals(&self.tabs, x, y) && x.neg == y.neg
                        ),
                "allowed_attribute_in_cluster fast path differs"
            );
        }
        r
    }

    /// AllowedAttributeInCluster as in Pascal (Insert of each kept attribute)
    fn allowed_attribute_in_cluster_slow(&self, c: &AttrCollection) -> AttrCollection {
        let mut r = AttrCollection::new();
        for a in &c.items {
            if !self.check_for_d_consts(a) {
                r.insert(&self.tabs, a.clone());
            }
        }
        r
    }

    /// Not in Pascal: AllowedAttributeInCluster(c) is `c` itself (None),
    /// or the part of it that is kept (Some; empty when nothing is kept)
    fn allowed_part(&self, c: &AttrCollection) -> Option<AttrCollection> {
        if c.consistent && !c.items.iter().any(|a| self.check_for_d_consts(a)) {
            #[cfg(feature = "verify-fast-paths")]
            {
                let slow = self.allowed_attribute_in_cluster_slow(c);
                assert!(
                    slow.consistent && slow.items.len() == c.items.len(),
                    "allowed_part"
                );
            }
            None
        } else {
            Some(self.allowed_attribute_in_cluster(c))
        }
    }

    /// InitAllowedClusters
    fn init_allowed_clusters(&mut self) {
        for anj in 0..self.conditional_cluster.items.len() {
            let cc = self.conditional_cluster.items[anj].clone();
            let l = self.allowed_part(&cc.consequent.upper.borrow());
            let empty = match &l {
                Some(l) => l.items.is_empty(),
                None => cc.consequent.upper.borrow().items.is_empty(),
            };
            if !empty {
                let pos = self.eq.allowed_ccluster.len();
                let radix = (
                    cc.cluster_type.sort,
                    self.tabs.adjust_typ(&cc.cluster_type).0,
                );
                self.eq.ccluster_by_radix.push((radix, pos));
                let mut needs: Vec<(i32, u8)> = (cc.cluster_type.lower.items.iter())
                    .chain(&cc.antecedent.items)
                    .map(|a| (self.tabs.adjusted_attr_nr(a), a.neg))
                    .collect();
                needs.sort_unstable();
                needs.dedup();
                self.eq.ccluster_needs.push(needs);
                self.eq.allowed_ccluster.push((anj, l.map(Rc::new)));
            }
        }
        self.eq.ccluster_by_radix.sort_unstable();
        for anj in 0..self.functor_cluster.items.len() {
            let fc = self.functor_cluster.items[anj].clone();
            let l = self.allowed_part(&fc.consequent.upper.borrow());
            let empty = match &l {
                Some(l) => l.items.is_empty(),
                None => fc.consequent.upper.borrow().items.is_empty(),
            };
            if !empty {
                let pos = self.eq.allowed_fcluster.len();
                match head_key(&self.tabs, &fc.cluster_term) {
                    Some(k) => self.eq.fcluster_by_head.push((k, pos)),
                    None => self.eq.fcluster_unkeyed.push(pos),
                }
                self.eq.allowed_fcluster.push((anj, l.map(Rc::new)));
            }
        }
        self.eq.fcluster_by_head.sort_unstable();
    }

    /// Not in Pascal: the positions in `allowed_ccluster` of the clusters
    /// whose type has the radix of a type of the class `enr`, in increasing
    /// order. InstantiateRadixType gives nothing for the other clusters.
    fn ccluster_candidates(&self, enr: usize) -> Vec<usize> {
        let eq = &self.eq;
        let root = eq.root(enr as i32);
        let mut keys: Vec<(u8, i32)> = Vec::new();
        for x in &eq.trm_s[root].x_typ_class {
            let k = (x.sort, self.tabs.adjust_typ(x).0);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let mut r = Vec::new();
        let idx = &eq.ccluster_by_radix;
        for k in keys {
            let start = idx.partition_point(|(x, _)| *x < k);
            r.extend(
                idx[start..]
                    .iter()
                    .take_while(|(x, _)| *x == k)
                    .map(|&(_, p)| p),
            );
        }
        r.sort_unstable();
        r
    }

    /// Not in Pascal: the attributes (adjusted number, negation) of the
    /// super cluster of `enr`, sorted, as InstantiateAttr compares them
    fn sc_attr_keys(&self, enr: usize) -> Vec<(i32, u8)> {
        let mut r: Vec<(i32, u8)> = (self.eq.sc(enr).items.iter())
            .map(|a| (self.tabs.adjusted_attr_nr(a), a.neg))
            .collect();
        r.sort_unstable();
        r
    }

    /// Not in Pascal: the positions in `allowed_fcluster` of the clusters
    /// whose term can match a term of the class `enr`, in increasing order.
    /// InstantiateTerm of the term of a class gives nothing for the other
    /// clusters: their term has another head than every term of the class.
    fn fcluster_candidates(&self, enr: usize) -> Vec<usize> {
        let eq = &self.eq;
        let etrm = &eq.trm_s[enr].term;
        if etrm.sort != IK_TRM_EQ_CONST {
            return (0..eq.allowed_fcluster.len()).collect();
        }
        let root = eq.root(trm_info(etrm));
        let mut keys: Vec<(u8, i32)> = Vec::new();
        let mut l = eq.trm_s[root].eq_class;
        while let Some(o) = l {
            if let Some(k) = head_key(&self.tabs, &eq.occs[o].trm) {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            l = eq.occs[o].next;
        }
        let mut r = eq.fcluster_unkeyed.clone();
        let idx = &eq.fcluster_by_head;
        for k in keys {
            let start = idx.partition_point(|(x, _)| *x < k);
            r.extend(
                idx[start..]
                    .iter()
                    .take_while(|(x, _)| *x == k)
                    .map(|&(_, p)| p),
            );
        }
        r.sort_unstable();
        r
    }

    /// DependsOn(x, y): the class x refers to the class y
    #[cfg(feature = "verify-fast-paths")]
    fn depends_on(&self, x: usize, y: usize) -> bool {
        let eq = &self.eq;
        if eq.trm_s[x].eq_class.is_none() || eq.trm_s[y].eq_class.is_none() {
            return false;
        }
        let found = std::cell::Cell::new(false);
        let mut check = |t: &Trm| {
            if !found.get() && t.sort == IK_TRM_EQ_CONST && eq.root(trm_info(t)) == y {
                found.set(true);
            }
        };
        let mut l = eq.trm_s[x].eq_class;
        while let Some(o) = l {
            visit_trm(&eq.occs[o].trm, &mut check);
            l = eq.occs[o].next;
        }
        if !found.get() {
            for t in &eq.trm_s[x].x_typ_class {
                visit_typ(t, &mut check);
            }
        }
        if !found.get() {
            visit_attrs(eq.sc(x), &mut check);
        }
        found.get()
    }

    /// Not in Pascal: the classes y with DependsOn(x, y), increasing; one
    /// walk of the class x instead of one for every y. Only the super
    /// cluster of a class changes while the clusters are rounded up, so
    /// the list of x is renewed after a round-up of x.
    fn class_refs(&self, x: usize) -> Vec<usize> {
        let eq = &self.eq;
        let mut r: Vec<usize> = Vec::new();
        if eq.trm_s[x].eq_class.is_none() {
            return r;
        }
        let n = eq.trm_nbr as usize;
        let mut add = |t: &Trm| {
            if t.sort == IK_TRM_EQ_CONST {
                let y = eq.root(trm_info(t));
                if (1..=n).contains(&y) && eq.trm_s[y].eq_class.is_some() {
                    r.push(y);
                }
            }
        };
        let mut l = eq.trm_s[x].eq_class;
        while let Some(o) = l {
            visit_trm(&eq.occs[o].trm, &mut add);
            l = eq.occs[o].next;
        }
        for t in &eq.trm_s[x].x_typ_class {
            visit_typ(t, &mut add);
        }
        visit_attrs(eq.sc(x), &mut add);
        r.sort_unstable();
        r.dedup();
        #[cfg(feature = "verify-fast-paths")]
        for y in 1..=n {
            assert!(
                r.binary_search(&y).is_ok() == self.depends_on(x, y),
                "class_refs"
            );
        }
        r
    }

    /// DependentClasses computed from the lists of `class_refs`
    fn dependent_classes_of(&self, refs: &[Vec<usize>], enr: usize) -> Option<NatSet> {
        self.eq.trm_s[enr].eq_class?;
        let mut r = NatSet::default();
        for (i, l) in refs.iter().enumerate().skip(1) {
            if l.binary_search(&enr).is_ok() {
                r.insert_elem(i as i32);
            }
        }
        #[cfg(feature = "verify-fast-paths")]
        assert!(
            r.items == self.dependent_classes(enr).unwrap().items,
            "dependent_classes_of"
        );
        Some(r)
    }

    /// DependentClasses
    #[cfg(feature = "verify-fast-paths")]
    fn dependent_classes(&self, enr: usize) -> Option<NatSet> {
        self.eq.trm_s[enr].eq_class?;
        let mut r = NatSet::default();
        for i in 1..=self.eq.trm_nbr as usize {
            if self.depends_on(i, enr) {
                r.insert_elem(i as i32);
            }
        }
        Some(r)
    }

    /// InstantiateAttr
    fn instantiate_attr(&self, prims: &[Typ], enr: usize, aa: &Attr) -> ANInst {
        let tabs = &self.tabs;
        let mut r = ANInst::bottom();
        let mut f = false;
        let (u, al) = tabs.adjust_attr(aa);
        for x in &self.eq.sc(enr).items {
            // Short circuit (as mizar-rs): a Top union stays Top
            if r.top {
                return r;
            }
            if x.neg != aa.neg {
                continue;
            }
            let (t, el) = tabs.adjust_attr(x);
            if t == u {
                if al.is_empty() {
                    return ANInst::top();
                }
                f = true;
                let mut v = ANInst::top();
                for (e, a) in el.iter().zip(al) {
                    v.join_with(self.instantiate_term(prims, e, a));
                    if v.count() == 0 {
                        break;
                    }
                }
                r.union_with(v);
            }
        }
        if !f {
            return ANInst::bottom();
        }
        r
    }

    /// InstantiateAttrs
    fn instantiate_attrs(&self, prims: &[Typ], enr: usize, alc: &AttrCollection) -> ANInst {
        let mut r = ANInst::top();
        for a in &alc.items {
            r.join_with(self.instantiate_attr(prims, enr, a));
            if r.count() == 0 {
                break;
            }
        }
        r
    }

    /// InstantiateTerm(fcluster, etrm, atrm): the substitutions of the
    /// loci of `atrm` that make it the term `etrm` of the classes
    fn instantiate_term(&self, prims: &[Typ], etrm: &Trm, atrm: &Trm) -> ANInst {
        let tabs = &self.tabs;
        if etrm.sort != IK_TRM_EQ_CONST {
            assert!(
                matches!(
                    etrm.sort,
                    IK_TRM_FUNCTOR | IK_TRM_NUMERAL | IK_TRM_SELECTOR | IK_TRM_AGGREG
                ),
                "MizAssert 1898"
            );
            if etrm.sort == IK_TRM_NUMERAL {
                return if atrm.sort == IK_TRM_NUMERAL && etrm.var_nr() == atrm.var_nr() {
                    ANInst::top()
                } else {
                    ANInst::bottom()
                };
            }
            if etrm.sort != atrm.sort {
                return ANInst::bottom();
            }
            let ((t, el), (u, al)) = if etrm.sort == IK_TRM_FUNCTOR {
                (tabs.adjust_trm(etrm), tabs.adjust_trm(atrm))
            } else {
                let (a, b) = etrm.func();
                let (c, d) = atrm.func();
                ((a, &b[..]), (c, &d[..]))
            };
            if t == u {
                let mut r = ANInst::top();
                for (e, a) in el.iter().zip(al) {
                    r.join_with(self.instantiate_term(prims, e, a));
                    if r.count() == 0 {
                        break;
                    }
                }
                return r;
            }
            // Pascal goes on with Trms[etrm^.TrmInfo] of a term without a
            // class (TrmS[0], outside the array)
            panic!("InstantiateTerm: TrmS[0] (a term without a class)");
        }
        let enr = self.eq.root(trm_info(etrm));
        if atrm.sort == IK_TRM_LOCUS {
            let t1 = &prims[(atrm.var_nr() - 1) as usize];
            let mut z = self.instantiate_type(prims, enr, t1);
            if z.count() == 0 {
                return z;
            }
            let n: Eval = vec![(atrm.var_nr(), self.eq.trm_s[enr].term.var_nr())];
            z.join_with(ANInst {
                top: false,
                items: vec![n],
            });
            return z;
        }
        assert!(
            matches!(
                atrm.sort,
                IK_TRM_FUNCTOR | IK_TRM_NUMERAL | IK_TRM_SELECTOR | IK_TRM_AGGREG
            ),
            "MizAssert 1888"
        );
        if atrm.sort == IK_TRM_NUMERAL {
            let nv = &self.eq.trm_s[enr].num_value;
            return if nv.determined
                && compare_complex(&nv.numeric_value, &int_to_complex(atrm.var_nr())) == 0
            {
                ANInst::top()
            } else {
                ANInst::bottom()
            };
        }
        let (u, atl) = if atrm.sort == IK_TRM_FUNCTOR {
            tabs.adjust_trm(atrm)
        } else {
            let (a, b) = atrm.func();
            (a, &b[..])
        };
        let mut r = ANInst::bottom();
        let mut l = self.eq.trm_s[enr].eq_class;
        while let Some(o) = l {
            if r.top {
                break;
            }
            let ot = &self.eq.occs[o].trm;
            if ot.sort == atrm.sort {
                let (t, el) = if ot.sort == IK_TRM_FUNCTOR {
                    tabs.adjust_trm(ot)
                } else {
                    let (a, b) = ot.func();
                    (a, &b[..])
                };
                if t == u {
                    let mut z = ANInst::top();
                    for (e, a) in el.iter().zip(atl) {
                        z.join_with(self.instantiate_term(prims, e, a));
                        if z.count() == 0 {
                            break;
                        }
                    }
                    r.union_with(z);
                }
            }
            l = self.eq.occs[o].next;
        }
        r
    }

    /// InstantiateRadixType
    fn instantiate_radix_type(&self, prims: &[Typ], enr: usize, atyp: &Typ) -> ANInst {
        let tabs = &self.tabs;
        let enr = self.eq.root(enr as i32);
        let (t, atl) = tabs.adjust_typ(atyp);
        let mut r = ANInst::bottom();
        for x in &self.eq.trm_s[enr].x_typ_class {
            if r.top {
                break;
            }
            let (u, atm) = tabs.adjust_typ(x);
            if x.sort == atyp.sort && u == t {
                if atl.is_empty() {
                    return ANInst::top();
                }
                let mut z = ANInst::top();
                for (e, a) in atm.iter().zip(atl) {
                    z.join_with(self.instantiate_term(prims, e, a));
                    if z.count() == 0 {
                        break;
                    }
                }
                r.union_with(z);
            }
        }
        r
    }

    /// InstantiateType
    fn instantiate_type(&self, prims: &[Typ], enr: usize, atyp: &Typ) -> ANInst {
        let mut r = self.instantiate_radix_type(prims, enr, atyp);
        if r.count() != 0 {
            r.join_with(self.instantiate_attrs(prims, enr, &atyp.lower));
        }
        r
    }

    /// LocateTermList (None: nil, also for an empty list)
    fn locate_term_list(&self, l: &[Trm]) -> Option<TrmList> {
        let mut la = Vec::new();
        for t in l {
            la.push(self.locate_term(t)?);
        }
        if la.is_empty() {
            None
        } else {
            Some(la)
        }
    }

    /// LocateTerm: the EqConst of the class of the term (the loci under
    /// gANInstantiation)
    fn locate_term(&self, a: &Trm) -> Option<Trm> {
        let eq = &self.eq;
        let n = eq.trm_nbr as usize;
        match a.sort {
            IK_TRM_LOCUS => {
                let g = value(
                    eq.an_instantiation.as_ref().expect("gANInstantiation nil"),
                    a.var_nr(),
                );
                (1..=n)
                    .find(|&i| eq.trm_s[i].term.var_nr() == g)
                    .map(|i| eq.trm_s[i].term.clone())
            }
            IK_TRM_INF_CONST => {
                for i in 1..=n {
                    let mut l = eq.trm_s[i].eq_class;
                    while let Some(o) = l {
                        let t = &eq.occs[o].trm;
                        if t.sort == IK_TRM_INF_CONST && t.var_nr() == a.var_nr() {
                            return Some(eq.trm_s[i].term.clone());
                        }
                        l = eq.occs[o].next;
                    }
                }
                None
            }
            IK_TRM_NUMERAL => (1..=n)
                .find(|&i| {
                    let s = &eq.trm_s[i];
                    s.eq_class.is_some()
                        && s.num_value.determined
                        && is_eq_with_int(&s.num_value.numeric_value, a.var_nr())
                })
                .map(|i| eq.trm_s[i].term.clone()),
            IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG => {
                for i in 1..=n {
                    let mut l = eq.trm_s[i].eq_class;
                    while let Some(o) = l {
                        let t = &eq.occs[o].trm;
                        if t.sort == a.sort && t.func().0 == a.func().0 {
                            if t.func().1.is_empty() {
                                return Some(eq.trm_s[i].term.clone());
                            }
                            if let Some(la) = self.locate_term_list(a.func().1) {
                                if e_trm_lists(&self.tabs, &la, t.func().1) {
                                    return Some(eq.trm_s[i].term.clone());
                                }
                            }
                        }
                        l = eq.occs[o].next;
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// LocatedCluster
    fn located_cluster(&self, c: &AttrCollection) -> AttrCollection {
        let mut r = AttrCollection::new();
        for a in &c.items {
            // LocatedAttr
            let la = if a.args.is_empty() {
                Some(a.clone())
            } else {
                self.locate_term_list(&a.args).map(|l| Attr {
                    args: l,
                    ..a.clone()
                })
            };
            if let Some(x) = la {
                r.insert(&self.tabs, x);
            }
        }
        r
    }

    /// The located cluster added to the super cluster of `enr`: whether
    /// it grew, and whether it became inconsistent
    fn enlarge_super_cluster(&mut self, enr: usize, n_cluster: &AttrCollection) -> (bool, bool) {
        // Not in Pascal: attributes without arguments are located as they
        // are, and EnlargeBy adds nothing when the super cluster has each
        // of them with its negation
        let sc = self.eq.sc(enr);
        if sc.consistent
            && n_cluster.consistent
            && (n_cluster.items.iter()).all(|a| a.args.is_empty() && sc.has_with_neg(&self.tabs, a))
        {
            #[cfg(feature = "verify-fast-paths")]
            {
                let l = self.located_cluster(n_cluster);
                let mut sc = sc.clone();
                let c = sc.items.len();
                sc.enlarge_by(&self.tabs, &l, &mut CopyCtx::plain(self.bound_var_nbr));
                assert!(
                    sc.items.len() == c && sc.consistent,
                    "enlarge_super_cluster shortcut"
                );
            }
            return (false, false);
        }
        let l = self.located_cluster(n_cluster);
        let bvn = self.bound_var_nbr;
        let tabs = &self.tabs;
        let sc = self.eq.sc_mut(enr);
        let c = sc.items.len();
        sc.enlarge_by(tabs, &l, &mut CopyCtx::plain(bvn));
        (sc.items.len() != c, !sc.consistent)
    }

    /// Not in Pascal (the start of the loop bodies of RoundUpSuperCluster):
    /// the instantiation of the item `i` of `allowed_ccluster` for the class
    /// `enr`, without copying the cluster
    fn ccluster_inst(&self, enr: usize, i: usize) -> ANInst {
        let cc = &self.conditional_cluster.items[self.eq.allowed_ccluster[i].0];
        let mut inst = self.instantiate_type(&cc.primaries, enr, &cc.cluster_type);
        if inst.count() != 0 {
            inst.join_with(self.instantiate_attrs(&cc.primaries, enr, &cc.antecedent));
        }
        inst
    }

    /// Not in Pascal: the instantiation of the item `i` of `allowed_fcluster`
    /// for the class `enr`
    fn fcluster_inst(&self, enr: usize, i: usize) -> ANInst {
        let fc = &self.functor_cluster.items[self.eq.allowed_fcluster[i].0];
        let mut inst =
            self.instantiate_term(&fc.primaries, &self.eq.trm_s[enr].term, &fc.cluster_term);
        if let Some(ty) = &fc.cluster_type {
            if inst.count() != 0 {
                inst.join_with(self.instantiate_type(&fc.primaries, enr, ty));
            }
        }
        inst
    }

    /// Not in Pascal: the nCluster of an allowed cluster adds nothing to the
    /// super cluster of `enr` (the shortcut of `enlarge_super_cluster`)
    fn adds_nothing(
        &self,
        enr: usize,
        entry: &(usize, Option<Rc<AttrCollection>>),
        cc: bool,
    ) -> bool {
        let sc = self.eq.sc(enr);
        let test = |n: &AttrCollection| {
            sc.consistent
                && n.consistent
                && (n.items.iter()).all(|a| a.args.is_empty() && sc.has_with_neg(&self.tabs, a))
        };
        match entry {
            (_, Some(p)) => test(p),
            (k, None) if cc => test(&self.conditional_cluster.items[*k].consequent.upper.borrow()),
            (k, None) => test(&self.functor_cluster.items[*k].consequent.upper.borrow()),
        }
    }

    /// RoundUpSuperCluster(enr): the attributes the clusters give to the
    /// class; whether any was added (or a contradiction found)
    fn round_up_super_cluster(&mut self, enr: usize) -> bool {
        if self.eq.trm_s[enr].eq_class.is_none() {
            return false;
        }
        let fcands = self.fcluster_candidates(enr);
        let ccands = self.ccluster_candidates(enr);
        let mut sc_keys = self.sc_attr_keys(enr);
        #[cfg(feature = "verify-fast-paths")]
        for i in 0..self.eq.allowed_ccluster.len() {
            if ccands.binary_search(&i).is_err() {
                let inst = self.ccluster_inst(enr, i);
                assert!(
                    inst.count() == 0,
                    "ccluster prefilter left out a matching cluster"
                );
            }
        }
        #[cfg(feature = "verify-fast-paths")]
        for i in 0..self.eq.allowed_fcluster.len() {
            if fcands.binary_search(&i).is_err() {
                let inst = self.fcluster_inst(enr, i);
                assert!(
                    inst.count() == 0,
                    "fcluster_candidates left out a matching cluster"
                );
            }
        }
        let mut r = false;
        let mut added = true;
        while added {
            added = false;
            for &i in &ccands {
                if !(self.eq.ccluster_needs[i].iter()).all(|k| sc_keys.binary_search(k).is_ok()) {
                    #[cfg(feature = "verify-fast-paths")]
                    {
                        let inst = self.ccluster_inst(enr, i);
                        assert!(
                            inst.count() == 0,
                            "ccluster attribute prefilter left out a match"
                        );
                    }
                    continue;
                }
                // Not in Pascal: the instantiation is not needed when the
                // consequent adds nothing for any instantiation (it has no
                // arguments, so gANInstantiation is not read either)
                if self.adds_nothing(enr, &self.eq.allowed_ccluster[i], true) {
                    continue;
                }
                let inst = self.ccluster_inst(enr, i);
                if inst.count() == 0 {
                    continue;
                }
                let (part, whole, guard);
                let n_cluster: &AttrCollection = match &self.eq.allowed_ccluster[i] {
                    (_, Some(p)) => {
                        part = p.clone();
                        &part
                    }
                    (k, None) => {
                        whole = self.conditional_cluster.items[*k].clone();
                        guard = whole.consequent.upper.borrow();
                        &guard
                    }
                };
                if inst.top {
                    // adds_nothing leaves gANInstantiation as it was: it is
                    // not read here
                    #[cfg(feature = "verify-fast-paths")]
                    for a in &n_cluster.items {
                        visit_list(&a.args, &mut |t| {
                            assert!(t.sort != IK_TRM_LOCUS, "locus in a Top cluster")
                        });
                    }
                    let (grew, refuted) = self.enlarge_super_cluster(enr, n_cluster);
                    if grew {
                        r = true;
                        added = true;
                        sc_keys = self.sc_attr_keys(enr);
                    }
                    if refuted {
                        self.set_contr(8);
                        return true;
                    }
                } else {
                    for e in inst.items {
                        self.eq.an_instantiation = Some(e);
                        let (grew, refuted) = self.enlarge_super_cluster(enr, n_cluster);
                        if grew {
                            r = true;
                            added = true;
                            sc_keys = self.sc_attr_keys(enr);
                        }
                        if refuted {
                            self.set_contr(9);
                            return true;
                        }
                    }
                }
            }
            for &i in &fcands {
                if self.adds_nothing(enr, &self.eq.allowed_fcluster[i], false) {
                    continue;
                }
                let inst = self.fcluster_inst(enr, i);
                if inst.count() == 0 {
                    continue;
                }
                let (part, whole, guard);
                let n_cluster: &AttrCollection = match &self.eq.allowed_fcluster[i] {
                    (_, Some(p)) => {
                        part = p.clone();
                        &part
                    }
                    (k, None) => {
                        whole = self.functor_cluster.items[*k].clone();
                        guard = whole.consequent.upper.borrow();
                        &guard
                    }
                };
                if inst.top {
                    // adds_nothing leaves gANInstantiation as it was: it is
                    // not read here
                    #[cfg(feature = "verify-fast-paths")]
                    for a in &n_cluster.items {
                        visit_list(&a.args, &mut |t| {
                            assert!(t.sort != IK_TRM_LOCUS, "locus in a Top cluster")
                        });
                    }
                    let (grew, refuted) = self.enlarge_super_cluster(enr, n_cluster);
                    if grew {
                        r = true;
                        added = true;
                        sc_keys = self.sc_attr_keys(enr);
                    }
                    if refuted {
                        self.set_contr(10);
                        return true;
                    }
                } else {
                    for e in inst.items {
                        self.eq.an_instantiation = Some(e);
                        let (grew, refuted) = self.enlarge_super_cluster(enr, n_cluster);
                        if grew {
                            r = true;
                            added = true;
                            sc_keys = self.sc_attr_keys(enr);
                        }
                        if refuted {
                            self.set_contr(11);
                            return true;
                        }
                    }
                }
            }
        }
        r
    }

    // -----------------------------------------------------------------

    /// InitEmptyInEqClass (and its rqZeroNumber twin)
    fn init_empty_in_eq_class(&mut self, eq_pendings: &mut Vec<(i32, i32)>) {
        for (rq_const, rq_attr) in [(RQ_EMPTY_SET, RQ_EMPTY), (RQ_ZERO_NUMBER, RQ_ZERO)] {
            if self.tabs.rq(rq_const) == 0 {
                continue;
            }
            let mut ii = 1;
            while ii <= self.eq.trm_nbr as usize {
                if self.eq.trm_s[ii].eq_class.is_some()
                    && self.eq.attr_neg(&self.tabs, ii, rq_attr) == Some(1)
                {
                    let mut u = new_func_trm(self.tabs.rq(rq_const), Vec::new());
                    self.y_term(&mut u);
                    if ii as i32 != trm_info(&u) {
                        add_equality(eq_pendings, ii as i32, trm_info(&u));
                    }
                }
                ii += 1;
            }
        }
    }

    /// IsStrict
    fn is_strict(&self, a: &Attr) -> bool {
        self.tabs
            .at(ConstructorsKind::Attribute, a.nr)
            .has_property(PropertyKind::Abstractness)
            && a.neg == 1
    }

    /// InitStructuresInEqClass
    fn init_structures_in_eq_class(&mut self) {
        let mut ii = 1;
        while ii <= self.eq.trm_nbr as usize {
            if self.eq.trm_s[ii].eq_class.is_some() {
                let mut l_strict = 0;
                for x in &self.eq.sc(ii).items {
                    let mod_nr = self.tabs.at(ConstructorsKind::Attribute, x.nr).typ().mod_nr;
                    if self.is_strict(x) {
                        if l_strict == 0 {
                            l_strict = mod_nr;
                        } else if mod_nr != l_strict {
                            self.set_contr(12);
                            return;
                        }
                    }
                }
                if l_strict != 0 {
                    let mut l_eqs: Vec<(i32, i32)> = Vec::new();
                    let n = self.eq.trm_s[ii].x_typ_class.len();
                    for z in 0..n {
                        let x = &self.eq.trm_s[ii].x_typ_class[z];
                        if x.sort == IK_TYP_STRUCT && x.mod_nr == l_strict {
                            let ty = x.clone();
                            let term = self.eq.trm_s[ii].term.clone();
                            let mut l = self.recon_aggreg_trm(l_strict, &term, ty);
                            if l.sort != IK_ERROR {
                                self.y_term(&mut l);
                                let ti = trm_info(&self.eq.trm_s[ii].term);
                                if trm_info(&l) != ti {
                                    add_equality(&mut l_eqs, trm_info(&l), ti);
                                }
                            }
                        }
                    }
                    while !l_eqs.is_empty() {
                        let (x, y) = l_eqs[0];
                        self.union_trms(x, y);
                        l_eqs.remove(0);
                    }
                }
            }
            ii += 1;
        }
    }

    /// ExecuteReduction
    fn execute_reduction(&mut self, enr: usize, red: usize) {
        let t1 = self.reductions[red].terms[1].clone();
        let l = if t1.sort == IK_TRM_FUNCTOR {
            let (n, a) = self.tabs.adjust_trm(&t1);
            self.locate_term(&new_func_trm(n, a.to_vec()))
        } else {
            self.locate_term(&t1)
        };
        let l = l.expect("ExecuteReduction: LocateTerm gives nil");
        self.union_trms(enr as i32, trm_info(&l));
    }

    /// ProcessReductionsAN
    fn process_reductions_an(&mut self, enr: usize) -> bool {
        let mut res = false;
        if self.eq.trm_s[enr].eq_class.is_none() {
            return false;
        }
        for i in 0..self.reductions.len() {
            let red = &self.reductions[i];
            let inst0 =
                self.instantiate_term(&red.primary_list, &self.eq.trm_s[enr].term, &red.terms[0]);
            if inst0.top {
                self.execute_reduction(enr, i);
                res = true;
            } else if !inst0.items.is_empty() {
                self.eq.an_instantiation = Some(inst0.items[0].clone());
                self.execute_reduction(enr, i);
                res = true;
            }
        }
        res
    }

    /// ProcessReductions
    fn process_reductions(&mut self) {
        if self.eq.trm_nbr > 0 {
            for k in 0..self.eq.d_trm.len() {
                if let Some(t) = &self.eq.d_trm[k] {
                    let enr = trm_info(t) as usize;
                    self.process_reductions_an(enr);
                }
            }
        }
    }

    /// InsertComplex
    fn insert_complex(&mut self, n: usize) {
        assert!(self.eq.trm_s[n].eq_class.is_some(), "MizAssert 7321");
        if !self.eq.is_complex_number(&self.tabs, n) {
            let nr = self.tabs.rq(RQ_COMPLEX);
            let tabs = &self.tabs;
            let sc = self.eq.sc_mut(n);
            sc.insert_attr(tabs, nr, 1, Vec::new());
            if !sc.consistent {
                self.set_contr(13);
            }
        }
    }

    /// InitSuperClusterForComplex
    fn init_super_cluster_for_complex(&mut self) {
        if self.tabs.rq(RQ_COMPLEX) == 0 {
            return;
        }
        for ii in 1..=self.eq.trm_nbr as usize {
            let mut l = self.eq.trm_s[ii].eq_class;
            while let Some(o) = l {
                let t = self.eq.occs[o].trm.clone();
                match t.sort {
                    IK_TRM_INF_CONST => {
                        if self.eq.trm_s[ii].num_value.determined {
                            self.insert_complex(ii);
                        }
                    }
                    IK_TRM_FUNCTOR => {
                        let (nr, args) = t.func();
                        match self.rev_req[nr as usize] {
                            RQ_IMAGINARY_UNIT => self.insert_complex(ii),
                            RQ_REAL_ADD | RQ_REAL_MULT | RQ_REAL_DIFF | RQ_REAL_DIV => {
                                let a = self.eq.root(trm_info(&args[0]));
                                self.insert_complex(a);
                                let b = self.eq.root(trm_info(&args[1]));
                                self.insert_complex(b);
                                self.insert_complex(ii);
                            }
                            RQ_REAL_NEG | RQ_REAL_INV => {
                                let a = self.eq.root(trm_info(&args[0]));
                                self.insert_complex(a);
                                self.insert_complex(ii);
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                l = self.eq.occs[o].next;
            }
        }
    }

    /// EquateComplexValue
    fn equate_complex_value(&mut self, n: i32, v: ValRec) {
        let n = n as usize;
        if self.eq.trm_s[n].num_value.determined {
            if !are_eq_complex(&self.eq.trm_s[n].num_value.numeric_value, &v.numeric_value) {
                self.set_contr(14);
            }
            return;
        }
        for i in 1..=self.eq.trm_nbr as usize {
            let s = &self.eq.trm_s[i];
            if s.eq_class.is_some()
                && s.num_value.determined
                && are_eq_complex(&s.num_value.numeric_value, &v.numeric_value)
            {
                self.union_trms(n as i32, i as i32);
                if self.eq.contr > 0 {
                    return;
                }
                break;
            }
        }
        self.eq.clash = true;
        self.eq.trm_s[n].num_value = ValRec::of(v.numeric_value);
    }

    /// XXX(ff, FTL): the members of the list with equal arguments united
    fn xxx(&mut self, ff: u8, ftl: XList) {
        let n0 = self.eq.xlist_len(ftl);
        if n0 == 0 {
            return;
        }
        for l1 in 0..n0 - 1 {
            // (the bound of the inner for loop is evaluated at its start)
            let n2 = self.eq.xlist_len(ftl);
            for l2 in l1 + 1..n2 {
                let o1 = self.eq.xlist_item(ftl, l1);
                let o2 = self.eq.xlist_item(ftl, l2);
                let (ti1, ti2) = (self.eq.occs[o1].trm_info, self.eq.occs[o2].trm_info);
                if ti1 != ti2 {
                    let tabs = &self.tabs;
                    let (t1, t2) = (&self.eq.occs[o1].trm, &self.eq.occs[o2].trm);
                    let cl = match ff {
                        IK_TRM_FUNCTOR => {
                            let a1 = adjust_trm_list(
                                tabs,
                                ConstructorsKind::Functor,
                                t1.func().0,
                                t1.func().1,
                            );
                            let a2 = adjust_trm_list(
                                tabs,
                                ConstructorsKind::Functor,
                                t2.func().0,
                                t2.func().1,
                            );
                            e_trm_lists(tabs, a1, a2)
                        }
                        IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC => {
                            e_trm_lists(tabs, t1.func().1, t2.func().1)
                        }
                        IK_TRM_AGGREG => {
                            let base = tabs
                                .at(ConstructorsKind::Aggregate, t2.func().0)
                                .aggregate
                                .as_ref()
                                .expect("not an aggregate")
                                .aggreg_base as usize;
                            let (a1, a2) = (t1.func().1, t2.func().1);
                            assert!(a1.len() >= base && a2.len() >= base, "XXX: nil dereference");
                            e_trm_lists(tabs, &a1[base..], &a2[base..])
                        }
                        IK_TRM_SELECTOR => e_trms(
                            tabs,
                            t1.func().1.last().expect("MizAssert 2513"),
                            t2.func().1.last().expect("MizAssert 2513"),
                        ),
                        IK_TRM_FRAENKEL => {
                            let (
                                TrmKind::Fraenkel {
                                    lambda_args: la1,
                                    scope: s1,
                                    compr: c1,
                                    ..
                                },
                                TrmKind::Fraenkel {
                                    lambda_args: la2,
                                    scope: s2,
                                    compr: c2,
                                    ..
                                },
                            ) = (&t1.kind, &t2.kind)
                            else {
                                unreachable!()
                            };
                            la1.len() == la2.len()
                                && la2.iter().zip(la1).all(|(a, b)| e_typs(tabs, a, b))
                                && e_trms(tabs, s2, s1)
                                && e_frms(tabs, c2, c1)
                        }
                        IK_TRM_CHOICE => {
                            let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) =
                                (&t1.kind, &t2.kind)
                            else {
                                unreachable!()
                            };
                            e_typs(tabs, y1, y2)
                        }
                        _ => false,
                    };
                    if cl {
                        self.union_trms(ti1, ti2);
                        if self.eq.contr > 0 {
                            return;
                        }
                    }
                }
            }
        }
    }

    /// The arguments at the positions fFirst (and fSecond) of the
    /// occurrence (GetArgs1/GetArgs2)
    fn occ_arg(&self, o: usize, pos: i32) -> Trm {
        self.eq.occs[o]
            .trm
            .func()
            .1
            .get((pos - 1) as usize)
            .unwrap_or_else(|| panic!("RunTimeError 3122"))
            .clone()
    }

    /// Identities(aArithmIncl)
    fn identities(&mut self, arithm_incl: bool) {
        loop {
            // aggregates
            let nz = self.eq.func_trm_list[K_AGGREG].len();
            for z in 0..nz {
                let key = self.eq.func_trm_list[K_AGGREG][z].key;
                let cnt = self.eq.con_terms(K_AGGREG, key).len();
                for ii in 0..cnt {
                    let o = self.eq.con_terms(K_AGGREG, key)[ii];
                    let ti = self.eq.occs[o].trm_info;
                    let mut found = None;
                    let terms = self.eq.con_terms(K_AGGREG, key);
                    for ll in ii + 1..terms.len() {
                        if self.eq.root(self.eq.occs[terms[ll]].trm_info) == self.eq.root(ti) {
                            found = Some(terms[ll]);
                            break;
                        }
                    }
                    let Some(o2) = found else {
                        continue;
                    };
                    let nr = self.eq.occs[o].trm.func().0;
                    let base = self
                        .tabs
                        .at(ConstructorsKind::Aggregate, nr)
                        .aggregate
                        .as_ref()
                        .expect("not an aggregate")
                        .aggreg_base as usize;
                    let a1 = self.eq.occs[o].trm.func().1[base..].to_vec();
                    let a2 = self.eq.occs[o2].trm.func().1[base..].to_vec();
                    for (x, y) in a1.iter().zip(&a2) {
                        assert!(trm_info(x) <= self.eq.trm_nbr, "MizAssert 2999");
                        let e1 = self.eq.root(trm_info(x));
                        let e2 = self.eq.root(trm_info(y));
                        if e1 != e2 {
                            self.union_trms(e1 as i32, e2 as i32);
                        }
                    }
                }
            }
            // functors
            let nz = self.eq.func_trm_list[K_FUNCTOR].len();
            for z in 0..nz {
                let key = self.eq.func_trm_list[K_FUNCTOR][z].key;
                let c = self.tabs.at(ConstructorsKind::Functor, key).clone();
                // Idempotence
                if c.has_property(PropertyKind::Idempotence) {
                    let cnt = self.eq.con_terms(K_FUNCTOR, key).len();
                    for ii in 0..cnt {
                        let o = self.eq.con_terms(K_FUNCTOR, key)[ii];
                        let lt1 = self.occ_arg(o, c.first_arg);
                        let lt2 = self.occ_arg(o, c.second_arg);
                        let l_trm_info = self.eq.root(self.eq.occs[o].trm_info);
                        if self.eq.root(trm_info(&lt1)) == self.eq.root(trm_info(&lt2)) {
                            self.union_trms(l_trm_info as i32, trm_info(&lt1));
                        }
                    }
                }
                // Involutiveness, Projectivity
                let invol = (arithm_incl
                    || key != self.tabs.rq(RQ_REAL_NEG)
                    || key != self.tabs.rq(RQ_REAL_INV))
                    && c.has_property(PropertyKind::Involutiveness);
                for (prop, on) in [
                    (PropertyKind::Involutiveness, invol),
                    (PropertyKind::Projectivity, true),
                ] {
                    if !on || !c.has_property(prop) {
                        continue;
                    }
                    let cnt = self.eq.con_terms(K_FUNCTOR, key).len();
                    for ii in 0..cnt {
                        let o = self.eq.con_terms(K_FUNCTOR, key)[ii];
                        let lt1 = self.occ_arg(o, c.first_arg);
                        let l_trm_info = self.eq.root(trm_info(&lt1));
                        let mut f1 = self.eq.trm_s[l_trm_info].eq_class;
                        while let Some(f) = f1 {
                            let ft = &self.eq.occs[f].trm;
                            if ft.sort == IK_TRM_FUNCTOR
                                && ft.func().0 == key
                                && e_but_last(&self.tabs, self.eq.occs[o].trm.func().1, ft.func().1)
                            {
                                let r = self.eq.root(self.eq.occs[o].trm_info) as i32;
                                if prop == PropertyKind::Involutiveness {
                                    let lt2 = self.occ_arg(f, c.first_arg);
                                    self.union_trms(r, trm_info(&lt2));
                                } else {
                                    self.union_trms(r, trm_info(&lt1));
                                }
                            }
                            f1 = self.eq.occs[f].next;
                        }
                    }
                }
                // BuiltIn
                let rq = self.rev_req[key as usize];
                let cnt = self.eq.con_terms(K_FUNCTOR, key).len();
                match rq {
                    RQ_NONE => {}
                    RQ_UNION | RQ_INTERSECTION | RQ_SUBTRACTION | RQ_SYMMETRIC_DIFFERENCE => {
                        for ii in 0..cnt {
                            let o = self.eq.con_terms(K_FUNCTOR, key)[ii];
                            let lt1 = self.occ_arg(o, 1);
                            let lt2 = self.occ_arg(o, 2);
                            let l = self.eq.root(self.eq.occs[o].trm_info) as i32;
                            let e1 = self.eq.is_it_empty_set(&self.tabs, trm_info(&lt1) as usize);
                            match rq {
                                RQ_UNION => {
                                    if e1 {
                                        self.union_trms(l, trm_info(&lt2));
                                    }
                                }
                                RQ_INTERSECTION => {
                                    if e1 {
                                        self.union_trms(l, trm_info(&lt1));
                                    }
                                }
                                RQ_SUBTRACTION => {
                                    if e1 {
                                        self.union_trms(l, trm_info(&lt1));
                                    }
                                    if self.eq.is_it_empty_set(&self.tabs, trm_info(&lt2) as usize)
                                    {
                                        self.union_trms(l, trm_info(&lt1));
                                    }
                                }
                                _ => {
                                    if self.eq.is_it_empty_set(&self.tabs, trm_info(&lt2) as usize)
                                    {
                                        self.union_trms(l, trm_info(&lt1));
                                    }
                                }
                            }
                        }
                    }
                    RQ_SUCC => {
                        for ii in 0..cnt {
                            let o = self.eq.con_terms(K_FUNCTOR, key)[ii];
                            let lt1 = self.occ_arg(o, 1);
                            let l = self.eq.root(self.eq.occs[o].trm_info) as i32;
                            let v = rat_succ(self.eq.num(trm_info(&lt1)));
                            if v.determined {
                                self.equate_complex_value(l, v);
                                if self.eq.contr > 0 {
                                    return;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if arithm_incl && self.arith_identities(rq, key) {
                    return;
                }
            }
            if !self.eq.clash {
                return;
            }
            loop {
                self.eq.clash = false;
                for e in 0..5 {
                    let nz = self.eq.func_trm_list[e].len();
                    for z in 0..nz {
                        let key = self.eq.func_trm_list[e][z].key;
                        self.xxx(TRM_KIND_ARR[e], XList::Con(e, key));
                        if self.eq.contr > 0 {
                            return;
                        }
                    }
                }
                self.xxx(IK_TRM_FRAENKEL, XList::FrOper);
                if self.eq.contr > 0 {
                    return;
                }
                self.xxx(IK_TRM_CHOICE, XList::Choice);
                if self.eq.contr > 0 {
                    return;
                }
                if !self.eq.clash {
                    break;
                }
            }
            self.process_reductions();
        }
    }

    /// The arithmetic part of Identities for the functor `key`
    /// (gRevReq `rq`); true for the exit on a contradiction
    fn arith_identities(&mut self, rq: usize, key: i32) -> bool {
        if !matches!(
            rq,
            RQ_REAL_ADD
                | RQ_REAL_MULT
                | RQ_REAL_NEG
                | RQ_REAL_INV
                | RQ_REAL_DIFF
                | RQ_REAL_DIV
                | RQ_DIV
                | RQ_MOD
                | RQ_LCM
                | RQ_GCD
        ) {
            return false;
        }
        let cnt = self.eq.con_terms(K_FUNCTOR, key).len();
        for ii in 0..cnt {
            let o = self.eq.con_terms(K_FUNCTOR, key)[ii];
            let ti = self.eq.occs[o].trm_info;
            let lt1 = self.occ_arg(o, 1);
            let t1 = || trm_info(&lt1);
            let v = match rq {
                RQ_REAL_ADD => {
                    let lt2 = self.occ_arg(o, 2);
                    let l = self.eq.root(ti) as i32;
                    if self.eq.num(t1()).determined
                        && is_eq_with_int(&self.eq.num(t1()).numeric_value, 0)
                    {
                        self.union_trms(l, trm_info(&lt2));
                    }
                    Some((l, rat_add(self.eq.num(t1()), self.eq.num(trm_info(&lt2)))))
                }
                RQ_REAL_MULT => {
                    let lt2 = self.occ_arg(o, 2);
                    if self.eq.num(t1()).determined {
                        if is_eq_with_int(&self.eq.num(t1()).numeric_value, 0) {
                            self.union_trms(ti, t1());
                        } else if is_eq_with_int(&self.eq.num(t1()).numeric_value, 1) {
                            self.union_trms(ti, trm_info(&lt2));
                        }
                        let l = self.eq.root(ti) as i32;
                        Some((l, rat_mult(self.eq.num(t1()), self.eq.num(trm_info(&lt2)))))
                    } else {
                        None
                    }
                }
                RQ_REAL_NEG => {
                    let l = self.eq.root(ti) as i32;
                    Some((l, rat_opp(self.eq.num(t1()))))
                }
                RQ_REAL_INV => {
                    let l = self.eq.root(ti) as i32;
                    Some((l, rat_inv(self.eq.num(t1()))))
                }
                RQ_REAL_DIFF => {
                    let lt2 = self.occ_arg(o, 2);
                    let l = self.eq.root(ti) as i32;
                    let n2 = self.eq.num(trm_info(&lt2));
                    if n2.determined && is_eq_with_int(&n2.numeric_value, 0) {
                        self.union_trms(l, t1());
                    }
                    let v = rat_opp(self.eq.num(trm_info(&lt2)));
                    if v.determined {
                        Some((l, rat_add(self.eq.num(t1()), &v)))
                    } else {
                        None
                    }
                }
                RQ_REAL_DIV => {
                    let lt2 = self.occ_arg(o, 2);
                    if self.eq.num(t1()).determined
                        && is_eq_with_int(&self.eq.num(t1()).numeric_value, 0)
                    {
                        self.union_trms(ti, t1());
                    }
                    let l = self.eq.root(ti) as i32;
                    let v = rat_inv(self.eq.num(trm_info(&lt2)));
                    if v.determined {
                        if is_eq_with_int(&v.numeric_value, 1) {
                            self.union_trms(ti, t1());
                        }
                        Some((l, rat_mult(self.eq.num(t1()), &v)))
                    } else {
                        None
                    }
                }
                RQ_DIV => {
                    let lt2 = self.occ_arg(o, 2);
                    let mut l = self.eq.root(ti) as i32;
                    let n2 = self.eq.num(trm_info(&lt2));
                    if n2.determined && is_eq_with_int(&n2.numeric_value, 1) {
                        self.union_trms(l, t1());
                        if self.eq.contr > 0 {
                            return true;
                        }
                        l = self.eq.root(ti) as i32;
                    }
                    Some((l, int_div(self.eq.num(t1()), self.eq.num(trm_info(&lt2)))))
                }
                RQ_MOD | RQ_LCM | RQ_GCD => {
                    let lt2 = self.occ_arg(o, 2);
                    let l = self.eq.root(ti) as i32;
                    let (a, b) = (self.eq.num(t1()), self.eq.num(trm_info(&lt2)));
                    Some((
                        l,
                        match rq {
                            RQ_MOD => int_mod(a, b),
                            RQ_LCM => int_lcm(a, b),
                            _ => int_gcd(a, b),
                        },
                    ))
                }
                _ => return false,
            };
            if let Some((l, v)) = v {
                if v.determined {
                    self.equate_complex_value(l, v);
                    if self.eq.contr > 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// UnionEqualsForNonComplex
    fn union_equals_for_non_complex(&mut self, eq_pendings: &mut Vec<(i32, i32)>) {
        let mut ii = 0;
        let n0 = eq_pendings.len();
        while ii < eq_pendings.len() {
            let (x, y) = eq_pendings[ii];
            let (rx, ry) = (self.eq.root(x), self.eq.root(y));
            if self.eq.is_complex_number(&self.tabs, rx)
                || self.eq.is_complex_number(&self.tabs, ry)
            {
                self.insert_complex(rx);
                let ry = self.eq.root(y);
                self.insert_complex(ry);
                ii += 1;
            } else {
                self.union_trms(x, y);
                eq_pendings.remove(ii);
            }
        }
        if self.eq.contr > 0 {
            return;
        }
        if n0 != eq_pendings.len() {
            self.identities(false);
        }
    }

    /// SubstVar(lVar, sVar)
    fn subst_var(&mut self, l_var: i32, s_var: i32) {
        let lp = Polynomial::with_monomial(c_one(), s_var);
        for t in 1..=self.eq.trm_nbr as usize {
            if t as i32 == l_var || self.eq.trm_s[t].eq_class.is_none() {
                continue;
            }
            let mut l_pv = Vec::new();
            let mut i = 0;
            while i < self.eq.trm_s[t].polynomial_values.len() {
                if self.eq.trm_s[t].polynomial_values[i].has_the_variable(l_var) {
                    let s = &mut self.eq.trm_s[t];
                    s.polynomial_values[i].insert_value(l_var, &lp);
                    if s.polynomial_values[i].is_numeric() {
                        if !s.num_value.determined {
                            s.num_value.determined = true;
                            if let Some(v) = s.polynomial_values[i].get_numeric() {
                                s.num_value.numeric_value = v;
                            }
                        } else if !s.polynomial_values[i]
                            .is_numeric_equal_with(&s.num_value.numeric_value)
                        {
                            self.set_contr(15);
                        }
                    }
                    l_pv.push(self.eq.trm_s[t].polynomial_values.remove(i));
                } else {
                    i += 1;
                }
            }
            for p in l_pv {
                sorted_insert(
                    &mut self.eq.trm_s[t].polynomial_values,
                    p,
                    std_compare_polynomials,
                );
            }
        }
    }

    /// ClearPolynomialValues
    fn clear_polynomial_values(&mut self) {
        for t in 1..=self.eq.trm_nbr as usize {
            let r = self.eq.root(t as i32);
            if r != t && !self.eq.trm_s[r].polynomial_values.is_empty() {
                self.subst_var(t as i32, r as i32);
            }
        }
    }

    /// InitPolynomialValues
    fn init_polynomial_values(&mut self) {
        if self.tabs.rq(RQ_COMPLEX) == 0 {
            return;
        }
        let mut pending = NatSet::default();
        for t in 1..=self.eq.trm_nbr as usize {
            if self.eq.trm_s[t].eq_class.is_none() {
                continue;
            }
            let ti = t as i32;
            let mut l = self.eq.trm_s[t].eq_class;
            while let Some(o) = l {
                let lt = self.eq.occs[o].trm.clone();
                l = self.eq.occs[o].next;
                let complex = self.eq.is_complex_number(&self.tabs, t);
                let nv = self.eq.trm_s[t].num_value.clone();
                let pv = &mut self.eq.trm_s[t].polynomial_values;
                let ins = |pv: &mut Vec<Polynomial>, p: Polynomial| {
                    sorted_insert(pv, p, std_compare_polynomials)
                };
                match lt.sort {
                    IK_TRM_SCH_FUNC | IK_TRM_PRIV_FUNC | IK_TRM_AGGREG | IK_TRM_SELECTOR
                    | IK_TRM_FRAENKEL | IK_TRM_EQ_CONST => {
                        if complex {
                            ins(pv, Polynomial::with_monomial(c_one(), ti));
                        }
                    }
                    IK_TRM_INF_CONST => {
                        if nv.determined {
                            ins(pv, Polynomial::with_numeric(nv.numeric_value.clone()));
                            pending.insert_elem(ti);
                        } else if complex && pv.is_empty() {
                            ins(pv, Polynomial::with_monomial(c_one(), ti));
                        }
                    }
                    IK_TRM_FUNCTOR => {
                        let (nr, args) = lt.func();
                        let rq = self.rev_req[nr as usize];
                        match rq {
                            RQ_IMAGINARY_UNIT => {
                                assert!(nv.determined, "MizAssert 3292");
                                ins(pv, Polynomial::with_numeric(c_im_unit()));
                                pending.insert_elem(ti);
                            }
                            RQ_REAL_ADD | RQ_REAL_MULT | RQ_REAL_DIFF => {
                                let a1 = trm_info(&self.eq.trm_s[trm_info(&args[0]) as usize].term);
                                let a2 = trm_info(&self.eq.trm_s[trm_info(&args[1]) as usize].term);
                                let p1 = Polynomial::with_monomial(c_one(), a1);
                                let p2 = Polynomial::with_monomial(c_one(), a2);
                                let p = match rq {
                                    RQ_REAL_ADD => add_polynomials(&p1, &p2),
                                    RQ_REAL_MULT => mult_polynomials(&p1, &p2),
                                    _ => add_polynomials(
                                        &p1,
                                        &n_mult_polynomial(&c_minus_one(), &p2),
                                    ),
                                };
                                ins(&mut self.eq.trm_s[t].polynomial_values, p);
                                pending.insert_elem(ti);
                            }
                            RQ_REAL_NEG => {
                                let a1 = trm_info(&self.eq.trm_s[trm_info(&args[0]) as usize].term);
                                let p1 = Polynomial::with_monomial(c_one(), a1);
                                ins(
                                    &mut self.eq.trm_s[t].polynomial_values,
                                    n_mult_polynomial(&c_minus_one(), &p1),
                                );
                                pending.insert_elem(ti);
                            }
                            RQ_REAL_INV => ins(pv, Polynomial::with_monomial(c_one(), ti)),
                            RQ_REAL_DIV => {
                                let a1 = trm_info(&self.eq.trm_s[trm_info(&args[0]) as usize].term);
                                let a2 = trm_info(&self.eq.trm_s[trm_info(&args[1]) as usize].term);
                                let v = rat_inv(self.eq.num(a2));
                                if v.determined {
                                    let p1 = Polynomial::with_monomial(c_one(), a1);
                                    ins(
                                        &mut self.eq.trm_s[t].polynomial_values,
                                        n_mult_polynomial(&v.numeric_value, &p1),
                                    );
                                    pending.insert_elem(ti);
                                } else {
                                    ins(
                                        &mut self.eq.trm_s[t].polynomial_values,
                                        Polynomial::with_monomial(c_one(), ti),
                                    );
                                }
                            }
                            _ => {
                                if nv.determined {
                                    ins(pv, Polynomial::with_numeric(nv.numeric_value.clone()));
                                    pending.insert_elem(ti);
                                } else if complex {
                                    ins(pv, Polynomial::with_monomial(c_one(), ti));
                                }
                            }
                        }
                    }
                    IK_TRM_CHOICE => {}
                    s => panic!("RunTimeError 2625: InitPolynomialValues of sort {s}"),
                }
            }
            let pv = &mut self.eq.trm_s[t].polynomial_values;
            if pv.len() > 1 {
                if let Some(k) = pv.iter().position(|p| p.is_variable() == ti) {
                    pv.remove(k);
                }
            }
        }
        self.substitute_pending_vars(&mut pending);
    }

    /// SubsituteSettings (aEquals emptied)
    fn subsitute_settings(&mut self, equals: &mut Vec<(i32, i32)>) {
        let mut pending = NatSet::default();
        while !equals.is_empty() {
            let (x, y) = equals[0];
            let (rx, ry) = (self.eq.root(x), self.eq.root(y));
            if !self.eq.trm_s[rx].polynomial_values.is_empty()
                && !self.eq.trm_s[ry].polynomial_values.is_empty()
            {
                let p = self.eq.trm_s[ry].polynomial_values[0].clone();
                self.substitute_variable(x, &p, &mut pending);
            }
            self.union_trms(x, y);
            equals.remove(0);
        }
        self.substitute_pending_vars(&mut pending);
    }

    /// EquatePolynomialValues
    fn equate_polynomial_values(&mut self, equals: &mut Vec<(i32, i32)>) {
        if self.tabs.rq(RQ_COMPLEX) == 0 {
            return;
        }
        let mut pending = NatSet::default();
        loop {
            for t in 1..=self.eq.trm_nbr as usize {
                if self.eq.trm_s[t].eq_class.is_none()
                    || self.eq.trm_s[t].polynomial_values.is_empty()
                {
                    continue;
                }
                let i = self.eq.trm_s[t].polynomial_values[0].is_variable();
                if i > 0 && i as usize != t {
                    let ri = self.eq.root(i);
                    let j = self.eq.trm_s[ri]
                        .polynomial_values
                        .first()
                        .expect("EquatePolynomialValues: nil polynomial")
                        .is_variable();
                    if j == i {
                        if t as i32 > i {
                            let p = self.eq.trm_s[ri].polynomial_values[0].clone();
                            self.substitute_variable(t as i32, &p, &mut pending);
                        } else {
                            let p = Polynomial::with_monomial(c_one(), t as i32);
                            self.substitute_variable(i, &p, &mut pending);
                        }
                        self.union_trms(t as i32, i);
                    }
                }
            }
            self.substitute_pending_vars(&mut pending);
            let mut i = 0;
            'outer: while i < equals.len() {
                let (x, y) = equals[i];
                let (rx, ry) = (self.eq.root(x), self.eq.root(y));
                if !self.eq.trm_s[rx].polynomial_values.is_empty()
                    && !self.eq.trm_s[ry].polynomial_values.is_empty()
                {
                    for j1 in 0..self.eq.trm_s[rx].polynomial_values.len() {
                        for j2 in 0..self.eq.trm_s[ry].polynomial_values.len() {
                            if compare_polynomials(
                                &self.eq.trm_s[rx].polynomial_values[j1],
                                &self.eq.trm_s[ry].polynomial_values[j2],
                            ) == 0
                            {
                                self.union_trms(x, y);
                                equals.remove(i);
                                continue 'outer;
                            }
                        }
                    }
                    let l_var1 = self.eq.trm_s[rx].polynomial_values[0].is_uni_variant_variable();
                    let l_var2 = self.eq.trm_s[ry].polynomial_values[0].is_uni_variant_variable();
                    if l_var1 == rx as i32 {
                        if l_var2 == ry as i32 {
                            self.union_trms(x, y);
                            equals.remove(i);
                            continue;
                        } else if self.eq.trm_s[ry].num_value.determined
                            && self.eq.trm_s[ry].polynomial_values.len() == 1
                        {
                            let p = self.eq.trm_s[ry].polynomial_values[0].clone();
                            self.substitute_variable(x, &p, &mut pending);
                            self.union_trms(x, y);
                            equals.remove(i);
                            continue;
                        }
                    } else if self.eq.trm_s[rx].num_value.determined
                        && self.eq.trm_s[rx].polynomial_values.len() == 1
                    {
                        if l_var2 == y {
                            let p = self.eq.trm_s[rx].polynomial_values[0].clone();
                            self.substitute_variable(y, &p, &mut pending);
                            self.union_trms(x, y);
                            equals.remove(i);
                            continue;
                        } else if self.eq.trm_s[ry].polynomial_values[0].is_numeric() {
                            self.set_contr(16);
                        }
                    }
                }
                i += 1;
            }
            if pending.count() == 0 {
                break;
            }
        }
    }

    /// EquatePolynomials
    fn equate_polynomials(&mut self) {
        let n = self.eq.trm_nbr as usize;
        for i1 in 1..=n {
            if self.eq.trm_s[i1].eq_class.is_none()
                || self.eq.trm_s[i1].polynomial_values.is_empty()
            {
                continue;
            }
            'next: for i2 in i1 + 1..=n {
                if self.eq.trm_s[i2].eq_class.is_none()
                    || self.eq.trm_s[i2].polynomial_values.is_empty()
                {
                    continue;
                }
                for j1 in 0..self.eq.trm_s[i1].polynomial_values.len() {
                    for j2 in 0..self.eq.trm_s[i2].polynomial_values.len() {
                        if compare_polynomials(
                            &self.eq.trm_s[i1].polynomial_values[j1],
                            &self.eq.trm_s[i2].polynomial_values[j2],
                        ) == 0
                        {
                            self.union_trms(i1 as i32, i2 as i32);
                            if self.eq.contr > 0 {
                                return;
                            }
                            continue 'next;
                        }
                    }
                }
            }
        }
    }

    /// RenumEqClasses: the classes numbered 1.. (VarNr of the EqConsts),
    /// the super clusters re-sorted
    fn renum_eq_classes(&mut self) {
        let n = self.eq.trm_nbr as usize;
        self.eq.eq_class_nbr = 0;
        for ii in 1..=n {
            if self.eq.trm_s[ii].eq_class.is_some() {
                self.eq.eq_class_nbr += 1;
                cell(&self.eq.trm_s[ii].term)
                    .var_nr
                    .set(self.eq.eq_class_nbr);
            }
        }
        for ii in 1..=n {
            let r = self.eq.root(ii as i32);
            let aii = self.eq.trm_s[r].term.var_nr();
            cell(&self.eq.trm_s[ii].term).var_nr.set(aii);
        }
        for ii in 1..=n {
            if self.eq.trm_s[ii].eq_class.is_some() {
                let tabs = &self.tabs;
                let mut lc = AttrCollection::new();
                for x in self.eq.sc(ii).items.clone() {
                    lc.insert(tabs, x);
                }
                if !lc.consistent {
                    self.set_contr(17);
                }
                self.eq.trm_s[ii].super_cluster = Some(lc);
                if self.eq.contr > 0 {
                    return;
                }
            }
        }
    }

    /// ContradictionVerify
    fn contradiction_verify(&mut self) {
        let tabs = &self.tabs;
        let eq = &self.eq;
        for f in &eq.neg_bas {
            match f.sort {
                IK_FRM_ATTR | IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_PRED => {
                    let (nr, args) = f.pred();
                    if f.sort == IK_FRM_ATTR {
                        let last = args.last().expect("MizAssert 2513");
                        let k = trm_info(last) as usize;
                        if let Some(a) = get_attr(tabs, eq.sc(k), nr, &args[..args.len() - 1]) {
                            if a.neg == 1 {
                                self.eq.contr = 18;
                                return;
                            }
                        }
                    } else if f.sort == IK_FRM_PRED {
                        let c = tabs.at(ConstructorsKind::Predicate, nr);
                        if c.has_property(PropertyKind::Reflexivity) {
                            let l = &args[(c.first_arg - 1) as usize];
                            let r = &args[(c.second_arg - 1) as usize];
                            if trm_info(l) == trm_info(r) {
                                self.eq.contr = 19;
                                return;
                            }
                        }
                    }
                    for p in &eq.pos_bas {
                        if e_frms(tabs, p, f) {
                            self.eq.contr = 20;
                            return;
                        }
                    }
                }
                IK_FRM_QUAL => {
                    let FrmKind::Qual { trm, typ } = &f.kind else {
                        unreachable!()
                    };
                    for x in &eq.trm_s[trm_info(trm) as usize].x_typ_class {
                        if tabs.eq_radices(typ, x) {
                            self.eq.contr = 21;
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// InsertNonEmpty (rqEmpty, Contr 22) and InsertNonZero (rqZero,
    /// Contr 23)
    pub(crate) fn insert_non(&mut self, t1: i32, t2: i32, rq: usize, contr: i32) {
        if self.eq.attr_neg(&self.tabs, t1 as usize, rq) == Some(1) {
            let nr = self.tabs.rq(rq);
            let tabs = &self.tabs;
            let sc = self.eq.sc_mut(t2 as usize);
            sc.insert_attr(tabs, nr, 0, Vec::new());
            if !sc.consistent {
                self.set_contr(contr);
            }
        }
    }

    /// TrmS[k].SuperCluster^.InsertAttr(gBuiltIn[rq], neg, nil): whether
    /// the attribute was missing (AddedAttr) and whether the cluster is
    /// still consistent
    fn insert_builtin_attr(&mut self, k: usize, rq: usize, neg: u8) -> (bool, bool) {
        let added = self.eq.attr_neg(&self.tabs, k, rq).is_none();
        let nr = self.tabs.rq(rq);
        let tabs = &self.tabs;
        let sc = self.eq.sc_mut(k);
        sc.insert_attr(tabs, nr, neg, Vec::new());
        (added, sc.consistent)
    }

    /// Equate(fEval): the classes of the disjunct `f_eval` of the normal
    /// form (Contr > 0: a contradiction found)
    pub fn equate(&mut self, f_eval: &Eval) {
        {
            let eq = &mut self.eq;
            eq.eq_class_nbr = 0;
            eq.pos_bas.clear();
            eq.neg_bas.clear();
            eq.trm_nbr = 0;
            eq.trm_ovfl = false;
            eq.d_trm.clear();
            for l in eq.func_trm_list.iter_mut() {
                l.clear();
            }
            eq.fr_oper = SortedOccs::default();
            eq.choice_term = SortedOccs::default();
            eq.contr = 0;
            eq.clash = false;
            eq.allowed_ccluster.clear();
            eq.allowed_fcluster.clear();
            eq.fcluster_by_head.clear();
            eq.fcluster_unkeyed.clear();
            eq.ccluster_by_radix.clear();
            eq.ccluster_needs.clear();
            eq.dependencies.clear();
            eq.an_eq_stack = NatSet::default();
            eq.occs.clear();
            eq.trm_s.clear();
            eq.trm_s.push(TrmSlot {
                term: new_eq_const(0, 0),
                num_value: ValRec::undetermined(),
                polynomial_values: Vec::new(),
                eq_class: None,
                x_typ_class: Vec::new(),
                super_cluster: None,
            });
        }
        let mut l_eq_pendings: Vec<(i32, i32)> = Vec::new();
        let mut l_setting: Vec<(i32, i32)> = Vec::new();
        let basic = self.pre.basic.clone();
        for (j, b) in basic.iter().enumerate() {
            if !(has_in_dom(f_eval, j as i32) && value(f_eval, j as i32) == 1) {
                continue;
            }
            let mut to_pos = false;
            match b.sort {
                IK_FRM_QUAL => {
                    let FrmKind::Qual { trm, typ } = &b.kind else {
                        unreachable!()
                    };
                    let mut x_type = (**typ).clone();
                    let mut x_term = (**trm).clone();
                    self.y_type(&mut x_type);
                    self.y_term(&mut x_term);
                    self.insert_type(x_type, trm_info(&x_term) as usize);
                }
                IK_FRM_ATTR => {
                    let (nr, args) = b.pred();
                    let mut l_list = args[..args.len() - 1].to_vec();
                    let mut l_trm = args.last().expect("MizAssert 2513").clone();
                    self.y_term_list(&mut l_list);
                    self.y_term(&mut l_trm);
                    let r = self.eq.root(trm_info(&l_trm));
                    let tabs = &self.tabs;
                    let sc = self.eq.sc_mut(r);
                    sc.insert_attr(tabs, nr, 1, l_list);
                    if !sc.consistent {
                        self.set_contr(24);
                        return;
                    }
                }
                IK_FRM_PRED => {
                    let (l_pred, l_args) = self.tabs.adjust_frm(b);
                    if l_pred == self.tabs.rq(RQ_EQUALS_TO) {
                        let mut x = l_args[0].clone();
                        let mut x1 = l_args[1].clone();
                        self.y_term(&mut x);
                        self.y_term(&mut x1);
                        if trm_info(&x) != trm_info(&x1) {
                            add_equality(&mut l_eq_pendings, trm_info(&x), trm_info(&x1));
                        }
                    } else {
                        to_pos = true;
                    }
                }
                _ => to_pos = true,
            }
            if to_pos {
                let mut f = b.clone();
                self.y_formula(&mut f);
                self.eq.pos_bas.push(f);
            }
        }
        if self.eq.contr > 0 {
            return;
        }
        for (j, b) in basic.iter().enumerate() {
            if !(has_in_dom(f_eval, j as i32) && value(f_eval, j as i32) == 0) {
                continue;
            }
            if b.sort == IK_FRM_ATTR {
                let (nr, args) = b.pred();
                let mut l_trm = args.last().expect("MizAssert 2513").clone();
                let mut l_list = args[..args.len() - 1].to_vec();
                self.y_term_list(&mut l_list);
                self.y_term(&mut l_trm);
                let r = self.eq.root(trm_info(&l_trm));
                let tabs = &self.tabs;
                let sc = self.eq.sc_mut(r);
                sc.insert_attr(tabs, nr, 0, l_list);
                if !sc.consistent {
                    self.set_contr(25);
                    return;
                }
            } else {
                let mut f = b.clone();
                self.y_formula(&mut f);
                self.eq.neg_bas.push(f);
            }
        }
        if self.eq.contr > 0 {
            return;
        }
        self.init_allowed_clusters();
        for ii in 0..self.eq.pos_bas.len() {
            let f = &self.eq.pos_bas[ii];
            if f.sort == IK_FRM_PRED {
                let (nr, args) = f.pred();
                let c = self.tabs.at(ConstructorsKind::Predicate, nr);
                if c.has_property(PropertyKind::Asymmetry)
                    && basic_frm_nr(&self.tabs, f, &self.eq.neg_bas) < 0
                {
                    let nf =
                        new_pred_frm(f.sort, nr, switch_args(c.first_arg, c.second_arg, args), 0);
                    self.eq.neg_bas.push(nf);
                }
            }
        }
        if self.eq.contr > 0 {
            return;
        }
        for ii in 0..self.eq.neg_bas.len() {
            let f = &self.eq.neg_bas[ii];
            if f.sort == IK_FRM_PRED {
                let (nr, args) = f.pred();
                let c = self.tabs.at(ConstructorsKind::Predicate, nr);
                if c.has_property(PropertyKind::Connectedness)
                    && basic_frm_nr(&self.tabs, f, &self.eq.pos_bas) < 0
                {
                    let nf =
                        new_pred_frm(f.sort, nr, switch_args(c.first_arg, c.second_arg, args), 0);
                    self.eq.pos_bas.push(nf);
                }
            }
        }
        if self.eq.contr > 0 {
            return;
        }
        let mut ii = 1;
        while ii <= self.eq.trm_nbr as usize {
            let mut l_tl = self.eq.trm_s[ii].eq_class;
            while let Some(o) = l_tl {
                if self.eq.occs[o].trm.sort == IK_TRM_INF_CONST {
                    let nr = self.eq.occs[o].trm.var_nr();
                    let cd = self.tabs.infer_const(nr);
                    let eq_consts = cd.eq_const.items.clone();
                    let def = cd.def.clone();
                    for x in eq_consts {
                        let mut l = new_var_trm(IK_TRM_INF_CONST, x);
                        self.y_term(&mut l);
                        if ii as i32 != trm_info(&l) {
                            add_equality(&mut l_eq_pendings, ii as i32, trm_info(&l));
                        }
                    }
                    let l = copy_exp_trm(&def);
                    let mut xi = ii as i32;
                    self.y_y_term(l, &mut xi);
                    if ii as i32 != xi {
                        add_equality(&mut l_setting, ii as i32, xi);
                    }
                }
                l_tl = self.eq.occs[o].next;
            }
            ii += 1;
        }
        if self.eq.contr > 0 {
            return;
        }
        self.init_empty_in_eq_class(&mut l_eq_pendings);
        if self.eq.contr > 0 {
            return;
        }
        self.init_structures_in_eq_class();
        if self.eq.trm_ovfl {
            return;
        }
        if self.eq.contr > 0 {
            return;
        }
        self.process_reductions();
        self.init_super_cluster_for_complex();
        if self.eq.contr > 0 {
            return;
        }
        self.union_equals_for_non_complex(&mut l_eq_pendings);
        if self.eq.contr > 0 {
            return;
        }
        self.init_polynomial_values();
        if self.eq.contr > 0 {
            return;
        }
        self.subsitute_settings(&mut l_setting);
        if self.eq.contr > 0 {
            return;
        }
        self.clear_polynomial_values();
        if self.eq.contr > 0 {
            return;
        }
        self.equate_polynomial_values(&mut l_eq_pendings);
        if self.eq.contr > 0 {
            return;
        }
        self.equate_polynomials();
        if self.eq.contr > 0 {
            return;
        }
        self.clear_polynomial_values();
        if self.eq.contr > 0 {
            return;
        }
        self.process_linear_equations(&mut l_eq_pendings);
        if self.eq.contr > 0 {
            return;
        }
        while !l_eq_pendings.is_empty() {
            let (x, y) = l_eq_pendings[0];
            self.union_trms(x, y);
            l_eq_pendings.remove(0);
        }
        if self.eq.contr > 0 {
            return;
        }
        self.equate_polynomials();
        if self.eq.contr > 0 {
            return;
        }
        if self.equate_closure() {
            return;
        }
        // lPolynomials.Done; lEqPendings is empty (Done above), so the
        // second round of Pascal's Equate is not reached
        debug_assert!(l_eq_pendings.is_empty());
        let neg_n = self.eq.neg_bas.len();
        for ii in 0..neg_n {
            let f = &self.eq.neg_bas[ii];
            if f.sort != IK_FRM_PRED {
                continue;
            }
            let (nr, args) = f.pred();
            let c = self.tabs.at(ConstructorsKind::Predicate, nr);
            if c.has_property(PropertyKind::Reflexivity) {
                let t1 = trm_info(&args[(c.first_arg - 1) as usize]);
                let t2 = trm_info(&args[(c.second_arg - 1) as usize]);
                self.insert_non(t1, t2, RQ_EMPTY, 22);
                self.insert_non(t2, t1, RQ_EMPTY, 22);
                self.insert_non(t1, t2, RQ_ZERO, 23);
                self.insert_non(t2, t1, RQ_ZERO, 23);
                if self.eq.contr > 0 {
                    return;
                }
            }
        }
        if self.pos_bas_attrs() {
            return;
        }
        if self.boole_11() {
            return;
        }
        if self.neg_bas_attrs() {
            return;
        }
        // the super clusters rounded up with the clusters
        let mut refs: Vec<Vec<usize>> = vec![Vec::new()];
        for x in 1..=self.eq.trm_nbr as usize {
            refs.push(self.class_refs(x));
        }
        for ani in 1..=self.eq.trm_nbr as usize {
            let ns = self.dependent_classes_of(&refs, ani);
            self.eq.dependencies.push(ns);
        }
        for ani in 1..=self.eq.trm_nbr as usize {
            if self.eq.trm_s[ani].eq_class.is_some() {
                self.eq.an_eq_stack.insert_elem(ani as i32);
            }
        }
        while self.eq.an_eq_stack.count() > 0 {
            let ani = self.eq.an_eq_stack.items[0] as usize;
            self.eq.an_eq_stack.at_delete(0);
            if self.round_up_super_cluster(ani) {
                if self.eq.contr > 0 {
                    return;
                }
                refs[ani] = self.class_refs(ani);
                for &anj in &refs[ani] {
                    let d = self.eq.dependencies[anj - 1]
                        .as_mut()
                        .expect("gDependencies: nil");
                    if !d.has_in_dom(ani as i32) {
                        d.insert_elem(ani as i32);
                    }
                }
                if let Some(ns) = self.dependent_classes_of(&refs, ani) {
                    for &x in &ns.items {
                        self.eq.an_eq_stack.insert_elem(x);
                    }
                }
            }
            if self.eq.contr > 0 {
                return;
            }
        }
        if self.tabs.rq(RQ_PRIME) != 0 {
            for ani in 1..=self.eq.trm_nbr as usize {
                let s = &self.eq.trm_s[ani];
                if s.eq_class.is_some() && s.num_value.determined {
                    let l = self.eq.attr_neg(&self.tabs, ani, RQ_PRIME);
                    let p = is_prime_number(&self.eq.trm_s[ani].num_value.numeric_value);
                    if l == Some(0) && p {
                        self.set_contr(500);
                        return;
                    }
                    if l == Some(1) && !p {
                        self.set_contr(501);
                        return;
                    }
                }
            }
        }
    }

    /// The part of Equate from the Identities loop to ContradictionVerify;
    /// true for an exit
    fn equate_closure(&mut self) -> bool {
        loop {
            self.clear_polynomial_values();
            if self.eq.contr > 0 {
                return true;
            }
            self.identities(true);
            if self.eq.contr > 0 {
                return true;
            }
            self.equate_polynomials();
            if self.eq.contr > 0 {
                return true;
            }
            if !self.eq.clash {
                break;
            }
        }
        self.renum_eq_classes();
        if self.eq.contr > 0 {
            return true;
        }
        self.contradiction_verify();
        self.eq.contr > 0
    }

    /// The (LessOrEqual, BelongsTo, Inclusion, Divides) loop of Equate on
    /// PosBas; true for an exit
    fn pos_bas_attrs(&mut self) -> bool {
        let rq = |k: &Kernel, r: usize| k.tabs.rq(r);
        let mut added_attr = true;
        while added_attr {
            added_attr = false;
            for ii in 0..self.eq.pos_bas.len() {
                if self.eq.pos_bas[ii].sort != IK_FRM_PRED {
                    continue;
                }
                let (l_pred, l_args) = self.tabs.adjust_frm(&self.eq.pos_bas[ii]);
                if ![RQ_LESS_OR_EQUAL, RQ_BELONGS_TO, RQ_INCLUSION, RQ_DIVIDES]
                    .iter()
                    .any(|&r| l_pred == rq(self, r))
                {
                    // (the arguments are read in the branches only)
                    continue;
                }
                let (left, right) = (l_args[0].clone(), l_args[1].clone());
                let (li, ri) = (trm_info(&left) as usize, trm_info(&right) as usize);
                if l_pred == rq(self, RQ_LESS_OR_EQUAL) {
                    if rq(self, RQ_POSITIVE) > 0 && rq(self, RQ_NEGATIVE_) > 0 {
                        let l_pos = self.eq.attr_neg(&self.tabs, li, RQ_POSITIVE);
                        let l_neg = self.eq.attr_neg(&self.tabs, li, RQ_NEGATIVE_);
                        let r_pos = self.eq.attr_neg(&self.tabs, ri, RQ_POSITIVE);
                        let r_neg = self.eq.attr_neg(&self.tabs, ri, RQ_NEGATIVE_);
                        let steps = [
                            (l_pos == Some(1), ri, RQ_POSITIVE, 1, 26),
                            (r_neg == Some(1), li, RQ_NEGATIVE_, 1, 27),
                            (l_neg == Some(0), ri, RQ_NEGATIVE_, 0, 28),
                            (r_pos == Some(0), li, RQ_POSITIVE, 0, 29),
                        ];
                        for (cond, k, r, neg, contr) in steps {
                            if cond {
                                let (a, ok) = self.insert_builtin_attr(k, r, neg);
                                added_attr |= a;
                                if !ok {
                                    self.set_contr(contr);
                                    return true;
                                }
                            }
                        }
                        if rq(self, RQ_ZERO) > 0 {
                            let l_zero = self.eq.attr_neg(&self.tabs, li, RQ_ZERO);
                            let r_zero = self.eq.attr_neg(&self.tabs, ri, RQ_ZERO);
                            let steps = [
                                (
                                    r_zero == Some(0) && l_neg == Some(0),
                                    ri,
                                    RQ_POSITIVE,
                                    1,
                                    30,
                                ),
                                (
                                    l_zero == Some(0) && r_pos == Some(0),
                                    li,
                                    RQ_NEGATIVE_,
                                    1,
                                    31,
                                ),
                            ];
                            for (cond, k, r, neg, contr) in steps {
                                if cond {
                                    let (a, ok) = self.insert_builtin_attr(k, r, neg);
                                    added_attr |= a;
                                    if !ok {
                                        self.set_contr(contr);
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    let (nr, nl) = (self.eq.num(ri as i32), self.eq.num(li as i32));
                    if nr.determined
                        && nl.determined
                        && is_rational_gt(&nl.numeric_value, &nr.numeric_value)
                    {
                        self.set_contr(32);
                        return true;
                    }
                } else if l_pred == rq(self, RQ_BELONGS_TO) {
                    if rq(self, RQ_EMPTY) > 0 {
                        let nr = rq(self, RQ_EMPTY);
                        let tabs = &self.tabs;
                        self.eq.sc_mut(ri).insert_attr(tabs, nr, 0, Vec::new());
                    }
                    if !self.eq.sc(ri).consistent {
                        self.set_contr(33);
                        return true;
                    }
                    if rq(self, RQ_ELEMENT) > 0 {
                        let ty = new_standard_typ(
                            IK_TYP_MODE,
                            AttrCollection::new(),
                            AttrCollection::new(),
                            rq(self, RQ_ELEMENT),
                            vec![right.clone()],
                        );
                        self.insert_type(ty, li);
                    }
                } else if l_pred == rq(self, RQ_INCLUSION)
                    && rq(self, RQ_ELEMENT) > 0
                    && rq(self, RQ_POWER_SET) > 0
                {
                    let mut r2 = new_func_trm(rq(self, RQ_POWER_SET), vec![right.clone()]);
                    self.y_term(&mut r2);
                    let ty = new_standard_typ(
                        IK_TYP_MODE,
                        AttrCollection::new(),
                        AttrCollection::new(),
                        rq(self, RQ_ELEMENT),
                        vec![r2],
                    );
                    self.insert_type(ty, trm_info(&left) as usize);
                } else if l_pred == rq(self, RQ_DIVIDES) {
                    let (nr, nl) = (self.eq.num(ri as i32), self.eq.num(li as i32));
                    if nr.determined
                        && nl.determined
                        && is_integer_number(&nl.numeric_value)
                        && is_integer_number(&nr.numeric_value)
                        && !divides(&nl.numeric_value.re.num, &nr.numeric_value.re.num)
                    {
                        self.set_contr(320);
                        return true;
                    }
                }
            }
        }
        false
    }

    /// "Zaszycie (czesciowe) BOOLE:11" of Equate; true for an exit
    fn boole_11(&mut self) -> bool {
        let n = self.eq.pos_bas.len();
        for _b11 in 0..n {
            for ii in 0..self.eq.pos_bas.len() {
                if self.eq.pos_bas[ii].sort != IK_FRM_PRED {
                    continue;
                }
                let (l_pred, l_args) = self.tabs.adjust_frm(&self.eq.pos_bas[ii]);
                if l_pred != self.tabs.rq(RQ_BELONGS_TO) {
                    continue;
                }
                let (left, right) = (l_args[0].clone(), l_args[1].clone());
                let ri = trm_info(&right) as usize;
                let mut l_typ_class: Vec<Typ> = Vec::new();
                for z in 0..self.eq.trm_s[ri].x_typ_class.len() {
                    let x = &self.eq.trm_s[ri].x_typ_class[z];
                    let (m, args) = self.tabs.adjust_typ(x);
                    if x.sort == IK_TYP_MODE && m == self.tabs.rq(RQ_ELEMENT) {
                        let a0 = trm_info(&args[0]) as usize;
                        let mut l = self.eq.trm_s[a0].eq_class;
                        while let Some(o) = l {
                            let t = self.eq.occs[o].trm.clone();
                            if t.sort == IK_TRM_FUNCTOR && t.func().0 == self.tabs.rq(RQ_POWER_SET)
                            {
                                let arg = t.func().1[0].clone();
                                let lti = trm_info(&arg) as usize;
                                let nr = self.tabs.rq(RQ_EMPTY);
                                let tabs = &self.tabs;
                                let sc = self.eq.sc_mut(lti);
                                sc.insert_attr(tabs, nr, 0, Vec::new());
                                if !sc.consistent {
                                    self.set_contr(34);
                                }
                                l_typ_class.push(new_standard_typ(
                                    IK_TYP_MODE,
                                    AttrCollection::new(),
                                    AttrCollection::new(),
                                    self.tabs.rq(RQ_ELEMENT),
                                    vec![arg],
                                ));
                            }
                            l = self.eq.occs[o].next;
                        }
                    }
                }
                if self.eq.contr > 0 {
                    return true;
                }
                for ty in l_typ_class {
                    self.insert_type(ty, trm_info(&left) as usize);
                }
            }
        }
        false
    }

    /// Whether the class `k` has a type with the radix of `l_typ`
    /// (DecreasingAttrs(lTyp, EqAttrs) and EqRadices)
    fn has_radix(&self, k: usize, l_typ: &Typ) -> bool {
        let tabs = &self.tabs;
        self.eq.trm_s[k].x_typ_class.iter().any(|x| {
            (l_typ.lower.items.is_empty()
                || l_typ
                    .lower
                    .is_subset_of(&x.upper, |a, b| e_attrs(tabs, a, b)))
                && tabs.eq_radices(l_typ, x)
        })
    }

    /// The loop of Equate on NegBas; true for an exit
    fn neg_bas_attrs(&mut self) -> bool {
        let mut added_attr = true;
        while added_attr {
            added_attr = false;
            for ii in 0..self.eq.neg_bas.len() {
                let sort = self.eq.neg_bas[ii].sort;
                match sort {
                    IK_FRM_ATTR | IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
                        let tabs = &self.tabs;
                        let eq = &self.eq;
                        let f = &eq.neg_bas[ii];
                        let (nr, args) = f.pred();
                        if sort == IK_FRM_ATTR {
                            let last = args.last().expect("MizAssert 2513");
                            let a = get_attr(
                                tabs,
                                eq.sc(trm_info(last) as usize),
                                nr,
                                &args[..args.len() - 1],
                            );
                            if matches!(a, Some(a) if a.neg == 1) {
                                self.set_contr(35);
                                return true;
                            }
                        }
                        for p in &eq.pos_bas {
                            if p.sort == f.sort
                                && p.pred().0 == nr
                                && e_trm_lists(tabs, p.pred().1, args)
                            {
                                self.set_contr(36);
                                return true;
                            }
                        }
                    }
                    IK_FRM_PRED => {
                        let (l_pred, l_args) = self.tabs.adjust_frm(&self.eq.neg_bas[ii]);
                        let rq = |k: &Kernel, r: usize| k.tabs.rq(r);
                        // (the arguments are read in the branches only)
                        let two = [RQ_LESS_OR_EQUAL, RQ_BELONGS_TO, RQ_INCLUSION, RQ_DIVIDES]
                            .iter()
                            .any(|&r| l_pred == rq(self, r));
                        if two {
                            let (left, right) = (l_args[0].clone(), l_args[1].clone());
                            let (li, ri) = (trm_info(&left) as usize, trm_info(&right) as usize);
                            if l_pred == rq(self, RQ_LESS_OR_EQUAL) {
                                if rq(self, RQ_POSITIVE) > 0 && rq(self, RQ_NEGATIVE_) > 0 {
                                    let l_pos = self.eq.attr_neg(&self.tabs, li, RQ_POSITIVE);
                                    let r_neg = self.eq.attr_neg(&self.tabs, ri, RQ_NEGATIVE_);
                                    let steps = [
                                        (l_pos == Some(0), ri, RQ_NEGATIVE_, 37),
                                        (r_neg == Some(0), li, RQ_POSITIVE, 38),
                                    ];
                                    for (cond, k, r, contr) in steps {
                                        if cond {
                                            let (a, ok) = self.insert_builtin_attr(k, r, 1);
                                            added_attr |= a;
                                            if !ok {
                                                self.set_contr(contr);
                                                return true;
                                            }
                                        }
                                    }
                                }
                                let (nr, nl) = (self.eq.num(ri as i32), self.eq.num(li as i32));
                                if nr.determined
                                    && nl.determined
                                    && is_rational_le(&nl.numeric_value, &nr.numeric_value)
                                {
                                    self.set_contr(39);
                                    return true;
                                }
                            } else if l_pred == rq(self, RQ_BELONGS_TO) && rq(self, RQ_ELEMENT) > 0
                            {
                                if self.eq.attr_neg(&self.tabs, ri, RQ_EMPTY) == Some(0) {
                                    let l_typ = new_standard_typ(
                                        IK_TYP_MODE,
                                        AttrCollection::new(),
                                        AttrCollection::new(),
                                        rq(self, RQ_ELEMENT),
                                        vec![right.clone()],
                                    );
                                    if self.has_radix(li, &l_typ) {
                                        self.set_contr(40);
                                        return true;
                                    }
                                }
                            } else if l_pred == rq(self, RQ_INCLUSION)
                                && rq(self, RQ_ELEMENT) > 0
                                && rq(self, RQ_POWER_SET) > 0
                            {
                                let mut r2 =
                                    new_func_trm(rq(self, RQ_POWER_SET), vec![right.clone()]);
                                self.y_term(&mut r2);
                                let l_typ = new_standard_typ(
                                    IK_TYP_MODE,
                                    AttrCollection::new(),
                                    AttrCollection::new(),
                                    rq(self, RQ_ELEMENT),
                                    vec![r2],
                                );
                                if self.has_radix(trm_info(&left) as usize, &l_typ) {
                                    self.set_contr(41);
                                    return true;
                                }
                            } else if l_pred == rq(self, RQ_DIVIDES) {
                                let (nr, nl) = (self.eq.num(ri as i32), self.eq.num(li as i32));
                                if nr.determined
                                    && nl.determined
                                    && is_integer_number(&nl.numeric_value)
                                    && is_integer_number(&nr.numeric_value)
                                    && divides(&nl.numeric_value.re.num, &nr.numeric_value.re.num)
                                {
                                    self.set_contr(321);
                                    return true;
                                }
                            }
                        }
                        let tabs = &self.tabs;
                        let eq = &self.eq;
                        if eq.pos_bas.iter().any(|p| e_frms(tabs, p, &eq.neg_bas[ii])) {
                            self.set_contr(42);
                            return true;
                        }
                    }
                    IK_FRM_QUAL => {
                        let tabs = &self.tabs;
                        let eq = &self.eq;
                        let FrmKind::Qual { trm, typ } = &eq.neg_bas[ii].kind else {
                            unreachable!()
                        };
                        if eq.trm_s[trm_info(trm) as usize]
                            .x_typ_class
                            .iter()
                            .any(|x| tabs.eq_radices(typ, x))
                        {
                            self.set_contr(43);
                            return true;
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// DispEquations: the structures of Equate freed (they are
    /// initialized again by the next Equate)
    pub fn disp_equations(&mut self) {
        let eq = &mut self.eq;
        eq.neg_bas.clear();
        eq.pos_bas.clear();
        eq.d_trm.clear();
        for l in eq.func_trm_list.iter_mut() {
            l.clear();
        }
        eq.fr_oper = SortedOccs::default();
        eq.choice_term = SortedOccs::default();
        eq.allowed_ccluster.clear();
        eq.allowed_fcluster.clear();
        eq.fcluster_by_head.clear();
        eq.fcluster_unkeyed.clear();
        eq.ccluster_by_radix.clear();
        eq.ccluster_needs.clear();
        eq.dependencies.clear();
        eq.an_eq_stack = NatSet::default();
        for s in eq.trm_s.iter_mut() {
            s.super_cluster = None;
        }
    }

    /// DispEqClassInTrms: the classes' members and types freed
    pub fn disp_eq_class_in_trms(&mut self) {
        for s in self.eq.trm_s.iter_mut().skip(1) {
            s.x_typ_class.clear();
        }
    }

    /// EqFingerprint of tests/checker/tracechk.pas (the trace record F):
    /// a hash of the classes after Equate
    pub fn eq_fingerprint(&self) -> i32 {
        let mut fp: i64 = 2166136261 & 0x7FFF_FFFF;
        let mut mix = |v: i64| fp = ((fp ^ (v & 0x7FFF_FFFF)) * 16777619) & 0x7FFF_FFFF;
        let mix_args = |mix: &mut dyn FnMut(i64), args: &[Trm]| {
            for a in args {
                if a.sort == IK_TRM_EQ_CONST {
                    mix(a.var_nr() as i64);
                } else {
                    mix(-(a.sort as i64));
                }
            }
        };
        let eq = &self.eq;
        for ii in 1..=eq.trm_nbr as usize {
            let s = &eq.trm_s[ii];
            if s.eq_class.is_none() {
                continue;
            }
            mix(ii as i64);
            mix(s.term.var_nr() as i64);
            mix(s.num_value.determined as i64);
            let mut l = s.eq_class;
            while let Some(o) = l {
                let t = &eq.occs[o].trm;
                mix(t.sort as i64);
                match t.sort {
                    IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG | IK_TRM_SCH_FUNC
                    | IK_TRM_PRIV_FUNC => {
                        mix(t.func().0 as i64);
                        mix_args(&mut mix, t.func().1);
                    }
                    IK_TRM_INF_CONST | IK_TRM_NUMERAL => mix(t.var_nr() as i64),
                    _ => {}
                }
                l = eq.occs[o].next;
            }
            let sc = eq.sc(ii);
            mix(sc.items.len() as i64);
            for a in &sc.items {
                mix(a.nr as i64);
                mix(a.neg as i64);
                mix_args(&mut mix, &a.args);
            }
            mix(s.x_typ_class.len() as i64);
            for t in &s.x_typ_class {
                mix(t.sort as i64);
                mix(t.mod_nr as i64);
                mix(t.upper.items.len() as i64);
            }
        }
        fp as i32
    }
}
