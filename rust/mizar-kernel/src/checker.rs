// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/checker.pas: InferenceChecker, the check of an
//! inference (Reference[1..PremNbr]): the prechecker's normal form, then
//! for each disjunct the equalizer (Equate), PreUnification, InitUnifier,
//! the unifier (Unification, unifier.rs) and DispUnifier, with
//! ContradictoryAttrs, AllocInequality and OneDiffInTrmLists. The MDEBUG,
//! CHSTAT and MINI_PROFILER blocks are not ported.

use crate::builtin::{RQ_EQUALS_TO, RQ_ZERO};
use crate::correl::*;
use crate::enums::{ConstructorsKind, PropertyKind};
use crate::lexicon::*;
use crate::unifier::{UniTables, EXP_KINDS};
use crate::Kernel;

/// rqEmpty
const RQ_EMPTY: usize = 5;

/// The stages of a check, recorded by the trace of the test driver
/// (TraceEvent of tests/checker/tracechk.pas): 'N' the number of
/// disjuncts, then for each 'E' (Contr after Equate), 'C' (EqClassNbr),
/// 'T' (TrmNbr) and, with `trace_fb` (CHKDUMP_TRACEFB=1) and Contr = 0,
/// 'F' (EqFingerprint); for Contr = 0 'P' (Contr after PreUnification)
/// and, with `trace_fb`, 'B' (NegBas.Count); for Contr still 0 'U'
/// (Contr after Unification).
pub type Trace<'a> = &'a mut dyn FnMut(u8, i32);

/// ContradictoryAttrs: the two sorted clusters have an attribute with
/// different negations
fn contradictory_attrs(tabs: &Tables, c1: &AttrCollection, c2: &AttrCollection) -> bool {
    let (n1, n2) = (c1.items.len(), c2.items.len());
    if n1 == 0 || n2 == 0 {
        return false;
    }
    let (mut i, mut j) = (0, 0);
    loop {
        match comp_abs_attr(tabs, &c1.items[i], &c2.items[j]) {
            -1 => {
                i += 1;
                // (continue goes to the until test)
                if i >= n1 || j >= n2 {
                    return false;
                }
                continue;
            }
            0 => {
                if c1.items[i].neg != c2.items[j].neg {
                    return true;
                }
                i += 1;
            }
            _ => {}
        }
        j += 1;
        if i >= n1 || j >= n2 {
            return false;
        }
    }
}

/// The same object (Pascal's pointer equality of two terms): EqConst
/// terms share their cell; other terms are never the same object here
fn same_trm(a: &Trm, b: &Trm) -> bool {
    match (&a.kind, &b.kind) {
        (TrmKind::EqConst(x), TrmKind::EqConst(y)) => std::rc::Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// OneDiffInTrmLists(FTL1, FTL2, FTrm1, FTrm2): the lists differ (by
/// TrmInfo) at exactly one position: its terms (MizAssert 2577: they
/// differ somewhere); None for two or more differences
fn one_diff_in_trm_lists(l1: &[Trm], l2: &[Trm]) -> Option<(Trm, Trm)> {
    let mut diff = None;
    for (k, a) in l1.iter().enumerate() {
        let b = l2.get(k).unwrap_or_else(|| {
            panic!("OneDiffInTrmLists: the second list is shorter (nil dereference)")
        });
        if trm_info(a) != trm_info(b) {
            if diff.is_some() {
                return None;
            }
            diff = Some((a.clone(), b.clone()));
        }
    }
    assert!(diff.is_some(), "MizAssert 2577");
    diff
}

/// GetArgs2(fFirst, fSecond, ..): the arguments at the positions fFirst
/// and fSecond (copies)
pub(crate) fn get_args2(first: i32, second: i32, l: &[Trm]) -> (Trm, Trm) {
    let (mut a, mut b) = (None, None);
    for (k, t) in l.iter().enumerate() {
        let i = k as i32 + 1;
        if i == first {
            a = Some(t.clone());
        } else if i == second {
            b = Some(t.clone());
        }
    }
    let msg = "GetArgs2: an argument is missing (undefined in Pascal)";
    (a.expect(msg), b.expect(msg))
}

impl Kernel {
    /// AllocInequality(FTrm1, FTrm2): the inequality FTrm1 <> FTrm2 added
    /// to NegBas unless it is there (the same term objects), with
    /// InsertNonEmpty and InsertNonZero both ways
    fn alloc_inequality(&mut self, t1: Trm, t2: Trm) {
        let rq_eq = self.tabs.rq(RQ_EQUALS_TO);
        for f in &self.eq.neg_bas {
            if f.sort == IK_FRM_PRED && f.pred().0 == rq_eq {
                let args = f.pred().1;
                let (left, right) = (&args[0], &args[1]);
                if same_trm(left, &t1) && same_trm(right, &t2)
                    || same_trm(left, &t2) && same_trm(right, &t1)
                {
                    return;
                }
            }
        }
        let (i1, i2) = (trm_info(&t1), trm_info(&t2));
        let f = new_eq_frm(&self.tabs, t1, t2);
        self.eq.neg_bas.push(f);
        self.insert_non(i1, i2, RQ_EMPTY, 22);
        self.insert_non(i2, i1, RQ_EMPTY, 22);
        self.insert_non(i1, i2, RQ_ZERO, 23);
        self.insert_non(i2, i1, RQ_ZERO, 23);
    }

    /// PreUnification: the inequalities of the irreflexive (PosBas) and
    /// reflexive (NegBas) predicates, of the classes with contradictory
    /// attributes, and the "one difference rule" over NegBas (whose loop
    /// sees the inequalities it adds)
    fn pre_unification(&mut self) {
        let n = self.eq.pos_bas.len();
        for ii in 0..n {
            let f = &self.eq.pos_bas[ii];
            if f.sort != IK_FRM_PRED {
                continue;
            }
            let (nr, args) = f.pred();
            let c = self.tabs.at(ConstructorsKind::Predicate, nr);
            if c.has_property(PropertyKind::Irreflexivity) {
                let (l, r) = get_args2(c.first_arg, c.second_arg, args);
                let (i1, i2) = (trm_info(&l), trm_info(&r));
                if i1 == i2 {
                    self.set_contr(50);
                    return;
                }
                let t1 = self.eq.trm_s[i1 as usize].term.clone();
                let t2 = self.eq.trm_s[i2 as usize].term.clone();
                self.alloc_inequality(t1, t2);
            }
        }
        if self.eq.contr > 0 {
            return;
        }

        let n = self.eq.neg_bas.len();
        for ii in 0..n {
            let f = &self.eq.neg_bas[ii];
            if f.sort != IK_FRM_PRED {
                continue;
            }
            let (nr, args) = f.pred();
            let c = self.tabs.at(ConstructorsKind::Predicate, nr);
            if c.has_property(PropertyKind::Reflexivity) {
                let (l, r) = get_args2(c.first_arg, c.second_arg, args);
                let (i1, i2) = (trm_info(&l), trm_info(&r));
                if i1 == i2 {
                    self.set_contr(51);
                    return;
                }
                let t1 = self.eq.trm_s[i1 as usize].term.clone();
                let t2 = self.eq.trm_s[i2 as usize].term.clone();
                self.alloc_inequality(t1, t2);
            }
        }
        if self.eq.contr > 0 {
            return;
        }

        // One difference rule dla atrybutow
        let trm_nbr = self.eq.trm_nbr as usize;
        for ii in 1..=trm_nbr {
            if self.eq.trm_s[ii].eq_class.is_none() {
                continue;
            }
            for jj in ii + 1..=trm_nbr {
                if self.eq.trm_s[jj].eq_class.is_some()
                    && contradictory_attrs(&self.tabs, self.eq.sc(ii), self.eq.sc(jj))
                {
                    let t1 = self.eq.trm_s[ii].term.clone();
                    let t2 = self.eq.trm_s[jj].term.clone();
                    self.alloc_inequality(t1, t2);
                }
            }
        }
        if self.eq.contr > 0 {
            return;
        }

        // stara OneDiffRule: the loop sees the inequalities it adds
        let rq_eq = self.tabs.rq(RQ_EQUALS_TO);
        let mut ii = 0;
        while ii < self.eq.neg_bas.len() {
            let f = self.eq.neg_bas[ii].clone();
            match f.sort {
                IK_FRM_PRED => {
                    let (l_pred, l_args) = self.tabs.adjust_frm(&f);
                    let l_args = l_args.to_vec();
                    let (nr, args) = f.pred();
                    let c = self.tabs.at(ConstructorsKind::Predicate, nr);
                    if c.has_property(PropertyKind::Reflexivity) {
                        let (left, right) = get_args2(c.first_arg, c.second_arg, args);
                        let mut pairs: Vec<(Trm, Trm)> = Vec::new();
                        let eq = &self.eq;
                        let mut ltl1 = eq.trm_s[trm_info(&left) as usize].eq_class;
                        while let Some(o1) = ltl1 {
                            let t1 = &eq.occs[o1].trm;
                            if matches!(
                                t1.sort,
                                IK_TRM_FUNCTOR
                                    | IK_TRM_SCH_FUNC
                                    | IK_TRM_PRIV_FUNC
                                    | IK_TRM_AGGREG
                                    | IK_TRM_SELECTOR
                            ) {
                                let mut ltl2 = eq.trm_s[trm_info(&right) as usize].eq_class;
                                while let Some(o2) = ltl2 {
                                    let t2 = &eq.occs[o2].trm;
                                    if t1.sort == t2.sort && t1.func().0 == t2.func().0 {
                                        pairs.push((t1.clone(), t2.clone()));
                                    }
                                    ltl2 = eq.occs[o2].next;
                                }
                            }
                            ltl1 = eq.occs[o1].next;
                        }
                        // (AllocInequality changes neither the classes nor
                        // their members)
                        for (t1, t2) in pairs {
                            if let Some((a, b)) = one_diff_in_trm_lists(t1.func().1, t2.func().1) {
                                self.alloc_inequality(a, b);
                            }
                        }
                    }
                    if l_pred != rq_eq {
                        for j in 0..self.eq.pos_bas.len() {
                            let p = &self.eq.pos_bas[j];
                            if p.sort != f.sort {
                                continue;
                            }
                            let (l_pred2, l_args2) = self.tabs.adjust_frm(p);
                            if l_pred2 == l_pred {
                                if let Some((a, b)) = one_diff_in_trm_lists(l_args2, &l_args) {
                                    self.alloc_inequality(a, b);
                                }
                            }
                        }
                    }
                }
                IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_ATTR => {
                    let (nr, args) = f.pred();
                    for j in 0..self.eq.pos_bas.len() {
                        let p = &self.eq.pos_bas[j];
                        if p.sort == f.sort && p.pred().0 == nr {
                            if let Some((a, b)) = one_diff_in_trm_lists(p.pred().1, args) {
                                self.alloc_inequality(a, b);
                            }
                        }
                    }
                }
                IK_FRM_QUAL => {
                    let FrmKind::Qual {
                        trm: q_trm,
                        typ: h_typ,
                    } = &f.kind
                    else {
                        unreachable!()
                    };
                    let qi = trm_info(q_trm) as usize;
                    for z in 0..self.eq.trm_s[qi].x_typ_class.len() {
                        let tabs = &self.tabs;
                        let x = &self.eq.trm_s[qi].x_typ_class[z];
                        if x.sort != h_typ.sort
                            || !h_typ
                                .lower
                                .is_subset_of(self.eq.sc(qi), |a, b| attr_equals(tabs, a, b))
                        {
                            continue;
                        }
                        if x.sort == IK_TYP_MODE {
                            let (m1, a1) = tabs.adjust_typ(x);
                            let (m2, a2) = tabs.adjust_typ(h_typ);
                            if m1 == m2 {
                                if let Some((a, b)) = one_diff_in_trm_lists(a1, a2) {
                                    self.alloc_inequality(a, b);
                                }
                            }
                        }
                    }
                    let trm_nbr = self.eq.trm_nbr as usize;
                    for j in 1..=trm_nbr {
                        if j == qi || self.eq.trm_s[j].eq_class.is_none() {
                            continue;
                        }
                        let tabs = &self.tabs;
                        if self.eq.trm_s[j]
                            .x_typ_class
                            .iter()
                            .any(|x| tabs.eq_radices(h_typ, x))
                        {
                            let t2 = self.eq.trm_s[j].term.clone();
                            self.alloc_inequality((**q_trm).clone(), t2);
                        }
                    }
                }
                _ => {}
            }
            ii += 1;
        }
    }

    /// InitUnifier: EqList (the members of the classes by kind, as
    /// arena indices), DConstEqClass (the class of each inference
    /// constant), EqClassVal, EqClassType (moved out of TrmS),
    /// EqClassSuperCluster (the slot) and ETrm[1..EqClassNbr]
    fn init_unifier(&mut self) {
        let ecn = self.eq.eq_class_nbr;
        // The arrays are [1..MaxTrmNbr] in Pascal (no range checks)
        assert!(
            ecn <= crate::equalizer::MAX_TRM_NBR,
            "InitUnifier: EqClassNbr > MaxTrmNbr"
        );
        let n = ecn as usize;
        let mut ut = UniTables {
            e_trm: Vec::with_capacity(n + 1),
            eq_class_val: vec![None; n + 1],
            eq_class_type: vec![None; n + 1],
            eq_class_sc: vec![None; n + 1],
            d_const_eq_class: Vec::new(),
            eq_list: Default::default(),
        };
        for l in ut.eq_list.iter_mut() {
            *l = vec![Vec::new(); n + 1];
        }
        for ii in 1..=self.eq.trm_nbr as usize {
            let Some(head) = self.eq.trm_s[ii].eq_class else {
                continue;
            };
            let v = self.eq.trm_s[ii].term.var_nr();
            let vi = usize::try_from(v)
                .ok()
                .filter(|&x| x <= n)
                .unwrap_or_else(|| panic!("InitUnifier: class number {v} out of 1..EqClassNbr"));
            let mut l = Some(head);
            while let Some(o) = l {
                let t = &self.eq.occs[o].trm;
                match t.sort {
                    IK_TRM_INF_CONST => {
                        crate::unifier::nat_func_assign(&mut ut.d_const_eq_class, t.var_nr(), v)
                    }
                    IK_TRM_NUMERAL => {}
                    s => {
                        if let Some(e) = EXP_KINDS.iter().position(|&k| k == s) {
                            ut.eq_list[e][vi].push(o);
                        }
                    }
                }
                l = self.eq.occs[o].next;
            }
            ut.eq_class_val[vi] = Some(self.eq.trm_s[ii].num_value.clone());
            ut.eq_class_type[vi] = Some(std::mem::take(&mut self.eq.trm_s[ii].x_typ_class));
            ut.eq_class_sc[vi] = Some(ii);
        }
        ut.e_trm.push(new_eq_const(0, 0));
        for ii in 1..=ecn {
            ut.e_trm.push(new_eq_const(ii, ii));
        }
        self.uni = ut;
    }

    /// DispUnifier
    fn disp_unifier(&mut self) {
        self.uni = UniTables::default();
    }

    /// InferenceChecker(aInference, aInfNbr, aVarNbr): ChErrNr (sorted,
    /// with duplicates), the errors of the check of the conjunction of
    /// `inference` (aInference[1..aInfNbr]; the verifier passes Reference
    /// and PremNbr, the review tools their own arrays)
    pub fn inference_checker(
        &mut self,
        inference: &[Frm],
        var_nbr: i32,
        trace: Trace,
        trace_fb: bool,
    ) -> Vec<i32> {
        let mut ch_err_nr: Vec<i32> = Vec::new();
        // ChError
        let ch_error = |ch_err_nr: &mut Vec<i32>, e: i32| {
            let i = ch_err_nr.partition_point(|&x| x <= e);
            ch_err_nr.insert(i, e);
        };
        self.mark_terms_in_tt_coll();
        let loc_infer_const_nbr = self.tabs.infer_const_def.items.len() as i32;
        self.bound_var_nbr = 0;
        self.pre.const_ovfl = false;
        self.pre.var_nbr = var_nbr;
        self.pre.lat_ovfl = false;

        let normal_form = self.pre_check(inference);

        if self.pre.trivial_error {
            ch_error(&mut ch_err_nr, 1);
        } else if self.pre.lat_ovfl {
            ch_error(&mut ch_err_nr, 8);
        } else {
            trace(b'N', normal_form.count() as i32);
            for eval in &normal_form.items {
                // ItIsChecker:=true/false around the disjunct: ItIsChecker
                // is never read
                self.bound_var_nbr = 0;
                self.equate(eval);
                trace(b'E', self.eq.contr);
                trace(b'C', self.eq.eq_class_nbr);
                trace(b'T', self.eq.trm_nbr);
                if trace_fb && self.eq.contr == 0 {
                    trace(b'F', self.eq_fingerprint());
                }
                if self.eq.contr > 0 {
                    self.disp_eq_class_in_trms();
                } else {
                    self.pre_unification();
                    trace(b'P', self.eq.contr);
                    if trace_fb {
                        trace(b'B', self.eq.neg_bas.len() as i32);
                    }
                    if self.eq.contr > 0 {
                        self.disp_eq_class_in_trms();
                    } else {
                        self.init_unifier();
                        self.unification();
                        trace(b'U', self.eq.contr);
                        self.disp_unifier();
                        if self.eq.contr == 0 {
                            ch_error(&mut ch_err_nr, 4);
                        }
                    }
                }
                self.disp_equations();
            }
            if self.pre.lat_ovfl {
                ch_error(&mut ch_err_nr, 9);
            }
            if self.eq.trm_ovfl {
                ch_error(&mut ch_err_nr, 14);
            }
        }
        if self.pre.const_ovfl {
            ch_error(&mut ch_err_nr, 11);
        }
        drop(normal_form);
        self.pre.basic = Vec::new();
        for i in var_nbr + 1..=self.pre.var_nbr {
            self.fixed_var[i as usize].typ = None;
        }
        self.tabs
            .infer_const_def
            .free_items_from(loc_infer_const_nbr);
        self.remove_terms_from_tt_coll();
        ch_err_nr
    }
}
