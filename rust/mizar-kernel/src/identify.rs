// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The objects of kernel/identify.pas: the definientia (DefiniensObj
//! with its DefObj and PartDefObj), the property registrations
//! (PropertyObj), and the identifications and reductions the analyzer
//! registers (IdentifyObj, ReductionObj). Matches, SpreadFrm and
//! MakeDefiniens are in analyzer.rs. For the checker stage (step 2a-1):
//! EqualsDefObj with EqualsExpansion, ExpandTrmIfEqual, and the
//! collecting of the inference constants (CollectConstIn..., with
//! CollectInferConst and CollectEqualsComst).

use crate::builtin::{
    RQ_IMAGINARY_UNIT, RQ_REAL_ADD, RQ_REAL_DIFF, RQ_REAL_DIV, RQ_REAL_INV, RQ_REAL_MULT,
    RQ_REAL_NEG,
};
use crate::correl::*;
use crate::lexicon::*;
use crate::Kernel;
use mizar_numbers as numbers;
use mizar_parser::mobjects::NatSet;

/// nPartDefiniens, nGuard and nOtherwise are formulas or terms,
/// according to DefSort ('m' or 'e').
#[derive(Clone, Debug)]
pub enum DefPart {
    Frm(Frm),
    Trm(Trm),
}

/// PartDefObj
#[derive(Clone, Debug)]
pub struct PartDef {
    pub part_definiens: DefPart,
    pub guard: Frm,
}

/// DefObj
#[derive(Clone, Debug)]
pub struct Def {
    pub def_sort: u8,
    pub partial_definientia: Vec<PartDef>,
    pub otherwise: Option<DefPart>,
}

/// DefiniensObj (with the fields of ConstrDefObj and ConstrDescrObj;
/// nPattern is nil)
#[derive(Clone, Debug)]
pub struct Definiens {
    /// nConstr (Kind, Nr)
    pub constr_kind: u8,
    pub constr_nr: i32,
    pub def_nr: i32,
    pub article: Vec<u8>,
    pub primary_list: Vec<Typ>,
    pub lab_id: i32,
    pub essentials: Vec<i32>,
    pub assumptions: Option<Frm>,
    pub definiens: Def,
}

/// PropertyObj (nObject is a type here)
#[derive(Clone, Debug)]
pub struct PropertyReg {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub primary_list: Vec<Typ>,
    pub property_kind: i32,
    pub object: Typ,
}

/// The ExprPtr patterns of an identification: terms (functors) or
/// formulas (predicates, attributes)
#[derive(Clone, Debug)]
pub enum IdPattern {
    Trm(Trm),
    Frm(Frm),
}

/// IdentifyObj
#[derive(Clone, Debug)]
pub struct Identify {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub constr_kind: u8,
    pub primary_list: Vec<Typ>,
    pub pattern: [IdPattern; 2],
    /// nEqArgs (an IntRel: the pairs in the order of the relation when
    /// they were inserted)
    pub eq_args: Vec<(i32, i32)>,
}

/// ReductionObj
#[derive(Clone, Debug)]
pub struct Reduction {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub primary_list: Vec<Typ>,
    pub terms: [Trm; 2],
}

/// IntRel.AssignPair (sorted by X, then Y; no duplicates)
pub fn rel_assign(r: &mut Vec<(i32, i32)>, x: i32, y: i32) {
    if let Err(i) = r.binary_search(&(x, y)) {
        r.insert(i, (x, y));
    }
}

/// EqualsDefObj (the items of gEquals). nConstr.Kind is ikTrmFunctor;
/// nConstr.Nr is not set by EqualsDefObj.Init (0, as the Pascal heap
/// gives it in the golden master).
#[derive(Clone, Debug)]
pub struct EqualsDef {
    pub constr_kind: u8,
    pub constr_nr: i32,
    pub primary_list: Vec<Typ>,
    pub pattern: Trm,
    pub expansion: Trm,
    pub essentials: Vec<i32>,
}

/// EqualsExpansion: the expansion of a functor definiens `equals`
/// without assumptions and cases, with its pattern (the functor applied
/// to the essential loci), the types and the essentials without the
/// last one.
pub fn equals_expansion(d: &Definiens) -> Option<EqualsDef> {
    if d.constr_kind != IK_TRM_FUNCTOR {
        return None;
    }
    if let Some(a) = &d.assumptions {
        if a.sort != IK_FRM_VERUM {
            return None;
        }
    }
    let def = &d.definiens;
    if def.def_sort != b'e' || !def.partial_definientia.is_empty() {
        return None;
    }
    let Some(DefPart::Trm(otherwise)) = &def.otherwise else {
        return None;
    };
    // CopyTypeColl, FreeItemsFrom(Count-1)
    let mut prims = d.primary_list.clone();
    assert!(!prims.is_empty(), "EqualsExpansion: FreeItemsFrom(-1)");
    prims.pop();
    let expansion = copy_term(otherwise, &mut CopyCtx::plain(0));
    let mut essentials = d.essentials.clone();
    assert!(!essentials.is_empty(), "EqualsExpansion: AtDelete(-1)");
    essentials.pop();
    let args = d
        .essentials
        .iter()
        .map(|&e| new_var_trm(IK_TRM_LOCUS, e))
        .collect();
    Some(EqualsDef {
        constr_kind: IK_TRM_FUNCTOR,
        constr_nr: 0,
        primary_list: prims,
        pattern: new_func_trm(d.constr_nr, args),
        expansion,
        essentials,
    })
}

impl Kernel {
    /// InitEssentialsArgs: gSubstTrm\[aEssentials\[k]] is the k-th
    /// argument (gSubstTrm is not cleared before)
    pub fn init_essentials_args(&mut self, args: &[Trm], essentials: &[i32]) {
        self.insert_arguments(args, essentials.iter().map(|&e| e as usize), 2553);
    }

    /// ExpandTrmIfEqual: the expansion instantiated with the arguments,
    /// if their types fit (nil otherwise)
    pub fn expand_trm_if_equal(&mut self, d: &EqualsDef, args: &[Trm]) -> Option<Trm> {
        self.init_essentials_args(args, &d.essentials);
        if self.check_loci_types_n(&d.primary_list) {
            Some(self.inst_subst_trm(&d.expansion))
        } else {
            // DisposeSubstTrm
            reset_subst(&mut self.subst);
            None
        }
    }

    /// CollectConstInTrmList
    pub fn collect_const_in_trm_list(&mut self, l: &mut [Trm]) {
        for t in l.iter_mut() {
            self.collect_const_in_trm(t);
        }
    }

    /// CollectConstInCluster: a new cluster of the attributes with their
    /// arguments collected (Insert: an inconsistent cluster becomes an
    /// empty consistent one)
    pub fn collect_const_in_cluster(&mut self, c: &AttrCollection) -> AttrCollection {
        let mut res = AttrCollection::new();
        for a in &c.items {
            let mut attr = Attr {
                nr: a.nr,
                neg: a.neg,
                args: copy_term_list(&a.args, &mut CopyCtx::plain(self.bound_var_nbr)),
                patt_nr: 0,
            };
            self.collect_const_in_trm_list(&mut attr.args);
            res.insert(&self.tabs, attr);
        }
        res
    }

    /// CollectConstInTyp
    pub fn collect_const_in_typ(&mut self, t: &mut Typ) {
        if t.sort != IK_ERROR {
            t.lower = self.collect_const_in_cluster(&t.lower);
            t.upper = self.collect_const_in_cluster(&t.upper);
            self.collect_const_in_trm_list(&mut t.args);
        }
    }

    /// CollectConstInTypList
    pub fn collect_const_in_typ_list(&mut self, l: &mut [Typ]) {
        for t in l.iter_mut() {
            self.collect_const_in_typ(t);
        }
    }

    /// CollectInferConst: with gOnlyConstants, the inference constant of
    /// the term (a new one, with its rounded up type and its numeric
    /// value, if there is none yet); the term itself otherwise
    fn collect_infer_const(&mut self, t: Trm) -> Trm {
        if !self.only_constants {
            return t;
        }
        let (found, i) = self.tabs.infer_const_find(&t);
        if found {
            return new_var_trm(IK_TRM_INF_CONST, self.tabs.infer_const_def.index[i] as i32);
        }
        let mut typ = self.round_up_trm_type(&t);
        let nr = self.tabs.infer_const_def.items.len();
        let res = new_var_trm(IK_TRM_INF_CONST, nr as i32);
        self.typ_round_up(&mut typ);
        let mut c = ConstDef::new(t, typ);
        match c.def.sort {
            IK_TRM_NUMERAL => {
                c.determined = true;
                c.numeric_value = numbers::int_to_complex(c.def.var_nr());
            }
            IK_TRM_FUNCTOR => {
                let tabs = &self.tabs;
                let (func, args) = tabs.adjust_trm(&c.def);
                let val = |k: usize| {
                    let t =
                        skip_priv_func(args.get(k).expect("CollectInferConst: nil dereference"));
                    tabs.infer_const(t.var_nr())
                };
                let rq = self.rev_req[func as usize];
                match rq {
                    RQ_IMAGINARY_UNIT => {
                        c.determined = true;
                        c.numeric_value = numbers::c_im_unit();
                    }
                    RQ_REAL_ADD | RQ_REAL_MULT | RQ_REAL_DIFF | RQ_REAL_DIV => {
                        let (v1, v2) = (val(0), val(1));
                        if v1.determined && v2.determined {
                            let (z1, z2) = (&v1.numeric_value, &v2.numeric_value);
                            let mut determined = true;
                            let mut value = c.numeric_value.clone();
                            match rq {
                                RQ_REAL_ADD => value = numbers::complex_add(z1, z2),
                                RQ_REAL_MULT => value = numbers::complex_mult(z1, z2),
                                RQ_REAL_DIFF => value = numbers::complex_sub(z1, z2),
                                _ => {
                                    if !numbers::is_eq_with_int(z2, 0) {
                                        value = numbers::complex_div(z1, z2);
                                    } else {
                                        determined = false;
                                    }
                                }
                            }
                            c.determined = determined;
                            c.numeric_value = value;
                        }
                    }
                    RQ_REAL_NEG | RQ_REAL_INV => {
                        let v1 = val(0);
                        if v1.determined {
                            let z1 = &v1.numeric_value;
                            let mut determined = true;
                            let mut value = c.numeric_value.clone();
                            if rq == RQ_REAL_NEG {
                                value = numbers::complex_neg(z1);
                            } else if !numbers::is_eq_with_int(z1, 0) {
                                value = numbers::complex_inv(z1);
                            } else {
                                determined = false;
                            }
                            c.determined = determined;
                            c.numeric_value = value;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.tabs.infer_const_insert(c);
        // CollectConstInTyp(lConstDef^.fTyp): on a copy, written back
        let mut typ = self.tabs.infer_const_def.items[nr].typ.clone();
        self.collect_const_in_typ(&mut typ);
        self.tabs.infer_const_def.items[nr].typ = typ;
        res
    }

    /// The equals expansion and the identification of `t` (a functor
    /// term with InfConst arguments) collected as an inference constant
    /// (Pascal: the instantiation, ExpPrivFuncInTrm and the collecting
    /// with BoundVarNbr 0, InferConsts marking the functor as expanded)
    fn collect_expansion(&mut self, mut t: Trm, func: i32, eq_const: &mut NatSet) {
        exp_priv_func_in_trm(&mut t);
        self.equals_expansion_level += 1;
        self.infer_consts.insert(func);
        let bvn = self.bound_var_nbr;
        self.bound_var_nbr = 0;
        self.collect_const_in_trm(&mut t);
        self.bound_var_nbr = bvn;
        self.equals_expansion_level -= 1;
        self.infer_consts.delete_int(func);
        assert!(t.sort == IK_TRM_INF_CONST, "MizAssert 4383");
        eq_const.insert_elem(t.var_nr());
    }

    /// CollectEqualsComst: the inference constants equal to `t` by the
    /// equals expansions (gEquals) and the functor identifications
    /// (gFuncIds) of its functor, at most 3 levels deep
    pub fn collect_equals_const(&mut self, t: &Trm) -> NatSet {
        let mut eq_const = NatSet::default();
        let (func, args) = self.tabs.adjust_trm(t);
        let args = args.to_vec();
        if self.equals_expansion_level >= 3 || self.infer_consts.is_in_set(func) {
            return eq_const;
        }
        if let Some(l) = self.equals.object_of(IK_TRM_FUNCTOR, func) {
            let defs = l.clone();
            for d in &defs {
                if let Some(e) = self.expand_trm_if_equal(d, &args) {
                    self.collect_expansion(e, func, &mut eq_const);
                }
            }
        }
        if let Some(l) = self.func_ids.object_of(IK_TRM_FUNCTOR, func) {
            let ids = l.clone();
            for i in ids {
                let id = std::rc::Rc::clone(&self.identifications[i]);
                reset_subst(&mut self.subst);
                let IdPattern::Trm(p0) = &id.pattern[0] else {
                    panic!("a functor identification with a formula pattern")
                };
                if es_trm(&self.tabs, &mut self.subst, p0, t)
                    && self.check_loci_types(&id.primary_list)
                {
                    let mut widening = true;
                    for &(x, y) in &id.eq_args {
                        assert!(self.subst[y as usize].is_none(), "MizAssert 3931");
                        let wider = id.primary_list[(x - 1) as usize].clone();
                        if !self.tabs.is_wider_than(
                            &id.primary_list[(y - 1) as usize],
                            wider,
                            self.bound_var_nbr,
                        ) {
                            widening = false;
                            break;
                        }
                        let sx = self.subst[x as usize]
                            .clone()
                            .expect("CollectEqualsComst: nil dereference");
                        self.subst[y as usize] = Some(std::rc::Rc::new(copy_term(
                            &sx,
                            &mut CopyCtx::plain(self.bound_var_nbr),
                        )));
                    }
                    if widening {
                        let IdPattern::Trm(p1) = &id.pattern[1] else {
                            panic!("a functor identification with a formula pattern")
                        };
                        let e = self.inst_subst_trm(p1);
                        self.collect_expansion(e, func, &mut eq_const);
                    }
                }
            }
        }
        eq_const
    }

    /// CollectConstInTrm: the terms made of constants become inference
    /// constants (gOnlyConstants tells whether `t` is made of constants)
    pub fn collect_const_in_trm(&mut self, t: &mut Trm) {
        let l_only_constants = self.only_constants;
        self.only_constants = true;
        let l_level = self.equals_expansion_level;
        self.equals_expansion_level = 0;
        match t.sort {
            IK_TRM_FUNCTOR => {
                let TrmKind::Func { args, .. } = &mut t.kind else {
                    unreachable!()
                };
                self.collect_const_in_trm_list(args);
                if self.only_constants {
                    let (found, i) = self.tabs.infer_const_find(t);
                    if found {
                        *t = new_var_trm(
                            IK_TRM_INF_CONST,
                            self.tabs.infer_const_def.index[i] as i32,
                        );
                    } else {
                        let f = std::mem::replace(t, new_incor_trm());
                        *t = self.collect_infer_const(f);
                        self.equals_expansion_level = l_level;
                        let nr = t.var_nr();
                        let def = self.tabs.infer_const(nr).def.clone();
                        let eq = self.collect_equals_const(&def);
                        self.tabs.infer_const_def.items[nr as usize]
                            .eq_const
                            .enlarge_by(&eq);
                    }
                }
            }
            IK_TRM_SELECTOR | IK_TRM_AGGREG | IK_TRM_SCH_FUNC => {
                let TrmKind::Func { args, .. } = &mut t.kind else {
                    unreachable!()
                };
                self.collect_const_in_trm_list(args);
                let f = std::mem::replace(t, new_incor_trm());
                *t = self.collect_infer_const(f);
            }
            IK_TRM_PRIV_FUNC => {
                let TrmKind::PrivFunc { args, exp, .. } = &mut t.kind else {
                    unreachable!()
                };
                self.collect_const_in_trm_list(args);
                self.collect_const_in_trm(exp);
            }
            IK_TRM_FRAENKEL => {
                let TrmKind::Fraenkel {
                    lambda_args,
                    scope,
                    compr,
                    ..
                } = &mut t.kind
                else {
                    unreachable!()
                };
                let n = lambda_args.len() as i32;
                for a in lambda_args.iter_mut() {
                    self.bound_var_nbr += 1;
                    self.collect_const_in_typ(a);
                }
                self.collect_const_in_trm(scope);
                self.collect_const_in_frm(compr);
                self.bound_var_nbr -= n;
                let bvn = self.bound_var_nbr;
                let mut there_are_bound = false;
                within_trm(t, &mut |x| {
                    if x.sort == IK_TRM_BOUND && x.var_nr() <= bvn {
                        there_are_bound = true;
                    }
                });
                self.only_constants = !there_are_bound;
                if self.only_constants {
                    within_trm(t, &mut |x| ch_change_bound(x, bvn));
                    let f = std::mem::replace(t, new_incor_trm());
                    *t = self.collect_infer_const(f);
                }
            }
            IK_TRM_CHOICE => {
                let TrmKind::Choice { typ } = &mut t.kind else {
                    unreachable!()
                };
                self.collect_const_in_typ(typ);
                let f = std::mem::replace(t, new_incor_trm());
                *t = self.collect_infer_const(f);
            }
            IK_TRM_NUMERAL => {
                let f = std::mem::replace(t, new_incor_trm());
                *t = self.collect_infer_const(f);
            }
            IK_TRM_CONSTANT => {
                let mut eq_const = NatSet::default();
                let nr = t.var_nr() as usize;
                if let Some(def) = self.fixed_var[nr].def.clone() {
                    if def.sort != IK_ERROR {
                        let mut d = copy_exp_trm(&def);
                        self.collect_const_in_trm(&mut d);
                        if self.only_constants {
                            assert!(d.sort == IK_TRM_INF_CONST, "MizAssert 4382");
                            eq_const.insert_elem(d.var_nr());
                        }
                        self.only_constants = true;
                    }
                }
                let f = std::mem::replace(t, new_incor_trm());
                *t = self.collect_infer_const(f);
                let c = &mut self.tabs.infer_const_def.items[t.var_nr() as usize];
                c.eq_const.enlarge_by(&eq_const);
                if let Some(&x) = eq_const.items.first() {
                    c.setting = x;
                }
            }
            IK_TRM_LOCUS | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_ERROR | IK_TRM_BOUND => {
                self.only_constants = false;
            }
            IK_TRM_INF_CONST => {}
            s => panic!("RunTimeError 2845: CollectConstInTrm of sort {s}"),
        }
        self.only_constants = l_only_constants && self.only_constants;
        self.equals_expansion_level = l_level;
    }

    /// CollectConstInFrm
    pub fn collect_const_in_frm(&mut self, f: &mut Frm) {
        match &mut f.kind {
            FrmKind::Conj { conjuncts } if f.sort == IK_FRM_CONJ => {
                for c in conjuncts.iter_mut() {
                    self.collect_const_in_frm(c);
                }
            }
            FrmKind::Univ { typ, scope, .. } if f.sort == IK_FRM_UNIV => {
                self.bound_var_nbr += 1;
                self.collect_const_in_typ(typ);
                self.collect_const_in_frm(scope);
                self.bound_var_nbr -= 1;
            }
            FrmKind::Qual { trm, typ } if f.sort == IK_FRM_QUAL => {
                self.collect_const_in_trm(trm);
                self.collect_const_in_typ(typ);
            }
            FrmKind::Pred { args, .. }
                if matches!(f.sort, IK_FRM_ATTR | IK_FRM_SCH_PRED | IK_FRM_PRED) =>
            {
                self.collect_const_in_trm_list(args);
            }
            FrmKind::LocPred { args, exp, .. } if f.sort == IK_FRM_PRIV_PRED => {
                self.collect_const_in_trm_list(args);
                self.collect_const_in_frm(exp);
            }
            FrmKind::Neg { arg } if f.sort == IK_FRM_NEG => self.collect_const_in_frm(arg),
            FrmKind::Flex {
                left_orig,
                right_orig,
                expansion,
                ..
            } if f.sort == IK_FRM_FLEX_CONJ => {
                self.collect_const_in_frm(left_orig);
                self.collect_const_in_frm(right_orig);
                self.collect_const_in_frm(expansion);
            }
            _ if f.sort == IK_FRM_VERUM || f.sort == IK_ERROR => {}
            _ => panic!("RunTimeError 2843: CollectConstInFrm of sort {}", f.sort),
        }
    }
}
