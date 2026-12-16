// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/schemes.pas: Schematize, the matching of a scheme's
//! propositions (thesis first, then the premises) with the inference's
//! sentence and references, instantiating the scheme functors
//! (gFConstSubst for the constants, gFFuncSubst for the functors) and
//! predicates (gFPredSubst). A failure is the error gSchErrorNr at the
//! position of the sentence (CurPos) or reference (RefPos).

use crate::correl::*;
use crate::enums::ConstructorsKind;
use crate::lexicon::*;
use crate::limits::MAX_SCH_FUNC_NBR;
use crate::schemhan::SchRef;
use crate::Kernel;
use mizar_parser::mobjects::BinIntFunc;

/// The state of Schematize: gCurSchTypes, gFConstSubst, gFFuncSubst,
/// gFPredSubst, gSchErrorNr
struct Sch<'a> {
    k: &'a mut Kernel,
    types: &'a [Typ],
    fconst: Vec<Option<Trm>>,
    ffunc: BinIntFunc,
    fpred: BinIntFunc,
    err: i32,
}

/// A saved substitution (lFConstSubst, lFFuncSubst, lFPredSubst)
type Snapshot = (Vec<Option<Trm>>, BinIntFunc, BinIntFunc);

/// NatSet.IsSubsetOf (both sorted)
fn nat_set_is_subset(a: &[i32], b: &[i32]) -> bool {
    a.iter().all(|x| b.binary_search(x).is_ok())
}

impl Sch<'_> {
    fn save(&self) -> Snapshot {
        (self.fconst.clone(), self.ffunc.clone(), self.fpred.clone())
    }

    fn restore(&mut self, s: &Snapshot) {
        self.fconst = s.0.clone();
        self.ffunc = s.1.clone();
        self.fpred = s.2.clone();
    }

    fn bvn(&self) -> i32 {
        self.k.bound_var_nbr
    }

    /// BoundVar[BoundVarNbr] := aTyp
    fn set_bound_var(&mut self, t: &Typ) {
        let n = self.k.bound_var_nbr;
        let slot = usize::try_from(n)
            .ok()
            .and_then(|i| self.k.bound_var.get_mut(i))
            .unwrap_or_else(|| panic!("BoundVar index {n} out of range"));
        *slot = Some(t.clone());
    }

    /// SchEqTrmList
    fn eq_trm_list(&mut self, l1: &[Trm], l2: &[Trm]) -> bool {
        for (a, b) in l1.iter().zip(l2) {
            if !self.eq_trm(a, b) {
                return false;
            }
        }
        l1.len() == l2.len()
    }

    /// SchEqAttr
    fn eq_attr(&mut self, a1: &Attr, a2: &Attr) -> bool {
        let (n1, l1) = self.k.tabs.adjust_attr(a1);
        let (n2, l2) = self.k.tabs.adjust_attr(a2);
        let (l1, l2) = (l1.to_vec(), l2.to_vec());
        n1 == n2 && a1.neg == a2.neg && self.eq_trm_list(&l1, &l2)
    }

    /// SchIsSubsetOf: each attribute of `f` is SchEqAttr to one of `a`
    /// (the substitution is restored after each failed comparison)
    fn is_subset_of(&mut self, f: &AttrCollection, a: &AttrCollection) -> bool {
        if a.items.len() < f.items.len() {
            return false;
        }
        let mut n = 0;
        for x in &f.items {
            for y in &a.items {
                let s = self.save();
                if self.eq_attr(x, y) {
                    n += 1;
                    break;
                }
                self.restore(&s);
            }
        }
        n == f.items.len()
    }

    /// SchIsSupersetOf: each attribute of `a` has one of `f` SchEqAttr to
    /// it
    fn is_superset_of(&mut self, f: &AttrCollection, a: &AttrCollection) -> bool {
        if a.items.len() > f.items.len() {
            return false;
        }
        let mut n = 0;
        for y in &a.items {
            for x in &f.items {
                let s = self.save();
                if self.eq_attr(x, y) {
                    n += 1;
                    break;
                }
                self.restore(&s);
            }
        }
        n == a.items.len()
    }

    /// SchEqualClusters
    fn equal_clusters(&mut self, t1: &Typ, t2: &Typ) -> bool {
        self.is_subset_of(&t1.lower, &t2.upper) && self.is_superset_of(&t1.upper, &t2.lower)
    }

    /// The radices of SchCompTyp and SchEqTyp (`err` is the run-time
    /// error for other sorts)
    fn eq_radix(&mut self, t1: &Typ, t2: &Typ, err: i32) -> bool {
        match t1.sort {
            IK_TYP_MODE => {
                let (n1, a1) = self.k.tabs.adjust_typ(t1);
                let (n2, a2) = self.k.tabs.adjust_typ(t2);
                let (a1, a2) = (a1.to_vec(), a2.to_vec());
                n1 == n2 && self.eq_trm_list(&a1, &a2)
            }
            IK_TYP_STRUCT => t1.mod_nr == t2.mod_nr && self.eq_trm_list(&t1.args, &t2.args),
            IK_ERROR => true,
            s => panic!("RunTimeError {err}: sort {s}"),
        }
    }

    /// SchCompTyp
    fn comp_typ(&mut self, t1: &Typ, t2: &Typ) -> bool {
        t1.sort == t2.sort && self.eq_radix(t1, t2, 2451)
    }

    /// SchEqTyp
    fn eq_typ(&mut self, t1: &Typ, t2: &Typ) -> bool {
        if t1.sort != t2.sort {
            return false;
        }
        match t1.sort {
            IK_TYP_MODE | IK_TYP_STRUCT => {
                self.equal_clusters(t1, t2) && self.eq_radix(t1, t2, 2448)
            }
            _ => self.eq_radix(t1, t2, 2448),
        }
    }

    /// SchEqFrm
    fn eq_frm(&mut self, orig1: &Frm, f2: &Frm) -> bool {
        let mut f1 = orig1;
        let mut f2 = f2;
        let mut neg = false;
        if f1.sort == IK_FRM_NEG && f2.sort != IK_FRM_NEG {
            neg = true;
            f1 = neg_arg(f1);
        } else if f2.sort == IK_FRM_NEG && f1.sort != IK_FRM_NEG {
            neg = true;
            f2 = neg_arg(f2);
        }
        if f1.sort == IK_FRM_SCH_PRED {
            let (pred_nr, pred_args) = f1.pred();
            match f2.sort {
                IK_FRM_PRED | IK_FRM_PRIV_PRED | IK_FRM_SCH_PRED => {
                    let (nr2, args2) = f2.pred();
                    let key = f2.sort as i32;
                    if self.fpred.has_in_dom(key, pred_nr) {
                        let mut v = self.fpred.value(key, pred_nr);
                        if neg {
                            v = -v;
                        }
                        if v == nr2 {
                            if self.eq_trm_list(pred_args, args2) {
                                return true;
                            }
                            self.err = 23;
                        } else {
                            self.err = 24;
                        }
                    } else {
                        let others: [u8; 2] = match f2.sort {
                            IK_FRM_PRIV_PRED => [IK_FRM_PRED, IK_FRM_SCH_PRED],
                            IK_FRM_SCH_PRED => [IK_FRM_PRED, IK_FRM_PRIV_PRED],
                            _ => [IK_FRM_SCH_PRED, IK_FRM_PRIV_PRED],
                        };
                        if others
                            .iter()
                            .any(|&o| self.fpred.has_in_dom(o as i32, pred_nr))
                        {
                            self.err = 31;
                            return false;
                        }
                        let v = if neg { -nr2 } else { nr2 };
                        self.fpred.assign(key, pred_nr, v);
                        if self.eq_trm_list(pred_args, args2) {
                            return true;
                        }
                        self.err = 23;
                    }
                }
                _ => self.err = 22,
            }
            return false;
        }
        if f1.sort == f2.sort && !neg {
            return match (&f1.kind, &f2.kind) {
                _ if f1.sort == IK_FRM_VERUM || f1.sort == IK_FRM_THESIS => true,
                (FrmKind::Neg { arg: a1 }, FrmKind::Neg { arg: a2 }) => self.eq_frm(a1, a2),
                (FrmKind::Qual { trm: t1, typ: q1 }, FrmKind::Qual { trm: t2, typ: q2 }) => {
                    self.eq_trm(t1, t2) && self.eq_typ(q1, q2)
                }
                (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) => {
                    if c1.len() != c2.len() {
                        return false;
                    }
                    for (a, b) in c1.iter().zip(c2) {
                        if !self.eq_frm(a, b) {
                            return false;
                        }
                    }
                    true
                }
                _ if f1.sort == IK_FRM_ATTR => {
                    let (n1, a1) = self.k.tabs.adjust_attr_frm(f1);
                    let (n2, a2) = self.k.tabs.adjust_attr_frm(f2);
                    let (a1, a2) = (a1.to_vec(), a2.to_vec());
                    n1 == n2 && self.eq_trm_list(&a1, &a2)
                }
                _ if f1.sort == IK_FRM_PRED => {
                    let (n1, a1) = self.k.tabs.adjust_frm(f1);
                    let (n2, a2) = self.k.tabs.adjust_frm(f2);
                    let (a1, a2) = (a1.to_vec(), a2.to_vec());
                    if n1 != n2 {
                        return false;
                    }
                    if n1 == self.k.tabs.rq(crate::builtin::RQ_EQUALS_TO) {
                        // Left and right (A1^.XTrmPtr, A1^.NextTrm^.XTrmPtr)
                        assert!(a1.len() >= 2 && a2.len() >= 2, "SchEqFrm: nil dereference");
                        self.eq_trm(&a1[0], &a2[0]) && self.eq_trm(&a1[1], &a2[1])
                    } else {
                        self.eq_trm_list(&a1, &a2)
                    }
                }
                (
                    FrmKind::Univ {
                        typ: q1, scope: s1, ..
                    },
                    FrmKind::Univ {
                        typ: q2, scope: s2, ..
                    },
                ) => {
                    self.k.mark_terms_in_tt_coll();
                    self.k.bound_var_nbr += 1;
                    let mut res = false;
                    // BoundVarNbr stays increased when the types differ
                    if self.eq_typ(q1, q2) {
                        self.set_bound_var(q2);
                        res = self.eq_frm(s1, s2);
                        self.k.bound_var_nbr -= 1;
                    }
                    self.k.remove_terms_from_tt_coll();
                    res
                }
                (
                    FrmKind::Flex {
                        left_orig: l1,
                        right_orig: r1,
                        expansion: e1,
                        ..
                    },
                    FrmKind::Flex {
                        left_orig: l2,
                        right_orig: r2,
                        expansion: e2,
                        ..
                    },
                ) => {
                    // PASCAL-ERROR 1 (PASCAL_ERRORS.md): Pascal does not
                    // compare the expansions
                    self.eq_frm(l1, l2) && self.eq_frm(r1, r2) && self.eq_frm(e1, e2)
                }
                _ if f1.sort == IK_ERROR => true,
                _ => panic!("RunTimeError 2449: SchEqFrm of sort {}", f1.sort),
            };
        }
        if f2.sort == IK_FRM_PRIV_PRED {
            if !neg {
                return self.eq_frm(f1, pred_exp(f2));
            }
            if orig1.sort == IK_FRM_NEG {
                return self.eq_frm(orig1, pred_exp(f2));
            }
            let mut l = pred_exp(f2);
            while l.sort == IK_FRM_PRIV_PRED {
                l = pred_exp(l);
            }
            if l.sort == IK_FRM_NEG {
                return self.eq_frm(orig1, neg_arg(l));
            }
        }
        false
    }

    /// SchWidennings: whether `source` widens to the type `target` of a
    /// scheme functor (matching it)
    fn widennings(&mut self, source: &Typ, target: &Typ) -> bool {
        if !self.is_subset_of(&target.lower, &source.upper) {
            return false;
        }
        let saved = self.save();
        if self.comp_typ(target, source) {
            return true;
        }
        if target.sort == source.sort && target.mod_nr == source.mod_nr {
            return false;
        }
        self.restore(&saved);
        let bvn = self.bvn();
        match target.sort {
            IK_TYP_MODE => {
                let Some(l) = self.k.tabs.widening(source, bvn) else {
                    return false;
                };
                let Some(mut w) = self.k.tabs.widening_of(target, l, bvn) else {
                    return false;
                };
                self.restore(&saved);
                if self.comp_typ(target, &w) {
                    return true;
                }
                if self
                    .k
                    .tabs
                    .original_nr(ConstructorsKind::Mode, target.mod_nr)
                    == 0
                {
                    loop {
                        if w.sort == IK_TYP_MODE
                            && w.mod_nr == self.k.tabs.rq(crate::builtin::RQ_ANY)
                        {
                            return false;
                        }
                        let l = self
                            .k
                            .tabs
                            .widening(&w, bvn)
                            .expect("SchWidennings: nil dereference");
                        match self.k.tabs.widening_of(target, l, bvn) {
                            None => break,
                            Some(x) => {
                                w = x;
                                self.restore(&saved);
                                if self.comp_typ(target, &w) {
                                    return true;
                                }
                            }
                        }
                    }
                }
                false
            }
            IK_TYP_STRUCT => {
                let Some(mut l) = self.k.tabs.widen_to_struct(source, bvn) else {
                    return false;
                };
                if target.mod_nr == l.mod_nr {
                    return self.comp_typ(target, &l);
                }
                self.restore(&saved);
                let fields = |nr: i32| {
                    &self
                        .k
                        .tabs
                        .at(ConstructorsKind::StructMode, nr)
                        .structure
                        .as_ref()
                        .expect("not a structure")
                        .fields
                };
                let (f, g) = (fields(target.mod_nr), fields(l.mod_nr));
                let mut res = false;
                if !f.is_empty() && nat_set_is_subset(f, g) {
                    // PASCAL-ERROR 2 (PASCAL_ERRORS.md): Pascal sets the
                    // result to true here, whatever the path below gives
                    let tabs = &self.k.tabs;
                    let mut path = Vec::new();
                    if tabs.widenning_path(l.mod_nr, target.mod_nr, &mut path) {
                        let path: Vec<Typ> = path
                            .into_iter()
                            .map(|p| p.expect("gWidStruct: nil item").clone())
                            .collect();
                        for p in &path {
                            l = inst_typ(p, &l.args, bvn);
                        }
                        if target.mod_nr == l.mod_nr && self.comp_typ(target, &l) {
                            res = true;
                        }
                    }
                }
                res
            }
            _ => false,
        }
    }

    /// The scheme functor `nr`'s type (gCurSchTypes.Items^[nr-1])
    fn sch_type(&self, nr: i32) -> &Typ {
        usize::try_from(nr - 1)
            .ok()
            .and_then(|i| self.types.get(i))
            .unwrap_or_else(|| panic!("gCurSchTypes index {} out of range", nr - 1))
    }

    /// SchEqTrm
    fn eq_trm(&mut self, t1: &Trm, t2: &Trm) -> bool {
        let bvn = self.bvn();
        if t1.sort == IK_TRM_SCH_FUNC {
            let (nr, args) = t1.func();
            if args.is_empty() {
                let mut l = copy_term(t2, &mut CopyCtx::plain(bvn));
                let mut there_are_bound = false;
                // SchRenBound
                within_trm(&mut l, &mut |x| {
                    if x.sort == IK_TRM_BOUND {
                        if x.var_nr() > bvn {
                            *x.var_nr_mut() -= bvn;
                        } else {
                            there_are_bound = true;
                        }
                    }
                });
                let i = usize::try_from(nr)
                    .ok()
                    .filter(|&i| i <= MAX_SCH_FUNC_NBR)
                    .expect("gFConstSubst index out of range");
                // PASCAL-ERROR 6 (PASCAL_ERRORS.md): Pascal checks this only
                // when the constant has no value yet
                if there_are_bound {
                    self.err = 27;
                } else if let Some(c) = &self.fconst[i] {
                    if eq_trm(&self.k.tabs, c, &l) {
                        return true;
                    }
                    self.err = 25;
                } else {
                    let w = self.k.get_trm_type(&l);
                    let target = self.sch_type(nr).clone();
                    if self.widennings(&w, &target) {
                        self.fconst[i] = Some(l);
                        return true;
                    }
                    self.err = 26;
                }
                return false;
            }
            if t2.sort == IK_TRM_INF_CONST {
                let l = infer_const_def_at(&self.k.tabs, t2.var_nr(), bvn);
                return self.eq_trm(t1, &l);
            }
            match t2.sort {
                IK_TRM_FUNCTOR | IK_TRM_PRIV_FUNC | IK_TRM_SCH_FUNC => {
                    let key = t2.sort as i32;
                    let (nr2, args2) = t2.func();
                    if self.ffunc.has_in_dom(key, nr) {
                        if self.ffunc.value(key, nr) == nr2 {
                            // PASCAL-ERROR 7 (PASCAL_ERRORS.md): Pascal
                            // checks the type only at the first place
                            let w = self.k.get_trm_type(t2);
                            let target = self.sch_type(nr).clone();
                            if !self.widennings(&w, &target) {
                                self.err = 30;
                                return false;
                            }
                            if self.eq_trm_list(args, args2) {
                                return true;
                            }
                            self.err = 28;
                        } else {
                            self.err = 29;
                        }
                        return false;
                    }
                    let w = self.k.get_trm_type(t2);
                    let target = self.sch_type(nr).clone();
                    if !self.widennings(&w, &target) {
                        self.err = 30;
                        return false;
                    }
                    let others: [u8; 2] = match t2.sort {
                        IK_TRM_PRIV_FUNC => [IK_TRM_FUNCTOR, IK_TRM_SCH_FUNC],
                        IK_TRM_SCH_FUNC => [IK_TRM_FUNCTOR, IK_TRM_PRIV_FUNC],
                        _ => [IK_TRM_SCH_FUNC, IK_TRM_PRIV_FUNC],
                    };
                    if others.iter().any(|&o| self.ffunc.has_in_dom(o as i32, nr)) {
                        self.err = 32;
                        return false;
                    }
                    self.ffunc.assign(key, nr, nr2);
                    if self.eq_trm_list(args, args2) {
                        return true;
                    }
                    self.err = 28;
                }
                _ => self.err = 21,
            }
            return false;
        }
        if t2.sort == t1.sort {
            return match t1.sort {
                IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_EQ_CONST
                | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL => {
                    t1.var_nr() == t2.var_nr()
                }
                IK_TRM_INF_CONST => {
                    if t1.var_nr() == t2.var_nr() {
                        return true;
                    }
                    let d1 = self.k.tabs.infer_const(t1.var_nr()).def.clone();
                    let d2 = self.k.tabs.infer_const(t2.var_nr()).def.clone();
                    self.eq_trm(&d1, &d2)
                }
                IK_TRM_FUNCTOR => {
                    let (n1, a1) = self.k.tabs.adjust_trm(t1);
                    let (n2, a2) = self.k.tabs.adjust_trm(t2);
                    let (a1, a2) = (a1.to_vec(), a2.to_vec());
                    n1 == n2 && self.eq_trm_list(&a1, &a2)
                }
                IK_TRM_AGGREG | IK_TRM_SELECTOR => {
                    let (n1, a1) = t1.func();
                    let (n2, a2) = t2.func();
                    n1 == n2 && self.eq_trm_list(a1, a2)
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
                    self.k.mark_terms_in_tt_coll();
                    let saved = self.k.bound_var_nbr;
                    for (a, b) in l1.iter().zip(l2) {
                        self.k.bound_var_nbr += 1;
                        if !self.eq_typ(a, b) {
                            self.k.bound_var_nbr = saved;
                            self.k.remove_terms_from_tt_coll();
                            return false;
                        }
                        self.set_bound_var(b);
                    }
                    let res = self.eq_trm(s1, s2) && self.eq_frm(c1, c2);
                    self.k.bound_var_nbr = saved;
                    self.k.remove_terms_from_tt_coll();
                    res
                }
                IK_TRM_CHOICE => {
                    let (TrmKind::Choice { typ: q1 }, TrmKind::Choice { typ: q2 }) =
                        (&t1.kind, &t2.kind)
                    else {
                        unreachable!()
                    };
                    self.eq_typ(q1, q2)
                }
                IK_TRM_IT | IK_ERROR => true,
                s => panic!("RunTimeError 2450: SchEqTrm of sort {s}"),
            };
        }
        if t1.sort == IK_TRM_INF_CONST {
            let l = infer_const_def_at(&self.k.tabs, t1.var_nr(), bvn);
            return self.eq_trm(&l, t2);
        }
        if t2.sort == IK_TRM_INF_CONST {
            let l = infer_const_def_at(&self.k.tabs, t2.var_nr(), bvn);
            return self.eq_trm(t1, &l);
        }
        false
    }
}

/// NegFrmPtr(f)^.NegArg
fn neg_arg(f: &Frm) -> &Frm {
    match &f.kind {
        FrmKind::Neg { arg } => arg,
        _ => panic!("NegArg of a non-negation"),
    }
}

/// LocPredFrmPtr(f)^.PredExp
fn pred_exp(f: &Frm) -> &Frm {
    match &f.kind {
        FrmKind::LocPred { exp, .. } => exp,
        _ => panic!("PredExp of a non-private-predicate formula"),
    }
}

impl Kernel {
    /// Schematize: `snts` are the inference's sentence and its references
    /// (Reference[1..PremNbr]); BoundVarNbr is set to 0 (and left so)
    pub fn schematize(&mut self, sch: &SchRef, snts: &[Frm]) {
        self.mark_terms_in_tt_coll();
        self.bound_var_nbr = 0;
        let mut s = Sch {
            k: self,
            types: &sch.sch_types,
            fconst: vec![None; MAX_SCH_FUNC_NBR + 1],
            ffunc: BinIntFunc::default(),
            fpred: BinIntFunc::default(),
            err: 20,
        };
        for (i, f) in sch.sch_props.iter().enumerate() {
            let a = snts
                .get(i)
                .expect("Schematize: aSntList index out of range");
            if !s.eq_frm(f, a) {
                let err = s.err;
                let k = s.k;
                let pos = if i == 0 { k.cur_pos } else { k.ref_pos[i - 1] };
                k.error(pos, err);
                k.remove_terms_from_tt_coll();
                return;
            }
        }
        s.k.remove_terms_from_tt_coll();
    }
}
