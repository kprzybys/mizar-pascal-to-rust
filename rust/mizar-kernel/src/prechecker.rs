// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/prechecker.pas: the normal form of an inference
//! (PreCheck), with the lattice of evaluations (PreInstCollection), and
//! the expansions it uses: the definitional ones (ExpandAtomicAsTrue,
//! WellMatchedExpansions) and those of the ellipses (kernel/ellipses.pas,
//! "for CHECKER": ExpandFlexAsTrue, ExpandFlex).
//!
//! The procedure variables InitVarBase, SetVarInTrm and NewVariable (and
//! gBasicPtr) are chosen by `PreGlobals::free_vars`: the constant
//! versions PreCheck sets (InitConstBase, SetConstInTrm, NewConst; Basic)
//! or the free ones of the unifier's Verify and Unifiable
//! (InitFreeVarBase, SetFreeVarInTrm, NewFreeVar; FreeBasic). The MDEBUG
//! blocks are not ported.

use crate::builtin::RQ_ZERO_NUMBER;
use crate::correl::{
    change_bound, copy_exp_frm, copy_exp_typ, copy_term, copy_term_list, cp_frm, eq_frm,
    inst_cluster, new_conj, new_disj, new_neg, new_neg_dis, new_qual_frm, new_univ, new_verum,
    within_frm, within_typ, AttrCollection, CopyCtx, Frm, FrmKind, Trm,
};
use crate::enums::ConstructorsKind;
use crate::identify::DefPart;
use crate::lexicon::*;
use crate::limits::MAX_VAR_NBR;
use crate::Kernel;

/// MaxInstNbr (limits)
pub const MAX_INST_NBR: usize = 6000;
/// EvalLimit, EvalDelta
const EVAL_LIMIT: usize = 4;
const EVAL_DELTA: usize = 4;

/// A NatFunc of the lattice (an evaluation): the pairs (number of a
/// basic formula, 1 for true or 0 for false), sorted by the number. The
/// evaluations in the collections are consistent.
pub type Eval = Vec<(i32, i32)>;

fn search_pair(e: &Eval, x: i32) -> (bool, usize) {
    let i = e.partition_point(|&(a, _)| a < x);
    (i < e.len() && e[i].0 == x, i)
}

/// NatFunc.HasInDom
pub fn has_in_dom(e: &Eval, x: i32) -> bool {
    search_pair(e, x).0
}

/// NatFunc.Value (NatSetError coDuplicate, a RunError, if x is not in
/// the domain)
pub fn value(e: &Eval, x: i32) -> i32 {
    let (found, i) = search_pair(e, x);
    assert!(found, "NatSetError coDuplicate (NatFunc.Value)");
    e[i].1
}

/// NatFunc.JoinAtom: the copy enlarged by `b` (EnlargeBy), nil if it is
/// refuted
pub fn join_atom(a: &Eval, b: &Eval) -> Option<Eval> {
    if b.is_empty() {
        return Some(a.clone());
    }
    let mut res = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => {
                res.push(a[i]);
                i += 1;
            }
            std::cmp::Ordering::Equal => {
                if a[i] != b[j] {
                    return None;
                }
                res.push(a[i]);
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Greater => {
                res.push(b[j]);
                j += 1;
            }
        }
    }
    res.extend_from_slice(&a[i..]);
    res.extend_from_slice(&b[j..]);
    Some(res)
}

/// NatFunc.WeakerThan: `a` is a subfunction of `b`
pub fn weaker_than(a: &Eval, b: &Eval) -> bool {
    // Both are sorted by key: one merge pass instead of two binary
    // searches per pair (same result as HasInDom + Value).
    if a.len() > b.len() {
        return false;
    }
    let mut j = 0;
    for &(x, y) in a {
        while j < b.len() && b[j].0 < x {
            j += 1;
        }
        if j == b.len() || b[j].0 != x || b[j].1 != y {
            return false;
        }
        j += 1;
    }
    true
}

/// NatFunc.CompareWith: -1 if `a` is a subfunction of `b` (tried when
/// Count <= b.Count; 0 if it fails), 1 if `b` is one of `a`, else 0
pub fn compare_with(a: &Eval, b: &Eval) -> i32 {
    if a.len() <= b.len() {
        return if weaker_than(a, b) { -1 } else { 0 };
    }
    if weaker_than(b, a) {
        1
    } else {
        0
    }
}

/// Not in Pascal: one bit per pair of an evaluation (a hash of the pair),
/// OR-ed. WeakerThan(a, b) needs every pair of `a` in `b`, so it fails
/// when `a` has a bit that `b` lacks: the merge is tried only otherwise.
#[inline]
fn pair_bit(k: i32, v: i32) -> u64 {
    let h = (k as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (v as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    1u64 << (h >> 58)
}

#[inline]
fn eval_sig(e: &Eval) -> u64 {
    e.iter().fold(0, |s, &(k, v)| s | pair_bit(k, v))
}

/// WeakerThan(a, b) with the signatures of `a` and `b`
#[inline]
fn weaker_than_sig(a: &Eval, sa: u64, b: &Eval, sb: u64) -> bool {
    sa & !sb == 0 && weaker_than(a, b)
}

/// TLatStatus (Top < Generator < Regular)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatStatus {
    Top,
    Generator,
    Regular,
}

/// PreInstCollection: the disjunction of the evaluations (each a
/// conjunction). Top (Status = Top: Items nil, Count 1) is true, the
/// empty collection (Bottom) is false. Limit and Delta are kept: an
/// insertion into a full collection with Delta 0 is the overflow
/// (ListError coOverflow: Done, LatOvfl, Count 0, nOverflow).
///
/// Status Generator marks a collection whose items are shared with the
/// unifier's cache (FreeVarUnifs); here the items are values, so it only
/// selects the paths Pascal takes (JoinWith's one-item path is for
/// Regular collections only). Done frees only a Regular collection (it
/// does nothing for Top and Generator ones, gLatStatus being Regular):
/// `Done; Count:=0` of a Top collection leaves Status Top with Count 0
/// (`top_count`).
#[derive(Clone, Debug)]
pub struct PreInst {
    /// Items (empty for Top: nil)
    pub items: Vec<Eval>,
    pub status: LatStatus,
    /// The Count of a Top collection (1, or 0 after `Done; Count:=0`)
    top_count: usize,
    limit: usize,
    delta: usize,
    pub overflow: bool,
}

impl PreInst {
    /// Init(ALimit, ADelta) (Status, left undefined by Pascal, is Regular)
    fn init(limit: usize, delta: usize) -> PreInst {
        PreInst {
            items: Vec::new(),
            status: LatStatus::Regular,
            top_count: 0,
            limit,
            delta,
            overflow: false,
        }
    }

    /// InitTop
    pub fn init_top() -> PreInst {
        PreInst {
            items: Vec::new(),
            status: LatStatus::Top,
            top_count: 1,
            limit: 1,
            delta: 0,
            overflow: false,
        }
    }

    /// InitBottom
    pub fn init_bottom() -> PreInst {
        PreInst::init(0, 0)
    }

    /// InitSingle (SingleEval)
    pub fn init_single(e: Eval) -> PreInst {
        let mut c = PreInst::init(1, 0);
        c.items.push(e);
        c
    }

    /// Status = Top
    pub fn is_top(&self) -> bool {
        self.status == LatStatus::Top
    }

    /// Count
    pub fn count(&self) -> usize {
        if self.is_top() {
            self.top_count
        } else {
            self.items.len()
        }
    }

    /// Done (frees only a Regular collection)
    fn done(&mut self) {
        if self.status == LatStatus::Regular {
            self.items.clear();
            self.limit = 0;
        }
    }

    /// `Done; Count:=0`
    pub fn done_count0(&mut self) {
        self.done();
        self.items.clear();
        self.top_count = 0;
    }

    /// SetLimit
    fn set_limit(&mut self, n: usize) {
        self.limit = n.max(self.items.len());
    }

    /// Insert (MCollection.AtInsert at Count) with ListError
    fn insert(&mut self, e: Eval, lat_ovfl: &mut bool) {
        if self.limit == self.items.len() {
            if self.delta == 0 {
                // ListError(coOverflow)
                self.overflow = true;
                *lat_ovfl = true;
                self.done_count0();
                return;
            }
            self.limit += self.delta;
        }
        self.items.push(e);
    }

    /// InsertAndAbsorb
    pub fn insert_and_absorb(&mut self, e: Eval, lat_ovfl: &mut bool) {
        let mut i = 0;
        while i < self.items.len() {
            match compare_with(&self.items[i], &e) {
                0 => i += 1,
                1 => {
                    // ItIsWeaker
                    self.items[i] = e;
                    let k = i;
                    i += 1;
                    while i < self.items.len() {
                        if weaker_than(&self.items[k], &self.items[i]) {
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
        self.insert(e, lat_ovfl);
    }

    /// InsertAndAbsorb with the signatures (`eval_sig`) of the items kept
    /// in `sigs` (same result: a pair is compared only when the
    /// signatures allow WeakerThan)
    fn insert_and_absorb_sig(
        &mut self,
        e: Eval,
        se: u64,
        sigs: &mut Vec<u64>,
        lat_ovfl: &mut bool,
    ) {
        debug_assert!(sigs.len() == self.items.len());
        let mut i = 0;
        while i < self.items.len() {
            // CompareWith(Items[i], e)
            let a = &self.items[i];
            let c = if a.len() <= e.len() {
                if weaker_than_sig(a, sigs[i], &e, se) {
                    -1
                } else {
                    0
                }
            } else if weaker_than_sig(&e, se, a, sigs[i]) {
                1
            } else {
                0
            };
            match c {
                0 => i += 1,
                1 => {
                    // ItIsWeaker
                    self.items[i] = e;
                    sigs[i] = se;
                    let k = i;
                    i += 1;
                    // the kept items move down once
                    let mut kept = i;
                    while i < self.items.len() {
                        if !weaker_than_sig(&self.items[k], sigs[k], &self.items[i], sigs[i]) {
                            self.items.swap(kept, i);
                            sigs[kept] = sigs[i];
                            kept += 1;
                        }
                        i += 1;
                    }
                    self.items.truncate(kept);
                    sigs.truncate(kept);
                    return;
                }
                _ => return,
            }
        }
        self.insert(e, lat_ovfl);
        if self.items.len() == sigs.len() + 1 {
            sigs.push(se);
        } else {
            // the overflow emptied the items
            sigs.clear();
            sigs.extend(self.items.iter().map(eval_sig));
        }
    }

    /// UnionWith
    pub fn union_with(&mut self, other: PreInst, lat_ovfl: &mut bool) {
        if self.overflow {
            return;
        }
        if other.overflow {
            self.done_count0();
            self.overflow = true;
            return;
        }
        if self.count() == 0 {
            *self = other;
            return;
        }
        if self.is_top() {
            return;
        }
        if other.count() == 0 {
            return;
        }
        if other.is_top() {
            self.done();
            *self = PreInst::init_top();
            return;
        }
        // (ReNew of a Generator: the items are values here)
        self.status = LatStatus::Regular;
        self.set_limit(self.items.len() + other.items.len());
        let mut sigs: Vec<u64> = self.items.iter().map(eval_sig).collect();
        for e in other.items {
            let se = eval_sig(&e);
            self.insert_and_absorb_sig(e, se, &mut sigs, lat_ovfl);
            if self.overflow {
                return;
            }
        }
        self.set_limit(0);
        self.status = LatStatus::Regular;
    }

    /// JoinWith
    pub fn join_with(&mut self, other: PreInst, lat_ovfl: &mut bool) {
        if self.is_top() {
            *self = other;
            return;
        }
        if other.is_top() {
            return;
        }
        if other.count() == 0 {
            if self.status == LatStatus::Generator {
                self.items.clear();
                self.limit = 0;
            } else {
                self.done();
            }
            return;
        }
        if self.items.is_empty() {
            return;
        }
        let new_size = (self.items.len() * other.items.len()).min(MAX_INST_NBR);
        if new_size == 1 && self.status == LatStatus::Regular {
            match join_atom(&self.items[0], &other.items[0]) {
                Some(a) => self.items[0] = a,
                None => {
                    self.items.clear();
                    self.done();
                }
            }
            return;
        }
        let old = std::mem::take(&mut self.items);
        self.limit = 0;
        self.set_limit(new_size);
        let old_sigs: Vec<u64> = old.iter().map(eval_sig).collect();
        let mut sigs: Vec<u64> = Vec::new();
        for z in &other.items {
            let sz = eval_sig(z);
            for (z1, &s1) in old.iter().zip(&old_sigs) {
                if let Some(a) = join_atom(z1, z) {
                    // the pairs of the join are those of z1 and z
                    self.insert_and_absorb_sig(a, s1 | sz, &mut sigs, lat_ovfl);
                }
                if self.overflow {
                    return;
                }
            }
        }
        self.set_limit(0);
        self.status = LatStatus::Regular;
    }

    /// JoinWithAtom(fElem, fColl): the items of `coll` enlarged by `elem`
    /// (the refuted ones dropped; no absorption)
    pub fn join_with_atom(elem: &Eval, coll: &PreInst, lat_ovfl: &mut bool) -> PreInst {
        let mut c = PreInst::init(coll.count(), 0);
        for z in 0..coll.count() {
            let item = coll.items.get(z).expect("JoinWithAtom: nil Items");
            if let Some(a) = join_atom(item, elem) {
                c.insert(a, lat_ovfl);
            }
            if c.overflow {
                return c;
            }
        }
        c.set_limit(c.items.len());
        c.status = LatStatus::Regular;
        c
    }

    /// JoinInstList(aUnifColl): the join of the collections of the
    /// ULCollection `coll` (consumed)
    pub fn join_inst_list(mut coll: Vec<PreInst>, lat_ovfl: &mut bool) -> PreInst {
        if coll.is_empty() {
            return PreInst::init_top();
        }
        while coll.len() > 1 {
            let l_insts = coll.pop().unwrap();
            if l_insts.count() == 1 {
                let l_obj = l_insts.items.first().expect("JoinInstList: nil Items");
                let mut coll1: Vec<PreInst> = Vec::with_capacity(coll.len());
                for c in &coll {
                    let l_list = PreInst::join_with_atom(l_obj, c, lat_ovfl);
                    ul_insert(&mut coll1, l_list);
                }
                coll = coll1;
            } else {
                let mut l_insts1 = coll.pop().unwrap();
                l_insts1.join_with(l_insts, lat_ovfl);
                if l_insts1.overflow {
                    let mut r = PreInst::init_bottom();
                    r.overflow = true;
                    return r;
                }
                ul_insert(&mut coll, l_insts1);
            }
        }
        coll.pop().unwrap()
    }
}

/// ULCollection.Insert: sorted by Count, decreasing; a collection goes
/// after those with a Count not smaller (Compare never gives 0)
pub fn ul_insert(coll: &mut Vec<PreInst>, c: PreInst) {
    let n = c.count();
    let i = coll.partition_point(|x| x.count() >= n);
    coll.insert(i, c);
}

/// The globals of prechecker (ConstOvfl, LatOvfl, TrivialError,
/// gVarNbr, Basic, ConstBase) and gZeroFunctor of ellipses (kept from
/// one ExpandFlex to the next)
#[derive(Debug, Default)]
pub struct PreGlobals {
    pub const_ovfl: bool,
    pub lat_ovfl: bool,
    pub trivial_error: bool,
    /// gVarNbr
    pub var_nbr: i32,
    /// ConstBase
    pub const_base: i32,
    /// Basic: the atomic formulas of the normal form
    pub basic: Vec<Frm>,
    /// gZeroFunctor (ellipses)
    pub zero_functor: Option<Trm>,
    /// The procedure variables InitVarBase, SetVarInTrm, NewVariable are
    /// the unifier's (InitFreeVarBase, SetFreeVarInTrm, NewFreeVar) and
    /// gBasicPtr is FreeBasic; false: the constant versions PreCheck
    /// sets (InitConstBase, SetConstInTrm, NewConst) and Basic. Set by
    /// PreCheck and by the unifier's Unifiable/Verify, never reset.
    pub free_vars: bool,
    /// FreeVarType (unifier): the types of the free variables
    pub free_var_type: Vec<crate::correl::Typ>,
    /// FreeVarBase (unifier)
    pub free_var_base: i32,
    /// FreeBasic (unifier): the atomic formulas of the clauses
    pub free_basic: Vec<Frm>,
}

/// SetConstInTrm (with BoundVarNbr and ConstBase)
fn set_const_in_trm(t: &mut Trm, bound_var_nbr: i32, const_base: i32) {
    if t.sort == IK_TRM_BOUND {
        let nr = t.var_nr_mut();
        if *nr > bound_var_nbr {
            *nr -= bound_var_nbr;
        } else {
            t.sort = IK_TRM_CONSTANT;
            *t.var_nr_mut() += const_base;
        }
    }
}

/// SetFreeVarInTrm (unifier; with BoundVarNbr and FreeVarBase)
fn set_free_var_in_trm(t: &mut Trm, bound_var_nbr: i32, free_var_base: i32) {
    if t.sort == IK_TRM_BOUND {
        let nr = t.var_nr_mut();
        if *nr > bound_var_nbr {
            *nr -= bound_var_nbr;
        } else {
            t.sort = IK_TRM_FREE_VAR;
            *t.var_nr_mut() += free_var_base;
        }
    }
}

/// BasicFrmNr
pub fn basic_frm_nr(tabs: &crate::correl::Tables, f: &Frm, basic: &[Frm]) -> i32 {
    basic
        .iter()
        .position(|b| eq_frm(tabs, f, b))
        .map_or(-1, |i| i as i32)
}

/// The conjuncts of a ConjFrmObj
fn conjuncts(f: &Frm) -> &Vec<Frm> {
    match &f.kind {
        FrmKind::Conj { conjuncts } => conjuncts,
        _ => panic!("Conjuncts of a non-conjunction"),
    }
}

impl Kernel {
    /// NewBasic(fFrm, true): the number of the basic formula equal
    /// (EqFrm) to `f`, inserted if there is none
    fn new_basic(&mut self, f: Frm) -> i32 {
        // gBasicPtr
        let basic = if self.pre.free_vars {
            &mut self.pre.free_basic
        } else {
            &mut self.pre.basic
        };
        let i = basic_frm_nr(&self.tabs, &f, basic);
        if i >= 0 {
            return i;
        }
        basic.push(f);
        basic.len() as i32 - 1
    }

    /// WithinFormula(f, SetVarInTrm)
    fn set_var_in_frm(&self, f: &mut Frm) {
        let bvn = self.bound_var_nbr;
        if self.pre.free_vars {
            let base = self.pre.free_var_base;
            within_frm(f, &mut |t| set_free_var_in_trm(t, bvn, base));
        } else {
            let base = self.pre.const_base;
            within_frm(f, &mut |t| set_const_in_trm(t, bvn, base));
        }
    }

    /// The atomic case of NormalizeAsTrue/False: the basic formula with
    /// the value
    fn normalize_atomic(&mut self, f: &Frm, val: i32) -> PreInst {
        let mut s = cp_frm(f);
        self.set_var_in_frm(&mut s);
        let nr = self.new_basic(s);
        PreInst::init_single(vec![(nr, val)])
    }

    /// PreInstCollection.NormalizeAsFalse
    pub fn normalize_as_false(&mut self, f: &Frm) -> PreInst {
        match f.sort {
            IK_FRM_NEG => self.normalize_as_true(f.neg_arg_ref()),
            IK_FRM_CONJ => {
                let mut res = PreInst::init_bottom();
                for c in conjuncts(f) {
                    let l = self.normalize_as_false(c);
                    let mut ovfl = self.pre.lat_ovfl;
                    res.union_with(l, &mut ovfl);
                    self.pre.lat_ovfl = ovfl;
                }
                res
            }
            IK_FRM_VERUM => PreInst::init_bottom(),
            _ => self.normalize_atomic(f, 0),
        }
    }

    /// PreInstCollection.NormalizeAsTrue
    pub fn normalize_as_true(&mut self, f: &Frm) -> PreInst {
        match f.sort {
            IK_FRM_NEG => self.normalize_as_false(f.neg_arg_ref()),
            IK_FRM_CONJ => {
                let mut res = PreInst::init_top();
                for c in conjuncts(f) {
                    let l = self.normalize_as_true(c);
                    let mut ovfl = self.pre.lat_ovfl;
                    res.join_with(l, &mut ovfl);
                    self.pre.lat_ovfl = ovfl;
                }
                res
            }
            IK_FRM_VERUM => PreInst::init_top(),
            _ => self.normalize_atomic(f, 1),
        }
    }

    /// DistributeQuantifiers (BoundVarNbr is the kernel's)
    pub fn distribute_quantifiers(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_NEG => new_neg_dis(self.distribute_quantifiers(f.neg_arg_ref())),
            IK_FRM_CONJ => {
                let mut l = new_verum();
                for c in conjuncts(f) {
                    let d = self.distribute_quantifiers(c);
                    l = new_conj(l, d);
                }
                l
            }
            IK_FRM_UNIV => {
                let FrmKind::Univ { typ, scope, .. } = &f.kind else {
                    unreachable!()
                };
                self.bound_var_nbr += 1;
                let mut l = self.distribute_quantifiers(scope);
                let bvn = self.bound_var_nbr;
                let res = if l.sort == IK_FRM_CONJ {
                    let FrmKind::Conj { conjuncts } = &mut l.kind else {
                        unreachable!()
                    };
                    for c in conjuncts.iter_mut() {
                        // CheckQuantified
                        let mut non_fictitious = false;
                        within_frm(c, &mut |t| {
                            if t.sort == IK_TRM_BOUND && t.var_nr() == bvn {
                                non_fictitious = true;
                            }
                        });
                        if non_fictitious {
                            let s = std::mem::replace(c, new_verum());
                            *c = new_univ(copy_exp_typ(typ), s);
                        } else {
                            // RemoveFictitious
                            within_frm(c, &mut |t| {
                                if t.sort == IK_TRM_BOUND && t.var_nr() > bvn {
                                    *t.var_nr_mut() -= 1;
                                }
                            });
                        }
                    }
                    l
                } else {
                    new_univ(copy_exp_typ(typ), l)
                };
                self.bound_var_nbr -= 1;
                res
            }
            IK_FRM_PRIV_PRED => {
                let exp = f.pred_exp_ref();
                if exp.sort != IK_ERROR {
                    self.distribute_quantifiers(exp)
                } else {
                    copy_exp_frm(f)
                }
            }
            IK_FRM_SCH_PRED | IK_FRM_ATTR | IK_FRM_PRED | IK_FRM_QUAL | IK_FRM_THESIS
            | IK_FRM_VERUM | IK_FRM_FLEX_CONJ | IK_ERROR => copy_exp_frm(f),
            s => panic!("RunTimeError 2040: DistributeQuantifiers of sort {s}"),
        }
    }

    /// NewConst (NewVariable): FixedVar[gVarNbr+1] of the type with the
    /// bound variables made constants; ConstOvfl past MaxVarNbr
    fn new_const(&mut self, typ: &crate::correl::Typ) {
        if self.pre.var_nbr >= MAX_VAR_NBR as i32 {
            self.pre.const_ovfl = true;
            return;
        }
        let mut t = typ.clone();
        let (bvn, base) = (self.bound_var_nbr, self.pre.const_base);
        within_typ(&mut t, &mut |x| set_const_in_trm(x, bvn, base));
        self.pre.var_nbr += 1;
        self.collect_const_in_typ(&mut t);
        let v = &mut self.fixed_var[self.pre.var_nbr as usize];
        v.typ = Some(t);
        v.def = None;
    }

    /// NewFreeVar (NewVariable of the unifier): the type with the bound
    /// variables made free variables appended to FreeVarType
    fn new_free_var(&mut self, typ: &crate::correl::Typ) {
        let mut t = typ.clone();
        let (bvn, base) = (self.bound_var_nbr, self.pre.free_var_base);
        within_typ(&mut t, &mut |x| set_free_var_in_trm(x, bvn, base));
        self.pre.free_var_type.push(t);
    }

    /// The conjunction case of RemoveExtQuantifier/RemoveIntQuantifier:
    /// each conjunct processed, the conjunctions it gives flattened
    fn remove_quantifier_conj(&mut self, f: &mut Frm, ext: bool) {
        let FrmKind::Conj { conjuncts } = &mut f.kind else {
            unreachable!()
        };
        let old = std::mem::take(conjuncts);
        let mut res = Vec::with_capacity(old.len());
        for mut c in old {
            if ext {
                self.remove_ext_quantifier(&mut c);
            } else {
                self.remove_int_quantifier(&mut c);
            }
            if c.sort == IK_FRM_CONJ {
                let FrmKind::Conj { conjuncts } = c.kind else {
                    unreachable!()
                };
                res.extend(conjuncts);
            } else {
                res.push(c);
            }
        }
        let FrmKind::Conj { conjuncts } = &mut f.kind else {
            unreachable!()
        };
        *conjuncts = res;
    }

    /// The negation case: the other procedure on the argument, a double
    /// negation removed
    fn remove_quantifier_neg(&mut self, f: &mut Frm, ext: bool) {
        let FrmKind::Neg { arg } = &mut f.kind else {
            unreachable!()
        };
        if ext {
            self.remove_int_quantifier(arg);
        } else {
            self.remove_ext_quantifier(arg);
        }
        if arg.sort == IK_FRM_NEG {
            let inner = std::mem::replace(&mut **arg, new_verum());
            *f = inner.into_neg_arg();
        }
    }

    /// RemoveExtQuantifier: the universal quantifiers (of the positive
    /// positions) become constants
    pub fn remove_ext_quantifier(&mut self, f: &mut Frm) {
        match f.sort {
            IK_FRM_NEG => self.remove_quantifier_neg(f, true),
            IK_FRM_UNIV => {
                // InitVarBase
                if self.pre.free_vars {
                    self.pre.free_var_base = self.pre.free_var_type.len() as i32;
                } else {
                    self.pre.const_base = self.pre.var_nbr;
                }
                self.bound_var_nbr = 0;
                loop {
                    self.bound_var_nbr += 1;
                    let FrmKind::Univ { typ, scope, .. } =
                        std::mem::replace(&mut f.kind, FrmKind::Uniq)
                    else {
                        unreachable!()
                    };
                    if self.pre.free_vars {
                        self.new_free_var(&typ);
                    } else {
                        self.new_const(&typ);
                    }
                    *f = *scope;
                    if f.sort != IK_FRM_UNIV {
                        break;
                    }
                }
                self.set_var_in_frm(f);
                self.remove_ext_quantifier(f);
            }
            IK_FRM_CONJ => self.remove_quantifier_conj(f, true),
            IK_FRM_PRIV_PRED | IK_FRM_SCH_PRED | IK_FRM_ATTR | IK_FRM_PRED | IK_FRM_QUAL
            | IK_FRM_THESIS | IK_FRM_VERUM | IK_ERROR | IK_FRM_FLEX_CONJ => {}
            s => panic!("RunTimeError 2640: RemoveExtQuantifier of sort {s}"),
        }
    }

    /// RemoveIntQuantifier
    pub fn remove_int_quantifier(&mut self, f: &mut Frm) {
        match f.sort {
            IK_FRM_NEG => self.remove_quantifier_neg(f, false),
            IK_FRM_CONJ => self.remove_quantifier_conj(f, false),
            IK_FRM_UNIV | IK_FRM_PRIV_PRED | IK_FRM_SCH_PRED | IK_FRM_ATTR | IK_FRM_PRED
            | IK_FRM_QUAL | IK_FRM_THESIS | IK_FRM_VERUM | IK_ERROR | IK_FRM_FLEX_CONJ => {}
            s => panic!("RunTimeError 2641: RemoveIntQuantifier of sort {s}"),
        }
    }

    /// CreateInference: the negative qualifying formulas of each
    /// evaluation are replaced by the alternatives (an attribute of the
    /// lower cluster negated, the radix type false, a field of a
    /// structure of another type); the evaluations so made are appended
    fn create_inference(&mut self, nf: &mut PreInst) {
        let mut z = 0;
        let mut z_count = nf.count();
        while z < z_count {
            let mut l_qual: Vec<Frm> = Vec::new();
            let mut l_eval = nf.items[z].clone();
            for i in 0..self.pre.basic.len() as i32 {
                let e = &nf.items[z];
                if has_in_dom(e, i)
                    && value(e, i) == 0
                    && self.pre.basic[i as usize].sort == IK_FRM_QUAL
                {
                    // DeleteElem
                    let (_, k) = search_pair(&l_eval, i);
                    l_eval.remove(k);
                    l_qual.push(self.pre.basic[i as usize].clone());
                }
            }
            if !l_qual.is_empty() {
                let mut ovfl = self.pre.lat_ovfl;
                let mut l_normal_form = PreInst::init_single(l_eval);
                for l_frm in &l_qual {
                    let FrmKind::Qual { trm, typ } = &l_frm.kind else {
                        unreachable!()
                    };
                    let bvn = self.bound_var_nbr;
                    let l_subject = copy_term(trm, &mut CopyCtx::plain(bvn));
                    let mut l_qualification = (**typ).clone();
                    l_qualification.lower = AttrCollection::new();
                    l_qualification.upper = AttrCollection::new();
                    let l_qualified = self.new_basic(new_qual_frm(
                        copy_term(&l_subject, &mut CopyCtx::plain(bvn)),
                        l_qualification.clone(),
                    ));
                    let mut l_eval_list = PreInst::init(EVAL_LIMIT, EVAL_DELTA);
                    for a in &typ.lower.items {
                        let mut l_qual_typ = l_qualification.clone();
                        let c = self
                            .tabs
                            .at(ConstructorsKind::Attribute, a.nr)
                            .typ()
                            .upper
                            .clone();
                        let mut clu = inst_cluster(&c, &a.args, self.bound_var_nbr);
                        let args = copy_term_list(&a.args, &mut CopyCtx::plain(self.bound_var_nbr));
                        clu.insert_attr(&self.tabs, a.nr, (a.neg == 0) as u8, args);
                        let clu = self.collect_const_in_cluster(&clu);
                        l_qual_typ.upper = clu.clone();
                        l_qual_typ.lower = clu;
                        let s = copy_term(&l_subject, &mut CopyCtx::plain(self.bound_var_nbr));
                        let nb = self.new_basic(new_qual_frm(s, l_qual_typ));
                        l_eval_list.insert_and_absorb(vec![(nb, 1)], &mut ovfl);
                    }
                    let mut l_eval_list1 = PreInst::init_single(vec![(l_qualified, 0)]);
                    if l_qualification.sort == IK_TYP_STRUCT {
                        let ll_typ = self.copy_trm_type(&l_subject);
                        let w = self
                            .tabs
                            .widening_of(&l_qualification, ll_typ, self.bound_var_nbr);
                        if w.is_some() {
                            let st = self
                                .tabs
                                .at(ConstructorsKind::StructMode, l_qualification.mod_nr);
                            let aggr_nr = st
                                .structure
                                .as_ref()
                                .expect("not a structure")
                                .struct_mode_aggr_nr;
                            let coll = self
                                .tabs
                                .at(ConstructorsKind::Aggregate, aggr_nr)
                                .aggregate
                                .as_ref()
                                .expect("not an aggregate")
                                .aggr_coll
                                .clone();
                            let mut l_eval_list2 = PreInst::init(EVAL_LIMIT, EVAL_DELTA);
                            for sel in coll {
                                let ll_typ = self.copy_trm_type(&l_subject);
                                let Some(ll_typ) = self.tabs.widening_of(
                                    &l_qualification,
                                    ll_typ,
                                    self.bound_var_nbr,
                                ) else {
                                    continue;
                                };
                                let s =
                                    copy_term(&l_subject, &mut CopyCtx::plain(self.bound_var_nbr));
                                let ll_subject = self
                                    .recon_select_trm(sel, s, &ll_typ)
                                    .expect("CreateInference: ReconSelectTrm is nil");
                                let s =
                                    copy_term(&l_subject, &mut CopyCtx::plain(self.bound_var_nbr));
                                let ll_trm = self
                                    .recon_select_trm(sel, s, &l_qualification)
                                    .expect("CreateInference: ReconSelectTrm is nil");
                                let ll_qual = self.copy_trm_type(&ll_trm);
                                let nb = self.new_basic(new_qual_frm(ll_subject, ll_qual));
                                l_eval_list2.insert_and_absorb(vec![(nb, 0)], &mut ovfl);
                            }
                            l_eval_list1.join_with(l_eval_list2, &mut ovfl);
                        }
                    }
                    l_eval_list.union_with(l_eval_list1, &mut ovfl);
                    l_normal_form.join_with(l_eval_list, &mut ovfl);
                }
                self.pre.lat_ovfl = ovfl;
                nf.items.remove(z);
                z_count -= 1;
                // AppendTo (SetLimit(Count+fAnother.Count) first: no
                // overflow)
                nf.items.extend(l_normal_form.items);
                nf.limit = nf.items.len();
            } else {
                z += 1;
            }
        }
    }

    /// Matches(aWord, aArgs, ExDefinientia[d])
    fn matches_ex(&mut self, kind: u8, nr: i32, args: &[Trm], d: usize) -> bool {
        self.subst = crate::correl::empty_subst();
        let def = &self.ex_definientia[d];
        if kind != def.constr_kind || nr != def.constr_nr {
            return false;
        }
        if def.essentials.is_empty() {
            return true;
        }
        let ess = def.essentials.clone();
        let prims = def.primary_list.clone();
        self.init_essentials_args(args, &ess);
        self.check_loci_types_n(&prims)
    }

    /// InstSubstFrm
    pub fn inst_subst_frm(&self, f: &Frm) -> Frm {
        let mut inst: Vec<Option<&Trm>> = vec![None; crate::limits::MAX_INST_TRM_NBR + 1];
        for k in 1..=2 * crate::limits::MAX_ARG_NBR {
            match &self.subst[k] {
                Some(x) => inst[k] = Some(x),
                None => break,
            }
        }
        crate::correl::copy_frm(f, &mut CopyCtx::inst(&inst, self.bound_var_nbr))
    }

    /// WellMatchedExpansions: the expansions (instantiated) of the
    /// "means" definitions without assumptions and partial definientia
    /// that match, the last definitions first
    fn well_matched_expansions(&mut self, kind: u8, nr: i32, args: &[Trm]) -> Vec<Frm> {
        let mut exp = Vec::new();
        for i in (0..self.ex_definientia.len()).rev() {
            let d = &self.ex_definientia[i];
            if d.assumptions
                .as_ref()
                .is_some_and(|a| a.sort != IK_FRM_VERUM)
            {
                continue;
            }
            if !d.definiens.partial_definientia.is_empty() {
                continue;
            }
            if d.definiens.def_sort != b'm' {
                continue;
            }
            if self.matches_ex(kind, nr, args, i) {
                let other = match &self.ex_definientia[i].definiens.otherwise {
                    Some(DefPart::Frm(f)) => f,
                    _ => panic!("WellMatchedExpansions: nOtherwise is not a formula"),
                };
                if other.sort == IK_ERROR {
                    continue;
                }
                let mut f1 = cp_frm(other);
                let bvn = self.bound_var_nbr;
                within_frm(&mut f1, &mut |t| change_bound(t, bvn));
                exp.push(self.inst_subst_frm(&f1));
            } else {
                // DisposeSubstTrm
                self.subst = crate::correl::empty_subst();
            }
        }
        exp
    }

    /// AtomicFormulaExpansions
    fn atomic_formula_expansions(&mut self, f: &Frm) -> Vec<Frm> {
        let (nr, args) = match f.sort {
            IK_FRM_PRED => {
                let (nr, a) = self.tabs.adjust_frm(f);
                (nr, a.to_vec())
            }
            IK_FRM_ATTR => {
                let (nr, a) = self.tabs.adjust_attr_frm(f);
                (nr, a.to_vec())
            }
            _ => return Vec::new(),
        };
        self.well_matched_expansions(f.sort, nr, &args)
    }

    /// ExpandAtomicFormula
    fn expand_atomic_formula(&mut self, f: &Frm, sign: bool) -> Frm {
        let mut e = copy_exp_frm(f);
        let exps = self.atomic_formula_expansions(&e);
        for x in exps {
            e = if sign { new_conj(e, x) } else { new_disj(e, x) };
        }
        e
    }

    /// ExpandAtomicAsTrue
    pub fn expand_atomic_as_true(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_NEG => new_neg(self.expand_atomic_as_false(f.neg_arg_ref())),
            IK_FRM_CONJ => {
                let mut l = new_verum();
                for c in conjuncts(f) {
                    let x = self.expand_atomic_as_true(c);
                    l = new_conj(l, x);
                }
                l
            }
            IK_FRM_ATTR | IK_FRM_PRED => self.expand_atomic_formula(f, true),
            IK_FRM_QUAL | IK_FRM_VERUM | IK_FRM_THESIS | IK_FRM_UNIV | IK_FRM_SCH_PRED
            | IK_FRM_PRIV_PRED | IK_FRM_FLEX_CONJ | IK_ERROR => copy_exp_frm(f),
            s => panic!("RunTimeError 2801: ExpandAtomicAsTrue of sort {s}"),
        }
    }

    /// ExpandAtomicAsFalse
    pub fn expand_atomic_as_false(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_NEG => new_neg(self.expand_atomic_as_true(f.neg_arg_ref())),
            IK_FRM_CONJ => {
                let mut l = new_verum();
                for c in conjuncts(f) {
                    let x = self.expand_atomic_as_false(c);
                    l = new_conj(l, x);
                }
                l
            }
            IK_FRM_ATTR | IK_FRM_PRED => self.expand_atomic_formula(f, false),
            IK_FRM_QUAL | IK_FRM_VERUM | IK_FRM_THESIS | IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED
            | IK_FRM_FLEX_CONJ | IK_ERROR => copy_exp_frm(f),
            IK_FRM_UNIV => {
                let FrmKind::Univ { typ, scope, .. } = &f.kind else {
                    unreachable!()
                };
                self.bound_var_nbr += 1;
                let b = self.bound_var_nbr as usize;
                self.bound_var[b] = Some((**typ).clone());
                let s = self.expand_atomic_as_false(scope);
                let res = new_univ(copy_exp_typ(typ), s);
                self.bound_var_nbr -= 1;
                res
            }
            s => panic!("RunTimeError 2802: ExpandAtomicAsFalse of sort {s}"),
        }
    }

    /// ExpandFlex (ellipses): the instances of the expansion of a
    /// flex-conjunction with numerals as bounds (at most 101 of them)
    fn expand_flex(&mut self, f: &Frm) -> Frm {
        assert!(f.sort == IK_FRM_FLEX_CONJ, "MizAssert 2500");
        let FrmKind::Flex {
            left_trm,
            right_trm,
            expansion,
            ..
        } = &f.kind
        else {
            unreachable!()
        };
        let mut l_conj = new_verum();
        let mut lower = -1;
        match left_trm.sort {
            IK_TRM_NUMERAL => lower = left_trm.var_nr(),
            IK_TRM_FUNCTOR => {
                let z = copy_term(left_trm, &mut CopyCtx::plain(self.bound_var_nbr));
                let (nr, _) = self.tabs.adjust_trm(&z);
                if nr == self.tabs.rq(RQ_ZERO_NUMBER) {
                    lower = 0;
                }
                self.pre.zero_functor = Some(z);
            }
            _ => {}
        }
        if lower >= 0 && right_trm.sort == IK_TRM_NUMERAL && right_trm.var_nr() - lower <= 100 {
            let FrmKind::Univ { scope, .. } = &expansion.kind else {
                panic!("ExpandFlex: the expansion is not universal")
            };
            let items = conjuncts(scope.neg_arg_ref());
            for z in 0..=right_trm.var_nr() - lower {
                let nr = lower + z;
                let mut l_scope = new_verum();
                for c in &items[2.min(items.len())..] {
                    l_scope = new_conj(l_scope, cp_frm(c));
                }
                let zero = &self.pre.zero_functor;
                within_frm(&mut l_scope, &mut |t| {
                    // ReplacePlaceHolderByConjunctNumber
                    if t.sort == IK_TRM_BOUND {
                        if t.var_nr() == 1 {
                            if nr != 0 {
                                t.sort = IK_TRM_NUMERAL;
                                *t.var_nr_mut() = nr;
                            } else {
                                let zf = zero.as_ref().expect("ExpandFlex: gZeroFunctor is nil");
                                *t = copy_term(zf, &mut CopyCtx::plain(0));
                            }
                        } else {
                            *t.var_nr_mut() -= 1;
                        }
                    }
                });
                l_conj = new_conj(l_conj, new_neg(l_scope));
            }
        }
        l_conj
    }

    /// ExpandFlexAsTrue (ellipses)
    pub fn expand_flex_as_true(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_NEG => new_neg(self.expand_flex_as_false(f.neg_arg_ref())),
            IK_FRM_CONJ => {
                let mut l = new_verum();
                for c in conjuncts(f) {
                    let x = self.expand_flex_as_true(c);
                    l = new_conj(l, x);
                }
                l
            }
            IK_FRM_FLEX_CONJ => {
                let l = self.expand_flex(f);
                let exp = flex_expansion(f);
                if l.sort == IK_FRM_VERUM {
                    new_conj(copy_exp_frm(f), copy_exp_frm(exp))
                } else {
                    new_conj(copy_exp_frm(f), new_conj(copy_exp_frm(exp), l))
                }
            }
            IK_FRM_VERUM | IK_FRM_THESIS | IK_FRM_QUAL | IK_FRM_UNIV | IK_FRM_SCH_PRED
            | IK_FRM_ATTR | IK_FRM_PRIV_PRED | IK_FRM_PRED | IK_ERROR => copy_exp_frm(f),
            s => panic!("RunTimeError 2501: ExpandFlexAsTrue of sort {s}"),
        }
    }

    /// ExpandFlexAsFalse (ellipses)
    pub fn expand_flex_as_false(&mut self, f: &Frm) -> Frm {
        match f.sort {
            IK_FRM_NEG => new_neg(self.expand_flex_as_true(f.neg_arg_ref())),
            IK_FRM_CONJ => {
                let mut l = new_verum();
                for c in conjuncts(f) {
                    let x = self.expand_flex_as_false(c);
                    l = new_conj(l, x);
                }
                l
            }
            IK_FRM_FLEX_CONJ => {
                let l = self.expand_flex(f);
                let exp = flex_expansion(f);
                if l.sort == IK_FRM_VERUM {
                    new_disj(copy_exp_frm(f), copy_exp_frm(exp))
                } else {
                    new_disj(copy_exp_frm(f), new_disj(copy_exp_frm(exp), l))
                }
            }
            IK_FRM_VERUM | IK_FRM_THESIS | IK_FRM_QUAL | IK_FRM_UNIV | IK_FRM_SCH_PRED
            | IK_FRM_ATTR | IK_FRM_PRIV_PRED | IK_FRM_PRED | IK_ERROR => copy_exp_frm(f),
            s => panic!("RunTimeError 2502: ExpandFlexAsFalse of sort {s}"),
        }
    }

    /// PreCheck: the normal form of the conjunction of the inference
    /// (aInference[1..aInfNbr]): its formulas expanded (definitions, ellipses),
    /// the quantifiers distributed, the universal ones of the positive
    /// positions made constants (FixedVar[gVarNbr+1..]), the terms
    /// collected (inference constants), then normalized over Basic, the
    /// negative qualifications replaced (CreateInference). TrivialError
    /// if the normal form is Top.
    pub fn pre_check(&mut self, inference: &[Frm]) -> PreInst {
        self.pre.const_base = self.pre.var_nbr;
        self.bound_var_nbr = 0;
        let mut l_inference: Vec<Frm> = inference
            .iter()
            .map(|f| self.expand_atomic_as_true(f))
            .collect();
        for f in l_inference.iter_mut() {
            *f = self.expand_flex_as_true(f);
        }
        let mut chk = new_verum();
        for f in &l_inference {
            let d = self.distribute_quantifiers(f);
            chk = new_conj(chk, d);
        }
        drop(l_inference);
        // InitVarBase:=InitConstBase; SetVarInTrm:=SetConstInTrm;
        // NewVariable:=NewConst (gBasicPtr:=@Basic below)
        self.pre.free_vars = false;
        self.remove_int_quantifier(&mut chk);
        self.bound_var_nbr = 0;
        self.collect_const_in_frm(&mut chk);
        self.pre.const_base = self.pre.var_nbr;
        self.pre.basic = Vec::new();
        self.pre.trivial_error = false;
        let mut nf = self.normalize_as_true(&chk);
        drop(chk);
        if nf.is_top() {
            self.pre.trivial_error = true;
            return nf;
        }
        self.create_inference(&mut nf);
        nf
    }
}

/// FlexFrmPtr(fFrm)^.nExpansion
fn flex_expansion(f: &Frm) -> &Frm {
    match &f.kind {
        FrmKind::Flex { expansion, .. } => expansion,
        _ => panic!("nExpansion of a non-flex-conjunction"),
    }
}
